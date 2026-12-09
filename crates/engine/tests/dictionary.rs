//! The dictionary commands, on made-up data.

use crate::common::{numbers, strings};
use statscraft_data::{Dataset, Value};
use statscraft_engine::session::{RunResult, Session};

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
    // with NEWVARS a target the data lacks is made from the source, with no values
    run(
        &mut s,
        "APPLY DICTIONARY FROM * /SOURCE VARIABLES=points /TARGET VARIABLES=id fresh /NEWVARS.",
    );
    let data = s.dataset().unwrap();
    let fresh = data.variable("fresh").unwrap();
    assert_eq!(
        fresh.value_labels(),
        [(Value::Number(1.0), "one".to_string())]
    );
    assert!(numbers(data, "fresh").iter().all(Option::is_none));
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

/// A file holds document lines of 80 bytes, so SAVE splits a longer line into lines of at most
/// 80 bytes between characters: 90 letters become 80 and 10, and 79 letters followed by õõ
/// (2 bytes each in UTF-8) become 79 letters and õõ, with no letter cut in two.
#[test]
fn long_document_lines_are_split_between_characters() {
    let mut s = session();
    let long = "x".repeat(90);
    let edge = format!("{}õõ", "y".repeat(79));
    // DOCUMENT takes long lines (ADD DOCUMENT refuses a line over 80 bytes, as the manual says)
    run(&mut s, &format!("DOCUMENT {long}.\nDOCUMENT {edge}."));
    let file = format!("statscraft-documents-{}.sav", std::process::id());
    let path = std::env::temp_dir().join(file);
    s.dataset().unwrap().write_sav(&path).unwrap();
    let read = Dataset::read_sav(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    let documents: Vec<&str> = read
        .documents()
        .iter()
        .map(String::as_str)
        .filter(|line| !line.starts_with("(Entered"))
        .collect();
    let (x80, x10, y79) = ("x".repeat(80), "x".repeat(10), "y".repeat(79));
    assert_eq!(documents, [&x80[..], &x10[..], &y79[..], "õõ"]);
}

/// A numeric variable in a date or time format takes quoted values in VALUE LABELS, ADD VALUE
/// LABELS and MISSING VALUES written in its format, read as its data would be: 2020-01-01 is
/// 13797216000 seconds from 1582-10-14; so do the ends of a missing-value range. A text that
/// is no date of the format is an error.
#[test]
fn date_variables_take_quoted_dates_as_values() {
    let mut s = Session::default();
    run(
        &mut s,
        "DATA LIST LIST /d (DATE11) t (TIME8).
BEGIN DATA
01-JAN-2020 1:30:00
02-JAN-2020 2:00:00
END DATA.
VALUE LABELS d '01-JAN-2020' 'New year'.
ADD VALUE LABELS d '02-JAN-2020' 'Day two' / t '1:30:00' 'Ninety minutes'.
MISSING VALUES d ('31-DEC-2019').",
    );
    let data = s.dataset().unwrap();
    let d = data.variable("d").unwrap();
    assert_eq!(
        d.value_labels(),
        [
            (Value::Number(13_797_216_000.0), "New year".to_string()),
            (Value::Number(13_797_302_400.0), "Day two".to_string()),
        ]
    );
    assert_eq!(
        d.missing_values(),
        &statscraft_data::MissingValues::Numbers(vec![13_797_129_600.0])
    );
    assert_eq!(
        data.variable("t").unwrap().value_labels(),
        [(Value::Number(5400.0), "Ninety minutes".to_string())]
    );
    // a range of a date or time variable takes quoted ends too
    run(
        &mut s,
        "MISSING VALUES d ('01-JAN-2020' THRU HI) / t (LO THRU '1:00:00').",
    );
    let data = s.dataset().unwrap();
    assert_eq!(
        data.variable("d").unwrap().missing_values(),
        &statscraft_data::MissingValues::Range {
            low: 13_797_216_000.0,
            high: f64::MAX,
            extra: None
        }
    );
    assert_eq!(
        data.variable("t").unwrap().missing_values(),
        &statscraft_data::MissingValues::Range {
            low: f64::MIN,
            high: 3600.0,
            extra: None
        }
    );
    let errors = s.run("VALUE LABELS d 'soon' 'Later'.", None).unwrap_err();
    assert!(
        errors[0]
            .message
            .contains("d: 'soon' is not a value of its format DATE11"),
        "{errors:?}"
    );
}

/// A scratch variable of pending transformations is no variable of the data: DISPLAY INDEX
/// and NAMES leave it out and number the others as the data will hold them, unless /VARIABLES
/// names it; DISPLAY SCRATCH lists it.
#[test]
fn display_lists_scratch_variables_only_under_scratch() {
    let mut s = session();
    let result = run(
        &mut s,
        "COMPUTE #tenfold = id * 10.\nCOMPUTE extra = #tenfold + 1.\n\
         DISPLAY INDEX.\nDISPLAY SCRATCH.\nDISPLAY NAMES /VARIABLES=#tenfold.",
    );
    let shown = crate::common::tables(&result);
    let column = |t: usize, c: usize| -> Vec<String> {
        (0..shown[t].rows.len())
            .map(|r| statscraft_engine::cell_text(shown[t], r, c))
            .collect()
    };
    assert_eq!(column(0, 0), ["id", "score", "name", "code", "extra"]);
    assert_eq!(column(0, 1), ["1", "2", "3", "4", "5"]);
    assert_eq!(column(1, 0), ["#tenfold"]);
    // one that /VARIABLES names is listed
    assert_eq!(column(2, 0), ["#tenfold"]);
}

#[test]
fn long_label_values_are_cut_and_left_out_text_is_named() {
    let mut s = session();
    // a string value longer than the variable is cut, with a warning, and keeps its label
    let result = run(
        &mut s,
        "VALUE LABELS code 'abcdefgh' 'long'.\nADD VALUE LABELS code 'xyzxyzq' 'other'.\n\
         FILE LABEL 'Wave 2' cleaned.",
    );
    let data = s.dataset().unwrap();
    assert_eq!(
        data.variable("code").unwrap().value_labels(),
        [
            (Value::String("abcdef".into()), "long".to_string()),
            (Value::String("xyzxyz".into()), "other".to_string()),
        ]
    );
    assert_eq!(data.file_label(), Some("Wave 2"));
    let warnings: Vec<&String> = result.commands.iter().flat_map(|c| &c.warnings).collect();
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    assert!(warnings[0].contains("\"abcdef\""), "{warnings:?}");
    assert!(
        warnings[2].contains("after the closing quote"),
        "{warnings:?}"
    );
    // an ADD DOCUMENT line over 80 bytes is an error at the command
    let errors = s
        .run(&format!("ADD DOCUMENT 'ok' '{}'.", "x".repeat(81)), None)
        .unwrap_err();
    assert_eq!(errors[0].line, Some(1), "{errors:?}");
}
