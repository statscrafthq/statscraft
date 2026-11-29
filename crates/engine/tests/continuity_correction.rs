//! Continuity corrections never push a statistic past zero: when the observed counts equal the
//! counts a null hypothesis expects, the corrected statistic is 0 and the significance 1, not a
//! small positive statistic with a significance below 1. The expected values are worked by hand
//! in each test (the counts are chosen so that the gap is exactly 0, where the exact binomial
//! test also gives 1).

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

/// The last number in the first row of the first table called `title` that has `label` in a
/// text cell.
fn stat(tables: &[Table], title: &str, label: &str) -> f64 {
    let table = tables
        .iter()
        .find(|t| t.title == title)
        .unwrap_or_else(|| panic!("no table {title}"));
    let row = table
        .rows
        .iter()
        .find(|r| r.iter().any(|c| matches!(c, Cell::Text(s) if s == label)))
        .unwrap_or_else(|| panic!("no row {label} in {title}"));
    row.iter()
        .rev()
        .find_map(|c| match c {
            Cell::Number(n) => Some(*n),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no number in row {label}"))
}

fn data(names: &str, rows: &[&str]) -> String {
    format!(
        "DATA LIST FREE /{names}.\nBEGIN DATA\n{}\nEND DATA.\n",
        rows.join("\n")
    )
}

/// 30 pairs, 15 with b above a and 15 with b below it, by 1 to 3 (a runs from 20 to 24).
fn pairs() -> String {
    let rows: Vec<String> = (0..30)
        .map(|i| {
            let a = 20 + i % 5;
            let step = 1 + i % 3;
            format!("{a} {}", if i < 15 { a + step } else { a - step })
        })
        .collect();
    data("a b", &rows.iter().map(String::as_str).collect::<Vec<_>>())
}

// 15 positive and 15 negative differences: the gap between the larger count and half of 30 is
// 0, so the corrected z is 0 and the two-sided significance is 1 (the exact test gives 1 too).
#[test]
fn a_sign_test_split_evenly_has_significance_one() {
    let t = run(&format!("{}NPAR TESTS /SIGN=a WITH b (PAIRED).", pairs()));
    assert_eq!(stat(&t, "Sign Test", "Z"), 0.0);
    assert_eq!(stat(&t, "Sign Test", "Asymp. Sig. (2-tailed)"), 1.0);
    let t = run(&format!("{}NPTESTS /RELATED TEST(a b) SIGN.", pairs()));
    assert_eq!(
        stat(
            &t,
            "Related-Samples Sign Test",
            "Standardized Test Statistic"
        ),
        0.0
    );
    assert_eq!(
        stat(
            &t,
            "Related-Samples Sign Test",
            "Asymptotic Sig. (2-sided test)"
        ),
        1.0
    );
}

// 15 changes each way: |15 - 15| - 1 is below 0, so the statistic is 0 and the significance 1.
#[test]
fn a_mcnemar_test_split_evenly_has_significance_one() {
    let mut rows = vec!["1 0"; 15];
    rows.extend(vec!["0 1"; 15]);
    let source = data("c1 c2", &rows);
    let t = run(&format!("{source}NPAR TESTS /MCNEMAR=c1 WITH c2 (PAIRED)."));
    assert_eq!(stat(&t, "McNemar Test", "Chi-Square"), 0.0);
    assert_eq!(stat(&t, "McNemar Test", "Asymp. Sig."), 1.0);
    let t = run(&format!("{source}NPTESTS /RELATED TEST(c1 c2) MCNEMAR."));
    assert_eq!(
        stat(&t, "Related-Samples McNemar Change Test", "Test Statistic"),
        0.0
    );
    assert_eq!(
        stat(&t, "Related-Samples McNemar Change Test", "Asymptotic Sig."),
        1.0
    );
}

// 32 cases, the median 16.5 has 8 of each group above it and 8 below: the table equals its
// expected counts, chi-square 0 and significance 1.
#[test]
fn a_two_sample_median_test_split_evenly_has_significance_one() {
    let rows: Vec<String> = (1..=32).map(|i| format!("{} {i}", 2 - i % 2)).collect();
    let source = data("g x", &rows.iter().map(String::as_str).collect::<Vec<_>>());
    let t = run(&format!("{source}NPAR TESTS /MEDIAN=x BY g(1,2)."));
    assert_eq!(stat(&t, "Median Test", "Chi-Square"), 0.0);
    assert_eq!(stat(&t, "Median Test", "Asymp. Sig."), 1.0);
}

// One layer [[2, 2], [2, 2]] is exact independence: observed 2 in the top left against 4 * 4 / 8
// = 2 expected, so the Mantel-Haenszel statistic is 0 and its significance 1.
#[test]
fn mantel_haenszel_on_exact_independence_is_zero() {
    let source = data(
        "r c",
        &["1 1", "1 1", "1 2", "1 2", "2 1", "2 1", "2 2", "2 2"],
    );
    let t = run(&format!("{source}CROSSTABS r BY c /STATISTICS=CMH."));
    let title = "Tests of Conditional Independence: r by c";
    let table = t.iter().find(|t| t.title == title).expect("table");
    let row = table
        .rows
        .iter()
        .find(|r| matches!(&r[0], Cell::Text(s) if s == "Mantel-Haenszel"))
        .expect("row");
    assert!(matches!(row[1], Cell::Number(x) if x == 0.0), "{row:?}");
    assert!(matches!(row[3], Cell::Number(x) if x == 1.0), "{row:?}");
}
