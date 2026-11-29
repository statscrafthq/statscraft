//! Data section writers for SAV/ZSAV files.

use std::io::{Seek, SeekFrom, Write};

use arrow::array::{
    Array, BooleanArray, Float64Array, Int8Array, Int16Array, Int32Array, Int64Array,
    LargeStringArray, StringViewArray,
};
use arrow::datatypes::DataType;
use arrow::record_batch::RecordBatch;

use super::layout::CaseLayout;
use crate::compression::bytecode_encoder::BytecodeEncoder;
use crate::constants::*;
use crate::error::{Result, SavError};
use crate::io_utils::SavWriteExt;

// ---------------------------------------------------------------------------
// Data helpers
// ---------------------------------------------------------------------------

/// Every string value must be writable in the file encoding and fit the width of its
/// variable: the writer refuses rather than cut a value.
pub(super) fn check_strings(batch: &RecordBatch, layout: &CaseLayout) -> Result<()> {
    for var in &layout.write_vars {
        let VarType::String(width) = var.var_type else {
            continue;
        };
        let col = batch.column(var.col_index).as_ref();
        for row in 0..batch.num_rows() {
            if col.is_null(row) {
                continue;
            }
            let text = get_string_value(col, row).trim_end_matches(' ');
            let bytes = crate::encoding::encode(text, layout.encoding)
                .map_err(|e| SavError::WriteError(format!("variable '{}': {e}", var.long_name)))?;
            if bytes.len() > width {
                return Err(SavError::WriteError(format!(
                    "variable '{}': {text:?} takes {} bytes in {}, more than the width {width}",
                    var.long_name,
                    bytes.len(),
                    layout.encoding.name()
                )));
            }
        }
    }
    Ok(())
}

/// Extract a string value from any Arrow string array type.
/// Handles StringViewArray (Utf8View), StringArray (Utf8), and LargeStringArray (LargeUtf8).
/// Polars exports LargeUtf8 via PyCapsule, so all three must be supported.
#[inline]
fn get_string_value(col: &dyn Array, row: usize) -> &str {
    col.as_any()
        .downcast_ref::<StringViewArray>()
        .map(|a| a.value(row))
        .or_else(|| {
            col.as_any()
                .downcast_ref::<arrow::array::StringArray>()
                .map(|a| a.value(row))
        })
        .or_else(|| {
            col.as_any()
                .downcast_ref::<LargeStringArray>()
                .map(|a| a.value(row))
        })
        .unwrap_or("")
}

