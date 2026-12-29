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
COMPUTE h = 1 + (x > 4).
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
    // R's lm.fit on equivalent bases of the stored data. With g last, the span of the
    // preceding slopes depends on where zero is, so the SS of g changes with the shift.
    let run = |design: &str, cov: &str, kind| {
        crate::common::run_on(
            DATA,
            &format!(
                "UNIANOVA y1 BY g WITH {cov} /METHOD=SSTYPE({kind}) /DESIGN={}.",
                design.replace("COV", cov)
            ),
        )
    };
    for (cov, type1, g, type2, error) in [
        (
            "x",
            3.216751264909,
            0.000509259934208,
            3.080859096272,
            9.309060903728,
        ),
        (
            "xm",
            3.104038056172,
            0.11322246876304831,
            3.080859096364,
            9.309060903636,
        ),
        (
            "xh",
            3.104038056066,
            0.11322246877687903,
            3.080859096272,
            9.309060903728,
        ),
    ] {
        let label = format!("g * {cov}");
        for (design, kind, roman, interaction, factor) in [
            ("g*COV g", 1, "I", type1, g),
            ("g*COV g", 2, "II", type2, g),
            ("g g*COV", 1, "I", type2, 0.136401428571),
        ] {
            check_sequential_ss(
                &run(design, cov, kind),
                roman,
                &[
                    (label.as_str(), interaction, 2.0),
                    ("g", factor, 1.0),
                    ("Error", error, 10.0),
                ],
                &format!("{cov}, SSTYPE({kind}), {design}"),
            );
        }
    }
}

#[test]
fn an_interaction_before_its_main_effect_without_an_intercept() {
    // The two indicators of h span unity. For Type II, the g*h term is left out of the
    // partial design for g, so the fit must work even when its first column is absent.
    for (cov, interaction, g, error) in [
        ("x", 5.294292783858, 0.123018651679, 6.703876064463),
        ("xm", 5.412030687035, 0.005280748667771, 6.703876064298),
        ("xh", 5.412030686865, 0.005280748672243, 6.703876064463),
    ] {
        let run = |kind, design| {
            crate::common::run_on(
                DATA,
                &format!(
                    "UNIANOVA y1 BY g h WITH {cov} /INTERCEPT=EXCLUDE /METHOD=SSTYPE({kind}) /DESIGN={design}."
                ),
            )
        };
        check_sequential_ss(
            &run(1, format!("h g*{cov} g")),
            "I",
            &[
                ("h", 2031.0717125, 2.0),
                (&format!("g * {cov}"), interaction, 2.0),
                ("g", g, 1.0),
                ("Error", error, 9.0),
            ],
            cov,
        );
        check_sequential_ss(
            &run(2, format!("g*h h g*{cov} g")),
            "II",
            &[("g", g, 1.0)],
            cov,
        );
    }
}

#[test]
fn type_two_keeps_the_complete_adjustment_in_either_order() {
    // R QR on the two h indicators, the first raw slope and the sum of
    // the slopes minus the known shift. Adding g gives one new direction.
    for (cov, expected) in [
        ("x", 0.1230186516785514),
        ("xm", 0.0052807486677713),
        ("xh", 0.0052807486722442),
    ] {
        for design in [format!("g*h g*{cov} g h"), format!("g*h h g*{cov} g")] {
            let tables = crate::common::run_on(
                DATA,
                &format!(
                    "UNIANOVA y1 BY g h WITH {cov} /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2)
                     /PRINT=PARAMETER /DESIGN={design}."
                ),
            );
            check_sequential_ss(&tables, "II", &[("g", expected, 1.0)], &design);
            assert_eq!(value(&tables, BETWEEN, "Error", "df"), 8.0);
            for alias in ["[g=1]", "[g=2]", "[h=1]", "[h=2]"] {
                assert_eq!(
                    value(&tables, ESTIMATES, &format!("{alias} (redundant)"), "B"),
                    0.0
                );
            }
        }
    }
}

#[test]
fn type_two_rows_and_cross_products_use_the_same_added_direction() {
    // Project the first group indicator off the nuisance design in R.
    // Its products with the two responses give H and with each cell give L.
    for (cov, weights, r, h11, h12, h22) in [
        (
            "x",
            false,
            1.281513064626282,
            0.1230186516785514,
            -0.360794659421108,
            1.05815487725333,
        ),
        (
            "xm",
            false,
            165328.162754654,
            0.00528074866777,
            0.0681083514784,
            0.878426115868,
        ),
        (
            "xm",
            true,
            163548.943987223,
            0.127094148798429,
            -0.395926775530302,
            1.23340069597106,
        ),
    ] {
        let (weight, reg) = if weights {
            (
                "COMPUTE freq=1.2+MOD($CASENUM,3).
COMPUTE rw=.5+.25*MOD($CASENUM,5).
WEIGHT BY freq.",
                "/REGWGT=rw",
            )
        } else {
            ("", "")
        };
        for design in [format!("g*h g*{cov} g h"), format!("g*h h g*{cov} g")] {
            let t = crate::common::run_on(
                DATA,
                &format!(
                    "{weight}
GLM y1 y2 BY g h WITH {cov} {reg} /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2)
 /PRINT=TEST(LMATRIX SSCP) /DESIGN={design}."
                ),
            );
            let title = "Contrast Coefficients (L' Matrix): g";
            let l = |row| value(&t, title, row, "L1");
            let g = l("[g=1] (redundant)");
            assert_eq!(
                t.iter()
                    .find(|table| table.title == title)
                    .unwrap()
                    .column_titles()
                    .len(),
                2
            );
            same(l("[g=2] (redundant)") / g, -1.0, "group contrast");
            for (row, want) in [
                ("[g=1] * [h=1]", r),
                ("[g=1] * [h=2]", 1.0 - r),
                ("[g=2] * [h=1]", -r),
                ("[g=2] * [h=2]", r - 1.0),
            ] {
                same(l(row) / g, want, row);
            }
            assert_eq!(l("[h=2] (redundant)"), 0.0);
            assert_eq!(l(&format!("[g=1] * {cov}")), 0.0);
            let h = |row, col| value(&t, "Between-Subjects SSCP Matrix", row, col);
            same(h("Hypothesis / g / y1", "y1"), h11, "H11");
            same(h("Hypothesis / g / y1", "y2"), h12, "H12");
            same(h("Hypothesis / g / y2", "y2"), h22, "H22");
        }
    }
}

#[test]
fn type_two_without_the_cell_term_prints_one_estimable_contrast() {
    let t = crate::common::run_on(
        DATA,
        "UNIANOVA y1 BY g h WITH xm /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2)
         /PRINT=TEST(LMATRIX) /DESIGN=g*xm g h.",
    );
    let title = "Contrast Coefficients (L' Matrix): g";
    let l = |row| value(&t, title, row, "L1");
    // G1 + G2 = H1 + H2, with both H coefficients zero after adjustment.
    same(l("[g=1]"), -l("[g=2]"), "estimability");
    assert_eq!(l("[h=1]"), 0.0);
    assert_eq!(l("[h=2] (redundant)"), 0.0);
    assert_eq!(
        t.iter()
            .find(|table| table.title == title)
            .unwrap()
            .column_titles()
            .len(),
        2
    );
}

#[test]
fn type_two_adjusts_for_both_margins_after_cell_slopes() {
    // R QR on the three independent margins, their products with x,
    // and one raw cell slope gives rank seven before the cells and eight after.
    for design in ["g*h g*h*xm g h", "g*h g*h*xm h g", "g*h g h g*h*xm"] {
        let t = crate::common::run_on(
            DATA,
            &format!(
                "UNIANOVA y1 BY g h WITH xm /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2)
                 /PRINT=TEST(LMATRIX) /DESIGN={design}."
            ),
        );
        check_sequential_ss(&t, "II", &[("g * h", 0.01018820880808935, 1.0)], design);
        let l = |row| value(&t, "Contrast Coefficients (L' Matrix): g * h", row, "L1");
        let a = l("[g=1] * [h=1]");
        same(l("[g=1] * [h=2]"), -a, "first row");
        same(l("[g=2] * [h=1]"), -a, "first column");
        same(l("[g=2] * [h=2]"), a, "opposite cell");
    }
}

#[test]
fn type_two_cell_slopes_stay_raw_when_neither_fit_contains_cells() {
    // At this EPS the last group direction survives. R QR gives the
    // fraction of its squared norm contributed by the first h level.
    for design in ["g*h g*h*xm g h", "g*h h g*h*xm g"] {
        let t = crate::common::run_on(
            DATA,
            &format!(
                "UNIANOVA y1 BY g h WITH xm /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2)
                 /CRITERIA=EPS(1E-14) /PRINT=TEST(LMATRIX) /DESIGN={design}."
            ),
        );
        check_sequential_ss(&t, "II", &[("g", 0.07637394410488818, 1.0)], design);
        let l = |row| value(&t, "Contrast Coefficients (L' Matrix): g", row, "L1");
        let g = l("[g=1] (redundant)");
        let r = 0.1164770051741255;
        same(l("[g=1] * [h=1]") / g, r, "first cell");
        same(l("[g=1] * [h=2]") / g, 1.0 - r, "second cell");
        same(l("[g=2] * [h=1]") / g, -r, "third cell");
        same(l("[g=2] * [h=2]") / g, r - 1.0, "last cell");
    }
}

#[test]
fn type_two_includes_the_unswept_adjustment_coefficient() {
    // a loses its pivot after x, but a = 10000*x + z still holds for L.
    // R gives the residual SS of z after the intercept and x as 3.16336.
    let t = crate::common::run_on(
        DATA,
        "COMPUTE z=g-1.
         COMPUTE a=10000*x+z.
         UNIANOVA y1 WITH x a z /METHOD=SSTYPE(2) /PRINT=TEST(LMATRIX) /DESIGN=z x a.",
    );
    let l = |row| value(&t, "Contrast Coefficients (L' Matrix): z", row, "L1");
    assert_eq!(l("x"), 0.0);
    same(l("z"), 3.163360689502202, "residual SS of z");
    same(l("a (redundant)"), l("z"), "alias identity");
    check_sequential_ss(&t, "II", &[("z", 0.3401489836440739, 1.0)], "partial z");
    assert!(
        !t.iter()
            .any(|table| table.title == "Contrast Coefficients (L' Matrix): x")
    );
}

#[test]
fn type_two_keeps_the_raw_slope_limit() {
    for design in ["g*h g*xs g h", "g*h h g*xs g"] {
        let t = crate::common::run_on(
            DATA,
            &format!(
                "UNIANOVA y1 BY g h WITH xs /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2)
                 /PRINT=PARAMETER TEST(LMATRIX) /DESIGN={design}."
            ),
        );
        assert_eq!(value(&t, BETWEEN, "Error", "df"), 10.0);
        for j in [1, 2] {
            let label = format!("[g={j}] * xs (redundant)");
            assert_eq!(value(&t, ESTIMATES, &label, "B"), 0.0);
        }
        assert!(
            !t.iter()
                .any(|table| table.title == "Contrast Coefficients (L' Matrix): g")
        );
    }
}

