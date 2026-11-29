//! The Moses test needs at least 2 control cases left after the trimming: with one the span of
//! the control ranks is always 1 and the exact formula has no meaning. The significance is left
//! empty there, not written as 0.000 (which would reject the null hypothesis).

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

fn run(syntax: &str) -> Vec<Table> {
    let (commands, errors) = parse(syntax);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables.extend(engine.execute(&command.command).expect("runs"));
    }
    tables
}

fn table<'t>(tables: &'t [Table], title: &str) -> &'t Table {
    tables
        .iter()
        .find(|t| t.title == title)
        .unwrap_or_else(|| panic!("no table {title}"))
}

// Control cases 1, 2, 3 and experimental 4, 5, 6 (ranks are the values). The observed span is
// 3. With 6 positions the three controls can sit in C(6, 3) = 20 ways, 4 of them adjacent, so
// P(span <= 3) = 4 / 20 = 0.2. The default trimming of 1 from each end leaves one control
// case: no trimmed significance.
#[test]
fn npar_tests_moses_leaves_the_trimmed_significance_empty_with_one_control_case_left() {
    let t = run(
        "DATA LIST FREE /y g.\nBEGIN DATA\n1 1\n2 1\n3 1\n4 2\n5 2\n6 2\nEND DATA.\n\
         NPAR TESTS /MOSES=y BY g(1,2).",
    );
    let moses = table(&t, "Moses Test");
    let value = |row: usize| moses.rows[row].last().expect("cell");
    assert!(
        matches!(value(0), Cell::Number(s) if *s == 3.0),
        "{:?}",
        value(0)
    );
    assert!(
        matches!(value(1), Cell::Number(p) if (p - 0.2).abs() < 1e-12),
        "{:?}",
        value(1)
    );
    // the span of the one control case left is 1; its significance has no meaning
    assert!(
        matches!(value(2), Cell::Number(s) if *s == 1.0),
        "{:?}",
        value(2)
    );
    assert!(matches!(value(3), Cell::Empty), "{:?}", value(3));
}

// One control case among 6: no probability, and so no decision in the summary.
#[test]
fn nptests_moses_with_one_control_case_makes_no_decision() {
    let t = run(
        "DATA LIST FREE /y g.\nBEGIN DATA\n1 1\n2 2\n3 2\n4 2\n5 2\n6 2\nEND DATA.\n\
         VARIABLE LEVEL y (SCALE) /g (NOMINAL).\n\
         NPTESTS /INDEPENDENT TEST(y) GROUP(g) MOSES.",
    );
    let summary = table(&t, "Hypothesis Test Summary");
    let row = summary
        .rows
        .iter()
        .find(|r| matches!(&r[1], Cell::Text(s) if s.contains("Moses")))
        .unwrap_or_else(|| panic!("no Moses row in {:?}", summary.rows));
    assert!(matches!(row[2], Cell::Empty), "{row:?}");
    assert!(matches!(&row[4], Cell::Text(s) if s.is_empty()), "{row:?}");
}
