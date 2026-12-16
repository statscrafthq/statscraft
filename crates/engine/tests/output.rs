//! TITLE, SUBTITLE, ECHO, NEW FILE, CLEAR TRANSFORMATIONS, ERASE, SYSFILE INFO, PERMISSIONS,
//! HOST, DATE, PRINT, PRINT EJECT, PRINT SPACE, WRITE, PRINT FORMATS, WRITE FORMATS and XSAVE,
//! on made-up data.

use crate::common::label as text;
use crate::common::{numbers, strings, tables};
use statscraft_data::{Dataset, Values};
use statscraft_engine::Cell;
use statscraft_engine::session::{RunResult, Session};
use std::path::PathBuf;

const DATA: &str = "\
DATA LIST LIST /id (F3) name (A6) score (F6.2).
BEGIN DATA
1 Ann 12.5
2 Bob -3
3 Cy .
END DATA.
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

fn fails(session: &mut Session, source: &str) -> String {
    match session.run(source, None) {
        Ok(_) => panic!("{source} ran"),
        Err(errors) => errors[0].message.clone(),
    }
}

/// The pages of text output, each as its lines.
fn pages(result: &RunResult) -> Vec<Vec<String>> {
    tables(result)
        .into_iter()
        .filter(|t| t.title == "Text output")
        .map(|t| t.rows.iter().map(|r| text(&r[0])).collect())
        .collect()
}

