//! MATRIX=IN and MATRIX=OUT of REGRESSION, PARTIAL CORR, RELIABILITY and ONEWAY on synthetic
//! data. Every procedure is checked by a round trip: the tables that need no cases come out
//! the same from the matrix its own run wrote as from the data; and the matrix of a MATRIX
//! DATA command with invented numbers gives what a textbook computation from the covariance
//! matrix gives (done in R).

pub(crate) use crate::common::run;
pub(crate) use crate::common::run_error;
use statscraft_data::Values;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

/// The tables of `title` hold the same numbers (and the same text) in both runs.
pub fn same(a: &[Table], b: &[Table], title: &str) {
    let find = |t: &'_ [Table]| -> Vec<Vec<Cell>> {
        t.iter()
            .filter(|t| t.title == title)
            .flat_map(|t| t.rows.clone())
            .collect()
    };
    let (x, y) = (find(a), find(b));
    assert!(!x.is_empty(), "no table {title}");
    assert_eq!(x.len(), y.len(), "{title}: rows");
    for (r, (ra, rb)) in x.iter().zip(&y).enumerate() {
        for (c, (ca, cb)) in ra.iter().zip(rb).enumerate() {
            match (ca, cb) {
                (Cell::Number(p), Cell::Number(q)) => assert!(
                    (p - q).abs() <= 1e-9 * p.abs().max(1.0),
                    "{title} row {r} column {c}: {p} against {q}"
                ),
                (p, q) => assert_eq!(
                    format!("{p:?}"),
                    format!("{q:?}"),
                    "{title} row {r} column {c}"
                ),
            }
        }
    }
}

pub fn value(engine: &Engine, name: &str, case: usize) -> Option<f64> {
    let data = engine.dataset().expect("data");
    match data.variable(name).expect("variable").values() {
        Values::Numeric(v) => v.get(case),
        Values::String(_) => None,
    }
}

pub fn texts(engine: &Engine, name: &str) -> Vec<String> {
    let data = engine.dataset().expect("data");
    match data.variable(name).expect("variable").values() {
        Values::String(v) => (0..data.case_count())
            .map(|k| v.get(k).trim().to_string())
            .collect(),
        Values::Numeric(_) => panic!("{name} is numeric"),
    }
}

pub fn number(tables: &[Table], title: &str, row: usize, column: &str) -> f64 {
    let table = tables.iter().find(|t| t.title == title).expect("table");
    let c = table
        .column_titles()
        .iter()
        .position(|t| t == column)
        .unwrap_or_else(|| panic!("{title}: no column {column} in {:?}", table.column_titles()));
    match &table.rows[row][c] {
        Cell::Number(n) => *n,
        other => panic!("{other:?}"),
    }
}

const PAY: &str = "DATA LIST FREE /y x1 x2 g.
BEGIN DATA
12.1 3 5.5 1  9.4 2 4.1 1 15.0 5 6.2 1 11.2 4 5.0 1 13.8 4 7.1 1 10.3 3 4.4 1
 8.9 1 3.9 2 14.2 5 6.8 2 10.9 3 5.9 2 16.5 6 7.7 2 12.6 4 6.0 2  9.1 2 4.7 2
END DATA.
";

const PAY_GAPS: &str = "DATA LIST FREE /y x1 x2 g.
BEGIN DATA
12.1 3 5.5 1  9.4 2 4.1 1 15.0 5 . 1 11.2 4 5.0 1 13.8 . 7.1 1 10.3 3 4.4 1
 8.9 1 3.9 2 14.2 5 6.8 2 10.9 3 5.9 2 16.5 6 7.7 2 12.6 4 6.0 2  9.1 2 4.7 2
END DATA.
";

const EQUATION: &str = "/VARIABLES=y x1 x2 /DEPENDENT=y /METHOD=ENTER x1 x2.";

fn compare_round_trip(data: &str, lead: &str, equation: &str) {
    let direct = run(
        &mut Engine::default(),
        &format!("{data}REGRESSION {lead} {equation}"),
    );
    let mut engine = Engine::default();
    let _ = run(
        &mut engine,
        &format!("{data}REGRESSION MATRIX OUT(*) {lead} {equation}"),
    );
    // the matrix replaced the active dataset
    assert_eq!(texts(&engine, "ROWTYPE_")[0], "MEAN");
    let again = run(
        &mut engine,
        &format!("REGRESSION MATRIX IN(*) {lead} {equation}"),
    );
    for title in ["Model Summary", "ANOVA", "Coefficients"] {
        same(&direct, &again, title);
    }
}

#[test]
fn regression_matrix_round_trip_listwise() {
    compare_round_trip(PAY, "", EQUATION);
}

#[test]
fn regression_matrix_round_trip_through_the_origin() {
    let mut engine = Engine::default();
    let direct = run(&mut engine, &format!("{PAY}REGRESSION /ORIGIN {EQUATION}"));
    let _ = run(
        &mut engine,
        &format!("REGRESSION MATRIX=OUT(*) /ORIGIN {EQUATION}"),
    );
    let kinds = texts(&engine, "ROWTYPE_");
    assert!(
        kinds.contains(&"OCORR".to_string()) && !kinds.contains(&"CORR".to_string()),
        "{kinds:?}"
    );
    let again = run(
        &mut engine,
        &format!("REGRESSION MATRIX=IN(*) /ORIGIN {EQUATION}"),
    );
    for title in ["Model Summary", "ANOVA", "Coefficients"] {
        same(&direct, &again, title);
    }
}

#[test]
fn regression_matrix_round_trip_pairwise_writes_the_matrix_of_counts() {
    let mut engine = Engine::default();
    let direct = run(
        &mut engine,
        &format!("{PAY_GAPS}REGRESSION /MISSING=PAIRWISE {EQUATION}"),
    );
    let _ = run(
        &mut engine,
        &format!("REGRESSION MATRIX=OUT(*) /MISSING=PAIRWISE {EQUATION}"),
    );
    // pairwise counts differ, so N comes as a matrix with a record for each variable
    let kinds = texts(&engine, "ROWTYPE_");
    assert_eq!(kinds.iter().filter(|k| *k == "N").count(), 3, "{kinds:?}");
    let again = run(
        &mut engine,
        &format!("REGRESSION MATRIX=IN(*) /MISSING=PAIRWISE {EQUATION}"),
    );
    for title in ["Model Summary", "ANOVA", "Coefficients"] {
        same(&direct, &again, title);
    }
}

#[test]
fn regression_matrix_round_trip_under_split_file() {
    let split = "SORT CASES BY g.\nSPLIT FILE LAYERED BY g.\n";
    let mut engine = Engine::default();
    let direct = run(&mut engine, &format!("{PAY}{split}REGRESSION {EQUATION}"));
    let _ = run(&mut engine, &format!("REGRESSION MATRIX=OUT(*) {EQUATION}"));
    // the split variable leads, and each group has its own records
    let data = engine.dataset().unwrap();
    assert_eq!(data.variable_names().next().unwrap(), "g");
    assert_eq!(
        texts(&engine, "ROWTYPE_")
            .iter()
            .filter(|k| *k == "MEAN")
            .count(),
        2
    );
    let again = run(&mut engine, &format!("REGRESSION MATRIX=IN(*) {EQUATION}"));
    for title in ["Model Summary", "ANOVA", "Coefficients"] {
        same(&direct, &again, title);
    }
}

