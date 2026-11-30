use super::*;
use arrow::array::{Array, Float64Array, Float64Builder, StringBuilder, StringViewArray};
use arrow::datatypes::{Field, Schema};
use indexmap::IndexMap;
use std::collections::HashSet;
use std::io::Cursor;
use std::sync::Arc;

use crate::constants::*;
use crate::metadata::{MissingSpec, SavMetadata, Value, specs_to_missing};
use crate::variable::MissingValues;

fn make_simple_batch() -> RecordBatch {
    let schema = Arc::new(Schema::new(vec![
        Field::new("age", DataType::Float64, true),
        Field::new("name", DataType::Utf8, true),
    ]));
    let mut age_builder = Float64Builder::new();
    age_builder.append_value(25.0);
    age_builder.append_value(30.0);
    age_builder.append_null();
    let mut name_builder = StringBuilder::new();
    name_builder.append_value("Alice");
    name_builder.append_value("Bob");
    name_builder.append_null();
    RecordBatch::try_new(
        schema,
        vec![
            Arc::new(age_builder.finish()),
            Arc::new(name_builder.finish()),
        ],
    )
    .unwrap()
}

#[test]
fn test_write_header_size() {
    let batch = make_simple_batch();
    let meta = SavMetadata::from_arrow_schema(batch.schema().as_ref());
    let layout = layout::compute_layout(&batch, &meta, encoding_rs::UTF_8).unwrap();
    let mut cursor = Cursor::new(Vec::new());
    records::write_header(&mut cursor, &layout, &meta, Compression::None, 3).unwrap();
    assert_eq!(cursor.into_inner().len(), 176);
}

#[test]
fn test_format_roundtrip() {
    let formats = [
        "F8.2",
        "A50",
        "DATE11",
        "DATETIME23.2",
        "TIME11.2",
        "F1.0",
        "N5",
    ];
    for fmt_str in &formats {
        let fmt = SavFormat::from_string(fmt_str);
        assert!(fmt.is_some(), "failed to parse {fmt_str}");
        let fmt = fmt.unwrap();
        let packed = fmt.to_packed();
        let unpacked = SavFormat::from_packed(packed);
        assert!(unpacked.is_some(), "failed to unpack {fmt_str}");
        let unpacked = unpacked.unwrap();
        assert_eq!(
            fmt.format_type, unpacked.format_type,
            "type mismatch for {fmt_str}"
        );
        assert_eq!(fmt.width, unpacked.width, "width mismatch for {fmt_str}");
        assert_eq!(
            fmt.decimals, unpacked.decimals,
            "decimals mismatch for {fmt_str}"
        );
    }
}

#[test]
fn test_short_name_generation() {
    let mut used = HashSet::new();
    let name1 = layout::generate_short_name("variable_long_name_1", &mut used);
    assert!(name1.len() <= 8);
    assert!(used.contains(&name1));

    let name2 = layout::generate_short_name("variable_long_name_2", &mut used);
    assert!(name2.len() <= 8);
    assert_ne!(name1, name2);
}

#[test]
fn test_missing_values_roundtrip() {
    let specs = vec![MissingSpec::Value(99.0), MissingSpec::Value(-1.0)];
    let mv = specs_to_missing(&specs);
    match &mv {
        MissingValues::DiscreteNumeric(vals) => {
            assert_eq!(vals.len(), 2);
            assert_eq!(vals[0], 99.0);
            assert_eq!(vals[1], -1.0);
        }
        _ => panic!("expected DiscreteNumeric"),
    }
}

const EVERY_COMPRESSION: [Compression; 3] =
    [Compression::None, Compression::Bytecode, Compression::Zlib];

/// Writes the batch in `compression` and reads the file back.
fn round_trip(
    batch: &RecordBatch,
    meta: &SavMetadata,
    compression: Compression,
) -> (RecordBatch, SavMetadata) {
    let mut cursor = Cursor::new(Vec::new());
    write_sav_to_writer(&mut cursor, batch, meta, compression, None).unwrap();
    crate::read_sav_from_reader(Cursor::new(cursor.into_inner())).unwrap()
}

// -----------------------------------------------------------------------
// The same file in each of the three compressions
// -----------------------------------------------------------------------

