//! Helpers the integration tests share: reading the dictionary records of a written file.

pub fn i32_at(bytes: &[u8], o: usize) -> i32 {
    i32::from_le_bytes(bytes[o..o + 4].try_into().unwrap())
}

/// Offsets of interest in a file written by this crate, found by walking the dictionary records
/// (the same structure the reader parses).
pub struct Layout {
    /// (record offset, short name) for every type 2 record, in order.
    pub type2: Vec<(usize, String)>,
    /// (record offset, subtype, total length including the 16-byte header) for every type 7
    /// (info) record, in order.
    pub info: Vec<(usize, i32, usize)>,
    /// First byte of the data section (after the type 999 record).
    pub data_start: usize,
}

pub fn layout(bytes: &[u8]) -> Layout {
    let mut pos = 176;
    let mut type2 = Vec::new();
    let mut info = Vec::new();
    loop {
        match i32_at(bytes, pos) {
            2 => {
                let has_label = i32_at(bytes, pos + 8);
                let nmiss = i32_at(bytes, pos + 12);
                let name = String::from_utf8_lossy(&bytes[pos + 24..pos + 32])
                    .trim_end()
                    .to_string();
                type2.push((pos, name));
                pos += 32;
                if has_label == 1 {
                    let ll = i32_at(bytes, pos) as usize;
                    pos += 4 + ll.div_ceil(4) * 4;
                }
                pos += 8 * nmiss.unsigned_abs() as usize;
            }
            3 => {
                let n = i32_at(bytes, pos + 4) as usize;
                pos += 8;
                for _ in 0..n {
                    pos += 8;
                    let ll = bytes[pos] as usize;
                    pos += (ll + 1).div_ceil(8) * 8;
                }
            }
            4 => pos += 8 + 4 * i32_at(bytes, pos + 4) as usize,
            6 => pos += 8 + 80 * i32_at(bytes, pos + 4) as usize,
            7 => {
                let sub = i32_at(bytes, pos + 4);
                let sz = i32_at(bytes, pos + 8) as usize;
                let cnt = i32_at(bytes, pos + 12) as usize;
                info.push((pos, sub, 16 + sz * cnt));
                pos += 16 + sz * cnt;
            }
            999 => {
                return Layout {
                    type2,
                    info,
                    data_start: pos + 8,
                };
            }
            other => panic!("unexpected record type {other} at {pos}"),
        }
    }
}
