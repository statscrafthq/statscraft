//! CNLR on the 12 invented points of tests/nlr.rs, model a x / (b + x), against R. Where a
//! constraint is active at the optimum, the constraint is substituted into the model and the
//! one-parameter least squares problem solved in R with optimize() to 1e-14 (R has no
//! constrained solver of its own that is exact); the pseudo-Huber loss fit is the root of the
//! gradient by Newton steps from numDeriv. Derivatives are given, so the solver's gradient is
//! exact; the criteria are set tight so the stop does not decide the comparison.

use crate::common::fails_on;
use crate::common::run_on_expect;
use statscraft_engine::{Cell, Table};

const DATA: &str = "DATA LIST FREE /x y.
BEGIN DATA
0.5 2.21  1 2.495  1.5 3.48  2 4.215  3 5.035  4 5.701
5 6.606  6 6.756  8 7.346  10 8.209  12 8.006  15 8.869
END DATA.
";

const MODEL: &str = "MODEL PROGRAM a=8 b=1.\nCOMPUTE pred = a * x / (b + x).\n\
    DERIVATIVES.\nCOMPUTE D.a = x / (b + x).\nCOMPUTE D.b = -a * x / (b + x)**2.\n";

const TIGHT: &str = "/CRITERIA=OPTOLERANCE(1E-24) FPRECISION(1E-26) ITER(300) MINORITERATION(300)";

fn run(syntax: &str) -> Vec<Table> {
    run_on_expect(DATA, syntax)
}

fn fails(syntax: &str) -> String {
    fails_on(DATA, syntax)
}

fn near(got: f64, want: f64, what: &str) {
    assert!(
        (got - want).abs() <= 1e-6 * want.abs().max(1e-3),
        "{what}: {got} vs {want}"
    );
}

fn estimate(tables: &[Table], name: &str) -> f64 {
    let t = tables
        .iter()
        .find(|t| t.title == "Parameter Estimates")
        .expect("estimates");
    let row = t
        .rows
        .iter()
        .find(|r| matches!(&r[0], Cell::Text(s) if s == name))
        .expect("row");
    match row[1] {
        Cell::Number(n) => n,
        _ => panic!("no number"),
    }
}

fn residual_ss(tables: &[Table]) -> f64 {
    let t = tables
        .iter()
        .find(|t| t.title == "Analysis of Variance")
        .expect("anova");
    let row = t
        .rows
        .iter()
        .find(|r| matches!(&r[0], Cell::Text(s) if s == "Residual"))
        .expect("row");
    match row[2] {
        Cell::Number(n) => n,
        _ => panic!("no number"),
    }
}

#[test]
fn an_active_bound_agrees_with_r() {
    let t = run(&format!("{MODEL}CNLR y /BOUNDS b <= 2.5 {TIGHT}."));
    near(estimate(&t, "a"), 9.79030086872863, "a");
    near(estimate(&t, "b"), 2.5, "b");
    near(residual_ss(&t), 1.10101781870932, "SSE");
    // the bound a loose one: the unconstrained least squares estimates
    let t = run(&format!("{MODEL}CNLR y /BOUNDS b <= 9; a >= 0 {TIGHT}."));
    near(estimate(&t, "a"), 10.2670933528832, "a");
    near(estimate(&t, "b"), 2.9314961966467, "b");
}

#[test]
fn a_linear_equality_and_a_linear_inequality_agree_with_r() {
    let t = run(&format!("{MODEL}CNLR y /BOUNDS a = 4 * b {TIGHT}."));
    near(estimate(&t, "b"), 2.44349631614595, "b");
    near(estimate(&t, "a"), 9.77398526458382, "a");
    near(residual_ss(&t), 1.18007948546982, "SSE");
    // a - 3 b <= 0 is active at the optimum (the free estimates give 1.47)
    let t = run(&format!("{MODEL}CNLR y /BOUNDS a - 3 * b <= 0 {TIGHT}."));
    near(estimate(&t, "b"), 3.65015066982343, "b");
    near(estimate(&t, "a"), 10.9504520094703, "a");
    near(residual_ss(&t), 1.32231881417926, "SSE");
    // the chain form of two relations: 2 <= b <= 2.5 puts b on 2.5
    let t = run(&format!("{MODEL}CNLR y /BOUNDS 2 <= b <= 2.5 {TIGHT}."));
    near(estimate(&t, "b"), 2.5, "b");
}

