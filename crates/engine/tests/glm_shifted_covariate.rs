//! GLM and UNIANOVA with a covariate far from 0. The redundancy of a covariate column is judged on
//! its cross-products about its mean, with lm's limit (1E-7 of the column's norm): x + 1E6 stays
//! in the model, x * 10 + 1.3E10 is left out, as R's lm decides. A covariate left out must not
//! take the test of a factor with it. Invented data (14 subjects, two groups, four times); the
//! expected numbers are from R: lab/oracles/glmrm-1/glmrm1.R and its output.

use crate::common::row_keys;
use statscraft_engine::{Cell, Table};

const DATA: &str = "DATA LIST FREE / g x y1 y2 y3 y4.
BEGIN DATA
1 8.9 13.66 14.82 17.91 17.64
1 4.2 11.25 11.33 14 14.48
1 1.9 11.55 12.7 14.69 17.56
1 1.6 12.41 11.78 15.03 14.99
1 2.9 12.01 12.03 13.44 10.74
2 7.3 13.05 13.94 14.58 13.25
2 3.7 10.75 12.2 13.62 18.67
2 8.8 13.21 13.43 14.96 14.24
2 2.3 12.29 13.06 14.92 13.44
2 4.7 10.62 12.63 13.16 14.86
2 2.4 12.32 13.28 13.26 14.96
2 2.9 13.04 14.26 15.09 19.71
2 7.2 11.65 12.96 13.78 15.31
2 1.8 10.8 11.5 11.47 8.31
END DATA.
COMPUTE xm = x + 1E6.
COMPUTE xs = x * 10 + 1.3E10.
";

fn value(tables: &[Table], title: &str, row: &str, column: &str) -> f64 {
    let table = tables
        .iter()
        .find(|t| t.title == title)
        .unwrap_or_else(|| panic!("no table {title}"));
    let r = row_keys(table)
        .iter()
        .position(|k| k == row)
        .unwrap_or_else(|| panic!("{title}: no row {row} in {:?}", row_keys(table)));
    let c = table
        .column_titles()
        .iter()
        .position(|t| t == column)
        .unwrap_or_else(|| panic!("{title}: no column {column}"));
    match &table.rows[r][c] {
        Cell::Number(n) => *n,
        other => panic!("{title} / {row} / {column}: {other:?}"),
    }
}

fn close(actual: f64, expected: f64, relative: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= relative * expected.abs(),
        "{what}: {actual} is not {expected}"
    );
}

const BETWEEN: &str = "Tests of Between-Subjects Effects";

#[test]
fn a_covariate_at_a_million_stays_in_the_model() {
    // lm(y1 ~ xc + g) keeps xc = x + 1E6: the F of g is 0.39711 (SS 0.3401489836), that of xc
    // 3.46455. The cross-products of a covariate at 1E6 keep about five digits of what the
    // intercept leaves of it (lab/oracles/glmrm-1/sweep_digits.out), hence 1e-3. Before the fix
    // xc was left out and the intercept was tested under the name of g (F 0.13212, 0 df for g).
    let tables = crate::common::run_on(DATA, "UNIANOVA y1 BY g WITH xm.");
    close(value(&tables, BETWEEN, "g", "F"), 0.39711, 1e-3, "F of g");
    close(
        value(&tables, BETWEEN, "g", "Type III Sum of Squares"),
        0.3401489836,
        1e-3,
        "SS of g",
    );
    close(value(&tables, BETWEEN, "xm", "F"), 3.46455, 1e-3, "F of xm");
    // the within effect g by time is the one with the covariate in the model
    let tables = crate::common::run_on(DATA, "GLM y1 y2 y3 y4 BY g WITH xm /WSFACTOR=time 4.");
    let key = "time * g / Pillai's Trace";
    close(
        value(&tables, "Multivariate Tests", key, "Value"),
        0.65709726,
        1e-3,
        key,
    );
    close(
        value(&tables, "Multivariate Tests", key, "F"),
        5.7488364,
        1e-3,
        key,
    );
}

#[test]
fn a_covariate_left_out_does_not_take_the_test_of_a_factor() {
    // lm drops xc = x * 10 + 1.3E10 (1E-7 of its norm); g is then tested as without it:
    // SS 0.1364014286, F 0.13211; in the repeated measures time * g is the model without the
    // covariate (Pillai 0.6228391, F 5.5046277) and time keeps its own test (Pillai 0.91257707).
    let tables = crate::common::run_on(DATA, "UNIANOVA y1 BY g WITH xs.");
    close(
        value(&tables, BETWEEN, "g", "Type III Sum of Squares"),
        0.1364014286,
        1e-6,
        "SS of g",
    );
    close(value(&tables, BETWEEN, "g", "F"), 0.13211, 1e-4, "F of g");
    let tables = crate::common::run_on(DATA, "GLM y1 y2 y3 y4 BY g WITH xs /WSFACTOR=time 4.");
    for (key, pillai, f) in [
        ("time * g / Pillai's Trace", 0.6228391, 5.5046277),
        ("time / Pillai's Trace", 0.91257707, 34.795489),
    ] {
        close(
            value(&tables, "Multivariate Tests", key, "Value"),
            pillai,
            1e-6,
            key,
        );
        close(value(&tables, "Multivariate Tests", key, "F"), f, 1e-6, key);
    }
}