#[test]
fn regression_matrix_in_from_a_file_with_the_matrix_of_the_run() {
    let dir = std::env::temp_dir().join(format!("sc-regmat-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("m.sav");
    let path = file.to_str().unwrap().replace('\\', "/");
    let mut engine = Engine::default();
    let direct = run(
        &mut engine,
        &format!("{PAY}REGRESSION MATRIX OUT('{path}') {EQUATION}"),
    );
    // the data stay active; the matrix is read from the file
    let again = run(
        &mut engine,
        &format!("REGRESSION MATRIX IN('{path}') {EQUATION}"),
    );
    for title in ["Model Summary", "ANOVA", "Coefficients"] {
        same(&direct, &again, title);
    }
    let _ = std::fs::remove_dir_all(dir);
}

// A matrix made by MATRIX DATA from invented summary numbers: the coefficients solve the
// normal equations of the covariance matrix (computed in R).
#[test]
fn regression_from_matrix_data_gives_the_textbook_solution() {
    let t = run(
        &mut Engine::default(),
        "MATRIX DATA VARIABLES=ROWTYPE_ y x1 x2 /FORMAT=FULL.
BEGIN DATA
MEAN 10 5 3
STDDEV 2 1.5 1
N 40 40 40
CORR 1 .6 .3
CORR .6 1 .2
CORR .3 .2 1
END DATA.
REGRESSION MATRIX=IN(*) /VARIABLES=y x1 x2 /DEPENDENT=y /METHOD=ENTER x1 x2.",
    );
    let coef = |row: usize, column: &str| number(&t, "Coefficients", row, column);
    let b = "Unstandardized Coefficients / B";
    let se = "Unstandardized Coefficients / Std. Error";
    for (row, expected_b, expected_se) in [
        (0, 5.125, 1.078809566179),
        (1, 0.75, 0.174191971235),
        (2, 0.375, 0.261287956853),
    ] {
        assert!((coef(row, b) - expected_b).abs() < 1e-9, "b {row}");
        assert!((coef(row, se) - expected_se).abs() < 1e-9, "se {row}");
    }
    assert!((number(&t, "Model Summary", 0, "R Square") - 0.39375).abs() < 1e-12);
    assert!((number(&t, "ANOVA", 0, "F") - 12.015463917526).abs() < 1e-9);
}

#[test]
fn regression_matrix_in_refuses_what_needs_cases() {
    for (extra, name) in [
        ("/SAVE PRED", "SAVE"),
        ("/RESIDUALS DURBIN", "RESIDUALS"),
        ("/CASEWISE", "CASEWISE"),
        ("/SCATTERPLOT=(y,x1)", "SCATTERPLOT"),
    ] {
        let error = run_error(&format!(
            "{PAY}REGRESSION MATRIX OUT(*) {EQUATION}\nREGRESSION MATRIX IN(*) /VARIABLES=y x1 x2 /DEPENDENT=y /METHOD=ENTER x1 x2 {extra}."
        ));
        assert!(
            error.contains(name) && error.contains("not available"),
            "{error}"
        );
    }
}

// PARTIAL CORR: the same round trips, a matrix written by REGRESSION read by it, and the
// first-order partial of invented correlations (computed in R).
const PARTIAL: &str = "/VARIABLES=x1 x2 BY y(1) /STATISTICS=DESCRIPTIVES CORR";

#[test]
fn partial_corr_matrix_out_holds_the_means_counts_and_partials_of_the_run() {
    for (data, missing, pairs) in [(PAY, "", 1), (PAY_GAPS, "/MISSING=ANALYSIS", 2)] {
        let mut engine = Engine::default();
        let direct = run(
            &mut engine,
            &format!("{data}PARTIAL CORR {PARTIAL} {missing}."),
        );
        let _ = run(
            &mut engine,
            &format!("PARTIAL CORR MATRIX=OUT(*) {PARTIAL} {missing}."),
        );
        let kinds = texts(&engine, "ROWTYPE_");
        let order: Vec<&str> = kinds.iter().map(String::as_str).collect();
        // the variables are the VARIABLES list, not the control; N is a record when all pairs
        // agree and a matrix of records when pairwise counts differ
        assert_eq!(order[..2], ["MEAN", "STDDEV"], "{kinds:?}");
        assert_eq!(
            order.iter().filter(|k| **k == "N").count(),
            if pairs == 1 { 1 } else { 2 }
        );
        assert_eq!(order.iter().filter(|k| **k == "PCORR").count(), 2);
        let coefficient = |t: &[Table], row: usize, column: usize| {
            let table = t.iter().find(|t| t.title == "Correlations").unwrap();
            match &table.rows[row][table.row_headers + column] {
                Cell::Number(n) => *n,
                other => panic!("{other:?}"),
            }
        };
        // the zero-order block has 9 rows (3 variables, 3 statistics each); the first row after it is x1 given y
        let pcorr = kinds.iter().position(|k| k == "PCORR").unwrap();
        let from_file = value(&engine, "x2", pcorr).unwrap();
        assert!((from_file - coefficient(&direct, 9, 1)).abs() < 1e-12);
        let mean = number(&direct, "Descriptive Statistics", 0, "Mean");
        assert!((value(&engine, "x1", 0).unwrap() - mean).abs() < 1e-12);
    }
}

#[test]
fn partial_corr_matrix_out_under_split_file_has_a_set_per_group() {
    let mut engine = Engine::default();
    let _ = run(
        &mut engine,
        &format!(
            "{PAY}SORT CASES BY g.\nSPLIT FILE LAYERED BY g.\nPARTIAL CORR MATRIX=OUT(*) {PARTIAL}."
        ),
    );
    assert_eq!(
        texts(&engine, "ROWTYPE_")
            .iter()
            .filter(|k| *k == "MEAN")
            .count(),
        2
    );
    assert_eq!(
        engine.dataset().unwrap().variable_names().next().unwrap(),
        "g"
    );
}

// A matrix of partials read again: the partial of a partial is the higher-order partial, so
// the coefficient equals the second-order partial of the data (the degrees of freedom cannot,
// the file does not say what was held fixed before).
#[test]
fn partial_corr_reads_its_own_matrix_as_correlations() {
    let data = "DATA LIST FREE /a b c d.
BEGIN DATA
1 2 3 4  2 1 4 3  3 5 3 6  4 3 6 5  5 6 5 8  6 4 8 7  7 8 6 9  8 7 9 8
9 9 7 12 10 8 11 10 11 12 9 13 12 10 13 12
END DATA.
";
    let mut engine = Engine::default();
    let direct = run(
        &mut engine,
        &format!("{data}PARTIAL CORR /VARIABLES=a b BY c d(2)."),
    );
    let _ = run(
        &mut engine,
        "PARTIAL CORR MATRIX=OUT(*) /VARIABLES=a b c BY d(1).",
    );
    let again = run(
        &mut engine,
        "PARTIAL CORR MATRIX=IN(*) /VARIABLES=a b BY c(1).",
    );
    let at = |t: &[Table]| {
        let table = t.iter().find(|t| t.title == "Correlations").unwrap();
        match &table.rows[0][table.row_headers + 1] {
            Cell::Number(n) => *n,
            other => panic!("{other:?}"),
        }
    };
    assert!(
        (at(&direct) - at(&again)).abs() < 1e-10,
        "{} {}",
        at(&direct),
        at(&again)
    );
}

#[test]
fn partial_corr_reads_the_matrix_regression_wrote() {
    let mut engine = Engine::default();
    let direct = run(
        &mut engine,
        &format!("{PAY}PARTIAL CORR /VARIABLES=x1 x2 BY y(1)."),
    );
    let _ = run(&mut engine, &format!("REGRESSION MATRIX=OUT(*) {EQUATION}"));
    let again = run(
        &mut engine,
        "PARTIAL CORR MATRIX=IN(*) /VARIABLES=x1 x2 BY y(1).",
    );
    same(&direct, &again, "Correlations");
}

#[test]
fn partial_corr_from_matrix_data_gives_the_textbook_partial() {
    let t = run(
        &mut Engine::default(),
        "MATRIX DATA VARIABLES=ROWTYPE_ x y z /FORMAT=FULL.
BEGIN DATA
N 30 30 30
CORR 1 .5 .4
CORR .5 1 .3
CORR .4 .3 1
END DATA.
PARTIAL CORR MATRIX=IN(*) /VARIABLES=x y BY z(1).",
    );
    let table = t.iter().find(|t| t.title == "Correlations").unwrap();
    // rows: x Correlation, Significance, df; the column of y is the third value column
    let at = |row: usize| match &table.rows[row][table.row_headers + 1] {
        Cell::Number(n) => *n,
        other => panic!("{other:?}"),
    };
    assert!((at(0) - 0.434633560328).abs() < 1e-10);
    assert!((at(1) - 0.018468425951).abs() < 1e-9);
    assert_eq!(at(2), 27.0);
}

// RELIABILITY: the scale statistics come from N, MEAN, STDDEV and CORR alone, so every table
// that does not look at cases comes out the same from the matrix of its own run.
const ITEMS: &str = "DATA LIST FREE /a b c d g.
BEGIN DATA
1 2 3 4 1  2 1 4 3 1  3 5 3 6 1  4 3 6 5 1  5 6 5 8 1  6 4 8 7 1
7 8 6 9 2  8 7 9 8 2  9 9 7 12 2 10 8 11 10 2 11 12 9 13 2 12 10 13 12 2
END DATA.
";

const SCALE_REQUEST: &str = "/VARIABLES=a b c d /STATISTICS=DESCRIPTIVES SCALE ANOVA HOTELLING /SUMMARY=TOTAL MEANS VARIANCE CORRELATIONS /ICC=MODEL(MIXED)";

#[test]
fn reliability_matrix_round_trip() {
    let mut engine = Engine::default();
    let direct = run(&mut engine, &format!("{ITEMS}RELIABILITY {SCALE_REQUEST}"));
    let _ = run(
        &mut engine,
        &format!("RELIABILITY {SCALE_REQUEST} /MATRIX=OUT(*) NOPRINT."),
    );
    let kinds = texts(&engine, "ROWTYPE_");
    assert_eq!(&kinds[..3], ["N", "MEAN", "STDDEV"], "{kinds:?}");
    assert_eq!(kinds.iter().filter(|k| *k == "CORR").count(), 4);
    let again = run(
        &mut engine,
        &format!("RELIABILITY {SCALE_REQUEST} /MATRIX=IN(*)."),
    );
    let mut compared = 0;
    for t in direct
        .iter()
        .filter(|t| t.title != "Case Processing Summary")
    {
        same(&direct, &again, &t.title);
        compared += 1;
    }
    assert!(compared >= 6, "{compared}");
}

#[test]
fn reliability_matrix_out_with_noprint_shows_nothing_and_without_it_the_analysis() {
    let mut engine = Engine::default();
    let quiet = run(
        &mut engine,
        &format!("{ITEMS}RELIABILITY /VARIABLES=a b c d /MATRIX=OUT(*) NOPRINT."),
    );
    assert!(quiet.is_empty());
    let mut engine = Engine::default();
    let shown = run(
        &mut engine,
        &format!("{ITEMS}RELIABILITY /VARIABLES=a b c d /MATRIX=OUT(*)."),
    );
    assert!(shown.iter().any(|t| t.title == "Reliability Statistics"));
}

#[test]
fn reliability_matrix_round_trip_under_split_file() {
    let mut engine = Engine::default();
    let direct = run(
        &mut engine,
        &format!("{ITEMS}SORT CASES BY g.\nSPLIT FILE LAYERED BY g.\nRELIABILITY {SCALE_REQUEST}"),
    );
    let _ = run(
        &mut engine,
        &format!("RELIABILITY {SCALE_REQUEST} /MATRIX=OUT(*) NOPRINT."),
    );
    assert_eq!(
        texts(&engine, "ROWTYPE_")
            .iter()
            .filter(|k| *k == "MEAN")
            .count(),
        2
    );
    let again = run(
        &mut engine,
        &format!("RELIABILITY {SCALE_REQUEST} /MATRIX=IN(*)."),
    );
    for t in direct
        .iter()
        .filter(|t| t.title == "Reliability Statistics")
    {
        same(&direct, &again, &t.title);
    }
}

#[test]
fn reliability_from_matrix_data_gives_the_textbook_alpha() {
    let t = run(
        &mut Engine::default(),
        "MATRIX DATA VARIABLES=ROWTYPE_ a b c d /FORMAT=FULL.
BEGIN DATA
N 40 40 40 40
MEAN 5 6 7 8
STDDEV 1 2 1.5 2.5
CORR 1 .5 .4 .3
CORR .5 1 .6 .2
CORR .4 .6 1 .5
CORR .3 .2 .5 1
END DATA.
RELIABILITY /VARIABLES=a b c d /MATRIX=IN(*).",
    );
    assert!(
        (number(&t, "Reliability Statistics", 0, "Cronbach's Alpha") - 0.679975801573).abs()
            < 1e-10
    );
    assert!(
        (number(
            &t,
            "Reliability Statistics",
            0,
            "Cronbach's Alpha Based on Standardized Items"
        ) - 0.740740740741)
            .abs()
            < 1e-10
    );
}

#[test]
fn reliability_matrix_in_refuses_what_needs_cases_and_what_the_file_lacks() {
    let error = run_error(&format!(
        "{ITEMS}RELIABILITY /VARIABLES=a b c d /MATRIX=OUT(*) NOPRINT.\nRELIABILITY /VARIABLES=a b c d /STATISTICS=TUKEY /MATRIX=IN(*)."
    ));
    assert!(
        error.contains("Tukey") && error.contains("not available"),
        "{error}"
    );
    let error = run_error(
        "MATRIX DATA VARIABLES=ROWTYPE_ a b /FORMAT=FULL.
BEGIN DATA
MEAN 5 6
STDDEV 1 2
CORR 1 .5
CORR .5 1
END DATA.
RELIABILITY /VARIABLES=a b /MATRIX=IN(*).",
    );
    assert!(error.contains("no N record"), "{error}");
}

#[test]
fn a_matrix_file_with_grouping_variables_is_refused_by_the_correlation_type_readers() {
    let file = "MATRIX DATA VARIABLES=ROWTYPE_ f a b /FACTORS=f /FORMAT=FULL.
BEGIN DATA
N . 40 40
MEAN . 5 6
STDDEV . 1 2
CORR . 1 .5
CORR . .5 1
END DATA.
";
    for command in [
        "RELIABILITY /VARIABLES=a b /MATRIX=IN(*).",
        "PARTIAL CORR MATRIX=IN(*) /VARIABLES=a BY b(1).",
        "REGRESSION MATRIX=IN(*) /VARIABLES=a b /DEPENDENT=a /METHOD=ENTER b.",
    ] {
        let error = run_error(&format!("{file}{command}"));
        assert!(
            error.contains("between ROWTYPE_ and VARNAME_"),
            "{command}: {error}"
        );
    }
}

// ONEWAY: MATRIX=OUT keeps each group's mean, standard deviation and count, which is all the
// analysis of variance, the robust tests, the contrasts and the post hoc tests use.
const GROUPS: &str = "DATA LIST FREE /y1 y2 g.
BEGIN DATA
12 5 1  14 7 1  11 6 1  15 9 1  13 5 1
18 8 2  16 9 2  19 11 2  17 7 2  21 10 2  20 12 2
25 14 3  22 11 3  24 15 3  27 13 3
END DATA.
";

const ONEWAY_REQUEST: &str = "y1 y2 BY g /STATISTICS=DESCRIPTIVES EFFECTS WELCH BROWNFORSYTHE /POLYNOMIAL=2 /CONTRAST=1 0 -1 /POSTHOC=TUKEY GH LSD";

#[test]
fn oneway_matrix_round_trip() {
    let mut engine = Engine::default();
    let direct = run(&mut engine, &format!("{GROUPS}ONEWAY {ONEWAY_REQUEST}."));
    let _ = run(
        &mut engine,
        &format!("ONEWAY {ONEWAY_REQUEST} /MATRIX=OUT(*)."),
    );
    let kinds = texts(&engine, "ROWTYPE_");
    assert_eq!(&kinds[..3], ["MEAN", "STDDEV", "N"], "{kinds:?}");
    assert_eq!(kinds.len(), 9);
    let names: Vec<&str> = engine.dataset().unwrap().variable_names().collect();
    assert_eq!(names, ["ROWTYPE_", "g", "VARNAME_", "y1", "y2"]);
    let again = run(
        &mut engine,
        &format!("ONEWAY {ONEWAY_REQUEST} /MATRIX=IN(*)."),
    );
    let mut compared = 0;
    for t in direct.iter().filter(|t| t.title != "Descriptives") {
        same(&direct, &again, &t.title);
        compared += 1;
    }
    assert!(compared >= 6, "{compared}");
    // the descriptives agree except for the minimum and maximum, which a matrix cannot give
    let (a, b) = (
        direct.iter().find(|t| t.title == "Descriptives").unwrap(),
        again.iter().find(|t| t.title == "Descriptives").unwrap(),
    );
    assert_eq!(a.rows.len(), b.rows.len());
    for (ra, rb) in a.rows.iter().zip(&b.rows) {
        for c in 0..ra.len() {
            let name = &a.column_titles()[c];
            if name == "Minimum" || name == "Maximum" {
                assert!(matches!(rb[c], Cell::Empty), "{name}");
            } else {
                match (&ra[c], &rb[c]) {
                    // the matrix keeps the variance, so a standard deviation may differ in the
                    // last bit
                    (Cell::Number(p), Cell::Number(q)) => {
                        assert!((p - q).abs() <= 1e-12 * p.abs().max(1.0), "{name}: {p} {q}")
                    }
                    (p, q) => assert_eq!(format!("{p:?}"), format!("{q:?}"), "{name}"),
                }
            }
        }
    }
}

#[test]
fn oneway_matrix_round_trip_under_split_file() {
    let data = "DATA LIST FREE /y g s.
BEGIN DATA
1 1 1  3 1 1  2 1 1  6 2 1  7 2 1  5 2 1  4 1 2  6 1 2  5 1 2  9 2 2  12 2 2  10 2 2
END DATA.
";
    let mut engine = Engine::default();
    let direct = run(
        &mut engine,
        &format!("{data}SORT CASES BY s.\nSPLIT FILE LAYERED BY s.\nONEWAY y BY g."),
    );
    let _ = run(&mut engine, "ONEWAY y BY g /MATRIX=OUT(*).");
    assert_eq!(
        texts(&engine, "ROWTYPE_")
            .iter()
            .filter(|k| *k == "MEAN")
            .count(),
        4
    );
    let again = run(&mut engine, "ONEWAY y BY g /MATRIX=IN(*).");
    same(&direct, &again, "ANOVA");
}

#[test]
fn oneway_from_matrix_data_with_the_pooled_variance_gives_the_textbook_anova() {
    let t = run(
        &mut Engine::default(),
        "MATRIX DATA VARIABLES=ROWTYPE_ g y /FACTORS=g.
BEGIN DATA
MEAN 1 10
MEAN 2 12
MEAN 3 15
N 1 10
N 2 12
N 3 8
MSE . 4
DFE . 27
END DATA.
ONEWAY y BY g /POSTHOC=TUKEY /MATRIX=IN(*).",
    );
    let anova = |row: usize, column: &str| number(&t, "ANOVA", row, column);
    assert!((anova(0, "Sum of Squares") - 111.4666666667).abs() < 1e-8);
    assert!((anova(0, "F") - 13.9333333333).abs() < 1e-8);
    assert!((anova(0, "Sig.") - 0.0000696218).abs() < 1e-9);
    assert!((anova(1, "Sum of Squares") - 108.0).abs() < 1e-9);
    assert_eq!(anova(1, "df"), 27.0);
    // Tukey of group 1 against 3: the difference is -5, the p value from the studentized range
    let table = t
        .iter()
        .find(|t| t.title.starts_with("Multiple Comparisons"))
        .expect("post hoc");
    let sig = table
        .column_titles()
        .iter()
        .position(|c| c == "Sig.")
        .unwrap();
    let found = table.rows.iter().any(|r| match r[sig] {
        Cell::Number(p) => (p - 0.0000427422).abs() < 1e-9,
        _ => false,
    });
    assert!(found, "{:?}", table.rows);
}

#[test]
fn oneway_matrix_in_refuses_homogeneity_and_needs_the_variance() {
    let file = "MATRIX DATA VARIABLES=ROWTYPE_ g y /FACTORS=g.
BEGIN DATA
MEAN 1 10
MEAN 2 12
N 1 10
N 2 12
END DATA.
";
    let error = run_error(&format!(
        "{file}ONEWAY y BY g /STATISTICS=HOMOGENEITY /MATRIX=IN(*)."
    ));
    assert!(
        error.contains("homogeneity") && error.contains("not available"),
        "{error}"
    );
    let error = run_error(&format!("{file}ONEWAY y BY g /MATRIX=IN(*)."));
    assert!(
        error.contains("no STDDEV records") && error.contains("MSE and DFE"),
        "{error}"
    );
    let error = run_error(&format!("{file}ONEWAY y BY nosuch /MATRIX=IN(*)."));
    assert!(error.contains("nosuch"), "{error}");
}

#[test]
fn oneway_matrix_in_refuses_a_second_grouping_variable_and_a_variance_of_nothing() {
    let error = run_error(
        "MATRIX DATA VARIABLES=ROWTYPE_ s g y /FACTORS=s g.
BEGIN DATA
MEAN 1 1 10
MEAN 1 2 12
N 1 1 10
N 1 2 12
MSE . . 4
DFE . . 20
END DATA.
ONEWAY y BY g /MATRIX=IN(*).",
    );
    assert!(
        error.contains("more than one variable between ROWTYPE_ and VARNAME_"),
        "{error}"
    );
    // STDDEV records with nothing in them do not count as a variance
    let error = run_error(
        "MATRIX DATA VARIABLES=ROWTYPE_ g y /FACTORS=g.
BEGIN DATA
MEAN 1 10
MEAN 2 12
STDDEV 1 .
STDDEV 2 .
N 1 10
N 2 12
END DATA.
ONEWAY y BY g /MATRIX=IN(*).",
    );
    assert!(error.contains("no STDDEV records"), "{error}");
}

const GAPS: &str = "DATA LIST FREE /a b c d.
BEGIN DATA
-0.77 1.68 8.5 -0.96
-0.82 -0.31 3.9 1.58
-0.14 . 3.28 1.13
-0.28 0.17 5.1 -1.02
0.44 0.56 . -0.26
-1.19 -1.45 2.79 0.69
1.19 0.46 5.48 -1.24
-0.02 0.83 5.76 -0.18
-0.25 -0.02 . 1.31
-0.36 -0.19 7.4 -1.08
1.28 -0.04 5.56 0.23
-0.47 0.02 2.59 .
0.07 -0.61 5.93 -0.49
-0.27 0.13 5.7 -1.67
1.85 1.18 3.82 0.37
-0.84 -1.15 3.29 0.11
-0.08 -1.66 4.51 -0.05
-2.62 -2.16 8.08 -0.08
0.89 0.84 6.09 0.39
-0.71 0.96 8.13 -0.82
1.76 0.89 5.5 -0.61
0.18 -0.69 1.08 -0.4
-0.27 -1.21 3.38 1.29
0.93 -0.24 4 -1.39
-0.69 -0.87 5.61 0.8
END DATA.
";

fn column(engine: &Engine, name: &str) -> Vec<Option<f64>> {
    let rows = texts(engine, "ROWTYPE_").len();
    (0..rows).map(|k| value(engine, name, k)).collect()
}

fn near(got: Option<f64>, want: f64, what: &str) {
    let got = got.unwrap_or(f64::NAN);
    assert!(
        (got - want).abs() <= 1e-9 * want.abs().max(1.0),
        "{what}: {got} against {want}"
    );
}

// The numbers are those of cor(), colMeans() and sd() in R with pairwise (or complete) cases.
#[test]
fn correlations_matrix_out_pairwise_and_listwise() {
    let mut engine = Engine::default();
    let _ = run(
        &mut engine,
        &format!("{GAPS}CORRELATIONS VARIABLES=a b c d /MATRIX=OUT(*)."),
    );
    let kinds = texts(&engine, "ROWTYPE_");
    assert_eq!(
        kinds,
        [
            "MEAN", "STDDEV", "N", "N", "N", "N", "CORR", "CORR", "CORR", "CORR"
        ]
    );
    assert_eq!(texts(&engine, "VARNAME_")[2..6], ["a", "b", "c", "d"]);
    near(value(&engine, "c", 0), 5.02086956522, "mean of c");
    near(value(&engine, "b", 1), 0.9703428350, "sd of b");
    // the counts of the pairs
    near(value(&engine, "c", 3), 22.0, "n of b and c");
    near(value(&engine, "a", 2), 25.0, "n of a");
    near(value(&engine, "d", 5), 24.0, "n of d");
    // the correlations, the diagonal 1
    near(value(&engine, "b", 6), 0.5511196874, "r a b");
    near(value(&engine, "d", 8), -0.4197183028, "r c d");
    near(value(&engine, "c", 9), -0.4197183028, "r d c");
    near(value(&engine, "d", 9), 1.0, "r d d");
    let _ = run(
        &mut engine,
        &format!("{GAPS}CORRELATIONS VARIABLES=a b c d /MISSING=LISTWISE /MATRIX=OUT(*)."),
    );
    assert_eq!(
        texts(&engine, "ROWTYPE_"),
        ["MEAN", "STDDEV", "N", "CORR", "CORR", "CORR", "CORR"]
    );
    // one N for every variable, over the 21 cases with no gap; the means over those cases too
    assert!(column(&engine, "d")[2] == Some(21.0));
    near(value(&engine, "b", 0), -0.16380952381, "listwise mean of b");
    near(value(&engine, "c", 1), 1.8737595262, "listwise sd of c");
    near(value(&engine, "d", 5), -0.3781847540, "listwise r c d");
}

// Only the last list without WITH is written; the active dataset is untouched without `*`.
#[test]
fn correlations_matrix_out_takes_the_last_square_list_and_can_go_to_a_file() {
    let mut engine = Engine::default();
    let _ = run(
        &mut engine,
        &format!("{GAPS}CORRELATIONS VARIABLES=a b /a WITH c d /b c d /MATRIX=OUT(*)."),
    );
    let names = texts(&engine, "VARNAME_");
    assert_eq!(names[names.len() - 3..], ["b", "c", "d"]);
    assert!(engine.dataset().unwrap().variable("a").is_err());
    let path = std::env::temp_dir().join("statscraft_corr_matrix_test.sav");
    let _ = std::fs::remove_file(&path);
    let mut engine = Engine::default();
    let _ = run(
        &mut engine,
        &format!(
            "{GAPS}CORRELATIONS VARIABLES=a b c d /MATRIX=OUT('{}').",
            path.display()
        ),
    );
    // the data stay, the file holds the matrix
    assert!(engine.dataset().unwrap().variable("a").is_ok());
    let t = run(&mut engine, &format!("GET FILE='{}'.", path.display()));
    let _ = t;
    assert_eq!(texts(&engine, "ROWTYPE_")[0], "MEAN");
    let _ = std::fs::remove_file(&path);
    // only OUT is accepted
    let (_, errors) = parse("CORRELATIONS VARIABLES=a b /MATRIX=IN(*).");
    assert!(errors[0].to_string().contains("OUT"));
    // every list with WITH: the tables come, no matrix is written, and a warning says so
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!("{GAPS}CORRELATIONS VARIABLES=a WITH c d /MATRIX=OUT(*)."),
    );
    assert!(t.iter().any(|t| t.title == "Correlations"));
    assert!(engine.dataset().unwrap().variable("a").is_ok());
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("/MATRIX=OUT") && w.contains("WITH")),
        "{:?}",
        engine.warnings()
    );
}