#[test]
fn a_nonlinear_constraint_agrees_with_r() {
    let t = run(&format!(
        "{MODEL}CONSTRAINED FUNCTIONS.\nCOMPUTE cf = a - 2 * b**2.\nCNLR y /BOUNDS cf GE 0 {TIGHT}."
    ));
    near(estimate(&t, "b"), 2.17306141784803, "b");
    near(estimate(&t, "a"), 9.4443918514794, "a");
    near(residual_ss(&t), 1.6637790983734, "SSE");
}

#[test]
fn a_loss_function_agrees_with_r() {
    // pseudo-Huber loss with delta 0.5, derivatives of the loss given
    let program = "MODEL PROGRAM a=8 b=1.\nCOMPUTE pred = a * x / (b + x).\n\
        COMPUTE r = y - pred.\nCOMPUTE loss = 0.25 * (SQRT(1 + (r / 0.5)**2) - 1).\n\
        DERIVATIVES.\nCOMPUTE D.a = -(r / SQRT(1 + (r / 0.5)**2)) * x / (b + x).\n\
        COMPUTE D.b = (r / SQRT(1 + (r / 0.5)**2)) * a * x / (b + x)**2.\n";
    let t = run(&format!("{program}CNLR y /LOSS=loss {TIGHT}."));
    let h = t
        .iter()
        .find(|t| t.title == "Iteration History")
        .expect("history");
    let caption = h.caption.clone().expect("caption");
    assert!(caption.contains("Loss function: loss"), "{caption}");
    let last = h.rows.last().expect("rows");
    let numbers: Vec<f64> = last
        .iter()
        .filter_map(|c| match c {
            Cell::Number(n) => Some(*n),
            _ => None,
        })
        .collect();
    near(numbers[1], 0.358555330604953, "loss");
    near(numbers[2], 10.333584722977, "a");
    near(numbers[3], 3.00558365806179, "b");
    // without the squared loss no analysis of variance is shown
    assert!(!t.iter().any(|t| t.title == "Analysis of Variance"));
}

#[test]
fn an_unconstrained_fit_of_another_model_agrees_with_r() {
    let t = run(&format!(
        "MODEL PROGRAM a=3 b=-0.45.\nCOMPUTE pred = a * LN(x + b).\nDERIVATIVES.\n\
         COMPUTE D.a = LN(x + b).\nCOMPUTE D.b = a / (x + b).\nCNLR y {TIGHT}."
    ));
    near(estimate(&t, "a"), 3.27355897107, "a");
    near(estimate(&t, "b"), 1.44461087127, "b");
    near(residual_ss(&t), 0.946467679841551, "SSE");
}

#[test]
fn misuse_is_refused() {
    assert!(
        fails(&format!("{MODEL}CNLR y /BOUNDS c <= 1."))
            .contains("neither a parameter nor a constrained function")
    );
    assert!(
        fails(&format!(
            "{MODEL}CONSTRAINED FUNCTIONS.\nCOMPUTE cf = a - b.\nCNLR y /BOUNDS cf + a >= 0."
        ))
        .contains("cannot be combined")
    );
    assert!(
        fails(&format!("{MODEL}CNLR y /BOUNDS b >= 5; b <= 4.")).contains("exclude every value")
    );
    assert!(
        fails(&format!(
            "{MODEL}CONSTRAINED FUNCTIONS.\nCOMPUTE cf = a - b.\nNLR y."
        ))
        .contains("belongs to CNLR")
    );
    assert!(fails(&format!("{MODEL}CNLR y /LOSS=nothing.")).contains("does not compute nothing"));
}

/// The cases of a dataset written by OUTFILE, read back through LIST (twelve decimals).
fn listed(tables: &[Table]) -> Vec<Vec<f64>> {
    let t = tables.iter().rfind(|t| t.title == "List").expect("list");
    t.rows
        .iter()
        .map(|r| {
            r.iter()
                .map(|c| match c {
                    Cell::Number(n) => *n,
                    Cell::Text(s) => s.trim().parse().expect("number"),
                    other => panic!("{other:?}"),
                })
                .collect()
        })
        .collect()
}

