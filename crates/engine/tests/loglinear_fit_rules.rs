//! The Newton-Raphson fit shared by GENLOG and LOGLINEAR: when it stops, which cells it fits as
//! 0, and which covariate columns it keeps. Invented tables; the expected numbers are from R
//! (glm with a Poisson family run to 1e-14, and loglin), scripts and output in
//! lab/oracles/w3b-loglinear-audit/.

use crate::common::{find, label, num, run_on};
use statscraft_engine::{Cell, Table};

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

/// A 3 x 3 table with a cell covariate x of ordinary spread; xm is x + 1E6 and xs is
/// x * 10 + 1.3E10.
const SHIFTED: &str = "DATA LIST FREE / a b cnt x.
BEGIN DATA
1 1 20 0.3
1 2 14 1.1
1 3 9 2.0
2 1 6 0.7
2 2 15 1.6
2 3 21 2.2
3 1 4 1.0
3 2 11 2.9
3 3 30 3.1
END DATA.
COMPUTE xm = x + 1E6.
COMPUTE xs = x * 10 + 1.3E10.
WEIGHT BY cnt.
";

#[test]
fn a_covariate_far_from_zero_is_kept_with_its_slope() {
    // R glm(cnt ~ factor(a) + factor(b) + x, poisson): slope 0.09431807988, SE 0.4600568015,
    // LR 26.7876576758 on 3 df; glm keeps the covariate at shifts of 1E6, 1E8 and 1.3E10
    // (lab/oracles/genlog-3/shift_keep_drop.R). Before the fix xm was declared redundant: LR
    // 26.8297 on 4 df, the model without the covariate. xs carries a tenth of the slope.
    for (name, slope, se, tolerance) in [
        ("xm", 0.09431807988, 0.4600568015, 1e-6),
        ("xs", 0.009431807988, 0.04600568015, 1e-5),
    ] {
        let tables = run_on(
            SHIFTED,
            &format!("GENLOG a b WITH {name} /PRINT=ESTIM /DESIGN=a b {name}."),
        );
        let estimate = row(find(&tables, "Parameter Estimates"), name);
        close(estimate[0], slope, tolerance, "GENLOG slope");
        close(estimate[1], se, tolerance, "GENLOG SE");
        let fit = row(find(&tables, "Goodness-of-Fit Tests"), "Likelihood Ratio");
        close(fit[0], 26.7876576758, tolerance, "GENLOG likelihood ratio");
        assert_eq!(fit[1], 3.0, "GENLOG df");

        let tables = run_on(
            SHIFTED,
            &format!("LOGLINEAR a(1,3) b(1,3) WITH {name} /PRINT=ESTIM /DESIGN=a b {name}."),
        );
        let estimate = parameter(find(&tables, "Parameter Estimates"), 5.0);
        close(estimate[0], slope, tolerance, "LOGLINEAR slope");
        close(estimate[1], se, tolerance, "LOGLINEAR SE");
        let fit = row(find(&tables, "Goodness-of-Fit Tests"), "Likelihood Ratio");
        close(
            fit[0],
            26.7876576758,
            tolerance,
            "LOGLINEAR likelihood ratio",
        );
        assert_eq!(fit[1], 3.0, "LOGLINEAR df");
    }
}

