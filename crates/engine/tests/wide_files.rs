//! Wide files: the commands of the other tests on a file of hundreds or thousands of variables
//! and 30 cases (more variables than cases). Each must end with a result or an error that names
//! the trouble: no panic, no run of 30 seconds or more, no one allocation of 256 MB or more,
//! no NaN or infinity in a cell or a message. Invented data (the 30 cases of the other tests
//! with variables v1 to vN made from them).

use crate::degenerate_data::{Ended, run_on, shown};
use crate::stats_syntax::base_dataset;
use statscraft_engine::session::Session;
use std::time::Duration;

/// `{v}` stands for the list of the made variables.
const COMMANDS: &[&str] = &[
    "DESCRIPTIVES {v}.",
    "FREQUENCIES {v} /FORMAT=NOTABLE /STATISTICS=MEAN STDDEV.",
    "CORRELATIONS {v}.",
    "NONPAR CORR {v}.",
    "REGRESSION /DEPENDENT y /METHOD=ENTER {v}.",
    "REGRESSION /DEPENDENT y /METHOD=FORWARD {v}.",
    "FACTOR /VARIABLES {v}.",
    "FACTOR /VARIABLES {v} /EXTRACTION=ML.",
    "CLUSTER {v} /METHOD=WARD.",
    "QUICK CLUSTER {v} /CRITERIA=CLUSTERS(3).",
    "PROXIMITIES {v} /VIEW=VARIABLE.",
    "PROXIMITIES {v} /VIEW=CASE.",
    "T-TEST GROUPS=h(1,2) /VARIABLES={v}.",
    "ONEWAY {v} BY g.",
    "MEANS {v} BY g.",
    "NPAR TESTS /K-W={v} BY g(1,3).",
    "NPAR TESTS /M-W={v} BY h(1,2).",
    "EXAMINE {v} /PLOT=NONE.",
    "GLM {v} BY g.",
    "MANOVA {v} BY g(1,3).",
    "DISCRIMINANT /GROUPS=g(1,3) /VARIABLES={v}.",
    "LOGISTIC REGRESSION b WITH {v}.",
    "NOMREG o WITH {v}.",
    "COXREG y /STATUS=b(1) /METHOD=ENTER {v}.",
    "RELIABILITY /VARIABLES={v}.",
    "CATPCA VARIABLES={v} /ANALYSIS={v}.",
    "MVA VARIABLES={v}.",
    "CODEBOOK {v}.",
    "SUMMARIZE /TABLES={v} /CELLS=COUNT MEAN.",
    "LIST {v}.",
    "DISPLAY DICTIONARY.",
    "CTABLES /TABLE g BY {v}.",
    "OLAP CUBES {v} BY g.",
    "FLIP VARIABLES={v}.",
    "GENLIN y WITH {v}.",
    "PLS y WITH {v}.",
    "MIXED y WITH {v} /FIXED={v}.",
    "KM y BY g /STATUS=b(1).",
    "AGGREGATE /OUTFILE=* MODE=ADDVARIABLES /BREAK=g /m=MEAN(v1).",
    "SORT CASES BY {v}.",
    "RANK VARIABLES={v}.",
    "AUTORECODE VARIABLES=v1 /INTO r1.",
    "SAVE OUTFILE='wide_probe.zsav'.",
    "SAVE TRANSLATE OUTFILE='wide_probe.csv' /TYPE=CSV /REPLACE.",
    "SAVE TRANSLATE OUTFILE='wide_probe.xlsx' /TYPE=XLS /REPLACE.",
];

/// Makes `n` variables v1 to vn from x, z and the case number.
fn wide(n: usize) -> String {
    format!(
        "NUMERIC v1 TO v{n}.\nVECTOR v = v1 TO v{n}.\nLOOP #i = 1 TO {n}.\n\
         COMPUTE v(#i) = x * #i / {n} + MOD(#i * $CASENUM, 7) + z.\nEND LOOP.\n"
    )
}

fn run_wide(n: usize, commands: &[&str]) {
    let mut failures = Vec::new();
    // the files the commands write go to a folder of their own
    let dir = std::env::temp_dir().join(format!("statscraft-wide-{n}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut setup = Session::with_dataset(Some(base_dataset().clone()));
    setup.run(&wide(n), None).unwrap();
    let data = setup.dataset().unwrap().clone();
    let cd = format!("CD '{}'.\n", dir.display());
    for command in commands {
        let source = format!("{cd}{}\n", command.replace("{v}", &format!("v1 TO v{n}")));
        match run_on(data.clone(), source.clone(), Duration::from_secs(30), false) {
            Ended::Fine(found) => failures.extend(
                found
                    .into_iter()
                    .map(|f| format!("[{n} variables] {f}: {}", shown(command))),
            ),
            Ended::Hang => {
                failures.push(format!(
                    "[{n} variables] no end within 30 s: {}",
                    shown(command)
                ));
                break;
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        failures.is_empty(),
        "{} troubles:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn a_file_of_a_hundred_variables_meets_every_command() {
    run_wide(100, COMMANDS);
}

/// The commands that take a list of thousands of variables in their stride.
const LIGHT: &[&str] = &[
    "DESCRIPTIVES {v}.",
    "FREQUENCIES {v} /FORMAT=NOTABLE /STATISTICS=MEAN STDDEV.",
    "T-TEST GROUPS=h(1,2) /VARIABLES={v}.",
    "ONEWAY {v} BY g.",
    "MEANS {v} BY g.",
    "NPAR TESTS /K-W={v} BY g(1,3).",
    "EXAMINE {v} /PLOT=NONE.",
    "CODEBOOK {v}.",
    "SUMMARIZE /TABLES={v} /CELLS=COUNT MEAN.",
    "LIST {v}.",
    "DISPLAY DICTIONARY.",
    "SORT CASES BY {v}.",
    "RANK VARIABLES={v}.",
    "FLIP VARIABLES={v}.",
    "SAVE OUTFILE='wide_probe.zsav'.",
    "SAVE TRANSLATE OUTFILE='wide_probe.csv' /TYPE=CSV /REPLACE.",
    "SAVE TRANSLATE OUTFILE='wide_probe.xlsx' /TYPE=XLS /REPLACE.",
];

#[test]
fn a_file_of_two_thousand_variables_meets_the_light_commands() {
    run_wide(2000, LIGHT);
}
