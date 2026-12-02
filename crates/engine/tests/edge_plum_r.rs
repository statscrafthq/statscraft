//! Edge cases and numerical stability of PLUM (logit link) against R (`MASS::polr`, the
//! covariance from its Hessian) on fifteen invented cases: a constant covariate entered beside a
//! real one (left out, its parameter 0), a zero weight and a weight of two (cases repeated as
//! often as their weight), and the covariate with 1000000 added: the slope, the fit and the
//! pseudo R squares are those of the unshifted covariate and each threshold moves by the slope
//! times 1000000. R fits the covariate shifted by its first value and maps the estimates and
//! their covariance back. The iteration stops by the log-likelihood criterion, so the estimates
//! agree to about 1e-5. Scripts in lab/oracles/edge-pl.

use crate::common::run_on;
use statscraft_engine::{Cell, Table};

const DATA: &str = "DATA LIST FREE /y x g k w (5F12.2).
BEGIN DATA.
1 1.5 1 7 1
1 2.1 1 7 2
2 3.2 1 7 1
1 2.8 2 7 1
3 4.1 2 7 0
2 3.7 2 7 1
3 3.0 1 7 1
2 2.9 2 7 1
1 4.8 1 7 1
1 1.9 2 7 1
2 3.3 1 7 1
3 4.4 2 7 1
2 2.2 1 7 1
3 3.9 1 7 2
1 3.4 2 7 1
END DATA.
";

const SHIFTED: &str = "DATA LIST FREE /y x g k w (5F12.2).
BEGIN DATA.
1 1000001.50 1 7 1
1 1000002.10 1 7 2
2 1000003.20 1 7 1
1 1000002.80 2 7 1
3 1000004.10 2 7 0
2 1000003.70 2 7 1
3 1000003.00 1 7 1
2 1000002.90 2 7 1
1 1000004.80 1 7 1
1 1000001.90 2 7 1
2 1000003.30 1 7 1
3 1000004.40 2 7 1
2 1000002.20 1 7 1
3 1000003.90 1 7 2
1 1000003.40 2 7 1
END DATA.
";

fn run(syntax: &str) -> Vec<Table> {
    run_on(DATA, syntax)
}

/// The row headers (the response category and the parameter, or the model) joined with " / ",
/// the first carried from the row above.
fn row_keys(table: &Table) -> Vec<String> {
    let mut carried = String::new();
    table
        .rows
        .iter()
        .map(|row| {
            let text = |c: &Cell| match c {
                Cell::Text(t) => t.clone(),
                Cell::Number(n) => format!("{n}"),
                Cell::Empty => String::new(),
            };
            let first = text(&row[0]);
            if !first.is_empty() {
                carried = first;
            }
            match row.get(1) {
                Some(Cell::Text(second)) if !second.is_empty() => format!("{carried} / {second}"),
                _ => carried.clone(),
            }
        })
        .collect()
}

/// Each expectation: the table title, the row, the column and the value (NaN: an empty cell).
fn check(tables: &[Table], expected: &[(&str, &str, &str, f64)]) {
    for (title, row, column, want) in expected {
        let t = tables
            .iter()
            .find(|t| t.title == *title)
            .unwrap_or_else(|| panic!("no table {title}"));
        let r = row_keys(t)
            .iter()
            .position(|k| k == row)
            .unwrap_or_else(|| panic!("{title}: no row {row} in {:?}", row_keys(t)));
        let c = t
            .column_titles()
            .iter()
            .position(|k| k == column)
            .unwrap_or_else(|| panic!("{title}: no column {column} in {:?}", t.column_titles()));
        if want.is_nan() {
            assert_eq!(t.rows[r][c], Cell::Empty, "{title} / {row} / {column}");
            continue;
        }
        let Cell::Number(n) = &t.rows[r][c] else {
            panic!("{title} / {row} / {column}: {:?}", t.rows[r][c]);
        };
        assert!(
            (n - want).abs() <= 1e-6 + 1e-5 * want.abs(),
            "{title} / {row} / {column}: {n} is not {want}"
        );
    }
}