#[test]
fn a_logit_model_with_a_shifted_covariate_keeps_its_slopes() {
    // logit LOGLINEAR (b given a), b and b BY x deviation coded: R glm(cnt ~ factor(a) +
    // factor(b) + c1 + c2, poisson) with c1 = (b1 - b3) x, c2 = (b2 - b3) x gives LR
    // 4.0249509733, Pearson 3.9296647745 on 2 df, b BY x -1.7331636233 and 0.2666087968; x + 1E6
    // spans the same model (lab/oracles/prep-849-genlog/interaction_shift.R). Before the fix the
    // two b BY xm columns were taken for copies of b: LR 26.83 on 4 df.
    // R's fitted counts, in the table's order (b, then a)
    let fitted = [
        17.86751233,
        9.37425685,
        2.75823082,
        13.16527183,
        15.78618953,
        11.04853864,
        11.96721584,
        16.83955362,
        31.19323054,
    ];
    for cov in ["x", "xm"] {
        let tables = run_on(
            SHIFTED,
            &format!(
                "LOGLINEAR b(1,3) BY a(1,3) WITH {cov} /PRINT=FREQ RESID ESTIM /DESIGN=b b BY {cov}."
            ),
        );
        let fit = find(&tables, "Goodness-of-Fit Tests");
        let lr = row(fit, "Likelihood Ratio");
        close(lr[0], 4.0249509733, 1e-6, "likelihood ratio");
        assert_eq!(lr[1], 2.0, "df with {cov}");
        close(row(fit, "Pearson")[0], 3.9296647745, 1e-6, "Pearson");
        let t = find(&tables, "Parameter Estimates");
        close(parameter(t, 3.0)[0], -1.7331636233, 1e-6, "b(1) BY x");
        close(parameter(t, 4.0)[0], 0.2666087968, 1e-6, "b(2) BY x");
        let cells = find(&tables, "Cell Counts and Residuals");
        let at = cells
            .column_titles()
            .iter()
            .position(|t| t == "Expected Count")
            .expect("Expected Count");
        let expected: Vec<f64> = cells.rows.iter().map(|r| num(&r[at])).collect();
        assert_eq!(expected.len(), fitted.len(), "cells with {cov}");
        for (got, want) in expected.iter().zip(&fitted) {
            close(*got, *want, 1e-6, "expected count");
        }
    }
}

#[test]
fn a_shifted_covariate_crossed_with_a_factor_keeps_its_slopes() {
    // GENLOG a*x: one slope of x per level of a. R glm(cnt ~ factor(a) + factor(b) + s1 + s2 +
    // s3, poisson) with sk = (a = k) x: slopes -1.7414955611, -0.6286066154, -0.0517015715, SE
    // 0.6994955086, 0.7548498867, 0.5603746712, LR 0.8757066891, Pearson 0.8855663728 on 1 df,
    // the same for x + 1E6 (lab/oracles/prep-849-genlog/interaction_shift.R). Before the fix the
    // three a*xm columns were taken for copies of a: LR 26.83 on 4 df.
    for cov in ["x", "xm"] {
        let tables = run_on(
            SHIFTED,
            &format!("GENLOG a b WITH {cov} /PRINT=ESTIM /DESIGN=a b a*{cov}."),
        );
        let fit = find(&tables, "Goodness-of-Fit Tests");
        let lr = row(fit, "Likelihood Ratio");
        close(lr[0], 0.8757066891, 1e-6, "likelihood ratio");
        assert_eq!(lr[1], 1.0, "df with {cov}");
        close(
            row(fit, "Pearson Chi-Square")[0],
            0.8855663728,
            1e-6,
            "Pearson",
        );
        let t = find(&tables, "Parameter Estimates");
        for (level, slope, se) in [
            (1, -1.7414955611, 0.6994955086),
            (2, -0.6286066154, 0.7548498867),
            (3, -0.0517015715, 0.5603746712),
        ] {
            let estimate = row(t, &format!("[a = {level}] * {cov}"));
            close(estimate[0], slope, 1e-6, "slope");
            close(estimate[1], se, 1e-6, "SE of the slope");
        }
    }
}

