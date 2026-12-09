//! Scratch variables, LAG and $CASENUM. `reference_data.rs` compares the same rules with the
//! reference program on whole files.

use statscraft_data::{Dataset, Values};
use statscraft_engine::session::Session;

fn run(session: &mut Session, source: &str) {
    if let Err(errors) = session.run(source, None) {
        panic!("{errors:?}");
    }
}

fn error(session: &mut Session, source: &str) -> String {
    session.run(source, None).unwrap_err()[0].message.clone()
}

fn show(data: &Dataset, name: &str) -> String {
    match data.variable(name).unwrap().values() {
        Values::Numeric(values) => values
            .iter()
            .map(|v| v.map_or(".".to_string(), |v| v.to_string()))
            .collect::<Vec<_>>()
            .join(" "),
        Values::String(values) => values.iter().collect::<Vec<_>>().join("|"),
    }
}

fn data(source: &str) -> Session {
    let mut session = Session::default();
    run(&mut session, source);
    session
}

const THREE: &str = "DATA LIST FREE /amt.\nBEGIN DATA\n3 3 3\nEND DATA.\n";

#[test]
fn a_scratch_variable_starts_at_zero_and_carries_from_case_to_case() {
    // a new variable starts missing in every case, a scratch variable only once
    let session = data(&format!(
        "{THREE}COMPUTE sumnew = amt + sumnew.\nCOMPUTE #acc = amt + #acc.\nCOMPUTE running = #acc."
    ));
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "sumnew"), ". . .");
    assert_eq!(show(data, "running"), "3 6 9");
    assert!(data.variable_names().all(|n| !n.starts_with('#')));
}

#[test]
fn a_scratch_variable_assigned_before_use_needs_no_earlier_case() {
    let session = data(&format!(
        "{THREE}COMPUTE #t = amt * $CASENUM.\nCOMPUTE t = #t + 1."
    ));
    assert_eq!(show(session.dataset().unwrap(), "t"), "4 7 10");
}

#[test]
fn a_value_kept_inside_do_if_fills_the_cases_after_it() {
    let source = "DATA LIST LIST /x.\nBEGIN DATA\n5\n.\n.\n7\n.\nEND DATA.\n\
        DO IF NOT MISSING(x).\nCOMPUTE #last = x.\nEND IF.\nCOMPUTE filled = #last.\n\
        IF MISSING(x) x = LAG(x).";
    let session = data(source);
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "filled"), "5 5 5 7 7");
    // LAG sees the earlier case as it ended the pass, so the fill runs on
    assert_eq!(show(data, "x"), "5 5 5 7 7");
}

#[test]
fn lag_counts_the_kept_cases_and_casenum_every_case_read() {
    let source = "DATA LIST FREE /x.\nBEGIN DATA\n4 2 9 6 1\nEND DATA.\n\
        COMPUTE #n = #n + 1.\nSELECT IF x <> 2.\nCOMPUTE n = #n.\nCOMPUTE c = $CASENUM.\n\
        COMPUTE back = LAG(x).\nCOMPUTE back2 = LAG(x, 2).";
    let session = data(source);
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "n"), "1 3 4 5");
    assert_eq!(show(data, "c"), "1 3 4 5");
    assert_eq!(show(data, "back"), ". 4 9 6");
    assert_eq!(show(data, "back2"), ". . 4 9");
}

#[test]
fn lag_of_a_string_is_blank_at_first() {
    let source = "DATA LIST LIST /s (A3).\nBEGIN DATA\nab\ncd\nEND DATA.\n\
        STRING prev (A3).\nCOMPUTE prev = LAG(s).";
    let session = data(source);
    assert_eq!(show(session.dataset().unwrap(), "prev"), "|ab");
}

#[test]
fn scratch_variables_end_with_the_pass() {
    let mut session = data(THREE);
    assert_eq!(
        error(&mut session, "COMPUTE #a = 1.\nEXECUTE.\nCOMPUTE b = #a."),
        "unknown variable #a"
    );
    assert_eq!(
        error(&mut session, "COMPUTE #a = 1.\nDESCRIPTIVES #a."),
        "unknown variable #a"
    );
    assert_eq!(
        error(&mut session, "COMPUTE #a = 1.\nTEMPORARY.\nCOMPUTE b = #a."),
        "unknown variable #a"
    );
    // nor does the next run see them
    run(&mut session, "COMPUTE #a = 1.");
    assert_eq!(
        error(&mut session, "COMPUTE b = #a."),
        "unknown variable #a"
    );
}

