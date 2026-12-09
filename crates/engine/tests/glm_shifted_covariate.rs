//! GLM and UNIANOVA with a covariate far from 0. The model is fitted on covariate columns centred
//! about their means (within each group for a covariate within a factor) and mapped back to the
//! raw columns, so a shift changes only what depends on where 0 is. Redundancy is judged with
//! lm's limit (1E-7 of the column's norm): x + 1E6 and x * 100 + 1E8 stay in the model,
//! x * 10 + 1.3E10 is left out, as R's lm decides. A covariate left out must not take the test of
//! a factor with it. Invented data (14 subjects, two groups, four times); the expected numbers are
//! from R: lab/oracles/glmrm-1/glmrm1.R and lab/oracles/glm-centred (centred.R, exact.R).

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
COMPUTE xh = x * 100 + 1E8.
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
    // 3.46455, as R prints them. Before the fix xc was left out and the intercept was tested
    // under the name of g (F 0.13212, 0 df for g). Full digits: the tests below.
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

const ESTIMATES: &str = "Parameter Estimates";

/// `actual` equals `expected` to 1e-9 of its size: what a fit on centred columns keeps.
fn same(actual: f64, expected: f64, what: &str) {
    close(actual, expected, 1e-9, what);
}

#[test]
fn a_shifted_covariate_gives_the_unshifted_fit() {
    // x + 1E6 and x * 100 + 1E8: every test and every estimate that does not depend on where 0
    // is equals the fit on x to 1e-9 (the raw cross-products kept about 5 digits at 1E6 and none
    // at 1E8); the intercept is b0 - 1E6 b1 of the fit on x (lab/oracles/glm-centred/exact.out)
    let base = crate::common::run_on(DATA, "UNIANOVA y1 BY g WITH x /PRINT=PARAMETER.");
    for (cov, scale) in [("xm", 1.0), ("xh", 100.0)] {
        let tables = crate::common::run_on(
            DATA,
            &format!("UNIANOVA y1 BY g WITH {cov} /PRINT=PARAMETER."),
        );
        for (row, base_row) in [("g", "g"), (cov, "x"), ("Error", "Error")] {
            for column in ["Type III Sum of Squares", "df"] {
                let what = format!("{cov}: {row} {column}");
                same(
                    value(&tables, BETWEEN, row, column),
                    value(&base, BETWEEN, base_row, column),
                    &what,
                );
            }
        }
        for row in ["g", cov] {
            let base_row = if row == "g" { "g" } else { "x" };
            for column in ["F", "Sig."] {
                let what = format!("{cov}: {row} {column}");
                same(
                    value(&tables, BETWEEN, row, column),
                    value(&base, BETWEEN, base_row, column),
                    &what,
                );
            }
        }
        for column in ["B", "Std. Error"] {
            let what = format!("{cov}: slope {column}");
            same(
                value(&tables, ESTIMATES, cov, column),
                value(&base, ESTIMATES, "x", column) / scale,
                &what,
            );
            let what = format!("{cov}: [g=1] {column}");
            same(
                value(&tables, ESTIMATES, "[g=1]", column),
                value(&base, ESTIMATES, "[g=1]", column),
                &what,
            );
        }
        same(
            value(&tables, ESTIMATES, cov, "t"),
            value(&base, ESTIMATES, "x", "t"),
            "t of the slope",
        );
        same(
            value(&tables, ESTIMATES, "Intercept", "B"),
            -182860.174555631,
            "intercept",
        );
        same(
            value(&tables, ESTIMATES, "Intercept", "Std. Error"),
            98248.0711018096,
            "its error",
        );
    }
}

#[test]
fn a_shifted_covariate_within_groups_gives_the_unshifted_slopes() {
    // separate slopes: [g=2] is redundant and its slope column is centred on it, so the mapping
    // goes through the intercept and [g=1]. The slopes and the test of g * x equal the fit on x;
    // g tests equal intercepts at xm = 0, F 0.121626090910556 from the fit on x
    // (lab/oracles/glm-centred/exact.out; lm on the shifted columns gives 0.1216260909)
    let base = crate::common::run_on(
        DATA,
        "UNIANOVA y1 BY g WITH x /DESIGN=g g*x /PRINT=PARAMETER.",
    );
    for (cov, scale) in [("xm", 1.0), ("xh", 100.0)] {
        let tables = crate::common::run_on(
            DATA,
            &format!("UNIANOVA y1 BY g WITH {cov} /DESIGN=g g*{cov} /PRINT=PARAMETER."),
        );
        let term = format!("g * {cov}");
        for column in ["Type III Sum of Squares", "df", "F"] {
            let what = format!("{term} {column}");
            same(
                value(&tables, BETWEEN, &term, column),
                value(&base, BETWEEN, "g * x", column),
                &what,
            );
        }
        same(
            value(&tables, BETWEEN, "Error", "Type III Sum of Squares"),
            value(&base, BETWEEN, "Error", "Type III Sum of Squares"),
            "error",
        );
        same(
            value(&tables, BETWEEN, "g", "F"),
            0.121626090910556,
            "F of g at 0",
        );
        same(
            value(&tables, BETWEEN, "g", "Type III Sum of Squares"),
            0.113222468776878,
            "SS of g at 0",
        );
        for level in ["[g=1]", "[g=2]"] {
            for column in ["B", "Std. Error"] {
                let what = format!("{level} * {cov} {column}");
                same(
                    value(&tables, ESTIMATES, &format!("{level} * {cov}"), column),
                    value(&base, ESTIMATES, &format!("{level} * x"), column) / scale,
                    &what,
                );
            }
        }
        same(
            value(&tables, ESTIMATES, "[g=1]", "B"),
            -72952.6390044041,
            "[g=1] at 0",
        );
        same(
            value(&tables, ESTIMATES, "[g=1]", "Std. Error"),
            209183.599817865,
            "its error",
        );
        same(
            value(&tables, ESTIMATES, "Intercept", "B"),
            -153774.339484008,
            "intercept",
        );
        same(
            value(&tables, ESTIMATES, "Intercept", "Std. Error"),
            132083.025593001,
            "its error",
        );
    }
}

