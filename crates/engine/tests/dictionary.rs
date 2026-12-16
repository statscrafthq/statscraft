//! The dictionary commands, on made-up data.

use crate::common::{numbers, strings};
use statscraft_data::{Dataset, Value};
use statscraft_engine::Engine;
use statscraft_engine::session::{RunResult, Session};
use std::fmt::Write;

const DATA: &str = "\
DATA LIST LIST /id (F3) score (F5.1) name (A12) code (A6).
BEGIN DATA
1 10.5 Anna 12
2 20 Bob x7
3 . 'Christopher' '1,250'
END DATA.
VALUE LABELS score 10.5 'low' 20 'high'.
";

fn session() -> Session {
    let mut session = Session::default();
    run(&mut session, DATA);
    session
}

fn run(session: &mut Session, source: &str) -> RunResult {
    session
        .run(source, None)
        .unwrap_or_else(|errors| panic!("{errors:?}"))
}

#[test]
fn labels_documents_and_display_settings() {
    let mut s = session();
    run(
        &mut s,
        "ADD VALUE LABELS score 20 'top' 30 'max' / name 'Bob' 'B'.\n\
         FILE LABEL Wave 2, cleaned.\n\
         DOCUMENT First line\n  second line.\n\
         ADD DOCUMENT 'Third' ''.\n\
         VARIABLE ROLE /TARGET score /NONE id.\n\
         VARIABLE WIDTH id (4) / name (20).\n\
         VARIABLE ALIGNMENT name (CENTER).",
    );
    let data = s.dataset().unwrap();
    let labels = data.variable("score").unwrap().value_labels().to_vec();
    assert_eq!(
        labels,
        [
            (Value::Number(10.5), "low".to_string()),
            (Value::Number(20.0), "top".to_string()),
            (Value::Number(30.0), "max".to_string()),
        ]
    );
    assert_eq!(data.file_label(), Some("Wave 2, cleaned"));
    let documents = data.documents();
    assert_eq!(documents[0], "First line");
    assert_eq!(documents[1], "  second line");
    assert!(documents[2].starts_with("(Entered 20"));
    assert_eq!(documents[3..5], ["Third", ""]);
    let score = data.variable("score").unwrap();
    assert_eq!(score.role(), Some("target"));
    let name = data.variable("name").unwrap();
    assert_eq!(
        (name.display_width(), name.alignment()),
        (Some(20), Some("center"))
    );
    run(&mut s, "DROP DOCUMENTS.");
    assert!(s.dataset().unwrap().documents().is_empty());
}

