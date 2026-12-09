//! DO REPEAT, LOOP with BREAK and VECTOR. `reference_data.rs` compares the same commands with
//! the reference program on whole files.

use statscraft_data::{Dataset, Values};
use statscraft_engine::cell_text;
use statscraft_engine::session::{RunResult, Session};

fn run(session: &mut Session, source: &str) -> RunResult {
    session
        .run(source, None)
        .unwrap_or_else(|errors| panic!("{errors:?}"))
}

fn error(session: &mut Session, source: &str) -> String {
    session.run(source, None).unwrap_err()[0].text()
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

fn session(data: &str) -> Session {
    let mut session = Session::default();
    run(
        &mut session,
        &format!("DATA LIST LIST /x y z.\nBEGIN DATA\n{data}\nEND DATA."),
    );
    session
}

#[test]
fn the_index_holds_the_counter_unless_break_or_end_loop_if_ends_the_loop() {
    // one case; each loop sets its index inside the loop
    let mut session = session("1 1 1");
    run(
        &mut session,
        "LOOP a = 2 TO 6 BY 2.\nCOMPUTE a = 1.\nEND LOOP.\n\
         NUMERIC #b.\nLOOP b = 1 TO 4.\nCOMPUTE #b = #b + 1.\nCOMPUTE b = 9.\nEND LOOP IF #b = 2.\n\
         NUMERIC #c.\nLOOP c = 1 TO 2 IF #c < 5.\nCOMPUTE #c = #c + 1.\nCOMPUTE c = 7.\nEND LOOP.\n\
         NUMERIC #d.\nLOOP d = 1 TO 5.\nCOMPUTE #d = #d + 1.\nCOMPUTE d = 6.\n\
         DO IF #d = 2.\nBREAK.\nEND IF.\nEND LOOP.\n\
         LOOP e = 5 TO 2.\nCOMPUTE e = 0.\nEND LOOP.",
    );
    let data = session.dataset().unwrap();
    let values: Vec<String> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|n| show(data, n))
        .collect();
    assert_eq!(values, ["8", "9", "3", "6", "5"]);
}

#[test]
fn loop_bounds_conditions_and_limits_per_case() {
    let mut session = session("1 5 2\n3 0 1\n4 . 2\n7 3 -1");
    let result = run(
        &mut session,
        "COMPUTE f = 1.\nLOOP #i = 1 TO y.\nCOMPUTE f = f * #i.\nEND LOOP.\n\
         COMPUTE g = 0.\nLOOP #i = 1 TO 10 BY z IF g < 4.\nCOMPUTE g = g + #i.\nEND LOOP.\n\
         COMPUTE h = 0.\nLOOP.\nCOMPUTE h = h + 1.\nDO IF h >= x.\nBREAK.\nEND IF.\n\
         COMPUTE h = h + 0.5.\nEND LOOP.\n\
         COMPUTE w = 0.\nLOOP.\nCOMPUTE w = w + 1.\nEND LOOP IF w >= 50.\n\
         LOOP #i = 1 TO 2 BY 0.\nEND LOOP.",
    );
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "f"), "120 1 1 6");
    assert_eq!(show(data, "g"), "4 6 4 0");
    assert_eq!(show(data, "h"), "1 4 4 7");
    // a loop without an index stops after 40 iterations
    assert_eq!(show(data, "w"), "40 40 40 40");
    let warnings = &result.commands.last().unwrap().warnings;
    assert_eq!(warnings, &["a LOOP step of 0 runs no iteration"]);
    // SET MXLOOPS changes the limit
    run(
        &mut session,
        "SET MXLOOPS=60.\nCOMPUTE w = 0.\nLOOP.\nCOMPUTE w = w + 1.\nEND LOOP IF w >= 50.",
    );
    assert_eq!(show(session.dataset().unwrap(), "w"), "50 50 50 50");
    assert!(error(&mut session, "SET MXLOOPS=0.").contains("whole number from 1"));
}

#[test]
fn a_loop_that_carries_scratch_values_runs_case_by_case() {
    let mut session = session("1 2 3\n4 5 6");
    run(
        &mut session,
        "LOOP #i = 1 TO 3.\nCOMPUTE #total = #total + #i.\nEND LOOP.\nCOMPUTE t = #total.",
    );
    assert_eq!(show(session.dataset().unwrap(), "t"), "6 12");
}