#[test]
fn a_bootstrap_reports_what_its_samples_hold() {
    let m = 40;
    let t = run(&format!(
        "SET SEED=7.\nDATASET NAME data.\nDATASET DECLARE boot.\n{MODEL}\
         CNLR y /BOUNDS a >= 0; b >= 0 /OUTFILE=boot /BOOTSTRAP={m} {TIGHT}.\n\
         DATASET ACTIVATE boot.\nFORMATS a b SSE NCASES (F20.12).\nLIST a b SSE NCASES."
    ));
    let rows = listed(&t);
    assert_eq!(rows.len(), m + 1);
    // the first case holds the estimates of the data, the others one resample each
    near(rows[0][0], 10.2670933528832, "a of the first case");
    near(rows[0][1], 2.9314961966467, "b of the first case");
    near(rows[0][2], 0.87838497382554, "SSE of the first case");
    assert_eq!(rows[0][3], 12.0);
    assert!(rows[1..].iter().all(|r| r[3] >= 4.0 && r[3] <= 12.0));
    assert!(
        rows[1..].iter().any(|r| r[3] < 12.0),
        "samples repeat cases"
    );
    // the tables restate the samples: s_jj / (m - 1), correlation, trimmed range
    let s: Vec<&Vec<f64>> = rows[1..].iter().collect();
    let mean = |j: usize| s.iter().map(|r| r[j]).sum::<f64>() / m as f64;
    let cov = |i: usize, j: usize| {
        s.iter()
            .map(|r| (r[i] - mean(i)) * (r[j] - mean(j)))
            .sum::<f64>()
            / (m as f64 - 1.0)
    };
    let estimates = t
        .iter()
        .find(|t| t.title == "Bootstrap Parameter Estimates")
        .expect("bootstrap table");
    let cells = |row: usize| -> Vec<f64> {
        estimates.rows[row]
            .iter()
            .filter_map(|c| match c {
                Cell::Number(n) => Some(*n),
                _ => None,
            })
            .collect()
    };
    for (j, name) in [(0, "a"), (1, "b")] {
        let c = cells(j);
        near(c[1], cov(j, j).sqrt(), &format!("standard error of {name}"));
        let mut v: Vec<f64> = s.iter().map(|r| r[j]).collect();
        v.sort_by(f64::total_cmp);
        // m = 40: g = floor(0.025 * 40) = 1 value is dropped at each end
        near(c[2], v[1], &format!("lower end of {name}"));
        near(c[3], v[m - 2], &format!("upper end of {name}"));
    }
    let corr = t
        .iter()
        .find(|t| t.title.starts_with("Bootstrap Correlation"))
        .expect("correlations");
    match corr.rows[0][2] {
        Cell::Number(r) => near(r, cov(0, 1) / (cov(0, 0) * cov(1, 1)).sqrt(), "correlation"),
        _ => panic!("no number"),
    }
}

#[test]
fn a_model_that_fails_outside_a_bound_is_kept_inside_it() {
    // a LN(x + b) is undefined for b <= -0.5; the bound keeps every trial point defined, and
    // starting at the bound itself (CRSHTOL) works too
    let t = run(&format!(
        "MODEL PROGRAM a=3 b=-0.45.\nCOMPUTE pred = a * LN(x + b).\nCNLR y /BOUNDS b >= -0.4 {TIGHT}."
    ));
    near(estimate(&t, "a"), 3.27355897107, "a");
    near(estimate(&t, "b"), 1.44461087127, "b");
}

#[test]
fn iter_alone_bounds_a_fit_without_nonlinear_constraints() {
    // MINORITERATION only limits the inner runs of the nonlinear constraints
    let t = run(&format!(
        "{MODEL}CNLR y /BOUNDS b <= 9 /CRITERIA=ITER(300) MINORITERATION(2) OPTOLERANCE(1E-24) FPRECISION(1E-26)."
    ));
    near(estimate(&t, "a"), 10.2670933528832, "a");
    near(estimate(&t, "b"), 2.9314961966467, "b");
}

/// The estimate, standard error and interval of a parameter; NaN for an empty cell.
fn statistics(tables: &[Table], name: &str) -> Vec<f64> {
    let t = tables
        .iter()
        .find(|t| t.title == "Parameter Estimates")
        .expect("estimates");
    let row = t
        .rows
        .iter()
        .find(|r| matches!(&r[0], Cell::Text(s) if s == name))
        .expect("row");
    row[1..]
        .iter()
        .map(|c| match c {
            Cell::Number(n) => *n,
            Cell::Empty => f64::NAN,
            other => panic!("{other:?}"),
        })
        .collect()
}

