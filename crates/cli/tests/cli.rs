//! End-to-end tests of the command line, each in its own temporary working directory.

use crate::common::{Workdir, fixture, workbook_parts};
use std::process::{Command, Output};

impl Workdir {
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_statscraft"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap()
    }

    fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "{args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }

    fn json(&self, args: &[&str]) -> serde_json::Value {
        serde_json::from_str(&self.ok(args)).unwrap()
    }
}

fn get_fixture(name: &str) -> String {
    format!("GET FILE='{}'.", fixture(name))
}

fn label_of(description: &serde_json::Value, variable: &str) -> String {
    description["variables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == variable)
        .unwrap()["label"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

#[test]
fn a_session_keeps_the_dataset_between_runs() {
    let dir = Workdir::new("session");
    let first = dir.json(&[
        "run",
        "-s",
        "t1",
        "--json",
        "-e",
        &get_fixture("survey_basic.sav"),
    ]);
    assert_eq!(first["dataset"], serde_json::json!([200, 19]));
    assert_eq!(first["saved"], true);

    let second = dir.json(&[
        "run",
        "-s",
        "t1",
        "--json",
        "-e",
        "VARIABLE LABELS age 'Age at interview'.",
    ]);
    assert_eq!(
        second["changes"]["variables_changed"],
        serde_json::json!(["age"])
    );

    let description = dir.json(&["describe", "-s", "t1", "--json"]);
    assert_eq!(label_of(&description, "age"), "Age at interview");

    let session = dir.0.join(".statscraft/sessions/t1/data.zsav");
    let modified = std::fs::metadata(&session).unwrap().modified().unwrap();
    let third = dir.json(&["run", "-s", "t1", "--json", "-e", "FREQUENCIES gender."]);
    assert_eq!(
        third["saved"], false,
        "a run that changes nothing does not rewrite the session"
    );
    assert_eq!(
        std::fs::metadata(&session).unwrap().modified().unwrap(),
        modified
    );
    assert_eq!(third["commands"][0]["tables"][0]["rows"][0][3], 106.0);
}

fn numbers(data: &statscraft_data::Dataset, name: &str) -> Vec<Option<f64>> {
    data.variable(name)
        .unwrap()
        .numeric()
        .unwrap()
        .iter()
        .collect()
}

#[test]
fn session_value_changes_survive_a_separate_run() {
    let dir = Workdir::new("session-values");
    dir.ok(&["run", "-s", "t1", "-e", &get_fixture("survey_basic.sav")]);
    let session = dir.0.join(".statscraft/sessions/t1/data.zsav");
    let before = statscraft_data::Dataset::read_sav(&session).unwrap();
    for (syntax, name) in [
        ("COMPUTE age = age + 100.", "age"),
        ("COMPUTE plan = 'PLUS'.", "plan"),
    ] {
        let report = dir.json(&["run", "-s", "t1", "--json", "-e", syntax]);
        assert_eq!(report["saved"], true, "{syntax}");
        let changes = &report["changes"];
        assert_eq!(changes["variables_changed"], serde_json::json!([name]));
        assert_eq!(changes["variables_added"], serde_json::json!([]));
        assert_eq!(changes["variables_removed"], serde_json::json!([]));
    }
    dir.ok(&["run", "-s", "t1", "-e", "SAVE OUTFILE='reloaded.sav'."]);
    let after = statscraft_data::Dataset::read_sav(dir.0.join("reloaded.sav")).unwrap();
    let plus_100: Vec<_> = numbers(&before, "age")
        .into_iter()
        .map(|v| v.map(|v| v + 100.0))
        .collect();
    assert_eq!(numbers(&after, "age"), plus_100);
    let plan = after.variable("plan").unwrap();
    assert!(plan.string().unwrap().iter().all(|v| v == "PLUS"));

    let modified = std::fs::metadata(&session).unwrap().modified().unwrap();
    let same = "COMPUTE age = age.\nCOMPUTE plan = plan.";
    let unchanged = dir.json(&["run", "-s", "t1", "--json", "-e", same]);
    assert_eq!(unchanged["saved"], false);
    assert_eq!(
        unchanged["changes"]["variables_changed"],
        serde_json::json!([])
    );
    assert_eq!(
        std::fs::metadata(&session).unwrap().modified().unwrap(),
        modified
    );
}

#[test]
fn session_case_order_survives_a_separate_run() {
    let dir = Workdir::new("session-order");
    dir.ok(&["run", "-s", "t1", "-e", &get_fixture("survey_basic.sav")]);
    let sort = "SORT CASES BY resp_id (D).";
    let report = dir.json(&["run", "-s", "t1", "--json", "-e", sort]);
    assert_eq!(report["saved"], true);
    let changed = report["changes"]["variables_changed"].as_array().unwrap();
    assert!(changed.contains(&serde_json::json!("resp_id")));
    dir.ok(&["run", "-s", "t1", "-e", "SAVE OUTFILE='reloaded.sav'."]);
    let after = statscraft_data::Dataset::read_sav(dir.0.join("reloaded.sav")).unwrap();
    let descending: Vec<_> = (1001..=1200).rev().map(|id| Some(f64::from(id))).collect();
    assert_eq!(numbers(&after, "resp_id"), descending);

    let unchanged = dir.json(&["run", "-s", "t1", "--json", "-e", sort]);
    assert_eq!(unchanged["saved"], false);
    assert_eq!(
        unchanged["changes"]["variables_changed"],
        serde_json::json!([])
    );
}

#[test]
fn session_weight_changes_survive_a_separate_run() {
    let dir = Workdir::new("session-weight");
    dir.ok(&["run", "-s", "t1", "-e", &get_fixture("survey_basic.sav")]);
    for (syntax, expected) in [
        ("WEIGHT BY weight.", serde_json::json!("weight")),
        ("WEIGHT OFF.", serde_json::Value::Null),
    ] {
        let report = dir.json(&["run", "-s", "t1", "--json", "-e", syntax]);
        assert_eq!(report["saved"], true, "{syntax}");
        assert_eq!(
            report["changes"]["variables_changed"],
            serde_json::json!([])
        );
        let description = dir.json(&["describe", "-s", "t1", "--json"]);
        assert_eq!(description["weight_variable"], expected, "{syntax}");
    }
}

#[test]
fn session_split_and_filter_survive_a_separate_run() {
    let dir = Workdir::new("session-split");
    dir.ok(&["run", "-s", "t1", "-e", &get_fixture("survey_basic.sav")]);
    let report = dir.json(&[
        "run",
        "-s",
        "t1",
        "--json",
        "-e",
        "SORT CASES BY gender.\nSPLIT FILE SEPARATE BY gender.\nFILTER BY q5_1.",
    ]);
    assert_eq!(report["saved"], true);
    let description = dir.json(&["describe", "-s", "t1", "--json"]);
    assert_eq!(
        description["split_file"],
        serde_json::json!({"variables": ["gender"], "layered": false})
    );
    assert_eq!(description["filter_variable"], "q5_1");
    let report = dir.json(&["run", "-s", "t1", "--json", "-e", "DESCRIPTIVES age."]);
    let titles: Vec<&str> = report["commands"][0]["tables"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles.len(), 3, "{titles:?}");
    assert!(
        titles[0].starts_with("Descriptive Statistics (Gender = "),
        "{titles:?}"
    );
    dir.ok(&["run", "-s", "t1", "-e", "SPLIT FILE OFF.\nFILTER OFF."]);
    let description = dir.json(&["describe", "-s", "t1", "--json"]);
    assert!(
        description.get("split_file").is_none() && description.get("filter_variable").is_none()
    );
}

#[test]
fn a_line_range_runs_only_the_commands_inside_it() {
    let dir = Workdir::new("lines");
    let syntax = format!(
        "{}\nVARIABLE LABELS age 'First'.\nVARIABLE LABELS\n  gender 'Second'.\nFREQUENCIES region.\n",
        get_fixture("survey_basic.sav")
    );
    std::fs::write(dir.0.join("job.sps"), syntax).unwrap();
    dir.ok(&["run", "-s", "t1", "--lines", "1-1", "job.sps"]);

    let partial = dir.json(&["run", "-s", "t1", "--json", "--lines", "3-4", "job.sps"]);
    assert_eq!(partial["commands"].as_array().unwrap().len(), 1);
    assert_eq!(
        partial["changes"]["variables_changed"],
        serde_json::json!(["gender"])
    );
    let description = dir.json(&["describe", "-s", "t1", "--json"]);
    assert_ne!(
        label_of(&description, "age"),
        "First",
        "line 2 was not in the range"
    );

    let cut = dir.run(&["run", "-s", "t1", "--lines", "3-3", "job.sps"]);
    assert!(!cut.status.success());
    assert!(
        String::from_utf8_lossy(&cut.stderr).contains("VARIABLE LABELS"),
        "{cut:?}"
    );
}

#[test]
fn a_failing_run_saves_nothing() {
    let dir = Workdir::new("atomic");
    dir.ok(&["run", "-s", "t1", "-e", &get_fixture("survey_basic.sav")]);
    let session = dir.0.join(".statscraft/sessions/t1/data.zsav");
    let bytes = std::fs::read(&session).unwrap();
    let out = dir.run(&[
        "run",
        "-s",
        "t1",
        "--json",
        "-e",
        "VARIABLE LABELS age 'Changed'.\nCOMPUTE age = age + 100.\nWEIGHT BY weight.\n\
         FREQUENCIES no_such_variable.",
    ]);
    assert!(!out.status.success());
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["ok"], false);
    assert_eq!(report["errors"][0]["line"], 4);
    assert_eq!(report["errors"][0]["command"], "FREQUENCIES");
    let description = dir.json(&["describe", "-s", "t1", "--json"]);
    assert_ne!(label_of(&description, "age"), "Changed");
    assert_eq!(std::fs::read(&session).unwrap(), bytes);
}

#[test]
fn a_stopped_run_keeps_tables_and_commit_history() {
    let dir = Workdir::new("stopped-history");
    let data = "DATA LIST LIST /score.\nBEGIN DATA\n13\n27\nEND DATA.";
    dir.ok(&["run", "-s", "scores", "-e", data]);
    std::fs::create_dir(dir.0.join("other")).unwrap();
    let syntax = "FREQUENCIES score.\nFILE HANDLE dest /NAME='scores.sav'.\n\
                  SAVE OUTFILE=dest.\nERASE FILE='scores.sav'.\nCD 'other'.\n\
                  SORT CASES BY score (D) /OUTFILE='scores.sav'.\n\
                  SAVE TRANSLATE OUTFILE='scores.csv' /TYPE=CSV.\n\
                  WRITE OUTFILE='lines.txt' /score.\n\
                  XSAVE OUTFILE='cases.sav'.\nCOMPUTE nonexistent = unknown.";
    let out = dir.run(&["run", "-s", "scores", "--json", "-e", syntax]);
    assert!(!out.status.success());
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["ok"], false);
    assert_eq!(report["saved"], false);
    assert_eq!(report["errors"][0]["command"], "COMPUTE", "{report}");
    assert!(
        !report["commands"][0]["tables"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let base = dir.0.canonicalize().unwrap();
    let expected = [
        base.join("scores.sav"),
        base.join("other").join("scores.sav"),
        base.join("other").join("scores.csv"),
    ]
    .map(|path| path.display().to_string());
    assert_eq!(report["saved_data_files"], serde_json::json!(expected));
    assert!(!dir.0.join("scores.sav").exists());
    assert!(!dir.0.join("other/cases.sav").exists());
    assert!(report["trail"].is_null());
    assert!(
        dir.ok(&["run", "-s", "scores", "-e", "LIST score."])
            .contains("13")
    );
}

#[test]
fn data_commit_history_resolves_aliases_and_excludes_checks_and_text_writes() {
    let dir = Workdir::new("commit-history");
    #[cfg(unix)]
    std::os::unix::fs::symlink("portable.por", dir.0.join("alias.por")).unwrap();
    #[cfg(unix)]
    let portable = "alias.por";
    #[cfg(not(unix))]
    let portable = "portable.por";
    let syntax = format!(
        "DATA LIST LIST /score.\nBEGIN DATA\n13\n27\nEND DATA.\n\
         SAVE CODEPAGE OUT='alternate.sav' /ENCODING='1252'.\n\
         EXPORT OUTFILE='{portable}'.\nXSAVE OUTFILE='cases.sav'.\n\
         WRITE OUTFILE='lines.txt' /score."
    );
    let check = dir.json(&["check", "--json", "-e", &syntax]);
    assert!(
        check["saved_data_files"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
    assert!(!dir.0.join("alternate.sav").exists());
    assert!(!dir.0.join("portable.por").exists());
    assert!(!dir.0.join("cases.sav").exists());
    let run = dir.json(&["run", "--json", "-e", &syntax]);
    let base = dir.0.canonicalize().unwrap();
    let paths = ["alternate.sav", "portable.por", "cases.sav"]
        .map(|name| base.join(name).display().to_string());
    assert_eq!(run["saved_data_files"], serde_json::json!(paths));
    assert!(dir.0.join("lines.txt").is_file());
}

#[test]
fn a_directory_operand_never_replaces_the_file_before_the_dot() {
    let dir = Workdir::new("directory-operand");
    let file = dir.0.join("keep.sav");
    std::fs::write(&file, b"original").unwrap();
    for command in [
        "SAVE OUTFILE='keep.sav/.'.",
        "XSAVE OUTFILE='keep.sav/.'.",
        "SORT CASES BY key /OUTFILE='keep.sav/.'.",
        "WRITE OUTFILE='keep.sav/.' /key.",
        "WRITE OUTFILE='keep.sav' /key.\nWRITE OUTFILE='keep.sav/.' /key.",
        "WRITE OUTFILE='keep.sav' /key.\nWRITE OUTFILE='keep.sav/' /key.",
        #[cfg(windows)]
        r"SAVE OUTFILE='keep.sav\.'.",
        #[cfg(windows)]
        r"XSAVE OUTFILE='keep.sav\.'.",
        #[cfg(windows)]
        r"WRITE OUTFILE='keep.sav\.' /key.",
    ] {
        let syntax = format!("DATA LIST FREE / key.\nBEGIN DATA\n4\nEND DATA.\n{command}");
        let out = dir.run(&["run", "--json", "-e", &syntax]);
        assert!(!out.status.success(), "{command}");
        let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(report["errors"][0]["kind"], "run");
        assert!(report["saved_data_files"].is_null());
        assert_eq!(std::fs::read(&file).unwrap(), b"original");
    }
}

#[test]
#[cfg(target_os = "linux")]
fn an_unresolvable_export_does_not_replace_a_file() {
    let dir = Workdir::new("removed-folder");
    let file = dir.0.join("keep.sav");
    std::fs::write(&file, b"original").unwrap();
    std::fs::create_dir(dir.0.join("scratch")).unwrap();
    let out = Command::new("sh")
        .current_dir(&dir.0)
        .args([
            "-c",
            r#"cd scratch && rmdir ../scratch && exec "$@""#,
            "run",
        ])
        .arg(env!("CARGO_BIN_EXE_statscraft"))
        .args([
            "run",
            "--json",
            "-e",
            "DATA LIST FREE / key.\nBEGIN DATA\n4\nEND DATA.\nSAVE OUTFILE='../keep.sav'.",
        ])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(
        report["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("cannot resolve the output path")
    );
    assert!(report["saved_data_files"].is_null());
    assert_eq!(std::fs::read(file).unwrap(), b"original");
}

#[test]
fn a_stopped_matrix_keeps_tables_and_only_committed_files() {
    let dir = Workdir::new("stopped-matrix");
    let check = |tail, line| {
        let syntax = format!(
            "SET DECIMAL=COMMA.\nMATRIX.\nPRINT {{13.5, 27}} /FORMAT=F7.1.\n\
             SAVE {{13, 27}} /OUTFILE='values.sav' /VARIABLES=west east.\n{tail}\nEND MATRIX."
        );
        let out = dir.run(&["run", "--json", "-e", &syntax]);
        assert!(!out.status.success());
        let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(report["errors"][0]["line"], line, "{report}");
        let matrix = &report["commands"][1];
        assert_eq!(matrix["name"], "MATRIX");
        assert_eq!(matrix["tables"][0]["rows"][0][1], 13.5);
        assert_eq!(matrix["tables"][0]["decimal_comma"], true);
        report
    };
    let early = check("PRINT nonexistent.", 5);
    assert!(
        early["saved_data_files"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
    let path = dir.0.join("values.sav");
    assert!(!path.exists());
    let late = check(
        "SAVE {51} /OUTFILE='missing/values.sav' /VARIABLES=west.",
        5,
    );
    assert_eq!(
        late["saved_data_files"],
        serde_json::json!([path.canonicalize().unwrap().display().to_string()])
    );
    assert!(
        dir.ok(&["run", "-e", "GET FILE='values.sav'.\nLIST."])
            .contains("27")
    );
}

#[test]
fn a_stopped_workbook_preserves_existing_entries_and_the_original_error() {
    let dir = Workdir::new("stopped-workbook");
    let syntax = "DATA LIST LIST /score.\nBEGIN DATA\n13\n27\nEND DATA.\n\
                  FREQUENCIES score.\nFREQUENCIES unknown.";
    let stopped = |path| {
        let out = dir.run(&[
            "run",
            "--json",
            "--xlsx",
            path,
            "--xlsx-one-sheet",
            "-e",
            syntax,
        ]);
        assert!(!out.status.success());
        let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(report["errors"][0]["command"], "FREQUENCIES");
        assert_eq!(report["errors"][0]["line"], 7);
        assert!(
            report["errors"][0]["message"]
                .as_str()
                .unwrap()
                .contains("unknown")
        );
        report
    };
    let good = stopped("new.xlsx");
    assert_eq!(good["errors"].as_array().unwrap().len(), 1);
    let book = dir.0.join("new.xlsx");
    assert_eq!(sheet_names(&book), ["Tables", "Run stopped"]);
    let bytes = std::fs::read(&book).unwrap();
    for path in ["new.xlsx", "missing/nowhere.xlsx"] {
        let stopped = stopped(path);
        assert_eq!(stopped["errors"][1]["kind"], "file", "{stopped}");
    }
    assert_eq!(std::fs::read(&book).unwrap(), bytes);
    #[cfg(unix)]
    {
        let link = dir.0.join("dangling.xlsx");
        std::os::unix::fs::symlink("no-target.xlsx", &link).unwrap();
        assert_eq!(stopped("dangling.xlsx")["errors"][1]["kind"], "file");
        assert!(std::fs::symlink_metadata(link).unwrap().is_symlink());
        assert!(!dir.0.join("no-target.xlsx").exists());
    }

    let parse = dir.run(&[
        "run",
        "--json",
        "--xlsx",
        "parse.xlsx",
        "-e",
        "ECHO 'early'.\nCOMPUTE =.",
    ]);
    assert!(!parse.status.success());
    let report: serde_json::Value = serde_json::from_slice(&parse.stdout).unwrap();
    assert_eq!(report["errors"][0]["kind"], "syntax");
    assert!(report["commands"].as_array().is_none_or(Vec::is_empty));
    assert!(!dir.0.join("parse.xlsx").exists());
}

#[test]
fn check_reports_problems_without_changing_the_session() {
    let dir = Workdir::new("check");
    dir.ok(&["run", "-s", "t1", "-e", &get_fixture("survey_basic.sav")]);
    let session = dir.0.join(".statscraft/sessions/t1/data.zsav");
    let bytes = std::fs::read(&session).unwrap();
    assert!(
        dir.ok(&[
            "check",
            "-s",
            "t1",
            "-e",
            "VARIABLE LABELS age 'Checked only'.\nCOMPUTE age = age + 100.\n\
             COMPUTE plan = 'PLUS'.\nWEIGHT BY weight."
        ])
        .contains("checked 4 command")
    );
    assert_ne!(
        label_of(&dir.json(&["describe", "-s", "t1", "--json"]), "age"),
        "Checked only"
    );
    assert_eq!(std::fs::read(&session).unwrap(), bytes);

    let syntax_error = dir.run(&["check", "-e", "FREQUENCEIS gender."]);
    assert!(!syntax_error.status.success());
    assert!(
        String::from_utf8_lossy(&syntax_error.stderr).contains("FREQUENCIES"),
        "did-you-mean hint expected"
    );

    let unknown = dir.run(&["check", "-s", "t1", "-e", "FREQUENCIES nope."]);
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("unknown variable nope"));
}

#[test]
fn help_comes_from_the_command_table() {
    let dir = Workdir::new("help");
    assert!(dir.ok(&["help", "frequencies"]).contains("FREQUENCIES"));
    assert!(dir.ok(&["help"]).contains("VALUE LABELS"));
    assert!(!dir.run(&["help", "nonsense"]).status.success());
    assert!(dir.ok(&["--version"]).starts_with("statscraft "));
}

#[test]
fn transformations_run_in_a_session_and_are_summarised() {
    let dir = Workdir::new("transform");
    dir.ok(&["run", "-s", "t1", "-e", &get_fixture("survey_basic.sav")]);
    let syntax = "COMPUTE channels = SUM(q5_1 TO q5_5).
DO IF (age < 30).
COMPUTE age_group = 1.
ELSE.
COMPUTE age_group = 2.
END IF.
STRING tier (A8).
IF (plan = 'BASIC') tier = 'low'.
SELECT IF q1_satisfaction > 3.";
    let report = dir.json(&["run", "-s", "t1", "--json", "-e", syntax]);
    let changes = &report["changes"];
    assert_eq!(
        changes["variables_added"],
        serde_json::json!(["channels", "age_group", "tier"])
    );
    assert_eq!(
        (
            changes["cases_before"].as_u64(),
            changes["cases_after"].as_u64()
        ),
        (Some(200), Some(103))
    );
    assert_eq!(report["saved"], true);
    // the next run sees the new variables
    let report = dir.json(&[
        "run",
        "-s",
        "t1",
        "--json",
        "-e",
        "COMPUTE twice = channels * 2.",
    ]);
    assert_eq!(report["dataset"], serde_json::json!([103, 23]));

    let open = dir.run(&[
        "run",
        "-s",
        "t1",
        "-e",
        "DO IF (age < 30).\nCOMPUTE young = 1.",
    ]);
    assert!(!open.status.success());
    assert!(String::from_utf8_lossy(&open.stderr).contains("DO IF without END IF"));
    let description = dir.json(&["describe", "-s", "t1", "--json"]);
    assert_eq!(description["variable_count"], 23);
}

fn sheet_names(path: &std::path::Path) -> Vec<String> {
    let parts = workbook_parts(path);
    let (_, workbook) = parts.iter().find(|(n, _)| n == "xl/workbook.xml").unwrap();
    workbook
        .split("<sheet name=\"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_string())
        .collect()
}

#[test]
fn xlsx_no_titles_leaves_out_the_title_rows_and_keeps_the_sheet_names() {
    let dir = Workdir::new("xlsx-no-titles");
    let syntax = format!(
        "{}\nCROSSTABS /TABLES=gender BY region /STATISTICS=CHISQ.",
        get_fixture("survey_basic.sav")
    );
    // the cells of every sheet, without the sheet names of the workbook and its properties
    let cells = |file: &str| -> String {
        workbook_parts(&dir.0.join(file))
            .into_iter()
            .filter(|(n, _)| n != "xl/workbook.xml" && !n.starts_with("docProps/"))
            .map(|(_, text)| text)
            .collect()
    };
    dir.ok(&["run", "--xlsx", "titled.xlsx", "-e", &syntax]);
    let plain = [
        "run",
        "--xlsx",
        "plain.xlsx",
        "--xlsx-no-titles",
        "-e",
        &syntax,
    ];
    dir.ok(&plain);
    assert!(cells("titled.xlsx").contains("Chi-Square Tests"));
    assert!(!cells("plain.xlsx").contains("Chi-Square Tests"));
    assert!(cells("plain.xlsx").contains("Region of residence"));
    assert_eq!(
        sheet_names(&dir.0.join("plain.xlsx")),
        sheet_names(&dir.0.join("titled.xlsx"))
    );
    let one = [
        "run",
        "--xlsx",
        "one.xlsx",
        "--xlsx-one-sheet",
        "--xlsx-no-titles",
    ];
    dir.ok(&[&one[..], &["-e", &syntax]].concat());
    assert!(!cells("one.xlsx").contains("Chi-Square Tests"));
    assert!(cells("one.xlsx").contains("Region of residence"));
    let out = dir.run(&["run", "--xlsx-no-titles", "-e", &syntax]);
    assert!(!out.status.success(), "--xlsx-no-titles needs --xlsx");
}

/// A made-up plugin at version 1.0.0 that offers updates: its update check prints `answer`.
#[cfg(unix)]
fn updating_plugin(
    dir: &std::path::Path,
    name: &str,
    updates: bool,
    answer: &str,
) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let plugin = dir.join(name);
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = --describe ]; then\n  echo '{{\"name\": \"Note\", \"version\": \
         \"1.0.0\", \"protocol\": 1, \"updates\": {updates}}}'\n  exit 0\nfi\n\
         if [ \"$1\" = --update-check ]; then\n  echo '{answer}'\n  exit 0\nfi\nexit 1\n"
    );
    std::fs::write(&plugin, script).unwrap();
    std::fs::set_permissions(&plugin, std::fs::Permissions::from_mode(0o755)).unwrap();
    plugin
}

#[cfg(unix)]
#[test]
fn update_check_of_a_plugin_reports_its_newer_version_and_installs_nothing() {
    let dir = Workdir::new("plugin-update");
    let sha = "a".repeat(64);
    let offer = format!(
        r#"{{"version": "1.2.0", "url": "https://example.com/note-1.2.0", "sha256": "{sha}", "notes": "Faster"}}"#
    );
    let newer = updating_plugin(&dir.0, "newer", true, &offer);
    let before = std::fs::read(&newer).unwrap();
    let out = dir.run(&["update", "--check", "--plugin", newer.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(10));
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(
        text,
        "plugin: Note\ncurrent: 1.0.0\nlatest: 1.2.0\n\
         an update is available; Edit > Settings > Plugins installs it, notes: Faster\n"
    );
    assert_eq!(
        std::fs::read(&newer).unwrap(),
        before,
        "nothing is installed"
    );
    let out = dir.run(&[
        "update",
        "--check",
        "--json",
        "--plugin",
        newer.to_str().unwrap(),
    ]);
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        report,
        serde_json::json!({ "plugin": "Note", "current": "1.0.0", "latest": "1.2.0",
            "update": true, "notes": "Faster" })
    );
    let current = updating_plugin(&dir.0, "current", true, "{}");
    let text = dir.ok(&["update", "--check", "--plugin", current.to_str().unwrap()]);
    assert_eq!(text, "plugin: Note\ncurrent: 1.0.0\nup to date\n");
    let silent = updating_plugin(&dir.0, "silent", false, "{}");
    let out = dir.run(&["update", "--check", "--plugin", silent.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("does not offer updates"));
    // never an install: --plugin needs --check
    let out = dir.run(&["update", "--plugin", newer.to_str().unwrap()]);
    assert!(!out.status.success());
    assert_eq!(std::fs::read(&newer).unwrap(), before);
}

/// With a plugin, its comment stays on the same table cell when the title row goes.
#[cfg(unix)]
#[test]
fn xlsx_no_titles_works_with_a_plugin() {
    use std::os::unix::fs::PermissionsExt;
    let dir = Workdir::new("xlsx-no-titles-plugin");
    // a made-up plugin: one comment on the first table's cell in row 0, column 1
    let plugin = dir.0.join("note-plugin");
    std::fs::write(
        &plugin,
        r#"#!/bin/sh
if [ "$1" = --describe ]; then
  echo '{"name": "Note", "version": "1.0.0", "protocol": 1, "settings": []}'
  exit 0
fi
cat > /dev/null
echo '{"tables": [{"id": 0, "cells": [{"row": 0, "col": 1, "comment": "made by the plugin"}]}]}'
"#,
    )
    .unwrap();
    std::fs::set_permissions(&plugin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let syntax = "DATA LIST LIST /answer group (2F1).\nBEGIN DATA\n1 1\n2 1\n1 2\n2 2\nEND DATA.\n\
                  CTABLES /TABLE answer [C] [COUNT] BY group [C].";
    let plugin = plugin.to_str().unwrap();
    let run = |file: &str, more: &[&str]| {
        let mut args = vec![
            "run",
            "--xlsx",
            file,
            "--xlsx-one-sheet",
            "--plugin",
            plugin,
        ];
        args.extend(more);
        dir.ok(&[&args[..], &["-e", syntax]].concat());
        let parts = workbook_parts(&dir.0.join(file));
        let part = |name: &str| parts.iter().find(|(n, _)| n == name).unwrap().1.clone();
        let comments = part("xl/comments1.xml");
        assert!(comments.contains("made by the plugin"), "{comments}");
        // the row of the commented cell, from ref="B7"
        let at = comments.split("ref=\"").nth(1).unwrap();
        let row: u32 = at[1..at.find('"').unwrap()].parse().unwrap();
        (
            part("xl/worksheets/sheet1.xml") + &part("xl/sharedStrings.xml"),
            row,
        )
    };
    let (titled, titled_row) = run("titled.xlsx", &[]);
    let (plain, plain_row) = run("plain.xlsx", &["--xlsx-no-titles"]);
    assert!(titled.contains("Custom Tables") && !plain.contains("Custom Tables"));
    assert_eq!(plain_row + 1, titled_row);
}

#[test]
fn run_writes_every_table_to_a_workbook() {
    let dir = Workdir::new("xlsx");
    let syntax = format!(
        "{}\nFREQUENCIES gender.\nCROSSTABS /TABLES=gender BY region /STATISTICS=CHISQ.",
        get_fixture("survey_basic.sav")
    );
    let plain = dir.ok(&["run", "-e", &syntax]);
    // the normal output stays the same
    assert_eq!(dir.ok(&["run", "--xlsx", "out.xlsx", "-e", &syntax]), plain);
    assert_eq!(
        sheet_names(&dir.0.join("out.xlsx")),
        [
            "Gender",
            "Case Processing Summary",
            "Gender by Region of residence",
            "Chi-Square Tests Gender by Regi"
        ]
    );
    dir.ok(&[
        "run",
        "--xlsx",
        "one.xlsx",
        "--xlsx-one-sheet",
        "-e",
        &syntax,
    ]);
    assert_eq!(sheet_names(&dir.0.join("one.xlsx")), ["Tables"]);
    let out = dir.run(&["run", "--xlsx-one-sheet", "-e", &syntax]);
    assert!(!out.status.success(), "--xlsx-one-sheet needs --xlsx");

    // in a session, the tables of this run only, with --json as well
    dir.ok(&["run", "-s", "t1", "-e", &get_fixture("survey_basic.sav")]);
    let report = dir.json(&[
        "run",
        "-s",
        "t1",
        "--json",
        "--xlsx",
        "session.xlsx",
        "-e",
        "FREQUENCIES gender.",
    ]);
    assert_eq!(report["ok"], true);
    assert_eq!(sheet_names(&dir.0.join("session.xlsx")), ["Gender"]);
    let first_sheet = |file: &str| {
        workbook_parts(&dir.0.join(file))
            .into_iter()
            .find(|(n, _)| n == "xl/worksheets/sheet1.xml")
            .unwrap()
            .1
    };
    assert_eq!(first_sheet("session.xlsx"), first_sheet("out.xlsx"));

    // a workbook that cannot be written fails the run before the session is saved
    let out = dir.run(&[
        "run",
        "-s",
        "t2",
        "--xlsx",
        "no/such/folder/out.xlsx",
        "-e",
        &get_fixture("survey_basic.sav"),
    ]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no/such/folder/out.xlsx"));
    assert!(!dir.0.join(".statscraft/sessions/t2").exists());
}

#[test]
fn a_session_keeps_text_its_code_page_cannot_hold() {
    let dir = Workdir::new("session-code-page");
    dir.ok(&[
        "run",
        "-e",
        "DATA LIST FREE /x.\nBEGIN DATA\n1 2\nEND DATA.\nSAVE OUTFILE='u.sav'.",
    ]);
    let mut data = statscraft_data::Dataset::read_sav(dir.0.join("u.sav")).unwrap();
    data.set_encoding("windows-1252").unwrap();
    data.write_sav(dir.0.join("w.sav")).unwrap();
    dir.ok(&["run", "-s", "t1", "-e", "GET FILE='w.sav'."]);
    // Latvian a with macron: no code in Windows-1252
    let label = dir.json(&["run", "-s", "t1", "--json", "-e", "VALUE LABELS x 1 'ā'."]);
    assert_eq!(label["saved"], true);
    let next = dir.json(&["run", "-s", "t1", "--json", "-e", "COMPUTE y = x * 2."]);
    assert_eq!(next["dataset"], serde_json::json!([2, 2]));
    let description = dir.json(&["describe", "-s", "t1", "--json"]);
    let labels = &description["variables"][0]["value_labels"];
    assert_eq!(labels.to_string(), r#"{"1":"ā"}"#);
}

#[test]
fn a_syntax_file_in_a_legacy_code_page_is_read_by_detection_or_by_name() {
    let dir = Workdir::new("encoding");
    // "Šoti" in Windows-1257, where 0xD0 is S with caron; not valid UTF-8
    let mut bytes = get_fixture("survey_basic.sav").into_bytes();
    bytes.extend_from_slice(b"\nVARIABLE LABELS age '\xD0oti'.\nSAVE OUTFILE='out.sav'.\n");
    std::fs::write(dir.0.join("legacy.sps"), &bytes).unwrap();
    dir.ok(&["run", "legacy.sps", "--encoding", "windows-1257"]);
    let description = dir.json(&["describe", "out.sav", "--json"]);
    assert_eq!(label_of(&description, "age"), "Šoti");
    // without --encoding the system's legacy code page decodes the byte to one character
    dir.ok(&["run", "legacy.sps"]);
    let description = dir.json(&["describe", "out.sav", "--json"]);
    let label = label_of(&description, "age");
    assert_eq!(label.chars().count(), 4);
    // a byte no code page maps would come out as the replacement character, also one character
    assert!(!label.contains('\u{FFFD}'), "{label}");
    let out = dir.run(&["run", "legacy.sps", "--encoding", "klingon"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown encoding klingon"));
}

#[test]
fn a_session_keeps_its_named_datasets_between_runs() {
    let dir = Workdir::new("datasets");
    let data = "DATA LIST LIST /x.\nBEGIN DATA\n1\n2\n3\nEND DATA.\nDATASET NAME full.\nDATASET COPY part.";
    dir.ok(&["run", "-s", "d", "-e", data]);
    dir.ok(&[
        "run",
        "-s",
        "d",
        "-e",
        "DATASET ACTIVATE part.\nSELECT IF x > 1.",
    ]);
    let result = dir.json(&[
        "run",
        "-s",
        "d",
        "--json",
        "-e",
        "DATASET ACTIVATE full.\nDATASET DISPLAY.",
    ]);
    let rows = &result["commands"][1]["tables"][0]["rows"];
    assert_eq!(rows[0], serde_json::json!(["full", 3.0, 1.0, "yes"]));
    assert_eq!(rows[1], serde_json::json!(["part", 2.0, 1.0, ""]));
}

#[test]
fn a_session_keeps_its_macros_and_macro_settings_between_runs() {
    let dir = Workdir::new("macros");
    // a library of macros run before there is any data, as an INCLUDE would bring it in
    let library = "DEFINE !double (!POSITIONAL !TOKENS(1)) (!1 * 2) !ENDDEFINE.\nSET MPRINT=YES.";
    assert!(
        dir.ok(&["run", "-s", "m", "-e", library])
            .contains("session saved")
    );
    let data = "DATA LIST LIST /x.\nBEGIN DATA\n1\n4\nEND DATA.\nCOMPUTE y = !double x.";
    let result = dir.json(&["run", "-s", "m", "--json", "-e", data]);
    // SET MPRINT=YES of the first run shows the expansion in the second
    let echo = &result["commands"][2]["tables"][0];
    assert_eq!(echo["title"], "Macro expansion");
    assert_eq!(echo["rows"][0][0], "COMPUTE y = (x * 2)");
    let result = dir.json(&["check", "-s", "m", "--json", "-e", "DISPLAY MACROS."]);
    assert_eq!(
        result["commands"][0]["tables"][0]["rows"],
        serde_json::json!([["!DOUBLE"]])
    );
    let listed = dir.json(&["run", "-s", "m", "--json", "-e", "LIST y."]);
    let rows = &listed["commands"][0]["tables"][0]["rows"];
    assert_eq!(rows, &serde_json::json!([["2.00"], ["8.00"]]));
}

/// The setting and value rows of the SHOW table of a command.
fn shown(report: &serde_json::Value, command: usize) -> Vec<[String; 2]> {
    let rows = report["commands"][command]["tables"][0]["rows"]
        .as_array()
        .unwrap();
    let text = |cell: &serde_json::Value| cell.as_str().unwrap().to_string();
    rows.iter().map(|r| [text(&r[0]), text(&r[1])]).collect()
}

fn pair(name: &str, value: &str) -> [String; 2] {
    [name.into(), value.into()]
}

#[test]
fn a_session_keeps_its_settings_preserve_levels_and_folder_between_runs() {
    let dir = Workdir::new("settings");
    std::fs::create_dir_all(dir.0.join("data")).unwrap();
    // settings before there is any data are kept too
    let first = "SET FORMAT=F6.1 DECIMAL=COMMA.\nCD 'data'.\nPRESERVE.\nSET FORMAT=F4.0.";
    assert!(
        dir.ok(&["run", "-s", "s", "-e", first])
            .contains("session saved")
    );
    let file = dir.0.join(".statscraft/sessions/s/settings.sps");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("\nSET DECIMAL='COMMA' FORMAT='F6.1'.\nCD '")
            && text.ends_with("data'.\nPRESERVE.\nSET FORMAT='F4.0'.\n"),
        "{text}"
    );
    let description = dir.json(&["describe", "-s", "s", "--json"]);
    assert_eq!(description["session"]["settings"]["FORMAT"], "F4.0");
    assert_eq!(description["session"]["preserved"], 1);
    let folder = description["session"]["directory"].as_str().unwrap();
    // absolute, so that a run from another folder still means this one
    assert!(folder.ends_with("data"), "{folder}");
    assert!(std::path::Path::new(folder).is_absolute(), "{folder}");

    // a relative SAVE goes to the CD folder of the first run
    let data = "DATA LIST LIST /x.\nBEGIN DATA\n1\nEND DATA.\nSAVE OUTFILE='x.sav'.";
    dir.ok(&["run", "-s", "s", "-e", data]);
    assert!(dir.0.join("data/x.sav").exists());
    // RESTORE returns to the settings before the PRESERVE of the first run
    let show = "SHOW FORMAT.\nRESTORE.\nSHOW FORMAT DECIMAL.";
    let report = dir.json(&["run", "-s", "s", "--json", "-e", show]);
    assert_eq!(shown(&report, 0), [pair("FORMAT", "F4.0")]);
    assert_eq!(
        shown(&report, 2),
        [pair("FORMAT", "F6.1"), pair("DECIMAL", "COMMA")]
    );
    dir.ok(&["run", "-s", "s", "-e", "COMPUTE y = 2."]);
    let description = dir.json(&["describe", "-s", "s", "--json"]);
    let y = &description["variables"][1];
    assert_eq!([&y["name"], &y["format"]], ["y", "F6.1"]);
    assert_eq!(description["session"]["preserved"], 0);
}

#[test]
fn settings_that_change_results_steer_the_next_run() {
    let dir = Workdir::new("settings-results");
    dir.ok(&[
        "run",
        "-s",
        "s",
        "-e",
        "SET BLANKS=9 EPOCH=1900 FUZZBITS=0 SCALEMIN=2.",
    ]);
    let text = std::fs::read_to_string(dir.0.join(".statscraft/sessions/s/settings.sps")).unwrap();
    assert!(
        text.contains("SET BLANKS='9' EPOCH='1900' FUZZBITS='0' SCALEMIN='2'.\n"),
        "{text}"
    );
    let data = "DATA LIST FIXED /x 1-2 d 4-11 (ADATE).\nBEGIN DATA\n 1 1/1/05\n\n 2 1/1/05\n\
                END DATA.\nCOMPUTE r = RND(0.285 * 100).";
    dir.ok(&["run", "-s", "s", "-e", data]);
    let saved = dir.0.join(".statscraft/sessions/s/data.zsav");
    let saved = statscraft_data::Dataset::read_sav(&saved).unwrap();
    assert_eq!(numbers(&saved, "x"), [Some(1.0), Some(9.0), Some(2.0)]);
    // 1 January 1905, in seconds from 14 October 1582
    assert_eq!(numbers(&saved, "d")[0], Some(117_687.0 * 86_400.0));
    assert_eq!(numbers(&saved, "r"), [Some(28.0); 3]);
    // x has three different values below 10: nominal by default, scale with SCALEMIN=2
    let description = dir.json(&["describe", "-s", "s", "--json"]);
    assert_eq!(
        description["variables"][0]["measure"], "scale",
        "{description}"
    );
}

#[test]
fn a_failed_run_or_a_check_keeps_no_settings() {
    let dir = Workdir::new("settings-atomic");
    dir.ok(&["run", "-s", "s", "-e", "SET FORMAT=F6.1."]);
    let file = dir.0.join(".statscraft/sessions/s/settings.sps");
    let before = std::fs::read_to_string(&file).unwrap();
    let failed = "SET FORMAT=F3.0.\nPRESERVE.\nFREQUENCIES x.";
    assert!(!dir.run(&["run", "-s", "s", "-e", failed]).status.success());
    dir.ok(&["check", "-s", "s", "-e", "SET FORMAT=F2.0.\nCD '.'."]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    let report = dir.json(&["run", "-s", "s", "--json", "-e", "SHOW FORMAT."]);
    assert_eq!(shown(&report, 0), [pair("FORMAT", "F6.1")]);
    assert_eq!(report["saved"], false);
}

#[test]
fn named_datasets_keep_their_split_filter_and_declared_names_between_runs() {
    let dir = Workdir::new("datasets-state");
    let data = "DATA LIST LIST /g x.\nBEGIN DATA\n1 1\n1 0\n2 1\nEND DATA.\n\
                SPLIT FILE BY g.\nFILTER BY x.\nDATASET NAME first.\nDATASET DECLARE later.\n\
                DATA LIST LIST /y.\nBEGIN DATA\n5\nEND DATA.";
    dir.ok(&["run", "-s", "d", "-e", data]);
    let description = dir.json(&["describe", "-s", "d", "--json"]);
    assert_eq!(
        description["session"]["datasets"],
        serde_json::json!([{"name": "later"}, {"name": "first", "cases": 3, "variables": 2}])
    );
    let show = "DATASET ACTIVATE first.\nSHOW SPLIT FILTER.";
    let report = dir.json(&["run", "-s", "d", "--json", "-e", show]);
    assert_eq!(
        shown(&report, 1),
        [pair("SPLIT", "Split by g"), pair("FILTER", "Filtered by x")]
    );
}

#[test]
fn temporary_ends_with_its_run_and_random_numbers_go_on() {
    let dir = Workdir::new("temporary");
    let get = get_fixture("survey_basic.sav");
    dir.ok(&["run", "-s", "t", "-e", &get]);
    let sample = "TEMPORARY.\nSAMPLE .5.";
    let report = dir.json(&["run", "-s", "t", "--json", "-e", sample]);
    // the sample was temporary; the random numbers it drew changed the session
    assert_eq!(report["dataset"][0], 200);
    assert_eq!(report["saved"], true);
    let state = dir.0.join(".statscraft/sessions/t/state.json");
    let state: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(state).unwrap()).unwrap();
    assert_ne!(
        state["random"]["seed"].as_u64().unwrap(),
        2_000_000,
        "{state}"
    );
    // two samples in two runs keep the cases they keep in one run
    let split = dir.json(&["run", "-s", "t", "--json", "-e", "SAMPLE .5."]);
    let one_run = format!("{get}\n{sample}\nEXECUTE.\nSAMPLE .5.");
    let whole = dir.json(&["run", "--json", "-e", &one_run]);
    assert_eq!(split["dataset"], whole["dataset"]);
}

#[test]
fn run_saves_output_that_a_later_run_opens_and_converts() {
    let w = Workdir::new("scout");
    let save = format!(
        "{}\nFREQUENCIES gender /BARCHART.\nOUTPUT SAVE OUTFILE='gender.scout'.",
        get_fixture("survey_basic.sav")
    );
    let first = w.json(&["run", "--json", "-s", "scout", "-e", &save]);
    assert_eq!(first["ok"], true);
    // the file is JSON an agent reads directly
    let text = std::fs::read_to_string(w.0.join("gender.scout")).unwrap();
    let file: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(file["format"], "statscraft-output");
    let command = &file["items"][0];
    assert_eq!(command["command"], "FREQUENCIES");
    assert_eq!(command["syntax"], "FREQUENCIES gender /BARCHART.");
    let first_table = &first["commands"][1]["tables"][0];
    // the same cells; the file writes whole numbers without a fraction
    let cells = |rows: &serde_json::Value| -> Vec<Option<f64>> {
        let rows = rows.as_array().unwrap().iter();
        rows.flat_map(|r| r.as_array().unwrap().iter().map(|c| c.as_f64()))
            .collect()
    };
    assert_eq!(
        cells(&command["items"][0]["rows"]),
        cells(&first_table["rows"])
    );
    assert_eq!(command["items"][0]["rows"][1][2], first_table["rows"][1][2]);
    // a later run without data converts it; the opened items are not repeated in the JSON
    let open = "OUTPUT OPEN FILE='gender.scout'.\n\
                OUTPUT EXPORT /CSV DOCUMENTFILE='gender.csv'.\n\
                OUTPUT DISPLAY.";
    let second = w.json(&["run", "--json", "-e", open]);
    assert_eq!(second["commands"][0]["document"], "Document1");
    assert!(second["commands"][0].get("opened").is_none());
    let csv = std::fs::read_to_string(w.0.join("gender.csv")).unwrap();
    assert!(
        csv.starts_with(first_table["title"].as_str().unwrap()),
        "{csv}"
    );
    // OUTPUT DISPLAY counts the opened tables and chart; its own table joins after it
    let documents = &second["commands"][2]["tables"][0]["rows"];
    let items = command["items"].as_array().unwrap().len();
    assert_eq!(documents[0][1].as_f64(), Some(items as f64));
}

#[test]
fn chart_adds_a_chart_from_a_json_file_and_keeps_its_syntax() {
    let dir = Workdir::new("chart");
    let spec = serde_json::json!({
        "mark": "line",
        "title": "Readers per week",
        "data": {"values": [{"week": 1, "readers": 40}, {"week": 2, "readers": 46}]},
        "encoding": {
            "x": {"field": "week", "type": "ordinal"},
            "y": {"field": "readers", "type": "quantitative"}
        }
    });
    std::fs::write(dir.0.join("readers.json"), spec.to_string()).unwrap();
    let result = dir.json(&[
        "chart",
        "readers.json",
        "-s",
        "c1",
        "--json",
        "--charts",
        "pictures",
    ]);
    let command = &result["commands"][0];
    assert_eq!(command["name"], "BEGIN CHART");
    assert_eq!(command["document"], "Document1");
    assert_eq!(command["charts"][0]["kind"], "line");
    assert_eq!(
        command["charts"][0]["series"][0]["values"],
        serde_json::json!([40.0, 46.0])
    );
    let pictures = std::fs::read_dir(dir.0.join("pictures")).unwrap().count();
    assert_eq!(pictures, 1);
    // the session keeps the syntax, which runs again as it is
    let trail = std::fs::read_to_string(dir.0.join(".statscraft/sessions/c1/syntax.sps")).unwrap();
    assert!(
        trail.contains("BEGIN CHART\n{") && trail.contains("}\nEND CHART."),
        "{trail}"
    );

    // the chart JSON written above reads back from standard input
    let chart = command["charts"][0].to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_statscraft"))
        .args(["chart", "-", "--json"])
        .current_dir(&dir.0)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    std::io::Write::write_all(&mut stdin, chart.as_bytes()).unwrap();
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    let again: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(again["commands"][0]["charts"][0], command["charts"][0]);

    // a refused chart is an error with its reason
    std::fs::write(dir.0.join("bad.json"), r#"{"mark": "rect"}"#).unwrap();
    let out = dir.run(&["chart", "bad.json"]);
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("Vega-Lite: mark rect is not supported"),
        "{stderr}"
    );
}

#[test]
fn a_file_session_keeps_its_output_between_runs() {
    let w = Workdir::new("keepout");
    let first = w.json(&[
        "run",
        "--json",
        "-s",
        "o",
        "-e",
        &format!(
            "{}\nFREQUENCIES gender.\nOUTPUT MODIFY /SELECT TABLES /OBJECTPROPERTIES VISIBLE=NO.\n\
             FREQUENCIES region.",
            get_fixture("survey_basic.sav")
        ),
    ]);
    assert_eq!(first["ok"], true);
    let kept = w.0.join(".statscraft/sessions/o/outputs");
    assert!(kept.join("0.scout").exists());

    // describe lists the document with the tables of both commands
    let described = w.json(&["describe", "-s", "o", "--json"]);
    let documents = &described["session"]["output_documents"];
    assert_eq!(documents[0]["name"], "Document1");
    assert_eq!(documents[0]["tables"], 2);
    assert_eq!(described["session"]["designated_output"], "Document1");

    // a check and a failed run leave the kept output as it was
    let before = std::fs::read_to_string(kept.join("0.scout")).unwrap();
    w.ok(&["check", "-s", "o", "-e", "FREQUENCIES gender."]);
    assert!(
        !w.run(&["run", "-s", "o", "-e", "FREQUENCIES nosuch."])
            .status
            .success()
    );
    assert_eq!(
        std::fs::read_to_string(kept.join("0.scout")).unwrap(),
        before
    );

    // a later run adds to it, exports only what is visible and saves the whole document
    let second = w.json(&[
        "run",
        "--json",
        "-s",
        "o",
        "-e",
        "FREQUENCIES gender.\n\
         OUTPUT EXPORT /CSV DOCUMENTFILE='visible.csv' /CONTENTS EXPORT=VISIBLE.\n\
         OUTPUT SAVE OUTFILE='all.scout'.",
    ]);
    assert_eq!(second["commands"][0]["document"], "Document1");
    let csv = std::fs::read_to_string(w.0.join("visible.csv")).unwrap();
    // the first table (gender, hidden in run 1) is left out; the region table of run 1 and the
    // gender table of this run stand in it
    assert!(csv.contains("Region"), "{csv}");
    assert_eq!(csv.matches("Gender").count(), 1, "{csv}");
    let all = std::fs::read_to_string(w.0.join("all.scout")).unwrap();
    let all: serde_json::Value = serde_json::from_str(&all).unwrap();
    assert_eq!(all["items"].as_array().unwrap().len(), 3);
}

#[test]
fn a_heading_hidden_in_one_run_leaves_the_exports_of_a_later_run_without_it() {
    let w = Workdir::new("keepheading");
    let data = get_fixture("survey_basic.sav");
    w.ok(&[
        "run",
        "-s",
        "h",
        "-e",
        &format!(
            "{data}\nFREQUENCIES gender.\nDESCRIPTIVES age.\n\
             OUTPUT MODIFY /SELECT HEADINGS /IF COMMANDS=['FREQUENCIES'] \
             /OBJECTPROPERTIES VISIBLE=NO."
        ),
    ]);
    w.ok(&[
        "run",
        "-s",
        "h",
        "-e",
        "OUTPUT EXPORT /CONTENTS EXPORT=VISIBLE /HTML DOCUMENTFILE='seen.html' \
         /PDF DOCUMENTFILE='seen.pdf'.\n\
         OUTPUT EXPORT /HTML DOCUMENTFILE='all.html'.",
    ]);
    let read = |name: &str| std::fs::read_to_string(w.0.join(name)).unwrap();
    let (seen, all) = (read("seen.html"), read("all.html"));
    assert!(all.contains("<h2>FREQUENCIES</h2>") && all.contains("<h2>DESCRIPTIVES</h2>"));
    assert!(!seen.contains("<h2>FREQUENCIES</h2>") && seen.contains("<h2>DESCRIPTIVES</h2>"));
    // the tables of the command stay
    assert_eq!(
        seen.matches("<table>").count(),
        all.matches("<table>").count()
    );
    assert!(w.0.join("seen.pdf").metadata().unwrap().len() > 0);
}

#[test]
fn a_file_session_takes_its_output_back_from_a_save_that_stopped_halfway() {
    let w = Workdir::new("keepswap");
    let data = get_fixture("survey_basic.sav");
    w.ok(&[
        "run",
        "-s",
        "x",
        "-e",
        &format!("{data}\nFREQUENCIES gender."),
    ]);
    // the state after the first rename of a save and before the second
    let session = w.0.join(".statscraft/sessions/x");
    std::fs::rename(session.join("outputs"), session.join("outputs.old")).unwrap();
    let described = w.json(&["describe", "-s", "x", "--json"]);
    assert_eq!(described["session"]["output_documents"][0]["tables"], 1);
    assert!(session.join("outputs").is_dir() && !session.join("outputs.old").exists());
}

#[test]
fn a_file_session_keeps_which_output_document_is_designated() {
    let w = Workdir::new("keepdesignated");
    let data = get_fixture("survey_basic.sav");
    w.ok(&[
        "run",
        "-s",
        "d",
        "-e",
        &format!("{data}\nFREQUENCIES gender.\nOUTPUT NEW NAME=second.\nFREQUENCIES region."),
    ]);
    // the next table goes to the designated one; OUTPUT ACTIVATE of the first goes back
    w.ok(&["run", "-s", "d", "-e", "FREQUENCIES gender."]);
    let described = w.json(&["describe", "-s", "d", "--json"]);
    let documents = described["session"]["output_documents"].as_array().unwrap();
    assert_eq!(documents[0]["name"], "Document1");
    assert_eq!(documents[0]["tables"], 1);
    assert_eq!(documents[1]["name"], "second");
    assert_eq!(documents[1]["tables"], 2);
    assert_eq!(described["session"]["designated_output"], "second");
    w.ok(&[
        "run",
        "-s",
        "d",
        "-e",
        "OUTPUT ACTIVATE Document1.\nFREQUENCIES region.",
    ]);
    let described = w.json(&["describe", "-s", "d", "--json"]);
    assert_eq!(described["session"]["output_documents"][0]["tables"], 2);

    // closing every document removes what the session kept, and the names go on counting
    w.ok(&["run", "-s", "d", "-e", "OUTPUT CLOSE ALL."]);
    assert!(!w.0.join(".statscraft/sessions/d/outputs/0.scout").exists());
    w.ok(&["run", "-s", "d", "-e", "FREQUENCIES gender."]);
    let described = w.json(&["describe", "-s", "d", "--json"]);
    assert_eq!(
        described["session"]["output_documents"][0]["name"],
        "Document2"
    );
}

/// Every command example that reads the sample file runs on it without an error or a warning,
/// and still prints the output its page shows. In this process, through the session the command
/// line runs its syntax in: `statscraft run` prints what `output_with` makes, and reading the
/// file and the arguments are tested by the tests of the command line above.
#[test]
fn examples_on_the_sample_file_run() {
    let sample = format!(
        "{}/../../docs/sample/survey.sav",
        env!("CARGO_MANIFEST_DIR")
    );
    let specs: Vec<_> = statscraft_syntax::command_specs()
        .iter()
        .filter(|spec| spec.example.contains("survey.sav"))
        .collect();
    assert!(!specs.is_empty(), "no command example reads survey.sav");
    for spec in specs {
        // a folder of its own for each, as the example may write files
        let dir = Workdir::new(&format!("example-{}", spec.name.replace(' ', "-")));
        std::fs::copy(&sample, dir.0.join("survey.sav")).unwrap();
        let mut session = statscraft_engine::session::Session::default();
        session.set_work_dir(dir.0.clone()).unwrap();
        let result = session
            .run(spec.example, None)
            .unwrap_or_else(|e| panic!("{}: {e:?}", spec.name));
        let out = result.output_with(false, false, false);
        assert!(!out.contains("warning:"), "{}: {out}", spec.name);
        if let Some(expected) = statscraft_syntax::example_output(spec.name) {
            assert!(
                out.contains(expected),
                "{}: the output changed:\n{out}",
                spec.name
            );
        }
    }
}

#[test]
fn bad_files_and_names_give_messages_that_say_what_is_wrong() {
    let dir = Workdir::new("badfiles");
    let text = |args: &[&str]| {
        let out = dir.run(args);
        assert!(!out.status.success(), "{args:?}");
        String::from_utf8_lossy(&out.stderr).to_string()
    };
    // a file with nothing in it, and one that is not a data file
    std::fs::write(dir.0.join("empty.sav"), b"").unwrap();
    std::fs::write(dir.0.join("text.sav"), b"\x9d\xce\xa2\x59 and more").unwrap();
    let empty = text(&["describe", "empty.sav"]);
    assert!(empty.contains("empty or cut short"), "{empty}");
    assert!(!empty.contains("buffer"), "{empty}");
    let other = text(&["describe", "text.sav"]);
    assert!(
        other.contains("starts with the bytes 9D CE A2 59"),
        "{other}"
    );
    // a character that shows as nothing is named by its code
    let control = text(&["run", "-e", "\u{3}FREQUENCIES x."]);
    assert!(control.contains("unexpected character U+0003"), "{control}");
    // a session name is a folder name
    let long = "a".repeat(65);
    let name = text(&["run", "-s", &long, "-e", "FREQUENCIES x."]);
    assert!(name.contains("at most 64 characters"), "{name}");
    let ok = "a".repeat(64);
    let out = dir.run(&[
        "run",
        "-s",
        &ok,
        "-e",
        "DATA LIST FREE /x.\nBEGIN DATA\n1\nEND DATA.",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `statscraft code`: a script from a file and from standard input, with the file sessions of
/// `statscraft mcp`; the home, data and runtime folders are the test's own, so no open window
/// is reached.
#[test]
fn code_runs_a_script_from_a_file_and_from_standard_input() {
    use std::io::Write;
    let dir = Workdir::new("code");
    std::fs::create_dir_all(dir.0.join("home")).unwrap();
    let command = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_statscraft"));
        command
            .current_dir(&dir.0)
            .env("HOME", dir.0.join("home"))
            .env("USERPROFILE", dir.0.join("home"))
            .env("XDG_DATA_HOME", dir.0.join("data"))
            .env("LOCALAPPDATA", dir.0.join("data"))
            .env("XDG_RUNTIME_DIR", dir.0.join("runtime"));
        command
    };
    let script = dir.0.join("count.js");
    std::fs::write(
        &script,
        format!(
            "async () => {{\n  console.log('counting');\n  return statscraft.describe({{ file: {} }}).case_count;\n}}\n",
            serde_json::json!(fixture("survey_basic.sav"))
        ),
    )
    .unwrap();
    let out = command().arg("code").arg(&script).output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "200");
    assert_eq!(String::from_utf8_lossy(&out.stderr).trim(), "counting");

    let out = command()
        .args(["code", "--json", script.to_str().unwrap()])
        .output()
        .unwrap();
    let result: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["ok"], true);
    assert_eq!(result["value"], 200);
    assert_eq!(result["logs"], serde_json::json!(["counting"]));

    // standard input, a file session kept where the MCP server keeps it
    let mut child = command()
        .args(["code", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    write!(
        child.stdin.take().unwrap(),
        "async () => statscraft.run_syntax({{ session: 's', syntax: {} }}).ok",
        serde_json::json!(format!("GET FILE='{}'.\n", fixture("survey_basic.sav")))
    )
    .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "true");
    assert!(
        dir.0
            .join("data")
            .join(if cfg!(windows) {
                "Statscraft"
            } else {
                "statscraft"
            })
            .join("sessions/s/syntax.sps")
            .exists()
    );

    // an error names its line and fails
    std::fs::write(&script, "async () => {\n  throw new Error('stop');\n}\n").unwrap();
    let out = command().arg("code").arg(&script).output().unwrap();
    assert!(!out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).trim(),
        "error: line 2, column 13: stop"
    );
}
