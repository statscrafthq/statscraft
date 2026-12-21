//! SAVE TRANSLATE to CSV, tab-delimited text, workbooks and Stata files, read back where it
//! can be.

use crate::common::{numbers, strings};
use calamine::{Data, Reader};
use statscraft_engine::session::Session;
use std::path::{Path, PathBuf};

const DATA: &str = "DATA LIST LIST /id (F2) name (A8) score (F6.2) born (ADATE10) t (F5) grp (F1).
BEGIN DATA
1 'Ann Lee' 1.5 01/02/2020 22500 1
2 'Bob, Jr' . 12/31/1999 25230 2
3 'Cy \"C\"' 2.25 02/29/2024 . 9
END DATA.
VARIABLE LABELS score 'Test score'.
VALUE LABELS grp 1 'Yes' 2 'No' 9 'Missing'.
MISSING VALUES grp (9).
FORMATS born (DATE11) t (TIME8).
";

fn temp_dir(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("statscraft-translate-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn session(dir: &Path) -> Session {
    let mut session = Session::default();
    session.set_base_dir(Some(dir.to_path_buf()));
    let source = format!("CD '{}'.\n{DATA}", dir.display());
    session
        .run(&source, None)
        .unwrap_or_else(|e| panic!("{e:?}"));
    session
}

fn run(session: &mut Session, syntax: &str) {
    session
        .run(syntax, None)
        .unwrap_or_else(|e| panic!("{syntax}: {e:?}"));
}

fn error(session: &mut Session, syntax: &str) -> String {
    session.run(syntax, None).unwrap_err()[0].message.clone()
}

fn text(path: &Path) -> String {
    String::from_utf8(std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn csv_with_names_plain_values_and_qualifiers() {
    let dir = temp_dir("csv");
    let mut s = session(&dir);
    run(
        &mut s,
        "SAVE TRANSLATE OUTFILE='plain.csv' /TYPE=CSV /FIELDNAMES.",
    );
    assert_eq!(
        text(&dir.join("plain.csv")),
        "\u{feff}id,name,score,born,t,grp\r\n\
         1,Ann Lee,1.5,01/02/2020,06:15:00,1\r\n\
         2,\"Bob, Jr\",,12/31/1999,07:00:30,2\r\n\
         3,\"Cy \"\"C\"\"\",2.25,02/29/2024,,9\r\n"
    );
    // labels, user-missing recoded, a comma decimal mark and its semicolon
    run(
        &mut s,
        "SAVE TRANSLATE OUTFILE='labels.csv' /FIELDNAMES VALUE=LABELS /CELLS=LABELS\n\
         /MISSING=RECODE /TEXTOPTIONS DECIMAL=COMMA /ENCODING='UTF8' BOM=NO.",
    );
    assert_eq!(
        text(&dir.join("labels.csv")),
        "id;name;Test score;born;t;grp\r\n\
         1;Ann Lee;1,5;01/02/2020;06:15:00;Yes\r\n\
         2;Bob, Jr;;12/31/1999;07:00:30;No\r\n\
         3;\"Cy \"\"C\"\"\";2,25;02/29/2024;;\r\n"
    );
    // REPLACE is needed to overwrite
    let message = error(&mut s, "SAVE TRANSLATE OUTFILE='plain.csv' /TYPE=CSV.");
    assert_eq!(
        message,
        "SAVE TRANSLATE: plain.csv exists; add /REPLACE to overwrite it"
    );
    // a delimiter and a qualifier of one's own
    run(
        &mut s,
        "SAVE TRANSLATE OUTFILE='plain.csv' /TYPE=CSV /REPLACE /KEEP=name id\n\
         /TEXTOPTIONS DELIMITER='|' QUALIFIER=\"'\".",
    );
    assert_eq!(
        text(&dir.join("plain.csv")),
        "\u{feff}1|Ann Lee\r\n2|Bob, Jr\r\n3|Cy \"C\"\r\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn tab_with_display_formats() {
    let dir = temp_dir("tab");
    let mut s = session(&dir);
    run(
        &mut s,
        "SAVE TRANSLATE OUTFILE='data.dat' /TYPE=TAB /TEXTOPTIONS FORMAT=VARIABLE\n\
         /ENCODING='UTF8' BOM=NO.",
    );
    assert_eq!(
        text(&dir.join("data.dat")),
        "1\tAnn Lee\t1.50\t02-JAN-2020\t06:15:00\t1\r\n\
         2\tBob, Jr\t\t31-DEC-1999\t07:00:30\t2\r\n\
         3\tCy \"C\"\t2.25\t29-FEB-2024\t\t9\r\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn keep_rename_and_unselected_cases() {
    let dir = temp_dir("subset");
    let mut s = session(&dir);
    run(
        &mut s,
        "COMPUTE f = id <> 2.\nFILTER BY f.\n\
         SAVE TRANSLATE OUTFILE='subset.csv' /TYPE=CSV /FIELDNAMES /UNSELECTED=DELETE\n\
         /RENAME=(id=key) /KEEP=grp key /ENCODING='UTF8' BOM=NO.",
    );
    // KEEP keeps the order of the dataset; the active dataset is unchanged
    assert_eq!(text(&dir.join("subset.csv")), "key,grp\r\n1,1\r\n3,9\r\n");
    let data = s.dataset().unwrap();
    assert_eq!(data.case_count(), 3);
    assert!(data.variable("id").is_ok());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn encodings_and_byte_order_marks() {
    let dir = temp_dir("encoding");
    let mut s = Session::default();
    s.set_base_dir(Some(dir.clone()));
    let source = format!(
        "CD '{}'.\nDATA LIST LIST /name (A8).\nBEGIN DATA\nJüri\nEND DATA.",
        dir.display()
    );
    run(&mut s, &source);
    run(
        &mut s,
        "SAVE TRANSLATE OUTFILE='a.csv' /TYPE=CSV /ENCODING='windows-1252' BOM=NO.",
    );
    assert_eq!(std::fs::read(dir.join("a.csv")).unwrap(), b"J\xFCri\r\n");
    run(
        &mut s,
        "SAVE TRANSLATE OUTFILE='b.csv' /TYPE=CSV /ENCODING='UTF16LE'.",
    );
    let bytes = std::fs::read(dir.join("b.csv")).unwrap();
    assert_eq!(&bytes[..6], [0xFF, 0xFE, b'J', 0, 0xFC, 0]);
    run(&mut s, "COMPUTE name = 'Ωmega'.");
    let message = error(
        &mut s,
        "SAVE TRANSLATE OUTFILE='c.csv' /TYPE=CSV /ENCODING='windows-1252'.",
    );
    assert_eq!(
        message,
        "SAVE TRANSLATE: c.csv: the data has characters that windows-1252 cannot hold; use /ENCODING='UTF8'"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_file_larger_than_a_piece_is_written_whole_and_a_failure_leaves_the_old_file() {
    let dir = temp_dir("pieces");
    let mut s = Session::default();
    s.set_base_dir(Some(dir.clone()));
    let source = format!(
        "CD '{}'.
INPUT PROGRAM.
STRING name (A12).
LOOP #i = 1 TO 90000.
COMPUTE id = #i.
COMPUTE name = CONCAT('Jüri', STRING(#i, F5)).
END CASE.
END LOOP.
END FILE.
END INPUT PROGRAM.",
        dir.display()
    );
    run(&mut s, &source);
    run(
        &mut s,
        "SAVE TRANSLATE OUTFILE='a.csv' /TYPE=CSV /ENCODING='UTF8' BOM=NO.
         SAVE TRANSLATE OUTFILE='b.csv' /TYPE=CSV /ENCODING='UTF16LE'.
         SAVE TRANSLATE OUTFILE='c.csv' /TYPE=CSV /ENCODING='windows-1257' BOM=NO.",
    );
    let lines = |letter: &str| -> String {
        (1..=90_000)
            .map(|i| format!("J{letter}ri{i:5},{i}\r\n"))
            .collect()
    };
    assert!(lines("ü").len() > 1 << 20);
    assert_eq!(
        std::fs::read(dir.join("a.csv")).unwrap(),
        lines("ü").as_bytes()
    );
    let units: Vec<u8> = lines("ü")
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(
        std::fs::read(dir.join("b.csv")).unwrap(),
        [&[0xFF, 0xFE][..], &units].concat()
    );
    let mut baltic = Vec::new();
    for i in 1..=90_000 {
        baltic.push(b'J');
        baltic.push(0xFC);
        baltic.extend(format!("ri{i:5},{i}\r\n").bytes());
    }
    assert_eq!(std::fs::read(dir.join("c.csv")).unwrap(), baltic);
    // a letter the code page lacks, after the first piece: the old file stays, no part is left
    std::fs::write(dir.join("keep.csv"), b"old").unwrap();
    run(&mut s, "IF (id = 90000) name = 'Ωmega'.");
    let message = error(
        &mut s,
        "SAVE TRANSLATE OUTFILE='keep.csv' /TYPE=CSV /ENCODING='windows-1257' /REPLACE.",
    );
    assert!(message.contains("cannot hold"), "{message}");
    assert_eq!(std::fs::read(dir.join("keep.csv")).unwrap(), b"old");
    let left: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".part"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_workbook_round_trip_keeps_numbers_dates_and_missing_values() {
    let dir = temp_dir("xlsx");
    let mut s = session(&dir);
    run(
        &mut s,
        "SAVE TRANSLATE OUTFILE='wave.xlsx' /FIELDNAMES /EXCELOPTIONS SHEET='Wave 1'.",
    );
    // system-missing is the error #NULL!, a date an Excel date
    let mut book: calamine::Xlsx<_> = calamine::open_workbook(dir.join("wave.xlsx")).unwrap();
    assert_eq!(book.sheet_names(), ["Wave 1"]);
    let range = book.worksheet_range("Wave 1").unwrap();
    assert_eq!(range.get_value((0, 2)), Some(&Data::String("score".into())));
    assert!(matches!(range.get_value((2, 2)), Some(Data::Error(_))));
    match range.get_value((1, 3)) {
        Some(Data::DateTime(d)) => assert_eq!(d.as_f64(), 43_832.0),
        other => panic!("{other:?}"),
    }
    run(&mut s, "GET DATA /TYPE=XLSX /FILE='wave.xlsx'.");
    let data = s.dataset().unwrap();
    assert_eq!(numbers(data, "id"), [Some(1.0), Some(2.0), Some(3.0)]);
    assert_eq!(strings(data, "name"), ["Ann Lee", "Bob, Jr", "Cy \"C\""]);
    assert_eq!(numbers(data, "score"), [Some(1.5), None, Some(2.25)]);
    let day = |n: f64| Some(n * 86_400.0);
    // 2020-01-02, 1999-12-31 and 2024-02-29 in days from 1582-10-14
    assert_eq!(
        numbers(data, "born"),
        [day(159_691.0), day(152_384.0), day(161_210.0)]
    );
    assert_eq!(numbers(data, "t"), [Some(22_500.0), Some(25_230.0), None]);
    assert_eq!(numbers(data, "grp"), [Some(1.0), Some(2.0), Some(9.0)]);
    let format = |name: &str| data.variable(name).unwrap().format().to_string();
    assert_eq!(format("born"), "DATE11");
    assert_eq!(format("t"), "TIME8");
    // value labels as text
    let mut s = session(&dir);
    run(
        &mut s,
        "SAVE TRANSLATE OUTFILE='labels.xlsx' /TYPE=XLSX /CELLS=LABELS /KEEP=grp.\n\
         GET DATA /TYPE=XLSX /FILE='labels.xlsx' /READNAMES=OFF.",
    );
    assert_eq!(
        strings(s.dataset().unwrap(), "V1"),
        ["Yes", "No", "Missing"]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The `tabSelected` marks in the sheets of the workbook at `path`.
fn selected_sheets(path: &Path) -> usize {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut count = 0;
    for i in 0..archive.len() {
        let mut part = archive.by_index(i).unwrap();
        if part.name().unwrap().starts_with("xl/worksheets/sheet") {
            let mut text = String::new();
            part.read_to_string(&mut text).unwrap();
            count += text.matches("tabSelected=\"1\"").count();
        }
    }
    count
}

// APPEND adds the sheet to an existing workbook and keeps what it holds: here one written
// straight with the workbook library, with shared strings, a bold font and a date format of
// its own. A sheet of the same name, case ignored, is replaced where it stands; a workbook that
// does not exist yet is made; a file that is no workbook is left alone with an error.
#[test]
fn append_adds_a_sheet_to_a_workbook_and_replaces_one_of_the_same_name() {
    let dir = temp_dir("append");
    let mut book = rust_xlsxwriter::Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Notes").unwrap();
    let bold = rust_xlsxwriter::Format::new().set_bold();
    sheet.write_string_with_format(0, 0, "kept", &bold).unwrap();
    let stamp = rust_xlsxwriter::Format::new().set_num_format("dd/mm/yyyy hh:mm");
    sheet
        .write_number_with_format(1, 0, 45_000.25, &stamp)
        .unwrap();
    book.save(dir.join("book.xlsx")).unwrap();
    let mut s = session(&dir);
    run(
        &mut s,
        "SAVE TRANSLATE OUTFILE='book.xlsx' /APPEND /FIELDNAMES /EXCELOPTIONS SHEET='Wave 1' \
         /KEEP=id name born.",
    );
    let path = dir.join("book.xlsx");
    let mut book: calamine::Xlsx<_> = calamine::open_workbook(&path).unwrap();
    assert_eq!(book.sheet_names(), ["Notes", "Wave 1"]);
    let notes = book.worksheet_range("Notes").unwrap();
    assert_eq!(notes.get_value((0, 0)), Some(&Data::String("kept".into())));
    match notes.get_value((1, 0)) {
        Some(Data::DateTime(d)) => assert_eq!(d.as_f64(), 45_000.25),
        other => panic!("{other:?}"),
    }
    let wave = book.worksheet_range("Wave 1").unwrap();
    assert_eq!(wave.get_value((0, 1)), Some(&Data::String("name".into())));
    assert_eq!(
        wave.get_value((3, 1)),
        Some(&Data::String("Cy \"C\"".into()))
    );
    match wave.get_value((1, 2)) {
        Some(Data::DateTime(d)) => assert_eq!(d.as_f64(), 43_832.0),
        other => panic!("{other:?}"),
    }
    // the added sheet is not selected along with the first, which would group them
    assert_eq!(selected_sheets(&path), 1);
    run(
        &mut s,
        "SAVE TRANSLATE OUTFILE='book.xlsx' /APPEND /EXCELOPTIONS SHEET='notes' /KEEP=score.",
    );
    let mut book: calamine::Xlsx<_> = calamine::open_workbook(&path).unwrap();
    assert_eq!(book.sheet_names(), ["notes", "Wave 1"]);
    let notes = book.worksheet_range("notes").unwrap();
    assert_eq!(notes.get_value((0, 0)), Some(&Data::Float(1.5)));
    assert!(matches!(notes.get_value((1, 0)), Some(Data::Error(_))));
    run(
        &mut s,
        "GET DATA /TYPE=XLSX /FILE='book.xlsx' /SHEET=NAME 'Wave 1'.",
    );
    assert_eq!(
        numbers(s.dataset().unwrap(), "id"),
        [Some(1.0), Some(2.0), Some(3.0)]
    );
    let mut s = session(&dir);
    run(
        &mut s,
        "SAVE TRANSLATE OUTFILE='new.xlsx' /APPEND /EXCELOPTIONS SHEET='Only'.",
    );
    let book: calamine::Xlsx<_> = calamine::open_workbook(dir.join("new.xlsx")).unwrap();
    assert_eq!(book.sheet_names(), ["Only"]);
    std::fs::write(dir.join("plain.xlsx"), "not a workbook").unwrap();
    let message = error(
        &mut s,
        "SAVE TRANSLATE OUTFILE='plain.xlsx' /APPEND /EXCELOPTIONS SHEET='x'.",
    );
    assert!(message.contains("not a workbook"), "{message}");
    assert_eq!(text(&dir.join("plain.xlsx")), "not a workbook");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn types_and_options_that_are_refused() {
    let dir = temp_dir("refused");
    let mut s = session(&dir);
    let cases = [
        (
            "SAVE TRANSLATE OUTFILE='a.sav' /TYPE=PC.",
            "SAVE TRANSLATE /TYPE=PC is not supported; write CSV, TAB, STATA, SAS /VERSION=X, DB3, DB4 or XLS /VERSION=12",
        ),
        (
            "SAVE TRANSLATE OUTFILE='a.xls' /TYPE=XLS /VERSION=8.",
            "Statscraft writes Excel 2007 and later workbooks: use /VERSION=12 and a .xlsx file",
        ),
        (
            "SAVE TRANSLATE OUTFILE='a.xlsx' /ENCODING='UTF8'.",
            "ENCODING applies to TYPE=CSV and TAB; a workbook is always Unicode",
        ),
        (
            "SAVE TRANSLATE OUTFILE='a.txt'.",
            "SAVE TRANSLATE needs /TYPE=CSV, TAB, STATA, SAS /VERSION=X, DB3, DB4 or XLS /VERSION=12",
        ),
        (
            "SAVE TRANSLATE OUTFILE='a.dta' /VERSION=3.",
            "TYPE=STATA takes /VERSION=4 to 14 (default 14)",
        ),
        (
            "SAVE TRANSLATE OUTFILE='a.dta' /TYPE=STATA /VERSION=X.",
            "TYPE=STATA takes /VERSION=4 to 14 (default 14)",
        ),
        (
            "SAVE TRANSLATE OUTFILE='a.dta' /ENCODING='klingon'.",
            "SAVE TRANSLATE: a.dta: unknown encoding klingon",
        ),
        (
            "GET STATA FILE='missing.dta' /PASSWORD='x'.",
            "unknown subcommand PASSWORD of GET STATA",
        ),
        (
            "SAVE TRANSLATE OUTFILE='a.xlsx' /APPEND.",
            "APPEND needs /EXCELOPTIONS SHEET='name' for the sheet it adds",
        ),
        (
            "SAVE TRANSLATE OUTFILE='a.csv' /APPEND /EXCELOPTIONS SHEET='x'.",
            "APPEND adds a sheet to a workbook: use /TYPE=XLS /VERSION=12 and a .xlsx file",
        ),
        (
            "SAVE TRANSLATE OUTFILE='a.xlsx' /APPEND /REPLACE /EXCELOPTIONS SHEET='x'.",
            "APPEND keeps the workbook and adds a sheet, REPLACE overwrites the file: use one of them",
        ),
        (
            "SAVE TRANSLATE OUTFILE='a.csv' /TEXTOPTIONS DELIMITER=',' DECIMAL=COMMA.",
            "the delimiter, qualifier and decimal mark must all differ",
        ),
    ];
    for (syntax, expected) in cases {
        assert_eq!(error(&mut s, syntax), expected, "{syntax}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// VERSION 4 to 7 write the formats of those releases (105, 108, 110, and 111 with
/// EDITION=SE), which GET STATA reads back; before Stata 7 names hold 8 bytes, and MAP shows
/// them so.
#[test]
fn stata_4_to_7_files_round_trip() {
    let dir = temp_dir("stata-old");
    for (version, format) in [
        ("4", 105),
        ("5", 105),
        ("6", 108),
        ("7", 110),
        ("7 /EDITION=SE", 111),
    ] {
        let mut s = session(&dir);
        run(&mut s, "RENAME VARIABLES (score=testscore).");
        let tables = s
            .run(
                &format!("SAVE TRANSLATE OUTFILE='old.dta' /VERSION={version} /MAP /REPLACE."),
                None,
            )
            .unwrap();
        let bytes = std::fs::read(dir.join("old.dta")).unwrap();
        assert_eq!(bytes[0], format, "{version}");
        let map = format!("{:?}", tables.commands[0].tables[0].rows);
        let short = version.starts_with(['4', '5', '6']);
        assert_eq!(map.contains("testscor\""), short, "{version}: {map}");
        run(&mut s, "GET STATA FILE='old.dta'.");
        let data = s.dataset().unwrap();
        let score = if short { "testscor" } else { "testscore" };
        assert_eq!(
            numbers(data, score),
            [Some(1.5), None, Some(2.25)],
            "{version}"
        );
        assert_eq!(data.variable(score).unwrap().label(), Some("Test score"));
        assert_eq!(strings(data, "name"), ["Ann Lee", "Bob, Jr", "Cy \"C\""]);
        assert_eq!(numbers(data, "grp"), [Some(1.0), Some(2.0), Some(9.0)]);
        let labels = data.variable("grp").unwrap().value_labels();
        assert_eq!(labels.len(), 3, "{version}");
        let day = |n: f64| Some(n * 86_400.0);
        assert_eq!(
            numbers(data, "born"),
            [day(159_691.0), day(152_384.0), day(161_210.0)]
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_stata_round_trip_keeps_values_labels_and_dates() {
    let dir = temp_dir("stata");
    let mut s = session(&dir);
    let tables = s
        .run(
            "SAVE TRANSLATE OUTFILE='wave.dta' /RENAME=(name=who) /MAP /DROP=t /EDITION=SE.",
            None,
        )
        .unwrap();
    let map = &tables.commands[0].tables[0];
    assert_eq!(map.title, "Variables in the file");
    assert_eq!(map.rows.len(), 6);
    run(&mut s, "GET STATA FILE='wave.dta'.");
    let data = s.dataset().unwrap();
    let names: Vec<&str> = data.variable_names().collect();
    assert_eq!(names, ["id", "who", "score", "born", "grp"]);
    assert_eq!(strings(data, "who"), ["Ann Lee", "Bob, Jr", "Cy \"C\""]);
    assert_eq!(numbers(data, "score"), [Some(1.5), None, Some(2.25)]);
    // dates come back as the same days, with the date format
    let day = |n: f64| Some(n * 86_400.0);
    assert_eq!(
        numbers(data, "born"),
        [day(159_691.0), day(152_384.0), day(161_210.0)]
    );
    assert_eq!(data.variable("born").unwrap().format(), "DATE11");
    // user-missing 9 stays a value; a Stata file has no user-missing values
    assert_eq!(numbers(data, "grp"), [Some(1.0), Some(2.0), Some(9.0)]);
    let grp = data.variable("grp").unwrap();
    assert_eq!(grp.value_labels().len(), 3);
    assert_eq!(data.variable("score").unwrap().label(), Some("Test score"));
    // MISSING=RECODE makes it system-missing; REPLACE is needed for an existing file
    let mut s = session(&dir);
    assert_eq!(
        error(&mut s, "SAVE TRANSLATE OUTFILE='wave.dta' /MISSING=RECODE."),
        "SAVE TRANSLATE: wave.dta exists; add /REPLACE to overwrite it"
    );
    run(
        &mut s,
        "SAVE TRANSLATE OUTFILE='wave.dta' /TYPE=STATA /VERSION=10 /MISSING=RECODE /REPLACE.\n\
         GET STATA FILE='wave.dta' /ENCODING='windows-1252'.",
    );
    assert_eq!(
        numbers(s.dataset().unwrap(), "grp"),
        [Some(1.0), Some(2.0), None]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