#[test]
fn one_covariate() {
    let t = run("PLUM y WITH x /PRINT=PARAMETER FIT SUMMARY.");
    check(
        &t,
        &[
            (
                "Model Fitting Information",
                "Intercept Only",
                "-2 Log Likelihood",
                32.5556583941,
            ),
            (
                "Model Fitting Information",
                "Final",
                "-2 Log Likelihood",
                28.4536341823,
            ),
            (
                "Model Fitting Information",
                "Final",
                "Chi-Square",
                4.10202421176,
            ),
            ("Pseudo R-Square", "Cox and Snell", "Value", 0.239263534063),
            ("Pseudo R-Square", "Nagelkerke", "Value", 0.270090153315),
            ("Pseudo R-Square", "McFadden", "Value", 0.126000345688),
            (
                "Parameter Estimates",
                "Threshold / [y=1]",
                "Estimate",
                3.42445636801,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=1]",
                "Std. Error",
                2.15952360667,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=1]",
                "Wald",
                2.51459103272,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=1]",
                "Sig.",
                0.112796892781,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=2]",
                "Estimate",
                5.18902631099,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=2]",
                "Std. Error",
                2.40561606667,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=2]",
                "Wald",
                4.65285066846,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=2]",
                "Sig.",
                0.0310020222638,
            ),
            (
                "Parameter Estimates",
                "Location / x",
                "Estimate",
                1.27990606153,
            ),
            (
                "Parameter Estimates",
                "Location / x",
                "Std. Error",
                0.697330702845,
            ),
            ("Parameter Estimates", "Location / x", "Wald", 3.36882628725),
            (
                "Parameter Estimates",
                "Location / x",
                "Sig.",
                0.0664410743356,
            ),
        ],
    );
}

#[test]
fn zero_weight_and_weight_of_two() {
    let t = run("WEIGHT BY w.\nPLUM y WITH x /PRINT=PARAMETER FIT SUMMARY.");
    check(
        &t,
        &[
            (
                "Model Fitting Information",
                "Intercept Only",
                "-2 Log Likelihood",
                34.2953630614,
            ),
            (
                "Model Fitting Information",
                "Final",
                "-2 Log Likelihood",
                29.4504089302,
            ),
            (
                "Model Fitting Information",
                "Final",
                "Chi-Square",
                4.84495413125,
            ),
            ("Pseudo R-Square", "Cox and Snell", "Value", 0.261260285501),
            ("Pseudo R-Square", "Nagelkerke", "Value", 0.29596128382),
            ("Pseudo R-Square", "McFadden", "Value", 0.141271405192),
            (
                "Parameter Estimates",
                "Threshold / [y=1]",
                "Estimate",
                3.81457127598,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=1]",
                "Std. Error",
                2.14268401934,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=1]",
                "Wald",
                3.16938652589,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=1]",
                "Sig.",
                0.0750306241619,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=2]",
                "Estimate",
                5.53886549191,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=2]",
                "Std. Error",
                2.39280400514,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=2]",
                "Wald",
                5.35830442032,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=2]",
                "Sig.",
                0.0206238163102,
            ),
            (
                "Parameter Estimates",
                "Location / x",
                "Estimate",
                1.38026458864,
            ),
            (
                "Parameter Estimates",
                "Location / x",
                "Std. Error",
                0.701559764168,
            ),
            ("Parameter Estimates", "Location / x", "Wald", 3.87075198629),
            (
                "Parameter Estimates",
                "Location / x",
                "Sig.",
                0.0491345022293,
            ),
        ],
    );
}