// NONPAR CORR writes N and RHO, or N and TAUB with KENDALL alone; BOTH writes Spearman's only.
#[test]
fn nonpar_corr_matrix_out_writes_rho_or_taub() {
    let mut engine = Engine::default();
    let _ = run(
        &mut engine,
        &format!("{GAPS}NONPAR CORR VARIABLES=a b c d /MATRIX=OUT(*)."),
    );
    assert_eq!(
        texts(&engine, "ROWTYPE_"),
        ["N", "N", "N", "N", "RHO", "RHO", "RHO", "RHO"]
    );
    near(value(&engine, "b", 4), 0.4179169483, "rho a b");
    near(value(&engine, "d", 6), -0.4229249012, "rho c d");
    near(value(&engine, "c", 1), 22.0, "n b c");
    near(value(&engine, "d", 7), 1.0, "rho d d");
    let _ = run(
        &mut engine,
        &format!("{GAPS}NONPAR CORR VARIABLES=a b c d /PRINT=KENDALL /MATRIX=OUT(*)."),
    );
    assert_eq!(texts(&engine, "ROWTYPE_")[4], "TAUB");
    near(value(&engine, "b", 4), 0.3230495338, "tau a b");
    near(value(&engine, "d", 6), -0.2640692641, "tau c d");
    let _ = run(
        &mut engine,
        &format!("{GAPS}NONPAR CORR VARIABLES=a b c d /PRINT=BOTH /MATRIX=OUT(*)."),
    );
    assert_eq!(texts(&engine, "ROWTYPE_")[4], "RHO");
}

