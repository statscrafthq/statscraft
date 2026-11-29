//! Hedges' correction J(k) is defined for k > 1 degrees of freedom. A sample with k = 1 has a
//! Cohen's d but no corrected value: the Hedges row is left empty, not written as 0, 0, 0.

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

fn row<'t>(tables: &'t [Table], title: &str, label: &str) -> &'t [Cell] {
    let table = tables.iter().find(|t| t.title == title).expect("table");
    table
        .rows
        .iter()
        .find(|r| r.iter().any(|c| matches!(c, Cell::Text(s) if s == label)))
        .unwrap_or_else(|| panic!("no row {label}"))
}

fn numbers(cells: &[Cell]) -> Vec<f64> {
    cells
        .iter()
        .filter_map(|c| match c {
            Cell::Number(n) => Some(*n),
            _ => None,
        })
        .collect()
}

// Two cases, 10 and 12: mean 11, sd sqrt(2), so d = 11 / sqrt(2) = 7.7782 with 1 degree of
// freedom, where Hedges' J does not exist.
#[test]
fn one_sample_with_one_degree_of_freedom_has_no_hedges_value() {
    let t =
        run("DATA LIST FREE /x.\nBEGIN DATA\n10 12\nEND DATA.\nT-TEST /TESTVAL=0 /VARIABLES=x.");
    let title = "One-Sample Effect Sizes";
    let d = numbers(row(&t, title, "Cohen's d"));
    assert!((d[0] - 2.0_f64.sqrt()).abs() < 1e-12, "{d:?}");
    assert!((d[1] - 11.0 / 2.0_f64.sqrt()).abs() < 1e-12, "{d:?}");
    assert!(numbers(row(&t, title, "Hedges' correction")).is_empty());
}

// Two cases in one group and one in the other: 3 - 2 = 1 degree of freedom.
#[test]
fn independent_groups_with_one_degree_of_freedom_have_no_hedges_value() {
    let t = run(
        "DATA LIST FREE /y g.\nBEGIN DATA\n10 1\n12 1\n20 2\nEND DATA.\nT-TEST GROUPS=g(1 2) /VARIABLES=y.",
    );
    let title = "Independent Samples Effect Sizes";
    assert!(!numbers(row(&t, title, "Cohen's d")).is_empty());
    assert!(numbers(row(&t, title, "Hedges' correction")).is_empty());
}