// -0 is the value 0: a missing value, a value label and a data value show it as 0, and a -0
// in the data is the category 0 that a label names
#[test]
fn negative_zero_shows_as_zero_and_is_one_category_with_zero() {
    let mut s = Session::default();
    let result = run(
        &mut s,
        "DATA LIST LIST /tries (F4) wait (F6.2).\n\
         BEGIN DATA\n-0 1.5\n2 -0\n0 3\nEND DATA.\n\
         VALUE LABELS tries -0 'None' 2 'Two'.\n\
         MISSING VALUES wait (-4 THRU -0).\n\
         DISPLAY DICTIONARY.\n\
         CODEBOOK tries wait.\n\
         FREQUENCIES tries.",
    );
    let data = s.dataset().unwrap();
    assert!(numbers(data, "tries")[0].unwrap().is_sign_negative());
    let text = result.output(false, false);
    for line in [
        "| wait | 2 |  | scale | input |  | right | F7.2 | F7.2 | -4 THRU 0 |",
        "| tries | 0 | None |",
        "|  | Missing Values | -4 THRU 0 |  |  |",
        "| Valid Values | 0 | None | 2 | 66.67 |\n|  | 2 | Two | 1 | 33.33 |",
        "| Missing Values | 0 |  | 1 | 33.33 |",
        "| valid | 0 | None | 2 | 66.67 | 66.67 | 66.67 |\n\
         | valid | 2 | Two | 1 | 33.33 | 33.33 | 100 |",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert!(!text.contains("-0"), "{text}");
}

// a file can hold NaN and the infinities as data values (they are kept as stored): FREQUENCIES
// and CODEBOOK count them as system-missing, never as a value of their own
#[test]
fn values_that_are_not_finite_numbers_count_as_system_missing() {
    let mut data = Dataset::new(5);
    let values = [1.0, f64::NAN, 2.0, f64::INFINITY, 1.0];
    data.set_numeric_values("visits", values.map(Some).to_vec())
        .unwrap();
    let mut s = Session::with_dataset(Some(data));
    let result = run(
        &mut s,
        "FREQUENCIES visits.\nCODEBOOK visits /STATISTICS=COUNT PERCENT MEAN STDDEV.",
    );
    let text = result.output(false, false);
    for line in [
        "| valid | 1 |  | 2 | 40 | 66.67 | 66.67 |\n\
         | valid | 2 |  | 1 | 20 | 33.33 | 100 |\n\
         | missing |  | System | 2 | 40 |  |  |",
        "| Central Tendency and Dispersion | Mean | 1.33 |  |  |\n\
         |  | Standard Deviation | 0.58 |  |  |",
        "| Missing Values | System |  | 2 | 40 |",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert!(!text.contains("NaN") && !text.contains("inf"), "{text}");
}

#[test]
fn attributes_set_arrays_and_delete() {
    let mut s = session();
    run(
        &mut s,
        "VARIABLE ATTRIBUTE VARIABLES=id score ATTRIBUTE=Source('panel') Note[2]('two')\n\
         /VARIABLES=name ATTRIBUTE=Source('typed').\n\
         DATAFILE ATTRIBUTE ATTRIBUTE=Version('1') Rev[1]('a') Rev[3]('c').\n\
         DATAFILE ATTRIBUTE DELETE=Rev[1] Version.",
    );
    let data = s.dataset().unwrap();
    let id = data.variable("id").unwrap().attributes().to_vec();
    assert_eq!(id[0], ("Source".to_string(), vec!["panel".to_string()]));
    assert_eq!(
        id[1],
        ("Note".to_string(), vec![String::new(), "two".to_string()])
    );
    assert_eq!(
        data.attributes(),
        [("Rev".to_string(), vec![String::new(), "c".to_string()])]
    );
}

#[test]
fn alter_type_changes_widths_and_types() {
    let mut s = session();
    run(
        &mut s,
        "ALTER TYPE name (A4) code (A=AMIN + 1).\n\
         ALTER TYPE id (A3) score (F8.3).",
    );
    let data = s.dataset().unwrap();
    assert_eq!(strings(data, "name"), ["Anna", "Bob", "Chri"]);
    assert_eq!(data.variable("code").unwrap().format(), "A6");
    assert_eq!(strings(data, "id"), ["1", "2", "3"]);
    assert_eq!(data.variable("score").unwrap().format(), "F8.3");
    run(&mut s, "ALTER TYPE code (F8.0).");
    let data = s.dataset().unwrap();
    assert_eq!(numbers(data, "code"), [Some(12.0), None, Some(1250.0)]);
    // an input format limits the change: score is numeric, so A=A2 leaves it alone
    run(&mut s, "ALTER TYPE score name (A=A2).");
    let data = s.dataset().unwrap();
    assert_eq!(strings(data, "name"), ["An", "Bo", "Ch"]);
    assert_eq!(data.variable("score").unwrap().format(), "F8.3");
}

// A string becomes a date or a number in the format named, read the way DATA LIST reads that
// format; a blank field, an impossible date and text that does not fit become system-missing.
#[test]
fn alter_type_reads_strings_as_dates_and_numbers() {
    let mut s = Session::default();
    run(
        &mut s,
        "DATA LIST LIST /d1 (A13) d2 (A12) d3 (A12) d4 (A12) m (A12) e (A8) p (A8).\n\
         BEGIN DATA\n\
         17-Mar-1993 02/14/1996 21.09.2011 2004/06/30 '$7,845.25' 2.75E3 8.4%\n\
         '' 19/45/1998 'x' 2005/13/01 abc 1E 5\n\
         END DATA.\n\
         ALTER TYPE d1 (A13 = DATE12).\n\
         ALTER TYPE d2 (A12 = ADATE12) d3 (A12 = EDATE12) d4 (SDATE12).\n\
         ALTER TYPE m (DOLLAR12.2) e (E8) p (PCT8.1).\n\
         COMPUTE ref1 = DATE.DMY(17, 3, 1993).\n\
         COMPUTE ref2 = DATE.DMY(14, 2, 1996).\n\
         COMPUTE ref3 = DATE.DMY(21, 9, 2011).\n\
         COMPUTE ref4 = DATE.DMY(30, 6, 2004).",
    );
    let data = s.dataset().unwrap();
    let at = |name: &str| numbers(data, name);
    // the formats are the new ones
    for (name, format) in [
        ("d1", "DATE12"),
        ("d2", "ADATE12"),
        ("d3", "EDATE12"),
        ("d4", "SDATE12"),
    ] {
        assert_eq!(data.variable(name).unwrap().format(), format, "{name}");
    }
    for (name, reference) in [
        ("d1", "ref1"),
        ("d2", "ref2"),
        ("d3", "ref3"),
        ("d4", "ref4"),
    ] {
        assert_eq!(at(name)[0], at(reference)[0], "{name}");
        assert!(at(name)[0].is_some(), "{name}");
        // the second case holds a blank or a value that is no date
        assert!(at(name)[1].is_none(), "{name} second case");
    }
    // $7,845.25, 2.75E3 and 8.4%
    assert_eq!(at("m")[0], Some(7845.25));
    assert_eq!(at("e")[0], Some(2750.0));
    assert_eq!(at("p")[0], Some(8.4));
    assert_eq!(at("m")[1], None);
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("statscraft-dict-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const SELECTION_DATA: &str = "\
DATA LIST LIST /id (F3) gate (F2) depth (F7.2) spare (F2).
BEGIN DATA
43 1 31 2
19 0 17 2
87 . 28 3
27 -2 44 3
64 9 12 4
52 1 25 4
END DATA.
FORMATS depth (F7.2).
MISSING VALUES gate (9) depth (28).
VARIABLE LABELS depth 'Water depth'.
VALUE LABELS depth 31 'Above mark'.
ADD DOCUMENT 'Gauge calibration'.
";

const SELECTION_WRITERS: [(&str, &str, &str); 4] = [
    ("SAVE CODEPAGE", "cp.sav", "/ENCODING='1252'"),
    (
        "SAVE TRANSLATE",
        "levels.csv",
        "/TYPE=CSV /FIELDNAMES /ENCODING='UTF8' BOM=NO",
    ),
    ("EXPORT", "levels.por", ""),
    ("SAV", "levels.sav", ""),
];

fn assert_selected_files(
    tag: &str,
    selection: &str,
    option: &str,
    columns: &str,
    expected: &[(i32, i32)],
) {
    let dir = temp_dir(tag);
    for (writer, name, extra) in SELECTION_WRITERS {
        let mut session = Session::default();
        session.set_work_dir(dir.clone()).unwrap();
        run(&mut session, SELECTION_DATA);
        run(&mut session, selection);
        let filter = session
            .dataset()
            .unwrap()
            .filter_variable()
            .map(str::to_string);
        let source = format!("{writer} OUTFILE='{name}' {extra} {option} {columns}.");
        session
            .run(&source, None)
            .unwrap_or_else(|errors| panic!("{source}: {errors:?}"));

        let path = dir.join(name);
        if name.ends_with(".csv") {
            let file = std::fs::read_to_string(path).unwrap();
            let mut wanted = String::from("id,depth\r\n");
            for (id, depth) in expected {
                write!(wanted, "{id},{depth}\r\n").unwrap();
            }
            assert_eq!(file, wanted, "{source}");
        } else {
            let saved = if name.ends_with(".por") {
                Dataset::read_por(path).unwrap()
            } else {
                Dataset::read_sav(path).unwrap()
            };
            assert_eq!(saved.case_count(), expected.len(), "{source}");
            assert_eq!(
                saved
                    .variable_names()
                    .map(str::to_ascii_lowercase)
                    .collect::<Vec<_>>(),
                ["id", "depth"],
                "{source}"
            );
            for (variable, index) in [("id", 0), ("depth", 1)] {
                let values: Vec<_> = expected
                    .iter()
                    .map(|&(id, depth)| Some(f64::from([id, depth][index])))
                    .collect();
                assert_eq!(numbers(&saved, variable), values, "{source}");
            }
            let depth = saved.variable("depth").unwrap();
            assert_eq!(depth.label(), Some("Water depth"), "{source}");
            assert_eq!(depth.format(), "F7.2", "{source}");
            assert_eq!(
                depth.value_labels(),
                [(Value::Number(31.0), "Above mark".into())]
            );
            assert!(depth.is_user_missing(28.0), "{source}");
            assert_eq!(
                saved.documents().first().map(String::as_str),
                Some("Gauge calibration")
            );
        }
        let data = session.dataset().unwrap();
        assert_eq!(data.case_count(), 6, "{source}");
        assert_eq!(
            numbers(data, "id"),
            [43.0, 19.0, 87.0, 27.0, 64.0, 52.0].map(Some)
        );
        assert_eq!(
            data.variable_names().collect::<Vec<_>>(),
            ["id", "gate", "depth", "spare"]
        );
        assert_eq!(data.filter_variable(), filter.as_deref());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unselected_delete_exports_the_filter_selection_before_keep() {
    assert_selected_files(
        "unselected-filter",
        "USE 2 THRU 4.\nFILTER BY gate.",
        "/UNS=DEL",
        "/KEEP=id depth",
        &[(43, 31), (27, 44), (52, 25)],
    );
}

#[test]
fn unselected_delete_exports_the_use_selection_before_drop() {
    for (tag, selection, rows) in [
        (
            "closed",
            "FILTER BY gate.\nUSE 2 THRU 4.",
            &[(19, 17), (87, 28), (27, 44)][..],
        ),
        ("start", "USE THRU 2.", &[(43, 31), (19, 17)][..]),
        ("end", "USE 5.", &[(64, 12), (52, 25)][..]),
        ("overshoot", "USE 5 THRU 20.", &[(64, 12), (52, 25)][..]),
        (
            "all",
            "USE ALL.",
            &[(43, 31), (19, 17), (87, 28), (27, 44), (64, 12), (52, 25)][..],
        ),
    ] {
        assert_selected_files(
            tag,
            selection,
            "/UNSELECTED=DELETE",
            "/DROP=gate spare",
            rows,
        );
    }
}

#[test]
fn unselected_retain_exports_all_cases() {
    for (tag, selection, option) in [
        ("unselected-default", "FILTER BY gate.", ""),
        ("unselected-bare", "USE 2 THRU 4.", "/UNSELECTED"),
        ("unselected-retain", "USE 90 THRU 91.", "/UNS=RET"),
    ] {
        assert_selected_files(
            tag,
            selection,
            option,
            "/KEEP=id depth",
            &[(43, 31), (19, 17), (87, 28), (27, 44), (64, 12), (52, 25)],
        );
    }
}

#[test]
fn unselected_missing_value_never_creates_or_replaces_a_file() {
    let dir = temp_dir("unselected-missing-value");
    let mut session = Session::default();
    session.set_work_dir(dir.clone()).unwrap();
    run(&mut session, SELECTION_DATA);
    run(&mut session, "FILTER BY gate.");
    for (writer, name, extra) in SELECTION_WRITERS {
        let path = dir.join(name);
        let replace = if name.ends_with(".csv") {
            "/REPLACE"
        } else {
            ""
        };
        let original = b"existing output for a different selection";
        for option in ["/UNSELECTED=", "/UNSELECTED= /KEEP=id"] {
            let source = format!("{writer} OUTFILE='{name}' {extra} {replace} {option}.");
            let result = session.run(&source, None);
            assert!(!path.exists(), "{source} created a file");
            let errors = result.unwrap_err();
            assert_eq!(errors[0].expected, ["RETAIN", "DELETE"], "{source}");

            std::fs::write(&path, original).unwrap();
            let result = session.run(&source, None);
            assert_eq!(std::fs::read(&path).unwrap(), original, "{source}");
            let errors = result.unwrap_err();
            assert_eq!(errors[0].expected, ["RETAIN", "DELETE"], "{source}");
            std::fs::remove_file(&path).unwrap();
        }
    }
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn repeated_save_unselected_never_creates_or_replaces_a_file() {
    let dir = temp_dir("save-unselected-repeated");
    let path = dir.join("readings.sav");
    let mut session = Session::default();
    session.set_work_dir(dir.clone()).unwrap();
    run(&mut session, SELECTION_DATA);
    run(&mut session, "FILTER BY gate.");
    let original = b"existing output for a different selection";
    for options in ["/UNSELECTED=DELETE /UNSELECTED", "/UNS /UNSELECTED DEL"] {
        let source = format!("SAVE OUT='readings.sav' {options}.");
        let result = session.run(&source, None);
        assert!(!path.exists(), "{source} created a file");
        assert!(result.unwrap_err()[0].message.contains("given only once"));

        std::fs::write(&path, original).unwrap();
        let result = session.run(&source, None);
        assert_eq!(std::fs::read(&path).unwrap(), original, "{source}");
        assert!(result.unwrap_err()[0].message.contains("given only once"));
        std::fs::remove_file(&path).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn unselected_delete_reports_a_use_range_without_cases_before_writing() {
    let dir = temp_dir("unselected-no-range");
    for (writer, name, extra) in SELECTION_WRITERS {
        let mut session = Session::default();
        session.set_work_dir(dir.clone()).unwrap();
        run(&mut session, SELECTION_DATA);
        let source = format!("{writer} OUTFILE='{name}' {extra} /UNSELECTED=DELETE.");
        for (selection, message) in [
            ("USE 90 THRU 91.", "USE range 90 THRU 91 holds no case"),
            (
                "COMPUTE year_ = 2024.\nUSE YEAR 2023.",
                "no case is at or after YEAR 2023",
            ),
        ] {
            run(&mut session, selection);
            let errors = session.run(&source, None).unwrap_err();
            assert!(errors[0].message.contains(message), "{errors:?}");
            assert!(!dir.join(name).exists(), "{source}");
            assert_eq!(session.dataset().unwrap().case_count(), 6, "{source}");
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn save_changes_permissions_only_when_sav_serialization_succeeds() {
    let dir = temp_dir("save-mode");
    let path = dir.join("sounding.sav");
    let mut session = Session::default();
    session.set_work_dir(dir.clone()).unwrap();
    run(&mut session, SELECTION_DATA);
    run(&mut session, "FILTER BY gate.");
    run(
        &mut session,
        "SAV OUT='sounding.sav' /VER=3 /PASS PASS=NONE /PER=REA /UNS=DEL.",
    );
    assert!(std::fs::metadata(&path).unwrap().permissions().readonly());
    let saved = Dataset::read_sav(&path).unwrap();
    assert_eq!(numbers(&saved, "id"), [43.0, 27.0, 52.0].map(Some));

    let mut bad = saved.clone();
    bad.set_encoding("Windows-1252").unwrap();
    bad.set_documents(vec!["Measurement 水".into()]);
    let mut failing = Session::with_dataset(Some(bad));
    failing.set_work_dir(dir.clone()).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions();
    let errors = failing
        .run("SAVE OUT='sounding.sav' /PERMISSIONS=WRITEABLE.", None)
        .unwrap_err();
    assert!(errors[0].message.contains("encod"), "{errors:?}");
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(std::fs::metadata(&path).unwrap().permissions(), mode);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);

    #[cfg(unix)]
    let alias = {
        std::os::unix::fs::symlink("sounding.sav", dir.join("alias.sav")).unwrap();
        "alias.sav"
    };
    #[cfg(not(unix))]
    let alias = "sounding.sav";
    run(
        &mut session,
        &format!("FILE HANDLE target /NAME='{alias}'."),
    );
    run(&mut session, "SAVE OUT=target /PERMISSIONS=WRITEABLE.");
    #[cfg(unix)]
    assert!(
        std::fs::symlink_metadata(dir.join(alias))
            .unwrap()
            .is_symlink()
    );
    assert!(!std::fs::metadata(&path).unwrap().permissions().readonly());
    assert_eq!(Dataset::read_sav(&path).unwrap().case_count(), 6);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sort_cases_outfile_saves_all_sorted_rows_and_reports_document_loss() {
    let dir = temp_dir("sort-outfile");
    let mut session = Session::default();
    session.set_work_dir(dir.clone()).unwrap();
    run(&mut session, SELECTION_DATA);
    let mut data = session.dataset().unwrap().clone();
    data.set_documents(vec![format!("{}note", " ".repeat(81))]);
    let mut session = Session::with_dataset(Some(data));
    session.set_work_dir(dir.clone()).unwrap();
    run(
        &mut session,
        "FILTER BY gate.\nFILE HANDLE ranked /NAME='ranked.sav'.",
    );
    let output = run(
        &mut session,
        "SORT CASES id (D) /OUT='unused.sav' /OUT=ranked /PASS PASSWORD=NONE.",
    );
    assert!(!dir.join("unused.sav").exists());
    let expected = [87.0, 64.0, 52.0, 43.0, 27.0, 19.0].map(Some);
    assert_eq!(numbers(session.dataset().unwrap(), "id"), expected);
    assert_eq!(
        numbers(&Dataset::read_sav(dir.join("ranked.sav")).unwrap(), "id"),
        expected
    );
    let warnings = &output.commands.last().unwrap().warnings;
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("padding"), "{warnings:?}");
    let path = dir.join("ranked.sav");
    let original = std::fs::read(&path).unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions();
    let mut invalid = session.dataset().unwrap().clone();
    invalid.set_encoding("Windows-1252").unwrap();
    invalid.set_file_label(Some("Station 水"));
    let mut invalid = Session::with_dataset(Some(invalid));
    invalid.set_work_dir(dir.clone()).unwrap();
    let errors = invalid
        .run("SORT CASES id /OUT='ranked.sav'.", None)
        .unwrap_err();
    assert!(errors[0].message.contains("encod"), "{errors:?}");
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert_eq!(std::fs::metadata(&path).unwrap().permissions(), mode);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn failed_sort_outfile_keeps_order_split_and_use_after_the_data_pass() {
    let dir = temp_dir("failed-sort-state");
    let mut engine = Engine::with_dataset(None);
    engine.work_dir = Some(dir.clone());
    let execute = |engine: &mut Engine, syntax: &str| {
        let (commands, errors) = statscraft_syntax::parse(syntax);
        assert!(errors.is_empty(), "{errors:?}");
        for parsed in commands {
            engine.execute(&parsed.command)?;
        }
        Ok::<(), statscraft_engine::Error>(())
    };
    execute(&mut engine, SELECTION_DATA).unwrap();
    execute(
        &mut engine,
        "SPLIT FILE LAYERED BY spare.\nUSE 2 THRU 4.\nPRINT /id.\nCOMPUTE id = id + 1.",
    )
    .unwrap();
    let error = execute(
        &mut engine,
        "SORT CASES id (D) /OUTFILE='absent/levels.sav' INDEX=YES.",
    )
    .unwrap_err();
    assert!(error.0.contains("absent"), "{error}");
    let original = [44.0, 20.0, 88.0, 28.0, 65.0, 53.0].map(Some);
    let data = engine.dataset().unwrap();
    assert_eq!(numbers(data, "id"), original);
    assert_eq!(data.split_file().unwrap().variables, ["spare"]);
    assert!(engine.warnings().is_empty(), "{:?}", engine.warnings());
    assert!(!dir.join("absent").exists());
    execute(
        &mut engine,
        "SAVE OUTFILE='selected.sav' /UNSELECTED=DELETE.",
    )
    .unwrap();
    let selected = Dataset::read_sav(dir.join("selected.sav")).unwrap();
    assert_eq!(numbers(&selected, "id"), [20.0, 88.0, 28.0].map(Some));

    execute(&mut engine, "SORT CASES id (D) /OUTFILE='levels.sav'.").unwrap();
    let sorted = [88.0, 65.0, 53.0, 44.0, 28.0, 20.0].map(Some);
    let data = engine.dataset().unwrap();
    assert_eq!(numbers(data, "id"), sorted);
    assert!(data.split_file().is_none());
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("turns SPLIT FILE off"))
    );
    assert_eq!(
        numbers(&Dataset::read_sav(dir.join("levels.sav")).unwrap(), "id"),
        sorted
    );
    execute(
        &mut engine,
        "SAVE OUTFILE='after-sort.sav' /UNSELECTED=DELETE.",
    )
    .unwrap();
    let after = Dataset::read_sav(dir.join("after-sort.sav")).unwrap();
    assert_eq!(numbers(&after, "id"), sorted);

    let mut session = Session::with_dataset(Some(after));
    session.set_work_dir(dir.clone()).unwrap();
    let errors = session
        .run("SORT CASES id /OUTFILE='absent/levels.sav'.", None)
        .unwrap_err();
    assert!(
        session
            .stopped_result(errors)
            .unwrap()
            .saved_data_files
            .is_empty()
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unselected_delete_keeps_sav_document_warnings() {
    let dir = temp_dir("unselected-document-warning");
    for (writer, name, extra) in &SELECTION_WRITERS {
        if !name.ends_with(".sav") {
            continue;
        }
        let mut data = Dataset::new(2);
        data.set_numeric_values("load", vec![Some(34.0), Some(57.0)])
            .unwrap();
        data.set_documents(vec![format!("a{}z", " ".repeat(81))]);
        let mut session = Session::with_dataset(Some(data));
        session.set_work_dir(dir.clone()).unwrap();
        let result = run(
            &mut session,
            &format!("USE THRU 1.\n{writer} OUTFILE='{name}' {extra} /UNSELECTED=DELETE."),
        );
        let warnings = &result.commands.last().unwrap().warnings;
        assert_eq!(warnings.len(), 1, "{writer}: {warnings:?}");
        assert!(warnings[0].contains("padding"), "{writer}: {warnings:?}");
        let saved = Dataset::read_sav(dir.join(name)).unwrap();
        assert_eq!(numbers(&saved, "load"), [Some(34.0)]);
        assert_eq!(
            numbers(session.dataset().unwrap(), "load"),
            [Some(34.0), Some(57.0)]
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sav_commands_warn_once_for_unrepresentable_document_spacing() {
    let dir = temp_dir("document-spacing");
    for (command, encoding, execute, first, second, fit) in [
        ("SAVE", "", "", "b", "d", 79),
        ("XSAVE", "", "\nEXECUTE.", "b", "d", 79),
        ("XSA", "", "", "b", "d", 79),
        (
            "SAVE CODEPAGE",
            " /ENCODING='ISO-2022-JP'",
            "",
            "波",
            "航",
            72,
        ),
    ] {
        let mut data = Dataset::new(1);
        data.set_numeric_values("load", vec![Some(43.0)]).unwrap();
        data.set_documents(vec![
            format!("a{}{first}", " ".repeat(81)),
            format!("c{}{second}", " ".repeat(84)),
            "end of notes".into(),
        ]);
        let continuation = |text| format!("{}{text}", " ".repeat(fit));
        let file = dir.join(format!("{}.sav", command.replace(' ', "-")));
        let source = format!("{command} OUT='{}'{encoding}.{execute}", file.display());
        let result = run(&mut Session::with_dataset(Some(data)), &source);
        let warnings: Vec<_> = result.commands.iter().flat_map(|c| &c.warnings).collect();
        let saved = Dataset::read_sav(&file).unwrap();
        assert_eq!(warnings.len(), 1, "{source}: {warnings:?}");
        assert!(warnings[0].contains("padding"), "{warnings:?}");
        assert_eq!(
            saved.documents(),
            [
                "a",
                "",
                &continuation(first),
                "c",
                "",
                &continuation(second),
                "end of notes"
            ]
        );
        assert_eq!(numbers(&saved, "load"), [Some(43.0)]);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sav_commands_warn_once_for_unrepresentable_leading_document_spaces() {
    let dir = temp_dir("document-leading-spaces");
    for (command, encoding, glyph, fit) in [
        ("SAVE", "", "a", 79),
        ("SAVE CODEPAGE", " /ENCODING='ISO-2022-JP'", "波", 72),
    ] {
        let file = dir.join(format!("{}.sav", command.replace(' ', "-")));
        let continuation = format!("{}{glyph}", " ".repeat(fit));
        let mut data = Dataset::new(1);
        data.set_numeric_values("load", vec![Some(67.0)]).unwrap();
        data.set_documents(vec![
            format!("  {continuation}"),
            format!("     {continuation}"),
            continuation.clone(),
        ]);
        let source = format!("{command} OUT='{}'{encoding}.", file.display());
        let result = run(&mut Session::with_dataset(Some(data)), &source);
        let warnings: Vec<_> = result.commands.iter().flat_map(|c| &c.warnings).collect();
        let saved = Dataset::read_sav(&file).unwrap();
        assert_eq!(warnings.len(), 1, "{source}: {warnings:?}");
        assert!(warnings[0].contains("padding"), "{warnings:?}");
        assert_eq!(
            saved.documents(),
            ["", &continuation, "", &continuation, &continuation]
        );
        assert_eq!(numbers(&saved, "load"), [Some(67.0)]);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn sav_commands_allow_blank_lines_padding_and_representable_document_spacing() {
    let dir = temp_dir("document-padding");
    for (encoding, glyph, fit) in [("UTF-8", "🧭", 76), ("ISO-2022-JP", "波", 72)] {
        let file = dir.join(format!("{encoding}.sav"));
        let mut data = Dataset::new(1);
        data.set_numeric_values("load", vec![Some(59.0)]).unwrap();
        let continuation = format!("{}{glyph}", " ".repeat(fit));
        data.set_documents(vec![
            String::new(),
            " ".repeat(81),
            format!("padding{}", " ".repeat(81)),
            format!("n{continuation}"),
        ]);
        let source = format!(
            "SAVE CODEPAGE OUT='{}' /ENCODING='{encoding}'.",
            file.display()
        );
        let result = run(&mut Session::with_dataset(Some(data)), &source);
        let warnings: Vec<_> = result.commands.iter().flat_map(|c| &c.warnings).collect();
        assert!(warnings.is_empty(), "{encoding}: {warnings:?}");
        let saved = Dataset::read_sav(&file).unwrap();
        assert_eq!(
            saved.documents(),
            ["", "", "", "padding", "", "", "n", &continuation]
        );
        assert_eq!(numbers(&saved, "load"), [Some(59.0)]);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn scratch_file_rename_refuses_to_write_or_load_the_changed_dictionary() {
    let dir = temp_dir("scratch-file-rename");
    let input = dir.join("readings.sav");
    let output = dir.join("renamed.sav");
    let mut s = session();
    s.dataset().unwrap().write_sav(&input).unwrap();
    let save = s.run(
        &format!("SAVE OUTFILE='{}' /REN=(score=#held).", output.display()),
        None,
    );
    let get = s.run(
        &format!("GET FILE='{}' /REN=(score=#held).", input.display()),
        None,
    );
    let wrote_file = output.exists();
    std::fs::remove_dir_all(&dir).unwrap();

    for result in [save, get] {
        let errors = result.unwrap_err();
        assert!(errors[0].message.contains("#held"), "{errors:?}");
        assert!(errors[0].message.contains("scratch"), "{errors:?}");
    }
    assert!(!wrote_file);
    assert_eq!(
        numbers(s.dataset().unwrap(), "score"),
        [Some(10.5), Some(20.0), None]
    );
}

#[test]
fn save_and_get_keep_drop_and_rename_and_apply_dictionary() {
    let dir = temp_dir("files");
    let path = |f: &str| dir.join(f).to_string_lossy().into_owned();
    let mut s = session();
    run(
        &mut s,
        &format!(
            "VARIABLE LABELS score 'Test score'.\n\
             MISSING VALUES score (99).\n\
             SAVE OUTFILE='{}' /DROP=code /RENAME=(score = points) /KEEP=points ALL.",
            path("a.sav")
        ),
    );
    // the active dataset stays as it was
    assert_eq!(s.dataset().unwrap().variable_count(), 4);
    let saved = Dataset::read_sav(path("a.sav")).unwrap();
    let names: Vec<&str> = saved.variable_names().collect();
    assert_eq!(names, ["points", "id", "name"]);
    run(
        &mut s,
        &format!("GET FILE='{}' /KEEP=id points.", path("a.sav")),
    );
    let names: Vec<String> = s
        .dataset()
        .unwrap()
        .variable_names()
        .map(str::to_string)
        .collect();
    assert_eq!(names, ["id", "points"]);
    // the dictionary of a.sav goes onto a dataset without labels
    run(
        &mut s,
        &format!(
            "DATA LIST LIST /points id.\nBEGIN DATA\n1 2\nEND DATA.\n\
             APPLY DICTIONARY FROM '{}' /VARINFO VARLABEL MISSING.",
            path("a.sav")
        ),
    );
    let points = s.dataset().unwrap().variable("points").unwrap();
    assert_eq!(points.label(), Some("Test score"));
    assert!(points.value_labels().is_empty());
    assert_eq!(
        *points.missing_values(),
        statscraft_data::MissingValues::Numbers(vec![99.0])
    );
    // one source variable onto several targets
    run(
        &mut s,
        "VALUE LABELS points 1 'one'.\nAPPLY DICTIONARY FROM * /SOURCE VARIABLES=points /TARGET VARIABLES=id.",
    );
    let id = s.dataset().unwrap().variable("id").unwrap();
    assert_eq!(id.value_labels(), [(Value::Number(1.0), "one".to_string())]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn alter_type_amin_adds_a_percentage_of_the_width() {
    let mut s = session();
    // the longest code is 5 bytes; 50 percent of it, 2.5, rounds to 3
    run(&mut s, "ALTER TYPE code (A=AMIN + 50%) name (AMIN).");
    let data = s.dataset().unwrap();
    assert_eq!(data.variable("code").unwrap().format(), "A8");
    assert_eq!(data.variable("name").unwrap().format(), "A11");
}

#[test]
fn apply_dictionary_newvars_adds_the_missing_variables() {
    let dir = temp_dir("newvars");
    let file = dir.join("dict.sav").to_string_lossy().into_owned();
    let mut s = session();
    run(
        &mut s,
        &format!(
            "VARIABLE LABELS name 'First name'.\nDATASET NAME full.\nSAVE OUTFILE='{file}'.\n\
             DATA LIST LIST /id.\nBEGIN DATA\n7\n8\nEND DATA.\n\
             APPLY DICTIONARY FROM full /NEWVARS."
        ),
    );
    let data = s.dataset().unwrap();
    let names: Vec<&str> = data.variable_names().collect();
    assert_eq!(names, ["id", "score", "name", "code"]);
    assert_eq!(numbers(data, "score"), [None, None]);
    assert_eq!(strings(data, "name"), ["", ""]);
    let name = data.variable("name").unwrap();
    assert_eq!((name.format(), name.label()), ("A12", Some("First name")));
    // id kept its own type and values; the source's format came onto it
    assert_eq!(numbers(data, "id"), [Some(7.0), Some(8.0)]);
    assert_eq!(data.variable("id").unwrap().format(), "F3.0");
    // without an active dataset NEWVARS makes one with the variables and no cases
    let mut empty = Session::default();
    run(
        &mut empty,
        &format!("APPLY DICTIONARY FROM '{file}' /NEWVARS."),
    );
    let data = empty.dataset().unwrap();
    assert_eq!((data.case_count(), data.variable_count()), (0, 4));
    assert_eq!(
        data.variable("score").unwrap().value_labels()[0].1,
        "low".to_string()
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn apply_dictionary_newvars_can_fill_one_to_many_targets() {
    let mut s = session();
    run(
        &mut s,
        "MISSING VALUES score (42).\nVARIABLE LABELS score 'Indicator'.\n\
         APPLY DICTIONARY FROM * /SOURCE VARIABLES=score /TARGET VARIABLES=id estimate /NEWVARS.\n\
         APPLY DICTIONARY FROM * /SOURCE VARIABLES=name /TARGET VARIABLES=borrower /NEWVARS.",
    );
    let data = s.dataset().unwrap();
    assert_eq!(numbers(data, "id"), [1.0, 2.0, 3.0].map(Some));
    assert_eq!(numbers(data, "estimate"), [None; 3]);
    assert_eq!(strings(data, "borrower"), [""; 3]);
    let estimate = data.variable("estimate").unwrap();
    let score = data.variable("score").unwrap();
    assert_eq!(estimate.label(), Some("Indicator"));
    assert_eq!(estimate.format(), score.format());
    assert_eq!(estimate.value_labels(), score.value_labels());
    assert!(estimate.is_user_missing(42.0));
    assert_eq!(data.variable("borrower").unwrap().string_width(), Some(12));

    let before = data.clone();
    assert!(
        s.run(
            "APPLY DICTIONARY FROM * /SOURCE VARIABLES=id score /TARGET VARIABLES=z /NEWVARS.",
            None,
        )
        .is_err()
    );
    assert!(s.dataset().unwrap() == &before);
}

#[test]
fn display_only_lists_scratch_variables_when_requested() {
    use statscraft_engine::Cell;
    let mut s = session();
    let result = run(
        &mut s,
        "COMPUTE #trial = 31.\nCOMPUTE computed = id + 40.\nDISPLAY NAMES.\n\
         DISPLAY INDEX /VARIABLES=ALL.\nDISPLAY INDEX /VARIABLES=#trial computed.\nDISPLAY SCRATCH.",
    );
    let rows = |index: usize| &result.commands[index].tables[0].rows;
    let name = |value: &str| Cell::Text(value.into());
    assert_eq!(
        rows(2).iter().flatten().collect::<Vec<_>>(),
        [
            &name("id"),
            &name("score"),
            &name("name"),
            &name("code"),
            &name("computed")
        ]
    );
    assert_eq!(
        rows(3).last().unwrap(),
        &[name("computed"), Cell::Number(5.0)]
    );
    assert_eq!(rows(3).len(), 5);
    assert_eq!(
        rows(4),
        &[
            vec![name("#trial"), Cell::Number(1.0)],
            vec![name("computed"), Cell::Number(5.0)],
        ]
    );
    assert_eq!(rows(5), &[vec![name("#trial")]]);
}

#[test]
fn malformed_save_version_leaves_destinations_alone() {
    let dir = temp_dir("missing-save-version");
    let mut s = session();
    s.set_work_dir(dir.clone()).unwrap();
    run(&mut s, "SAVE OUT='current.sav' /VERSION.");
    let current = dir.join("current.sav");
    let bytes = std::fs::read(&current).unwrap();
    for (name, args) in [
        ("current.sav", "/VERSION="),
        ("absent.sav", "/VER= /KEEP=all"),
    ] {
        let error = s
            .run(&format!("SAVE OUT='{name}' {args}."), None)
            .unwrap_err();
        assert_eq!(error[0].kind, "syntax", "{error:?}");
    }
    assert_eq!(std::fs::read(current).unwrap(), bytes);
    assert!(!dir.join("absent.sav").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn dictionary_reads_quoted_dates_and_time_ranges() {
    let mut s = Session::default();
    run(
        &mut s,
        "DATA LIST LIST /day stamp clock (F20) text (A14).\nBEGIN DATA\n0 0 0 marker\nEND DATA.\n\
         FORMATS day (DATE11) stamp (DATETIME23) clock (TIME8).\n\
         VALUE LABELS=day '24-MAR-2015' 'Deployment' / text '24-MAR-2015' 'As written'.\n\
         ADD VALUE LABELS=stamp '24-MAR-2015 02:15:00' 'Turn'.\n\
         MISSING VALUES day ('24-MAR-2015' THRU '26-MAR-2015', '20-MAR-2015')\n\
           / clock (LOWEST THRU '2:15:00').",
    );
    let data = s.dataset().unwrap();
    let midnight = 13_646_534_400.0;
    let day = data.variable("day").unwrap();
    assert_eq!(
        day.value_labels(),
        [(Value::Number(midnight), "Deployment".into())]
    );
    assert!(day.is_user_missing(midnight + 2.0 * 86_400.0));
    assert!(!day.is_user_missing(midnight - 1.0));
    assert!(day.is_user_missing(midnight - 4.0 * 86_400.0));
    assert_eq!(
        data.variable("stamp").unwrap().value_labels(),
        [(Value::Number(midnight + 8100.0), "Turn".into())]
    );
    assert_eq!(
        data.variable("text").unwrap().value_labels(),
        [(Value::String("24-MAR-2015".into()), "As written".into())]
    );
    assert!(data.variable("clock").unwrap().is_user_missing(8100.0));
    assert!(!data.variable("clock").unwrap().is_user_missing(8101.0));
    let before = data.clone();
    let errors = s
        .run("MISSING VALUES day ('after the storm' THRU HIGHEST).", None)
        .unwrap_err();
    assert!(errors[0].message.contains("DATE11"), "{errors:?}");
    assert!(s.dataset().unwrap() == &before);
}

#[test]
fn missing_date_and_time_ranges_mix_numeric_and_quoted_bounds() {
    let mut s = Session::default();
    run(
        &mut s,
        "DATA LIST LIST /day clock raw (F20) text (A14).\nBEGIN DATA\n0 0 0 marker\nEND DATA.\n\
         FORMATS day (DATE11) clock (TIME8).\n\
         MISSING VALUES day (13646534400 THRU '25-MAR-2015') / clock ('1:00:00' THRU 7200).",
    );
    let data = s.dataset().unwrap();
    let day = data.variable("day").unwrap();
    assert!(!day.is_user_missing(13_646_534_399.0));
    assert!(day.is_user_missing(13_646_534_400.0));
    assert!(day.is_user_missing(13_646_620_800.0));
    assert!(!day.is_user_missing(13_646_620_801.0));
    let clock = data.variable("clock").unwrap();
    assert!(!clock.is_user_missing(3599.0));
    assert!(clock.is_user_missing(3600.0));
    assert!(clock.is_user_missing(7200.0));
    assert!(!clock.is_user_missing(7201.0));
    let before = data.clone();
    for bad in [
        "raw (0 THRU '25-MAR-2015')",
        "day ('32-MAR-2015' THRU 13646620800)",
        "text ('a' THRU 2)",
    ] {
        assert!(s.run(&format!("MISSING VALUES {bad}."), None).is_err());
        assert!(s.dataset().unwrap() == &before);
    }
    run(
        &mut s,
        "MISSING VALUES day ('25-MAR-2015' THRU HI) / clock (LO THRU '1:00:00').",
    );
    let data = s.dataset().unwrap();
    assert!(
        data.variable("day")
            .unwrap()
            .is_user_missing(13_646_620_801.0)
    );
    assert!(data.variable("clock").unwrap().is_user_missing(3599.0));
}

#[test]
fn overwidth_string_value_labels_warn_and_keep_whole_characters() {
    let mut s = Session::default();
    run(&mut s, "STRING hull (A3).");
    for (command, label) in [("VALUE LABELS", "New"), ("ADD VALUE LABELS", "Updated")] {
        let out = run(
            &mut s,
            &format!("{command} hull 'õä' 'Earlier' 'õø' '{label}'."),
        );
        let labels = s
            .dataset()
            .unwrap()
            .variable("hull")
            .unwrap()
            .value_labels();
        assert_eq!(labels, [(Value::String("õ".into()), label.into())]);
        let warnings = &out.commands[0].warnings;
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(warnings.iter().all(|warning| warning.contains("hull")));
    }
}

#[test]
fn file_labels_validate_bytes_and_warn_about_text_after_the_label() {
    let mut s = session();
    let result = run(
        &mut s,
        "FILE LABEL 'Crew''s log' observer's notes.\nDISPLAY FILE LABEL.",
    );
    assert_eq!(s.dataset().unwrap().file_label(), Some("Crew's log"));
    let warnings = &result.commands[0].warnings;
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("after the closing quote"));
    assert_eq!(result.commands[1].tables[0].rows.len(), 1);
    run(&mut s, "FILE LABEL 'Buoy' + ' inspections'.");
    assert_eq!(s.dataset().unwrap().file_label(), Some("Buoy inspections"));
    run(&mut s, "FILE LABEL Observations\nfrom the quay.");
    assert_eq!(
        s.dataset().unwrap().file_label(),
        Some("Observations\nfrom the quay")
    );
    run(&mut s, "FILE LABEL 'Tide on\nthe quay'.");
    assert!(
        s.dataset()
            .unwrap()
            .file_label()
            .unwrap()
            .contains("the quay")
    );
    let limit = "õ".repeat(32);
    run(&mut s, &format!("FILE LABEL '{limit}'."));
    assert!(
        s.run(&format!("FILE LABEL '{limit}w'."), None).unwrap_err()[0]
            .message
            .contains("64 bytes")
    );
    assert!(s.run("FILE LABEL 'Flag left open.", None).is_err());
    assert_eq!(s.dataset().unwrap().file_label(), Some(limit.as_str()));
}

#[test]
fn add_document_checks_line_bytes_while_free_text_can_be_longer() {
    let mut s = session();
    let limit = "õ".repeat(40);
    run(&mut s, &format!("ADD DOCUMENT '{limit}'."));
    assert_eq!(s.dataset().unwrap().documents()[0], limit);
    let before = s.dataset().unwrap().documents().to_vec();
    assert!(
        s.run(&format!("ADD DOCUMENT '{limit}w'."), None)
            .unwrap_err()[0]
            .message
            .contains("80 bytes")
    );
    assert_eq!(s.dataset().unwrap().documents(), before);
    run(&mut s, &format!("DOCUMENT {limit}w."));
    assert_eq!(
        s.dataset().unwrap().documents()[before.len()],
        format!("{limit}w")
    );
}

#[test]
fn aggregate_accepts_presorted() {
    let mut s = session();
    run(&mut s, "AGGREGATE /OUTFILE=* /PRESORTED /BREAK=id /n = N.");
    assert_eq!(s.dataset().unwrap().case_count(), 3);
}

#[test]
fn dictionary_commands_inside_do_if_and_loop_take_effect_at_once() {
    let mut s = session();
    let result = run(
        &mut s,
        "DO IF (id = 1).\n\
         VALUE LABELS score 10.5 'mid'.\n\
         WEIGHT BY id.\n\
         COMPUTE flag = 1.\n\
         END IF.\n\
         LOOP #i = 1 TO 2.\n\
         VARIABLE LABELS score 'Score'.\n\
         END LOOP.\n\
         EXECUTE.",
    );
    let data = s.dataset().unwrap();
    // whatever the condition: for every case, once
    assert_eq!(data.weight_variable(), Some("id"));
    let score = data.variable("score").unwrap();
    assert_eq!(score.label(), Some("Score"));
    assert_eq!(score.value_labels().len(), 1);
    // the branch's own transformation still follows the condition
    let flag = data.variable("flag").unwrap().numeric().unwrap();
    assert_eq!(
        [flag.get(0), flag.get(1), flag.get(2)],
        [Some(1.0), None, None]
    );
    let warned: Vec<&str> = result
        .commands
        .iter()
        .filter(|c| {
            c.warnings
                .iter()
                .any(|w| w.contains("takes effect at once"))
        })
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(warned, ["VALUE LABELS", "WEIGHT", "VARIABLE LABELS"]);
    // a command that reads the data is still refused there
    let errors = s
        .run("DO IF (id = 1).\nFREQUENCIES score.\nEND IF.", None)
        .unwrap_err();
    assert_eq!(errors[0].line, Some(2), "{errors:?}");
    // one that takes effect at once but changes the cases says where it can go
    for block in [
        "DO IF (id = 1).\nSPLIT FILE BY id.\nEND IF.",
        "LOOP #i = 1 TO 2.\nSPLIT FILE BY id.\nEND LOOP.",
    ] {
        // a fresh session: a failed run may leave its block open
        let errors = session().run(block, None).unwrap_err();
        assert_eq!(errors[0].line, Some(2), "{errors:?}");
        assert!(
            errors[0].message.contains("before or after the block"),
            "{errors:?}"
        );
    }
}

#[test]
fn a_label_inside_a_block_can_name_a_variable_the_block_makes() {
    let mut s = session();
    // the label takes effect at once, before the loop has run: the variable it names is made
    // for it, as COMPUTE makes it outside a block
    run(
        &mut s,
        "LOOP #i = 1 TO 2.\nCOMPUTE total = #i.\nVARIABLE LABELS total 'Total'.\nEND LOOP.\nEXECUTE.",
    );
    let data = s.dataset().unwrap();
    assert_eq!(data.variable("total").unwrap().label(), Some("Total"));
    assert_eq!(numbers(data, "total"), [Some(2.0), Some(2.0), Some(2.0)]);
    // the same inside a DO IF whose COMPUTE waits for the data pass (LAG runs case by case)
    run(
        &mut s,
        "DO IF (id >= 1).\nCOMPUTE before = LAG(id).\nVARIABLE LABELS before 'Previous id'.\n\
         END IF.\nEXECUTE.",
    );
    let data = s.dataset().unwrap();
    assert_eq!(
        data.variable("before").unwrap().label(),
        Some("Previous id")
    );
    assert_eq!(numbers(data, "before"), [None, Some(1.0), Some(2.0)]);
}

#[test]
fn ahex_shows_a_string_in_hex_at_twice_its_width() {
    let mut s = session();
    // FORMATS switches a string between A and AHEX, which is exactly twice as wide
    let result = run(&mut s, "FORMATS code (AHEX12).\nLIST VARIABLES=code.");
    let data = s.dataset().unwrap();
    let code = data.variable("code").unwrap();
    assert_eq!((code.format(), code.string_width()), ("AHEX12", Some(6)));
    let listed: Vec<String> = result
        .commands
        .iter()
        .flat_map(|c| &c.tables)
        .flat_map(|t| &t.rows)
        .flatten()
        .filter_map(|cell| match cell {
            statscraft_engine::Cell::Text(t) => Some(t.clone()),
            _ => None,
        })
        .collect();
    // "x7" is 78 37, then blanks
    assert!(listed.iter().any(|t| t == "783720202020"), "{listed:?}");
    // the width itself stays: another AHEX width is refused
    assert!(s.run("FORMATS code (AHEX8).", None).is_err());
    // the format and the width survive a save
    let dir = std::env::temp_dir().join(format!("statscraft-ahex-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("ahex.sav");
    run(
        &mut s,
        &format!("SAVE OUTFILE='{0}'.\nGET FILE='{0}'.", file.display()),
    );
    let data = s.dataset().unwrap();
    let code = data.variable("code").unwrap();
    assert_eq!((code.format(), code.string_width()), ("AHEX12", Some(6)));
    assert_eq!(strings(data, "code")[1].trim_end(), "x7");
    std::fs::remove_dir_all(&dir).ok();
    // ALTER TYPE: AHEXMIN is AMIN shown in AHEX; an AHEX target sets half its width in bytes
    run(&mut s, "ALTER TYPE code (AHEXMIN) name (AHEX8).");
    let data = s.dataset().unwrap();
    let code = data.variable("code").unwrap();
    assert_eq!((code.format(), code.string_width()), ("AHEX10", Some(5)));
    let name = data.variable("name").unwrap();
    assert_eq!((name.format(), name.string_width()), ("AHEX8", Some(4)));
    assert_eq!(strings(data, "name")[0], "Anna");
}