#[test]
fn type_two_partial_rows_reach_robust_and_random_tests() {
    // For the unit vector q along the added direction, the coefficient is
    // the squared length of q' times the four cell indicators (R QR).
    for (cov, expected) in [("x", 2.915875127998067), ("xm", 2.265861375091317)] {
        let run = |option| {
            crate::common::run_on(
                DATA,
                &format!(
                    "UNIANOVA y1 BY g h WITH {cov} /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2)
                     /{option} /DESIGN=g*h g*{cov} g h."
                ),
            )
        };
        let t = run("RANDOM=h");
        same(
            value(&t, "Expected Mean Squares", "g", "Var(g * h)"),
            expected,
            "random cell component",
        );
        let t = run("ROBUST=HC3");
        let title = "Robust Tests of Between-Subjects Effects";
        assert_eq!(value(&t, title, "g", "Hypothesis df"), 1.0);
        if cov == "x" {
            same(value(&t, title, "g", "F"), 0.08587846969912011, "HC3");
        }
    }
}

#[test]
fn shifted_interaction_uses_only_the_slopes_retained_at_the_raw_scale() {
    // At this shift R retains the intercept and the first raw slope. The second slope
    // and both factor columns are redundant at the established rank tolerance.
    let tables = crate::common::run_on(
        DATA,
        "UNIANOVA y1 BY g WITH xs /METHOD=SSTYPE(1) /DESIGN=g*xs g.",
    );
    check_sequential_ss(
        &tables,
        "I",
        &[
            ("g * xs", 0.136_401_431_113_769_8, 1.0),
            ("g", 0.0, 0.0),
            ("Error", 12.38991999745766, 12.0),
        ],
        "xs",
    );
}

fn check_sequential_ss(tables: &[Table], kind: &str, expected: &[(&str, f64, f64)], what: &str) {
    let column = format!("Type {kind} Sum of Squares");
    for &(row, ss, df) in expected {
        same(
            value(tables, BETWEEN, row, &column),
            ss,
            &format!("{what}: {row} SS"),
        );
        assert_eq!(value(tables, BETWEEN, row, "df"), df, "{what}: {row} df");
    }
}

fn with_random_group(command: &str) -> Vec<Table> {
    crate::common::run_on(
        &format!("{DATA}COMPUTE r = MOD($CASENUM - 1, 3) + 1.\n"),
        command,
    )
}

#[test]
fn type_one_mixed_tests_both_slopes_then_the_group() {
    // R profile REML, Wald test of L from the ordinary design. A sequential GLS
    // projection would weight the earlier effects by the fitted covariance as well.
    for (cov, interaction, group, denominator) in [
        ("x", 2.215142746, 0.000355373355, 8.309530884),
        ("xm", 2.131583603, 0.190354569, 8.264305233),
        ("xh", 2.131583580, 0.190354566, 8.264305168),
    ] {
        let tables = with_random_group(&format!(
            "MIXED y1 BY g WITH {cov} /FIXED=g*{cov} g | SSTYPE(1)
             /RANDOM=INTERCEPT | SUBJECT(r) /METHOD=REML."
        ));
        let test = |row, col| value(&tables, "Type I Tests of Fixed Effects", row, col);
        let label = format!("g * {cov}");
        assert_eq!(test(&label, "Numerator df"), 2.0);
        assert_eq!(test("g", "Numerator df"), 1.0);
        close(
            test(&label, "Denominator df"),
            denominator,
            1e-7,
            "Satterthwaite df",
        );
        close(test(&label, "F"), interaction, 1e-7, &label);
        close(test("g", "F"), group, 1e-7, "F of g");
    }
}

#[test]
fn type_one_random_coefficients_follow_the_sequential_projections() {
    // R: trace(R' (P_after - P_before) R) / df with R the three indicators of r.
    for (cov, interaction, group) in [
        ("x", 0.2559646895, 0.0105644678),
        ("xm", 0.2308221776, 0.0608494915),
        ("xh", 0.2308221776, 0.0608494915),
    ] {
        let tables = with_random_group(&format!(
            "UNIANOVA y1 BY g r WITH {cov} /RANDOM=r /METHOD=SSTYPE(1) /DESIGN=g*{cov} g r."
        ));
        let ems = |row| value(&tables, "Expected Mean Squares", row, "Var(r)");
        let label = format!("g * {cov}");
        close(ems(&label), interaction, 1e-8, &label);
        close(ems("g"), group, 1e-8, "EMS of g");
        close(ems("r"), 4.3816102195, 1e-8, "EMS of r");
    }
}

#[test]
fn type_one_varcomp_keeps_the_interaction_and_the_variance_estimates() {
    for (cov, interaction, group, coefficient) in [
        ("x", 3.2167512649, 0.000509259934, 0.2559646895),
        ("xm", 3.1040380561, 0.1132224688, 0.2308221776),
        ("xh", 3.1040380561, 0.1132224688, 0.2308221776),
    ] {
        let tables = with_random_group(&format!(
            "VARCOMP y1 BY g r WITH {cov} /RANDOM=r /METHOD=SSTYPE(1) /DESIGN=g*{cov} g r /PRINT=SS EMS."
        ));
        let var = |row| value(&tables, "Variance Estimates", row, "Estimate");
        close(var("Var(r)"), 0.1191225212, 1e-8, "Var(r)");
        close(var("Var(Error)"), 0.8265163991, 1e-8, "Var(Error)");
        let ss = |row| value(&tables, "ANOVA", row, "Type I Sum of Squares");
        let label = format!("g * {cov}");
        assert_eq!(value(&tables, "ANOVA", &label, "df"), 2.0);
        close(ss(&label), interaction, 1e-8, &label);
        close(ss("g"), group, 1e-8, "SS of g");
        let ems = value(
            &tables,
            "Expected Mean Squares",
            &label,
            "Variance Component / Var(r)",
        );
        close(ems, coefficient, 1e-8, "interaction EMS");
    }
}

#[test]
fn printed_rows_test_the_raw_slopes_and_the_later_group() {
    for (cov, scale, shift) in [("x", 1.0, 0.0), ("xm", 1.0, 1e6), ("xh", 100.0, 1e6)] {
        let tables = with_random_group(&format!(
            "GLM y1 BY g WITH {cov} /METHOD=SSTYPE(1) /PRINT=TEST(LMATRIX) /DESIGN=g*{cov} g.
             MIXED y1 BY g WITH {cov} /FIXED=g*{cov} g | SSTYPE(1)
             /RANDOM=INTERCEPT | SUBJECT(r) /PRINT=LMATRIX SOLUTION COVB."
        ));
        let slope = format!("[g=1] * {cov}");
        for (prefix, redundant) in [
            ("Contrast Coefficients (L' Matrix): ", "[g=2] (redundant)"),
            ("Estimable Function for ", "[g=2]"),
        ] {
            let interaction = format!("{prefix}g * {cov}");
            let group = format!("{prefix}g");
            // The lengths of L applied to a group indicator and to a common slope
            // are invariant under orthogonal rotation of the two test rows.
            let (mut indicator, mut common) = (0.0_f64, 0.0_f64);
            for col in ["L1", "L2"] {
                let l = |row| value(&tables, &interaction, row, col);
                assert_eq!(l("Intercept"), 0.0);
                indicator = indicator.hypot(l("[g=1]"));
                common = common.hypot(l(&slope) + l(&format!("[g=2] * {cov}")));
            }
            let (g, x) = if shift == 0.0 {
                (19.302968472148, 68.684904024220)
            } else {
                (4545705.6938912, 3030483.1776)
            };
            same(indicator, g * scale, "raw group indicator");
            close(common, x * scale * scale, 1e-8, "common slope");
            assert_eq!(value(&tables, &group, &slope, "L1"), 0.0);
            let first = value(&tables, &group, "[g=1]", "L1");
            assert!(first > 0.0, "{group} at {cov}");
            close(
                value(&tables, &group, redundant, "L1"),
                -first,
                1e-8,
                "group contrast",
            );
        }
        let estimate = |row, col| value(&tables, "Estimates of Fixed Effects", row, col);
        close(
            estimate(&slope, "Estimate"),
            0.251218528 / scale,
            1e-6,
            "slope",
        );
        close(
            estimate("[g=1]", "Estimate"),
            0.018400153 - shift * 0.086968894,
            1e-6,
            "group",
        );
        let se = estimate("[g=1]", "Std. Error");
        same(
            value(
                &tables,
                "Covariance Matrix for Estimates of Fixed Effects",
                "[g=1]",
                "[g=1]",
            ),
            se * se,
            "variance of group",
        );
    }
}

#[test]
fn type_two_prints_the_group_after_the_slopes_and_the_slopes_after_the_group() {
    for (cov, scale, group) in [
        ("x", 1.0, 0.883516767481),
        ("xm", 1.0, 1.0),
        ("xh", 100.0, 1.0),
    ] {
        let tables = crate::common::run_on(
            DATA,
            &format!(
                "UNIANOVA y1 BY g WITH {cov} /METHOD=SSTYPE(2) /PRINT=TEST(LMATRIX) /DESIGN=g*{cov} g."
            ),
        );
        let interaction = format!("Contrast Coefficients (L' Matrix): g * {cov}");
        let factor = "Contrast Coefficients (L' Matrix): g";
        let slope = format!("[g=1] * {cov}");
        same(
            value(&tables, &interaction, &slope, "L1"),
            35.38 * scale * scale,
            "within-group SS",
        );
        assert_eq!(value(&tables, &interaction, "[g=1]", "L1"), 0.0);
        assert_eq!(value(&tables, factor, &slope, "L1"), 0.0);
        same(value(&tables, factor, "[g=1]", "L1"), group, "group");
        same(
            value(&tables, factor, "[g=2] (redundant)", "L1"),
            -group,
            "redundant group",
        );
    }
}

#[test]
fn random_type_two_keeps_the_cell_component_in_each_term_order() {
    // R QR on the expanded cases with regression weights. The adjusted group
    // direction is orthogonal to h, but its projection onto the cells is nonzero.
    for (setup, option, cells, error) in [
        ("", "", 2.265861375091318, -1.33479308097745),
        (
            "COMPUTE freq=1.2+MOD($CASENUM,3).\nWEIGHT BY freq.\nCOMPUTE rw=0.5+MOD($CASENUM,5)*0.25.\n",
            "/REGWGT=rw",
            4.529694823036432,
            -1.00424058390915,
        ),
    ] {
        for cov in ["xm", "xh"] {
            for design in ["g*h g*Z g h", "g*h h g*Z g", "g g*Z h g*h"] {
                let t = crate::common::run_on(
                    &format!("{DATA}{setup}"),
                    &format!(
                        "UNIANOVA y1 BY g h WITH {cov} {option} /INTERCEPT=EXCLUDE
                    /METHOD=SSTYPE(2) /RANDOM=h /DESIGN={}.",
                        design.replace('Z', cov)
                    ),
                );
                let ems = |col| value(&t, "Expected Mean Squares", "g", col);
                assert_eq!(ems("Var(h)"), 0.0, "{design} {cov}");
                same(ems("Var(g * h)"), cells, design);
                crate::common::near(
                    value(&t, BETWEEN, "g / Error", "Mean Square"),
                    error,
                    design,
                );
            }
        }
    }
}

