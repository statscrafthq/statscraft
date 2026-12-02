//! A predictor in very different units must not change what a command reports (roadmap A31, second
//! batch: the matrices are inverted on their correlation form, matrix::inverse_scaled; the partial
//! plot at a trillion is in plots.rs).
//!
//! The expected numbers are from R on the same invented data (lab/oracles/a31-units/lm_units.R); the coefficient of a predictor in other units is the coefficient in units
//! divided by the factor.

use crate::common::{find, label, num, run_on};
use statscraft_engine::Table;

fn data(unit: &str) -> String {
    format!(
        "DATA LIST FREE / x z y.
BEGIN DATA
2.616 0.511 3.422
2.527 0.255 3.571
0.803 0.828 4.426
4.419 -0.589 4.685
2.008 -0.415 4.441
3.04 0.269 5.643
2.662 -0.063 0.67
2.27 -0.885 1.031
1.665 1.56 5.8
2.733 0.185 4.318
2.703 -1.26 2.977
4.61 -0.077 7.628
3.842 0.903 3.919
2.866 -0.031 4.845
3.688 0.377 6.477
3.313 0.911 4.305
4.86 -0.215 5.871
6.893 -1.331 10.116
5.254 1.164 4.773
2.242 -1.064 2.299
4.674 -2.376 4.5
3.371 0.032 3.963
0.375 1.787 4.559
1.177 -0.477 3.776
4.119 0.306 5.256
2.843 0.005 4.757
2.186 0.46 4.562
2.871 0.572 5.575
4.394 0.369 7.363
1.143 -0.29 3.6
2.511 0.734 5.354
3.06 0.583 5.055
3.676 -0.702 4.408
2.409 0.996 6.221
2.615 0.624 4.758
1.186 0.856 3.468
6.828 -0.954 5.956
3.054 1.854 5.823
4.359 0.589 6.194
2.972 -0.995 4.534
4.333 -0.912 3.197
1.504 0.818 5.428
4.808 -1.263 3.876
3.679 -1.154 2.943
1.485 -0.355 4.002
1.227 0.671 1.78
4.338 -1.909 6.357
4.215 -1.11 7.844
END DATA.
COMPUTE xs = x * {unit}.
"
    )
}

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
fn bayes_regression_with_a_predictor_in_millions() {
    // with the default flat prior the posterior of a coefficient is the t distribution of the
    // least squares fit: R lm gives 0.76681942 per unit with the interval 0.44528845 to 1.0883504
    let tables = run_on(
        &data("1E7"),
        "BAYES REGRESSION y WITH xs z /INFERENCE ANALYSIS=POSTERIOR.",
    );
    let t = find(&tables, "Posterior Distribution of the Parameters");
    let xs = row(t, "xs");
    close(xs[1], 0.76681942e-7, 1e-4, "posterior mean of xs");
    close(xs[3], 0.44528845e-7, 1e-4, "lower limit of xs");
    close(xs[4], 1.0883504e-7, 1e-4, "upper limit of xs");
    close(row(t, "z")[1], 0.59284922, 1e-4, "posterior mean of z");
}