#[test]
fn a_covariate_term_before_its_factor_keeps_every_column() {
    // The same models with the covariate's columns before its factor's. R glm, same fits at
    // shifts 0, 1E6 and 1E8 (lab/oracles/prep-849-genlog/interaction_order.R):
    // a*x a b: as a b a*x, LR 0.8757066891 on 1 df, slopes -1.7414955611, -0.6286066154,
    // -0.0517015715. x a*x a b: the third slope column repeats x and is left out (glm aliases
    // it), x -0.0517015715 (SE 0.5603746712), [a = 1] * x -1.6897939895 (SE 0.3846265013),
    // [a = 2] * x -0.5769050439 (SE 0.4329248611). Logit b BY x b: as b b BY x, LR 4.0249509733
    // on 2 df. xk, constant within a = 1: a*xk a b has 7 columns, LR 7.5074304877 on 2 df.
    // Before the fix the columns of a after a*xm were taken for copies of it.
    let slopes = [
        (1, -1.7414955611, 0.6994955086),
        (2, -0.6286066154, 0.7548498867),
        (3, -0.0517015715, 0.5603746712),
    ];
    let data = format!("{SHIFTED}COMPUTE xk = x.\nIF (a = 1) xk = 1.5.\nCOMPUTE xkm = xk + 1E6.\n");
    for (cov, k) in [("x", "xk"), ("xm", "xkm")] {
        let tables = run_on(
            &data,
            &format!("GENLOG a b WITH {cov} /PRINT=ESTIM /DESIGN=a*{cov} a b."),
        );
        let lr = row(find(&tables, "Goodness-of-Fit Tests"), "Likelihood Ratio");
        close(lr[0], 0.8757066891, 1e-6, "a*x a b likelihood ratio");
        assert_eq!(lr[1], 1.0, "a*x a b df with {cov}");
        let t = find(&tables, "Parameter Estimates");
        for (level, slope, se) in slopes {
            let estimate = row(t, &format!("[a = {level}] * {cov}"));
            close(estimate[0], slope, 1e-6, "a*x a b slope");
            close(estimate[1], se, 1e-6, "a*x a b SE of the slope");
        }

        let tables = run_on(
            &data,
            &format!("GENLOG a b WITH {cov} /PRINT=ESTIM /DESIGN={cov} a*{cov} a b."),
        );
        let lr = row(find(&tables, "Goodness-of-Fit Tests"), "Likelihood Ratio");
        close(lr[0], 0.8757066891, 1e-6, "x a*x a b likelihood ratio");
        assert_eq!(lr[1], 1.0, "x a*x a b df with {cov}");
        let t = find(&tables, "Parameter Estimates");
        for (name, slope, se) in [
            (cov.to_string(), -0.0517015715, 0.5603746712),
            (format!("[a = 1] * {cov}"), -1.6897939895, 0.3846265013),
            (format!("[a = 2] * {cov}"), -0.5769050439, 0.4329248611),
        ] {
            let estimate = row(t, &name);
            close(estimate[0], slope, 1e-6, "x a*x a b slope");
            close(estimate[1], se, 1e-6, "x a*x a b SE of the slope");
        }
        let third = format!("[a = 3] * {cov}");
        let r = t
            .rows
            .iter()
            .find(|r| label(&r[0]) == third)
            .unwrap_or_else(|| panic!("no row {third}"));
        assert!(matches!(r[2], Cell::Empty), "{third} is redundant");

        let tables = run_on(
            &data,
            &format!("LOGLINEAR b(1,3) BY a(1,3) WITH {cov} /PRINT=ESTIM /DESIGN=b BY {cov} b."),
        );
        let lr = row(find(&tables, "Goodness-of-Fit Tests"), "Likelihood Ratio");
        close(lr[0], 4.0249509733, 1e-6, "b BY x b likelihood ratio");
        assert_eq!(lr[1], 2.0, "b BY x b df with {cov}");
        let t = find(&tables, "Parameter Estimates");
        close(parameter(t, 1.0)[0], -1.7331636233, 1e-6, "b(1) BY x first");
        close(parameter(t, 2.0)[0], 0.2666087968, 1e-6, "b(2) BY x first");

        let tables = run_on(
            &data,
            &format!("GENLOG a b WITH {k} /PRINT=ESTIM /DESIGN=a*{k} a b."),
        );
        let fit = find(&tables, "Goodness-of-Fit Tests");
        let lr = row(fit, "Likelihood Ratio");
        close(lr[0], 7.5074304877, 1e-6, "a*xk a b likelihood ratio");
        assert_eq!(lr[1], 2.0, "a*xk a b df with {k}");
        close(
            row(fit, "Pearson Chi-Square")[0],
            7.2767457659,
            1e-6,
            "a*xk a b Pearson",
        );
    }
}