#[test]
fn random_type_one_slopes_after_the_group_use_the_within_group_variation() {
    // With g already fitted, the projection onto the interaction is unchanged
    // by a common covariate shift. R uses the two within-group slope directions.
    for cov in ["x", "xm", "xh"] {
        let t = crate::common::run_on(
            DATA,
            &format!(
                "GLM y1 BY g h WITH {cov} /INTERCEPT=EXCLUDE
            /METHOD=SSTYPE(1) /RANDOM=h /DESIGN=g g*{cov} h g*h."
            ),
        );
        let label = format!("g * {cov}");
        for col in ["Var(h)", "Var(g * h)"] {
            same(
                value(&t, "Expected Mean Squares", &label, col),
                2.56939699549,
                col,
            );
        }
        same(
            value(&t, "Expected Mean Squares", "g", "Var(h)"),
            3.57777777777778,
            "g",
        );
        same(
            value(&t, BETWEEN, &format!("{label} / Error"), "Mean Square"),
            2.27373036288,
            "slope denominator",
        );
    }
}

#[test]
fn hc_effects_use_the_partial_direction_and_per_replica_leverage() {
    // R QR on four cells and two slopes. Replicate by rounded frequency
    // before scaling each row by the square root of its regression weight.
    let weighted = "COMPUTE freq=1.2+MOD($CASENUM,3).
                    COMPUTE rw=.5+.25*MOD($CASENUM,5).
                    WEIGHT BY freq.";
    let title = "Robust Tests of Between-Subjects Effects";
    for (cov, setup, reg, df, expected) in [
        (
            "xm",
            "",
            "",
            8.0,
            [
                0.03031466819104173,
                0.01732266753773813,
                0.01402421777933001,
                0.001379119865624684,
                0.0006702289301420993,
            ],
        ),
        (
            "xh",
            weighted,
            "/REGWGT=rw",
            23.0,
            [
                0.7881833884144238,
                0.6251109632252326,
                0.6082203585672196,
                0.4592208554090542,
                0.5287854228192551,
            ],
        ),
    ] {
        for design in ["g*h g*z g h", "g*h h g*z g", "g g*z h g*h"] {
            let design = design.replace('z', cov);
            for (hc, want) in expected.into_iter().enumerate() {
                let t = crate::common::run_on(
                    DATA,
                    &format!(
                        "{setup}
                         UNIANOVA y1 BY g h WITH {cov} {reg} /INTERCEPT=EXCLUDE
                         /METHOD=SSTYPE(2) /ROBUST=HC{hc} /DESIGN={design}."
                    ),
                );
                assert_eq!(value(&t, title, "g", "Hypothesis df"), 1.0);
                assert_eq!(value(&t, title, "g", "Error df"), df);
                same(
                    value(&t, title, "g", "F"),
                    want,
                    &format!("HC{hc} {design}"),
                );
            }
        }
    }
}

#[test]
fn hc_simple_and_raw_parameters_use_their_own_origins() {
    // R QR with the known shift removed, then evaluate the contrast at
    // the mean of x and the first cell intercept at the raw origin.
    let t = crate::common::run_on(
        DATA,
        "GLM y1 BY g h WITH xm /INTERCEPT=EXCLUDE /ROBUST
         /CONTRAST(g)=SIMPLE(2) /DESIGN=g*h g*xm g h.",
    );
    let row = "Level 1 vs. Level 2 / Std. Error";
    same(
        value(&t, "Contrast Results (K Matrix)", row, "y1"),
        0.5348772990232739,
        "SE",
    );
    same(
        value(&t, "Robust Contrast Results (K Matrix)", row, "y1"),
        1.146364255704689,
        "HC3 SE",
    );
    same(
        value(&t, "Test Results", "Contrast", "F"),
        0.7742973326619185,
        "F",
    );
    same(
        value(&t, "Robust Test Results", "Contrast", "F"),
        0.1685663268740245,
        "HC3 F",
    );
    let parameter = |row, col| value(&t, "Robust Parameter Estimates", row, col);
    same(parameter("[g=1] * [h=1]", "B"), -464210.077873243, "cell B");
    same(
        parameter("[g=1] * [h=1]", "Robust Std. Error"),
        820383.760621532,
        "cell SE",
    );
    same(
        parameter("[g=1] * xm", "Robust Std. Error"),
        0.8203819966663111,
        "slope SE",
    );
    assert_eq!(parameter("[g=1] (redundant)", "B"), 0.0);
}

#[test]
fn hc_direct_rows_reproduce_the_group_test_with_aliased_parameters() {
    // The automatic g row in the original coordinates, including its
    // coefficients on the cell indicators. R gives the same one-df test.
    let t = crate::common::run_on(
        DATA,
        "UNIANOVA y1 BY g h WITH xm /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2) /ROBUST=HC3
         /LMATRIX=g 1 -1 g*h 165328.16275340962 -165327.16275340962 -165328.16275340962 165327.16275340962
         /DESIGN=g*h h g*xm g.",
    );
    same(
        value(&t, "Test Results", "Contrast", "Sum of Squares"),
        0.005280748667517451,
        "SS",
    );
    same(
        value(&t, "Robust Test Results", "Contrast", "F"),
        0.001379119865557073,
        "HC3 F",
    );
}

#[test]
fn finite_response_projections_survive_extreme_units() {
    // R sequential sums on a and b, with both fitted directions retained.
    let data = "DATA LIST FREE /a b y.
BEGIN DATA
1 1 4
2 1 6
3 2 3
4 4 7
5 7 11
6 6 8
END DATA.\n";
    for w in [1.0, 1e200, 1e-200] {
        let tables = crate::common::run_on(
            data,
            &format!(
                "COMPUTE w={w:E}.
                 COMPUTE z=2*b.
                 UNIANOVA y WITH a b z /REGWGT=w /METHOD=SSTYPE(1) /DESIGN=a b z."
            ),
        );
        assert_eq!(value(&tables, BETWEEN, "Corrected Model", "df"), 2.0);
        assert_eq!(value(&tables, BETWEEN, "z", "df"), 0.0);
        for (term, ss) in [
            ("b", 12.071428571428575),
            ("Corrected Model", 33.8),
            ("Error", 7.7),
        ] {
            same(
                value(&tables, BETWEEN, term, "Type I Sum of Squares") / w,
                ss,
                term,
            );
        }
    }
    for (x, y) in [("1E72", "1E95"), ("1E-72", "1E-98")] {
        let tables = crate::common::run_on(
            data,
            &format!(
                "COMPUTE x=a*{x}.
                 COMPUTE z=b*{x}.
                 COMPUTE u=y*{y}.
                 UNIANOVA u WITH x z /METHOD=SSTYPE(1) /DESIGN=x z."
            ),
        );
        for (term, ss) in [
            ("x", 21.72857142857141),
            ("z", 12.071428571428575),
            ("Corrected Model", 33.8),
            ("Error", 7.7),
        ] {
            let actual = value(&tables, BETWEEN, term, "Type I Sum of Squares");
            same(actual / y.parse::<f64>().unwrap().powi(2), ss, term);
        }
    }
}

const CONTRAST_DATA: &str = "DATA LIST FREE /x e.
BEGIN DATA
0 -1
0 1
2 -1
2 1
END DATA.
COMPUTE y=9+0.1*e.\n";

#[test]
fn reciprocal_contrast_units_keep_inference_and_restore_each_square() {
    // R lm(y ~ x) gives intercept 9, SE .1 and residual SS .04 on 2 df.
    let p = 0.0001234339324580904;
    for (l, m) in [
        (2.1, 1.0_f64),
        (2.1e154, 1e-154),
        (2.1e-154, 1e154),
        (2.1e300, 1e-300),
        (2.1e-300, 1e300),
    ] {
        let (engine, t) = crate::common::engine_run_on(
            CONTRAST_DATA,
            &format!(
                "GLM y e WITH x /LMATRIX=INTERCEPT {l:E} /MMATRIX='rescaled' ALL {m:E} 0
                 /PRINT=ETASQ OPOWER TEST(MMATRIX) /DESIGN=x."
            ),
        );
        let k = crate::common::find(&t, "Contrast Results (K Matrix)");
        let printed = crate::common::find(&t, "Transformation Coefficients (M Matrix)");
        assert_eq!(printed.rows[0][1], Cell::Number(m));
        let margin = 4.302652729749462 * 0.21;
        let expected = [18.9, 0.0, 18.9, 0.21, p, 18.9 - margin, 18.9 + margin];
        for (row, want) in expected.into_iter().enumerate() {
            same(crate::common::num(&k.rows[row][2]), want, "contrast");
        }
        let uni = "Univariate Test Results";
        let mv = "Multivariate Test Results";
        for (table, row) in [
            (uni, "Contrast / rescaled"),
            (mv, "Pillai's Trace"),
            (mv, "Wilks' Lambda"),
            (mv, "Hotelling's Trace"),
            (mv, "Roy's Largest Root"),
        ] {
            for (column, expected) in [
                ("F", 8100.0),
                ("Sig.", p),
                ("Partial Eta Squared", 4050.0 / 4051.0),
                ("Noncent. Parameter", 8100.0),
                ("Observed Power", 1.0),
            ] {
                same(value(&t, table, row, column), expected, column);
            }
        }
        let u = crate::common::find(&t, uni);
        let mut lost = false;
        for (i, ss, df) in [(0, 162.0, 1.0), (1, 0.04, 2.0)] {
            assert_eq!(u.rows[i][3], Cell::Number(df));
            for (j, want) in [(2, ss * m * m), (4, (ss / df) * m * m)] {
                if want == 0.0 || !want.is_finite() {
                    lost = true;
                    assert_eq!(u.rows[i][j], Cell::Empty);
                } else {
                    same(crate::common::num(&u.rows[i][j]), want, "restored squares");
                }
            }
        }
        assert_eq!(engine.warnings().iter().any(|w| w.contains("range")), lost);
    }
}

#[test]
fn contrast_units_scale_the_null_and_keep_dependent_rows() {
    // Both rows test the mean at zero against 8.8. The t ratio is 2.
    let t = crate::common::run_on(
        CONTRAST_DATA,
        "GLM y e WITH x /LMATRIX=INTERCEPT 1E200; INTERCEPT 1E-200
         /MMATRIX='large' ALL 1E100 0; 'small' ALL 1E-100 0
         /KMATRIX=8.8E300 8.8E100; 8.8E-100 8.8E-300 /PRINT=ETASQ OPOWER /DESIGN=x.",
    );
    let k = crate::common::find(&t, "Contrast Results (K Matrix)");
    for (r, c, unit) in [(0, 2, 1e300), (0, 3, 1e100), (7, 2, 1e-100), (7, 3, 1e-300)] {
        for (i, expected) in [9.0, 8.8, 0.2, 0.1].into_iter().enumerate() {
            same(
                crate::common::num(&k.rows[r + i][c]),
                expected * unit,
                "L B M - K",
            );
        }
    }
    for row in ["Contrast / large", "Contrast / small"] {
        let u = "Univariate Test Results";
        same(value(&t, u, row, "F"), 4.0, row);
        same(value(&t, u, row, "df"), 1.0, row);
        // For F(1,2), the noncentral CDF at the critical value is
        // .95 times exp(-lambda * (1 - .95^2) / 2).
        same(
            value(&t, u, row, "Observed Power"),
            1.0 - 0.95 * (-0.195_f64).exp(),
            row,
        );
    }
    same(
        value(&t, "Multivariate Test Results", "Wilks' Lambda", "F"),
        4.0,
        "F",
    );
}

