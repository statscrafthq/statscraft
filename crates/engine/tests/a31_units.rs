//! A covariate in very different units (here millions, beside covariates of order 1) must not
//! change what a command reports: the matrices these commands invert are cross-products or
//! information matrices, whose entries differ by the square of the unit, so they are inverted on
//! their correlation form (matrix::inverse_scaled). Roadmap A31.
//!
//! The expected numbers are from R on the same invented data, with the covariate in its own unit
//! (lab/oracles/a31-units/: logistic_score.R, arima_units.R, lm_units.R); a coefficient of the
//! covariate in millions is the coefficient in units divided by 1E7, and its standard error
//! likewise. Before the change the score of the covariate was 0 (Sig 1) and the NLR, CNLR and
//! ARIMA fits missed or lost their standard errors at the large unit.

use crate::common::{find, label, num, run_on};
use statscraft_engine::Table;

const DATA: &str = "DATA LIST FREE / x z y yb g r.
BEGIN DATA
2.616 0.511 3.422 0 1 13
2.527 0.255 3.571 0 2 9
0.803 0.828 4.426 1 3 1
4.419 -0.589 4.685 1 1 13
2.008 -0.415 4.441 0 2 7
3.04 0.269 5.643 0 3 14
2.662 -0.063 0.67 0 1 9
2.27 -0.885 1.031 0 2 6
1.665 1.56 5.8 0 3 6
2.733 0.185 4.318 0 1 11
2.703 -1.26 2.977 0 2 5
4.61 -0.077 7.628 0 3 13
3.842 0.903 3.919 1 1 14
2.866 -0.031 4.845 0 2 10
3.688 0.377 6.477 1 3 15
3.313 0.911 4.305 0 1 14
4.86 -0.215 5.871 1 2 19
6.893 -1.331 10.116 1 3 18
5.254 1.164 4.773 1 1 18
2.242 -1.064 2.299 1 2 9
4.674 -2.376 4.5 1 3 14
3.371 0.032 3.963 0 1 12
0.375 1.787 4.559 0 2 3
1.177 -0.477 3.776 0 3 8
4.119 0.306 5.256 0 1 12
2.843 0.005 4.757 1 2 8
2.186 0.46 4.562 0 3 8
2.871 0.572 5.575 0 1 11
4.394 0.369 7.363 0 2 14
1.143 -0.29 3.6 0 3 7
2.511 0.734 5.354 0 1 8
3.06 0.583 5.055 0 2 11
3.676 -0.702 4.408 0 3 12
2.409 0.996 6.221 0 1 11
2.615 0.624 4.758 1 2 12
1.186 0.856 3.468 0 3 6
6.828 -0.954 5.956 0 1 18
3.054 1.854 5.823 1 2 12
4.359 0.589 6.194 0 3 9
2.972 -0.995 4.534 1 1 10
4.333 -0.912 3.197 1 2 12
1.504 0.818 5.428 0 3 10
4.808 -1.263 3.876 1 1 15
3.679 -1.154 2.943 1 2 11
1.485 -0.355 4.002 0 3 5
1.227 0.671 1.78 0 1 9
4.338 -1.909 6.357 0 2 15
4.215 -1.11 7.844 0 3 13
END DATA.
COMPUTE xs = x * 1E7.
";

/// The numbers of the row whose label is `name`.
fn row(table: &Table, name: &str) -> Vec<f64> {
    let cells = table
        .rows
        .iter()
        .find(|r| r.iter().any(|c| label(c) == name))
        .unwrap_or_else(|| panic!("no row {name}"));
    cells[table.row_headers..].iter().map(num).collect()
}

fn close(actual: f64, expected: f64, relative: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= relative * expected.abs(),
        "{what}: {actual} is not {expected}"
    );
}