#[test]
fn covariate_near_one_million_keeps_its_slope() {
    let t = run_on(SHIFTED, "PLUM y WITH x /PRINT=PARAMETER FIT SUMMARY.");
    check(
        &t,
        &[
            (
                "Model Fitting Information",
                "Intercept Only",
                "-2 Log Likelihood",
                32.5556583941,
            ),
            (
                "Model Fitting Information",
                "Final",
                "-2 Log Likelihood",
                28.4536341826,
            ),
            (
                "Model Fitting Information",
                "Final",
                "Chi-Square",
                4.10202421154,
            ),
            ("Pseudo R-Square", "Cox and Snell", "Value", 0.239263534051),
            ("Pseudo R-Square", "Nagelkerke", "Value", 0.270090153302),
            ("Pseudo R-Square", "McFadden", "Value", 0.126000345681),
            (
                "Parameter Estimates",
                "Threshold / [y=1]",
                "Estimate",
                1279909.46737,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=1]",
                "Std. Error",
                697332.777764,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=1]",
                "Wald",
                3.3688241682,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=1]",
                "Sig.",
                0.0664411597991,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=2]",
                "Estimate",
                1279911.23194,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=2]",
                "Std. Error",
                697333.022601,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=2]",
                "Wald",
                3.36883109157,
            ),
            (
                "Parameter Estimates",
                "Threshold / [y=2]",
                "Sig.",
                0.066440880573,
            ),
            (
                "Parameter Estimates",
                "Location / x",
                "Estimate",
                1.27990604291,
            ),
            (
                "Parameter Estimates",
                "Location / x",
                "Std. Error",
                0.69733070015,
            ),
            ("Parameter Estimates", "Location / x", "Wald", 3.36882621529),
            (
                "Parameter Estimates",
                "Location / x",
                "Sig.",
                0.0664410772379,
            ),
        ],
    );
}

#[test]
fn constant_covariate_is_left_out() {
    let t = run("PLUM y WITH x k /PRINT=PARAMETER.");
    let table = t.iter().find(|t| t.title == "Parameter Estimates").unwrap();
    let keys = row_keys(table);
    let k = keys.iter().position(|k| k == "Location / k").unwrap();
    // the parameter of a redundant column is set to 0 and has no standard error
    assert_eq!(table.rows[k][2], Cell::Number(0.0));
    assert_eq!(table.rows[k][3], Cell::Empty);
}

#[test]
fn scale_covariate_in_millions() {
    // the scale columns are divided by their root mean square for the fit: before, z of 0 or
    // 5000000 failed with "a cell with cases has no probability". R ordinal::clm with z of 0
    // or 1, tau divided by 5e6 (lab/oracles/scaled-inverse/plum.R)
    let data = "DATA LIST FREE / y x z.
BEGIN DATA
1 1 0 1 2 0 1 3 0 2 2 0 2 3 0 2 4 0 3 4 0 3 5 0 3 6 0
1 1 5000000 1 3 5000000 1 5 5000000 2 2 5000000 2 4 5000000 2 5 5000000
3 2 5000000 3 4 5000000 3 6 5000000
END DATA.
";
    let t = run_on(
        data,
        "PLUM y WITH x z /LOCATION = x /SCALE = z /CRITERIA = PCONVERGE(1E-10)
          /PRINT = PARAMETER.",
    );
    let p = "Parameter Estimates";
    check(
        &t,
        &[
            (p, "Threshold / [y=1]", "Estimate", 4.740453841),
            (p, "Threshold / [y=2]", "Estimate", 8.611796381),
            (p, "Location / x", "Estimate", 2.020037307),
            (p, "Location / x", "Std. Error", 1.099691914),
            (p, "Scale / z", "Estimate", 2.469863482e-07),
            (
                p,
                "Scale / z",
                "Wald",
                (2.469863482e-07_f64 / 1.375430829e-07).powi(2),
            ),
        ],
    );
}

#[test]
fn joint_test_of_a_factor_and_a_covariate_in_tens_of_millions() {
    // L C L' is judged on its correlation form: before, the row of x was dropped and the joint
    // test had 1 df. R MASS::polr with x in units: 6.138737871 on 2 df
    let data = "DATA LIST FREE / y g x.
BEGIN DATA
1 1 1 1 1 2 1 2 1 2 2 2 2 1 3 2 1 4 2 2 3 3 2 4
3 1 5 3 1 6 3 2 5 3 2 6 1 2 4 2 1 1 3 2 2
END DATA.
COMPUTE x = x * 10000000.
";
    let t = run_on(
        data,
        "PLUM y BY g WITH x /TEST = 'joint' g 1 -1; x 1 /PRINT = PARAMETER.",
    );
    check(
        &t,
        &[
            ("Test Results", "joint", "Wald", 6.138737871),
            ("Test Results", "joint", "df", 2.0),
        ],
    );
}