#[test]
fn contrast_columns_with_opposite_units_keep_both_error_directions() {
    // Orthogonal residuals give diagonal E=(.04, 4) and one nonzero
    // root of 2*(9^2/.04 + 1/4) before changing the response units.
    let t = crate::common::run_on(
        &format!("{CONTRAST_DATA}COMPUTE z=1+e*(x-1).\n"),
        "GLM y z WITH x /LMATRIX=INTERCEPT 1
         /MMATRIX='a' ALL 1E-200 0; 'b' ALL 0 1E200 /DESIGN=x.",
    );
    let mv = crate::common::find(&t, "Multivariate Test Results");
    for row in &mv.rows {
        same(crate::common::num(&row[2]), 2025.25, "joint F");
        assert_eq!(row[3], Cell::Number(2.0));
        assert_eq!(row[4], Cell::Number(1.0));
    }
}

#[test]
fn contrast_multiple_roots_keep_small_and_large_f() {
    // At x=0 and x=2 the two fitted means have L G L' = I/2 and E = 4 I.
    // For equal targets k both roots are r = k^2 / 2.
    for k in [0.0_f64, 1e-12, 1e-150, 1e-155, 1e12, 1e150] {
        let (mv, warned) = two_roots(k, k);
        let r = k * k / 2.0;
        for (i, f, df) in [
            (0, r, [4.0, 4.0]),
            (1, r / 2.0, [4.0, 2.0]),
            (3, r, [2.0, 2.0]),
        ] {
            let row = &mv.rows[i];
            same(crate::common::num(&row[2]), f, "F");
            assert_eq!(row[3..5], df.map(Cell::Number));
            same(crate::common::num(&row[6]), r / (1.0 + r), "eta");
            same(crate::common::num(&row[7]), r * df[1], "noncentrality");
            if k == 0.0 {
                assert_eq!(row[5], Cell::Number(1.0));
            }
        }
        same(crate::common::num(&mv.rows[2][1]), 2.0 * r, "Hotelling");
        assert_eq!(
            mv.rows[2][2..6],
            [Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty]
        );
        assert_eq!(warned, k == 1e150);
    }
}

fn two_roots(a: f64, b: f64) -> (Table, bool) {
    let (engine, t) = crate::common::engine_run_on(
        &format!("{CONTRAST_DATA}COMPUTE v=e*(x-1).\n"),
        &format!(
            "GLM e v WITH x /LMATRIX=INTERCEPT 1; INTERCEPT 1 x 2
             /KMATRIX={a:E} 0; 0 {b:E} /PRINT=ETASQ OPOWER /DESIGN=x."
        ),
    );
    (
        crate::common::find(&t, "Multivariate Test Results").clone(),
        engine.warnings().iter().any(|w| w.contains("range")),
    )
}

#[test]
fn contrast_multiple_roots_keep_bounded_statistics_when_f_is_out_of_range() {
    for (k, i, expected) in [(1e-200, 1, 1.0), (1e200, 0, 2.0)] {
        let (mv, warned) = two_roots(k, k);
        assert!(warned);
        assert_eq!(mv.rows[i][1], Cell::Number(expected));
        assert_eq!(mv.rows[1 - i][1], Cell::Empty);
        for row in &mv.rows {
            assert_eq!(row[2], Cell::Empty);
            assert_eq!(row[5], Cell::Empty);
            assert_eq!(row[7..], [Cell::Empty, Cell::Empty]);
        }
    }
    // For F(4,2) the upper tail is (1 + 4F)/(1 + 2F)^2.
    let (mv, warned) = two_roots(2e154, 2e154);
    assert!(warned);
    let wilks = &mv.rows[1];
    assert_eq!(wilks[1], Cell::Empty);
    same(crate::common::num(&wilks[2]), 1e308, "Wilks F");
    same(crate::common::num(&wilks[5]), 1e-308, "Wilks p");
    assert_eq!(wilks[6], Cell::Number(1.0));
}

#[test]
fn contrast_multiple_unequal_roots_use_both_directions() {
    // Roots 1/2 and 8 give Wilks = 2/27 and Pillai = 1/3 + 8/9.
    for (a, b) in [(1.0, 4.0), (4.0, 1.0)] {
        let (mv, warned) = two_roots(a, b);
        assert!(!warned);
        for (row, value) in mv.rows.iter().zip([11.0 / 9.0, 2.0 / 27.0, 8.5, 8.0]) {
            same(crate::common::num(&row[1]), value, "statistic");
        }
        same(crate::common::num(&mv.rows[0][2]), 11.0 / 7.0, "Pillai F");
        same(
            crate::common::num(&mv.rows[1][2]),
            (13.5_f64.sqrt() - 1.0) / 2.0,
            "Wilks F",
        );
    }
    // The larger root contributes one to Pillai. The other contributes 1/3.
    for (a, b) in [(1e200, 1.0), (1.0, 1e200)] {
        let (mv, warned) = two_roots(a, b);
        assert!(warned);
        same(crate::common::num(&mv.rows[0][1]), 4.0 / 3.0, "Pillai");
        same(crate::common::num(&mv.rows[0][2]), 2.0, "Pillai F");
        same(
            crate::common::num(&mv.rows[1][2]),
            3.0_f64.sqrt() * 2.5e199,
            "Wilks F",
        );
    }
}

#[test]
fn contrast_independent_blocks_keep_their_own_root_units() {
    // The two fitted means have L G L' = 5e-401 I. With E = 4 I the
    // roots are 5e799 and 1/2, even if a response is repeated.
    let data = format!("{CONTRAST_DATA}COMPUTE v=e*(x-1).\nCOMPUTE z=e.\n");
    for (responses, k) in [
        ("e v", "1E200 0; 0 1E-200"),
        ("e v", "1E-200 0; 0 1E200"),
        ("e v z", "1E200 0 1E200; 0 1E-200 0"),
        ("e v z", "1E-200 0 1E-200; 0 1E200 0"),
    ] {
        let (engine, t) = crate::common::engine_run_on(
            &data,
            &format!(
                "GLM {responses} WITH x /LMATRIX=INTERCEPT 1E-200; INTERCEPT 1E-200 x 2E-200
                      /KMATRIX={k} /PRINT=ETASQ OPOWER /DESIGN=x."
            ),
        );
        let mv = crate::common::find(&t, "Multivariate Test Results");
        let p = &mv.rows[0];
        same(crate::common::num(&p[1]), 4.0 / 3.0, "Pillai");
        same(crate::common::num(&p[2]), 2.0, "F");
        assert_eq!(p[3..5], [Cell::Number(4.0), Cell::Number(4.0)]);
        same(crate::common::num(&p[5]), 7.0 / 27.0, "p");
        same(crate::common::num(&p[6]), 2.0 / 3.0, "eta");
        same(crate::common::num(&p[7]), 8.0, "noncentrality");
        for row in &mv.rows[1..] {
            assert_eq!(row[1..3], [Cell::Empty, Cell::Empty]);
            assert_eq!(row[5], Cell::Empty);
        }
        assert!(engine.warnings().iter().any(|w| w.contains("range")));
    }
}

#[test]
fn contrast_coupled_directions_warn_if_a_diagonal_is_lost() {
    // Either an H or an E cross-product prevents separate scaling.
    for (response, k) in [
        ("e*(x-1)", "1E200 1E-200; 0 1E-200"),
        ("e*x", "1E200 0; 0 1E-200"),
    ] {
        let (engine, t) = crate::common::engine_run_on(
            &format!("{CONTRAST_DATA}COMPUTE v={response}.\n"),
            &format!(
                "GLM e v WITH x /LMATRIX=INTERCEPT 1E-200; INTERCEPT 1E-200 x 2E-200
                      /KMATRIX={k} /PRINT=ETASQ /DESIGN=x."
            ),
        );
        let mv = crate::common::find(&t, "Multivariate Test Results");
        for row in &mv.rows[..2] {
            assert_eq!(row[1..3], [Cell::Empty, Cell::Empty]);
            assert_eq!(row[3], Cell::Number(4.0));
            assert_eq!(row[5], Cell::Empty);
        }
        assert_eq!(mv.rows[3][6], Cell::Number(1.0));
        assert!(engine.warnings().iter().any(|w| w.contains("range")));
    }
}

#[test]
fn contrast_joint_test_survives_one_underflowed_hypothesis() {
    // E = 4 I and H = 2 K' K. The single nonzero root rounds to 1/2.
    let data = format!("{CONTRAST_DATA}COMPUTE v=e*(x-1).\n");
    for (k, small) in [("0 1", None), ("1E-200 1", Some(0)), ("1 1E-200", Some(1))] {
        let (engine, t) = crate::common::engine_run_on(
            &data,
            &format!("GLM e v WITH x /LMATRIX=INTERCEPT 1 /KMATRIX={k} /PRINT=ETASQ /DESIGN=x."),
        );
        let mv = crate::common::find(&t, "Multivariate Test Results");
        for (row, expected) in mv.rows.iter().zip([1.0 / 3.0, 2.0 / 3.0, 0.5, 0.5]) {
            same(crate::common::num(&row[1]), expected, "statistic");
            same(crate::common::num(&row[2]), 0.25, "joint F");
            assert_eq!(row[3..5], [Cell::Number(2.0), Cell::Number(1.0)]);
            same(crate::common::num(&row[5]), (2.0_f64 / 3.0).sqrt(), "p");
            same(crate::common::num(&row[6]), 1.0 / 3.0, "eta");
        }
        let u = crate::common::find(&t, "Univariate Test Results");
        if let Some(i) = small {
            assert_eq!(u.rows[i][2], Cell::Empty);
            assert_eq!(
                u.rows[i][4..8],
                [Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty]
            );
            same(crate::common::num(&u.rows[1 - i][5]), 1.0, "other F");
        } else {
            assert_eq!(u.rows[0][5..7], [Cell::Number(0.0), Cell::Number(1.0)]);
        }
        assert_eq!(
            engine.warnings().iter().any(|w| w.contains("range")),
            small.is_some()
        );
    }
}

#[test]
fn contrast_joint_test_distinguishes_range_loss_from_a_zero_hypothesis() {
    let data = format!("{CONTRAST_DATA}COMPUTE v=e*(x-1).\n");
    for k in [
        "1E-200 1E-200",
        "1E-170 1E-170",
        "1E200 1",
        "1 1E200",
        "0 0",
    ] {
        let (engine, t) = crate::common::engine_run_on(
            &data,
            &format!("GLM e v WITH x /LMATRIX=INTERCEPT 1 /KMATRIX={k} /DESIGN=x."),
        );
        let zero = k == "0 0";
        for row in &crate::common::find(&t, "Multivariate Test Results").rows {
            if zero {
                assert_eq!(row[2], Cell::Number(0.0));
                assert_eq!(row[5], Cell::Number(1.0));
            } else {
                assert_eq!(row[2], Cell::Empty, "{k}");
                assert_eq!(row[5], Cell::Empty, "{k}");
            }
        }
        assert_eq!(engine.warnings().iter().any(|w| w.contains("range")), !zero);
    }
}