#[test]
fn loop_errors() {
    let mut session = session("1 2 3");
    assert_eq!(
        error(&mut session, "END LOOP."),
        "line 1: END LOOP without LOOP"
    );
    assert_eq!(
        error(&mut session, "LOOP #i = 1 TO 2.\nCOMPUTE x = 1."),
        "line 2: LOOP without END LOOP: close the loop with END LOOP in the same run"
    );
    assert_eq!(
        error(&mut session, "BREAK."),
        "line 1: BREAK is only allowed inside LOOP"
    );
    let message = error(&mut session, "LOOP #i = 1 TO 2.\nFREQUENCIES x.\nEND LOOP.");
    assert!(
        message.contains("cannot be used inside DO IF or LOOP"),
        "{message}"
    );
}

#[test]
fn vectors_read_and_assign_elements() {
    let mut session = session("1 2 3\n4 5 6\n7 8 .");
    let result = run(
        &mut session,
        "VECTOR v = x TO z / n (3, F4.1).\nLOOP #i = 1 TO 3.\nCOMPUTE n(#i) = v(#i) * 10.\n\
         END LOOP.\nCOMPUTE last = v(3).\nCOMPUTE bad = v(x).\nIF (y > 4) n(x) = 0.",
    );
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "n1"), "10 40 70");
    assert_eq!(show(data, "n2"), "20 50 80");
    assert_eq!(show(data, "n3"), "30 60 .");
    assert_eq!(data.variable("n1").unwrap().format(), "F4.1");
    assert_eq!(show(data, "last"), "3 6 .");
    // an index outside the vector reads missing and assigns nothing, with a warning either way
    assert_eq!(show(data, "bad"), "1 . .");
    let read = "an index of v is missing or outside 1 to 3; those cases read system-missing";
    assert!(
        result.commands.iter().any(|c| c.warnings == [read]),
        "{:?}",
        result
            .commands
            .iter()
            .map(|c| &c.warnings)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        result.commands.last().unwrap().warnings,
        ["an index of n is missing or outside 1 to 3; those cases are not assigned"]
    );
    // a vector ends with the data pass
    run(&mut session, "EXECUTE.");
    let message = error(&mut session, "COMPUTE w = v(1).");
    assert!(message.contains("unknown function V"), "{message}");
}

#[test]
fn a_vector_element_follows_the_index_of_each_case() {
    let mut session = session("1 2 3\n4 5 6\n7 8 9\n1 -9 3");
    run(
        &mut session,
        "MISSING VALUES y (-9).\nVECTOR v = x TO z.\nCOMPUTE k = x.\nIF (x > 3) k = 2.\n\
         COMPUTE pick = v(k).\nCOMPUTE past = v(4).\nIF (z = 3) k = 2.\nCOMPUTE again = v(k).",
    );
    let data = session.dataset().unwrap();
    // case 1 reads v(1), cases 2 and 3 v(2), case 4 v(1); an index past the vector reads
    // missing, and so does an element that is user-missing
    assert_eq!(show(data, "pick"), "1 5 8 1");
    assert_eq!(show(data, "past"), ". . . .");
    assert_eq!(show(data, "again"), "2 5 8 .");
    // a string vector reads the element each case names
    run(
        &mut session,
        "STRING a b r (A4).\nCOMPUTE a = 'ab'.\nCOMPUTE b = 'cdef'.\nVECTOR t = a TO b.\n\
         COMPUTE r = t(1 + (x > 3)).",
    );
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "r"), "ab|cdef|cdef|ab");
}

#[test]
fn vector_errors() {
    let mut session = session("1 2 3");
    run(&mut session, "STRING s (A3).");
    let message = error(&mut session, "VECTOR m = z TO s.");
    assert!(
        message.contains("numeric, or string with one width"),
        "{message}"
    );
    let message = error(&mut session, "COMPUTE nothing(1) = 2.");
    assert!(message.contains("nothing is not a vector"), "{message}");
}

