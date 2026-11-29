//! A read that fails leaves what was open as it was. With a dataset active, each of the readers
//! gets a damaged or foreign file (cut short, the wrong magic, noise, a text file in the wrong
//! encoding, a file of another kind): the run ends in an error that names the file or the
//! reader, never in a panic, and the active dataset has its cases, its variables and its
//! weights and labels afterwards, nothing of the part that was read. The files are made by the
//! engine and damaged here.

use statscraft_engine::session::Session;
use std::path::{Path, PathBuf};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "statscraft-failed-reads-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const OPEN: &str = "DATA LIST LIST /a b c (F4).
BEGIN DATA
1 2 3
4 5 6
7 8 9
END DATA.
VARIABLE LABELS a 'First'.
";

fn session(dir: &Path) -> Session {
    let mut session = Session::default();
    session.set_base_dir(Some(dir.to_path_buf()));
    session
        .run(&format!("CD '{}'.\n{OPEN}", dir.display()), None)
        .expect("the open data");
    session
}

fn listing(session: &mut Session) -> String {
    let done = session
        .run("LIST.\nDISPLAY LABELS.", None)
        .expect("the data are still there");
    format!(
        "{:?}",
        done.commands
            .iter()
            .flat_map(|c| &c.tables)
            .map(|t| &t.rows)
            .collect::<Vec<_>>()
    )
}

fn good_files(dir: &Path) {
    let mut session = Session::default();
    session.set_base_dir(Some(dir.to_path_buf()));
    session
        .run(
            &format!(
                "CD '{}'.\nDATA LIST LIST /id (F4) grp (F1) score (F6.2) name (A12).
BEGIN DATA
1 1 4.5 'Ann Lee'
2 2 . 'Bob'
3 1 7.25 'Cy'
END DATA.
SAVE OUTFILE='good.sav'.
SAVE OUTFILE='good.zsav' /ZCOMPRESSED.
EXPORT OUTFILE='good.por'.
SAVE TRANSLATE OUTFILE='good.csv' /TYPE=CSV /FIELDNAMES /REPLACE.
SAVE TRANSLATE OUTFILE='good.xlsx' /TYPE=XLSX /FIELDNAMES /REPLACE.
SAVE TRANSLATE OUTFILE='good.dta' /TYPE=STATA /REPLACE.",
                dir.display()
            ),
            None,
        )
        .expect("the good files");
}

/// Damaged copies of `good`: cut at several places, wrong magic, noise, the file of another kind.
fn damaged(good: &[u8], other: &[u8]) -> Vec<(String, Vec<u8>)> {
    let len = good.len();
    let mut out: Vec<(String, Vec<u8>)> = vec![
        ("empty".into(), Vec::new()),
        ("one byte".into(), good[..1].to_vec()),
        ("another kind of file".into(), other.to_vec()),
        (
            "noise".into(),
            (0..2000u32)
                .map(|i| (i.wrapping_mul(2_654_435_761u32) >> 13) as u8)
                .collect(),
        ),
    ];
    for cut in [4, 20, 100, len / 3, len / 2, len * 2 / 3, len - 8, len - 1] {
        if cut > 0 && cut < len {
            out.push((format!("cut at {cut}"), good[..cut].to_vec()));
        }
    }
    let mut magic = good.to_vec();
    magic[..4].copy_from_slice(b"JUNK");
    out.push(("wrong magic".into(), magic));
    out
}

#[test]
fn a_failed_read_leaves_the_active_dataset_as_it_was() {
    let dir = temp_dir("files");
    good_files(&dir);
    let other = std::fs::read(dir.join("good.csv")).unwrap();
    let readers: &[(&str, &str, &str)] = &[
        ("good.sav", "damaged.sav", "GET FILE='damaged.sav'."),
        ("good.zsav", "damaged.zsav", "GET FILE='damaged.zsav'."),
        ("good.por", "damaged.por", "IMPORT FILE='damaged.por'."),
        (
            "good.xlsx",
            "damaged.xlsx",
            "GET DATA /TYPE=XLSX /FILE='damaged.xlsx' /READNAMES=ON.",
        ),
        ("good.dta", "damaged.dta", "GET STATA FILE='damaged.dta'."),
    ];
    let mut troubles = Vec::new();
    let mut session = session(&dir);
    let before = listing(&mut session);
    for (good, name, reader) in readers {
        let bytes = std::fs::read(dir.join(good)).unwrap_or_else(|e| {
            panic!(
                "{good}: {e}; the folder has {:?}",
                std::fs::read_dir(&dir)
                    .unwrap()
                    .map(|f| f.unwrap().file_name())
                    .collect::<Vec<_>>()
            )
        });
        let mut failed = 0;
        for (label, copy) in damaged(&bytes, &other) {
            std::fs::write(dir.join(name), &copy).unwrap();
            match session.run(reader, None) {
                Err(failures) => {
                    failed += 1;
                    let message = failures
                        .iter()
                        .map(|f| f.message.clone())
                        .collect::<String>();
                    if message.trim().is_empty() {
                        troubles.push(format!("{good} {label}: an error with no message"));
                    }
                    if listing(&mut session) != before {
                        troubles.push(format!("{good} {label}: the active dataset changed"));
                    }
                }
                // a damaged file that still reads is a result, and then the data are the file's:
                // put the open data back for the next one
                Ok(_) => {
                    session = self::session(&dir);
                }
            }
        }
        assert!(failed > 0, "{good}: no damaged copy failed to read");
    }
    assert!(troubles.is_empty(), "{}", troubles.join("\n"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn text_in_the_wrong_encoding_is_an_error_or_a_read_never_a_panic() {
    let dir = temp_dir("encoding");
    let mut session = session(&dir);
    let before = listing(&mut session);
    // Windows-1257 bytes read as UTF-8, UTF-8 read as UTF-16, an odd length in UTF-16, a byte
    // order mark of one with the text of another
    let files: [(&str, Vec<u8>, &str); 5] = [
        (
            "latin1 as utf8",
            b"id,name\n1,\xD5htu\n2,\xC4revus\n".to_vec(),
            "UTF8",
        ),
        (
            "utf8 as utf16",
            "id,name\n1,Õhtu\n".as_bytes().to_vec(),
            "UTF16LE",
        ),
        ("odd utf16", vec![0x69, 0x00, 0x64, 0x00, 0x2C], "UTF16LE"),
        (
            "bom of utf16, text of utf8",
            [&[0xFF, 0xFE][..], "id,name\n1,x\n".as_bytes()].concat(),
            "UTF8",
        ),
        (
            "lone surrogate",
            vec![0x00, 0xD8, 0x69, 0x00, 0x2C, 0x00],
            "UTF16LE",
        ),
    ];
    for (label, bytes, encoding) in files {
        std::fs::write(dir.join("text.csv"), &bytes).unwrap();
        let reader = format!(
            "GET DATA /TYPE=TXT /FILE='text.csv' /ENCODING='{encoding}' /DELIMITERS=',' /FIRSTCASE=2 /VARIABLES=id F4 name A12."
        );
        if session.run(&reader, None).is_err() {
            assert_eq!(listing(&mut session), before, "{label}");
        } else {
            session = self::session(&dir);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
