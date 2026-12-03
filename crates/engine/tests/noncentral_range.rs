//! The edges of the noncentral t and of t at an infinite value. By hand: the three cases 100,
//! 100.001 and 100.002 have a mean of 100.001 and a standard deviation of 0.001, so Cohen's d is
//! 100001 and t = 100.001 / (0.001 / sqrt(3)) = 173,207 on 2 df; the limits of d come from a
//! noncentral t at a noncentrality beyond what its sum can hold, so they are empty, not numbers
//! from a sum that stopped with a third of the mass. A perfect correlation has t = infinity and
//! a significance of 0.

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

fn numbers(cells: &[Cell]) -> Vec<f64> {
    cells
        .iter()
        .filter_map(|c| match c {
            Cell::Number(n) => Some(*n),
            _ => None,
        })
        .collect()
}

#[test]
fn the_limits_of_d_beyond_the_noncentral_sum_are_empty() {
    let t = run(
        "DATA LIST FREE /x.\nBEGIN DATA\n100.0 100.001 100.002\nEND DATA.\nT-TEST /TESTVAL=0 /VARIABLES=x.",
    );
    let table = t
        .iter()
        .find(|t| t.title == "One-Sample Effect Sizes")
        .expect("effect sizes");
    let cohen = table
        .rows
        .iter()
        .find(|r| {
            r.iter()
                .any(|c| matches!(c, Cell::Text(s) if s == "Cohen's d"))
        })
        .expect("Cohen's d");
    let n = numbers(cohen);
    // standardizer and point estimate only
    assert_eq!(n.len(), 2, "{cohen:?}");
    assert!((n[1] / 100_001.0 - 1.0).abs() < 1e-6, "{n:?}");
}

#[test]
fn a_perfect_correlation_of_a_huge_total_weight_has_significance_zero() {
    let rows: String = (1..=5)
        .map(|i| format!("{i} {} 4E6\n", 2 * i + 1))
        .collect();
    let t = run(&format!(
        "DATA LIST FREE /x y w.\nBEGIN DATA\n{rows}END DATA.\nWEIGHT BY w.\nCORRELATIONS /VARIABLES=x y."
    ));
    let table = t.iter().find(|t| t.title == "Correlations").expect("table");
    let sig = table
        .rows
        .iter()
        .find(|r| {
            r.iter()
                .any(|c| matches!(c, Cell::Text(s) if s == "Sig. (2-tailed)"))
        })
        .expect("Sig. row");
    // x with x is empty; x with y is 0
    assert!(
        sig.iter()
            .any(|c| matches!(c, Cell::Number(p) if *p == 0.0)),
        "{sig:?}"
    );
}
