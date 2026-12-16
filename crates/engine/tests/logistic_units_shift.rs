//! LOGISTIC REGRESSION with a covariate in large units or far from 0, and the case labels of ID.
//! Invented data (40 cases, lab/oracles/logistic-2/logistic_data.sps); the expected numbers are
//! from R glm (binomial, run to 1e-14): lab/oracles/logistic-1/bcon_units.R and
//! lab/oracles/logistic-2/leverage_shift.R, with their output next to them.

use crate::common::{column, find, label, num, run_on};
use statscraft_engine::Table;

const DATA: &str = "DATA LIST FREE /y x g z w.
BEGIN DATA
1 0.51 1 0 0.73
1 1.05 2 2.1 1.84
1 1.18 3 2.9 1.99
0 -0.95 1 2.8 1.48
1 2.25 2 4.8 1.52
0 -1.8 3 2.9 1.62
1 2.31 1 1 0.92
1 3.75 2 4 1.31
0 0.33 3 3.9 1.15
1 1.82 1 0.5 1.36
1 1.65 2 0.3 0.71
1 1.73 3 4.6 0.75
0 -0.43 1 4.6 0.4
1 1.04 2 3.6 0.57
0 -0.48 3 4.2 2.39
1 0.13 1 2.3 1.77
1 1.15 2 3.2 0.82
0 -0.03 3 0.4 2.3
1 1.31 1 1 0.59
1 0.71 2 1.9 1.07
0 -0.52 3 4.8 0.91
1 2.85 1 2.7 2.29
1 0.4 2 3.5 0.56
0 1.41 3 0.2 0.32
1 1.44 1 3.3 2.16
1 4.28 2 2.6 2.01
1 1.09 3 0.3 2.23
1 0.61 1 0.9 1.99
0 0.39 2 3 0.35
1 2.51 3 4.5 0.84
1 0 1 1.5 1.2
1 2.8 2 0.9 0.74
1 1.25 3 4.3 0.25
0 0.22 1 2 2.33
0 -1.15 2 3.8 1.89
1 1.42 3 1.2 0.6
0 1.83 1 1.9 0.34
1 0.39 2 2.5 0.99
1 1.23 3 4.1 0.97
0 -1.2 1 0.4 1.73
END DATA.
";

/// The numbers of the row of the equation table that names `name`, by column.
fn coefficient(t: &Table, name: &str, col: &str) -> f64 {
    let r = t
        .rows
        .iter()
        .find(|r| r.iter().any(|c| label(c) == name))
        .unwrap_or_else(|| panic!("no row {name}"));
    num(&r[column(t, col)])
}

fn close(actual: f64, expected: f64, relative: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= relative * expected.abs(),
        "{what}: {actual} is not {expected}"
    );
}

#[test]
fn a_covariate_in_large_units_is_fitted_to_the_end() {
    // Twelve cases; R glm: slope of x 0.668378 (so 6.683778e-8 for x * 1E7), Wald 1.780205.
    // Before the fix BCON was met after one Newton step (5.838e-8, Wald 1.48): a coefficient of
    // 1E-7 always changes by less than 0.001.
    let tables = run_on(
        "DATA LIST FREE /x y.
BEGIN DATA
-2.4 0 -1.9 0 -1.3 1 -0.8 0 -0.5 1 -0.2 0 0.2 1 0.5 0 0.8 1 1.3 0 1.9 1 2.4 1
END DATA.
COMPUTE x7 = x * 1E7.
",
        "LOGISTIC REGRESSION VARIABLES = y WITH x7.",
    );
    // the last table of that name is the fitted model's, the first is block 0's
    let t = tables
        .iter()
        .rev()
        .find(|t| t.title == "Variables in the Equation")
        .expect("the equation");
    close(coefficient(t, "x7", "B"), 6.683778e-8, 1e-5, "B of x7");
    close(coefficient(t, "x7", "Wald"), 1.780205, 1e-5, "Wald of x7");
}

