//! OMS, OMSEND, OMSINFO and OMSLOG: which output each request takes, what stays in the
//! results, and the files the requests write, read back value by value.

use crate::common::titles;
use statscraft_data::{Dataset, Values};
use statscraft_engine::session::Session;
use statscraft_engine::{Table, cell_text};
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("statscraft-oms-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Invented scores of five people in two groups.
const DATA: &str = "DATA LIST FREE / score grp.\nBEGIN DATA\n1 1 2 1 2 2 3 2 5 1\nEND DATA.\n";

fn run(session: &mut Session, source: &str) -> (Vec<Table>, Vec<String>) {
    let result = session
        .run(source, None)
        .unwrap_or_else(|e| panic!("{source}\n{e:?}"));
    let tables = result.commands.iter().flat_map(|c| c.tables.clone());
    let warnings = result.commands.iter().flat_map(|c| c.warnings.clone());
    (tables.collect(), warnings.collect())
}

/// Every case of a data file as name=value pairs.
fn cases(path: &std::path::Path) -> Vec<String> {
    let data = Dataset::read_sav(path).unwrap();
    (0..data.case_count())
        .map(|case| {
            let fields: Vec<String> = data
                .variables()
                .map(|v| {
                    let value = match v.values() {
                        Values::Numeric(n) => n.get(case).map_or(".".into(), |x| format!("{x}")),
                        Values::String(s) => s.get(case).trim_end().to_string(),
                    };
                    format!("{}={value}", v.name())
                })
                .collect();
            fields.join(" ")
        })
        .collect()
}

fn path_text(path: &std::path::Path) -> String {
    path.display().to_string()
}

#[test]
fn frequencies_and_descriptives_tables_become_data_files() {
    let dir = folder("sav");
    let (freq, desc) = (dir.join("freq.sav"), dir.join("desc.sav"));
    let mut s = Session::default();
    run(&mut s, DATA);
    let (tables, _) = run(
        &mut s,
        &format!(
            "OMS /SELECT TABLES /IF COMMANDS=['Frequencies'] SUBTYPES=['Frequencies']\n\
             \x20 /DESTINATION FORMAT=SAV OUTFILE='{}'.\n\
             OMS /IF SUBTYPES=['descriptive*'] /DESTINATION FORMAT=SAV OUTFILE='{}' NUMBERED.\n\
             FREQUENCIES grp /STATISTICS=MEAN.\n\
             DESCRIPTIVES score.\n\
             OMSEND.",
            path_text(&freq),
            path_text(&desc)
        ),
    );
    // the results keep everything
    assert_eq!(
        titles(&tables),
        ["Statistics", "grp", "Descriptive Statistics"]
    );
    assert_eq!(
        cases(&freq),
        [
            "Command_=FREQUENCIES Subtype_=Frequencies Label_=grp Var1=valid Var2=1 Var3= Frequency=3 Percent=60 ValidPercent=60 CumulativePercent=60",
            "Command_=FREQUENCIES Subtype_=Frequencies Label_=grp Var1=valid Var2=2 Var3= Frequency=2 Percent=40 ValidPercent=40 CumulativePercent=100",
            "Command_=FREQUENCIES Subtype_=Frequencies Label_=grp Var1=total Var2= Var3= Frequency=5 Percent=100 ValidPercent=. CumulativePercent=.",
        ]
    );
    // score 1 2 2 3 5: squared deviations from 2.6 sum to 9.2, so the SD is sqrt(9.2 / 4)
    let desc_cases = cases(&desc);
    assert_eq!(
        desc_cases,
        [
            "Command_=DESCRIPTIVES Subtype_=Descriptive Statistics Label_=Descriptive Statistics TableNumber_=1 Var1=score Var2= N=5 Mean=2.6 StdDev=1.5165750888103102 Minimum=1 Maximum=5",
            "Command_=DESCRIPTIVES Subtype_=Descriptive Statistics Label_=Descriptive Statistics TableNumber_=1 Var1=Valid N (listwise) Var2= N=5 Mean=. StdDev=. Minimum=. Maximum=.",
            "Command_=DESCRIPTIVES Subtype_=Descriptive Statistics Label_=Descriptive Statistics TableNumber_=1 Var1=Missing N (listwise) Var2= N=0 Mean=. StdDev=. Minimum=. Maximum=.",
        ]
    );
    let data = Dataset::read_sav(&desc).unwrap();
    let Values::Numeric(sd) = data.variable("StdDev").unwrap().values() else {
        panic!()
    };
    assert!((sd.get(0).unwrap() - (9.2f64 / 4.0).sqrt()).abs() < 1e-12);
    assert_eq!(data.variable("StdDev").unwrap().label(), Some("Std Dev"));
}

#[test]
fn outputset_keeps_existing_entries_and_numbers_repeated_output() {
    let dir = folder("outputset-numbered");
    let existing = dir.join("Statistics.sav");
    std::fs::write(&existing, b"existing output").unwrap();
    std::fs::create_dir(dir.join("Statistics_1.sav")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("missing.sav", dir.join("Statistics_2.sav")).unwrap();

    let mut session = Session::default();
    run(&mut session, DATA);
    run(
        &mut session,
        &format!(
            "OMS /SELECT TABLES /IF SUBTYPES=['Statistics']
 /DESTINATION FORMAT=SAV OUTP=SUBT FOLDER='{}' NUMBERED.
FREQUENCIES score /STATISTICS=MEAN.
FREQUENCIES score /STATISTICS=MEAN.",
            path_text(&dir)
        ),
    );
    let first = if cfg!(unix) { 3 } else { 2 };
    for (number, suffix) in (first..).take(2).enumerate() {
        let rows = cases(&dir.join(format!("Statistics_{suffix}.sav")));
        assert!(
            rows.iter()
                .all(|row| row.contains(&format!("TableNumber_={}", number + 1)))
        );
        assert!(rows.iter().any(|row| row.contains("2.6")));
    }
    assert_eq!(std::fs::read(&existing).unwrap(), b"existing output");
    assert!(dir.join("Statistics_1.sav").is_dir());
    #[cfg(unix)]
    {
        assert_eq!(
            std::fs::read_link(dir.join("Statistics_2.sav")).unwrap(),
            PathBuf::from("missing.sav")
        );
        assert!(!dir.join("missing.sav").exists());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn outputset_requests_in_one_folder_keep_their_own_tables_and_options() {
    let dir = folder("outputset-shared-folder");
    let existing = dir.join("Descriptive Statistics.sav");
    std::fs::write(&existing, b"existing output").unwrap();

    let mut session = Session::default();
    run(&mut session, DATA);
    let (_, warnings) = run(
        &mut session,
        &format!(
            "OMS /SELECT TABLES /IF SUBTYPES=['Statistics' 'Descriptive Statistics']
 /DESTINATION FORMAT=SAV OUTPUTSET=SUBTYPES FOLDER='{folder}' NUMBERED='PlainSeq'
 /TAG='plain'.
OMS /SELECT TABLES /IF SUBTYPES=['Descriptive Statistics']
 /DESTINATION FORMAT=SAV OUTPUTSET=SUBTYPES FOLDER='{folder}' NUMBERED='PivotSeq'
 /COLUMNS DIMNAMES=['variable'] /TAG='pivot'.
DESCRIPTIVES score grp.
FREQUENCIES grp /STATISTICS=MEAN.",
            folder = path_text(&dir)
        ),
    );
    assert!(warnings.is_empty(), "{warnings:?}");

    let plain = cases(&dir.join("Descriptive Statistics_1.sav"));
    let pivot_path = dir.join("Descriptive Statistics_2.sav");
    assert!(pivot_path.is_file(), "both requests selected the table");
    let pivot = cases(&pivot_path);
    assert!(plain.iter().all(|row| row.contains("PlainSeq=1 ")));
    assert!(plain.iter().all(|row| !row.contains("PivotSeq=")));
    assert!(plain[0].contains("Var1=score Var2= N=5 Mean=2.6 "));
    assert!(plain[1].contains("Var1=grp Var2= N=5 Mean=1.4 "));
    assert!(pivot.iter().all(|row| row.contains("PivotSeq=1 ")));
    assert!(pivot.iter().all(|row| !row.contains("PlainSeq=")));
    assert!(pivot[1].contains("Var2=Mean score=2.6 grp=1.4 "));

    let frequencies_path = dir.join("Statistics.sav");
    let frequencies = cases(&frequencies_path);
    assert!(!frequencies.is_empty());
    assert!(frequencies.iter().all(|row| row.contains("PlainSeq=2 ")));
    assert!(frequencies.iter().any(|row| row.ends_with("grp=1.4")));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 4);

    let (tables, warnings) = run(
        &mut session,
        "OMSEND TAG=['plain'].
OMSINFO.
FREQUENCIES grp /STATISTICS=MEAN.
DESCRIPTIVES grp.
OMSEND TAG=['pivot'].",
    );
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(tables[0].title, "OMS Requests");
    assert_eq!(tables[0].rows.len(), 1);
    assert_eq!(cell_text(&tables[0], 0, 0), "pivot");
    let later = cases(&dir.join("Descriptive Statistics_3.sav"));
    assert!(later.iter().all(|row| row.contains("PivotSeq=2 ")));
    assert!(later[1].contains("Var2=Mean grp=1.4 "));
    assert_eq!(cases(&frequencies_path), frequencies);
    assert_eq!(cases(&pivot_path), pivot);
    assert_eq!(std::fs::read(&existing).unwrap(), b"existing output");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 5);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn outputset_labels_make_only_the_final_folder() {
    let dir = folder("outputset-labels");
    let labels = dir.join("labels");
    let mut session = Session::default();
    run(&mut session, DATA);
    run(
        &mut session,
        &format!(
            "VARIABLE LABELS grp 'Sector: east/west?'.
OMS /SELECT TABLES /IF SUBTYPES=['Frequencies']
 /DESTINATION FORMAT=TEXT OUTPUTSET=LABELS FOLDER='{}'.
FREQUENCIES grp.",
            path_text(&labels)
        ),
    );
    let text = std::fs::read_to_string(labels.join("Sector_ east_west_.txt")).unwrap();
    assert!(text.contains("Sector: east/west?"), "{text}");
    run(
        &mut session,
        "VARIABLE LABELS grp 'CON.details'.\nFREQUENCIES grp.",
    );
    assert!(labels.join("CON_.details.txt").is_file());

    let missing = dir.join("missing").join("labels");
    let error = session
        .run(
            &format!(
                "OMS /DESTINATION FORMAT=TEXT OUTPUTSET=LABELS FOLDER='{}'.",
                path_text(&missing)
            ),
            None,
        )
        .unwrap_err();
    assert!(error[0].message.contains("does not exist"), "{error:?}");
    assert!(!dir.join("missing").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn outputset_concurrent_exports_each_claim_a_filename() {
    let dir = folder("outputset-concurrent");
    let source = format!(
        "{DATA}OMS /SELECT TABLES /IF SUBTYPES=['Statistics']
 /DESTINATION FORMAT=XLSX OUTPUTSET=SUBTYPES FOLDER='{}'.
FREQUENCIES score /STATISTICS=MEAN.",
        path_text(&dir)
    );
    let ready = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                let mut session = Session::default();
                ready.wait();
                let (_, warnings) = run(&mut session, &source);
                assert!(warnings.is_empty(), "{warnings:?}");
            });
        }
    });
    for name in ["Statistics.xlsx", "Statistics_1.xlsx"] {
        let bytes = std::fs::read(dir.join(name)).unwrap();
        assert!(bytes.starts_with(b"PK"));
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
#[cfg(unix)]
fn outputset_uses_native_folder_paths_and_check_creates_nothing() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let dir = folder("outputset-native");
    let parent = dir.join(OsString::from_vec(b"out-\xFF".to_vec()));
    std::fs::create_dir(&parent).unwrap();
    let mut session = Session::default();
    session.set_work_dir(parent.clone()).unwrap();
    run(&mut session, DATA);
    let source = "OMS /SELECT TABLES /IF SUBTYPES=['Statistics']
 /DESTINATION FORMAT=HTML OUTPUTSET=SUBTYPES FOLDER='tables'.
FREQUENCIES score /STATISTICS=MEAN.";
    session.check(source, None).unwrap();
    assert!(!parent.join("tables").exists());
    let (_, warnings) = run(&mut session, source);
    assert!(warnings.is_empty(), "{warnings:?}");
    let file = parent.join("tables").join("Statistics.html");
    assert!(std::fs::read_to_string(file).unwrap().contains("2.6"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn outputset_continues_other_writes_and_numbers_only_successes() {
    let dir = folder("outputset-write-failure");
    let destination = dir.join("tables");
    let healthy = dir.join("healthy");
    let mut session = Session::default();
    run(&mut session, DATA);
    run(
        &mut session,
        &format!(
            "OMS /SELECT TABLES /IF SUBTYPES=['Statistics']
 /DESTINATION FORMAT=SAV OUTPUTSET=SUBTYPES FOLDER='{}' VIEWER=NO NUMBERED.
OMS /SELECT TABLES /IF SUBTYPES=['Statistics' 'Frequencies']
 /DESTINATION FORMAT=SAV OUTPUTSET=SUBTYPES FOLDER='{}' VIEWER=NO NUMBERED.
OMS /SELECT WARNINGS /DESTINATION VIEWER=NO.",
            path_text(&destination),
            path_text(&healthy)
        ),
    );
    std::fs::remove_dir(&destination).unwrap();
    std::fs::write(&destination, b"keep this").unwrap();

    let (tables, warnings) = run(
        &mut session,
        "FREQUENCIES score /STATISTICS=MEAN /PERCENTILES=25 /FORMAT=DVALUE.",
    );
    let stats = healthy.join("Statistics.sav");
    let frequencies = healthy.join("Frequencies.sav");
    assert!(
        stats.is_file() && frequencies.is_file(),
        "the second request should write both tables"
    );
    let first = cases(&stats);
    assert!(first.iter().all(|row| row.contains("TableNumber_=1 ")));
    assert!(first.iter().any(|row| row.ends_with("score=2.6")));
    let second = cases(&frequencies);
    assert!(second.iter().all(|row| row.contains("TableNumber_=2 ")));
    assert!(second[0].contains("Frequency=1 Percent=20 "));
    assert_eq!(titles(&tables), ["Statistics"]);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("OMS: cannot stage output"));
    assert_eq!(std::fs::read(&destination).unwrap(), b"keep this");

    std::fs::remove_file(&destination).unwrap();
    std::fs::create_dir(&destination).unwrap();
    let (tables, warnings) = run(&mut session, "FREQUENCIES grp /STATISTICS=MEAN.");
    assert!(tables.is_empty() && warnings.is_empty(), "{warnings:?}");
    let recovered = cases(&destination.join("Statistics.sav"));
    assert!(recovered.iter().all(|row| row.contains("TableNumber_=1 ")));
    assert!(recovered.iter().any(|row| row.ends_with("grp=1.4")));
    let continued = cases(&healthy.join("Statistics_1.sav"));
    assert!(continued.iter().all(|row| row.contains("TableNumber_=3 ")));
    assert!(continued.iter().any(|row| row.ends_with("grp=1.4")));
    let continued = cases(&healthy.join("Frequencies_1.sav"));
    assert!(continued.iter().all(|row| row.contains("TableNumber_=4 ")));
    assert!(continued[0].contains("Frequency=3 Percent=60 "));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn failed_sav_outfile_shows_selected_tables_with_mismatched_row_labels() {
    let dir = folder("unwritable-with-row-label-mismatch");
    let outfile = dir.join("missing").join("tables.sav");
    let mut session = Session::default();
    run(&mut session, DATA);
    let (tables, warnings) = run(
        &mut session,
        &format!(
            "OMS /SELECT TABLES /EXCEPTIF LABELS=['grp']
 /DESTINATION FORMAT=SAV OUTFILE='{outfile}' VIEWER=NO NUMBERED.
OMS /SELECT TABLES /IF LABELS=['score']
 /DESTINATION FORMAT=SAV OUTFILE='{outfile}' VIEWER=NO.
OMS /SELECT TABLES /IF LABELS=['grp'] /DESTINATION VIEWER=NO.
FREQUENCIES score grp /STATISTICS=MEAN.",
            outfile = path_text(&outfile)
        ),
    );
    assert_eq!(titles(&tables), ["Statistics", "score"]);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings[0].contains("it was left out of that file"));
    assert!(warnings[1].contains(&path_text(&outfile)));
    assert!(!outfile.exists());

    std::fs::create_dir(outfile.parent().unwrap()).unwrap();
    let (tables, warnings) = run(&mut session, "FREQUENCIES score /STATISTICS=NONE.");
    assert!(tables.is_empty());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("it was left out of that file"));
    assert!(
        !outfile.exists(),
        "a row-label mismatch alone should leave the file absent"
    );

    let (tables, warnings) = run(
        &mut session,
        "OMS /SELECT TABLES /IF SUBTYPES=['Statistics'] /DESTINATION VIEWER=YES.
FREQUENCIES score grp /STATISTICS=MEAN.",
    );
    assert_eq!(titles(&tables), ["Statistics"]);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("it was left out of that file"));
    let saved = cases(&outfile);
    assert_eq!(saved.len(), 6);
    assert!(saved.iter().all(|row| row.contains("Subtype_=Statistics ")));
    assert!(saved[2].contains("TableNumber_=1 ") && saved[2].ends_with("score=2.6 grp=1.4"));
    assert!(saved[5].contains("TableNumber_=2 ") && saved[5].ends_with("score=2.6 grp=1.4"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn failed_shared_outfile_allows_outputset_and_retains_its_tables_for_retry() {
    let dir = folder("outputset-with-failed-outfile");
    let outfile = dir.join("missing").join("combined.sav");
    let outputset = dir.join("single");
    let mut session = Session::default();
    run(&mut session, DATA);
    let (tables, warnings) = run(
        &mut session,
        &format!(
            "OMS /SELECT TABLES /IF SUBTYPES=['Statistics']
 /DESTINATION FORMAT=SAV OUTFILE='{outfile}' VIEWER=NO NUMBERED.
OMS /SELECT TABLES /IF COMMANDS=['Frequencies'] SUBTYPES=['Statistics']
 /DESTINATION FORMAT=SAV OUTFILE='{outfile}' VIEWER=NO.
OMS /SELECT TABLES /IF SUBTYPES=['Frequencies']
 /DESTINATION FORMAT=SAV OUTPUTSET=SUBTYPES FOLDER='{}' VIEWER=NO.
FREQUENCIES score /STATISTICS=MEAN.",
            path_text(&outputset),
            outfile = path_text(&outfile)
        ),
    );
    let frequency = outputset.join("Frequencies.sav");
    assert!(frequency.is_file(), "the OUTPUTSET should write its table");
    assert!(cases(&frequency)[0].contains("Frequency=1 Percent=20 "));
    assert_eq!(titles(&tables), ["Statistics"]);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("OMS: "), "{warnings:?}");
    assert!(!outfile.exists());

    std::fs::create_dir(outfile.parent().unwrap()).unwrap();
    let (tables, warnings) = run(&mut session, "FREQUENCIES grp /STATISTICS=MEAN.");
    assert!(tables.is_empty() && warnings.is_empty(), "{warnings:?}");
    let shared = cases(&outfile);
    assert_eq!(shared.len(), 6);
    assert!(shared[2].contains("TableNumber_=1 ") && shared[2].contains("score=2.6"));
    assert!(shared[5].contains("TableNumber_=2 ") && shared[5].contains("grp=1.4"));
    assert!(outputset.join("Frequencies_1.sav").is_file());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn end_of_run_oms_routing_keeps_the_failed_item_and_its_warning() {
    let dir = folder("outputset-late");
    let outfile = dir.join("missing").join("out.txt");
    let mut session = Session::default();
    run(&mut session, DATA);
    let (tables, warnings) = run(
        &mut session,
        &format!(
            "OMS /SELECT TABLES /IF COMMANDS=['Print']
 /DESTINATION FORMAT=TEXT OUTFILE='{}' VIEWER=NO.
OMS /SELECT TABLES /IF COMMANDS=['Print']
 /DESTINATION FORMAT=SAV OUTPUTSET=SUBTYPES FOLDER='{}' VIEWER=NO.
PRINT /score (F1.0).",
            path_text(&outfile),
            path_text(&dir)
        ),
    );
    let file = dir.join("Text output.sav");
    assert!(
        file.is_file(),
        "the OUTPUTSET should write the flushed table"
    );
    let exported = cases(&file);
    assert_eq!(exported.len(), 5);
    assert!(exported[0].ends_with("Line=1") && exported[4].ends_with("Line=5"));
    assert_eq!(titles(&tables), ["Text output"]);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with("OMS: "), "{warnings:?}");
    assert!(!outfile.exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn oms_routes_and_hides_warnings_from_explicit_and_implicit_passes() {
    for (mode, finish) in [("explicit", "\nEXECUTE."), ("implicit", "")] {
        let dir = folder(mode);
        let file = dir.join("warnings.txt");
        let mut session = Session::default();
        run(&mut session, DATA);
        let (tables, warnings) = run(
            &mut session,
            &format!(
                "OMS /SELECT WARNINGS /DESTINATION FORMAT=TEXT OUTFILE='{}' VIEWER=NO.
PRINT /score (F1.0).
PRINT SPACE score - 2.{finish}",
                path_text(&file)
            ),
        );
        assert!(file.is_file(), "{mode} pass did not route its warning");
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.matches("PRINT SPACE gave -1").count(), 1, "{text}");
        assert!(warnings.is_empty(), "{mode}: {warnings:?}");
        assert_eq!(titles(&tables), ["Text output"]);
        assert_eq!(tables[0].rows.len(), 10);
        let digits: Vec<_> = (0..tables[0].rows.len())
            .map(|r| cell_text(&tables[0], r, 0).trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        assert_eq!(digits, ["1", "2", "2", "3", "5"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn oms_routes_late_warnings_without_repeating_earlier_warnings_or_charts() {
    let dir = folder("late-warning-prefix");
    let file = dir.join("warnings.txt");
    let charts = dir.join("charts");
    let mut session = Session::default();
    run(&mut session, DATA);
    let (_, warnings) = run(
        &mut session,
        &format!(
            "OMS /SELECT WARNINGS /DESTINATION FORMAT=TEXT OUTFILE='{}'.
OMS /SELECT CHARTS /DESTINATION FORMAT=HTML OUTPUTSET=LABELS FOLDER='{}' VIEWER=NO.
FREQUENCIES grp /BARCHART.
PRINT SPACE score - 2.
OMS /SELECT TEXTS /DESTINATION VIEWER=YES FOLDER='unused'.",
            path_text(&file),
            path_text(&charts)
        ),
    );
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(
        text.matches("FOLDER applies to OUTPUTSET only").count(),
        1,
        "{text}"
    );
    assert_eq!(text.matches("PRINT SPACE gave -1").count(), 1, "{text}");
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings[0].contains("FOLDER applies to OUTPUTSET only"));
    assert!(warnings[1].contains("PRINT SPACE gave -1"));
    assert_eq!(std::fs::read_dir(&charts).unwrap().count(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn failed_oms_warning_destination_keeps_the_late_warning_visible() {
    let dir = folder("late-warning-failure");
    let missing = dir.join("missing").join("warnings.txt");
    let healthy = dir.join("healthy");
    let file = healthy.join("Warnings.txt");
    let mut session = Session::default();
    run(&mut session, DATA);
    let (_, warnings) = run(
        &mut session,
        &format!(
            "OMS /SELECT WARNINGS /DESTINATION FORMAT=TEXT OUTFILE='{}' VIEWER=NO.
OMS /SELECT WARNINGS /DESTINATION FORMAT=TEXT OUTPUTSET=LABELS FOLDER='{}' VIEWER=NO.
PRINT SPACE score - 2.",
            path_text(&missing),
            path_text(&healthy)
        ),
    );
    assert!(
        file.is_file(),
        "the healthy request should write the warning"
    );
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text.matches("PRINT SPACE gave -1").count(), 1, "{text}");
    assert!(!missing.exists());
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings[0].contains("PRINT SPACE gave -1"));
    assert!(warnings[1].starts_with("OMS: ") && warnings[1].contains(&path_text(&missing)));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn viewer_no_hides_only_the_chosen_tables() {
    let mut s = Session::default();
    run(&mut s, DATA);
    let (tables, _) = run(
        &mut s,
        "OMS /SELECT TABLES /IF SUBTYPES=['Statistics'] /DESTINATION VIEWER=NO.\n\
         FREQUENCIES grp /STATISTICS=MEAN.\nDESCRIPTIVES score.",
    );
    assert_eq!(titles(&tables), ["grp", "Descriptive Statistics"]);
    // a later request that shows the same tables decides
    let (tables, _) = run(
        &mut s,
        "OMS /IF COMMANDS=['Frequencies'] /DESTINATION VIEWER=YES.\nFREQUENCIES grp /STATISTICS=MEAN.",
    );
    assert_eq!(titles(&tables), ["Statistics", "grp"]);
    // after OMSEND everything shows again
    let (tables, _) = run(
        &mut s,
        "OMSEND.\nOMS /SELECT CHARTS /DESTINATION VIEWER=NO.\nFREQUENCIES grp /STATISTICS=MEAN.",
    );
    assert_eq!(titles(&tables), ["Statistics", "grp"]);
}

#[test]
fn exceptif_instances_and_labels_narrow_the_choice() {
    let dir = folder("narrow");
    let (one, two) = (dir.join("one.sav"), dir.join("two.sav"));
    let mut s = Session::default();
    run(&mut s, DATA);
    run(
        &mut s,
        &format!(
            "OMS /IF COMMANDS=['freq*'] /EXCEPTIF SUBTYPES=['Statistics'] /DESTINATION FORMAT=SAV OUTFILE='{}'.\n\
             OMS /IF INSTANCES=[LAST] LABELS=['s*'] /DESTINATION FORMAT=SAV OUTFILE='{}'.\n\
             FREQUENCIES score grp /STATISTICS=MEAN.\nOMSEND.",
            path_text(&one),
            path_text(&two)
        ),
    );
    let labels = |path: &PathBuf| -> Vec<String> {
        let data = Dataset::read_sav(path).unwrap();
        let Values::String(s) = data.variable("Label_").unwrap().values() else {
            panic!()
        };
        let mut all: Vec<String> = s.iter().map(|t| t.trim_end().to_string()).collect();
        all.dedup();
        all
    };
    // EXCEPTIF leaves out the statistics; the two frequency tables stay
    assert_eq!(labels(&one), ["score", "grp"]);
    // the last of the tables whose label starts with s: the frequency table of score
    assert_eq!(labels(&two), ["score"]);
}

#[test]
fn requests_with_tags_end_one_by_one_and_omsinfo_lists_them() {
    let dir = folder("tags");
    let (a, b) = (dir.join("a.sav"), dir.join("b.txt"));
    let mut s = Session::default();
    run(&mut s, DATA);
    let (tables, _) = run(
        &mut s,
        &format!(
            "OMS /SELECT TABLES /IF COMMANDS=['Descriptives'] /DESTINATION FORMAT=SAV OUTFILE='{}' VIEWER=NO /TAG='first'.\n\
             OMS /SELECT TABLES WARNINGS /DESTINATION FORMAT=TEXT OUTFILE='{}'.\n\
             OMSINFO.",
            path_text(&a),
            path_text(&b)
        ),
    );
    let info = &tables[0];
    assert_eq!(info.title, "OMS Requests");
    let rows: Vec<Vec<String>> = (0..info.rows.len())
        .map(|r| (0..5).map(|c| cell_text(info, r, c)).collect())
        .collect();
    assert_eq!(
        rows,
        [
            vec![
                "first".to_string(),
                "TABLES".into(),
                "SAV".into(),
                path_text(&a),
                "No".into()
            ],
            vec![
                "$Oms2".to_string(),
                "TABLES WARNINGS".into(),
                "TEXT".into(),
                path_text(&b),
                "Yes".into()
            ],
        ]
    );
    // the OMSINFO table itself went to the text file
    assert!(
        std::fs::read_to_string(&b)
            .unwrap()
            .contains("OMS Requests")
    );
    let (_, warnings) = run(
        &mut s,
        "DESCRIPTIVES score.\nOMSEND TAG=['first' 'none'].\nDESCRIPTIVES score.",
    );
    assert_eq!(warnings, ["OMSEND: no OMS request has the tag 'none'"]);
    // the first request took one table (three rows) before it ended
    let first = cases(&a);
    assert_eq!(first.len(), 3);
    assert!(
        first[0].contains("Var1=score Var2= N=5 Mean=2.6"),
        "{first:?}"
    );
    let text = std::fs::read_to_string(&b).unwrap();
    assert_eq!(text.matches("Descriptive Statistics").count(), 2);
    let (tables, _) = run(&mut s, "OMSINFO.");
    assert_eq!(tables[0].rows.len(), 1);
    assert_eq!(cell_text(&tables[0], 0, 0), "$Oms2");
    let (tables, _) = run(&mut s, "OMSEND.\nOMSINFO.");
    assert!(tables[0].rows.is_empty());
    assert_eq!(
        tables[0].caption.as_deref(),
        Some("No OMS request is in force.")
    );
}

#[test]
fn a_declared_dataset_and_an_html_page_take_the_output() {
    let dir = folder("dataset");
    let (page, log) = (dir.join("out.html"), dir.join("log.xml"));
    let mut s = Session::default();
    run(&mut s, DATA);
    let (_, warnings) = run(
        &mut s,
        &format!(
            "DATASET DECLARE stats.\nOMSLOG FILE='{}'.\n\
             OMS /SELECT TABLES /IF SUBTYPES=['Statistics'] /DESTINATION FORMAT=SAV OUTFILE=stats /NOWARN.\n\
             OMS /SELECT TABLES /DESTINATION FORMAT=HTML OUTFILE='{}' IMAGEMAP=YES.\n\
             FREQUENCIES grp /STATISTICS=MEAN.\nOMSEND.\nDATASET ACTIVATE stats.",
            path_text(&log),
            path_text(&page)
        ),
    );
    assert_eq!(warnings[0], "OMS: IMAGEMAP changes nothing in Statscraft");
    let data = s.dataset().unwrap();
    assert_eq!(data.case_count(), 3);
    assert_eq!(data.variable_names().nth(5), Some("grp"));
    let html = std::fs::read_to_string(&page).unwrap();
    assert!(html.contains("<h2>FREQUENCIES</h2>") && html.contains("Statistics"));
    let xml = std::fs::read_to_string(&log).unwrap();
    assert_eq!(xml.matches("<event name=\"start\"").count(), 2);
    assert_eq!(xml.matches("<event name=\"end\"").count(), 2);
    assert!(xml.ends_with("</omsLog>\n"));
}

#[test]
fn a_format_statscraft_does_not_write_warns_and_hides_nothing() {
    let dir = folder("oxml");
    let xml = dir.join("out.xml");
    let mut s = Session::default();
    run(&mut s, DATA);
    let (tables, warnings) = run(
        &mut s,
        &format!(
            "OMS /DESTINATION FORMAT=OXML OUTFILE='{}' VIEWER=NO.\nDESCRIPTIVES score.",
            path_text(&xml)
        ),
    );
    assert_eq!(titles(&tables), ["Descriptive Statistics"]);
    assert!(warnings[0].contains("FORMAT=OXML"), "{warnings:?}");
    assert!(!xml.exists());
}

#[test]
fn columns_pivot_the_file_and_the_log_records_start_and_end() {
    let dir = folder("columns");
    let (data, log) = (dir.join("pivot.sav"), dir.join("log.txt"));
    let mut s = Session::default();
    run(&mut s, DATA);
    run(
        &mut s,
        &format!(
            "OMSLOG FILE='{}' /FORMAT=TEXT.\n\
             OMS /IF SUBTYPES=['Descriptive Statistics'] /DESTINATION FORMAT=SAV OUTFILE='{}'\n\
             \x20 /COLUMNS DIMNAMES=['variable'] /TAG='piv'.\n\
             DESCRIPTIVES score grp.\nOMSEND.",
            path_text(&log),
            path_text(&data)
        ),
    );
    let all = cases(&data);
    // the variables went to the columns, the statistics to the rows (Var2)
    let start =
        "Command_=DESCRIPTIVES Subtype_=Descriptive Statistics Label_=Descriptive Statistics Var1=";
    assert_eq!(
        all,
        [
            format!("{start} Var2=N score=5 grp=5 ValidNlistwise=5 MissingNlistwise=0"),
            format!("{start} Var2=Mean score=2.6 grp=1.4 ValidNlistwise=. MissingNlistwise=."),
            format!(
                "{start} Var2=Std Dev score=1.5165750888103102 grp=0.5477225575051662 ValidNlistwise=. MissingNlistwise=."
            ),
            format!("{start} Var2=Minimum score=1 grp=1 ValidNlistwise=. MissingNlistwise=."),
            format!("{start} Var2=Maximum score=5 grp=2 ValidNlistwise=. MissingNlistwise=."),
        ]
    );
    let lines: Vec<Vec<String>> = std::fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(|l| l.split('\t').skip(1).map(String::from).collect())
        .collect();
    assert_eq!(
        lines,
        [
            vec!["start".to_string(), "piv".into(), path_text(&data)],
            vec!["end".to_string(), "piv".into(), path_text(&data)],
        ]
    );
}

/// An OMS file that cannot be written gives a warning; the command's own tables still show.
#[test]
fn an_unwritable_destination_warns_and_keeps_the_output() {
    let mut s = Session::default();
    run(&mut s, DATA);
    let dir = folder("unwritable");
    let missing = dir.join("no such folder").join("out.sav");
    let (tables, warnings) = run(
        &mut s,
        &format!(
            "OMS /SELECT TABLES /DESTINATION FORMAT=SAV OUTFILE='{}'.\nDESCRIPTIVES score.",
            path_text(&missing)
        ),
    );
    assert_eq!(titles(&tables), ["Descriptive Statistics"]);
    assert!(
        warnings.iter().any(|w| w.starts_with("OMS")),
        "{warnings:?}"
    );
}
