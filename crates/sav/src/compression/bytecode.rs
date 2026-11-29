use crate::constants::*;
use crate::error::{Result, SavError};

/// Raw byte representations for direct-to-buffer decompression.
const SYSMIS_RAW: [u8; 8] = SYSMIS_BITS.to_le_bytes();
const SPACES_RAW: [u8; 8] = [0x20u8; 8];

/// Stateful bytecode decompressor for SAV row-wise compression.
///
/// Maintains control block state across row boundaries, since the format's control
/// blocks do NOT align with row boundaries.
pub struct BytecodeDecompressor {
    /// Current position in the input buffer.
    pos: usize,
    /// Current control block (8 opcodes).
    control_bytes: [u8; 8],
    /// Index into the current control block (0..8).
    control_idx: usize,
    /// Whether we've hit the end-of-file marker.
    eof: bool,
    /// Pre-computed LE bytes for opcodes 1..=251: `bias_lut[code] = ((code as f64) - bias).to_le_bytes()`.
    /// 2 KB table fits in L1 cache; eliminates int→float + subtraction per opcode in hot loop.
    bias_lut: [[u8; 8]; 256],
}

/// Saved state of a `BytecodeDecompressor` for rollback on buffer exhaustion.
///
/// Used by the streaming zlib scanner: save state before attempting a row,
/// restore if the buffer runs out mid-row, load more data, then retry.
pub struct DecompressorCheckpoint {
    pos: usize,
    control_bytes: [u8; 8],
    control_idx: usize,
    eof: bool,
}

impl BytecodeDecompressor {
    pub fn new(bias: f64) -> Self {
        let mut bias_lut = [[0u8; 8]; 256];
        for code in 1u16..=251 {
            bias_lut[code as usize] = ((code as f64) - bias).to_le_bytes();
        }
        BytecodeDecompressor {
            pos: 0,
            control_bytes: [0u8; 8],
            control_idx: 8, // force reading a new control block on first use
            eof: false,
            bias_lut,
        }
    }

    /// Get current position in the input buffer.
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// Reset position for buffer management (e.g., after shifting unconsumed data).
    pub fn set_pos(&mut self, new_pos: usize) {
        self.pos = new_pos;
    }

    /// Whether EOF has been encountered.
    pub fn is_eof(&self) -> bool {
        self.eof
    }

    /// Save a checkpoint of the decompressor state for later rollback.
    ///
    /// Used by the streaming zlib scanner to retry a row after loading
    /// more data when the buffer was exhausted mid-row.
    pub fn checkpoint(&self) -> DecompressorCheckpoint {
        DecompressorCheckpoint {
            pos: self.pos,
            control_bytes: self.control_bytes,
            control_idx: self.control_idx,
            eof: self.eof,
        }
    }

    /// Restore a previously saved checkpoint, rolling back state changes.
    pub fn restore(&mut self, cp: DecompressorCheckpoint) {
        self.pos = cp.pos;
        self.control_bytes = cp.control_bytes;
        self.control_idx = cp.control_idx;
        self.eof = cp.eof;
    }

    /// Decompress one row directly into a raw byte buffer, skipping SlotValue intermediates.
    ///
    /// Writes `slots_per_row * 8` bytes into `output` starting at `out_offset`.
    /// Returns `true` if a complete row was written, `false` if EOF or insufficient data.
    pub fn decompress_row_raw(
        &mut self,
        input: &[u8],
        slots_per_row: usize,
        output: &mut [u8],
        out_offset: usize,
    ) -> Result<bool> {
        if self.eof {
            return Ok(false);
        }

        // The whole row must fit in `output`: a real check, not a debug_assert!,
        // whatever the caller passed (GitHub issue #2). One check per row.
        let row_bytes = slots_per_row * 8;
        let Some(row) = output.get_mut(out_offset..out_offset + row_bytes) else {
            return Err(output_too_small(out_offset, row_bytes, output.len()));
        };
        let mut slots = row.as_chunks_mut::<8>().0.iter_mut();
        let mut dest = slots.next();

        while let Some(slot) = dest.as_deref_mut() {
            // Need a new control block?
            if self.control_idx >= 8 {
                let Some(block) = input.get(self.pos..self.pos + 8) else {
                    return Ok(false);
                };
                self.control_bytes.copy_from_slice(block);
                self.pos += 8;
                self.control_idx = 0;
            }

            let code = self.control_bytes[self.control_idx % 8];
            self.control_idx += 1;

            match code {
                // Hot path first: codes 1..=251 are small numeric values.
                // Uses pre-computed LUT: single copy, no int-to-float or subtraction.
                1..=251 => *slot = self.bias_lut[code as usize],
                COMPRESS_SKIP => continue,
                COMPRESS_RAW_FOLLOWS => {
                    let Some(raw) = input.get(self.pos..self.pos + 8) else {
                        return Err(truncated_err(self.pos + 8, input.len()));
                    };
                    slot.copy_from_slice(raw);
                    self.pos += 8;
                }
                COMPRESS_EIGHT_SPACES => *slot = SPACES_RAW,
                COMPRESS_SYSMIS => *slot = SYSMIS_RAW,
                COMPRESS_END_OF_FILE => {
                    self.eof = true;
                    return Ok(false);
                }
            }
            dest = slots.next();
        }

        Ok(true)
    }
}

/// Cold error path: kept out of the hot decompression loop to reduce icache pressure.
#[cold]
fn truncated_err(expected: usize, actual: usize) -> SavError {
    SavError::TruncatedFile { expected, actual }
}