#[test]
fn scratch_variables_have_no_labels_weights_or_splits() {
    let mut session = data(THREE);
    let message = |session: &mut Session, command: &str| {
        error(session, &format!("COMPUTE #a = 1.\n{command}"))
    };
    assert_eq!(
        message(&mut session, "WEIGHT BY #a."),
        "WEIGHT cannot name the scratch variable #a"
    );
    assert_eq!(
        message(&mut session, "VARIABLE LABELS #a 'A'."),
        "VARIABLE LABELS cannot name the scratch variable #a"
    );
    assert_eq!(
        message(&mut session, "MISSING VALUES #a (9)."),
        "MISSING VALUES cannot name the scratch variable #a"
    );
    assert_eq!(
        message(&mut session, "SPLIT FILE BY #a."),
        "SPLIT FILE cannot name the scratch variable #a"
    );
    assert_eq!(
        message(&mut session, "COUNT n = amt TO #a (1)."),
        "a TO list cannot hold scratch and other variables at once (amt TO #a)"
    );
    // ALL leaves scratch variables out
    run(&mut session, "COMPUTE #a = 3.\nCOUNT n = ALL (3).");
    assert_eq!(show(session.dataset().unwrap(), "n"), "1 1 1");
}

#[test]
fn numeric_and_string_declare_scratch_variables_that_keep_their_value() {
    let source = format!(
        "{THREE}NUMERIC #n.\nSTRING #s (A4).\nCOMPUTE #n = #n + amt.\n\
         IF ($CASENUM = 2) #s = 'two'.\nCOMPUTE n = #n.\nSTRING s (A4).\nCOMPUTE s = #s."
    );
    let session = data(&source);
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "n"), "3 6 9");
    assert_eq!(show(data, "s"), "|two|two");
}

#[test]
fn an_error_case_by_case_names_the_case() {
    let mut session = data(THREE);
    let errors = session
        .run("COMPUTE #a = #a + 1.\nCOMPUTE b = (#a > 1) AND amt.", None)
        .unwrap_err();
    let message = &errors[0].message;
    assert!(
        message.contains("run case by case at the data pass, case 1: the right operand of AND"),
        "{message}"
    );
    // the waiting command that failed is named, with its line
    assert_eq!(errors[0].command.as_deref(), Some("COMPUTE"), "{errors:?}");
    assert_eq!(errors[0].line, Some(2), "{errors:?}");
}

/// The kept cases are joined in pieces as they come; 20,000 cases cross the piece boundary twice
/// and leave a short last piece, and the values must be those of a plain loop in Rust.
#[test]
fn a_pass_case_by_case_over_many_cases_gives_the_values_of_a_plain_loop() {
    let session = data(
        "INPUT PROGRAM.\nLOOP #i = 1 TO 20000.\nCOMPUTE x = #i * 2 - MOD(#i, 7).\nEND CASE.\nEND LOOP.\n\
         END FILE.\nEND INPUT PROGRAM.\n\
         NUMERIC total (F12).\nLEAVE total.\nCOMPUTE total = total + x.\n\
         SELECT IF MOD(x, 3) <> 0.\n\
         COMPUTE back3 = LAG(x, 3).\nCOMPUTE #n = #n + 1.\nCOMPUTE n = #n.",
    );
    let data = session.dataset().unwrap();
    let column = |name: &str| -> Vec<Option<f64>> {
        data.variable(name)
            .unwrap()
            .numeric()
            .unwrap()
            .iter()
            .collect()
    };
    let (mut running, mut kept) = (0.0, Vec::new());
    let mut totals = Vec::new();
    for i in 1..=20_000u32 {
        let x = f64::from(2 * i - i % 7);
        running += x;
        if x % 3.0 != 0.0 {
            kept.push(x);
            totals.push(Some(running));
        }
    }
    let back3: Vec<Option<f64>> = (0..kept.len())
        .map(|j| j.checked_sub(3).map(|k| kept[k]))
        .collect();
    let n: Vec<Option<f64>> = (1..=kept.len()).map(|j| Some(j as f64)).collect();
    assert_eq!(data.case_count(), kept.len());
    assert_eq!(
        column("x"),
        kept.iter().map(|x| Some(*x)).collect::<Vec<_>>()
    );
    assert_eq!(column("total"), totals);
    assert_eq!(column("back3"), back3);
    assert_eq!(column("n"), n);
    assert!(data.variable_names().all(|name| !name.starts_with('#')));
}