fn folder(case: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("statscraft-output-{}-{case}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn print_and_write_show_the_current_system_case_number() {
    let mut s = session();
    let result = run(
        &mut s,
        "COMPUTE gate = id <> 2.\nFILTER BY gate.\n\
         DO IF id <> 2.\nPRINT /$CASENUM * id (F2).\nWRITE /$casenum (F2) id (F2).\nEND IF.\nEXECUTE.",
    );
    let rows = &pages(&result)[0];
    assert_eq!(rows, &["       1  1", " 1 1", "       3  3", " 3 3"]);
    assert!(fails(&mut s, "PRINT /$DOESNOTEXIST.").contains("unknown system variable"));
}

#[test]
fn one_format_on_a_print_list_repeats_relative_spacing() {
    let mut s = session();
    let result = run(&mut s, "PRINT TABLE / id score (F5.1,2X).\nEXECUTE.");
    let lines = &pages(&result)[0];
    assert_eq!(lines[0], "  1.0   12.5");
    let layout = tables(&result)
        .into_iter()
        .find(|table| table.title == "Writing 1 record")
        .unwrap();
    assert_eq!(text(&layout.rows[0][2]), "1-5");
    assert_eq!(text(&layout.rows[1][2]), "8-12");
}

#[test]
fn shared_text_format_uses_an_absolute_tab_once() {
    let mut s = session();
    let result = run(&mut s, "PRINT / id score (T4,1X,F5.1,2X) 'end'.\nEXECUTE.");
    assert_eq!(pages(&result)[0][0], "      1.0    12.5  end");
    for command in ["PRINT", "WRITE"] {
        let syntax = format!("{command} / id score (F5.1,T9) 'end'.\nEXECUTE.");
        let result = run(&mut s, &syntax);
        assert_eq!(pages(&result)[0][0], "  1.0    12.5end");
    }
}

#[test]
fn shared_text_file_applies_explicit_mark_and_refuses_conflicts() {
    let dir = folder("shared-mark");
    let mut s = session();
    s.set_work_dir(dir.clone()).unwrap();
    run(
        &mut s,
        "FILE HANDLE joint /NAME='shared.txt'.\n\
         WRITE OUTFILE='shared.txt' /id (F1).\nPRINT SPACE OUTFILE=joint BOM=NO.\nEXECUTE.",
    );
    assert_eq!(
        std::fs::read(dir.join("shared.txt")).unwrap(),
        b"1\n \n2\n \n3\n \n"
    );
    for ending in ["\nEXECUTE.", ""] {
        let syntax = format!(
            "PRINT /id (F1).\nWRITE OUTFILE='new.txt' /id (F1).\n\
             WRITE OUTFILE='shared.txt' BOM=NO /id (F1).\n\
             PRINT EJECT OUTFILE=joint BOM=YES /'heading'.{ending}"
        );
        let errors = s.run(&syntax, None).unwrap_err();
        assert!(errors[0].message.contains("conflicting BOM"), "{errors:?}");
        let stopped = s.stopped_result(errors).unwrap();
        assert_eq!(pages(&stopped)[0], ["1", "2", "3"]);
        assert!(stopped.saved_data_files.is_empty());
    }
    assert!(!dir.join("new.txt").exists());
    assert_eq!(
        std::fs::read(dir.join("shared.txt")).unwrap(),
        b"1\n \n2\n \n3\n \n"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn shared_text_destinations_require_compatible_encodings() {
    let dir = folder("shared-encoding");
    let mut s = session();
    s.set_work_dir(dir.clone()).unwrap();
    let file = dir.join("lines.txt");
    std::fs::write(&file, b"keep").unwrap();
    let syntax = |first: &str, second: &str| {
        format!(
            "WRITE OUTFILE='lines.txt' ENCODING='{first}' /id (F1).\n\
             WRITE OUTFILE='./lines.txt' ENCODING='{second}' /id (F1).\nEXECUTE."
        )
    };
    for pair in [("UTF8", "UTF16LE"), ("UTF16LE", "UTF8")] {
        let error = fails(&mut s, &syntax(pair.0, pair.1));
        assert!(error.contains("conflicting encodings"), "{error}");
        assert_eq!(std::fs::read(&file).unwrap(), b"keep");
    }
    run(&mut s, &syntax("1200", "UTF-16LE"));
    let expected: Vec<_> = "\u{feff}1\n1\n2\n2\n3\n3\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(std::fs::read(file).unwrap(), expected);
    run(&mut s, &syntax("LO-CALE", "LOCALE"));
    assert_eq!(
        std::fs::read(dir.join("lines.txt")).unwrap(),
        b"1\n1\n2\n2\n3\n3\n"
    );
    for (first, second) in [("LOCALE", "UTF8"), ("UTF8", "LOCALE")] {
        let marked =
            syntax(first, second).replace("/id (F1).\nEXECUTE.", "BOM=YES /id (F1).\nEXECUTE.");
        run(&mut s, &marked);
        assert_eq!(
            std::fs::read(dir.join("lines.txt")).unwrap(),
            b"\xef\xbb\xbf1\n1\n2\n2\n3\n3\n"
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn read_options_warn_only_after_opening_a_plain_data_file() {
    let dir = folder("read-options");
    let mut setup = session();
    setup.set_work_dir(dir.clone()).unwrap();
    run(&mut setup, "SAVE OUT='plain.sav'.");
    let mut reader = Session::default();
    reader.set_work_dir(dir.clone()).unwrap();
    let opened = run(
        &mut reader,
        "FILE HANDLE logs /NAME='plain.sav'.\nGET FILE=logs LOC=YES PAS='fog' /KEEP=score ALL.",
    );
    let warnings = &opened.commands.last().unwrap().warnings;
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings.iter().any(|warning| warning.contains("LOCK")));
    assert!(warnings.iter().any(|warning| warning.contains("PASSWORD")));
    assert!(warnings.iter().all(|warning| !warning.contains("fog")));
    assert_eq!(
        reader
            .dataset()
            .unwrap()
            .variable_names()
            .collect::<Vec<_>>(),
        ["score", "id", "name"],
    );
    let info = run(&mut reader, "SYSFILE INFO 'plain.sav' PAS='fog'.");
    assert_eq!(info.commands[0].warnings.len(), 1);
    assert!(info.commands[0].warnings[0].contains("PASSWORD"));

    for (syntax, count) in [
        ("ADD FILES /FILE=* /FILE='plain.sav' PAS='fog'.", 6),
        ("MATCH FILES /FILE=* /FILE='plain.sav' PAS='fog'.", 3),
        ("UPDATE /FILE=* /FILE='plain.sav' PAS='fog' /BY id.", 3),
    ] {
        let mut reader = session();
        reader.set_work_dir(dir.clone()).unwrap();
        let output = run(&mut reader, syntax);
        assert_eq!(reader.dataset().unwrap().case_count(), count);
        assert_eq!(output.commands[0].warnings.len(), 1);
        assert!(output.commands[0].warnings[0].contains("PASSWORD"));
    }

    run(&mut reader, "DATASET NAME Memory.");
    let before = reader.dataset().unwrap().clone();
    for operand in ["*", "Memory", "'Memory'"] {
        let syntax = format!("ADD FILES /FILE={operand} PAS='fog' /FILE='plain.sav'.");
        assert!(
            fails(&mut reader, &syntax).contains("data file"),
            "{syntax}"
        );
        assert!(reader.dataset().unwrap() == &before);
    }
    let error = fails(&mut reader, "GET FILE='absent.sav' PAS='fog'.");
    assert!(
        error.contains("absent.sav") && !error.contains("fog"),
        "{error}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn titles_and_echo_show_where_they_stand() {
    let mut s = session();
    let long = "x".repeat(70);
    let result = run(
        &mut s,
        &format!("TITLE 'Wave ''2'''.\nSUBTITLE ' '.\nECHO 'a' + 'b'.\nTITLE {long}."),
    );
    let shown: Vec<(String, String)> = tables(&result)
        .iter()
        .map(|t| (t.title.clone(), text(&t.rows[0][0])))
        .collect();
    assert_eq!(
        shown,
        [
            ("Title".into(), "Wave '2'".into()),
            ("Echo".into(), "ab".into()),
            ("Title".into(), "x".repeat(60)),
        ]
    );
}

#[test]
fn new_file_empties_the_active_dataset_and_keeps_a_named_one() {
    let mut s = session();
    run(&mut s, "DATASET NAME first.\nNEW FILE.");
    assert!(s.dataset().is_none());
    let (named, active) = s.named_datasets();
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].0, "first");
    assert_eq!(active, None);
    run(&mut s, "DATASET ACTIVATE first.");
    assert_eq!(s.dataset().unwrap().case_count(), 3);
    // the pending transformations never run
    let result = run(&mut s, "PRINT /id.\nNEW FILE.");
    assert!(pages(&result).is_empty());
}

#[test]
fn numeric_and_string_after_new_file_start_the_blank_dataset() {
    let mut s = session();
    run(
        &mut s,
        "NEW FILE.\nNUMERIC height (F5.1).\nSTRING town (A12).",
    );
    let data = s.dataset().expect("a blank dataset with the two variables");
    assert_eq!(data.case_count(), 0);
    let names: Vec<&str> = data.variable_names().collect();
    assert_eq!(names, ["height", "town"]);
    assert_eq!(data.variable_at(0).format(), "F5.1");
    assert!(data.variable_at(1).is_string());
}

#[test]
fn add_case_puts_a_blank_case_after_the_last_one() {
    let mut s = session();
    // the waiting COMPUTE runs first, so the old cases have it and the new one is blank
    run(
        &mut s,
        "COMPUTE twice = id * 2.\nADD CASE.\nIF ($CASENUM = 4) id = 9.",
    );
    let data = s.dataset().unwrap();
    assert_eq!(data.case_count(), 4);
    let column = |name: &str| match data.variable(name).unwrap().values() {
        Values::Numeric(v) => (0..4).map(|c| v.get(c)).collect::<Vec<_>>(),
        Values::String(_) => panic!("{name} is numeric"),
    };
    assert_eq!(column("id"), [Some(1.0), Some(2.0), Some(3.0), Some(9.0)]);
    assert_eq!(column("twice"), [Some(2.0), Some(4.0), Some(6.0), None]);
    match data.variable("name").unwrap().values() {
        Values::String(v) => assert_eq!(v.get(3), ""),
        Values::Numeric(_) => panic!("name is a string"),
    }
    // a blank dataset takes cases once it has a variable
    run(
        &mut s,
        "NEW FILE.\nNUMERIC height (F5.1).\nADD CASE.\nADD CASE.",
    );
    assert_eq!(s.dataset().unwrap().case_count(), 2);
}

#[test]
fn clear_transformations_goes_back_to_the_last_data_pass() {
    let mut s = session();
    run(
        &mut s,
        "COMPUTE kept = id * 2.\nFREQUENCIES id.\nCOMPUTE gone = 1.\n\
         VARIABLE LABELS id 'Number'.\nRECODE kept (2 = 20).\nTEMPORARY.\nSELECT IF id = 1.\n\
         PRINT /id.\nCLEAR TRANSFORMATIONS.\nLIST.",
    );
    let data = s.dataset().unwrap();
    assert_eq!(data.case_count(), 3);
    assert!(data.variable("gone").is_err());
    assert_eq!(data.variable("id").unwrap().label(), None);
    assert_eq!(numbers(data, "kept"), [Some(2.0), Some(4.0), Some(6.0)]);
    let result = run(&mut s, "CLEAR TRANSFORMATIONS.");
    assert_eq!(
        result.commands[0].warnings,
        ["there are no transformations to clear"]
    );
    // the end of a run is a data pass
    run(&mut s, "COMPUTE later = 1.");
    run(&mut s, "CLEAR TRANSFORMATIONS.");
    assert!(s.dataset().unwrap().variable("later").is_ok());
}

#[test]
fn clear_transformations_drops_a_write_behind_commands_that_take_effect_at_once() {
    // the manual's list of commands that run without reading the data: they leave a waiting
    // WRITE waiting, so CLEAR TRANSFORMATIONS still drops it and no file is made
    let dir = folder("cleared-write");
    let file = dir.join("never.txt");
    let mut s = session();
    run(
        &mut s,
        &format!(
            "RECODE id (1 = 5).\nWRITE OUTFILE='{}' /id.\nECHO 'between'.\nSET FORMAT=F4.1.\n\
             SHOW N.\nTITLE 'between'.\nPRESERVE.\nRESTORE.\nVARIABLE LABELS id 'Number'.\n\
             MISSING VALUES id (9).\nCLEAR TRANSFORMATIONS.",
            file.display()
        ),
    );
    assert!(!file.exists());
    let data = s.dataset().unwrap();
    assert_eq!(numbers(data, "id"), [Some(1.0), Some(2.0), Some(3.0)]);
    assert_eq!(data.variable("id").unwrap().label(), None);
    // with nothing to clear it, the WRITE runs at the next data pass, one line per case
    run(
        &mut s,
        &format!(
            "WRITE OUTFILE='{}' /id.\nECHO 'between'.\nVARIABLE LABELS id 'Number'.\nEXECUTE.",
            file.display()
        ),
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap().lines().count(), 3);
    // an assignment to a variable the data have makes no new one: the label still waits
    let lagged = dir.join("lagged.txt");
    run(
        &mut s,
        &format!(
            "COMPUTE id = LAG(id).\nWRITE OUTFILE='{}' /id.\nVARIABLE LABELS id 'Previous'.\n\
             CLEAR TRANSFORMATIONS.",
            lagged.display()
        ),
    );
    assert!(!lagged.exists());
    assert_eq!(
        numbers(s.dataset().unwrap(), "id"),
        [Some(1.0), Some(2.0), Some(3.0)]
    );
    // a label for a variable that only the waiting commands make runs them first
    let made = dir.join("made.txt");
    run(
        &mut s,
        &format!(
            "COMPUTE #n = #n + 1.\nCOMPUTE seq = #n.\nWRITE OUTFILE='{}' BOM=NO /seq (F1).\n\
             VARIABLE LABELS seq 'Order'.\nCLEAR TRANSFORMATIONS.",
            made.display()
        ),
    );
    assert_eq!(
        std::fs::read_to_string(&made)
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>(),
        ["1", "2", "3"]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_cd_after_a_waiting_write_does_not_move_its_file() {
    // the WRITE waits for the data pass inside the DO IF, and CD takes effect at once: the
    // file still goes to the folder that was current where WRITE stands, in program order
    let dir = folder("cd-after-write");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    let mut s = session();
    run(
        &mut s,
        &format!(
            "CD '{}'.\nDO IF id > 1.\nWRITE OUTFILE='kept.txt' /id.\nCD 'sub'.\nEND IF.\nEXECUTE.",
            dir.display()
        ),
    );
    let lines = std::fs::read_to_string(dir.join("kept.txt")).unwrap();
    assert_eq!(
        lines
            .trim_start_matches('\u{feff}')
            .split_whitespace()
            .collect::<Vec<_>>(),
        ["2", "3"]
    );
    assert!(!dir.join("sub").join("kept.txt").exists());
    // the same inside a LOOP, whose CD runs while the loop is being read
    run(
        &mut s,
        &format!(
            "CD '{}'.\nLOOP #i = 1 TO 1.\nWRITE OUTFILE='looped.txt' /id.\nCD 'sub'.\nEND LOOP.\nEXECUTE.",
            dir.display()
        ),
    );
    assert!(dir.join("looped.txt").exists());
    assert!(!dir.join("sub").join("looped.txt").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_insert_inside_an_inserted_file_starts_from_that_files_folder() {
    let dir = folder("nested-insert");
    let q = dir.join("q");
    std::fs::create_dir_all(&q).unwrap();
    std::fs::write(q.join("b.sps"), "ECHO 'inner b'.\n").unwrap();
    std::fs::write(q.join("a.sps"), "INSERT FILE='b.sps'.\n").unwrap();
    let mut s = Session::default();
    s.set_base_dir(Some(dir.clone()));
    let result = run(&mut s, "INSERT FILE='q/a.sps'.\nINCLUDE FILE='q/a.sps'.");
    let texts: Vec<String> = tables(&result)
        .iter()
        .map(|t| text(&t.rows[0][0]))
        .collect();
    assert_eq!(texts, ["inner b", "inner b"]);
    // a file the inner INSERT cannot find is named with its whole path
    std::fs::write(q.join("c.sps"), "INSERT FILE='gone.sps'.\n").unwrap();
    let message = fails(&mut s, "INSERT FILE='q/c.sps'.");
    let gone = q.join("gone.sps").display().to_string();
    assert!(message.contains(&gone), "{message}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_syntax_file_named_without_a_folder_runs_from_the_current_folder() {
    // the folder of `statscraft run file.sps` is empty: SHOW DIRECTORY shows the current
    // folder, and CD finds its folder from there
    let here = std::env::current_dir().unwrap().display().to_string();
    let mut s = Session::default();
    s.set_base_dir(Some(PathBuf::new()));
    let result = run(
        &mut s,
        "SHOW DIRECTORY.\nCD 'no-such-folder-of-statscraft'.\nSHOW DIRECTORY.",
    );
    let shown: Vec<String> = tables(&result)
        .iter()
        .map(|t| text(&t.rows[0][1]))
        .collect();
    assert_eq!(shown, [here.clone(), here]);
}

#[test]
fn erase_and_permissions_work_on_files() {
    let dir = folder("files");
    let file = dir.join("old.txt");
    std::fs::write(&file, "x").unwrap();
    let mut s = Session::default();
    let path = file.display();
    run(
        &mut s,
        &format!("PERMISSIONS FILE='{path}' /PERMISSIONS READONLY."),
    );
    assert!(std::fs::metadata(&file).unwrap().permissions().readonly());
    run(
        &mut s,
        &format!("PERMISSIONS FILE='{path}' /PERMISSIONS WRITEABLE."),
    );
    assert!(!std::fs::metadata(&file).unwrap().permissions().readonly());
    run(&mut s, &format!("ERASE FILE='{path}'."));
    assert!(!file.exists());
    assert!(fails(&mut s, &format!("ERASE FILE='{path}'.")).ends_with("no such file"));
    assert!(
        fails(
            &mut s,
            &format!("PERMISSIONS FILE='{path}' /PERMISSIONS READONLY.")
        )
        .ends_with("no such file")
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn host_is_refused() {
    let mut s = Session::default();
    let message = fails(&mut s, "HOST COMMAND=['echo hi'].");
    assert!(message.starts_with("HOST is refused"), "{message}");
}

#[test]
fn sysfile_info_shows_a_file_dictionary_without_opening_it() {
    let dir = folder("sysfile");
    let file = dir.join("info.sav");
    let mut s = session();
    run(
        &mut s,
        &format!(
            "FILE LABEL Wave two.\nVALUE LABELS id 1 'one'.\nSAVE OUTFILE='{}'.\nNEW FILE.",
            file.display()
        ),
    );
    let result = run(&mut s, &format!("SYSFILE INFO '{}'.", file.display()));
    assert!(s.dataset().is_none());
    let tables = tables(&result);
    let titles: Vec<&str> = tables.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "File information",
            "Variable information",
            "Variable values"
        ]
    );
    let info: Vec<(String, String)> = tables[0]
        .rows
        .iter()
        .map(|r| (text(&r[0]), text(&r[1])))
        .collect();
    assert!(info.contains(&("Label".into(), "Wave two".into())));
    assert!(info.contains(&("Cases".into(), "3".into())));
    assert!(info.contains(&("Variables".into(), "3".into())));
    assert_eq!(tables[1].rows.len(), 3);
    std::fs::remove_dir_all(dir).unwrap();
}

fn dates(source: &str, cases: usize) -> (Dataset, Vec<(String, String)>) {
    let mut s = Session::default();
    let mut data = String::from("DATA LIST LIST /x.\nBEGIN DATA\n");
    for case in 0..cases {
        data.push_str(&format!("{case}\n"));
    }
    data.push_str("END DATA.\n");
    let result = run(&mut s, &format!("{data}{source}"));
    let report = tables(&result)
        .last()
        .unwrap()
        .rows
        .iter()
        .map(|r| (text(&r[0]), text(&r[1])))
        .collect();
    (s.dataset().unwrap().clone(), report)
}

#[test]
fn date_counts_years_and_months() {
    let (data, report) = dates("DATE Y 1960 M.", 14);
    assert_eq!(
        report,
        [
            ("YEAR_".into(), "YEAR, not periodic".into()),
            ("MONTH_".into(), "MONTH, period 12".into()),
            ("DATE_".into(), "DATE. FORMAT: \"MMM YYYY\"".into()),
        ]
    );
    let year = numbers(&data, "YEAR_");
    assert_eq!(year[11], Some(1960.0));
    assert_eq!(year[12], Some(1961.0));
    let month = numbers(&data, "MONTH_");
    assert_eq!(month[..3], [Some(1.0), Some(2.0), Some(3.0)]);
    assert_eq!(month[12..], [Some(1.0), Some(2.0)]);
    let text = strings(&data, "DATE_");
    assert_eq!(text[0], "JAN 1960");
    assert_eq!(text[13], "FEB 1961");
    assert_eq!(data.variable("YEAR_").unwrap().format(), "F4.0");
}

#[test]
fn date_infers_the_month_from_the_quarter() {
    let (data, report) = dates("DATE Y 1950 Q 2 M.", 10);
    assert_eq!(report[1], ("QUARTER_".into(), "QUARTER, period 4".into()));
    assert_eq!(
        numbers(&data, "MONTH_")[..4],
        [Some(4.0), Some(5.0), Some(6.0), Some(7.0)]
    );
    assert_eq!(
        numbers(&data, "QUARTER_")[..4],
        [Some(2.0), Some(2.0), Some(2.0), Some(3.0)]
    );
    assert_eq!(numbers(&data, "YEAR_")[9], Some(1951.0));
    assert_eq!(strings(&data, "DATE_")[9], "JAN 1951");
}

#[test]
fn date_adds_a_cycle_above_a_periodic_highest_keyword() {
    let (data, report) = dates("DATE DAY 1 5 HOUR 3 8.", 7);
    let names: Vec<&str> = report.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(names, ["CYCLE_", "DAY_", "HOUR_", "DATE_"]);
    assert_eq!(report[3].1, "DATE. FORMAT: \"CCCC D H\"");
    assert_eq!(
        numbers(&data, "HOUR_"),
        [3.0, 4.0, 5.0, 6.0, 7.0, 0.0, 1.0].map(Some)
    );
    assert_eq!(
        numbers(&data, "DAY_"),
        [1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0].map(Some)
    );
    assert_eq!(strings(&data, "DATE_")[5], "   1 2 0");

    let (data, report) = dates("DATE OBS 9 17.", 10);
    assert_eq!(report[1], ("OBS_".into(), "OBS, period 17".into()));
    assert_eq!(numbers(&data, "OBS_")[8..], [Some(17.0), Some(1.0)]);
    assert_eq!(numbers(&data, "CYCLE_")[8..], [Some(1.0), Some(2.0)]);
    assert_eq!(strings(&data, "DATE_")[9], "   2  1");
}

#[test]
fn date_steps_by_and_replaces_earlier_date_variables() {
    let (data, report) = dates("DATE Y 2000.\nDATE DAY HOUR 1 24 BY 2.", 13);
    assert!(data.variable("YEAR_").is_err());
    assert_eq!(report[1], ("HOUR_".into(), "HOUR, period 24 by 2".into()));
    let hours = numbers(&data, "HOUR_");
    assert_eq!(hours[..3], [Some(1.0), Some(3.0), Some(5.0)]);
    assert_eq!(hours[11..], [Some(23.0), Some(1.0)]);
    assert_eq!(numbers(&data, "DAY_")[11..], [Some(1.0), Some(2.0)]);
    assert_eq!(strings(&data, "DATE_")[12], "   2  1");

    let (data, _) = dates("DATE W H 1 168.", 170);
    assert_eq!(numbers(&data, "HOUR_")[166..168], [Some(167.0), Some(0.0)]);
    assert_eq!(numbers(&data, "WEEK_")[166..168], [Some(1.0), Some(2.0)]);
}

#[test]
fn date_rejects_conflicts_and_bad_steps() {
    let mut s = session();
    assert!(fails(&mut s, "DATE Q 1 M 4.").contains("conflict"));
    assert!(fails(&mut s, "DATE DAY HOUR 1 24 BY 5.").contains("does not divide"));
    assert!(fails(&mut s, "DATE Y M 13.").contains("from 1 to 12"));
    assert!(fails(&mut s, "DATE DAY HOUR 24 24.").contains("from 0 to 23"));
}

#[test]
fn print_shows_each_case_when_the_data_are_read() {
    let mut s = session();
    let result = run(
        &mut s,
        "PRINT /id name score.\nWRITE /id name score.\nPRINT /id (F5.1) name * score (COMMA8.2) 'x'.\nEXECUTE.",
    );
    assert_eq!(result.commands[3].tables.len(), 1);
    assert_eq!(
        pages(&result),
        [[
            "  1 Ann      12.50 ",
            "  1Ann     12.50",
            "  1.0Ann       12.50x",
            "  2 Bob      -3.00 ",
            "  2Bob     -3.00",
            "  2.0Bob       -3.00x",
            "  3 Cy         .   ",
            "  3Cy           ",
            "  3.0Cy          .  x",
        ]]
    );
}

#[test]
fn print_places_texts_columns_and_format_lists() {
    let mut s = session();
    let result = run(
        &mut s,
        "DO IF $CASENUM = 1.\nPRINT EJECT /'Name' 1 'Score' 12.\nEND IF.\n\
         PRINT / name 1-6 score 12-18 (2) / id id (T3, F3, 2X, F3.1) * id 12.\n\
         PRINT SPACE id - 2.\nEXECUTE.",
    );
    assert_eq!(
        pages(&result),
        [vec![
            "Name       Score",
            "Ann          12.50",
            "    1  1.0 1",
            "",
            "Bob          -3.00",
            "    2  2.0 2",
            "Cy             .  ",
            "    3  3.0 3",
            "",
        ]]
    );
    assert_eq!(
        result.commands[5].warnings,
        ["the expression on PRINT SPACE gave -1; one line is printed"]
    );
}

#[test]
fn print_eject_starts_a_page_and_print_space_adds_lines() {
    let mut s = session();
    let result = run(&mut s, "PRINT EJECT /'Case' id.\nPRINT SPACE.\nLIST.");
    assert_eq!(
        pages(&result),
        [
            vec!["Case  1 ", ""],
            vec!["Case  2 ", ""],
            vec!["Case  3 ", ""],
        ]
    );
    // the pass at the end of the run shows with the last command
    let result = run(&mut s, "COMPUTE y = 1.\nPRINT /id.");
    assert_eq!(result.commands[1].tables.len(), 1);
    assert_eq!(pages(&result), [["  1 ", "  2 ", "  3 "]]);
}

#[test]
fn print_runs_case_by_case_with_scratch_values_and_loops() {
    let mut s = session();
    let result = run(
        &mut s,
        "COMPUTE #sum = #sum + id.\nPRINT /#sum (F3).\n\
         LOOP #i = 1 TO id.\nPRINT /'loop' #i (F2).\nEND LOOP.\nEXECUTE.",
    );
    assert_eq!(
        pages(&result),
        [[
            "  1", "loop 1", "  3", "loop 1", "loop 2", "  6", "loop 1", "loop 2", "loop 3",
        ]]
    );
}

#[test]
fn print_table_records_and_errors() {
    let mut s = session();
    let result = run(&mut s, "PRINT RECORDS=1 TABLE /id name /score.\nEXECUTE.");
    let layout = tables(&result)
        .into_iter()
        .find(|t| t.title == "Writing 2 records")
        .unwrap();
    let rows: Vec<Vec<String>> = layout
        .rows
        .iter()
        .map(|r| r.iter().map(text).collect())
        .collect();
    assert_eq!(
        rows,
        [
            ["id", "1", "1-3", "F3.0"],
            ["name", "1", "5-10", "A6"],
            ["score", "2", "1-7", "F7.2"],
        ]
    );
    // the warning comes with the command that reads the data
    assert_eq!(
        result.commands[1].warnings,
        ["RECORDS=1 does not match the 2 lines given; RECORDS is ignored"]
    );
    assert!(
        fails(&mut s, "PRINT /id name score (F3,A6).\nEXECUTE.")
            .contains("3 variables but 2 formats")
    );
    assert!(fails(&mut s, "PRINT /name (F3).\nEXECUTE.").contains("give it an A format"));
    assert!(fails(&mut s, "PRINT /id score 1-5.\nEXECUTE.").contains("shared equally"));
    assert!(fails(&mut s, "PRINT /nothing.\nEXECUTE.").contains("unknown variable"));
}

#[test]
fn write_to_files_in_encodings() {
    let dir = folder("write");
    let mut s = session();
    let file = |name: &str| dir.join(name).display().to_string();
    run(
        &mut s,
        &format!(
            "WRITE OUTFILE='{0}' /id name score.\nPRINT OUTFILE='{1}' /id.\nPRINT EJECT OUTFILE='{1}' /'h'.\n\
             PRINT SPACE OUTFILE='{1}'.\nWRITE OUTFILE='{2}' ENCODING='UTF16LE' /name.\n\
             WRITE OUTFILE='{3}' ENCODING='UTF8' BOM=NO /name.\nEXECUTE.",
            file("w.txt"),
            file("p.txt"),
            file("u16.txt"),
            file("u8.txt")
        ),
    );
    let read = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap();
    assert_eq!(
        read("w.txt"),
        "\u{feff}  1Ann     12.50\n  2Bob     -3.00\n  3Cy           \n"
    );
    assert_eq!(read("p.txt"), "   1 \n1h\n \n   2 \n1h\n \n   3 \n1h\n \n");
    assert_eq!(read("u8.txt"), "Ann   \nBob   \nCy    \n");
    let bytes = std::fs::read(dir.join("u16.txt")).unwrap();
    assert_eq!(bytes[..4], [0xFF, 0xFE, b'A', 0]);
    assert_eq!(bytes.len(), 2 + 3 * 7 * 2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn text_file_marks_and_fixed_columns_round_trip() {
    let dir = folder("text-file-marks");
    let mut s = session();
    s.set_work_dir(dir.clone()).unwrap();
    run(
        &mut s,
        "WRITE OUT='default.txt' /id (F3) name (A6).\n\
         WRITE OUT='named.txt' ENCODING='UTF16LE' /id (F3) name (A6).\n\
         WRITE OUT='plain.txt' BOM=NO /id (F3).\n\
         PRINT OUT='marked.txt' BOM=YES /id.\n\
         PRINT EJECT OUT='big.txt' ENCODING='UTF16BE' BOM=NO /'rise'.\n\
         PRINT SPACE OUT='blank.txt' BOM=YES.\n\
         PRINT OUT='legacy.txt' ENCODING='windows-1252' BOM=YES /'õ'.\nEXECUTE.",
    );
    let read = |file| std::fs::read(dir.join(file)).unwrap();
    assert!(read("default.txt").starts_with(b"\xef\xbb\xbf  1Ann"));
    assert!(read("named.txt").starts_with(b"\xff\xfe \0 \x001\0"));
    assert_eq!(read("plain.txt"), b"  1\n  2\n  3\n");
    assert!(read("marked.txt").starts_with(b"\xef\xbb\xbf"));
    assert!(read("big.txt").starts_with(b"\x00\x31\x00r"));
    assert!(read("blank.txt").starts_with(b"\xef\xbb\xbf \n"));
    assert!(read("legacy.txt").starts_with(b" \xf5\n"));
    for operand in ["'default.txt'", "part"] {
        let mut reader = Session::default();
        reader.set_work_dir(dir.clone()).unwrap();
        run(
            &mut reader,
            &format!(
                "FILE HANDLE part /NAME='named.txt' /ENCODING='UTF16LE'.\n\
                     DATA LIST FILE={operand} FIXED /row 1-3 name 4-9 (A)."
            ),
        );
        let data = reader.dataset().unwrap();
        assert_eq!(numbers(data, "row"), [1.0, 2.0, 3.0].map(Some));
        assert_eq!(strings(data, "name"), ["Ann", "Bob", "Cy"]);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn print_and_write_formats_set_one_format_each() {
    let dir = folder("formats");
    let mut s = session();
    let saved = dir.join("f.sav").display().to_string();
    let out = dir.join("w.txt").display().to_string();
    let result = run(
        &mut s,
        &format!(
            "PRINT FORMATS score (F5.1).\nWRITE FORMATS id (F5.1).\nDISPLAY VARIABLES.\n\
             SAVE OUTFILE='{saved}'.\nGET FILE='{saved}'.\nWRITE OUTFILE='{out}' BOM=NO /id score.\nEXECUTE."
        ),
    );
    let display: Vec<(String, String, String)> = tables(&result)[0]
        .rows
        .iter()
        .map(|r| (text(&r[0]), text(&r[2]), text(&r[3])))
        .collect();
    assert_eq!(
        display,
        [
            ("id".into(), "F3.0".into(), "F5.1".into()),
            ("name".into(), "A6".into(), "A6".into()),
            ("score".into(), "F5.1".into(), "F7.2".into()),
        ]
    );
    let data = s.dataset().unwrap();
    assert_eq!(data.variable("id").unwrap().format(), "F3.0");
    assert_eq!(data.variable("id").unwrap().write_format(), "F5.1");
    assert_eq!(
        std::fs::read_to_string(&out).unwrap(),
        "  1.0  12.50\n  2.0  -3.00\n  3.0       \n"
    );
    // FORMATS sets both again
    run(&mut s, "FORMATS id (F4).");
    assert_eq!(
        s.dataset().unwrap().variable("id").unwrap().write_format(),
        "F4.0"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn xsave_writes_the_cases_as_they_pass() {
    let dir = folder("xsave");
    let file = dir.join("x.sav").display().to_string();
    let mut s = session();
    let result = run(
        &mut s,
        &format!(
            "COMPUTE #t = id * 10.\nCOMPUTE big = #t.\nXSAVE OUTFILE='{file}' /DROP=score \
             /RENAME=(name=who) /MAP.\nSELECT IF id < 3.\nEXECUTE."
        ),
    );
    let map = tables(&result)
        .into_iter()
        .find(|t| t.title == "Variables in the file")
        .unwrap();
    let rows: Vec<(String, String)> = map
        .rows
        .iter()
        .map(|r| (text(&r[0]), text(&r[1])))
        .collect();
    assert_eq!(
        rows,
        [
            ("id".into(), "id".into()),
            ("who".into(), "name".into()),
            ("big".into(), "big".into())
        ]
    );
    let saved = Dataset::read_sav(&file).unwrap();
    let names: Vec<&str> = saved.variable_names().collect();
    assert_eq!(names, ["id", "who", "big"]);
    assert_eq!(numbers(&saved, "big"), [Some(10.0), Some(20.0), Some(30.0)]);
    assert_eq!(strings(&saved, "who"), ["Ann", "Bob", "Cy"]);
    assert_eq!(s.dataset().unwrap().case_count(), 2);
    // temporary changes reach the file; the dataset keeps its own
    run(
        &mut s,
        &format!("TEMPORARY.\nCOMPUTE id = id + 100.\nXSAVE OUTFILE='{file}'.\nEXECUTE."),
    );
    let saved = Dataset::read_sav(&file).unwrap();
    assert_eq!(numbers(&saved, "id"), [Some(101.0), Some(102.0)]);
    assert_eq!(numbers(s.dataset().unwrap(), "id"), [Some(1.0), Some(2.0)]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn duplicate_xsave_commands_leave_every_file_in_the_pass_untouched() {
    let dir = folder("xsave-duplicate");
    let file = dir.join("readings.sav");
    let text = dir.join("readings.txt");
    std::fs::write(&file, b"original").unwrap();
    let result = session().run(
        &format!(
            "WRITE OUTFILE='{}' /id.\nXSAVE OUTFILE='{}'.\n\
             DO IF id > 50.\nxsa out='{}'.\nEND IF.\nEXECUTE.",
            text.display(),
            file.display(),
            file.display(),
        ),
        None,
    );
    let contents = std::fs::read(&file).unwrap();
    let wrote_text = text.exists();
    std::fs::remove_dir_all(dir).unwrap();

    let errors = result.unwrap_err();
    assert!(
        errors[0].message.contains("two XSAVE commands"),
        "{errors:?}"
    );
    assert_eq!(contents, b"original");
    assert!(!wrote_text);
}

#[cfg(unix)]
#[test]
fn checking_xsave_leaves_destination_directory_untouched() {
    use std::fs::{File, FileTimes};
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;
    use std::time::{Duration, UNIX_EPOCH};

    let dir = folder("xsave-check");
    let first = dir.join("north.sav");
    let second = dir.join("south.sav");
    let existing = dir.join("Kept.sav");
    let alternate = dir.join("kept.sav");
    let link = dir.join("current.sav");
    std::fs::write(&existing, b"sentinel").unwrap();
    std::os::unix::fs::symlink("north.sav", &link).unwrap();
    File::open(&dir)
        .unwrap()
        .set_times(FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(1_234_567_890)))
        .unwrap();
    let before = std::fs::metadata(&dir).unwrap().modified().unwrap();
    let syntax = |a: &Path, b: &Path| {
        format!(
            "XSAVE OUT='{}'.\nXSAVE OUT='{}'.\nEXECUTE.",
            a.display(),
            b.display()
        )
    };
    let mut session = session();
    session.check(&syntax(&first, &second), None).unwrap();
    for (a, b) in [(&first, &first), (&first, &link)] {
        let errors = session.check(&syntax(a, b), None).unwrap_err();
        assert!(
            errors[0].message.contains("two XSAVE commands"),
            "{errors:?}"
        );
    }
    if std::fs::metadata(&alternate).ok().is_some_and(|alias| {
        let original = std::fs::metadata(&existing).unwrap();
        (alias.dev(), alias.ino()) == (original.dev(), original.ino())
    }) {
        let errors = session
            .check(&syntax(&existing, &alternate), None)
            .unwrap_err();
        assert!(
            errors[0].message.contains("two XSAVE commands"),
            "{errors:?}"
        );
    }
    let after = std::fs::metadata(&dir).unwrap().modified().unwrap();
    let entries = std::fs::read_dir(&dir).unwrap().count();
    let contents = std::fs::read(&existing).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(after, before);
    assert_eq!(entries, 2);
    assert_eq!(contents, b"sentinel");
}

#[test]
fn xsave_stops_before_writing_when_destinations_cannot_be_distinguished() {
    let dir = folder("xsave-no-staging");
    let text = dir.join("queued.txt");
    let earlier = dir.join("earlier.sav");
    let missing = dir.join("missing");
    let first = missing.join("Report.sav");
    let second = missing.join("report.sav");
    let syntax = format!(
        "WRITE OUT='{}' /id.\nXSAVE OUT='{}'.\nXSAVE OUT='{}'.\nXSAVE OUT='{}'.\nEXECUTE.",
        text.display(),
        earlier.display(),
        first.display(),
        second.display()
    );
    session().check(&syntax, None).unwrap();
    let errors = session().run(&syntax, None).unwrap_err();
    let entries = std::fs::read_dir(&dir).unwrap().count();
    std::fs::remove_dir_all(dir).unwrap();
    assert!(
        errors[0]
            .message
            .contains("cannot verify that XSAVE destinations")
            && errors[0].message.contains("earlier.sav")
            && errors[0].message.contains("Report.sav"),
        "{errors:?}"
    );
    assert_eq!(entries, 0);
}

#[test]
fn xsave_writes_distinct_new_files_after_queued_text() {
    let dir = folder("xsave-text");
    let text = dir.join("queued.txt");
    let first = dir.join("north.sav");
    let second = dir.join("south.sav");
    let unused = dir.join("unused.sav");
    run(
        &mut session(),
        &format!(
            "WRITE OUT='{}' BOM=NO /id.\nXSAVE OUT='{}'.\nCOMPUTE id = id + 29.\nXSAVE OUT='{}'.\n\
             DO IF id > 50.\nXSAVE OUT='{}'.\nEND IF.\nEXECUTE.",
            text.display(),
            first.display(),
            second.display(),
            unused.display()
        ),
    );
    let text = std::fs::read_to_string(text).unwrap();
    let north = Dataset::read_sav(first).unwrap();
    let south = Dataset::read_sav(second).unwrap();
    assert!(!unused.exists());
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(text.split_whitespace().collect::<Vec<_>>(), ["1", "2", "3"]);
    assert_eq!(numbers(&north, "id"), [Some(1.0), Some(2.0), Some(3.0)]);
    assert_eq!(numbers(&south, "id"), [Some(30.0), Some(31.0), Some(32.0)]);
}

#[test]
fn xsave_keeps_the_dictionary_for_an_empty_data_pass() {
    let dir = folder("xsave-empty-pass");
    let file = dir.join("empty.sav");
    let mut session = session();
    run(&mut session, "SELECT IF id > 50.\nEXECUTE.");
    run(
        &mut session,
        &format!("XSAVE OUT='{}'.\nEXECUTE.", file.display()),
    );
    let saved = Dataset::read_sav(file).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(saved.case_count(), 0);
    assert_eq!(
        saved.variable_names().collect::<Vec<_>>(),
        ["id", "name", "score"]
    );
}

#[test]
fn xsave_respects_destination_directory_case() {
    let dir = folder("xsave-case");
    let marker = dir.join("CaseMarker");
    std::fs::write(&marker, b"sentinel").unwrap();
    let insensitive = dir.join("casemarker").exists();
    std::fs::remove_file(marker).unwrap();
    let upper = dir.join("Report.sav");
    let lower = dir.join("report.sav");
    let text = dir.join("queued.txt");
    let result = session().run(
        &format!(
            "WRITE OUT='{}' /id.\nXSAVE OUT='{}'.\nCOMPUTE id = id + 18.\nXSAVE OUT='{}'.\nEXECUTE.",
            text.display(),
            upper.display(),
            lower.display()
        ),
        None,
    );
    if insensitive {
        let files = (upper.exists(), lower.exists());
        let entries = std::fs::read_dir(&dir).unwrap().count();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(files, (false, false));
        assert_eq!(entries, 0);
        let errors = result.expect_err("the case variants designate the same destination");
        assert!(
            errors[0].message.contains("two XSAVE commands"),
            "{errors:?}"
        );
    } else {
        result.unwrap();
        let first = Dataset::read_sav(&upper).unwrap();
        let second = Dataset::read_sav(&lower).unwrap();
        assert!(text.exists());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(numbers(&first, "id"), [Some(1.0), Some(2.0), Some(3.0)]);
        assert_eq!(numbers(&second, "id"), [Some(19.0), Some(20.0), Some(21.0)]);
    }
}

#[test]
fn xsave_respects_unicode_aliases_in_empty_destination_directories() {
    for (index, (first, second)) in [
        ("État.sav", "état.sav"),
        ("Õhtu.sav", "õhtu.sav"),
        ("Etat.sav", "État.sav"),
        ("Quartierstraße.sav", "Quartierstrasse.sav"),
        ("Écluse.sav", "E\u{301}cluse.sav"),
        ("Fa\u{ad}hren.sav", "Fahren.sav"),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = folder(&format!("xsave-unicode-{index}"));
        let oracle = dir.join("oracle");
        std::fs::create_dir(&oracle).unwrap();
        std::fs::write(oracle.join(first), b"sentinel").unwrap();
        let aliases = oracle.join(second).exists();
        std::fs::remove_file(oracle.join(first)).unwrap();
        std::fs::remove_dir(oracle).unwrap();
        let first = dir.join(first);
        let second = dir.join(second);
        let result = session().run(
            &format!(
                "XSAVE OUT='{}'.\nCOMPUTE id = id + 24.\nXSAVE OUT='{}'.\nEXECUTE.",
                first.display(),
                second.display()
            ),
            None,
        );
        if aliases {
            let files = (first.exists(), second.exists());
            let entries = std::fs::read_dir(&dir).unwrap().count();
            std::fs::remove_dir_all(dir).unwrap();
            assert_eq!(files, (false, false));
            assert_eq!(entries, 0);
            let errors = result.expect_err("the case variants designate the same destination");
            assert!(
                errors[0].message.contains("two XSAVE commands"),
                "{errors:?}"
            );
        } else {
            result.unwrap();
            let saved_first = Dataset::read_sav(&first).unwrap();
            let saved_second = Dataset::read_sav(&second).unwrap();
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
            std::fs::remove_dir_all(dir).unwrap();
            assert_eq!(
                numbers(&saved_first, "id"),
                [Some(1.0), Some(2.0), Some(3.0)]
            );
            assert_eq!(
                numbers(&saved_second, "id"),
                [Some(25.0), Some(26.0), Some(27.0)]
            );
        }
    }
}

#[test]
fn duplicate_xsave_commands_in_an_input_program_create_no_file() {
    let dir = folder("input-xsave-duplicate");
    let file = dir.join("loads.sav");
    let result = Session::default().run(
        &format!(
            "INPUT PROGRAM.\nDATA LIST LIST /load.\nDO IF load < 50.\nXSAVE OUTFILE='{}'.\n\
             ELSE.\nXSAVE OUTFILE='{}'.\nEND IF.\nEND INPUT PROGRAM.\n\
             BEGIN DATA\n23\n91\nEND DATA.",
            file.display(),
            file.display(),
        ),
        None,
    );
    let wrote_file = file.exists();
    std::fs::remove_dir_all(dir).unwrap();

    let errors = result.unwrap_err();
    assert!(
        errors[0].message.contains("two XSAVE commands"),
        "{errors:?}"
    );
    assert!(!wrote_file);
}

#[test]
fn duplicate_xsave_commands_resolve_file_handles_and_parent_directories() {
    let dir = folder("xsave-alias");
    let subdir = dir.join("staging");
    std::fs::create_dir(&subdir).unwrap();
    let file = dir.join("report.sav");
    let alias = subdir.join("../report.sav");
    let result = session().run(
        &format!(
            "FILE HANDLE report /NAME='{}'.\nXSAVE OUTFILE=report.\n\
             XSAVE OUTFILE='{}'.\nEXECUTE.",
            alias.display(),
            file.display(),
        ),
        None,
    );
    let wrote_file = file.exists();
    std::fs::remove_dir_all(dir).unwrap();

    let errors = result.unwrap_err();
    assert!(
        errors[0].message.contains("two XSAVE commands"),
        "{errors:?}"
    );
    assert!(!wrote_file);
}

#[cfg(windows)]
#[test]
fn xsave_rejects_ordinary_windows_trailing_dot_and_space_aliases() {
    for (suffix, alias) in [("dot", "report.sav."), ("space", "report.sav ")] {
        for (mode, source) in [
            (
                "pinned",
                format!("XSAVE OUT='report.sav'.\nXSAVE OUT='{alias}'.\nEXECUTE."),
            ),
            (
                "encoded-handle",
                format!(
                    "FILE HANDLE saved /NAME='{alias}' /ENCODING='UTF-8'.\n\
                     XSAVE OUT='report.sav'.\nXSAVE OUT=saved.\nEXECUTE."
                ),
            ),
            (
                "input-program",
                format!(
                    "INPUT PROGRAM.\nDATA LIST LIST /load.\nDO IF load < 50.\n\
                     XSAVE OUT='report.sav'.\nELSE.\nXSAVE OUT='{alias}'.\nEND IF.\n\
                     END INPUT PROGRAM.\nBEGIN DATA\n23\n91\nEND DATA."
                ),
            ),
        ] {
            let dir = folder(&format!("xsave-win32-{mode}-{suffix}"));
            let canonical = dir.canonicalize().unwrap();
            let canonical = canonical.to_str().unwrap();
            let ordinary = if let Some(unc) = canonical.strip_prefix(r"\\?\UNC\") {
                PathBuf::from(format!(r"\\{unc}"))
            } else {
                PathBuf::from(canonical.strip_prefix(r"\\?\").unwrap_or(canonical))
            };
            let mut session = session();
            session.set_work_dir(ordinary).unwrap();
            let result = session.run(&source, None);
            let entries = std::fs::read_dir(&dir).unwrap().count();
            std::fs::remove_dir_all(dir).unwrap();
            let Err(errors) = result else {
                panic!("{mode}: {alias:?} aliases report.sav");
            };
            assert!(
                errors[0].message.contains("two XSAVE commands"),
                "{errors:?}"
            );
            assert_eq!(entries, 0, "{mode}: {alias:?}");
        }
    }
}

#[cfg(windows)]
#[test]
fn xsave_preserves_literal_windows_output_names() {
    let dir = folder("xsave-windows-verbatim");
    let verbatim = dir.canonicalize().unwrap();
    let first = verbatim.join("report.sav");
    let second = verbatim.join("report.sav.");
    run(
        &mut session(),
        &format!(
            "XSAVE OUT='{}'.\nCOMPUTE id = id + 24.\nXSAVE OUT='{}'.\nEXECUTE.",
            first.display(),
            second.display()
        ),
    );
    let saved_first = Dataset::read_sav(&first).unwrap();
    let saved_second = Dataset::read_sav(&second).unwrap();
    std::fs::remove_dir_all(verbatim).unwrap();
    assert_eq!(
        numbers(&saved_first, "id"),
        [Some(1.0), Some(2.0), Some(3.0)]
    );
    assert_eq!(
        numbers(&saved_second, "id"),
        [Some(25.0), Some(26.0), Some(27.0)]
    );
}

#[cfg(unix)]
#[test]
fn duplicate_xsave_commands_resolve_a_link_to_a_new_file() {
    let dir = folder("xsave-link");
    let file = dir.join("survey.sav");
    let link = dir.join("current.sav");
    std::os::unix::fs::symlink("survey.sav", &link).unwrap();
    let result = session().run(
        &format!(
            "XSAVE OUTFILE='{}'.\nXSAVE OUTFILE='{}'.\nEXECUTE.",
            link.display(),
            file.display()
        ),
        None,
    );
    let wrote_file = file.exists();
    std::fs::remove_dir_all(dir).unwrap();

    let errors = result.unwrap_err();
    assert!(
        errors[0].message.contains("two XSAVE commands"),
        "{errors:?}"
    );
    assert!(!wrote_file);
}

#[test]
fn xsave_can_write_from_one_input_program_command() {
    let dir = folder("input-xsave-single");
    let file = dir.join("cycles.sav");
    let mut session = Session::default();
    run(
        &mut session,
        &format!(
            "INPUT PROGRAM.\nDATA LIST FREE /cycles.\nXSAVE OUTFILE='{}'.\n\
             END INPUT PROGRAM.\nBEGIN DATA\n39 84 57\nEND DATA.",
            file.display(),
        ),
    );
    let saved = Dataset::read_sav(&file).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    let expected = [Some(39.0), Some(84.0), Some(57.0)];
    assert_eq!(numbers(&saved, "cycles"), expected);
    assert_eq!(numbers(session.dataset().unwrap(), "cycles"), expected);
}

#[test]
fn xsave_can_run_in_a_loop_or_reuse_a_file_in_a_later_pass() {
    let dir = folder("xsave-separate");
    let file = dir.join("summary.sav");
    let other = dir.join("detail.sav");
    run(
        &mut session(),
        &format!(
            "XSAVE OUTFILE='{}'.\nLOOP #i = 1 TO 2.\nCOMPUTE reading = id * 13 + #i.\n\
             XSAVE OUTFILE='{}'.\nEND LOOP.\nEXECUTE.\n\
             COMPUTE id = id + 71.\nXSAVE OUTFILE='{}'.\nEXECUTE.",
            file.display(),
            other.display(),
            file.display(),
        ),
    );
    let summary = Dataset::read_sav(&file).unwrap();
    let detail = Dataset::read_sav(&other).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(
        numbers(&summary, "id"),
        [Some(72.0), Some(73.0), Some(74.0)]
    );
    assert_eq!(
        numbers(&detail, "reading"),
        [
            Some(14.0),
            Some(15.0),
            Some(27.0),
            Some(28.0),
            Some(40.0),
            Some(41.0)
        ],
    );
}

#[test]
fn xsave_inside_do_repeat_stops_the_run_before_file_writes() {
    let dir = folder("xsave-repeat");
    let inside = dir.join("inside.sav");
    let earlier = dir.join("earlier.sav");
    let mut s = session();
    let result = s.run(
        &format!(
            "SAVE OUTFILE='{}'.\nDO REPEAT offset = 17.\n  COMPUTE id = id + offset.\n  \
             DO REPEAT extra = 29.\n    xsa out='{}'.\n  END REPEAT.\nEND REPEAT.\nEXECUTE.",
            earlier.display(),
            inside.display()
        ),
        None,
    );
    let files_written = (earlier.exists(), inside.exists());
    std::fs::remove_dir_all(dir).unwrap();
    assert_eq!(files_written, (false, false));
    let errors = result.unwrap_err();
    assert_eq!(errors.len(), 1);
    let error = &errors[0];
    assert_eq!(error.kind, "syntax");
    assert_eq!(error.message, "XSAVE cannot run inside DO REPEAT");
    assert_eq!((error.line, error.column), (Some(5), Some(5)));
    assert_eq!(
        numbers(s.dataset().unwrap(), "id"),
        [Some(1.0), Some(2.0), Some(3.0)]
    );
}

#[test]
fn finish_ends_the_run() {
    let mut s = Session::default();
    // what follows FINISH is not read, so even broken syntax there is no error
    let result = run(&mut s, "ECHO 'a'.\nFINISH.\nECHO 'b'.\nNOT A 'command.\n");
    let names: Vec<&str> = result.commands.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["ECHO", "FINISH"]);
    // FINISH in an inserted file ends the whole run
    let dir = std::env::temp_dir().join(format!("statscraft-finish-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("inner.sps"),
        "ECHO 'inner'.\nFINISH.\nECHO 'skipped'.\n",
    )
    .unwrap();
    let source = format!(
        "INSERT FILE='{}'.\nECHO 'after'.\n",
        dir.join("inner.sps").display()
    );
    let result = run(&mut s, &source);
    let texts: Vec<&Cell> = tables(&result).iter().map(|t| &t.rows[0][0]).collect();
    assert_eq!(texts, [&Cell::Text("inner".into())]);
    // with a range of lines only a FINISH inside it counts
    let result = s.run("FINISH.\nECHO 'b'.\n", Some((2, 2))).unwrap();
    assert_eq!(result.commands.len(), 1);
    let result = s
        .run("ECHO 'a'.\nFINISH.\nECHO 'b'.\n", Some((2, 3)))
        .unwrap();
    assert_eq!(result.commands.len(), 1);
    std::fs::remove_dir_all(dir).unwrap();
}