// A matrix written by CORRELATIONS is read by the procedures that read a correlation matrix.
#[test]
fn a_correlations_matrix_feeds_regression_and_partial_corr() {
    let direct = run(
        &mut Engine::default(),
        &format!("{PAY}REGRESSION /VARIABLES=y x1 x2 /DEPENDENT=y /METHOD=ENTER x1 x2."),
    );
    let mut engine = Engine::default();
    let _ = run(
        &mut engine,
        &format!("{PAY}CORRELATIONS VARIABLES=y x1 x2 /MATRIX=OUT(*)."),
    );
    let again = run(
        &mut engine,
        "REGRESSION MATRIX IN(*) /VARIABLES=y x1 x2 /DEPENDENT=y /METHOD=ENTER x1 x2.",
    );
    for title in ["Model Summary", "ANOVA", "Coefficients"] {
        same(&direct, &again, title);
    }
}

// Under SPLIT FILE a full set of records is written for every group.
#[test]
fn correlations_matrix_out_under_split_file_writes_a_set_per_group() {
    let mut engine = Engine::default();
    let _ = run(
        &mut engine,
        &format!(
            "{PAY}SORT CASES BY g.\nSPLIT FILE BY g.\nCORRELATIONS VARIABLES=y x1 x2 /MATRIX=OUT(*)."
        ),
    );
    let kinds = texts(&engine, "ROWTYPE_");
    assert_eq!(kinds.iter().filter(|k| *k == "CORR").count(), 6);
    assert_eq!(kinds.iter().filter(|k| *k == "MEAN").count(), 2);
    near(value(&engine, "g", 0), 1.0, "first split value");
    near(
        value(&engine, "g", kinds.len() - 1),
        2.0,
        "last split value",
    );
}