#[test]
fn contrast_joint_test_keeps_f_when_the_root_overflows() {
    // The root is k^2 / 2, but F = k^2 / 4 still fits.
    let (engine, t) = crate::common::engine_run_on(
        &format!("{CONTRAST_DATA}COMPUTE v=e*(x-1).\n"),
        "GLM e v WITH x /LMATRIX=INTERCEPT 1 /KMATRIX=2E154 1 /PRINT=ETASQ /DESIGN=x.",
    );
    let mv = crate::common::find(&t, "Multivariate Test Results");
    for row in &mv.rows {
        same(crate::common::num(&row[2]), 1e308, "F");
        same(crate::common::num(&row[5]), 0.5_f64.sqrt() * 1e-154, "p");
        assert_eq!(row[6], Cell::Number(1.0));
    }
    assert_eq!(mv.rows[0][1], Cell::Number(1.0));
    same(crate::common::num(&mv.rows[1][1]), 5e-309, "Wilks");
    assert_eq!(mv.rows[2][1], Cell::Empty);
    assert_eq!(mv.rows[3][1], Cell::Empty);
    assert!(engine.warnings().iter().any(|w| w.contains("range")));
}

#[test]
fn contrast_joint_test_can_resolve_a_difference_lost_by_each_marginal_test() {
    // In the orthogonal coordinates e and v-e the targets are k and -2k.
    // With k=2^-545 the root is 2^-1091 + 2^-1061, and F is half the root.
    let k = 2.0_f64.powi(-545);
    let (engine, t) = crate::common::engine_run_on(
        &format!("{CONTRAST_DATA}COMPUTE v=e+e*(x-1)*2**(-14).\n"),
        &format!("GLM e v WITH x /LMATRIX=INTERCEPT 1 /KMATRIX={k:E} -{k:E} /DESIGN=x."),
    );
    let mv = crate::common::find(&t, "Multivariate Test Results");
    for row in &mv.rows {
        assert_eq!(row[2], Cell::Number(f64::from_bits(4096)));
        assert_eq!(row[5], Cell::Number(1.0));
    }
    assert_eq!(mv.rows[3][1], Cell::Number(f64::from_bits(8192)));
    let u = crate::common::find(&t, "Univariate Test Results");
    assert_eq!(u.rows[0][5], Cell::Empty);
    assert_eq!(u.rows[1][5], Cell::Empty);
    assert!(engine.warnings().iter().any(|w| w.contains("range")));
}

#[test]
fn contrast_error_keeps_the_residual_after_an_exact_fit() {
    for (responses, m) in [("u v", "1E150 1E-20"), ("v u", "1E-20 1E150")] {
        check_small_residual(responses, m);
    }
}

#[test]
fn contrast_error_keeps_the_residual_after_cancellation() {
    for (responses, m) in [
        ("v z q", "1E150 -1E150 1E-20"),
        ("v q z", "1E150 1E-20 -1E150"),
        ("q v z", "1E-20 1E150 -1E150"),
        ("v w z", "1E150 1E-20 -1E150"),
        ("w z v", "1E-20 -1E300 1E300"),
    ] {
        check_small_residual(responses, m);
    }
}

fn check_small_residual(responses: &str, m: &str) {
    // At x=0 the intercept averages two observations. Only the last
    // surviving residual matters, with magnitude 1E-20 in all four cases.
    let data = format!(
        "{CONTRAST_DATA}COMPUTE u=x.\nCOMPUTE v=e.\nCOMPUTE z=e.\nCOMPUTE q=e*(x-1).\nCOMPUTE w=e.\n"
    );
    let (engine, t) = crate::common::engine_run_on(
        &data,
        &format!(
            "GLM {responses} WITH x /LMATRIX=INTERCEPT 1 /MMATRIX='r' ALL {m}
             /KMATRIX=1E-20 /PRINT=ETASQ /DESIGN=x."
        ),
    );
    let k = crate::common::find(&t, "Contrast Results (K Matrix)");
    same(crate::common::num(&k.rows[3][2]), 1e-20, "SE");
    let p = 1.0 - 1.0 / 3.0_f64.sqrt();
    same(crate::common::num(&k.rows[4][2]), p, "two-sided p");
    let u = crate::common::find(&t, "Univariate Test Results");
    same(crate::common::num(&u.rows[0][2]), 2e-40, "H");
    same(crate::common::num(&u.rows[1][2]), 4e-40, "E");
    same(crate::common::num(&u.rows[0][5]), 1.0, "F");
    same(crate::common::num(&u.rows[0][6]), p, "F probability");
    same(crate::common::num(&u.rows[0][7]), 1.0 / 3.0, "eta");
    for row in &crate::common::find(&t, "Multivariate Test Results").rows {
        assert_eq!(row[2], Cell::Empty);
    }
    assert!(!engine.warnings().iter().any(|w| w.contains("range")));
}

#[test]
fn contrast_error_keeps_the_other_direction_when_the_small_residual_lacks_rank() {
    let (engine, t) = crate::common::engine_run_on(
        &format!("{CONTRAST_DATA}COMPUTE u=x.\n"),
        "GLM u e WITH x /LMATRIX=INTERCEPT 1
         /MMATRIX='r' ALL 1E150 1E-20; 'kept' ALL 0 1
         /KMATRIX=1E160 2 /DESIGN=x.",
    );
    // The rank test retains only e. Its intercept has SE 1.
    for row in &crate::common::find(&t, "Multivariate Test Results").rows {
        same(crate::common::num(&row[2]), 4.0, "F");
        assert_eq!(row[3], Cell::Number(1.0));
        assert_eq!(row[4], Cell::Number(2.0));
    }
    let u = crate::common::find(&t, "Univariate Test Results");
    assert_eq!(u.rows[0][5], Cell::Empty);
    assert!(engine.warnings().iter().any(|w| w.contains("range")));
}

#[test]
fn contrast_wald_keeps_variance_beside_a_zero_variance_slope() {
    // Only the two cases at the predictor mean have residuals. Their
    // intercept weights are 1/4, so HC0 gives 2/16 and no slope variance.
    let data = "DATA LIST FREE /x y.
BEGIN DATA
-1 0
0 -1
0 1
1 0
END DATA.
COMPUTE z=x+4.
COMPUTE w=y+z+1.\n";
    for (a, b) in [(1.0_f64, 3.0_f64), (1e-100, 1e300), (1e-20, 1e300)] {
        // The shifted model has intercept and slope one. Subtracting
        // the slope term must leave the entire intercept contribution.
        for (y, x, k, estimate, diff) in [("y", "x", a, 0.0, -a), ("w", "z", b, b + a, a)] {
            let t = crate::common::run_on(
                data,
                &format!(
                    "UNIANOVA {y} WITH {x} /ROBUST=HC0 /LMATRIX=INTERCEPT {a:E} {x} {b:E}
                         /KMATRIX={k:E} /DESIGN={x}."
                ),
            );
            let rows = &crate::common::find(&t, "Robust Contrast Results (K Matrix)").rows;
            same(crate::common::num(&rows[0][2]), estimate, "estimate");
            same(crate::common::num(&rows[2][2]), diff, "difference");
            same(
                crate::common::num(&rows[3][2]),
                a / 8.0_f64.sqrt(),
                "HC0 SE",
            );
            let test = "Robust Test Results";
            same(
                value(&t, test, "Contrast", "Hypothesis df"),
                1.0,
                "HC0 rank",
            );
            same(value(&t, test, "Contrast", "F"), 8.0, "HC0 F");
            same(
                value(&t, test, "Contrast", "Sig."),
                1.0 - 0.8_f64.sqrt(),
                "HC0 p",
            );
        }
    }
}

#[test]
fn contrast_units_preserve_the_wald_pivot_comparison() {
    // HC0 halves the model variance. Only the larger row passes the
    // relative Wald pivot test, while the model test retains both rows.
    for l in [1.0, 1e200, 1e-200] {
        let t = crate::common::run_on(
            CONTRAST_DATA,
            &format!(
                "UNIANOVA y WITH x /ROBUST=HC0 /LMATRIX=INTERCEPT {l:E}; x {:E}
                 /KMATRIX={:E}; 0 /DESIGN=x.",
                l * 1e-8,
                l * 8.0
            ),
        );
        let robust = "Robust Test Results";
        same(value(&t, robust, "Contrast", "F"), 200.0, "HC0");
        same(value(&t, robust, "Contrast", "Hypothesis df"), 1.0, "HC0");
        same(value(&t, "Test Results", "Contrast", "df"), 2.0, "model");
        same(value(&t, "Test Results", "Contrast", "F"), 100.0, "model");
    }
}

#[test]
fn contrast_wald_ignores_the_null_of_a_rejected_slope() {
    let (engine, t) = crate::common::engine_run_on(
        CONTRAST_DATA,
        "UNIANOVA y WITH x /ROBUST=HC0 /LMATRIX=INTERCEPT 1; x 1E-8
         /KMATRIX=8; 1E200 /DESIGN=x.",
    );
    // The intercept difference is one and its HC0 variance is .005.
    let robust = "Robust Test Results";
    same(
        value(&t, robust, "Contrast", "Hypothesis df"),
        1.0,
        "HC0 rank",
    );
    same(value(&t, robust, "Contrast", "F"), 200.0, "HC0 F");
    same(
        value(&t, robust, "Contrast", "Sig."),
        1.0 - (200.0_f64 / 202.0).sqrt(),
        "HC0 p",
    );
    let model = crate::common::find(&t, "Test Results");
    assert_eq!(model.rows[0][2], Cell::Number(2.0));
    assert_eq!(model.rows[0][4], Cell::Empty);
    assert_eq!(model.rows[0][5], Cell::Empty);
    assert!(engine.warnings().iter().any(|w| w.contains("range")));
}

#[test]
fn contrast_dependent_rows_cannot_set_the_scale_of_the_test() {
    // The second row repeats the intercept. Its difference in working
    // units can exceed the numeric range even though its K is finite.
    for l in ["1", "1E-200"] {
        let t = crate::common::run_on(
            CONTRAST_DATA,
            &format!(
                "UNIANOVA y WITH x /ROBUST=HC0 /LMATRIX=INTERCEPT 1; INTERCEPT {l}
                      /KMATRIX=8; 1E200 /DESIGN=x."
            ),
        );
        same(value(&t, "Test Results", "Contrast", "df"), 1.0, "rank");
        same(value(&t, "Test Results", "Contrast", "F"), 100.0, "F");
        same(
            value(&t, "Robust Test Results", "Contrast", "F"),
            200.0,
            "HC0 F",
        );
        let k = crate::common::find(&t, "Contrast Results (K Matrix)");
        same(
            crate::common::num(&k.rows[9][2]),
            -1e200,
            "second difference",
        );
        assert_eq!(k.rows[11][2], Cell::Empty);
    }
}

#[test]
fn contrast_squares_can_overflow_independently_of_their_means() {
    // Testing both group means gives H=324 and E=.04 on 2 df each.
    let (engine, t) = crate::common::engine_run_on(
        CONTRAST_DATA,
        "GLM y e WITH x /LMATRIX=INTERCEPT 1; x 1 /MMATRIX='large' ALL 1E153 0 /DESIGN=x.",
    );
    assert!(engine.warnings().iter().any(|w| w.contains("range")));
    let u = crate::common::find(&t, "Univariate Test Results");
    assert_eq!(u.rows[0][2], Cell::Empty);
    same(crate::common::num(&u.rows[0][4]), 1.62e308, "MS");
    same(crate::common::num(&u.rows[0][5]), 8100.0, "F");
}

