//! A value of -0 (RND or TRUNC of a small negative number, or -x for x = 0) is the same value
//! as 0: it compares equal and prints the same, so every command that groups cases by a value
//! must put the two together. Each test runs a command on a variable holding both zeros and
//! checks it against the oracle or against the same data with +0 only.

use crate::common::run_on;
use statscraft_engine::{Cell, Table};

/// Twelve cases: x = RND(s) is -0 four times and 0 four times, then 1 and 2; xp = x + 0 holds
/// only +0. y has three categories. R: lab/oracles/w5a-pattern1/lof.R.
const SUBPOPULATIONS: &str = "DATA LIST FREE /s y.
BEGIN DATA
-0.3 1 0.2 2 -0.4 1 0.1 3 1.2 2 1.3 3 2.1 3 2.2 2 -0.2 2 0.3 1 1.4 1 2.4 3
END DATA.
COMPUTE x = RND(s).
COMPUTE xp = x + 0.
";

/// The numbers of the table `title`, the `nth` of that title, row by row.
fn numbers(tables: &[Table], title: &str, nth: usize) -> Vec<Vec<Option<f64>>> {
    tables
        .iter()
        .filter(|t| t.title == title)
        .nth(nth)
        .unwrap_or_else(|| panic!("no table {title} number {nth}"))
        .rows
        .iter()
        .map(|r| {
            r.iter()
                .map(|c| match c {
                    Cell::Number(n) => Some(*n),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

/// The two runs give the same numbers to 1e-10, and the df column (2) holds `df` in each row.
fn same_fit(tables: &[Table], title: &str, df: f64) {
    let (a, b) = (numbers(tables, title, 0), numbers(tables, title, 1));
    assert_eq!(a.len(), b.len(), "{title}");
    for (ra, rb) in a.iter().zip(&b) {
        assert_eq!(ra[2], Some(df), "{title}: {a:?}");
        for (x, y) in ra.iter().zip(rb) {
            match (x, y) {
                (Some(x), Some(y)) => {
                    assert!(
                        (x - y).abs() <= 1e-10 * y.abs().max(1.0),
                        "{title}: {a:?} {b:?}"
                    )
                }
                _ => assert_eq!(x, y, "{title}"),
            }
        }
    }
}

// PLUM: the subpopulations are the distinct covariate values, three here, so the goodness of
// fit has 3 x (3 - 1) - 3 = 3 df.
#[test]
fn plum_subpopulations() {
    let t = run_on(
        SUBPOPULATIONS,
        "PLUM y WITH x /PRINT=FIT.\nPLUM y WITH xp /PRINT=FIT.",
    );
    same_fit(&t, "Goodness-of-Fit", 3.0);
}

// NOMREG: three subpopulations, 3 x (3 - 1) - 2 x (3 - 1) = 2 df.
#[test]
fn nomreg_subpopulations() {
    let t = run_on(
        SUBPOPULATIONS,
        "NOMREG y WITH x /PRINT=FIT.\nNOMREG y WITH xp /PRINT=FIT.",
    );
    same_fit(&t, "Goodness-of-Fit", 2.0);
}

// UNIANOVA PRINT=LOF: pure error comes from the cases with the same predictor values, -0 and 0
// among them. R: anova(lm(y ~ x), lm(y ~ factor(x))).
#[test]
fn unianova_lack_of_fit() {
    let t = run_on(SUBPOPULATIONS, "UNIANOVA y WITH x /PRINT=LOF.");
    let rows = numbers(&t, "Lack of Fit Tests", 0);
    // Lack of Fit: SS, df, mean square, F, Sig.; Pure Error: SS, df
    let near = |got: Option<f64>, want: f64| {
        let got = got.expect("a number");
        assert!(
            (got - want).abs() <= 1e-9 * want.abs().max(1.0),
            "{got} vs {want}"
        );
    };
    near(rows[0][1], 0.0606060606060632);
    near(rows[0][2], 1.0);
    near(rows[0][4], 0.0909090909090949);
    near(rows[0][5], 0.769874999892132);
    near(rows[1][1], 5.99999999999999);
    near(rows[1][2], 9.0);
}