/// The last cell of the first row of the Correlations table labelled `label` (the a-b entry of
/// a two-variable list).
fn ci_limit(tables: &[Table], label: &str) -> f64 {
    let table = tables.iter().find(|t| t.title == "Correlations").unwrap();
    let row = table
        .rows
        .iter()
        .find(|r| r.iter().any(|c| matches!(c, Cell::Text(t) if t == label)))
        .unwrap_or_else(|| panic!("no row {label}"));
    match row.last().unwrap() {
        Cell::Number(n) => *n,
        other => panic!("{other:?}"),
    }
}

// Fisher's interval of the Algorithms manual written out in R (its cor.test() gives the plain
// two-tailed one), with the bias term, the one-tailed bound by the sign of r and CILEVEL.
#[test]
fn correlations_ci_follows_fishers_transformation() {
    let mut engine = Engine::default();
    let run_ci = |engine: &mut Engine, rest: &str| run(engine, &format!("{GAPS}{rest}"));
    let t = run_ci(&mut engine, "CORRELATIONS a b /CI.");
    near(
        Some(ci_limit(&t, "95% CI Lower (2-tailed)")),
        0.189953390382,
        "lower",
    );
    near(
        Some(ci_limit(&t, "95% CI Upper (2-tailed)")),
        0.780905572811,
        "upper",
    );
    let t = run_ci(&mut engine, "CORRELATIONS a b /CI BIAS=TRUE.");
    near(
        Some(ci_limit(&t, "95% CI Lower (2-tailed)")),
        0.178379037402,
        "bias lower",
    );
    near(
        Some(ci_limit(&t, "95% CI Upper (2-tailed)")),
        0.776186880114,
        "bias upper",
    );
    let t = run_ci(&mut engine, "CORRELATIONS a b /CI CILEVEL=90.");
    near(
        Some(ci_limit(&t, "90% CI Lower (2-tailed)")),
        0.255278802597,
        "90 lower",
    );
    near(
        Some(ci_limit(&t, "90% CI Upper (2-tailed)")),
        0.752599956188,
        "90 upper",
    );
    // positive r: the lower bound; negative r: the upper bound
    let t = run_ci(&mut engine, "CORRELATIONS a b /PRINT=ONETAIL /CI.");
    near(
        Some(ci_limit(&t, "95% CI Lower (1-tailed)")),
        0.255278802597,
        "one lower",
    );
    near(
        Some(ci_limit(&t, "95% CI Upper (1-tailed)")),
        1.0,
        "one upper",
    );
    let t = run_ci(&mut engine, "CORRELATIONS c d /PRINT=ONETAIL /CI.");
    near(
        Some(ci_limit(&t, "95% CI Lower (1-tailed)")),
        -1.0,
        "negative lower",
    );
    near(
        Some(ci_limit(&t, "95% CI Upper (1-tailed)")),
        -0.0698806550892,
        "negative upper",
    );
}

// R integrate and uniroot for the noncentral t mixture, checked independently in polar coordinates.
#[test]
fn correlations_exact_ci_inverts_the_distribution_of_r() {
    let data = "DATA LIST FREE /p q.
BEGIN DATA
2 3 4 3 4 6 5 5 7 6 8 9 9 8 11 10
END DATA.
";
    let close = |got: f64, want: f64, what: &str| {
        assert!((got - want).abs() < 2e-11, "{what}: {got} against {want}");
    };
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!("{data}CORRELATIONS p q /CI METHOD=EXACT."),
    );
    close(
        ci_limit(&t, "95% CI Lower (2-tailed)"),
        0.580263805223,
        "lower",
    );
    close(
        ci_limit(&t, "95% CI Upper (2-tailed)"),
        0.981235499841,
        "upper",
    );
    // BIAS is ignored by the exact method
    let t = run(
        &mut engine,
        &format!("{data}CORRELATIONS p q /CI METHOD=EXACT BIAS=TRUE."),
    );
    close(
        ci_limit(&t, "95% CI Lower (2-tailed)"),
        0.580263805223,
        "bias lower",
    );
    // one-tailed at 90%: r is positive, so the lower bound with 1 above it
    let t = run(
        &mut engine,
        &format!("{data}CORRELATIONS p q /PRINT=ONETAIL /CI METHOD=EXACT CILEVEL=90."),
    );
    close(
        ci_limit(&t, "90% CI Lower (1-tailed)"),
        0.749709666908,
        "one lower",
    );
    close(ci_limit(&t, "90% CI Upper (1-tailed)"), 1.0, "one upper");
    // METHOD=FISHER names the default
    let t = run(
        &mut engine,
        &format!("{data}CORRELATIONS p q /CI METHOD=FISHER."),
    );
    close(
        ci_limit(&t, "95% CI Lower (2-tailed)"),
        0.610263286234,
        "fisher lower",
    );
}