#[test]
fn test_write_and_read_back_in_every_compression() {
    let batch = make_simple_batch();
    let meta = SavMetadata::from_arrow_schema(batch.schema().as_ref());
    for compression in EVERY_COMPRESSION {
        let (batch2, meta2) = round_trip(&batch, &meta, compression);
        assert_eq!(batch2.num_rows(), 3, "{compression:?}");
        assert_eq!(batch2.num_columns(), 2, "{compression:?}");
        assert_eq!(meta2.variable_names.len(), 2, "{compression:?}");
        assert_eq!(meta2.compression, compression);
    }
}

#[test]
fn test_numeric_accuracy_in_every_compression() {
    let schema = Arc::new(Schema::new(vec![Field::new("x", DataType::Float64, true)]));
    let values = vec![0.0, 1.0, -1.0, 3.25, 1e10, -1e10, 0.001, -99.0, 42.0, 151.0];
    let mut builder = Float64Builder::new();
    for &v in &values {
        builder.append_value(v);
    }
    let batch = RecordBatch::try_new(schema, vec![Arc::new(builder.finish())]).unwrap();
    let meta = SavMetadata::from_arrow_schema(batch.schema().as_ref());
    for compression in EVERY_COMPRESSION {
        let (batch2, _) = round_trip(&batch, &meta, compression);
        let col = batch2
            .column(0)
            .as_any()
            .downcast_ref::<Float64Array>()
            .unwrap();
        for (i, &expected) in values.iter().enumerate() {
            let actual = col.value(i);
            assert!(
                (actual - expected).abs() < 1e-15,
                "{compression:?} row {i}: expected {expected}, got {actual}"
            );
        }
    }
}

#[test]
fn test_nulls_in_every_compression() {
    let schema = Arc::new(Schema::new(vec![
        Field::new("a", DataType::Float64, true),
        Field::new("b", DataType::Utf8, true),
    ]));
    let mut a_builder = Float64Builder::new();
    a_builder.append_value(1.0);
    a_builder.append_null();
    a_builder.append_value(3.0);
    a_builder.append_null();
    let mut b_builder = StringBuilder::new();
    b_builder.append_value("hello");
    b_builder.append_null();
    b_builder.append_null();
    b_builder.append_value("world");

    let batch = RecordBatch::try_new(
        schema,
        vec![Arc::new(a_builder.finish()), Arc::new(b_builder.finish())],
    )
    .unwrap();
    let meta = SavMetadata::from_arrow_schema(batch.schema().as_ref());
    for compression in EVERY_COMPRESSION {
        let (batch2, _) = round_trip(&batch, &meta, compression);
        assert_eq!(batch2.num_rows(), 4, "{compression:?}");
        let col_a = batch2
            .column(0)
            .as_any()
            .downcast_ref::<Float64Array>()
            .unwrap();
        assert!(!col_a.is_null(0), "{compression:?}");
        assert!(col_a.is_null(1), "{compression:?}");
        assert!(!col_a.is_null(2), "{compression:?}");
        assert!(col_a.is_null(3), "{compression:?}");
        // a text value has no system-missing in the file: the two nulls come back blank
        let col_b = batch2
            .column(1)
            .as_any()
            .downcast_ref::<StringViewArray>()
            .unwrap();
        assert_eq!(col_b.value(0), "hello", "{compression:?}");
        assert_eq!(col_b.value(1).trim_end(), "", "{compression:?}");
        assert_eq!(col_b.value(2).trim_end(), "", "{compression:?}");
        assert_eq!(col_b.value(3), "world", "{compression:?}");
    }
}

