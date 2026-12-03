//! `IF ($CASENUM = k) v = constant.` (a cell edit) sets one value without going over the cases.
//! It must leave the data exactly as the general path does: the same line with a condition the
//! short path does not take (`AND 1 = 1`) is the oracle.

use statscraft_data::Values;
use statscraft_engine::session::Session;

const DATA: &str = "DATA LIST LIST /id (F2) n (F8.2) s (A4) d (DATE11) t (TIME8).
BEGIN DATA
1 1.5 abc 2024-01-05 01:02:03
2 . xy 2024-02-06 02:03:04
3 3.5 abcd 2024-03-07 03:04:05
4 4.5 w 2024-04-08 04:05:06
5 5.5 z 2024-05-09 05:06:07
END DATA.
MISSING VALUES n (99).
VARIABLE LABELS n 'a label'.
VALUE LABELS id 1 'one'.
";

/// The values of every variable, numbers as bits, with each variable's format.
fn fingerprint(session: &Session) -> Vec<String> {
    let data = session.dataset().expect("a dataset");
    data.variables()
        .map(|v| match v.values() {
            Values::Numeric(values) => format!(
                "{} {} {:?}",
                v.name(),
                v.format(),
                values
                    .iter()
                    .map(|x| x.map(f64::to_bits))
                    .collect::<Vec<_>>()
            ),
            Values::String(values) => format!(
                "{} {} {:?}",
                v.name(),
                v.format(),
                values.iter().collect::<Vec<_>>()
            ),
        })
        .collect()
}

/// The data after `edit` as typed and after the line with a condition that takes the general
/// path, or the error each gave.
fn both(setup: &str, edit: &str) -> (Result<Vec<String>, String>, Result<Vec<String>, String>) {
    let general = edit.replace("IF (", "IF (1 = 1 AND ");
    let run = |text: &str| {
        let mut session = Session::default();
        // the data and its dictionary always load, and are the data that undo goes back to
        session
            .run(&format!("{DATA}{setup}"), None)
            .unwrap_or_else(|e| panic!("{e:?}"));
        let before = fingerprint(&session);
        session.run(text, None).map_err(|e| e[0].message.clone())?;
        // undo gives the data as it was before the line, redo gives the same data again; a line
        // that changes nothing is no step to undo
        let done = fingerprint(&session);
        if done != before {
            assert!(session.undo(), "{text}");
            assert_eq!(before, fingerprint(&session), "{text}");
            assert!(session.redo(), "{text}");
            assert_eq!(done, fingerprint(&session), "{text}");
        }
        Ok(done)
    };
    (run(edit), run(&general))
}

#[test]
fn a_cell_edit_equals_the_general_path() {
    let setups = [
        "",
        "WEIGHT BY id.\n",
        "COMPUTE keep = n > 2.\nFILTER BY keep.\n",
        "SORT CASES BY s.\nSPLIT FILE BY id.\n",
    ];
    let edits = [
        "IF ($CASENUM = 2) n = 7.5.",
        "IF ($CASENUM = 1) n = $SYSMIS.",
        "IF ($CASENUM = 2) n = 99.",
        "IF ($CASENUM = 5) n = -0.0000001234.",
        "IF ($CASENUM = 3) n = 1E300.",
        "IF ($CASENUM = 4) n = 1 / 3.",
        "IF ($CASENUM = 3) s = 'toolongvalue'.",
        "IF ($CASENUM = 3) s = 'ab  '.",
        "IF ($CASENUM = 2) s = ''.",
        "IF ($CASENUM = 1) d = DATE.DMY(29, 2, 2024).",
        "IF ($CASENUM = 1) d = DATE.DMY(5, 3, 2024) + 37230.",
        "IF ($CASENUM = 2) t = 3723.25.",
        "IF ($CASENUM = 2) t = -3723.",
        "IF ($CASENUM = 2) ID = 9.",
        "IF ($casenum = 4) N = 8.",
        // the cases that cannot be chosen, and lines that fail: the same either way
        "IF ($CASENUM = 6) n = 1.",
        "IF ($CASENUM = 0) n = 1.",
        "IF ($CASENUM = 2.5) n = 1.",
        "IF ($CASENUM = 1) s = 5.",
        "IF ($CASENUM = 1) n = 'x'.",
        "IF ($CASENUM = 1) nothing = 1.",
    ];
    let mut worked = 0;
    for setup in setups {
        for edit in edits {
            let (fast, general) = both(setup, edit);
            assert_eq!(fast, general, "{setup:?} {edit}");
            worked += usize::from(fast.is_ok());
        }
    }
    // most lines work, and some fail on both paths with the same words
    assert!(worked > 50, "{worked} lines worked");
}

#[test]
fn many_edits_in_one_run_are_one_undo_step_and_the_last_one_wins() {
    let mut session = Session::default();
    session.run(DATA, None).unwrap();
    let before = fingerprint(&session);
    let lines: String = (1..=5)
        .map(|k| format!("IF ($CASENUM = {k}) n = {k}.\nIF ($CASENUM = {k}) n = {k} * 10.\n"))
        .collect();
    session.run(&lines, None).unwrap();
    // the one run is the one thing to undo
    assert_eq!(session.undoable(), Some(lines.trim_end()));
    let data = session.dataset().unwrap();
    let n: Vec<_> = data
        .variable("n")
        .unwrap()
        .numeric()
        .unwrap()
        .iter()
        .collect();
    assert_eq!(n, [10.0, 20.0, 30.0, 40.0, 50.0].map(Some));
    session.undo();
    assert_eq!(fingerprint(&session), before);
}

#[test]
fn edits_in_place_and_added_cases_leave_what_undo_keeps_as_it_was() {
    let steps = [
        "STRING w (A40).\nCOMPUTE w = 'start'.\n",
        "IF ($CASENUM = 2) w = 'a text that is longer than twelve bytes'.\nIF ($CASENUM = 2) n = 7.\n",
        "ADD CASE.\nADD CASE.\nIF ($CASENUM = 6) w = 'xy'.\nIF ($CASENUM = 7) n = 3.\nIF ($CASENUM = 7) w = 'a second text longer than twelve'.\n",
        "IF ($CASENUM = 2) w = 'yet another text over twelve bytes'.\nADD CASE.\nIF ($CASENUM = 8) n = 1.\n",
    ];
    let mut session = Session::default();
    session.run(DATA, None).unwrap();
    let mut states = vec![fingerprint(&session)];
    for step in steps {
        session.run(step, None).unwrap();
        states.push(fingerprint(&session));
    }
    // each step changed something, and the last one is what the general path gives
    assert!(states.windows(2).all(|pair| pair[0] != pair[1]));
    let mut general = Session::default();
    general.run(DATA, None).unwrap();
    for step in steps {
        general
            .run(&step.replace("IF (", "IF (1 = 1 AND "), None)
            .unwrap();
    }
    assert_eq!(states.last().unwrap(), &fingerprint(&general));
    // back to the start, then forward: every copy undo kept is the one it was
    for want in states.iter().rev().skip(1) {
        assert!(session.undo());
        assert_eq!(want, &fingerprint(&session));
    }
    for want in states.iter().skip(1) {
        assert!(session.redo());
        assert_eq!(want, &fingerprint(&session));
    }
}