#[test]
fn contrast_subtraction_keeps_the_difference_and_bounds_after_working_overflow() {
    let data = format!("{CONTRAST_DATA}COMPUTE y=1.\n");
    for estimate in [1.6e307, -1.6e307] {
        let (engine, t) = crate::common::engine_run_on(
            &data,
            &format!(
                "GLM y e WITH x /LMATRIX=INTERCEPT 1 /MMATRIX='r' ALL {estimate:E} 0.125
                 /KMATRIX={:E} /DESIGN=x.",
                -estimate
            ),
        );
        let k = crate::common::find(&t, "Contrast Results (K Matrix)");
        assert_eq!(k.rows[0][2], Cell::Number(estimate));
        assert_eq!(k.rows[1][2], Cell::Number(-estimate));
        same(crate::common::num(&k.rows[3][2]), 0.125, "SE");
        // The confidence margin is smaller than one ulp of the difference.
        for i in [2, 5, 6] {
            assert_eq!(k.rows[i][2], Cell::Number(2.0 * estimate));
        }
        let u = crate::common::find(&t, "Univariate Test Results");
        assert_eq!(u.rows[0][5..7], [Cell::Empty, Cell::Empty]);
        assert!(engine.warnings().iter().any(|w| w.contains("range")));
    }
}

#[test]
fn contrast_subtraction_recovers_the_low_product_after_working_underflow() {
    // (1+a)(1+b) minus (1+a+b) leaves ab. In working units it
    // rounds to a subnormal for the first pair and zero for the second.
    for a in [2.0_f64.powi(-27), 2.0_f64.powi(-40)] {
        let b = a + a / 64.0;
        let t = crate::common::run_on(
            &format!("{CONTRAST_DATA}COMPUTE y={}.\n", 1.0 + a),
            &format!(
                "GLM y e WITH x /LMATRIX=INTERCEPT 1 /MMATRIX='r' ALL {} 1E306
                 /KMATRIX={} /DESIGN=x.",
                1.0 + b,
                1.0 + a + b
            ),
        );
        let k = crate::common::find(&t, "Contrast Results (K Matrix)");
        assert_eq!(k.rows[2][2], Cell::Number(a * b));
    }
}

#[test]
fn contrast_output_preserves_tiny_terms_and_independent_bounds() {
    // At zero the slope response has zero mean. The small second
    // coefficient alone determines the estimate in each calculation.
    let data = format!("{CONTRAST_DATA}COMPUTE z=x+e.\n");
    for (syntax, expected) in [
        (
            "UNIANOVA z WITH x /LMATRIX=INTERCEPT 1E200 x 1E-200 /DESIGN=x.",
            1e-200,
        ),
        (
            "GLM z y WITH x /LMATRIX=INTERCEPT 1 /MMATRIX='mixed' ALL 1E200 1E-200 /DESIGN=x.",
            9e-200,
        ),
    ] {
        let (engine, t) = crate::common::engine_run_on(&data, syntax);
        let k = crate::common::find(&t, "Contrast Results (K Matrix)");
        same(crate::common::num(&k.rows[0][2]), expected, syntax);
        same(crate::common::num(&k.rows[3][2]), 1e200, syntax);
        assert!(engine.warnings().iter().any(|w| w.contains("range")));
    }
    let (engine, t) = crate::common::engine_run_on(
        CONTRAST_DATA,
        "UNIANOVA y WITH x /LMATRIX=INTERCEPT 2E307 /KMATRIX=1.7E308 /DESIGN=x.",
    );
    let k = crate::common::find(&t, "Contrast Results (K Matrix)");
    assert_eq!(k.rows[0][2], Cell::Empty);
    same(crate::common::num(&k.rows[2][2]), 1e307, "difference");
    same(crate::common::num(&k.rows[3][2]), 2e306, "SE");
    same(
        crate::common::num(&k.rows[5][2]),
        1.394694540501076e306,
        "lower bound",
    );
    same(value(&t, "Test Results", "Contrast", "F"), 25.0, "F");
    assert!(engine.warnings().iter().any(|w| w.contains("range")));
}

#[test]
fn contrast_fractions_survive_loss_of_the_hypothesis_or_f() {
    // At x=0 the variance multiplier is 1/2. For y=a*e the
    // hypothesis and error sums are 2*K^2 and 4*a^2.
    for (response, k, h, e, wilks, root) in [
        ("y", "1E200", None, 0.04, None, None),
        ("1E-50*e", "1E150", Some(2e300), 4e-100, None, None),
        ("1E-5*e", "1E150", Some(2e300), 4e-10, Some(2e-310), None),
        (
            "e",
            "1.5E154",
            None,
            4.0,
            Some(8.88888888888889e-309),
            Some(1.125e308),
        ),
    ] {
        let (engine, t) = crate::common::engine_run_on(
            &format!("{CONTRAST_DATA}COMPUTE z={response}.\n"),
            &format!(
                "GLM z e WITH x /LMATRIX=INTERCEPT 1 /MMATRIX='rescaled' ALL 1 0
                      /KMATRIX={k} /PRINT=ETASQ /DESIGN=x."
            ),
        );
        let u = crate::common::find(&t, "Univariate Test Results");
        if let Some(h) = h {
            same(crate::common::num(&u.rows[0][2]), h, "H");
        } else {
            assert_eq!(u.rows[0][2], Cell::Empty);
        }
        same(crate::common::num(&u.rows[1][2]), e, "E");
        assert_eq!(u.rows[0][5], Cell::Empty);
        assert_eq!(u.rows[0][6], Cell::Empty);
        assert_eq!(u.rows[0][7], Cell::Number(1.0));
        let mv = crate::common::find(&t, "Multivariate Test Results");
        assert_eq!(mv.rows[0][1], Cell::Number(1.0));
        for (i, expected) in [(1, wilks), (2, root), (3, root)] {
            if let Some(expected) = expected {
                same(crate::common::num(&mv.rows[i][1]), expected, "statistic");
            } else {
                assert_eq!(mv.rows[i][1], Cell::Empty);
            }
        }
        for stat in &mv.rows {
            assert_eq!(stat[2], Cell::Empty);
            assert_eq!(stat[5], Cell::Empty);
            assert_eq!(stat[6], Cell::Number(1.0));
        }
        assert!(engine.warnings().iter().any(|w| w.contains("range")));
    }
}

#[test]
fn contrast_fractions_round_independently_at_the_smallest_positive_f() {
    // F=2^-1074 is representable, but H/E and H/(H+E) are below range.
    let (engine, t) = crate::common::engine_run_on(
        CONTRAST_DATA,
        "GLM e y WITH x /LMATRIX=INTERCEPT 1 /MMATRIX='one' ALL 1 0
         /KMATRIX=2.2227587494850775E-162 /PRINT=ETASQ /DESIGN=x.",
    );
    let u = crate::common::find(&t, "Univariate Test Results");
    assert_eq!(u.rows[0][5], Cell::Number(f64::from_bits(1)));
    assert_eq!(u.rows[0][6], Cell::Number(1.0));
    assert_eq!(u.rows[0][7], Cell::Empty);
    let mv = crate::common::find(&t, "Multivariate Test Results");
    for (i, stat) in mv.rows.iter().enumerate() {
        assert_eq!(
            stat[1],
            if i == 1 {
                Cell::Number(1.0)
            } else {
                Cell::Empty
            }
        );
        assert_eq!(stat[2], Cell::Number(f64::from_bits(1)));
        assert_eq!(stat[6], Cell::Empty);
    }
    assert!(engine.warnings().iter().any(|w| w.contains("range")));
}

#[test]
fn contrast_fractions_keep_wilks_when_the_root_underflows() {
    let (engine, t) = crate::common::engine_run_on(
        &format!("{CONTRAST_DATA}COMPUTE z=1E50*e.\n"),
        "GLM z e WITH x /LMATRIX=INTERCEPT 1 /MMATRIX='one' ALL 1 0
         /KMATRIX=1E-150 /PRINT=ETASQ /DESIGN=x.",
    );
    let u = crate::common::find(&t, "Univariate Test Results");
    same(crate::common::num(&u.rows[0][2]), 2e-300, "H");
    same(crate::common::num(&u.rows[1][2]), 4e100, "E");
    assert_eq!(u.rows[0][5..8], [Cell::Empty, Cell::Empty, Cell::Empty]);
    let mv = crate::common::find(&t, "Multivariate Test Results");
    assert_eq!(mv.rows[1][1], Cell::Number(1.0));
    assert_eq!(mv.rows[0][1], Cell::Empty);
    assert!(engine.warnings().iter().any(|w| w.contains("range")));
}

#[test]
fn contrast_f_can_be_subnormal_when_the_working_hypothesis_square_underflows() {
    // At x=0 the intercept estimate is zero. Its variance is the
    // residual amplitude squared, so F = (K / M)^2 * 2^(2*power).
    for (power, f) in [(20, 1.099511627776e-314), (19, 2.74877906944e-315)] {
        let (engine, t) = crate::common::engine_run_on(
            &format!("{CONTRAST_DATA}COMPUTE y=x+e*2**(-{power}).\n"),
            "GLM y e WITH x /LMATRIX=INTERCEPT 1 /MMATRIX='rescaled' ALL 1E100 0
             /KMATRIX=1E-63 /PRINT=ETASQ OPOWER /DESIGN=x.",
        );
        let u = "Univariate Test Results";
        let row = "Contrast / rescaled";
        same(value(&t, u, row, "Sum of Squares"), 2e-126, "H");
        let e = 4e200 * 2.0_f64.powi(-2 * power);
        same(value(&t, u, "Error / rescaled", "Sum of Squares"), e, "E");
        same(
            value(&t, u, "Error / rescaled", "Mean Square"),
            e / 2.0,
            "MS",
        );
        same(value(&t, u, row, "F"), f, "F");
        same(value(&t, u, row, "Sig."), 1.0, "p");
        same(value(&t, u, row, "Partial Eta Squared"), 2e-126 / e, "eta");
        same(value(&t, u, row, "Noncent. Parameter"), f, "lambda");
        let mv = crate::common::find(&t, "Multivariate Test Results");
        for stat in &mv.rows {
            if power == 19 {
                same(crate::common::num(&stat[2]), f, "multivariate F");
                assert_eq!(stat[5], Cell::Number(1.0));
                same(crate::common::num(&stat[6]), 2e-126 / e, "multivariate eta");
            } else {
                // E is below the existing relative error rank threshold.
                assert_eq!(stat[2], Cell::Empty);
                assert_eq!(stat[5], Cell::Empty);
            }
        }
        assert!(!engine.warnings().iter().any(|w| w.contains("range")));
    }
}

#[test]
fn contrast_f_overflow_does_not_report_a_zero_probability() {
    let (engine, t) = crate::common::engine_run_on(
        &format!("{CONTRAST_DATA}COMPUTE y=x+e*2**(-19).\n"),
        "GLM y e WITH x /LMATRIX=INTERCEPT 1 /MMATRIX='rescaled' ALL 1 0
         /KMATRIX=1E150 /PRINT=ETASQ OPOWER /DESIGN=x.",
    );
    let u = crate::common::find(&t, "Univariate Test Results");
    same(crate::common::num(&u.rows[0][2]), 2e300, "H");
    same(crate::common::num(&u.rows[1][2]), 2.0_f64.powi(-36), "E");
    assert_eq!(u.rows[0][5], Cell::Empty);
    assert_eq!(u.rows[0][6], Cell::Empty);
    assert_eq!(u.rows[0][7], Cell::Number(1.0));
    for stat in &crate::common::find(&t, "Multivariate Test Results").rows {
        assert_eq!(stat[2], Cell::Empty);
        assert_eq!(stat[5], Cell::Empty);
    }
    assert!(engine.warnings().iter().any(|w| w.contains("range")));
}

