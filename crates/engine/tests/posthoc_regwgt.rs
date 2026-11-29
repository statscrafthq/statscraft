//! POSTHOC under REGWGT works on the weighted means: a group's mean is sum(w y) / sum(w) and
//! its size is sum(w), with w the product of the frequency and the regression weight.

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

// Group 1: (y 0, w 1) and (y 10, w 9): mean (0 + 90) / 10 = 9, size 10.
// Group 2: (y 20, w 2) and (y 26, w 3): mean (40 + 78) / 5 = 23.6, size 5.
// Weighted error sum of squares: 1 * 81 + 9 * 1 + 2 * 3.6^2 + 3 * 2.4^2 = 90 + 43.2 = 133.2 on
// 4 - 2 = 2 degrees of freedom, a mean square of 66.6. The LSD comparison of 1 with 2 has the
// difference 9 - 23.6 = -14.6 and the standard error sqrt(66.6 * (1/10 + 1/5)) = sqrt(19.98).
#[test]
fn posthoc_uses_the_regression_weights() {
    let t = run(
        "DATA LIST FREE /y a w.\nBEGIN DATA\n0 1 1\n10 1 9\n20 2 2\n26 2 3\nEND DATA.\n\
         UNIANOVA y BY a /REGWGT=w /POSTHOC=a(LSD).",
    );
    let table = t
        .iter()
        .find(|t| t.title.starts_with("Multiple Comparisons"))
        .expect("Multiple Comparisons");
    let numbers: Vec<f64> = table.rows[0]
        .iter()
        .filter_map(|c| match c {
            Cell::Number(n) => Some(*n),
            _ => None,
        })
        .collect();
    let want_se = 19.98_f64.sqrt();
    assert!(
        numbers.iter().any(|n| (n + 14.6).abs() < 1e-9),
        "{numbers:?}"
    );
    assert!(
        numbers.iter().any(|n| (n - want_se).abs() < 1e-9),
        "{numbers:?}"
    );
}
