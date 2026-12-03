//! `statscraft db` and `statscraft plan --apply`, end to end in a temporary working directory.

use crate::common::{Workdir, fixture};
use serde_json::Value;
use std::process::Command;

#[test]
fn export_apply_and_import_through_sqlite() {
    let w = Workdir::new("flow");
    let fixture = fixture("survey_basic.sav");
    let (ok, out) = w.run_json(&[
        "db", "export", &fixture, "--sqlite", "s.db", "--name", "survey",
    ]);
    assert!(ok, "{out}");
    assert_eq!(out["table"], "data_survey");
    assert_eq!(out["case_count"], 200);
    let (ok, out) = w.run_json(&[
        "db", "export", &fixture, "--sqlite", "s.db", "--name", "survey",
    ]);
    assert!(!ok);
    assert_eq!(out["error"]["code"], "dataset_exists");

    let syntax = "RECODE age (LOWEST THRU 29 = 1) (ELSE = 0) INTO young.\n\
                  VARIABLE LABELS young 'Under 30'.";
    let apply = |actor: &str| {
        w.run_json(&[
            "plan", "-e", syntax, "--sqlite", "s.db", "--name", "survey", "--apply", "--actor",
            actor,
        ])
    };
    let (ok, out) = apply("");
    assert!(!ok);
    assert_eq!(out["error"]["code"], "actor_required");
    let (ok, out) = apply("tester");
    assert!(ok, "{out}");
    assert_eq!(out["applied"]["operation_count"], 2);
    let (ok, out) = apply("tester");
    assert!(!ok, "the target exists now");
    assert_eq!(out["error"]["code"], "target_already_exists");

    let (ok, out) = w.run_json(&[
        "db", "import", "--sqlite", "s.db", "--name", "survey", "--out", "b.sav",
    ]);
    assert!(ok, "{out}");
    assert_eq!(out["variable_count"], 20);
    let describe = Command::new(env!("CARGO_BIN_EXE_statscraft"))
        .args(["describe", "b.sav", "--json"])
        .current_dir(&w.0)
        .output()
        .unwrap();
    let d: Value = serde_json::from_slice(&describe.stdout).unwrap();
    let young = &d["variables"][19];
    assert_eq!(young["name"], "young");
    assert_eq!(young["label"], "Under 30");
    assert_eq!(young["n_valid"], 200);

    let (ok, out) = w.run_json(&[
        "db",
        "import",
        "--sqlite",
        "missing.db",
        "--name",
        "x",
        "--out",
        "x.sav",
    ]);
    assert!(!ok);
    assert_eq!(out["error"]["code"], "database_unavailable");
}