#[test]
fn repeated_measures_with_a_shifted_covariate_equal_the_unshifted_ones() {
    let base = crate::common::run_on(DATA, "GLM y1 y2 y3 y4 BY g WITH x /WSFACTOR=time 4.");
    for cov in ["xm", "xh"] {
        let tables = crate::common::run_on(
            DATA,
            &format!("GLM y1 y2 y3 y4 BY g WITH {cov} /WSFACTOR=time 4."),
        );
        for key in ["time * g / Pillai's Trace", "time * g / Wilks' Lambda"] {
            for column in ["Value", "F"] {
                let what = format!("{cov}: {key} {column}");
                same(
                    value(&tables, "Multivariate Tests", key, column),
                    value(&base, "Multivariate Tests", key, column),
                    &what,
                );
            }
        }
    }
}

#[test]
fn type_one_and_two_with_a_shifted_covariate_equal_the_unshifted_ones() {
    // the sequential and the Type II sums of squares of g, the covariate and the error do not
    // depend on where 0 is, with the covariate entered first or last
    for (sstype, roman) in [(1, "I"), (2, "II")] {
        let column = format!("Type {roman} Sum of Squares");
        for order in ["g COV", "COV g"] {
            let syntax = |cov: &str| {
                format!(
                    "UNIANOVA y1 BY g WITH {cov} /METHOD=SSTYPE({sstype}) /DESIGN={}.",
                    order.replace("COV", cov)
                )
            };
            let base = crate::common::run_on(DATA, &syntax("x"));
            for cov in ["xm", "xh"] {
                let tables = crate::common::run_on(DATA, &syntax(cov));
                for (row, base_row) in [("g", "g"), (cov, "x"), ("Error", "Error")] {
                    for c in [column.as_str(), "df"] {
                        same(
                            value(&tables, BETWEEN, row, c),
                            value(&base, BETWEEN, base_row, c),
                            &format!("SSTYPE({sstype}) {order} {cov}: {row} {c}"),
                        );
                    }
                }
                same(
                    value(&tables, BETWEEN, cov, "F"),
                    value(&base, BETWEEN, "x", "F"),
                    &format!("SSTYPE({sstype}) {order} {cov}: F"),
                );
            }
        }
    }
}

#[test]
fn an_interaction_before_its_main_effect_keeps_every_column() {
    // Type I with g * cov before g sweeps the two slope columns with the intercept only. Their
    // span {1, [g=1] * cov, [g=2] * cov} depends on where 0 is, so g * cov and g change with the
    // shift and only their sum and the error do not; every column stays in the model at 1E6, as
    // lm keeps it. The slope columns are put back raw there, which keeps about 4 digits of the
    // shifted sums of squares (the known limit). With g first nothing depends on the shift.
    // R: lab/oracles/prep-849-glm/oracle.R (lm on a basis of the same spans).
    let run = |design: &str, cov: &str| {
        crate::common::run_on(
            DATA,
            &format!(
                "UNIANOVA y1 BY g WITH {cov} /METHOD=SSTYPE(1) /DESIGN={}.",
                design.replace("COV", cov)
            ),
        )
    };
    // each row: sum of squares, df and the relative tolerance of the sum of squares
    fn check(tables: &[Table], expected: [(&str, f64, f64, f64); 3], what: &str) {
        for (row, ss, df, relative) in expected {
            let sum = value(tables, BETWEEN, row, "Type I Sum of Squares");
            close(sum, ss, relative, &format!("{what}: {row}"));
            same(
                value(tables, BETWEEN, row, "df"),
                df,
                &format!("{what}: {row} df"),
            );
        }
    }
    check(
        &run("g*COV g", "x"),
        [
            ("g * x", 3.216751264909, 2.0, 1e-9),
            ("g", 0.000509259934, 1.0, 1e-6),
            ("Error", 9.309060903728, 10.0, 1e-9),
        ],
        "g * x g",
    );
    check(
        &run("g*COV g", "xm"),
        [
            ("g * xm", 3.104038056066, 2.0, 1e-4),
            ("g", 0.113222468788, 1.0, 1e-3),
            ("Error", 9.309060903728, 10.0, 1e-9),
        ],
        "g * xm g",
    );
    for cov in ["x", "xm"] {
        let label = format!("g * {cov}");
        check(
            &run("g g*COV", cov),
            [
                ("g", 0.136401428571, 1.0, 1e-9),
                (label.as_str(), 3.080859096272, 2.0, 1e-9),
                ("Error", 9.309060903728, 10.0, 1e-9),
            ],
            &format!("g g * {cov}"),
        );
    }
}