#[test]
fn correlations_exact_ci_uses_the_weight_of_each_pair() {
    let mut engine = Engine::default();
    let data = "DATA LIST FREE /x y z pos neg few flat w.
BEGIN DATA
-1  0  1 -1  1 1 4 1
 0  1 -2  0  0 3 4 1
 1 -1  1  1 -1 . 4 1
 0  0  .  0  0 2 4 .5
END DATA.
WEIGHT BY w.
";
    let t = run(
        &mut engine,
        &format!("{data}CORREL x WITH x y z pos neg few flat /PRI=NOM /CI MET=EXA."),
    );
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].title, "Confidence Intervals");
    let rows = &t[0].rows;
    assert_eq!(rows.len(), 6);
    let y = pair_numbers(&rows[0], "x", "y");
    assert_eq!(y[2], 3.5);
    near(Some(y[3]), -0.9626837630883427, "negative lower");
    near(Some(y[4]), 0.8252475209878103, "negative upper");
    // When W = 3, P(R <= 0) = (1 - rho) / 2.
    let z = pair_numbers(&rows[1], "x", "z");
    assert_eq!(z[2], 3.0);
    near(Some(z[3]), -0.95, "zero lower");
    near(Some(z[4]), 0.95, "zero upper");
    for row in &rows[2..] {
        assert_eq!(&row[5..], &[Cell::Empty, Cell::Empty]);
    }
    let t = run(
        &mut engine,
        "CORREL x WITH y z /PRI=NOM ONE /CI MET=EXA CIL=90.",
    );
    let y = pair_numbers(&t[0].rows[0], "x", "y");
    assert_eq!(y[3], -1.0);
    near(Some(y[4]), 0.5075803750375871, "negative one-tailed");
    let z = pair_numbers(&t[0].rows[1], "x", "z");
    assert_eq!(z[3], -1.0);
    near(Some(z[4]), 0.8, "zero one-tailed");
    let t = run(&mut engine, "CORREL x z /PRI=ONE /CI MET=EXA CIL=20.");
    near(
        Some(ci_limit(&t, "20% CI Upper (1-tailed)")),
        -0.6,
        "low confidence",
    );
}

#[test]
fn weighted_pearson_total_straddles_three_without_rounding_the_weights() {
    for weight in [0.05_f64, 0.05_f64.next_down(), 0.05_f64.next_up()] {
        let n = 60.0 * weight;
        let data = format!("-1 1 {weight}  0 -2 {weight}  1 1 {weight}\n").repeat(20);
        for missing in ["PAIRWISE", "LISTWISE"] {
            let mut engine = Engine::default();
            let tables = run(
                &mut engine,
                &format!(
                    "DATA LIST FREE /x y w.
BEGIN DATA
{data}END DATA.
WEIGHT BY w.
CORRELATIONS x y /MISSING={missing} /PRINT=NOMATRIX /STATISTICS=DESCRIPTIVES /CI.
CORRELATIONS x y /MISSING={missing} /PRINT=NOMATRIX /CI METHOD=EXACT /MATRIX=OUT(*).
"
                ),
            );
            for row in &tables[0].rows {
                assert_eq!(row[3], Cell::Number(n));
            }
            let tables = &tables[1..];
            for table in tables {
                if missing == "PAIRWISE" {
                    assert_eq!(table.rows[0][4], Cell::Number(n));
                } else {
                    assert_eq!(table.caption, Some(format!("Listwise N = {n}.")));
                }
                assert_eq!(table.rows[0][2], Cell::Number(0.0));
            }
            assert_eq!(value(&engine, "x", 2), Some(n));
            assert_eq!(value(&engine, "y", 2), Some(n));
            let bounds = |i: usize| tables[i].rows[0].last_chunk::<2>().unwrap();
            assert_eq!(bounds(0) == &[Cell::Empty, Cell::Empty], n <= 3.0);
            if n < 3.0 {
                assert_eq!(bounds(1), &[Cell::Empty, Cell::Empty]);
            } else {
                assert!(matches!(bounds(1), [Cell::Number(lo), Cell::Number(hi)]
                    if (lo + 0.95).abs() < 1e-14 && (hi - 0.95).abs() < 1e-14));
            }
        }
    }
}

#[test]
fn weighted_pearson_keeps_centering_products_across_exponents() {
    // The points on opposite axes contribute only through the mean correction.
    for (rows, r, cross, covariance) in [
        (
            "0 0 4  1E150 0 1E-180  0 1E150 1E-180",
            -2.5e-181,
            -2.5e-61,
            -2.5e-61 / 3.0,
        ),
        (
            "0 0 4  1E300 0 1E-180  0 -1 1E-180",
            2.5e-181,
            2.5e-61,
            2.5e-61 / 3.0,
        ),
        ("0 0 4  1 0 1E-180  0 -1 1E-180", 2.5e-181, 0.0, 0.0),
        (
            "0 0 1E130  1E300 0 1E-250  0 1E300 1E-250",
            0.0,
            -1e-30,
            -1e-160,
        ),
        (
            "0 0 4  1E300 0 1  -1E300 0 1  1E-300 1 1",
            0.0,
            6e-300 / 7.0,
            1e-300 / 7.0,
        ),
    ] {
        let t = run(
            &mut Engine::default(),
            &format!(
                "DATA LIST FREE /x y w.
BEGIN DATA
{rows}
END DATA.
WEIGHT BY w.
CORRELATIONS x WITH y /STATISTICS=XPROD.
CORRELATIONS y WITH x /STATISTICS=XPROD.
CORRELATIONS x WITH y /PRINT=NOMATRIX ONETAIL /STATISTICS=XPROD /CI METHOD=EXACT.
CORRELATIONS y WITH x /PRINT=NOMATRIX ONETAIL /STATISTICS=XPROD /CI METHOD=EXACT.
"
            ),
        );
        let row = &t[2].rows[0][2..];
        assert_eq!(row, &t[3].rows[0][2..]);
        for (i, expected) in [(0, r), (2, cross), (3, covariance)] {
            for table in &t[..2] {
                assert_eq!(table.rows[i][2], row[i]);
            }
            if expected == 0.0 {
                assert_eq!(row[i], Cell::Number(0.0));
            } else {
                assert!(
                    matches!(row[i], Cell::Number(v) if (v / expected - 1.0).abs() < 1e-14),
                    "{rows} {row:?}"
                );
            }
        }
        if r > 0.0 {
            assert_eq!(row[6], Cell::Number(1.0));
            assert!(matches!(row[5], Cell::Number(v) if v > -1.0 && v < 0.0));
        }
    }
}

#[test]
fn weighted_pearson_preserves_small_weights_on_large_observations() {
    // At the three corners away from the origin, the cross product rounds to
    // weight times side squared and each sum of squares to twice that.
    for (side, cross, covariance) in [
        ("1E100", 1.0, 1e-130),
        ("1E140", 1e80, 1e-50),
        ("1E200", 1e200, 1e70),
        ("1E270", f64::INFINITY, 1e210),
    ] {
        let t = run(
            &mut Engine::default(),
            &format!(
                "DATA LIST FREE /x y w.
BEGIN DATA
0 0 1E130
{side} 0 1E-200
0 {side} 1E-200
{side} {side} 1E-200
END DATA.
WEIGHT BY w.
CORRELATIONS x WITH y /PRINT=NOMATRIX /STATISTICS=XPROD /CI.
CORRELATIONS y WITH x /PRINT=NOMATRIX /STATISTICS=XPROD /CI.
"
            ),
        );
        let row = &t[0].rows[0][2..];
        assert_eq!(row, &t[1].rows[0][2..]);
        assert_eq!(row[0], Cell::Number(0.5));
        if cross.is_finite() {
            assert!(matches!(row[2], Cell::Number(v) if (v / cross - 1.0).abs() < 1e-14));
        } else {
            assert_eq!(row[2], Cell::Empty);
        }
        assert!(matches!(row[3], Cell::Number(v) if (v / covariance - 1.0).abs() < 1e-14));
        assert_eq!(row[4], Cell::Number(1e130));
    }
}

// Compare every statistic, including significance and both limits, with each order
// evaluated first in its own command. The square matrix also shares a cached interval.
fn weighted_pearson(rows: &str, tails: &str) -> Vec<Cell> {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "DATA LIST FREE /x y w.
BEGIN DATA
{rows}
END DATA.
WEIGHT BY w.
CORRELATIONS x y /PRINT={tails} /CI METHOD=EXACT.
CORRELATIONS y x /PRINT={tails} /CI METHOD=EXACT.
CORRELATIONS x WITH y /PRINT={tails} NOMATRIX /CI METHOD=EXACT.
CORRELATIONS y WITH x /PRINT={tails} NOMATRIX /CI METHOD=EXACT.
"
        ),
    );
    let expected = t[2].rows[0][2..].to_vec();
    assert_eq!(t[3].rows[0][2..], expected);
    for table in &t[..2] {
        for (i, cell) in expected.iter().enumerate() {
            assert_eq!(&table.rows[i][3], cell);
            assert_eq!(&table.rows[i + expected.len()][2], cell);
        }
    }
    expected
}