#[test]
fn case_statistics_do_not_depend_on_a_shift_of_the_covariate() {
    // R glm on y ~ x; leverage, SRESID, Cook and the DFBETA of x do not change when x moves by
    // 1E8 (case 24: 0.047361, -2.234953, 0.487039, -0.368633; case 37: lever 0.039289, Cook
    // 0.919293). Before the fix x' C x on the given scale lost its digits: case 24 had a
    // leverage of 0.1162 and a Cook distance of 1.2886.
    let tables = run_on(
        DATA,
        "COMPUTE x8 = x + 1E8.
LOGISTIC REGRESSION VARIABLES = y WITH x8
  /CASEWISE PRED SRESID LEVER COOK DFBETA OUTLIER(1.8).",
    );
    let t = find(&tables, "Casewise List");
    let case = |k: f64| {
        t.rows
            .iter()
            .find(|r| matches!(r[0], statscraft_engine::Cell::Number(v) if v == k))
            .unwrap_or_else(|| panic!("no case {k}"))
    };
    let at = |name: &str| column(t, name);
    let r24 = case(24.0);
    close(
        num(&r24[at("Lever")]),
        0.047361,
        1e-4,
        "leverage of case 24",
    );
    close(
        num(&r24[at("SResid")]),
        -2.234953,
        1e-5,
        "SRESID of case 24",
    );
    close(num(&r24[at("Cook")]), 0.487039, 1e-5, "Cook of case 24");
    close(
        num(&r24[at("x8")]),
        -0.368633,
        1e-5,
        "DFBETA of x8, case 24",
    );
    let r37 = case(37.0);
    close(
        num(&r37[at("Lever")]),
        0.039289,
        1e-4,
        "leverage of case 37",
    );
    close(num(&r37[at("Cook")]), 0.919293, 1e-5, "Cook of case 37");
}

#[test]
fn id_shows_the_value_label_cut_to_eight_characters() {
    // The ID subcommand labels a case with the value label of its ID value (its first eight
    // characters), the value where there is no label; a string shows its first eight characters.
    let tables = run_on(
        DATA,
        "COMPUTE idv = g.
VALUE LABELS idv 1 'Lakeside' 2 'Hillcrest Valley'.
STRING code (A12).
COMPUTE code = CONCAT('Station', STRING(g, F1.0), 'ABCD').
LOGISTIC REGRESSION VARIABLES = y WITH x /ID=idv /CASEWISE PRED OUTLIER(1.5).
LOGISTIC REGRESSION VARIABLES = y WITH x /ID=code /CASEWISE PRED OUTLIER(1.5).
VALUE LABELS code 'Station1ABCD' 'North gate entrance'.
LOGISTIC REGRESSION VARIABLES = y WITH x /ID=code /CASEWISE PRED OUTLIER(1.5).",
    );
    let lists: Vec<&Table> = tables
        .iter()
        .filter(|t| t.title == "Casewise List")
        .collect();
    assert_eq!(lists.len(), 3);
    // case 24 has g = 3 (no label), case 37 has g = 1
    let id_of = |t: &Table, k: f64| {
        let r = t
            .rows
            .iter()
            .find(|r| matches!(r[0], statscraft_engine::Cell::Number(v) if v == k))
            .unwrap_or_else(|| panic!("no case {k}"));
        label(&r[1])
    };
    assert_eq!(id_of(lists[0], 37.0), "Lakeside");
    assert_eq!(id_of(lists[0], 24.0), "3");
    assert_eq!(id_of(lists[1], 37.0), "Station1");
    // a string with a value label shows the label, cut the same way
    assert_eq!(id_of(lists[2], 37.0), "North ga");
    assert_eq!(id_of(lists[2], 24.0), "Station3");
}

// Synthetic data and Newton estimates from lab/oracles/shift-sweep/logistic/test_oracle.R.
const CROSSED: &str = "DATA LIST FREE /g x bin.
BEGIN DATA
1 2.66 0 2 2.83 1 3 2.26 1 1 1.49 0 2 2.61 0 3 1.78 0
1 3.36 1 2 2.49 1 3 1.46 0 1 1.77 0 2 2.54 1 3 2 0
1 3.09 1 2 3.33 1 3 1.31 0 1 1.59 0 2 1.3 1 3 2.29 1
1 3.35 1 2 3.09 0 3 2.07 1 1 1.21 0 2 2.92 1 3 3.26 1
1 2.85 1 2 1 1 3 3.2 1 1 3.77 0 2 2.9 1 3 2.01 0
1 3.42 1 2 1.72 1 3 2.45 0 1 1.07 1 2 2.63 1 3 2.06 0
1 1.74 0 2 2.33 1 3 2.67 1 1 2.66 1 2 3.48 0 3 3.59 0
1 3.56 1 2 2.35 1 3 1.61 0 1 1.83 0 2 1.08 1 3 2.3 1
END DATA.
COMPUTE xm = x + 1E6.
COMPUTE xb = x * 10 + 1E8.
COMPUTE xs = x * 1E-70.
";

