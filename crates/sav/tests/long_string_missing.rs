//! Missing values of string variables wider than 8 bytes (record 7, subtype 22) name the
//! variable by its long name, as the long string value labels record does; other readers match
//! that name and refuse the file otherwise. Files with the short name there still read.

use std::io::Cursor;
use std::sync::Arc;

use arrow::array::{RecordBatch, StringBuilder};
use arrow::datatypes::{DataType, Field, Schema};
use statscraft_sav::{
    Compression, MissingSpec, SavMetadata, read_sav_from_reader, write_sav_to_writer,
};

/// Two A20 variables, each with the missing value "none".
fn file() -> Vec<u8> {
    let names = ["kommentaar_vaba", "s20"];
    let schema = Arc::new(Schema::new(
        names
            .iter()
            .map(|n| Field::new(*n, DataType::Utf8, true))
            .collect::<Vec<_>>(),
    ));
    let columns = names
        .iter()
        .map(|_| {
            let mut b = StringBuilder::new();
            for v in ["fine", "none", "good"] {
                b.append_value(v);
            }
            Arc::new(b.finish()) as arrow::array::ArrayRef
        })
        .collect();
    let batch = RecordBatch::try_new(schema, columns).unwrap();
    let mut meta = SavMetadata::from_arrow_schema(batch.schema().as_ref());
    for name in names {
        meta.variable_formats.insert(name.into(), "A20".into());
        meta.variable_missing_values
            .insert(name.into(), vec![MissingSpec::StringValue("none".into())]);
    }
    let mut cursor = Cursor::new(Vec::new());
    write_sav_to_writer(&mut cursor, &batch, &meta, Compression::Bytecode, None).unwrap();
    cursor.into_inner()
}

/// The entry of the record for `name`: name length, name, one value of 8 bytes.
fn entry(name: &[u8]) -> Vec<u8> {
    let mut e = (name.len() as i32).to_le_bytes().to_vec();
    e.extend_from_slice(name);
    e.push(1);
    e.extend_from_slice(&8_i32.to_le_bytes());
    e.extend_from_slice(b"none    ");
    e
}

fn find(bytes: &[u8], part: &[u8]) -> Option<usize> {
    bytes.windows(part.len()).position(|w| w == part)
}

fn missing_of(bytes: Vec<u8>, name: &str) -> Vec<MissingSpec> {
    let (_, meta) = read_sav_from_reader(Cursor::new(bytes)).unwrap();
    meta.variable_missing_values[name].clone()
}

#[test]
fn long_string_missing_values_name_the_long_name() {
    let bytes = file();
    assert!(find(&bytes, &entry(b"kommentaar_vaba")).is_some());
    assert!(find(&bytes, &entry(b"s20")).is_some());
    for name in ["kommentaar_vaba", "s20"] {
        let found = missing_of(bytes.clone(), name);
        assert!(
            matches!(&found[..], [MissingSpec::StringValue(v)] if v == "none"),
            "{name}: {found:?}"
        );
    }
}

#[test]
fn a_short_name_in_the_record_still_reads() {
    let mut bytes = file();
    let at = find(&bytes, &entry(b"s20")).unwrap();
    // the short name of s20 is S20, of the same length
    bytes[at + 4..at + 7].copy_from_slice(b"S20");
    let found = missing_of(bytes, "s20");
    assert!(
        matches!(&found[..], [MissingSpec::StringValue(v)] if v == "none"),
        "{found:?}"
    );
}