#[test]
fn weighted_pearson_zero_and_adjacent_values_choose_the_same_tail_in_both_orders() {
    // At zero the upper limit follows from qt(.95, 11) / sqrt(11 + qt(.95, 11)^2).
    let zero = weighted_pearson("1 0 2  2 49 3  3 15 7", "ONETAIL");
    assert_eq!(
        zero[..4],
        [
            Cell::Number(0.0),
            Cell::Number(0.5),
            Cell::Number(12.0),
            Cell::Number(-1.0)
        ]
    );
    assert!(matches!(zero[4], Cell::Number(v) if (v - 0.4761559919071613).abs() < 1e-14));

    // R: perturbing the middle response by d changes the cross product by -1.25 d.
    for (middle, sign) in [(49.0_f64.next_down(), 1.0), (49.0_f64.next_up(), -1.0)] {
        let cells = weighted_pearson(&format!("1 0 2  2 {middle} 3  3 15 7"), "ONETAIL");
        assert!(
            matches!(cells[0], Cell::Number(r) if (r - sign * 5.719895602141445e-17).abs() < 1e-30)
        );
        assert_eq!(cells[3] == Cell::Number(-1.0), sign < 0.0);
        assert_eq!(cells[4] == Cell::Number(1.0), sign > 0.0);
    }
}

#[test]
fn weighted_pearson_perfect_and_near_perfect_are_distinct_in_both_orders() {
    for sign in [1.0, -1.0] {
        let rows = |middle: f64| {
            format!(
                "1 {} 1  2 {} 4  3 {} 9",
                sign * 3.0,
                sign * middle,
                sign * 9.0
            )
        };
        let perfect = weighted_pearson(&rows(6.0), "TWOTAIL");
        assert_eq!(perfect[0], Cell::Number(sign));
        assert_eq!(perfect[1], Cell::Number(0.0));
        assert_eq!(perfect[3..], [Cell::Empty, Cell::Empty]);

        // R: the determinant of the weighted scatter matrix grows as the squared perturbation.
        let near = weighted_pearson(&rows(6.0 + 2.0_f64.powi(-24)), "TWOTAIL");
        assert_eq!(near[0], Cell::Number(sign * 1.0_f64.next_down()));
        assert!(
            matches!(near[1], Cell::Number(p) if (p / 2.7036680948348044e-95 - 1.0).abs() < 1e-12)
        );
        assert!(matches!((&near[3], &near[4]), (Cell::Number(lo), Cell::Number(hi)) if lo < hi));
    }
}

/// The numbers of a row of a Confidence Intervals table after its two variable names.
fn pair_numbers(row: &[Cell], x: &str, y: &str) -> Vec<f64> {
    assert_eq!(
        &row[..2],
        &[Cell::Text(x.to_string()), Cell::Text(y.to_string())][..]
    );
    row[2..]
        .iter()
        .map(|c| match c {
            Cell::Number(n) => *n,
            other => panic!("{x} {y}: {other:?}"),
        })
        .collect()
}

// PRINT=NOMATRIX with /CI leaves the matrix out and lists each different pair once with its
// coefficient, significance, N and Fisher interval (R in lab/oracles/w3d-corr); without /CI the
// keyword gives the full matrix.
#[test]
fn correlations_nomatrix_lists_each_pair_with_its_interval() {
    let mut engine = Engine::default();
    // the command before it runs too: NOMATRIX used to stop the whole file when it was parsed
    let t = run(
        &mut engine,
        &format!("{GAPS}DESCRIPTIVES a.\nCORRELATIONS a b c /PRINT=NOMATRIX /CI."),
    );
    assert!(t.iter().any(|t| t.title == "Descriptive Statistics"));
    assert!(!t.iter().any(|t| t.title == "Correlations"));
    let table = t
        .iter()
        .find(|t| t.title == "Confidence Intervals")
        .unwrap();
    assert_eq!(
        table.columns,
        [
            "",
            "",
            "Pearson Correlation",
            "Sig. (2-tailed)",
            "N",
            "95% CI Lower (2-tailed)",
            "95% CI Upper (2-tailed)"
        ]
    );
    let expected = [
        (
            "a",
            "b",
            [
                0.5511196873599,
                0.00525065901473,
                24.0,
                0.1899533903823,
                0.7809055728114,
            ],
        ),
        (
            "a",
            "c",
            [
                -0.1927823697386,
                0.3781546773469,
                23.0,
                -0.5604483433556,
                0.2383612583934,
            ],
        ),
        (
            "b",
            "c",
            [
                0.3251404029764,
                0.1398133402378,
                22.0,
                -0.1117928206637,
                0.6567238677986,
            ],
        ),
    ];
    assert_eq!(table.rows.len(), expected.len());
    for (row, (x, y, want)) in table.rows.iter().zip(expected) {
        for (got, want) in pair_numbers(row, x, y).into_iter().zip(want) {
            near(Some(got), want, &format!("{x} {y}"));
        }
    }
    // a WITH list has no repeated pairs: every pair but a variable with itself
    let t = run(
        &mut engine,
        &format!("{GAPS}CORRELATIONS a b WITH b c /PRINT=NOMATRIX /CI."),
    );
    let table = t
        .iter()
        .find(|t| t.title == "Confidence Intervals")
        .unwrap();
    let pairs: Vec<_> = table.rows.iter().map(|r| (&r[0], &r[1])).collect();
    let text = |s: &str| Cell::Text(s.to_string());
    assert_eq!(
        pairs,
        [
            (&text("a"), &text("b")),
            (&text("a"), &text("c")),
            (&text("b"), &text("c"))
        ]
    );
    // without /CI NOMATRIX is FULL
    let plain = run(
        &mut engine,
        &format!("{GAPS}CORRELATIONS a b c /PRINT=NOMATRIX."),
    );
    let full = run(
        &mut engine,
        &format!("{GAPS}CORRELATIONS a b c /PRINT=FULL."),
    );
    assert_eq!(plain[0].title, "Correlations");
    assert_eq!(
        (&plain[0].columns, &plain[0].rows),
        (&full[0].columns, &full[0].rows)
    );
}

// The three standard errors of NONPAR CORR's interval for rho.
#[test]
fn nonpar_corr_ci_uses_the_three_standard_errors_of_spearmans_rho() {
    let mut engine = Engine::default();
    let ci = |engine: &mut Engine, rest: &str| run(engine, &format!("{GAPS}{rest}"));
    for (rest, lower, upper) in [
        ("NONPAR CORR a b /CI.", 0.0048221782373, 0.7091683389793),
        (
            "NONPAR CORR a b /CI METHOD(FHP).",
            0.0048221782373,
            0.7091683389793,
        ),
        (
            "NONPAR CORR a b /CI METHOD(CC).",
            0.0149727164562,
            0.7040857530717,
        ),
        (
            "NONPAR CORR a b /CI METHOD=BW CILEVEL(95).",
            -0.000817791272867,
            0.711960677037100,
        ),
    ] {
        let t = ci(&mut engine, rest);
        near(Some(ci_limit(&t, "95% CI Lower (2-tailed)")), lower, rest);
        near(Some(ci_limit(&t, "95% CI Upper (2-tailed)")), upper, rest);
    }
    let t = ci(
        &mut engine,
        "NONPAR CORR a b /PRINT=ONETAIL /CI METHOD(BW).",
    );
    near(
        Some(ci_limit(&t, "95% CI Lower (1-tailed)")),
        0.0707660387196,
        "one-tailed",
    );
    near(
        Some(ci_limit(&t, "95% CI Upper (1-tailed)")),
        1.0,
        "one-tailed upper",
    );
}

