//! The Newton-Raphson fit shared by GENLOG and LOGLINEAR: when it stops, which cells it fits as
//! 0, and which covariate columns it keeps. Invented tables; the expected numbers are from R
//! (glm with a Poisson family run to 1e-14, and loglin), scripts and output in
//! lab/oracles/w3b-loglinear-audit/.

use crate::common::{find, label, num, run_on};
use statscraft_engine::Table;

/// A 3 x 3 table of counts with a cell covariate x = a * b; WEIGHT is set by each test.
const TABLE: &str = "DATA LIST FREE / a b cnt.
BEGIN DATA
1 1 12
1 2 30
1 3 5
2 1 25
2 2 9
2 3 40
3 1 7
3 2 18
3 3 22
END DATA.
COMPUTE x = a*b.
COMPUTE small = cnt / 100000.
";

/// The numbers of the first row that has a cell labelled `name`, after the row headers.
fn row(table: &Table, name: &str) -> Vec<f64> {
    let cells = table
        .rows
        .iter()
        .find(|r| r.iter().any(|c| label(c) == name))
        .unwrap_or_else(|| panic!("no row {name} in {}", table.title));
    cells[table.row_headers..].iter().map(num).collect()
}

/// The LOGLINEAR estimate row of parameter number `k` (coefficient, SE, z, bounds).
fn parameter(table: &Table, k: f64) -> Vec<f64> {
    let cells = table
        .rows
        .iter()
        .find(|r| matches!(r[1], statscraft_engine::Cell::Number(v) if v == k))
        .unwrap_or_else(|| panic!("no parameter {k}"));
    cells[2..].iter().map(num).collect()
}

fn close(actual: f64, expected: f64, relative: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= relative * expected.abs(),
        "{what}: {actual} is not {expected}"
    );
}

#[test]
fn fractional_counts_are_fitted_to_the_same_estimates_as_whole_ones() {
    // R glm(y ~ A + B + x, poisson) with y = cnt and with y = cnt / 1E5: x 0.377731841155, the
    // deviation-coded A1 0.6417233432 at both scales; SE of x 0.1357660081 and 42.93298143 (the
    // standard error grows with the square root of 1E5); LR 38.0246232194 and 0.000380246232194.
    // Before the fix the fit at 1E-5 stopped after a few steps: x was 0.15 in GENLOG and 0.063
    // in LOGLINEAR, whose likelihood ratio came out negative.
    for (weight, se_x, lr) in [
        ("cnt", 0.1357660081, 38.0246232194),
        ("small", 42.93298143, 0.000380246232194),
    ] {
        let tables = run_on(
            TABLE,
            &format!(
                "WEIGHT BY {weight}.
GENLOG a b WITH x /PRINT=ESTIM /DESIGN=a b x."
            ),
        );
        let x = row(find(&tables, "Parameter Estimates"), "x");
        close(x[0], 0.377731841155, 1e-5, "GENLOG estimate of x");
        close(x[1], se_x, 1e-5, "GENLOG SE of x");
        let fit = row(find(&tables, "Goodness-of-Fit Tests"), "Likelihood Ratio");
        close(fit[0], lr, 1e-5, "GENLOG likelihood ratio");

        let tables = run_on(
            TABLE,
            &format!(
                "WEIGHT BY {weight}.
LOGLINEAR a(1,3) b(1,3) WITH x /PRINT=ESTIM /DESIGN=a b x."
            ),
        );
        let t = find(&tables, "Parameter Estimates");
        close(parameter(t, 1.0)[0], 0.6417233432, 1e-5, "LOGLINEAR a(1)");
        close(parameter(t, 5.0)[0], 0.377731841155, 1e-5, "LOGLINEAR x");
        close(parameter(t, 5.0)[1], se_x, 1e-5, "LOGLINEAR SE of x");
        let fit = row(find(&tables, "Goodness-of-Fit Tests"), "Likelihood Ratio");
        close(fit[0], lr, 1e-5, "LOGLINEAR likelihood ratio");
    }
}