/// Get a numeric f64 value from various Arrow numeric types.
fn get_numeric_f64(arr: &dyn Array, row: usize) -> Option<f64> {
    if arr.is_null(row) {
        return None;
    }
    let dt = arr.data_type();
    match dt {
        DataType::Float64 => {
            let a = arr.as_any().downcast_ref::<Float64Array>().unwrap();
            Some(a.value(row))
        }
        DataType::Int64 => {
            let a = arr.as_any().downcast_ref::<Int64Array>().unwrap();
            Some(a.value(row) as f64)
        }
        DataType::Int32 => {
            let a = arr.as_any().downcast_ref::<Int32Array>().unwrap();
            Some(a.value(row) as f64)
        }
        DataType::Int16 => {
            let a = arr.as_any().downcast_ref::<Int16Array>().unwrap();
            Some(a.value(row) as f64)
        }
        DataType::Int8 => {
            let a = arr.as_any().downcast_ref::<Int8Array>().unwrap();
            Some(a.value(row) as f64)
        }
        DataType::Boolean => {
            let a = arr.as_any().downcast_ref::<BooleanArray>().unwrap();
            Some(if a.value(row) { 1.0 } else { 0.0 })
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Shared row-building helpers (used by all three data writers)
// ---------------------------------------------------------------------------

/// Fill a pre-allocated row buffer with data from one row of the RecordBatch.
/// `row_buf` must be pre-filled with spaces (0x20) before calling.
fn fill_row_buffer(row_buf: &mut [u8], row: usize, batch: &RecordBatch, layout: &CaseLayout) {
    let mut slot_offset = 0;
    for var in &layout.write_vars {
        let col: &dyn Array = batch.column(var.col_index).as_ref();

        match &var.var_type {
            VarType::Numeric => {
                let val = if col.is_null(row) {
                    f64::from_bits(SYSMIS_BITS)
                } else {
                    get_numeric_f64(col, row).unwrap_or(f64::from_bits(SYSMIS_BITS))
                };
                row_buf[slot_offset * 8..(slot_offset + 1) * 8].copy_from_slice(&val.to_le_bytes());
                slot_offset += 1;
            }
            VarType::String(width) => {
                let str_val = if col.is_null(row) {
                    ""
                } else {
                    get_string_value(col, row)
                };

                // `check_strings` has made sure that every value encodes and fits
                let encoded = crate::encoding::encode(str_val, layout.encoding).unwrap_or_default();
                let str_bytes: &[u8] = &encoded;
                let total_slots = var.total_slots();

                if var.n_segments == 1 {
                    let total_slot_bytes = total_slots * 8;
                    let start = slot_offset * 8;
                    let copy_len = str_bytes.len().min(total_slot_bytes);
                    row_buf[start..start + copy_len].copy_from_slice(&str_bytes[..copy_len]);
                } else {
                    // VLS: distribute across segments
                    let mut str_pos = 0;
                    for seg in 0..var.n_segments {
                        let seg_start = (slot_offset + seg * 32) * 8;
                        let useful = if seg < var.n_segments - 1 {
                            255
                        } else {
                            width.saturating_sub((var.n_segments - 1) * 255)
                        };
                        let copy_len = str_bytes.len().saturating_sub(str_pos).min(useful);
                        if copy_len > 0 {
                            row_buf[seg_start..seg_start + copy_len]
                                .copy_from_slice(&str_bytes[str_pos..str_pos + copy_len]);
                        }
                        str_pos += useful;
                    }
                }
                slot_offset += total_slots;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Data writers
// ---------------------------------------------------------------------------

/// Maximum rows to fill in one parallel chunk (~256 MB for 1000 slots).
const CHUNK_ROWS: usize = 32_768;

/// Minimum rows to justify rayon parallel overhead.
const MIN_PARALLEL_ROWS: usize = 5_000;

/// Fill row buffers in parallel for a chunk of rows.
/// `big_buf` must have length `nrows * row_bytes` and will be filled with
/// space-padded row data. Each row is independent -- no data races.
fn fill_rows_parallel(
    big_buf: &mut [u8],
    start_row: usize,
    nrows: usize,
    row_bytes: usize,
    batch: &RecordBatch,
    layout: &CaseLayout,
) {
    use rayon::prelude::*;

    big_buf[..nrows * row_bytes]
        .par_chunks_mut(row_bytes)
        .enumerate()
        .for_each(|(chunk_idx, row_buf)| {
            row_buf.fill(b' ');
            fill_row_buffer(row_buf, start_row + chunk_idx, batch, layout);
        });
}

/// Fill row buffers sequentially (for small files where rayon overhead exceeds benefit).
fn fill_rows_sequential(
    big_buf: &mut [u8],
    start_row: usize,
    nrows: usize,
    row_bytes: usize,
    batch: &RecordBatch,
    layout: &CaseLayout,
) {
    for i in 0..nrows {
        let offset = i * row_bytes;
        let row_buf = &mut big_buf[offset..offset + row_bytes];
        row_buf.fill(b' ');
        fill_row_buffer(row_buf, start_row + i, batch, layout);
    }
}

/// Fill row buffers, choosing parallel or sequential based on row count.
#[inline]
fn fill_rows(
    big_buf: &mut [u8],
    start_row: usize,
    nrows: usize,
    row_bytes: usize,
    batch: &RecordBatch,
    layout: &CaseLayout,
) {
    if nrows >= MIN_PARALLEL_ROWS {
        fill_rows_parallel(big_buf, start_row, nrows, row_bytes, batch, layout);
    } else {
        fill_rows_sequential(big_buf, start_row, nrows, row_bytes, batch, layout);
    }
}

pub(super) fn write_data_uncompressed<W: Write>(
    w: &mut W,
    batch: &RecordBatch,
    layout: &CaseLayout,
) -> Result<()> {
    let nrows = batch.num_rows();
    let row_bytes = layout.slots_per_row * 8;

    let chunk_rows = CHUNK_ROWS.min(nrows);
    let mut big_buf = vec![0u8; chunk_rows * row_bytes];

    let mut row = 0;
    while row < nrows {
        let this_chunk = (nrows - row).min(chunk_rows);
        let buf_slice = &mut big_buf[..this_chunk * row_bytes];
        fill_rows(buf_slice, row, this_chunk, row_bytes, batch, layout);
        w.write_all(buf_slice)?;
        row += this_chunk;
    }

    Ok(())
}

/// Drain threshold: flush encoder to disk when accumulated output exceeds ~1MB.
const BYTECODE_DRAIN_THRESHOLD: usize = 1 << 20;

pub(super) fn write_data_bytecode<W: Write>(
    w: &mut W,
    batch: &RecordBatch,
    layout: &CaseLayout,
) -> Result<()> {
    let nrows = batch.num_rows();
    let row_bytes = layout.slots_per_row * 8;
    let mut encoder = BytecodeEncoder::new(DEFAULT_BIAS);

    let chunk_rows = CHUNK_ROWS.min(nrows);
    let mut big_buf = vec![0u8; chunk_rows * row_bytes];

    let mut row = 0;
    while row < nrows {
        let this_chunk = (nrows - row).min(chunk_rows);
        let buf_slice = &mut big_buf[..this_chunk * row_bytes];
        fill_rows(buf_slice, row, this_chunk, row_bytes, batch, layout);

        // Encode rows sequentially from pre-filled buffer
        for r in 0..this_chunk {
            let row_slice = &buf_slice[r * row_bytes..(r + 1) * row_bytes];
            encoder.encode_row(row_slice, layout.slots_per_row);
        }

        // Periodically drain to disk to keep memory bounded
        if encoder.output_len() >= BYTECODE_DRAIN_THRESHOLD {
            let chunk = encoder.drain_output();
            w.write_all(&chunk)?;
        }

        row += this_chunk;
    }

    // Finalize: write EOF and flush remaining
    encoder.write_eof();
    let remaining = encoder.drain_output();
    w.write_all(&remaining)?;

    Ok(())
}

/// Default ZSAV block size (0x3FF000 = ~4MB uncompressed bytecode per block).
pub(super) const ZSAV_BLOCK_SIZE: usize = 0x3FF000;

struct ZsavBlockInfo {
    uncompressed_offset: i64,
    compressed_offset: i64,
    uncompressed_size: i32,
    compressed_size: i32,
}

/// Compress a byte slice with zlib at the given compression level.
fn zlib_compress(data: &[u8], level: flate2::Compression) -> Result<Vec<u8>> {
    use flate2::write::ZlibEncoder;
    let mut zlib_enc = ZlibEncoder::new(Vec::new(), level);
    zlib_enc
        .write_all(data)
        .map_err(|e| SavError::Zlib(format!("zlib compression error: {e}")))?;
    zlib_enc
        .finish()
        .map_err(|e| SavError::Zlib(format!("zlib finish error: {e}")))
}

/// How many blocks of bytecode are gathered before they are compressed together (in parallel)
/// and written: about 64 MB of bytecode and as much compressed.
const ZSAV_GROUP_BLOCKS: usize = 16;

/// The bytecode goes into blocks of `block_size` bytes (`ZSAV_BLOCK_SIZE` in a file we write for
/// use; a smaller one lets a test make several blocks from a few rows).
pub(super) fn write_data_zsav<W: Write + Seek>(
    w: &mut W,
    batch: &RecordBatch,
    layout: &CaseLayout,
    level: flate2::Compression,
    block_size: usize,
) -> Result<()> {
    write_data_zsav_grouped(w, batch, layout, level, block_size, ZSAV_GROUP_BLOCKS)
}

/// The bytecode goes into blocks of `block_size`, each compressed on its own, whatever the
/// group: a group only decides how many blocks wait in memory before they are compressed
/// together and written, so the file is the same for every `group_blocks`.
pub(super) fn write_data_zsav_grouped<W: Write + Seek>(
    w: &mut W,
    batch: &RecordBatch,
    layout: &CaseLayout,
    level: flate2::Compression,
    block_size: usize,
    group_blocks: usize,
) -> Result<()> {
    use rayon::prelude::*;

    let nrows = batch.num_rows();
    let row_bytes = layout.slots_per_row * 8;

    // Write zheader placeholder (will backpatch later)
    let zheader_offset = w.stream_position().map_err(SavError::Io)? as i64;
    w.write_all(&[0u8; 24])?;

    let mut blocks: Vec<ZsavBlockInfo> = Vec::new();
    let mut bytecode_offset: i64 = zheader_offset; // per PSPP spec: starts at zheader file position
    // the bytecode not yet in a block written
    let mut pending: Vec<u8> = Vec::new();

    // Compresses the whole blocks of `pending` in parallel (all of it at the end, with the
    // short last block) and writes them in order.
    let mut flush = |w: &mut W, pending: &mut Vec<u8>, last: bool| -> Result<()> {
        let take = match last {
            true => pending.len(),
            false => pending.len() / block_size * block_size,
        };
        if take == 0 {
            return Ok(());
        }
        let compressed: Vec<Vec<u8>> = pending[..take]
            .par_chunks(block_size)
            .map(|chunk| zlib_compress(chunk, level))
            .collect::<Result<Vec<_>>>()?;
        for (chunk, compressed) in pending[..take].chunks(block_size).zip(&compressed) {
            let compressed_offset = w.stream_position().map_err(SavError::Io)? as i64;
            w.write_all(compressed)?;
            blocks.push(ZsavBlockInfo {
                uncompressed_offset: bytecode_offset,
                compressed_offset,
                uncompressed_size: chunk.len() as i32,
                compressed_size: compressed.len() as i32,
            });
            bytecode_offset += chunk.len() as i64;
        }
        pending.drain(..take);
        Ok(())
    };

    let mut encoder = BytecodeEncoder::new(DEFAULT_BIAS);
    let chunk_rows = CHUNK_ROWS.min(nrows);
    let mut big_buf = vec![0u8; chunk_rows * row_bytes];
    let group_bytes = block_size.saturating_mul(group_blocks.max(1));

    let mut row = 0;
    while row < nrows {
        let this_chunk = (nrows - row).min(chunk_rows);
        let buf_slice = &mut big_buf[..this_chunk * row_bytes];
        fill_rows(buf_slice, row, this_chunk, row_bytes, batch, layout);

        for r in 0..this_chunk {
            let row_slice = &buf_slice[r * row_bytes..(r + 1) * row_bytes];
            encoder.encode_row(row_slice, layout.slots_per_row);
        }
        row += this_chunk;
        if encoder.output_len() >= group_bytes {
            pending.extend_from_slice(&encoder.drain_output());
            flush(w, &mut pending, false)?;
        }
    }
    encoder.write_eof();
    pending.extend_from_slice(&encoder.drain_output());
    flush(w, &mut pending, true)?;

    // Write ztrailer
    let ztrailer_offset = w.stream_position().map_err(SavError::Io)? as i64;
    w.write_all(&(-100_i64).to_le_bytes())?; // ztrailer bias is negative per PSPP spec
    w.write_all(&0_i64.to_le_bytes())?;
    w.write_i32_le(block_size as i32)?;
    w.write_i32_le(blocks.len() as i32)?;

    for block in &blocks {
        w.write_all(&block.uncompressed_offset.to_le_bytes())?;
        w.write_all(&block.compressed_offset.to_le_bytes())?;
        w.write_i32_le(block.uncompressed_size)?;
        w.write_i32_le(block.compressed_size)?;
    }

    let ztrailer_end = w.stream_position().map_err(SavError::Io)? as i64;
    let ztrailer_length = ztrailer_end - ztrailer_offset;

    // Backpatch zheader
    w.seek(SeekFrom::Start(zheader_offset as u64))
        .map_err(SavError::Io)?;
    w.write_all(&zheader_offset.to_le_bytes())?;
    w.write_all(&ztrailer_offset.to_le_bytes())?;
    w.write_all(&ztrailer_length.to_le_bytes())?;

    // Seek back to end
    w.seek(SeekFrom::Start(ztrailer_end as u64))
        .map_err(SavError::Io)?;

    Ok(())
}