#[test]
fn test_value_labels_in_every_compression() {
    let schema = Arc::new(Schema::new(vec![Field::new(
        "gender",
        DataType::Float64,
        true,
    )]));
    let mut builder = Float64Builder::new();
    builder.append_value(1.0);
    builder.append_value(2.0);
    builder.append_value(1.0);
    let batch = RecordBatch::try_new(schema, vec![Arc::new(builder.finish())]).unwrap();

    let mut meta = SavMetadata::from_arrow_schema(batch.schema().as_ref());
    let mut labels = IndexMap::new();
    labels.insert(Value::Numeric(1.0), "Male".to_string());
    labels.insert(Value::Numeric(2.0), "Female".to_string());
    meta.variable_value_labels
        .insert("gender".to_string(), labels);
    meta.variable_labels
        .insert("gender".to_string(), "Respondent gender".to_string());

    for compression in EVERY_COMPRESSION {
        let (batch2, meta2) = round_trip(&batch, &meta, compression);
        assert_eq!(batch2.num_rows(), 3, "{compression:?}");
        // value labels survived
        let labels = meta2
            .variable_value_labels
            .get("gender")
            .unwrap_or_else(|| panic!("{compression:?}: value labels missing"));
        assert_eq!(labels.len(), 2, "{compression:?}");
        assert_eq!(
            labels.get(&Value::Numeric(1.0)),
            Some(&"Male".to_string()),
            "{compression:?}"
        );
        // and the variable label
        assert_eq!(
            meta2.variable_labels.get("gender"),
            Some(&"Respondent gender".to_string()),
            "{compression:?}"
        );
    }
}

#[test]
fn test_compressed_files_are_smaller_than_uncompressed() {
    // many small integers: one-byte opcodes in bytecode, and runs for zlib
    let schema = Arc::new(Schema::new(vec![Field::new("x", DataType::Float64, true)]));
    let mut builder = Float64Builder::new();
    for i in 0..100 {
        builder.append_value((i % 50) as f64);
    }
    let batch = RecordBatch::try_new(schema, vec![Arc::new(builder.finish())]).unwrap();
    let meta = SavMetadata::from_arrow_schema(batch.schema().as_ref());

    let mut c_none = Cursor::new(Vec::new());
    write_sav_to_writer(&mut c_none, &batch, &meta, Compression::None, None).unwrap();
    let len_none = c_none.into_inner().len();
    for compression in [Compression::Bytecode, Compression::Zlib] {
        let mut cursor = Cursor::new(Vec::new());
        write_sav_to_writer(&mut cursor, &batch, &meta, compression, None).unwrap();
        let len = cursor.into_inner().len();
        assert!(
            len < len_none,
            "{compression:?} ({len}) should be smaller than uncompressed ({len_none})",
        );
    }
}

// -----------------------------------------------------------------------
// VLS (Very Long String) segment layout tests
// Regression test for bug where the writer declared width=255 for all
// VLS segments including the last, instead of the actual remaining width.
// This caused third-party .sav readers (Q Research Software) to show
// extra ghost columns.
// -----------------------------------------------------------------------

/// Verify VLS layout: last segment gets correct remaining width and slot count.
#[test]
fn test_vls_last_segment_layout() {
    // Create a batch with a VLS column (width=500, which needs 2 segments)
    let schema = Arc::new(Schema::new(vec![
        Field::new("id", DataType::Float64, true),
        Field::new("longtext", DataType::Utf8, true),
    ]));
    let mut id_builder = Float64Builder::new();
    id_builder.append_value(1.0);
    id_builder.append_value(2.0);
    let mut text_builder = StringBuilder::new();
    text_builder.append_value("A".repeat(400));
    text_builder.append_value("B".repeat(300));
    let batch = RecordBatch::try_new(
        schema,
        vec![
            Arc::new(id_builder.finish()),
            Arc::new(text_builder.finish()),
        ],
    )
    .unwrap();

    let mut meta = SavMetadata::from_arrow_schema(batch.schema().as_ref());
    meta.variable_formats
        .insert("longtext".to_string(), "A500".to_string());
    meta.variable_storage_widths
        .insert("longtext".to_string(), 500);

    let layout = layout::compute_layout(&batch, &meta, encoding_rs::UTF_8).unwrap();

    // Find the VLS variable
    let vls_var = layout
        .write_vars
        .iter()
        .find(|v| v.long_name == "longtext")
        .unwrap();
    assert_eq!(vls_var.n_segments, 2, "width=500 needs 2 segments");
    assert_eq!(vls_var.n_slots, 32, "non-last segment: 32 slots");
    // Last segment: remaining = 500 - 252 = 248, slots = (248+7)/8 = 31
    assert_eq!(
        vls_var.last_n_slots, 31,
        "last segment: 31 slots (remaining=248)"
    );
    assert_eq!(vls_var.total_slots(), 63, "total: 32 + 31 = 63 slots");

    // Verify slot records: non-last segment has raw_type=255, last has 248
    let non_ghost_records: Vec<&layout::SlotRecord> = layout
        .slot_records
        .iter()
        .filter(|r| !r.is_ghost && !r.short_name.is_empty())
        .collect();
    // Should have: id (1 record) + longtext seg0 + longtext seg1 = 3 named records
    assert_eq!(non_ghost_records.len(), 3);
    assert_eq!(non_ghost_records[1].raw_type, 255, "seg0 raw_type=255");
    assert_eq!(
        non_ghost_records[2].raw_type, 248,
        "seg1 raw_type=248 (last)"
    );
}