#[test]
fn contrast_keeps_a_small_null_when_the_estimate_is_zero() {
    let (engine, t) = crate::common::engine_run_on(
        CONTRAST_DATA,
        "GLM y e WITH x /LMATRIX=x 1 /MMATRIX='wide' ALL 1E200 0 /KMATRIX=1E-5 /DESIGN=x.",
    );
    let k = crate::common::find(&t, "Contrast Results (K Matrix)");
    assert_eq!(k.rows[0][2], Cell::Number(0.0));
    same(crate::common::num(&k.rows[2][2]), -1e-5, "difference");
    // t is finite, although its square is too small to represent.
    assert_eq!(k.rows[4][2], Cell::Number(1.0));
    let u = crate::common::find(&t, "Univariate Test Results");
    same(crate::common::num(&u.rows[0][2]), 4e-10, "H");
    assert_eq!(u.rows[0][3], Cell::Number(1.0));
    assert_eq!(u.rows[0][5], Cell::Empty);
    assert_eq!(u.rows[0][6], Cell::Empty);
    assert!(engine.warnings().iter().any(|w| w.contains("range")));
}

#[test]
fn rescale_the_responses_before_applying_a_large_contrast() {
    let tables = crate::common::run_on(
        "DATA LIST FREE /x e.
BEGIN DATA
0 -1
0 1
2 -1
2 1
END DATA.
COMPUTE y=9E153+e*1E152.\n",
        "GLM y e WITH x /LMATRIX=INTERCEPT 2.1E154 /MMATRIX='rescaled' ALL 1E-154 0 /DESIGN=x.",
    );
    let k = crate::common::find(&tables, "Contrast Results (K Matrix)");
    same(crate::common::num(&k.rows[0][2]), 1.89e154, "rescaled mean");
    same(crate::common::num(&k.rows[3][2]), 2.1e152, "rescaled SE");
    same(
        value(&tables, "Multivariate Test Results", "Pillai's Trace", "F"),
        8100.0,
        "F",
    );
}

#[test]
fn a_large_response_multiplier_keeps_a_zero_intercept() {
    let tables = crate::common::run_on(
        "DATA LIST FREE /x e.
BEGIN DATA
0 -1
0 1
34359738368 -1
34359738368 1
END DATA.
COMPUTE y=2**290*x.\n",
        "GLM y e WITH x /LMATRIX=INTERCEPT 1 /MMATRIX='rescaled' ALL 1E212 0 /DESIGN=x.",
    );
    let k = crate::common::find(&tables, "Contrast Results (K Matrix)");
    assert_eq!(k.rows[0][2], Cell::Number(0.0));
    assert_eq!(k.rows[2][2], Cell::Number(0.0));
}

#[test]
fn a_small_response_multiplier_keeps_a_zero_intercept() {
    // At x = 2^100, M = 2^-650 puts the slope below the smallest
    // subnormal before it can cancel the transformed response mean.
    let tables = crate::common::run_on(
        "DATA LIST FREE /x e.
BEGIN DATA
0 -1
0 1
1 -1
1 1
END DATA.
COMPUTE x=x*2**100.
COMPUTE y=2**(-430)*x.\n",
        "GLM y e WITH x /LMATRIX=INTERCEPT 1 /MMATRIX='rescaled' ALL 2.1404388173910186E-196 0 /DESIGN=x.",
    );
    let k = crate::common::find(&tables, "Contrast Results (K Matrix)");
    assert_eq!(k.rows[0][2], Cell::Number(0.0));
    assert_eq!(k.rows[2][2], Cell::Number(0.0));
}

#[test]
fn a_small_intercept_contrast_keeps_the_cancelling_slope() {
    let tables = crate::common::run_on(
        "DATA LIST FREE /x e.
BEGIN DATA
0 -1
0 1
1 -1
1 1
END DATA.
COMPUTE x=x*2**(-330).
COMPUTE y=2**600*x.\n",
        "UNIANOVA y WITH x /LMATRIX=INTERCEPT 1.499696813895631E-241 /DESIGN=x.",
    );
    let k = crate::common::find(&tables, "Contrast Results (K Matrix)");
    assert_eq!(k.rows[0][2], Cell::Number(0.0));
    assert_eq!(k.rows[2][2], Cell::Number(0.0));
}

#[test]
fn a_slope_contrast_excludes_the_transformed_origin() {
    let tables = crate::common::run_on(
        "DATA LIST FREE /x e.
BEGIN DATA
0 -1
0 1
2 -1
2 1
END DATA.
COMPUTE y=1E154.
COMPUTE v=e+x.\n",
        "GLM y v WITH x /LMATRIX=x 1 /MMATRIX='rescaled' ALL 1E155 1 /DESIGN=x.",
    );
    let k = crate::common::find(&tables, "Contrast Results (K Matrix)");
    assert_eq!(k.rows[0][2], Cell::Number(1.0));
    same(
        crate::common::num(&k.rows[3][2]),
        0.5_f64.sqrt(),
        "slope SE",
    );
    same(
        value(
            &tables,
            "Univariate Test Results",
            "Error / rescaled",
            "Sum of Squares",
        ),
        4.0,
        "E",
    );
    same(
        value(&tables, "Multivariate Test Results", "Wilks' Lambda", "F"),
        2.0,
        "slope F",
    );
}

#[test]
fn wide_contrast_keeps_the_response_origin_with_a_subnormal_null() {
    // The two observations at x=0 differ from v by 0 and 2.
    let data = format!("{CONTRAST_DATA}COMPUTE y=1E16+(e+1).\nCOMPUTE v=1E16.\n");
    for null in ["0", "1E-310", "5E-324"] {
        let t = crate::common::run_on(
            &data,
            &format!(
                "GLM y v WITH x /LMATRIX=INTERCEPT 1 /MMATRIX='r' ALL 1 -1
                 /KMATRIX={null} /DESIGN=x."
            ),
        );
        let k = crate::common::find(&t, "Contrast Results (K Matrix)");
        assert_eq!(k.rows[1][2], Cell::Number(null.parse().unwrap()));
        for i in [0, 2, 3] {
            same(crate::common::num(&k.rows[i][2]), 1.0, null);
        }
        same(
            value(&t, "Univariate Test Results", "Contrast / r", "F"),
            1.0,
            null,
        );
    }
}

#[test]
fn wide_contrast_keeps_the_centered_fit_at_the_covariate_mean() {
    // At the mean of x, the estimate averages all four responses. The
    // residuals are +/-1 with two error degrees of freedom before scaling.
    let data = format!(
        "{CONTRAST_DATA}COMPUTE x=1E16+x*1E12-1E12.\nCOMPUTE y=x-1E16+1+e.\nCOMPUTE v=e+x.\n"
    );
    for m in ["1E-200", "0"] {
        let t = crate::common::run_on(
            &data,
            &format!(
                "GLM y v WITH x /LMATRIX=INTERCEPT 1 x 1E16 /MMATRIX='r' ALL 1E150 {m}
                 /DESIGN=x."
            ),
        );
        let k = crate::common::find(&t, "Contrast Results (K Matrix)");
        same(crate::common::num(&k.rows[0][2]), 1e150, "estimate");
        same(crate::common::num(&k.rows[2][2]), 1e150, "difference");
        same(
            crate::common::num(&k.rows[3][2]),
            0.5_f64.sqrt() * 1e150,
            "SE",
        );
        let u = "Univariate Test Results";
        same(value(&t, u, "Error / r", "Sum of Squares"), 4e300, "E");
        same(value(&t, u, "Contrast / r", "F"), 2.0, "F");
    }
    // Subtracting the large fitted mean leaves only the contribution of v.
    let t = crate::common::run_on(
        &data,
        "GLM y v WITH x /LMATRIX=INTERCEPT 1 x 1E16 /MMATRIX='r' ALL 1E150 1E-200
         /KMATRIX=1E150 /DESIGN=x.",
    );
    let k = crate::common::find(&t, "Contrast Results (K Matrix)");
    same(crate::common::num(&k.rows[2][2]), 1e-184, "difference");
}

#[test]
fn wide_contrast_does_not_count_slope_rounding_as_residual_variation() {
    let data = format!("{CONTRAST_DATA}COMPUTE x=x*1.5.\nCOMPUTE y=1+x/3.\n");
    for (m, se, ss) in [("1E150 1E-20", 1e-20, 4e-40), ("1 0", 0.0, 0.0)] {
        let t = crate::common::run_on(
            &data,
            &format!("GLM y e WITH x /LMATRIX=INTERCEPT 1 /MMATRIX='r' ALL {m} /DESIGN=x."),
        );
        let k = crate::common::find(&t, "Contrast Results (K Matrix)");
        same(crate::common::num(&k.rows[3][2]), se, "SE");
        same(
            value(&t, "Univariate Test Results", "Error / r", "Sum of Squares"),
            ss,
            "E",
        );
    }
}

#[test]
fn wide_contrast_uses_only_retained_columns_and_the_case_weights() {
    // The total weights at x=0 and x=3 are 3 and 8. Six replications
    // leave four error degrees of freedom after dropping the alias.
    let data = format!(
        "{CONTRAST_DATA}COMPUTE freq=1+x/2.\nCOMPUTE rw=1.5+x/4.\nCOMPUTE x=x*1.5.
         COMPUTE z=2*x.\nCOMPUTE y=1+x/3.\nWEIGHT BY freq.\n"
    );
    let t = crate::common::run_on(
        &data,
        "GLM y e WITH x z /REGWGT=rw /LMATRIX=INTERCEPT 1
         /MMATRIX='r' ALL 1E150 1E-20 /DESIGN=x z.",
    );
    let k = crate::common::find(&t, "Contrast Results (K Matrix)");
    same(
        crate::common::num(&k.rows[3][2]),
        (11.0_f64 / 12.0).sqrt() * 1e-20,
        "SE",
    );
    let u = "Univariate Test Results";
    same(value(&t, u, "Error / r", "Sum of Squares"), 11e-40, "E");
    same(value(&t, u, "Error / r", "df"), 4.0, "df");
}

#[test]
fn a_small_k_survives_cancellation_of_the_response_origin() {
    // At x=0 the mean is zero, at x=2^-54 it is one.
    // Residuals are +/-2^33. The intercept variance is 2^66, half that for HC0.
    let data = "DATA LIST FREE /x e.
BEGIN DATA
0 -1
0 1
2 -1
2 1
END DATA.
COMPUTE y=18014398509481984*x+8589934592*e.\n";
    for (slope, diff) in [("", -1.0), (" x 5.551115123125783E-17", 0.0)] {
        let tables = crate::common::run_on(
            data,
            &format!(
                "UNIANOVA y WITH x /ROBUST=HC0 /LMATRIX=INTERCEPT 1{slope} /KMATRIX=1 /DESIGN=x."
            ),
        );
        for (prefix, power) in [("", 66), ("Robust ", 65)] {
            let k = crate::common::find(&tables, &format!("{prefix}Contrast Results (K Matrix)"));
            assert_eq!(k.rows[2][2], Cell::Number(diff));
            let f = value(&tables, &format!("{prefix}Test Results"), "Contrast", "F");
            same(f, diff * diff * 2.0_f64.powi(-power), prefix);
        }
    }
}