// NONPAR CORR /PRINT=NOMATRIX with /CI: no matrix, each different pair once per coefficient
// with its coefficient, significance, N and interval (R in lab/oracles/w3d-corr: cor.test with
// exact = FALSE, the manual's intervals); without /CI the keyword gives the full matrix.
#[test]
fn nonpar_corr_nomatrix_lists_each_pair_with_its_interval() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!("{GAPS}NONPAR CORR a b c /PRINT=BOTH NOMATRIX /CI."),
    );
    assert!(!t.iter().any(|t| t.title == "Correlations"));
    let table = t
        .iter()
        .find(|t| t.title == "Confidence Intervals")
        .unwrap();
    assert_eq!(
        table.columns,
        [
            "",
            "",
            "",
            "Correlation Coefficient",
            "Sig. (2-tailed)",
            "N",
            "95% CI Lower (2-tailed)",
            "95% CI Upper (2-tailed)"
        ]
    );
    let expected = [
        (
            "Kendall's tau_b",
            "a",
            "b",
            [
                0.3230495338451,
                0.02722536666763,
                24.0,
                0.04530033667707,
                0.5544370784111,
            ],
        ),
        (
            "",
            "a",
            "c",
            [
                -0.05544565326087,
                0.7114753254714,
                23.0,
                -0.3388084355161,
                0.2371392188476,
            ],
        ),
        (
            "",
            "b",
            "c",
            [
                0.2813852813853,
                0.06682258499832,
                22.0,
                -0.01620116361587,
                0.533177477144,
            ],
        ),
        (
            "Spearman's rho",
            "a",
            "b",
            [
                0.4179169483443,
                0.04213824413093,
                24.0,
                0.004822178237301,
                0.7091683389793,
            ],
        ),
        (
            "",
            "a",
            "c",
            [
                -0.08005930563163,
                0.7165129500095,
                23.0,
                -0.4864876347818,
                0.3548543637173,
            ],
        ),
        (
            "",
            "b",
            "c",
            [
                0.3709768492377,
                0.08918063289216,
                22.0,
                -0.07325267114208,
                0.692370590729,
            ],
        ),
    ];
    assert_eq!(table.rows.len(), expected.len());
    for (row, (method, x, y, want)) in table.rows.iter().zip(expected) {
        let lead = if method.is_empty() {
            Cell::Empty
        } else {
            Cell::Text(method.to_string())
        };
        assert_eq!(row[0], lead);
        for (got, want) in pair_numbers(&row[1..], x, y).into_iter().zip(want) {
            near(Some(got), want, &format!("{method} {x} {y}"));
        }
    }
    // without /CI NOMATRIX is FULL
    let plain = run(
        &mut engine,
        &format!("{GAPS}NONPAR CORR a b c /PRINT=BOTH NOMATRIX."),
    );
    let full = run(
        &mut engine,
        &format!("{GAPS}NONPAR CORR a b c /PRINT=BOTH FULL."),
    );
    assert_eq!(plain[0].title, "Correlations");
    assert_eq!(
        (&plain[0].columns, &plain[0].rows),
        (&full[0].columns, &full[0].rows)
    );
}

// Kendall's tau-b gets Fisher's interval with the standard error sqrt(0.437 / (W - 4)) of the
// Algorithms manual, whatever METHOD says (R in lab/oracles/w3d-corr, tau-b from cor()).
#[test]
fn nonpar_corr_ci_of_kendalls_tau_b() {
    let mut engine = Engine::default();
    let ci = |engine: &mut Engine, rest: &str| run(engine, &format!("{GAPS}{rest}"));
    for (rest, label, lower, upper) in [
        (
            "NONPAR CORR a b /PRINT=KENDALL /CI.",
            "95% CI Lower (2-tailed)",
            0.04530033667707,
            0.5544370784111,
        ),
        (
            "NONPAR CORR a b /PRINT=KENDALL /CI METHOD(BW) CILEVEL(90).",
            "90% CI Lower (2-tailed)",
            0.09165224163548,
            0.5213459651314,
        ),
        // a positive tau: the lower bound at the one-tailed level, the upper is 1
        (
            "NONPAR CORR a b /PRINT=KENDALL ONETAIL /CI.",
            "95% CI Lower (1-tailed)",
            0.09165224163548,
            1.0,
        ),
        // a negative tau: -1 and the upper bound
        (
            "NONPAR CORR a c /PRINT=KENDALL ONETAIL /CI.",
            "95% CI Lower (1-tailed)",
            -1.0,
            0.1915558907843,
        ),
    ] {
        let before = engine.warnings().len();
        let t = ci(&mut engine, rest);
        let upper_label = label.replace("Lower", "Upper");
        near(Some(ci_limit(&t, label)), lower, rest);
        near(Some(ci_limit(&t, &upper_label)), upper, rest);
        assert_eq!(engine.warnings().len(), before, "{rest}");
    }
    // BOTH: the Kendall block comes first and has its interval, rho keeps its own
    let t = ci(&mut engine, "NONPAR CORR a b /PRINT=BOTH /CI.");
    let table = t.iter().find(|t| t.title == "Correlations").unwrap();
    let label = |c: &Cell| matches!(c, Cell::Text(t) if t == "95% CI Lower (2-tailed)");
    let lowers: Vec<Option<f64>> = table
        .rows
        .iter()
        .filter(|r| r.iter().any(label))
        .map(|r| match r.last().unwrap() {
            Cell::Number(n) => Some(*n),
            _ => None,
        })
        .collect();
    // per block the rows of a and b: the a row's last cell is the a-b pair, the b row's the
    // diagonal, which has none
    assert_eq!(lowers.len(), 4);
    near(lowers[0], 0.04530033667707, "tau-b in BOTH");
    assert_eq!(lowers[1], None);
    near(lowers[2], 0.0048221782373, "rho in BOTH");
}

/// A file in the scratch folder of this test process.
fn scratch_file(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("sc-splitmat-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name).to_str().unwrap().replace('\\', "/")
}

/// A matrix file written under SPLIT FILE holds a set of records per group, with the split
/// variable before ROWTYPE_. Read without that split, the first group's set stood for the
/// whole file; it is an error now, in every reader of matrix files.
#[test]
fn a_split_matrix_file_read_without_the_split_is_an_error() {
    let path = scratch_file("split-reg.sav");
    let write = format!(
        "{PAY}SORT CASES BY g.\nSPLIT FILE BY g.\nCORRELATIONS y x1 x2 /MATRIX=OUT('{path}').\nSPLIT FILE OFF.\n"
    );
    for reader in [
        format!("REGRESSION MATRIX=IN('{path}') /DEPENDENT=y /METHOD=ENTER x1 x2."),
        format!("FACTOR MATRIX=IN(COR='{path}')."),
        format!("RELIABILITY /VARIABLES=y x1 x2 /MATRIX=IN('{path}')."),
    ] {
        let message = run_error(&format!("{write}{reader}\n"));
        assert!(
            message.contains("written by split-file groups of g"),
            "{reader}: {message}"
        );
    }
}

/// FACTOR read every record of a split matrix file in each group, so every group got the
/// last group's correlations. Under the same split each group now reads its own set and
/// gives what the data of the group give.
#[test]
fn factor_reads_the_set_of_its_own_split_group() {
    let path = scratch_file("split-factor.sav");
    let split = "SORT CASES BY g.\nSPLIT FILE BY g.\n";
    let mut engine = Engine::default();
    let direct = run(
        &mut engine,
        &format!("{PAY}{split}FACTOR VARIABLES=y x1 x2 /PRINT=EXTRACTION /CRITERIA=FACTORS(1)."),
    );
    let again = run(
        &mut engine,
        &format!(
            "CORRELATIONS y x1 x2 /MATRIX=OUT('{path}').\nFACTOR MATRIX=IN(COR='{path}') /PRINT=EXTRACTION /CRITERIA=FACTORS(1)."
        ),
    );
    for title in ["Communalities", "Component Matrix"] {
        same(&direct, &again, title);
    }
}

/// The manual: a REGRESSION whose matrix replaces the active dataset (MATRIX=OUT(*)) has no
/// residuals processing, and with SAVE, CASEWISE, RESIDUALS, SCATTERPLOT or PARTIALPLOT it is
/// not run. Before, it ran and the saved variables were dropped without a word.
#[test]
fn regression_matrix_out_to_the_active_dataset_refuses_residuals() {
    for extra in [
        "/SAVE PRED",
        "/CASEWISE",
        "/RESIDUALS",
        "/SCATTERPLOT=(*ZRESID,*ZPRED)",
        "/PARTIALPLOT",
    ] {
        let message = run_error(&format!(
            "{PAY}REGRESSION MATRIX=OUT(*) /DEPENDENT=y /METHOD=ENTER x1 x2 {extra}.\n"
        ));
        assert!(
            message.contains("MATRIX=OUT(*) replaces the active dataset"),
            "{extra}: {message}"
        );
    }
}

/// The manual: a matrix written with REGWGT makes a REGRESSION that reads it weighted. The
/// intercept's variance and the collinearity cross-products use W, the sum of the regression
/// weights, which the N record (C) does not give; the file now carries W in N_REGWGT records,
/// so the round trip gives the weighted fit (the direct run agrees with R's weighted `lm`,
/// lab/oracles/w3b-regression-audit/r1_regwgt_matrix.R). Before, the constant's standard
/// error and the eigenvalues came out as if W were C.
#[test]
fn regression_matrix_written_with_regwgt_reads_back_weighted() {
    let path = scratch_file("regwgt.sav");
    let weight = "COMPUTE wt = 0.5 + x1 / 2.\n";
    let request = "/DEPENDENT=y /METHOD=ENTER x1 x2 /STATISTICS=COEFF R ANOVA COLLIN.";
    let mut engine = Engine::default();
    let direct = run(
        &mut engine,
        &format!("{PAY}{weight}REGRESSION MATRIX=OUT('{path}') /REGWGT=wt {request}\n"),
    );
    let again = run(
        &mut engine,
        &format!("REGRESSION MATRIX=IN('{path}') {request}\n"),
    );
    for title in [
        "Model Summary",
        "ANOVA",
        "Coefficients",
        "Collinearity Diagnostics",
    ] {
        same(&direct, &again, title);
    }
}