/// Verify VLS layout with a width that produces 3 segments.
#[test]
fn test_vls_three_segment_layout() {
    let schema = Arc::new(Schema::new(vec![Field::new(
        "bigtext",
        DataType::Utf8,
        true,
    )]));
    let mut builder = StringBuilder::new();
    builder.append_value("X".repeat(600));
    let batch = RecordBatch::try_new(schema, vec![Arc::new(builder.finish())]).unwrap();

    let mut meta = SavMetadata::from_arrow_schema(batch.schema().as_ref());
    meta.variable_formats
        .insert("bigtext".to_string(), "A600".to_string());
    meta.variable_storage_widths
        .insert("bigtext".to_string(), 600);

    let layout = layout::compute_layout(&batch, &meta, encoding_rs::UTF_8).unwrap();
    let vls_var = layout
        .write_vars
        .iter()
        .find(|v| v.long_name == "bigtext")
        .unwrap();

    // 600 / 252 = 2.38 -> 3 segments
    assert_eq!(vls_var.n_segments, 3);
    // remaining = 600 - 2*252 = 96, last_n_slots = (96+7)/8 = 12
    assert_eq!(vls_var.last_n_slots, 12);
    assert_eq!(vls_var.total_slots(), 32 + 32 + 12, "32+32+12=76");
}

/// VLS roundtrip: write a synthetic VLS variable, read it back,
/// verify column count matches (no ghost columns leak).
#[test]
fn test_vls_roundtrip_no_ghost_columns() {
    let schema = Arc::new(Schema::new(vec![
        Field::new("id", DataType::Float64, true),
        Field::new("short_str", DataType::Utf8, true),
        Field::new("vls_500", DataType::Utf8, true),
        Field::new("vls_1000", DataType::Utf8, true),
        Field::new("score", DataType::Float64, true),
    ]));
    let n = 10;
    let mut id_b = Float64Builder::new();
    let mut short_b = StringBuilder::new();
    let mut vls500_b = StringBuilder::new();
    let mut vls1000_b = StringBuilder::new();
    let mut score_b = Float64Builder::new();
    for i in 0..n {
        id_b.append_value(i as f64);
        short_b.append_value(format!("row_{i}"));
        vls500_b.append_value(format!("{}{}", "A".repeat(400), i));
        vls1000_b.append_value(format!("{}{}", "B".repeat(900), i));
        score_b.append_value(i as f64 * 1.5);
    }
    let batch = RecordBatch::try_new(
        schema,
        vec![
            Arc::new(id_b.finish()),
            Arc::new(short_b.finish()),
            Arc::new(vls500_b.finish()),
            Arc::new(vls1000_b.finish()),
            Arc::new(score_b.finish()),
        ],
    )
    .unwrap();

    let mut meta = SavMetadata::from_arrow_schema(batch.schema().as_ref());
    meta.variable_formats
        .insert("short_str".to_string(), "A20".to_string());
    meta.variable_formats
        .insert("vls_500".to_string(), "A500".to_string());
    meta.variable_storage_widths
        .insert("vls_500".to_string(), 500);
    meta.variable_formats
        .insert("vls_1000".to_string(), "A1000".to_string());
    meta.variable_storage_widths
        .insert("vls_1000".to_string(), 1000);

    // Test all 3 compression modes
    for compression in [Compression::None, Compression::Bytecode, Compression::Zlib] {
        let mut cursor = Cursor::new(Vec::new());
        write_sav_to_writer(&mut cursor, &batch, &meta, compression, None).unwrap();

        let reader = Cursor::new(cursor.into_inner());
        let (batch2, meta2) = crate::read_sav_from_reader(reader).unwrap();

        assert_eq!(
            batch2.num_columns(),
            5,
            "VLS roundtrip ({compression:?}): expected 5 columns, got {}",
            batch2.num_columns()
        );
        assert_eq!(
            batch2.num_rows(),
            n,
            "VLS roundtrip ({compression:?}): row count mismatch"
        );
        assert_eq!(
            meta2.variable_names, meta.variable_names,
            "VLS roundtrip ({compression:?}): variable names mismatch"
        );

        // Verify VLS data survived -- check first and last rows
        let vls500_col = batch2.column(2);
        let vls500_arr = vls500_col
            .as_any()
            .downcast_ref::<StringViewArray>()
            .unwrap();
        assert!(
            vls500_arr.value(0).starts_with("AAAA"),
            "VLS 500 data corrupted ({compression:?})"
        );
        assert!(
            vls500_arr.value(0).ends_with("0"),
            "VLS 500 data corrupted ({compression:?})"
        );

        let vls1000_col = batch2.column(3);
        let vls1000_arr = vls1000_col
            .as_any()
            .downcast_ref::<StringViewArray>()
            .unwrap();
        assert!(
            vls1000_arr.value(0).starts_with("BBBB"),
            "VLS 1000 data corrupted ({compression:?})"
        );
    }
}