#[test]
fn hc_joint_test_restores_the_response_origin_and_subtracts_k() {
    // R tests the value at xm=1E6 and the slope jointly against (12, .15).
    let hypothesis = "/LMATRIX=INTERCEPT 1 xm 1000000; xm 1 /KMATRIX=12;.15";
    let t = crate::common::run_on(DATA, &format!("UNIANOVA y1 WITH xm /ROBUST {hypothesis}."));
    same(
        value(&t, "Test Results", "Contrast", "F"),
        3.191724702521488,
        "joint F",
    );
    same(
        value(&t, "Robust Test Results", "Contrast", "F"),
        2.901302516359369,
        "joint HC3",
    );
    assert_eq!(
        value(&t, "Robust Test Results", "Contrast", "Hypothesis df"),
        2.0
    );
    same(
        value(
            &t,
            "Robust Parameter Estimates",
            "Intercept",
            "Robust Std. Error",
        ),
        91950.07781417898,
        "raw intercept",
    );
    let t = crate::common::run_on(
        DATA,
        &format!("GLM y1 y2 WITH xm {hypothesis} /MMATRIX='blend' ALL 2 -1."),
    );
    same(
        value(&t, "Univariate Test Results", "Contrast / blend", "F"),
        7.709977188517667,
        "transformed F",
    );
}

#[test]
fn hc_export_uses_the_raw_cell_intercept_and_diagonal_only() {
    let (engine, _) = crate::common::engine_run_on(
        DATA,
        "DATASET DECLARE sampling.
         UNIANOVA y1 BY g h WITH xm /INTERCEPT=EXCLUDE /ROBUST=HC3
         /DESIGN=g*h g*xm g h /OUTFILE=HCCOVB(sampling).
         DATASET ACTIVATE sampling.",
    );
    // Six estimated columns, then the parameter, SE, df and significance rows.
    let first = crate::common::values(&engine, "P1");
    let se: f64 = 820383.760621532;
    same(first[0].unwrap(), se * se, "intercept variance");
    assert_eq!(first[1], None);
    same(first[6].unwrap(), -464210.077873243, "intercept");
    same(first[7].unwrap(), se, "intercept SE");
    assert_eq!(first[8], Some(8.0));
    let alias = crate::common::values(&engine, "P7");
    assert_eq!(alias[6], Some(0.0));
    assert_eq!(alias[7], None);
}

#[test]
fn partial_direction_outside_the_fit_keeps_ordinary_tests() {
    // The full model keeps the cells. Both partial comparisons retain a
    // raw slope that varies inside a cell. R QR gives the two partial SS.
    for (design, interaction) in [
        ("g*h g*xs g h", 0.02318668831453943),
        ("g*h h g*xs g", 0.02318668897115271),
    ] {
        let (engine, t) = crate::common::engine_run_on(
            DATA,
            &format!(
                "UNIANOVA y1 BY g h WITH xs /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2)
                 /ROBUST /PRINT=PARAMETER TEST(LMATRIX) /DESIGN={design}."
            ),
        );
        let robust = crate::common::find(&t, "Robust Tests of Between-Subjects Effects");
        for (effect, ss) in [("h", 0.426408216816295), ("g * h", interaction)] {
            same(
                value(&t, BETWEEN, effect, "Type II Sum of Squares"),
                ss,
                effect,
            );
            assert_eq!(value(&t, BETWEEN, effect, "df"), 1.0);
            assert!(value(&t, BETWEEN, effect, "F") > 0.0);
            assert!(
                engine
                    .warnings()
                    .iter()
                    .any(|w| w.contains(effect) && w.contains("outside"))
            );
            assert!(!row_keys(robust).iter().any(|key| key == effect));
            assert!(
                !t.iter()
                    .any(|t| t.title.ends_with(&format!("Matrix): {effect}")))
            );
        }
        assert_eq!(value(&t, BETWEEN, "Error", "df"), 10.0);
        assert!(
            value(
                &t,
                "Robust Parameter Estimates",
                "[g=1] * [h=1]",
                "Robust Std. Error"
            ) > 0.0
        );
    }
}

#[test]
fn incompatible_random_rows_keep_the_partial_mean_squares() {
    for scale in ["1", "0.001", "1000"] {
        let (engine, t) = crate::common::engine_run_on(
            DATA,
            &format!(
                "COMPUTE z=xs*{scale}.
                 COMPUTE freq=1.2+MOD($CASENUM,3).
                 COMPUTE rw=.5+.25*MOD($CASENUM,5).
                 WEIGHT BY freq.
                 GLM y1 BY g h WITH z /REGWGT=rw /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2)
                 /RANDOM=h /PRINT=ETASQ OPOWER TEST(LMATRIX) /DESIGN=g*h h g*z g."
            ),
        );
        for effect in ["h", "g * h"] {
            assert!(
                engine
                    .warnings()
                    .iter()
                    .any(|w| w.contains(effect) && w.contains("outside"))
            );
            let table = crate::common::find(&t, BETWEEN);
            let pos = row_keys(table)
                .iter()
                .position(|k| k == &format!("{effect} / Hypothesis"))
                .unwrap();
            assert!(crate::common::num(&table.rows[pos][2]) > 0.0);
            assert_eq!(table.rows[pos][3], Cell::Number(1.0));
            assert_eq!(table.rows[pos][4], table.rows[pos][2]);
            assert!(
                table.rows[pos][5..]
                    .iter()
                    .chain(&table.rows[pos + 1][2..])
                    .all(|x| *x == Cell::Empty)
            );
            let ems = crate::common::find(&t, "Expected Mean Squares");
            let pos = row_keys(ems).iter().position(|k| k == effect).unwrap();
            assert!(ems.rows[pos][1..].iter().all(|x| *x == Cell::Empty));
        }
    }
}

#[test]
fn a_small_slope_coefficient_matters_in_the_printed_intercept() {
    let data = "DATA LIST FREE /x y.
BEGIN DATA
0 -1
0 1
2E-10 1
2E-10 3
END DATA.\n";
    let model = "UNIANOVA y WITH x /METHOD=SSTYPE(1) /DESIGN=x";
    let tables = crate::common::run_on(data, &format!("{model} /PRINT=TEST(LMATRIX)."));
    let l = crate::common::find(&tables, "Contrast Coefficients (L' Matrix): Intercept");
    let row = (0..l.rows.len())
        .map(|r| statscraft_engine::cell_text(l, r, 1))
        .collect::<Vec<_>>()
        .join(" ");
    let replay = crate::common::run_on(data, &format!("{model} /LMATRIX=ALL {row}."));
    // The sequential intercept tests the grand mean, one. At x=0 the mean is zero.
    same(
        value(&replay, "Test Results", "Contrast", "Sum of Squares"),
        4.0,
        &row,
    );
}

#[test]
fn compatible_automatic_rows_reenter_with_their_displayed_coefficients() {
    // When z is constant within cells the partial slopes are exact aliases.
    // With xs in the last order the partial adjustment drops both slopes.
    for (definition, design, method, ss) in [
        ("130000000+2*h", "g*h g*z g h", 2, "Type II Sum of Squares"),
        ("130000000+2*h", "g*h h g*z g", 2, "Type II Sum of Squares"),
        (
            "13000000000+10*h",
            "g*h g*z g h",
            2,
            "Type II Sum of Squares",
        ),
        (
            "130000000000+2000*h",
            "g*h h g*z g",
            2,
            "Type II Sum of Squares",
        ),
        ("xs", "g g*z h g*h", 2, "Type II Sum of Squares"),
        ("xs", "g g*z h g*h", 1, "Type I Sum of Squares"),
    ] {
        let model = format!(
            "COMPUTE z={definition}.
             UNIANOVA y1 BY g h WITH z /INTERCEPT=EXCLUDE /METHOD=SSTYPE({method})
             /ROBUST /DESIGN={design}"
        );
        let t = crate::common::run_on(DATA, &format!("{model} /PRINT=TEST(LMATRIX)."));
        for effect in ["h", "g * h"] {
            let title = format!("Contrast Coefficients (L' Matrix): {effect}");
            let table = crate::common::find(&t, &title);
            let coefficients = (0..table.rows.len())
                .map(|r| statscraft_engine::cell_text(table, r, 1))
                .collect::<Vec<_>>()
                .join(" ");
            let (engine, replay) = crate::common::engine_run_on(
                DATA,
                &format!("{model} /LMATRIX=ALL {coefficients}."),
            );
            assert!(
                !engine
                    .warnings()
                    .iter()
                    .any(|w| w.contains("not estimable")),
                "{definition} {design} {effect}: {coefficients}"
            );
            same(
                value(&replay, "Test Results", "Contrast", "Sum of Squares"),
                value(&t, BETWEEN, effect, ss),
                effect,
            );
            same(
                value(&replay, "Robust Test Results", "Contrast", "F"),
                value(&t, "Robust Tests of Between-Subjects Effects", effect, "F"),
                effect,
            );
        }
    }
}

#[test]
fn an_outside_adjustment_can_still_add_a_compatible_direction() {
    // z varies only in the second level of h. The first indicator is
    // orthogonal to z. The interaction needs both levels and supplies
    // the missing denominator for h. R QR gives SS, HC3 and Var(g*h).
    let model = "COMPUTE z=(h=2)*xs.
        UNIANOVA y1 BY g h WITH z /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2)
        /PRINT=TEST(LMATRIX) /DESIGN=g*h z h";
    let (engine, t) = crate::common::engine_run_on(DATA, &format!("{model} /RANDOM=h."));
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("RANDOM") && w.contains("error term"))
    );
    same(
        value(&t, BETWEEN, "h / Hypothesis", "Mean Square"),
        1132.1661125,
        "h",
    );
    same(
        value(&t, "Expected Mean Squares", "h", "Var(g * h)"),
        4.25,
        "h",
    );
    let table = crate::common::find(&t, BETWEEN);
    let pos = row_keys(table)
        .iter()
        .position(|k| k == "h / Error")
        .unwrap();
    assert!(table.rows[pos][2..].iter().all(|v| *v == Cell::Empty));
    let (engine, t) = crate::common::engine_run_on(
        DATA,
        &format!(
            "{model} /ROBUST
        /LMATRIX='valid' h 1 0 g*h .375 0 .625 0 /LMATRIX='invalid' h 1 0."
        ),
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("invalid") && w.contains("not estimable"))
    );
    let title = "Robust Tests of Between-Subjects Effects";
    assert_eq!(row_keys(crate::common::find(&t, title)), ["h"]);
    same(value(&t, title, "h", "F"), 1239.674988922101, "h");
    same(
        value(&t, "Robust Test Results", "Contrast", "F"),
        1239.674988922101,
        "valid",
    );
    assert_eq!(
        value(
            &t,
            "Contrast Coefficients (L' Matrix): h",
            "[h=1] (redundant)",
            "L1"
        ),
        8.0
    );
}