#[test]
fn do_repeat_steps_through_its_lists_together() {
    let mut session = session("1 2 3\n4 5 6");
    let result = run(
        &mut session,
        "DO REPEAT v = x TO z / r = r1 TO r3 / k = 10 20 30.\nCOMPUTE r = v + k.\nEND REPEAT PRINT.\n\
         DO REPEAT s = s1 s2 / t = 'a' \"it's\".\nSTRING s (A4).\nCOMPUTE s = t.\nEND REPEAT.",
    );
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "r1"), "11 14");
    assert_eq!(show(data, "r3"), "33 36");
    assert_eq!(show(data, "s2"), "it's|it's");
    let table = &result.commands[0].tables[0];
    assert_eq!(table.title, "Commands generated by DO REPEAT");
    let rows: Vec<String> = (0..table.rows.len())
        .map(|r| cell_text(table, r, 0))
        .collect();
    assert_eq!(
        rows,
        [
            "COMPUTE r1 = x + 10",
            "COMPUTE r2 = y + 20",
            "COMPUTE r3 = z + 30"
        ]
    );
    // the DO REPEAT spans the lines up to its END REPEAT
    assert_eq!(
        (result.commands[0].first_line, result.commands[0].last_line),
        (1, 3)
    );
}

#[test]
fn do_repeat_errors() {
    let mut session = session("1 2 3");
    assert_eq!(
        error(
            &mut session,
            "DO REPEAT a = x y / b = 1 TO 3.\nCOMPUTE a = b.\nEND REPEAT."
        ),
        "line 1: DO REPEAT: the replacement lists of DO REPEAT differ in length: a has 2 items, b has 3"
    );
    assert_eq!(
        error(
            &mut session,
            "DO REPEAT a = x new1.\nCOMPUTE a = 1.\nEND REPEAT."
        ),
        "line 1: DO REPEAT: the list of a mixes existing and new variables; give one kind"
    );
    let message = error(
        &mut session,
        "DO REPEAT a = x y.\nCOMPUTE a = .\nEND REPEAT.",
    );
    assert!(message.starts_with("line 2, column 13: "), "{message}");
    let message = error(&mut session, "DO REPEAT a = x y.\nCOMPUTE a = 1.");
    assert_eq!(
        message,
        "line 1, column 1: DO REPEAT without END REPEAT; hint: end the commands to repeat with END REPEAT"
    );
    let message = error(&mut session, "END REPEAT.");
    assert!(
        message.contains("END REPEAT without DO REPEAT"),
        "{message}"
    );
}

