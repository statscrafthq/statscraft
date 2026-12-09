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