#[test]
fn a_covariate_that_repeats_the_constant_is_still_redundant() {
    // c = 5 in every cell is the constant again; c = x + 1E6 beside x repeats x and the constant
    let tables = run_on(
        SHIFTED,
        "COMPUTE c = 5.
GENLOG a b WITH x c /PRINT=ESTIM /DESIGN=a b c.",
    );
    let t = find(&tables, "Parameter Estimates");
    let c = t.rows.iter().find(|r| label(&r[0]) == "c").expect("row c");
    assert!(
        matches!(c[2], statscraft_engine::Cell::Empty),
        "c has no SE"
    );
    let tables = run_on(
        SHIFTED,
        "GENLOG a b WITH x xm /PRINT=ESTIM /DESIGN=a b x xm.",
    );
    let t = find(&tables, "Parameter Estimates");
    let xm = t
        .rows
        .iter()
        .find(|r| label(&r[0]) == "xm")
        .expect("row xm");
    assert!(
        matches!(xm[2], statscraft_engine::Cell::Empty),
        "xm has no SE"
    );
    let fit = row(find(&tables, "Goodness-of-Fit Tests"), "Likelihood Ratio");
    close(fit[0], 26.7876576758, 1e-6, "likelihood ratio with x");
}

/// A 3 x 3 table whose third column is empty.
const EMPTY_COLUMN: &str = "DATA LIST FREE / a b cnt.
BEGIN DATA
1 1 12
1 2 30
1 3 0
2 1 25
2 2 9
2 3 0
3 1 7
3 2 18
3 3 0
END DATA.
WEIGHT BY cnt.
";

#[test]
fn cells_whose_fit_heads_for_zero_are_fitted_as_zero() {
    // Under independence the fit of the empty column is exactly 0 (R loglin, closed form), LR
    // 19.136818732; the manual's df is cells less parameters less cells fitted as 0, 9 - 5 - 3 = 1.
    // R glm with a = 1 as reference: a3 -0.518794 (SE 0.252605), so with a = 3 as reference
    // [a = 1] is 0.518794; the parameters that keep the third column at 0 have no finite estimate
    // (glm: b3 -34.96 with SE 3.6E6). lab/oracles/w3b-loglinear-audit/zero_fitted.R. Before the fix
    // df was 4 and [b = 1] showed 11.35, a number that grew with the iterations.
    let tables = run_on(EMPTY_COLUMN, "GENLOG a b /PRINT=FREQ ESTIM /DESIGN=a b.");
    let fit = row(find(&tables, "Goodness-of-Fit Tests"), "Likelihood Ratio");
    close(fit[0], 19.136818732, 1e-6, "likelihood ratio");
    assert_eq!(fit[1], 1.0, "df");
    let t = find(&tables, "Parameter Estimates");
    let a1 = row(t, "[a = 1]");
    close(a1[0], 0.518794, 1e-5, "[a = 1]");
    close(a1[1], 0.252605, 1e-5, "SE of [a = 1]");
    for name in ["Constant", "[b = 1]", "[b = 2]"] {
        let r = t
            .rows
            .iter()
            .find(|r| label(&r[0]) == name)
            .unwrap_or_else(|| panic!("no row {name}"));
        assert!(
            r[1..]
                .iter()
                .all(|c| matches!(c, statscraft_engine::Cell::Empty)),
            "{name} has no finite estimate: {r:?}"
        );
    }
    assert!(t.caption.as_deref().unwrap_or("").contains("infinite"));

    // LOGLINEAR shows no estimates when an expected count is 0; the counts 20 0 6 15 fitted
    // saturated without DELTA put the second cell at 0. Before the fix a BY b was 3.000 at the
    // default criterion and 4.750 at CONVERGE(1E-6).
    let tables = run_on(
        "DATA LIST FREE / a b cnt.
BEGIN DATA
1 1 20
1 2 0
2 1 6
2 2 15
END DATA.
WEIGHT BY cnt.
",
        "LOGLINEAR a(1,2) b(1,2) /CRITERIA=DELTA(0) /PRINT=ESTIM.",
    );
    assert!(
        !tables.iter().any(|t| t.title == "Parameter Estimates"),
        "no estimates with a cell fitted as 0"
    );
}