#[test]
fn leave_takes_a_to_list_of_variables_the_waiting_commands_create() {
    let mut session = session("1 2 3\n4 5 6");
    run(
        &mut session,
        "COMPUTE a1 = a1 + x.\nCOMPUTE a2 = a2 + y.\nCOMPUTE a3 = a3 + z.\nLEAVE a1 TO a3.",
    );
    let data = session.dataset().unwrap();
    // the running totals of each column, in the order the variables were made
    assert_eq!(show(data, "a1"), "1 5");
    assert_eq!(show(data, "a2"), "2 7");
    assert_eq!(show(data, "a3"), "3 9");
    let mut session = self::session("1 2 3");
    let message = error(
        &mut session,
        "COMPUTE b1 = b1 + x.\nCOMPUTE b2 = b2 + y.\nLEAVE b2 TO b1.",
    );
    assert!(
        message.contains("must be made before the second"),
        "{message}"
    );
    // the list ends where a3 is made, although a4 is made after it
    let mut session = self::session("1 2 3");
    run(
        &mut session,
        "COMPUTE a1 = a1 + x.\nCOMPUTE a2 = a2 + y.\nCOMPUTE a3 = a3 + z.\nCOMPUTE a4 = a4 + 1.\n\
         LEAVE a2 TO a3.",
    );
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "a3"), "3");
    // a range from a variable of the data to a made one runs over the data's order, and LEAVE
    // refuses what existed
    let mut session = self::session("1 2 3");
    let message = error(&mut session, "COMPUTE n1 = n1 + x.\nLEAVE y TO n1.");
    // (y is a variable of the data, which LEAVE does not take)
    assert!(message.contains("existed before"), "{message}");
    // the unknown end is the one named
    let mut session = self::session("1 2 3");
    let message = error(&mut session, "COMPUTE n1 = n1 + x.\nLEAVE n1 TO tyop.");
    assert!(
        message.contains("so tyop must be made by them too"),
        "{message}"
    );
    // variables made inside DO IF and LOOP, with the names in another case
    let mut session = self::session("1 2 3\n-1 5 6");
    run(
        &mut session,
        "DO IF x > 0.\nCOMPUTE t1 = t1 + x.\nCOMPUTE t2 = t2 + y.\nEND IF.\n\
         LOOP #i = 1 TO 2.\nCOMPUTE u1 = u1 + 1.\nCOMPUTE u2 = u2 + #i.\nEND LOOP.\n\
         LEAVE T1 TO t2.\nLEAVE u1 TO U2.",
    );
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "t2"), "2 2");
    assert_eq!(show(data, "u1"), "2 4");
    assert_eq!(show(data, "u2"), "3 6");
    // a scratch variable made between the ends is not in the list, and a name twice is one
    let mut session = self::session("1 2 3");
    run(
        &mut session,
        "COMPUTE a1 = a1 + x.\nCOMPUTE #t = 1.\nCOMPUTE a2 = a2 + y.\nCOMPUTE a3 = a3 + z.\n\
         LEAVE a1 TO a2 a2 TO a3 a1.",
    );
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "a3"), "3");
    // variables made by DO REPEAT
    let mut session = self::session("1 2 3\n4 5 6");
    run(
        &mut session,
        "DO REPEAT r = r1 TO r3 / v = x y z.\nCOMPUTE r = r + v.\nEND REPEAT.\nLEAVE r1 TO r3.",
    );
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "r1"), "1 5");
    assert_eq!(show(data, "r3"), "3 9");
    // the same with the names one by one: the commands the structure made ran once
    let mut session = self::session("1 2 3\n4 5 6");
    run(
        &mut session,
        "DO REPEAT r = r1 TO r3 / v = x y z.\nCOMPUTE r = r + v.\nEND REPEAT.\nLEAVE r1 r2 r3.",
    );
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "r2"), "2 7");
    // RECODE into a TO list of new variables
    let mut session = self::session("1 2 3\n4 5 6");
    run(
        &mut session,
        "DO IF x > 0.\nRECODE x y z (1 THRU 3 = 1) (ELSE = 2) INTO n1 TO n3.\nEND IF.\n\
         COMPUTE m1 = m1 + n1.\nLEAVE n1 TO n3.\nLEAVE m1.",
    );
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "n3"), "1 2");
    assert_eq!(show(data, "m1"), "1 3");
    // a data pass inside DO REPEAT: the commands of the structure still run once under LEAVE
    let mut session = self::session("1 2 3\n4 5 6");
    run(
        &mut session,
        "DO REPEAT r = r1 TO r2 / v = x y.\nCOMPUTE r = r + v.\nEND REPEAT.\nLEAVE r1 r2.",
    );
    assert_eq!(show(session.dataset().unwrap(), "r1"), "1 5");
    // LEAVE inside an input program, with variables declared there
    let mut session = self::session("1 2 3");
    run(
        &mut session,
        "NEW FILE.\nINPUT PROGRAM.\nNUMERIC t1 t2.\nLEAVE t1 TO t2.\nLOOP #i = 1 TO 3.\n\
         COMPUTE t1 = t1 + #i.\nCOMPUTE t2 = t2 + 1.\nEND CASE.\nEND LOOP.\nEND FILE.\n\
         END INPUT PROGRAM.\nEXECUTE.",
    );
    let data = session.dataset().unwrap();
    assert_eq!(show(data, "t1"), "1 3 6");
    assert_eq!(show(data, "t2"), "1 2 3");
}

#[test]
fn do_repeat_inside_do_repeat_runs_to_a_depth_that_costs_little() {
    let nest = |n: usize| {
        format!(
            "{}COMPUTE q = x.\n{}",
            "DO REPEAT a = x.\n".repeat(n),
            "END REPEAT.\n".repeat(n)
        )
    };
    let mut session = session("1 2 3\n4 5 6");
    run(&mut session, &nest(3));
    assert_eq!(show(session.dataset().unwrap(), "q"), "1 4");
    let message = error(&mut session, &nest(21));
    assert!(
        message.contains("DO REPEAT is nested more than 20 levels deep"),
        "{message}"
    );
    // a refused structure changes nothing, and the next one runs
    run(
        &mut session,
        &nest(20).replace("COMPUTE q = x.", "COMPUTE r = y."),
    );
    assert_eq!(show(session.dataset().unwrap(), "r"), "2 5");
}

#[test]
fn do_if_inside_do_if_stops_at_a_hundred_levels() {
    let nest = |n: usize| {
        format!(
            "{}COMPUTE q = 1.\n{}",
            "DO IF (x > 0).\n".repeat(n),
            "END IF.\n".repeat(n)
        )
    };
    let mut session = session("1 2 3\n4 5 6");
    run(&mut session, &nest(100));
    assert_eq!(show(session.dataset().unwrap(), "q"), "1 1");
    let message = error(&mut session, &nest(101));
    assert!(
        message.contains("DO IF is nested more than 100 levels deep"),
        "{message}"
    );
}
