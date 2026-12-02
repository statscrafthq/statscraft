//! Edge cases and numerical stability of MIXED (a random intercept by REML) against R
//! (`nlme::lme`) on sixteen invented cases: a subject with a single case, and y with 1000000000
//! added, which must give the same covariance parameters, likelihood, slope and standard errors
//! and an intercept that is 1000000000 higher. R fits y shifted by its first value. The degrees
//! of freedom are the engine's own (Satterthwaite), not the containment of nlme, so only the
//! estimates, their standard errors, the covariance parameters and the likelihood are compared.
//! Scripts in lab/oracles/edge-mx.

use crate::common::run_on;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

const DATA: &str = "DATA LIST FREE /y x s t (4F14.2).
BEGIN DATA.
5.1 1.2 1 1
5.9 2.1 1 2
7.2 3.3 1 3
4.2 0.8 2 1
5.0 1.9 2 2
6.1 3.1 2 3
6.3 1.1 3 1
7.4 2.4 3 2
8.1 3.2 3 3
5.5 1.4 4 1
5.2 2.0 4 2
6.8 3.0 4 3
4.9 0.9 5 1
6.2 2.2 5 2
6.6 3.4 5 3
5.7 1.7 6 1
END DATA.
";

const SHIFTED: &str = "DATA LIST FREE /y x s t (4F14.2).
BEGIN DATA.
1000000005.10 1.2 1 1
1000000005.90 2.1 1 2
1000000007.20 3.3 1 3
1000000004.20 0.8 2 1
1000000005.00 1.9 2 2
1000000006.10 3.1 2 3
1000000006.30 1.1 3 1
1000000007.40 2.4 3 2
1000000008.10 3.2 3 3
1000000005.50 1.4 4 1
1000000005.20 2.0 4 2
1000000006.80 3.0 4 3
1000000004.90 0.9 5 1
1000000006.20 2.2 5 2
1000000006.60 3.4 5 3
1000000005.70 1.7 6 1
END DATA.
";

fn run(syntax: &str) -> Vec<Table> {
    run_on(DATA, syntax)
}

/// The first cell of each row (the source).
fn row_keys(table: &Table) -> Vec<String> {
    table
        .rows
        .iter()
        .map(|row| match &row[0] {
            Cell::Text(t) => t.clone(),
            _ => String::new(),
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
            (n - want).abs() <= 1e-6 + 1e-6 * want.abs(),
            "{title} / {row} / {column}: {n} is not {want}"
        );
    }
}

#[test]
fn random_intercept_with_a_subject_of_one_case() {
    let t =
        run("MIXED y WITH x /FIXED=x /RANDOM=INTERCEPT | SUBJECT(s) /METHOD=REML /PRINT=SOLUTION.");
    check(
        &t,
        &[
            (
                "Estimates of Covariance Parameters",
                "Residual",
                "Estimate",
                0.0742441785333,
            ),
            (
                "Estimates of Covariance Parameters",
                "Intercept [subject = s]",
                "Estimate",
                0.37777384043,
            ),
            (
                "Information Criteria",
                "-2 Restricted Log Likelihood",
                "Value",
                21.6086082952,
            ),
            (
                "Estimates of Fixed Effects",
                "Intercept",
                "Estimate",
                4.24648556483,
            ),
            (
                "Estimates of Fixed Effects",
                "Intercept",
                "Std. Error",
                0.309420913133,
            ),
            (
                "Estimates of Fixed Effects",
                "x",
                "Estimate",
                0.839750375011,
            ),
            (
                "Estimates of Fixed Effects",
                "x",
                "Std. Error",
                0.0800606143725,
            ),
        ],
    );
}

#[test]
fn y_near_one_billion_keeps_its_digits() {
    let t = run_on(
        SHIFTED,
        "MIXED y WITH x /FIXED=x /RANDOM=INTERCEPT | SUBJECT(s) /METHOD=REML /PRINT=SOLUTION.",
    );
    check(
        &t,
        &[
            (
                "Estimates of Covariance Parameters",
                "Residual",
                "Estimate",
                0.0742441782466,
            ),
            (
                "Estimates of Covariance Parameters",
                "Intercept [subject = s]",
                "Estimate",
                0.377773784522,
            ),
            (
                "Information Criteria",
                "-2 Restricted Log Likelihood",
                "Value",
                21.6086075777,
            ),
            (
                "Estimates of Fixed Effects",
                "Intercept",
                "Estimate",
                1000000004.25,
            ),
            (
                "Estimates of Fixed Effects",
                "Intercept",
                "Std. Error",
                0.309420897864,
            ),
            (
                "Estimates of Fixed Effects",
                "x",
                "Estimate",
                0.839750383161,
            ),
            (
                "Estimates of Fixed Effects",
                "x",
                "Std. Error",
                0.080060614202,
            ),
        ],
    );
}

const BOUNDARY: &str = "DATA LIST FREE /y x s (3F8.2).\nBEGIN DATA.\n5.1 1.2 1\n5.9 2.1 1\n7.2 3.3 1\n4.8 0.8 2\n5.4 1.9 2\n7.0 3.1 2\n5.3 1.1 3\n6.4 2.4 3\n7.1 3.2 3\n5.2 1.4 4\n5.7 2.0 4\n7.4 3.0 4\nEND DATA.\n";