/// Three columns of numbers that do not pack into one byte, enough rows for several zsav blocks.
fn many_numbers(rows: usize) -> RecordBatch {
    let schema = Arc::new(Schema::new(vec![
        Field::new("a", DataType::Float64, true),
        Field::new("b", DataType::Float64, true),
        Field::new("c", DataType::Float64, true),
    ]));
    let column = |k: f64| {
        let mut builder = Float64Builder::with_capacity(rows);
        for i in 0..rows {
            match i % 11 {
                0 => builder.append_null(),
                _ => builder.append_value((i as f64) * k + 0.123_456_789),
            }
        }
        Arc::new(builder.finish()) as Arc<dyn Array>
    };
    RecordBatch::try_new(schema, vec![column(1.37), column(-0.71), column(3.0)]).unwrap()
}

#[test]
fn a_zsav_file_is_the_same_whatever_number_of_blocks_wait_before_they_are_written() {
    // blocks of 4 KiB, not the 4 MiB of a real file: 1,000 rows of three numbers make about 27 KB
    // of bytecode, so six whole blocks and a short last one
    const BLOCK: usize = 4096;
    let batch = many_numbers(1_000);
    let meta = SavMetadata::from_arrow_schema(batch.schema().as_ref());
    let layout = layout::compute_layout(&batch, &meta, encoding_rs::UTF_8).unwrap();
    let level = flate2::Compression::new(1);
    let written = |group: usize| {
        let mut cursor = Cursor::new(Vec::new());
        data::write_data_zsav_grouped(&mut cursor, &batch, &layout, level, BLOCK, group).unwrap();
        cursor.into_inner()
    };
    let everything_at_the_end = written(usize::MAX);
    // the block count is in the trailer, whose place is the second number of the header
    let at = i64::from_le_bytes(everything_at_the_end[8..16].try_into().unwrap()) as usize;
    let blocks = i32::from_le_bytes(everything_at_the_end[at + 20..at + 24].try_into().unwrap());
    assert_eq!(blocks, 7);
    for group in [1, 2, 3, 16] {
        assert!(
            written(group) == everything_at_the_end,
            "groups of {group} blocks"
        );
    }
    // and the whole file, several blocks long, reads back to the numbers that went in
    let mut file = Cursor::new(Vec::new());
    write_sav_with_block_size(&mut file, &batch, &meta, Compression::Zlib, Some(1), BLOCK).unwrap();
    let (back, _) = crate::read_sav_from_reader(Cursor::new(file.into_inner())).unwrap();
    assert_eq!(back.num_rows(), 1_000);
    let column = |b: &RecordBatch, i: usize| {
        b.column(i)
            .as_any()
            .downcast_ref::<Float64Array>()
            .unwrap()
            .clone()
    };
    for i in 0..3 {
        assert!(column(&back, i) == column(&batch, i), "column {i}");
    }
}