#[test]
fn logistic_score_statistics_do_not_depend_on_the_unit() {
    let tables = run_on(DATA, "LOGISTIC REGRESSION yb WITH xs z.");
    let t = find(&tables, "Variables not in the Equation");
    // R, anova(m0, m1, test = "Rao"): score of x and z together, and of x alone
    close(
        row(t, "Overall Statistics")[0],
        5.632697,
        1e-5,
        "overall score",
    );
    close(row(t, "xs")[0], 5.503317, 1e-5, "score of xs");
}

#[test]
fn arima_regressor_in_millions() {
    let tables = run_on(DATA, "ARIMA y WITH xs z /MODEL=(1,0,0) CONSTANT.");
    let t = find(&tables, "Parameter Estimates");
    // R arima(method = "ML"): estimate, SE, t for x in units; the unit is 1E7
    let xs = row(t, "xs");
    close(xs[0], 0.805360e-7, 1e-3, "estimate of xs");
    close(xs[1], 0.153818e-7, 1e-2, "SE of xs");
    close(xs[2], 5.235789, 1e-2, "t of xs");
    let z = row(t, "z");
    close(z[0], 0.634061, 1e-3, "estimate of z");
    close(z[1], 0.233888, 1e-2, "SE of z");
}

/// The linear model y = b0 + b1 * xs + b2 * z fitted by the nonlinear commands; R lm has
/// b1 = 0.76681942 per unit, SE 0.15963976, b0 = 2.3145778 (SE 0.53965834).
fn nonlinear(command: &str, relative: f64) {
    let source = format!(
        "MODEL PROGRAM b0=1 b1=5E-8 b2=1.
COMPUTE PRED = b0 + b1 * xs + b2 * z.
{command} y."
    );
    let tables = run_on(DATA, &source);
    let t = find(&tables, "Parameter Estimates");
    let (b0, b1, b2) = (row(t, "b0"), row(t, "b1"), row(t, "b2"));
    close(b0[0], 2.3145778, relative, "b0");
    close(b0[1], 0.53965834, 10.0 * relative, "SE of b0");
    close(b1[0], 0.76681942e-7, relative, "b1");
    close(b1[1], 0.15963976e-7, 10.0 * relative, "SE of b1");
    close(b2[0], 0.59284922, relative, "b2");
    close(b2[1], 0.24279773, 10.0 * relative, "SE of b2");
}

#[test]
fn nlr_slope_per_million() {
    nonlinear("NLR", 1e-5);
}

#[test]
fn cnlr_slope_per_million() {
    nonlinear("CNLR", 1e-4);
}

#[test]
fn tsmodel_arima_regressor_in_millions() {
    let tables = run_on(
        DATA,
        "TSMODEL /MODELDETAILS PRINT=PARAMETERS /MODEL DEPENDENT=y INDEPENDENT=xs z
  /ARIMA AR=1 MA=0 DIFF=0 CONSTANT=YES.",
    );
    let t = find(&tables, "ARIMA Model Parameters");
    let xs = row(t, "Numerator Lag 0 (xs)");
    close(xs[0], 0.805360e-7, 1e-3, "estimate of xs");
    close(xs[1], 0.153818e-7, 1e-2, "SE of xs");
    close(xs[2], 5.235789, 1e-2, "t of xs");
}

#[test]
fn genlog_cell_covariate_in_millions() {
    let tables = run_on(
        DATA,
        "GENLOG g r WITH xs /MODEL=POISSON /PRINT=ESTIM /DESIGN=g r xs.",
    );
    // R glm (Poisson) on the g by r table with the cell mean of x: deviance 18.1736 on 27 df, the
    // coefficient 0.388132 per unit (SE 0.170171, z 2.28083)
    let fit = find(&tables, "Goodness-of-Fit Tests");
    close(
        row(fit, "Likelihood Ratio")[0],
        18.1736,
        1e-4,
        "likelihood ratio",
    );
    let t = find(&tables, "Parameter Estimates");
    let xs = row(t, "xs");
    close(xs[0], 0.388132e-7, 1e-4, "estimate of xs");
    close(xs[1], 0.170171e-7, 1e-4, "SE of xs");
    close(xs[2], 2.28083, 1e-4, "z of xs");
}