#[test]
fn a_variance_on_the_boundary_is_zero_and_the_rest_is_least_squares() {
    // the groups differ no more than chance: the REML estimate of the intercept variance is 0,
    // the residual variance that of the regression, the fixed effects those of least squares
    let t = run_on(
        BOUNDARY,
        "MIXED y WITH x /FIXED=x /RANDOM=INTERCEPT | SUBJECT(s) /METHOD=REML /PRINT=SOLUTION.",
    );
    check(
        &t,
        &[
            (
                "Estimates of Covariance Parameters",
                "Residual",
                "Estimate",
                0.0571280706865,
            ),
            (
                "Estimates of Covariance Parameters",
                "Intercept [subject = s]",
                "Estimate",
                0.0,
            ),
            (
                "Information Criteria",
                "-2 Restricted Log Likelihood",
                "Value",
                4.38880578622,
            ),
            (
                "Estimates of Fixed Effects",
                "Intercept",
                "Estimate",
                3.86343334304,
            ),
            (
                "Estimates of Fixed Effects",
                "Intercept",
                "Std. Error",
                0.186596422906,
            ),
            ("Estimates of Fixed Effects", "x", "Estimate", 1.02505097582),
            (
                "Estimates of Fixed Effects",
                "x",
                "Std. Error",
                0.0815864192294,
            ),
        ],
    );
}

#[test]
fn joint_test_of_a_factor_and_a_covariate_in_hundred_thousands() {
    // the rank of L C L' is judged on its correlation form: before, the row of x (variance near
    // 3e-13 beside 8e-3) was taken for a dependent one and the test had 1 df and F 521. With no
    // random effect the model is the linear model: R lm and the F of L b = 0
    // (lab/oracles/scaled-inverse/mixed.R)
    let data = "DATA LIST FREE / g x y.
BEGIN DATA
1 100000 10.1 1 200000 20.2 1 300000 30.0
2 100000 12.1 2 200000 22.0 2 300000 32.3
1 150000 15.2 2 250000 27.1
END DATA.
";
    let t = run_on(
        data,
        "MIXED y BY g WITH x /FIXED = g x /TEST = 'joint' g 1 -1; x 1.",
    );
    check(
        &t,
        &[
            ("Test Results", "joint", "Numerator df", 2.0),
            ("Test Results", "joint", "Denominator df", 5.0),
            ("Test Results", "joint", "F", 16089.27063),
        ],
    );
}

/// The tables and the warnings of a run.
fn run_warned(data: &str, syntax: &str) -> (Vec<Table>, Vec<String>) {
    let (commands, errors) = parse(&format!("{data}{syntax}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let (mut tables, mut warnings) = (Vec::new(), Vec::new());
    for command in &commands {
        tables.extend(engine.execute(&command.command).expect("runs"));
        warnings.extend(engine.warnings().iter().cloned());
    }
    (tables, warnings)
}

const LEVELS: &str = "DATA LIST FREE / grp y x.\nBEGIN DATA\n1 10 1 1 12 2 1 11 3\n2 10.5 1 2 11.5 2 2 11.2 3\n3 10.2 1 3 11.8 2 3 11.1 3\n4 10.1 1 4 11.9 2 4 11.0 3\nEND DATA.\n";

#[test]
fn a_variance_at_zero_leaves_the_rest_of_the_inference() {
    // the intercept variance rests at 0, so it is left out of 2 H^-1: the residual keeps its
    // standard error and the fixed effects the degrees of freedom of least squares, n - p = 10;
    // R's lm(y ~ x) and lme4::lmer give the numbers (lab/oracles/mixed-boundary)
    let (t, warnings) = run_warned(
        LEVELS,
        "MIXED y WITH x /FIXED=x /RANDOM=INTERCEPT | SUBJECT(grp) /PRINT=SOLUTION TESTCOV.",
    );
    let fixed = "Estimates of Fixed Effects";
    let cov = "Estimates of Covariance Parameters";
    check(
        &t,
        &[
            (fixed, "Intercept", "Std. Error", 0.477657042238466),
            (fixed, "Intercept", "df", 10.0),
            (fixed, "Intercept", "Sig.", 1.18575474048253e-09),
            (
                fixed,
                "Intercept",
                "95% Confidence Interval / Lower Bound",
                9.085713786263632,
            ),
            (
                fixed,
                "Intercept",
                "95% Confidence Interval / Upper Bound",
                11.214286213736383,
            ),
            (fixed, "x", "df", 10.0),
            (fixed, "x", "Sig.", 7.60453235064344e-02),
            (
                fixed,
                "x",
                "95% Confidence Interval / Lower Bound",
                -0.0551687842939823,
            ),
            (cov, "Residual", "Estimate", 0.391125),
            (cov, "Residual", "Std. Error", 0.174916417539921),
            (cov, "Intercept [subject = grp]", "Estimate", 0.0),
            (cov, "Intercept [subject = grp]", "Std. Error", f64::NAN),
            (
                cov,
                "Intercept [subject = grp]",
                "95% Confidence Interval / Lower Bound",
                f64::NAN,
            ),
        ],
    );
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("Intercept [subject = grp] Variance is at the bound 0")),
        "{warnings:?}"
    );
}

#[test]
fn aicc_is_empty_when_n_is_not_above_d_plus_one() {
    // ML with 4 cases and 4 parameters: 2dn / (n - d - 1) has a denominator of -1
    let (t, warnings) = run_warned(
        "DATA LIST FREE / grp y x.\nBEGIN DATA\n1 10 1 1 12 2 2 14 3 2 15 4\nEND DATA.\n",
        "MIXED y WITH x /FIXED=x /RANDOM=INTERCEPT | SUBJECT(grp) /METHOD=ML.",
    );
    let ic = "Information Criteria";
    check(
        &t,
        &[
            (ic, "-2 Log Likelihood", "Value", 0.99043960385407),
            (
                ic,
                "Akaike's Information Criterion (AIC)",
                "Value",
                8.99043960385407,
            ),
            (ic, "Hurvich and Tsai's Criterion (AICC)", "Value", f64::NAN),
        ],
    );
    assert!(
        warnings.iter().any(|w| w.contains("AICC is left empty")),
        "{warnings:?}"
    );
}