/// The degrees of freedom of a row of the analysis of variance.
fn df(tables: &[Table], source: &str) -> f64 {
    let t = tables
        .iter()
        .find(|t| t.title == "Analysis of Variance")
        .expect("anova");
    let row = t
        .rows
        .iter()
        .find(|r| matches!(&r[0], Cell::Text(s) if s == source))
        .expect("row");
    match row[1] {
        Cell::Number(n) => n,
        _ => panic!("no number"),
    }
}

/// A constraint met exactly at the estimates is held fixed in the statistics: a parameter it
/// fixes has no standard error or interval, and the others are those of the free parameters
/// (R: the held parameter as a known constant, the others by least squares, t on 12 minus the
/// free parameters; lab/oracles/cnlr-5/held.R).
#[test]
fn constraints_met_at_the_estimates_are_held_fixed_in_the_statistics() {
    let empty = |v: &[f64]| v.iter().all(|x| x.is_nan());
    // a = 10: b alone, 11 residual df
    let t = run(&format!("{MODEL}CNLR y /BOUNDS a = 10 {TIGHT}."));
    let a = statistics(&t, "a");
    near(a[0], 10.0, "a");
    assert!(empty(&a[1..]), "{a:?}");
    let b = statistics(&t, "b");
    near(b[0], 2.72981723898805, "b");
    near(b[1], 0.113525075320725, "standard error of b");
    near(b[2], 2.47995023290885, "lower bound of b");
    near(b[3], 2.97968424506725, "upper bound of b");
    assert_eq!(df(&t, "Regression"), 1.0);
    assert_eq!(df(&t, "Residual"), 11.0);
    let caption = t
        .iter()
        .find(|t| t.title == "Parameter Estimates")
        .and_then(|t| t.caption.clone())
        .expect("caption");
    assert!(caption.contains("held fixed"), "{caption}");
    // b <= 2.5, met at the estimates: a alone
    let t = run(&format!("{MODEL}CNLR y /BOUNDS b <= 2.5 {TIGHT}."));
    let a = statistics(&t, "a");
    near(a[1], 0.145830240558759, "standard error of a");
    near(a[2], 9.46933067336621, "lower bound of a");
    near(a[3], 10.1112710640911, "upper bound of a");
    assert!(empty(&statistics(&t, "b")[1..]));
    assert_eq!(df(&t, "Residual"), 11.0);
    // a = 4 b leaves one free direction: neither is fixed, se(a) = 4 se(b), correlation 1
    let t = run(&format!("{MODEL}CNLR y /BOUNDS a = 4 * b {TIGHT}."));
    near(
        statistics(&t, "b")[1],
        0.0512380313180422,
        "standard error of b",
    );
    near(
        statistics(&t, "a")[1],
        0.204952125272169,
        "standard error of a",
    );
    near(statistics(&t, "a")[2], 9.32288867827894, "lower bound of a");
    assert_eq!(df(&t, "Residual"), 11.0);
    let corr = t
        .iter()
        .find(|t| t.title.starts_with("Asymptotic Correlation"))
        .expect("correlations");
    match corr.rows[0][2] {
        Cell::Number(r) => near(r, 1.0, "correlation"),
        _ => panic!("no number"),
    }
    // bounds the estimates do not reach change nothing: the statistics of the free fit
    let t = run(&format!("{MODEL}CNLR y /BOUNDS b <= 9; a >= 0 {TIGHT}."));
    near(
        statistics(&t, "a")[1],
        0.33869772610108,
        "free standard error of a",
    );
    near(
        statistics(&t, "b")[1],
        0.28369896547377,
        "free standard error of b",
    );
    assert_eq!(df(&t, "Residual"), 10.0);
}

/// The loss and the estimates of the last row of the iteration history of a LOSS fit.
fn loss_fit(tables: &[Table]) -> Vec<f64> {
    let h = tables
        .iter()
        .find(|t| t.title == "Iteration History")
        .expect("history");
    h.rows
        .last()
        .expect("rows")
        .iter()
        .filter_map(|c| match c {
            Cell::Number(n) => Some(*n),
            _ => None,
        })
        .collect()
}