fn last<'a>(tables: &'a [Table], title: &str) -> &'a Table {
    tables.iter().rev().find(|t| t.title == title).expect(title)
}

#[test]
fn crossed_slopes_keep_their_fit_in_either_order() {
    for (x, unit, group, se, corr) in [
        ("x", 1.0, 0.667292203906, 3.05989258402, 0.290311449638),
        ("xm", 1.0, 296703.615335, 1261925.50087, 0.369034220615),
        ("xb", 10.0, 2967030.14526, 12619228.4735, 0.369034421707),
        ("xs", 1e-70, 0.667292203906, 3.05989258402, 0.290311449638),
    ] {
        for method in [
            format!("ENTER g {x} g BY {x}"),
            format!("ENTER g BY {x} g {x}"),
            format!("ENTER g {x} /METHOD=FSTEP g BY {x}"),
        ] {
            let (engine, tables) = crate::common::engine_run_on(
                CROSSED,
                &format!(
                    "LOGISTIC REGRESSION bin /METHOD={method} /CATEGORICAL=g
                     /CRITERIA=BCON(1E-6) ITERATE(50) /PRINT=CORR /SAVE=PRED(prob) LEVER(h)."
                ),
            );
            let summary = last(&tables, "Model Summary");
            close(num(&summary.rows[0][1]), 47.542588654, 1e-10, &method);
            let eq = last(&tables, "Variables in the Equation");
            let slope = format!("g(2) by {x}");
            close(
                coefficient(eq, &slope, "B") * unit,
                -4.766352531,
                1e-8,
                &method,
            );
            close(
                coefficient(eq, &slope, "S.E.") * unit,
                2.334990185,
                1e-8,
                &method,
            );
            close(coefficient(eq, "g(1)", "B"), group, 1e-8, &method);
            close(coefficient(eq, "g(1)", "S.E."), se, 1e-8, &method);
            let matrix = last(&tables, "Correlation Matrix");
            close(coefficient(matrix, "g(1)", "g(2)"), corr, 1e-8, &method);
            for (name, value) in [("prob", 0.5625684267), ("h", 0.08716820403)] {
                close(
                    crate::common::saved(&engine, name)[0].unwrap(),
                    value,
                    1e-8,
                    &method,
                );
            }
            if method.contains("FSTEP") {
                continue;
            }
            let scores = find(&tables, "Variables not in the Equation");
            close(
                coefficient(scores, "Overall Statistics", "Score"),
                14.490764426,
                1e-8,
                &method,
            );
            assert_eq!(coefficient(scores, "Overall Statistics", "df"), 5.0);
        }
    }
}

#[test]
fn the_score_uses_only_the_columns_being_tested_or_already_fitted() {
    // R score tests on the stored xb values, using a weighted QR of the null design.
    for (terms, ll) in [("g BY xb", 59.55324698028), ("h g BY xb", 52.93026959515)] {
        let t = run_on(
            CROSSED,
            &format!(
                "COMPUTE h = MOD($CASENUM, 5) < 2.
             LOGISTIC REGRESSION bin WITH g h xb /CATEGORICAL=g h /METHOD=ENTER {terms}
             /CRITERIA=BCON(1E-6)."
            ),
        );
        let scores = find(&t, "Variables not in the Equation");
        close(
            coefficient(scores, "g by xb", "Score"),
            5.3142853026,
            1e-8,
            terms,
        );
        close(num(&find(&t, "Model Summary").rows[0][1]), ll, 1e-10, terms);
    }

    let t = run_on(
        CROSSED,
        "LOGISTIC REGRESSION bin /METHOD=ENTER g BY xb g xb /CATEGORICAL=g /ORIGIN
         /CRITERIA=BCON(1E-6) ITERATE(50).",
    );
    let scores = find(&t, "Variables not in the Equation");
    close(
        coefficient(scores, "Overall Statistics", "Score"),
        12.439981323735,
        1e-9,
        "null score",
    );
    close(
        num(&find(&t, "Model Summary").rows[0][1]),
        50.78913468486,
        1e-10,
        "ORIGIN",
    );
    close(
        coefficient(find(&t, "Variables in the Equation"), "xb", "B"),
        -2.51314316375e-9,
        1e-7,
        "ORIGIN",
    );
}