/// Cold error path for an output buffer that cannot hold a full row.
///
/// Deliberately not `TruncatedFile`: the zlib scanner treats that variant as
/// "load the next block and retry", which must not happen for a caller bug.
#[cold]
fn output_too_small(out_offset: usize, row_bytes: usize, available: usize) -> SavError {
    SavError::Internal(format!(
        "output buffer too small: need {row_bytes} bytes at offset {out_offset}, have {available}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decompress one row of `slots` slots; returns the row as f64 numbers when it is complete.
    fn row(dec: &mut BytecodeDecompressor, input: &[u8], slots: usize) -> Option<Vec<[u8; 8]>> {
        let mut out = vec![0u8; slots * 8];
        dec.decompress_row_raw(input, slots, &mut out, 0)
            .unwrap()
            .then(|| out.chunks(8).map(|c| c.try_into().unwrap()).collect())
    }

    fn num(slot: [u8; 8]) -> f64 {
        f64::from_le_bytes(slot)
    }

    #[test]
    fn test_numeric_bias_codes() {
        let mut dec = BytecodeDecompressor::new(100.0);
        // code 101 = 1.0, code 102 = 2.0, code 251 = 151.0, code 1 = -99.0 (code - bias)
        let r = row(&mut dec, &[101, 102, 251, 1, 0, 0, 0, 0], 4).unwrap();
        assert_eq!(
            r.iter().map(|s| num(*s)).collect::<Vec<_>>(),
            [1.0, 2.0, 151.0, -99.0]
        );
        // another bias moves every code
        let mut dec = BytecodeDecompressor::new(50.0);
        let r = row(&mut dec, &[101, 0, 0, 0, 0, 0, 0, 0], 1).unwrap();
        assert_eq!(num(r[0]), 51.0);
    }

    #[test]
    fn test_sysmis_and_spaces() {
        let mut dec = BytecodeDecompressor::new(100.0);
        let r = row(&mut dec, &[255, 254, 0, 0, 0, 0, 0, 0], 2).unwrap();
        assert_eq!(r[0], SYSMIS_BITS.to_le_bytes());
        assert_eq!(r[1], [0x20u8; 8]);
    }

    #[test]
    fn test_raw_follows() {
        let mut dec = BytecodeDecompressor::new(100.0);
        let mut input = vec![253, 0, 0, 0, 0, 0, 0, 0];
        input.extend_from_slice(&3.25_f64.to_le_bytes());
        let r = row(&mut dec, &input, 1).unwrap();
        assert_eq!(num(r[0]), 3.25);
        assert_eq!(dec.pos(), 16);
    }

    #[test]
    fn test_cross_block_rows() {
        // The control block does not end with the row: row 2 continues in the same block.
        let mut dec = BytecodeDecompressor::new(100.0);
        let input = [101, 102, 103, 104, 105, 106, 0, 0];
        let r1 = row(&mut dec, &input, 3).unwrap();
        assert_eq!(
            r1.iter().map(|s| num(*s)).collect::<Vec<_>>(),
            [1.0, 2.0, 3.0]
        );
        let r2 = row(&mut dec, &input, 3).unwrap();
        assert_eq!(
            r2.iter().map(|s| num(*s)).collect::<Vec<_>>(),
            [4.0, 5.0, 6.0]
        );
    }
}

#[cfg(test)]
mod bounds_tests {
    use super::*;

    /// Control block: two small numeric codes (101, 102) then padding -> 2 slots.
    const TWO_SLOTS: [u8; 8] = [101, 102, 0, 0, 0, 0, 0, 0];

    #[test]
    fn output_too_small_returns_err_not_write() {
        let mut dec = BytecodeDecompressor::new(100.0);
        let mut output = vec![0u8; 8]; // room for one slot, row needs two
        let err = dec
            .decompress_row_raw(&TWO_SLOTS, 2, &mut output, 0)
            .expect_err("buffer too small must be an error");
        assert!(
            matches!(err, SavError::Internal(ref m) if m.contains("need 16 bytes at offset 0, have 8")),
            "unexpected error: {err:?}"
        );
        assert_eq!(
            output,
            vec![0u8; 8],
            "nothing may be written on the error path"
        );
    }

    #[test]
    fn zero_length_output_returns_err() {
        let mut dec = BytecodeDecompressor::new(100.0);
        let mut output: Vec<u8> = Vec::new();
        assert!(matches!(
            dec.decompress_row_raw(&TWO_SLOTS, 2, &mut output, 0),
            Err(SavError::Internal(_))
        ));
    }

    #[test]
    fn offset_past_end_returns_err() {
        let mut dec = BytecodeDecompressor::new(100.0);
        let mut output = vec![0u8; 16];
        assert!(matches!(
            dec.decompress_row_raw(&TWO_SLOTS, 2, &mut output, 8),
            Err(SavError::Internal(_))
        ));
    }

    #[test]
    fn exactly_sized_output_is_ok() {
        let mut dec = BytecodeDecompressor::new(100.0);
        let mut output = vec![0u8; 16];
        assert!(
            dec.decompress_row_raw(&TWO_SLOTS, 2, &mut output, 0)
                .unwrap()
        );
        assert_eq!(f64::from_le_bytes(output[0..8].try_into().unwrap()), 1.0);
        assert_eq!(f64::from_le_bytes(output[8..16].try_into().unwrap()), 2.0);
    }
}