/// LOSS with a weight the model program recomputes: the sum of W L is minimized, so its
/// gradient has the term L dW as well as W dL. R (lab/oracles/cnlr-1/weighted_loss.R): the
/// minimum of sum (y - f)^2 / f is a = 9.82499463854944, b = 2.52034145159067, 0.339054710464221.
#[test]
fn a_loss_with_a_weight_the_program_changes_is_minimized() {
    let program = "COMPUTE w = 1.\nWEIGHT BY w.\nMODEL PROGRAM a=8 b=1.\n\
        COMPUTE pred = a * x / (b + x).\nCOMPUTE w = 1 / pred.\nCOMPUTE sq = (y - pred)**2.\n";
    let derivatives = "DERIVATIVES.\nCOMPUTE D.a = -2 * (y - pred) * x / (b + x).\n\
        COMPUTE D.b = 2 * (y - pred) * a * x / (b + x)**2.\n";
    for given in ["", derivatives] {
        let t = run(&format!("{program}{given}CNLR y /LOSS=sq {TIGHT}."));
        let fit = loss_fit(&t);
        near(fit[1], 0.339054710464221, "loss");
        near(fit[2], 9.82499463854944, "a");
        near(fit[3], 2.52034145159067, "b");
    }
}

/// With LOSS the derivatives the program gives are those of the loss, so SAVE DERIVATIVES
/// writes the loss's derivative for a parameter the program leaves out too. Pseudo-Huber loss
/// with delta 0.5: dL/da = -s x / (b + x) and dL/db = s a x / (b + x)^2, s = r / sqrt(1 + (r /
/// 0.5)^2), at the final estimates.
#[test]
fn saved_derivatives_with_a_loss_are_all_of_the_loss() {
    let program = "MODEL PROGRAM a=8 b=1.\nCOMPUTE pred = a * x / (b + x).\n\
        COMPUTE r = y - pred.\nCOMPUTE loss = 0.25 * (SQRT(1 + (r / 0.5)**2) - 1).\n\
        DERIVATIVES.\nCOMPUTE D.a = -(r / SQRT(1 + (r / 0.5)**2)) * x / (b + x).\n";
    let t = run(&format!(
        "{program}CNLR y /LOSS=loss /SAVE=DERIVATIVES {TIGHT}.\n\
         FORMATS x y (F8.3) D.a D.b (F20.12).\nLIST x y D.a D.b."
    ));
    // the R minimum of this loss (as in the pseudo-Huber test above): the saved derivatives
    // belong to the final estimates
    let (a, b) = (10.333584722977, 3.00558365806179);
    for case in listed(&t) {
        let (x, y) = (case[0], case[1]);
        let r = y - a * x / (b + x);
        let s = r / (1.0 + (r / 0.5).powi(2)).sqrt();
        near(case[2], -s * x / (b + x), "D.a, given");
        near(case[3], s * a * x / (b + x).powi(2), "D.b, estimated");
    }
}

/// LFTOLERANCE is the most a bound or linear constraint may be missed by. R:
/// lab/oracles/cnlr-4/lftol.R.
#[test]
fn bounds_met_within_lftolerance_are_accepted() {
    // b >= 2.5 and b <= 2.495 cross by 0.005: within 0.01 both hold at b = 2.4975, where the
    // least squares a is sum(y g) / sum(g^2) with g = x / (2.4975 + x)
    let bounds = "/BOUNDS b >= 2.5; b <= 2.495";
    let t = run(&format!(
        "{MODEL}CNLR y {bounds} {TIGHT} LFTOLERANCE(0.01)."
    ));
    near(estimate(&t, "b"), 2.4975, "b");
    near(estimate(&t, "a"), 9.78747469165863, "a");
    assert!(fails(&format!("{MODEL}CNLR y {bounds}.")).contains("exclude every value"));
    // a + b >= 13 and a + b <= 12.99: the start meets the second and misses the first by 0.01,
    // within 0.05; the fit keeps a + b = 12.99
    let bounds = "/BOUNDS a + b >= 13; a + b <= 12.99";
    let t = run(&format!(
        "{MODEL}CNLR y {bounds} {TIGHT} LFTOLERANCE(0.05)."
    ));
    near(estimate(&t, "b"), 2.83688208351181, "b");
    near(estimate(&t, "a"), 10.1531179164882, "a");
    assert!(fails(&format!("{MODEL}CNLR y {bounds}.")).contains("no point meets"));
}