#[test]
fn forward_entry_brackets_the_score_probability_in_either_order() {
    // The two R scores are 7.711999149 and 7.711999744 on 2 df.
    for (first, next) in [("g xb", "g BY xb"), ("g BY xb xb", "g")] {
        for (pin, blocks) in [("0.0211524", 1), ("0.0211525", 2)] {
            let t = run_on(
                CROSSED,
                &format!(
                    "LOGISTIC REGRESSION bin /CATEGORICAL=g
                     /METHOD=ENTER {first} /METHOD=FSTEP {next}
                     /CRITERIA=PIN({pin}) BCON(1E-6) ITERATE(50)."
                ),
            );
            assert_eq!(
                t.iter().filter(|t| t.title == "Model Summary").count(),
                blocks,
                "{first}, PIN({pin})"
            );
        }
    }
}

#[test]
fn several_products_can_precede_their_factor() {
    let t = run_on(
        CROSSED,
        "COMPUTE h = MOD($CASENUM, 5) - 2.
         LOGISTIC REGRESSION bin /CATEGORICAL=g /METHOD=ENTER g BY h g BY xb g
         /CRITERIA=BCON(1E-6) ITERATE(50).",
    );
    let scores = find(&t, "Variables not in the Equation");
    close(
        coefficient(scores, "Overall Statistics", "Score"),
        15.487355986,
        1e-8,
        "joint score",
    );
    close(
        num(&find(&t, "Model Summary").rows[0][1]),
        42.34645272137,
        1e-10,
        "joint fit",
    );
}

#[test]
fn a_true_alias_loses_the_later_column_only() {
    for (terms, dropped) in [("g g BY xb", "g(1) by xb"), ("g BY xb g", "g(1)")] {
        let (engine, t) = crate::common::engine_run_on(
            CROSSED,
            &format!(
                "IF (g = 1) xb = 1E8.
             LOGISTIC REGRESSION bin /CATEGORICAL=g /METHOD=ENTER {terms}
             /CRITERIA=BCON(1E-6) ITERATE(50)."
            ),
        );
        let warnings = engine.warnings();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].starts_with(&format!("{dropped} is a linear combination")),
            "{warnings:?}"
        );
        close(
            num(&find(&t, "Model Summary").rows[0][1]),
            55.32119587521,
            1e-10,
            terms,
        );
    }
}

#[test]
fn crossed_slopes_respect_case_weights_and_eps() {
    let (engine, t) = crate::common::engine_run_on(
        CROSSED,
        "COMPUTE w = 1 + MOD($CASENUM, 5) / 4.
         WEIGHT BY w.
         LOGISTIC REGRESSION bin /METHOD=ENTER g xb xb BY g /CATEGORICAL=g
         /CRITERIA=BCON(1E-6) ITERATE(50) /SAVE=PRED(prob).",
    );
    close(
        num(&find(&t, "Model Summary").rows[0][1]),
        70.72836356577,
        1e-10,
        "weighted fit",
    );
    close(
        crate::common::saved(&engine, "prob")[0].unwrap(),
        0.56810451496,
        1e-9,
        "weighted prediction",
    );

    for (eps, df) in [("0.05", 4.0), ("1E-12", 6.0)] {
        let t = run_on(
            CROSSED,
            &format!(
                "COMPUTE similar = xb + MOD($CASENUM, 5) / 10.
             LOGISTIC REGRESSION bin /METHOD=ENTER g g BY xb g BY similar /CATEGORICAL=g
             /CRITERIA=EPS({eps})."
            ),
        );
        let scores = find(&t, "Variables not in the Equation");
        assert_eq!(coefficient(scores, "Overall Statistics", "df"), df, "{eps}");
    }
}