#[test]
fn the_infinite_parameters_do_not_depend_on_a_shift_of_a_covariate() {
    // a cell covariate x = a * b beside the empty column: the parameters that head for infinity
    // with the cells fitted as 0 are the same for x and for x + 1E6 (a converged step of 1E-7 in
    // the slope of x + 1E6 moves no cell's fit)
    let data = format!("{EMPTY_COLUMN}COMPUTE x = a * b.\nCOMPUTE xm = x + 1E6.\n");
    let empty_rows = |name: &str| -> Vec<String> {
        let tables = run_on(
            &data,
            &format!("GENLOG a b WITH {name} /PRINT=ESTIM /DESIGN=a b {name}."),
        );
        let t = find(&tables, "Parameter Estimates");
        t.rows
            .iter()
            .filter(|r| {
                r[1..]
                    .iter()
                    .all(|c| matches!(c, statscraft_engine::Cell::Empty))
            })
            .map(|r| label(&r[0]).replace(name, "x"))
            .collect()
    };
    let plain = empty_rows("x");
    assert!(
        !plain.is_empty(),
        "the empty column makes parameters infinite"
    );
    assert_eq!(empty_rows("xm"), plain);
}

#[test]
fn cells_fitted_as_zero_are_named_under_the_tables_that_they_change() {
    let caption = |tables: &[statscraft_engine::Table], title: &str| {
        find(tables, title).caption.clone().unwrap_or_default()
    };
    // GENLOG: the third column is fitted as 0, so the df leaves 3 cells out (9 - 5 - 3 = 1) and
    // their standardized and adjusted residuals have no spread
    let tables = run_on(
        EMPTY_COLUMN,
        "GENLOG a b /PRINT=FREQ ZRESID ADJRESID /DESIGN=a b.",
    );
    let fit = caption(&tables, "Goodness-of-Fit Tests");
    assert!(
        fit.contains("3 of the 9 cells have a count of 0 that the model fits as 0"),
        "{fit}"
    );
    let cells = find(&tables, "Cell Counts and Residuals");
    assert!(cells.rows.iter().any(|r| r.last() == Some(&Cell::Empty)));
    let note = caption(&tables, "Cell Counts and Residuals");
    assert!(
        note.contains("An empty residual belongs to a cell fitted as 0"),
        "{note}"
    );
    // the multinomial model: the same cells, the same reason
    let tables = run_on(
        EMPTY_COLUMN,
        "GENLOG a BY b /MODEL=MULTINOMIAL /PRINT=FREQ ZRESID ADJRESID /DESIGN=a b.",
    );
    let note = caption(&tables, "Cell Counts and Residuals");
    assert!(note.contains("An empty residual belongs to"), "{note}");
    // without such cells there is no note
    let full = EMPTY_COLUMN
        .replace("1 3 0", "1 3 4")
        .replace("2 3 0", "2 3 5")
        .replace("3 3 0", "3 3 2");
    let tables = run_on(&full, "GENLOG a b /PRINT=FREQ ZRESID ADJRESID /DESIGN=a b.");
    assert_eq!(caption(&tables, "Goodness-of-Fit Tests"), "");
    assert_eq!(caption(&tables, "Cell Counts and Residuals"), "");
    // the saturated model has no degrees of freedom, so Sig. is empty and the table says why
    let tables = run_on(&full, "GENLOG a b /DESIGN=a b a*b.");
    assert_eq!(
        caption(&tables, "Goodness-of-Fit Tests"),
        "Sig. is empty: the model has no degrees of freedom."
    );

    // LOGLINEAR: the same cells
    let tables = run_on(
        EMPTY_COLUMN,
        "LOGLINEAR a(1,3) b(1,3) /PRINT=FREQ RESID /DESIGN=a b.",
    );
    let fit = caption(&tables, "Goodness-of-Fit Tests");
    assert!(fit.contains("3 cells with a count of 0"), "{fit}");
    let note = caption(&tables, "Cell Counts and Residuals");
    assert!(
        note.contains("An empty residual belongs to a cell fitted as 0"),
        "{note}"
    );
}
