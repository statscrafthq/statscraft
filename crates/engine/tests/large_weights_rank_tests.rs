//! Weights in the hundreds of orders of magnitude: a standard deviation that overflows is no
//! standard deviation. The Z and its significance are then empty, not 0 and 1 (an infinite
//! spread divided into anything is 0), and an interval from it has no limits, not the extremes
//! of the data. The runs variance is taken in factors, so it holds up to weights of 1E150.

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
    let table = tables
        .iter()
        .find(|t| t.title == title)
        .unwrap_or_else(|| panic!("no table {title}"));
    table
        .rows
        .iter()
        .find(|r| r.iter().any(|c| matches!(c, Cell::Text(s) if s == label)))
        .unwrap_or_else(|| panic!("no row {label} in {title}: {:?}", table.rows))
}

fn last_number(cells: &[Cell]) -> Option<f64> {
    cells.iter().rev().find_map(|c| match c {
        Cell::Number(n) => Some(*n),
        _ => None,
    })
}

const SPLIT: &str = "DATA LIST FREE /y g.\nBEGIN DATA\n1 1 2 1 3 1 4 2 5 2 6 2\nEND DATA.\n";

// Two groups of three cases at weight 3E80 each (m = 3E80 in each group), the two runs of the
// sorted values. With n1 = n2 = m: mean 2 m m / 2m + 1 = m + 1 and variance
// 2 m^2 (2 m^2 - 2 m) / (4 m^2 (2 m - 1)) = m (m - 1) / (2 m - 1), about m / 2, so
// Z = (2 - m - 1) / sqrt(m (m - 1) / (2 m - 1)) = -2.449E40. The old product 2 n1 n2 (...) was
// infinite there and gave Z = 0.
#[test]
fn wald_wolfowitz_with_huge_weights_has_the_z_of_its_factored_variance() {
    let m = 3e80_f64;
    let want = (2.0 - m - 1.0) / (m * (m - 1.0) / (2.0 * m - 1.0)).sqrt();
    let source =
        format!("{SPLIT}COMPUTE w = 1E80.\nWEIGHT BY w.\nVARIABLE LEVEL y (SCALE) /g (NOMINAL).\n");
    let t = run(&format!(
        "{source}NPTESTS /INDEPENDENT TEST(y) GROUP(g) WALD_WOLFOWITZ."
    ));
    let z = last_number(row(
        &t,
        "Independent-Samples Wald-Wolfowitz Runs Test",
        "Standardized Test Statistic",
    ))
    .expect("a z");
    assert!((z / want - 1.0).abs() < 1e-9, "{z} vs {want}");
    let t = run(&format!(
        "{SPLIT}COMPUTE w = 1E80.\nWEIGHT BY w.\nNPAR TESTS /RUNS(MEDIAN)=y."
    ));
    let z = last_number(row(&t, "Runs Test", "Z")).expect("a z");
    assert!((z / want - 1.0).abs() < 1e-9, "{z} vs {want}");
}

// At 1E110 the variance of the rank sum (n^3 / 12) is beyond 1E308: no Z, no significance.
#[test]
fn rank_sums_with_weights_beyond_the_range_have_no_z() {
    let t = run(&format!(
        "{SPLIT}COMPUTE w = 1E110.\nWEIGHT BY w.\nNPAR TESTS /M-W=y BY g(1,2)."
    ));
    // the statistics table has no row for a Z that does not exist (U and W stay)
    let table = t
        .iter()
        .find(|t| t.title == "Mann-Whitney Test")
        .expect("table");
    let labels: Vec<&str> = table
        .rows
        .iter()
        .filter_map(|r| match &r[0] {
            Cell::Text(s) => Some(s.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(labels, ["Mann-Whitney U", "Wilcoxon W"], "{:?}", table.rows);
}

// The Hodges-Lehmann interval picks its limits by the same spread: without it there are none.
#[test]
fn hodges_lehmann_limits_with_weights_beyond_the_range_are_empty() {
    let (commands, errors) = parse(
        "DATA LIST FREE /a b.\nBEGIN DATA\n1 2 2 4 3 3 4 7 5 6 6 9\nEND DATA.\n\
         COMPUTE w = 1E110.\nWEIGHT BY w.\nVARIABLE LEVEL a b (SCALE).\nNPTESTS /RELATED TEST(a b) HODGES_LEHMAN.",
    );
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut t = Vec::new();
    for command in &commands {
        t.extend(engine.execute(&command.command).expect("runs"));
    }
    let summary = t
        .iter()
        .find(|t| t.title == "Confidence Interval Summary")
        .unwrap_or_else(|| {
            panic!(
                "no interval table: {:?} {:?}",
                t.iter().map(|t| &t.title).collect::<Vec<_>>(),
                engine.warnings()
            )
        });
    let numbers = summary.rows[0]
        .iter()
        .filter(|c| matches!(c, Cell::Number(_)))
        .count();
    // the estimate stays; neither limit is shown
    assert_eq!(numbers, 1, "{:?}", summary.rows[0]);
}
