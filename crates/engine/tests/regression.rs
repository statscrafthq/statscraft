//! REGRESSION on synthetic data. The expected numbers come from an independent computation in a
//! general numerical library: textbook least squares with the design matrix, the hat matrix for
//! leverage and refits without each case for the deleted residuals, DFBETA, DFFIT and COVRATIO,
//! and F tests between refitted equations for the stepwise paths; not the sweep of the
//! Algorithms manual that the engine uses. PSPP comparisons are in reference_procedures.rs.

use crate::common::values;
use crate::common::{number, run, run_error, titles};
use statscraft_data::Values;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

/// The row headers of every row joined with " / ", an empty header taking the one above it as
/// long as the headers before it stay the same.
fn row_keys(table: &Table) -> Vec<String> {
    let mut carried = vec![String::new(); table.row_headers];
    table
        .rows
        .iter()
        .map(|row| {
            for (level, cell) in row.iter().take(table.row_headers).enumerate() {
                let text = match cell {
                    Cell::Text(t) => t.clone(),
                    Cell::Number(n) => n.to_string(),
                    Cell::Empty => continue,
                };
                carried[level] = text;
                for deeper in carried.iter_mut().skip(level + 1) {
                    deeper.clear();
                }
            }
            let parts: Vec<&str> = carried
                .iter()
                .map(String::as_str)
                .filter(|s| !s.is_empty())
                .collect();
            parts.join(" / ")
        })
        .collect()
}

fn cell<'t>(tables: &'t [Table], title: &str, row: &str, column: &str) -> &'t Cell {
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
        .unwrap_or_else(|| panic!("{title}: no column {column} in {:?}", table.column_titles()));
    &table.rows[r][c]
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() <= 1e-9 * expected.abs().max(1.0)
}

/// The syntax of each case of EXPECTED and SAVED, run after the data.
const CASES: &[(&str, &str)] = &[
    (
        "enter",
        "REGRESSION /STATISTICS=ALL /DEPENDENT=y /METHOD=ENTER x1 x2 x3 /RESIDUALS=DURBIN \
         /SAVE=PRED RESID ZPRED ZRESID SRESID DRESID SDRESID ADJPRED SEPRED MAHAL COOK LEVER \
         DFBETA SDBETA DFFIT SDFIT COVRATIO MCIN ICIN.",
    ),
    (
        "blocks",
        "REGRESSION /STATISTICS=DEFAULTS CHANGE TOL /DEPENDENT=y /METHOD=ENTER x1 /METHOD=ENTER x2 x3.",
    ),
    (
        "path-stepwise",
        "REGRESSION /DEPENDENT=y /METHOD=STEPWISE x1 x2 x3.",
    ),
    ("path-forward", "REGRESSION /DEP=y /FORWARD x1 TO x3."),
    (
        "path-backward",
        "REGRESSION /DEPENDENT=y /METHOD=BACKWARD x1 x2 x3.",
    ),
    (
        "path-backward-loose",
        "REGRESSION /CRITERIA=POUT(.5) /DEPENDENT=y /METHOD=BACKWARD x1 x2 x3.",
    ),
    (
        "path-stepwise-loose",
        "REGRESSION /CRITERIA=PIN(.5) POUT(.6) /DEPENDENT=y /METHOD=STEPWISE x1 x2 x3.",
    ),
    (
        "weighted",
        "WEIGHT BY w.\nREGRESSION /DEPENDENT=y /METHOD=ENTER x1 x2 x3.",
    ),
    (
        "regwgt",
        "REGRESSION /REGWGT=g /DEPENDENT=y /METHOD=ENTER x1 x2 x3 /SAVE=PRED RESID SEPRED LEVER SRESID.",
    ),
    (
        "origin",
        "REGRESSION /ORIGIN /DEPENDENT=y /METHOD=ENTER x1 x2 /SAVE=PRED LEVER MAHAL COOK.",
    ),
    (
        "listwise",
        "REGRESSION /DEPENDENT=y /METHOD=ENTER x1 x2 x3.",
    ),
    (
        "meansub",
        "REGRESSION /MISSING=MEANSUBSTITUTION /DEPENDENT=y /METHOD=ENTER x1 x2 x3.",
    ),
    (
        "pairwise",
        "REGRESSION /MISSING=PAIRWISE /DEPENDENT=y /METHOD=ENTER x1 x2 x3.",
    ),
    (
        "descriptives",
        "REGRESSION /DESCRIPTIVES=ALL /DEPENDENT=y /METHOD=ENTER x1 x2 x3.",
    ),
];

fn data_of(case: &str) -> &'static str {
    match case {
        "listwise" | "meansub" | "pairwise" => DATA_MISSING,
        _ => DATA,
    }
}

#[test]
fn every_statistic_matches_an_independent_computation() {
    let mut checked = 0;
    for (case, syntax) in CASES {
        let mut engine = Engine::default();
        let tables = run(&mut engine, &format!("{}\n{syntax}", data_of(case)));
        let mut problems = Vec::new();
        for (c, title, row, column, expected) in EXPECTED.iter().filter(|e| e.0 == *case) {
            let actual = number(cell(&tables, title, row, column));
            if !close(actual, *expected) {
                problems.push(format!(
                    "{c}: {title} / {row} / {column}: {actual} is not {expected}"
                ));
            }
            checked += 1;
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
        let data = engine.dataset().unwrap();
        for (_, name, k, expected) in SAVED.iter().filter(|s| s.0 == *case) {
            let variable = data
                .variable(name)
                .unwrap_or_else(|_| panic!("{case}: no {name}"));
            let Values::Numeric(values) = variable.values() else {
                panic!("{name} is not numeric")
            };
            let actual = values.get(*k).unwrap();
            assert!(
                close(actual, *expected),
                "{case}: {name}[{k}]: {actual} is not {expected}"
            );
            checked += 1;
        }
    }
    assert!(checked > 300, "{checked}");
}

const DATA: &str = "DATA LIST FREE /y x1 x2 x3 w g.
BEGIN DATA.
9.1 15.1 13.7 -1.7 1 0.67
3.8 8.6 9.5 0.5 2 1.7
9.1 10.1 10.6 -2.1 3 1.25
10.1 11.2 7.5 -0.7 2 0.8
1.3 7.6 12.1 -1.2 1 1.81
6.5 10 10.3 1.5 1 0.9
6.7 10 9.2 1.8 2 0.86
-2.3 4.7 11.4 -0.3 2 1.06
5.6 13.1 11.5 0.8 2 1.08
10.9 11.8 8 -0.2 3 0.85
5.2 8.1 8.2 0.6 1 0.76
12 9.5 5.2 -0.8 1 1.1
4.3 11.5 12.8 -1.7 3 1.76
2 9.2 8.8 -1.8 3 1.68
6.6 9.3 8.2 0.4 3 1.46
4.5 5.6 9.9 2.2 1 1.24
END DATA.";
const DATA_MISSING: &str = "DATA LIST FREE /y x1 x2 x3 w g.
BEGIN DATA.
9.1 15.1 13.7 -1.7 1 0.67
3.8 8.6 . 0.5 2 1.7
9.1 10.1 10.6 -2.1 3 1.25
10.1 11.2 7.5 -0.7 2 0.8
. 7.6 12.1 -1.2 1 1.81
6.5 10 10.3 1.5 1 0.9
6.7 10 9.2 1.8 2 0.86
-2.3 4.7 11.4 -0.3 2 1.06
5.6 13.1 11.5 0.8 2 1.08
10.9 11.8 8 . 3 0.85
5.2 8.1 8.2 0.6 1 0.76
12 9.5 5.2 -0.8 1 1.1
4.3 11.5 12.8 -1.7 3 1.76
2 9.2 8.8 -1.8 3 1.68
6.6 9.3 8.2 0.4 3 1.46
4.5 5.6 9.9 2.2 1 1.24
END DATA.";

/// (case, table, row, column, value)
const EXPECTED: &[(&str, &str, &str, &str, f64)] = &[
    ("enter", "Model Summary", "1", "R", 0.8594694760043731),
    (
        "enter",
        "Model Summary",
        "1",
        "R Square",
        0.7386877801832316,
    ),
    (
        "enter",
        "Model Summary",
        "1",
        "Adjusted R Square",
        0.6733597252290395,
    ),
    (
        "enter",
        "Model Summary",
        "1",
        "Std. Error of the Estimate",
        2.163140396770354,
    ),
    (
        "enter",
        "Model Summary",
        "1",
        "Change Statistics / R Square Change",
        0.7386877801832316,
    ),
    (
        "enter",
        "Model Summary",
        "1",
        "Change Statistics / F Change",
        11.307359153754046,
    ),
    (
        "enter",
        "Model Summary",
        "1",
        "Change Statistics / Sig. F Change",
        0.0008223518759960406,
    ),
    (
        "enter",
        "Model Summary",
        "1",
        "Selection Criteria / Akaike Information Criterion",
        28.08704054377205,
    ),
    (
        "enter",
        "Model Summary",
        "1",
        "Selection Criteria / Amemiya Prediction Criterion",
        0.4355203663612808,
    ),
    (
        "enter",
        "Model Summary",
        "1",
        "Selection Criteria / Mallows' Prediction Criterion",
        4.0,
    ),
    (
        "enter",
        "Model Summary",
        "1",
        "Selection Criteria / Schwarz Bayesian Criterion",
        31.177395432731174,
    ),
    (
        "enter",
        "ANOVA",
        "1 / Regression",
        "Sum of Squares",
        158.72738348632234,
    ),
    ("enter", "ANOVA", "1 / Regression", "df", 3.0),
    (
        "enter",
        "ANOVA",
        "1 / Regression",
        "Mean Square",
        52.90912782877411,
    ),
    ("enter", "ANOVA", "1 / Regression", "F", 11.307359153754048),
    (
        "enter",
        "ANOVA",
        "1 / Regression",
        "Sig.",
        0.0008223518759960398,
    ),
    (
        "enter",
        "ANOVA",
        "1 / Residual",
        "Sum of Squares",
        56.15011651367766,
    ),
    ("enter", "ANOVA", "1 / Residual", "df", 12.0),
    (
        "enter",
        "ANOVA",
        "1 / Residual",
        "Mean Square",
        4.679176376139805,
    ),
    ("enter", "ANOVA", "1 / Total", "Sum of Squares", 214.8775),
    ("enter", "ANOVA", "1 / Total", "df", 15.0),
    (
        "enter",
        "Coefficients",
        "1 / (Constant)",
        "Unstandardized Coefficients / B",
        5.403268279728634,
    ),
    (
        "enter",
        "Coefficients",
        "1 / (Constant)",
        "Unstandardized Coefficients / Std. Error",
        3.1816816279797777,
    ),
    (
        "enter",
        "Coefficients",
        "1 / (Constant)",
        "t",
        1.6982429141282316,
    ),
    (
        "enter",
        "Coefficients",
        "1 / (Constant)",
        "Sig.",
        0.11521802715765722,
    ),
    (
        "enter",
        "Coefficients",
        "1 / (Constant)",
        "95.0% Confidence Interval for B / Lower Bound",
        -1.5290204712180948,
    ),
    (
        "enter",
        "Coefficients",
        "1 / (Constant)",
        "95.0% Confidence Interval for B / Upper Bound",
        12.335557030675362,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x1",
        "Unstandardized Coefficients / B",
        1.0978567604617804,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x1",
        "Unstandardized Coefficients / Std. Error",
        0.22834817379945943,
    ),
    ("enter", "Coefficients", "1 / x1", "t", 4.807819314666134),
    (
        "enter",
        "Coefficients",
        "1 / x1",
        "Sig.",
        0.000427807846650022,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x1",
        "95.0% Confidence Interval for B / Lower Bound",
        0.6003288297573063,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x1",
        "95.0% Confidence Interval for B / Upper Bound",
        1.5953846911662546,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x1",
        "Standardized Coefficients / Beta",
        0.7541605885284631,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x1",
        "Standardized Coefficients / Std. Error",
        0.1568612585393787,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x1",
        "Correlations / Zero-order",
        0.6242728708954568,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x1",
        "Correlations / Partial",
        0.8113365085483811,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x1",
        "Correlations / Part",
        0.7094754537324464,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x1",
        "Collinearity Statistics / Tolerance",
        0.8850077684816141,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x1",
        "Collinearity Statistics / VIF",
        1.1299335843296328,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x2",
        "Unstandardized Coefficients / B",
        -1.0285742830556672,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x2",
        "Unstandardized Coefficients / Std. Error",
        0.26364724666639044,
    ),
    ("enter", "Coefficients", "1 / x2", "t", -3.9013276112729045),
    (
        "enter",
        "Coefficients",
        "1 / x2",
        "Sig.",
        0.002105013588471662,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x2",
        "95.0% Confidence Interval for B / Lower Bound",
        -1.6030122865978345,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x2",
        "95.0% Confidence Interval for B / Upper Bound",
        -0.4541362795135,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x2",
        "Standardized Coefficients / Beta",
        -0.5958487822247581,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x2",
        "Standardized Coefficients / Std. Error",
        0.15272974781790954,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x2",
        "Correlations / Zero-order",
        -0.45378632784611506,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x2",
        "Correlations / Partial",
        -0.7477656514563296,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x2",
        "Correlations / Part",
        -0.5757071961342963,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x2",
        "Collinearity Statistics / Tolerance",
        0.9335362870256183,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x2",
        "Collinearity Statistics / VIF",
        1.0711956395247846,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x3",
        "Unstandardized Coefficients / B",
        0.10219557036471871,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x3",
        "Unstandardized Coefficients / Std. Error",
        0.4409683557559922,
    ),
    ("enter", "Coefficients", "1 / x3", "t", 0.23175261678247988),
    (
        "enter",
        "Coefficients",
        "1 / x3",
        "Sig.",
        0.8206350396536416,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x3",
        "95.0% Confidence Interval for B / Lower Bound",
        -0.8585919406320193,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x3",
        "95.0% Confidence Interval for B / Upper Bound",
        1.0629830813614567,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x3",
        "Standardized Coefficients / Beta",
        0.03650276606408701,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x3",
        "Standardized Coefficients / Std. Error",
        0.15750746019989087,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x3",
        "Correlations / Zero-order",
        -0.06854950023765556,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x3",
        "Correlations / Partial",
        0.06675200122023602,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x3",
        "Correlations / Part",
        0.034199037481267014,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x3",
        "Collinearity Statistics / Tolerance",
        0.8777608692840363,
    ),
    (
        "enter",
        "Coefficients",
        "1 / x3",
        "Collinearity Statistics / VIF",
        1.1392624517605467,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Correlations / x1",
        "x1",
        1.0,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Covariances / x1",
        "x1",
        0.052142888477548124,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Correlations / x1",
        "x2",
        -0.14135256594394913,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Covariances / x1",
        "x2",
        -0.008509900446819431,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Correlations / x1",
        "x3",
        0.2802376967567845,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Covariances / x1",
        "x3",
        0.028218343960255902,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Correlations / x2",
        "x1",
        -0.14135256594394632,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Covariances / x2",
        "x1",
        -0.008509900446819263,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Correlations / x2",
        "x2",
        1.0,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Covariances / x2",
        "x2",
        0.06950987067476852,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Correlations / x2",
        "x3",
        0.16734829450172584,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Covariances / x2",
        "x3",
        0.019455928259080133,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Correlations / x3",
        "x1",
        0.2802376967567854,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Covariances / x3",
        "x1",
        0.028218343960255993,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Correlations / x3",
        "x2",
        0.16734829450172523,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Covariances / x3",
        "x2",
        0.019455928259080064,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Correlations / x3",
        "x3",
        1.0,
    ),
    (
        "enter",
        "Coefficient Correlations",
        "1 / Covariances / x3",
        "x3",
        0.1944530907781433,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 1",
        "Eigenvalue",
        2.976803855655061,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 1",
        "Condition Index",
        1.0,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 1",
        "Variance Proportions / (Constant)",
        0.003169369575972829,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 1",
        "Variance Proportions / x1",
        0.006103182442822684,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 1",
        "Variance Proportions / x2",
        0.004583389409958525,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 1",
        "Variance Proportions / x3",
        0.006050270881362366,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 2",
        "Eigenvalue",
        0.9608772477071019,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 2",
        "Condition Index",
        1.7601154485841468,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 2",
        "Variance Proportions / (Constant)",
        0.0004702169431824816,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 2",
        "Variance Proportions / x1",
        0.0001186293054857161,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 2",
        "Variance Proportions / x2",
        0.0002744612394133363,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 2",
        "Variance Proportions / x3",
        0.8770034437090959,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 3",
        "Eigenvalue",
        0.04356354576802829,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 3",
        "Condition Index",
        8.266344474963942,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 3",
        "Variance Proportions / (Constant)",
        0.012726853213616695,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 3",
        "Variance Proportions / x1",
        0.7574950774048511,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 3",
        "Variance Proportions / x2",
        0.3717070388765343,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 3",
        "Variance Proportions / x3",
        0.020740910144656014,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 4",
        "Eigenvalue",
        0.018755350869810276,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 4",
        "Condition Index",
        12.598316455910302,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 4",
        "Variance Proportions / (Constant)",
        0.983633560267228,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 4",
        "Variance Proportions / x1",
        0.23628311084684048,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 4",
        "Variance Proportions / x2",
        0.623435110474094,
    ),
    (
        "enter",
        "Collinearity Diagnostics",
        "1 / 4",
        "Variance Proportions / x3",
        0.09620537526488566,
    ),
    (
        "enter",
        "Model Summary",
        "1",
        "Durbin-Watson",
        1.9876311738888286,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Predicted Value",
        "Minimum",
        -1.1932104440450215,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Predicted Value",
        "Maximum",
        10.402564775934303,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Predicted Value",
        "Mean",
        5.962499999999993,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Predicted Value",
        "Std. Deviation",
        3.252971805250548,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Residual",
        "Minimum",
        -4.268144758430648,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Residual",
        "Maximum",
        3.725876537763366,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Residual",
        "Mean",
        7.216449660063518e-15,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Residual",
        "Std. Deviation",
        1.9347715888217514,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Cook's Distance",
        "Minimum",
        0.00037099099163193246,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Cook's Distance",
        "Maximum",
        0.4209134313811591,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Cook's Distance",
        "Mean",
        0.10417023635349426,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Cook's Distance",
        "Std. Deviation",
        0.1372786968949242,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Centered Leverage Value",
        "Minimum",
        0.02185486773801598,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Centered Leverage Value",
        "Maximum",
        0.42072252017080747,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Centered Leverage Value",
        "Mean",
        0.18750000000000044,
    ),
    (
        "enter",
        "Residuals Statistics",
        "Centered Leverage Value",
        "Std. Deviation",
        0.11823693658740893,
    ),
    (
        "blocks",
        "Model Summary",
        "1",
        "Change Statistics / R Square Change",
        0.38971661733605534,
    ),
    (
        "blocks",
        "Model Summary",
        "2",
        "Change Statistics / R Square Change",
        0.3489711628471762,
    ),
    (
        "blocks",
        "Model Summary",
        "2",
        "Change Statistics / F Change",
        8.012740386007374,
    ),
    (
        "blocks",
        "Model Summary",
        "2",
        "Change Statistics / df1",
        2.0,
    ),
    (
        "blocks",
        "Model Summary",
        "2",
        "Change Statistics / df2",
        12.0,
    ),
    (
        "blocks",
        "Model Summary",
        "2",
        "Change Statistics / Sig. F Change",
        0.006162671904119055,
    ),
    (
        "blocks",
        "Excluded Variables",
        "1 / x2",
        "Beta In",
        -0.6017721619151075,
    ),
    (
        "blocks",
        "Excluded Variables",
        "1 / x2",
        "t",
        -4.150380023199715,
    ),
    (
        "blocks",
        "Excluded Variables",
        "1 / x2",
        "Sig.",
        0.0011404128733209639,
    ),
    (
        "blocks",
        "Excluded Variables",
        "1 / x2",
        "Partial Correlation",
        -0.7549183957600455,
    ),
    (
        "blocks",
        "Excluded Variables",
        "1 / x2",
        "Collinearity Statistics / Tolerance",
        0.9604336656332845,
    ),
    (
        "blocks",
        "Excluded Variables",
        "1 / x2",
        "Collinearity Statistics / Minimum Tolerance",
        0.9604336656332841,
    ),
    (
        "blocks",
        "Excluded Variables",
        "1 / x3",
        "Beta In",
        0.13933631890443052,
    ),
    (
        "blocks",
        "Excluded Variables",
        "1 / x3",
        "t",
        0.6200918972179936,
    ),
    (
        "blocks",
        "Excluded Variables",
        "1 / x3",
        "Sig.",
        0.5459139120419761,
    ),
    (
        "blocks",
        "Excluded Variables",
        "1 / x3",
        "Partial Correlation",
        0.16949416582659546,
    ),
    (
        "blocks",
        "Excluded Variables",
        "1 / x3",
        "Collinearity Statistics / Tolerance",
        0.9030512267733525,
    ),
    (
        "blocks",
        "Excluded Variables",
        "1 / x3",
        "Collinearity Statistics / Minimum Tolerance",
        0.9030512267733525,
    ),
    (
        "path-stepwise",
        "Model Summary",
        "1",
        "R Square",
        0.38971661733605534,
    ),
    (
        "path-stepwise",
        "Model Summary",
        "2",
        "R Square",
        0.7375182060185865,
    ),
    (
        "path-forward",
        "Model Summary",
        "1",
        "R Square",
        0.38971661733605534,
    ),
    (
        "path-forward",
        "Model Summary",
        "2",
        "R Square",
        0.7375182060185865,
    ),
    (
        "path-backward",
        "Model Summary",
        "1",
        "R Square",
        0.7386877801832316,
    ),
    (
        "path-backward",
        "Model Summary",
        "2",
        "R Square",
        0.7375182060185865,
    ),
    (
        "path-backward-loose",
        "Model Summary",
        "1",
        "R Square",
        0.7386877801832316,
    ),
    (
        "path-backward-loose",
        "Model Summary",
        "2",
        "R Square",
        0.7375182060185865,
    ),
    (
        "path-stepwise-loose",
        "Model Summary",
        "1",
        "R Square",
        0.38971661733605534,
    ),
    (
        "path-stepwise-loose",
        "Model Summary",
        "2",
        "R Square",
        0.7375182060185865,
    ),
    (
        "weighted",
        "Model Summary",
        "1",
        "R Square",
        0.6859407951698749,
    ),
    ("weighted", "ANOVA", "1 / Residual", "df", 27.0),
    (
        "weighted",
        "Coefficients",
        "1 / (Constant)",
        "Unstandardized Coefficients / B",
        4.411520234282246,
    ),
    (
        "weighted",
        "Coefficients",
        "1 / (Constant)",
        "Unstandardized Coefficients / Std. Error",
        2.5970089414381987,
    ),
    (
        "weighted",
        "Coefficients",
        "1 / x1",
        "Unstandardized Coefficients / B",
        1.148502956798451,
    ),
    (
        "weighted",
        "Coefficients",
        "1 / x1",
        "Unstandardized Coefficients / Std. Error",
        0.1792796609215327,
    ),
    (
        "weighted",
        "Coefficients",
        "1 / x2",
        "Unstandardized Coefficients / B",
        -1.0031377056224358,
    ),
    (
        "weighted",
        "Coefficients",
        "1 / x2",
        "Unstandardized Coefficients / Std. Error",
        0.21071552756721368,
    ),
    (
        "weighted",
        "Coefficients",
        "1 / x3",
        "Unstandardized Coefficients / B",
        0.023485714564897453,
    ),
    (
        "weighted",
        "Coefficients",
        "1 / x3",
        "Unstandardized Coefficients / Std. Error",
        0.32573852802442,
    ),
    (
        "regwgt",
        "Model Summary",
        "1",
        "R Square",
        0.6942469587161695,
    ),
    (
        "regwgt",
        "ANOVA",
        "1 / Residual",
        "Sum of Squares",
        74.13831416172563,
    ),
    (
        "regwgt",
        "Coefficients",
        "1 / (Constant)",
        "Unstandardized Coefficients / B",
        5.16303946751596,
    ),
    (
        "regwgt",
        "Coefficients",
        "1 / (Constant)",
        "Unstandardized Coefficients / Std. Error",
        3.6017317562283773,
    ),
    (
        "regwgt",
        "Coefficients",
        "1 / x1",
        "Unstandardized Coefficients / B",
        1.0675659751248336,
    ),
    (
        "regwgt",
        "Coefficients",
        "1 / x1",
        "Unstandardized Coefficients / Std. Error",
        0.2567145615527284,
    ),
    (
        "regwgt",
        "Coefficients",
        "1 / x2",
        "Unstandardized Coefficients / B",
        -0.988732057161163,
    ),
    (
        "regwgt",
        "Coefficients",
        "1 / x2",
        "Unstandardized Coefficients / Std. Error",
        0.2863266256927884,
    ),
    (
        "regwgt",
        "Coefficients",
        "1 / x3",
        "Unstandardized Coefficients / B",
        0.2351430266742076,
    ),
    (
        "regwgt",
        "Coefficients",
        "1 / x3",
        "Unstandardized Coefficients / Std. Error",
        0.4639040338663481,
    ),
    (
        "origin",
        "Model Summary",
        "1",
        "R Square",
        0.9073760325936233,
    ),
    (
        "origin",
        "Model Summary",
        "1",
        "Adjusted R Square",
        0.8941440372498553,
    ),
    ("origin", "ANOVA", "1 / Residual", "df", 14.0),
    ("origin", "ANOVA", "1 / Total", "df", 16.0),
    (
        "origin",
        "ANOVA",
        "1 / Total",
        "Sum of Squares",
        783.6999999999999,
    ),
    (
        "origin",
        "Coefficients",
        "1 / x1",
        "Unstandardized Coefficients / B",
        1.3014823553071082,
    ),
    (
        "origin",
        "Coefficients",
        "1 / x1",
        "Unstandardized Coefficients / Std. Error",
        0.19482304287984592,
    ),
    (
        "origin",
        "Coefficients",
        "1 / x2",
        "Unstandardized Coefficients / B",
        -0.6993339342853302,
    ),
    (
        "origin",
        "Coefficients",
        "1 / x2",
        "Unstandardized Coefficients / Std. Error",
        0.19482364765271157,
    ),
    (
        "listwise",
        "Model Summary",
        "1",
        "R Square",
        0.6728205874075637,
    ),
    (
        "listwise",
        "Coefficients",
        "1 / (Constant)",
        "Unstandardized Coefficients / B",
        5.504421895224375,
    ),
    (
        "listwise",
        "Coefficients",
        "1 / x1",
        "Unstandardized Coefficients / B",
        1.0626568347475964,
    ),
    (
        "listwise",
        "Coefficients",
        "1 / x2",
        "Unstandardized Coefficients / B",
        -1.000112430024015,
    ),
    (
        "listwise",
        "Coefficients",
        "1 / x3",
        "Unstandardized Coefficients / B",
        0.12536280150184842,
    ),
    (
        "meansub",
        "Model Summary",
        "1",
        "R Square",
        0.60948271396338,
    ),
    (
        "meansub",
        "Coefficients",
        "1 / (Constant)",
        "Unstandardized Coefficients / B",
        5.7674782945487175,
    ),
    (
        "meansub",
        "Coefficients",
        "1 / x1",
        "Unstandardized Coefficients / B",
        0.9280273201836062,
    ),
    (
        "meansub",
        "Coefficients",
        "1 / x2",
        "Unstandardized Coefficients / B",
        -0.8678292933165985,
    ),
    (
        "meansub",
        "Coefficients",
        "1 / x3",
        "Unstandardized Coefficients / B",
        -0.12155328295484491,
    ),
    ("meansub", "ANOVA", "1 / Residual", "df", 12.0),
    (
        "pairwise",
        "Model Summary",
        "1",
        "R Square",
        0.6516304995733453,
    ),
    (
        "pairwise",
        "Coefficients",
        "1 / (Constant)",
        "Unstandardized Coefficients / B",
        5.605880565076658,
    ),
    (
        "pairwise",
        "Coefficients",
        "1 / x1",
        "Unstandardized Coefficients / B",
        0.986058503140499,
    ),
    (
        "pairwise",
        "Coefficients",
        "1 / x1",
        "Standardized Coefficients / Beta",
        0.6928444159115141,
    ),
    (
        "pairwise",
        "Coefficients",
        "1 / x2",
        "Unstandardized Coefficients / B",
        -0.9089743577943831,
    ),
    (
        "pairwise",
        "Coefficients",
        "1 / x2",
        "Standardized Coefficients / Beta",
        -0.5571178244905586,
    ),
    (
        "pairwise",
        "Coefficients",
        "1 / x3",
        "Unstandardized Coefficients / B",
        -0.13528547458430054,
    ),
    (
        "pairwise",
        "Coefficients",
        "1 / x3",
        "Standardized Coefficients / Beta",
        -0.05116030435780797,
    ),
    ("pairwise", "ANOVA", "1 / Residual", "df", 10.0),
    (
        "descriptives",
        "Descriptive Statistics",
        "y",
        "Mean",
        5.9625,
    ),
    (
        "descriptives",
        "Descriptive Statistics",
        "y",
        "Std. Deviation",
        3.784860191165146,
    ),
    (
        "descriptives",
        "Descriptive Statistics",
        "y",
        "Variance",
        14.325166666666666,
    ),
    ("descriptives", "Descriptive Statistics", "y", "N", 16.0),
    (
        "descriptives",
        "Correlations",
        "y / Pearson Correlation",
        "y",
        1.0,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Covariance",
        "y",
        14.32516666666666,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Sum of Squares and Cross-products",
        "y",
        214.8775,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Pearson Correlation",
        "x1",
        0.6242728708954568,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Covariance",
        "x1",
        6.1431666666666676,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Sum of Squares and Cross-products",
        "x1",
        92.1475,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Sig. (1-tailed)",
        "x1",
        0.004871246471207895,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Pearson Correlation",
        "x2",
        -0.45378632784611506,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Covariance",
        "x2",
        -3.7657500000000006,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Sum of Squares and Cross-products",
        "x2",
        -56.48625000000001,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Sig. (1-tailed)",
        "x2",
        0.03873777124650426,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Pearson Correlation",
        "x3",
        -0.06854950023765556,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Covariance",
        "x3",
        -0.3507499999999998,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Sum of Squares and Cross-products",
        "x3",
        -5.261249999999999,
    ),
    (
        "descriptives",
        "Correlations",
        "y / Sig. (1-tailed)",
        "x3",
        0.4004232942303384,
    ),
    (
        "descriptives",
        "Descriptive Statistics",
        "x1",
        "Mean",
        9.7125,
    ),
    (
        "descriptives",
        "Descriptive Statistics",
        "x1",
        "Std. Deviation",
        2.5999679485203915,
    ),
    (
        "descriptives",
        "Descriptive Statistics",
        "x1",
        "Variance",
        6.759833333333334,
    ),
    ("descriptives", "Descriptive Statistics", "x1", "N", 16.0),
    (
        "descriptives",
        "Correlations",
        "x1 / Pearson Correlation",
        "y",
        0.6242728708954568,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Covariance",
        "y",
        6.1431666666666676,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Sum of Squares and Cross-products",
        "y",
        92.1475,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Sig. (1-tailed)",
        "y",
        0.004871246471207895,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Pearson Correlation",
        "x1",
        1.0,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Covariance",
        "x1",
        6.759833333333334,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Sum of Squares and Cross-products",
        "x1",
        101.39750000000001,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Pearson Correlation",
        "x2",
        0.1989128813493885,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Covariance",
        "x2",
        1.1339166666666665,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Sum of Squares and Cross-products",
        "x2",
        17.008749999999996,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Sig. (1-tailed)",
        "x2",
        0.23009340248066357,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Pearson Correlation",
        "x3",
        -0.31136597955885825,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Covariance",
        "x3",
        -1.0944166666666664,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Sum of Squares and Cross-products",
        "x3",
        -16.416249999999998,
    ),
    (
        "descriptives",
        "Correlations",
        "x1 / Sig. (1-tailed)",
        "x3",
        0.12021684649808977,
    ),
    (
        "descriptives",
        "Descriptive Statistics",
        "x2",
        "Mean",
        9.80625,
    ),
    (
        "descriptives",
        "Descriptive Statistics",
        "x2",
        "Std. Deviation",
        2.1925536861538117,
    ),
    (
        "descriptives",
        "Descriptive Statistics",
        "x2",
        "Variance",
        4.807291666666667,
    ),
    ("descriptives", "Descriptive Statistics", "x2", "N", 16.0),
    (
        "descriptives",
        "Correlations",
        "x2 / Pearson Correlation",
        "y",
        -0.45378632784611506,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Covariance",
        "y",
        -3.7657500000000006,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Sum of Squares and Cross-products",
        "y",
        -56.48625000000001,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Sig. (1-tailed)",
        "y",
        0.03873777124650426,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Pearson Correlation",
        "x1",
        0.19891288134938853,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Covariance",
        "x1",
        1.1339166666666665,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Sum of Squares and Cross-products",
        "x1",
        17.008749999999996,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Sig. (1-tailed)",
        "x1",
        0.23009340248066357,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Pearson Correlation",
        "x2",
        0.9999999999999998,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Covariance",
        "x2",
        4.807291666666667,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Sum of Squares and Cross-products",
        "x2",
        72.109375,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Pearson Correlation",
        "x3",
        -0.21778627054600255,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Covariance",
        "x3",
        -0.6455416666666667,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Sum of Squares and Cross-products",
        "x3",
        -9.683125,
    ),
    (
        "descriptives",
        "Correlations",
        "x2 / Sig. (1-tailed)",
        "x3",
        0.2088908880367477,
    ),
    (
        "descriptives",
        "Descriptive Statistics",
        "x3",
        "Mean",
        -0.16874999999999996,
    ),
    (
        "descriptives",
        "Descriptive Statistics",
        "x3",
        "Std. Deviation",
        1.351896815589119,
    ),
    (
        "descriptives",
        "Descriptive Statistics",
        "x3",
        "Variance",
        1.8276250000000003,
    ),
    ("descriptives", "Descriptive Statistics", "x3", "N", 16.0),
    (
        "descriptives",
        "Correlations",
        "x3 / Pearson Correlation",
        "y",
        -0.06854950023765558,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Covariance",
        "y",
        -0.3507499999999998,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Sum of Squares and Cross-products",
        "y",
        -5.261249999999999,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Sig. (1-tailed)",
        "y",
        0.4004232942303384,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Pearson Correlation",
        "x1",
        -0.31136597955885825,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Covariance",
        "x1",
        -1.0944166666666664,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Sum of Squares and Cross-products",
        "x1",
        -16.416249999999998,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Sig. (1-tailed)",
        "x1",
        0.12021684649808977,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Pearson Correlation",
        "x2",
        -0.21778627054600255,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Covariance",
        "x2",
        -0.6455416666666667,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Sum of Squares and Cross-products",
        "x2",
        -9.683125,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Sig. (1-tailed)",
        "x2",
        0.2088908880367477,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Pearson Correlation",
        "x3",
        1.0,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Covariance",
        "x3",
        1.8276250000000003,
    ),
    (
        "descriptives",
        "Correlations",
        "x3 / Sum of Squares and Cross-products",
        "x3",
        27.414375000000003,
    ),
];

/// (case, variable, case index, value)
const SAVED: &[(&str, &str, usize, f64)] = &[
    ("enter", "PRE_1", 0, 7.715705215218858),
    ("enter", "RES_1", 0, 1.384294784781142),
    ("enter", "ZPR_1", 0, 0.5389549372635372),
    ("enter", "ZRE_1", 0, 0.6399468045846416),
    ("enter", "SRE_1", 0, 0.8902092138878999),
    ("enter", "DRE_1", 0, 2.6787057076068503),
    ("enter", "SDR_1", 0, 0.881928789685054),
    ("enter", "ADJ_1", 0, 6.421294292393086),
    ("enter", "SEP_1", 0, 1.5036899284101037),
    ("enter", "MAH_1", 0, 6.310837802562112),
    ("enter", "COO_1", 0, 0.18525407295195523),
    ("enter", "LEV_1", 0, 0.42072252017080747),
    ("enter", "DFF_1", 0, 1.2944109228257714),
    ("enter", "SDF_1", 0, 0.852815947741881),
    ("enter", "COV_1", 0, 2.08528270356024),
    ("enter", "LMCI_1", 0, 4.439446307363258),
    ("enter", "UMCI_1", 0, 10.991964123074457),
    ("enter", "LICI_1", 0, 1.975759472807911),
    ("enter", "UICI_1", 0, 13.455650957629803),
    ("enter", "DFB0_1", 0, -2.07158863707814),
    ("enter", "SDB0_1", 0, -0.6450423587591464),
    ("enter", "DFB1_1", 0, 0.11711384731829089),
    ("enter", "SDB1_1", 0, 0.508103446144985),
    ("enter", "DFB2_1", 0, 0.11164101675954474),
    ("enter", "SDB2_1", 0, 0.4195096716615149),
    ("enter", "DFB3_1", 0, -0.040057962230559546),
    ("enter", "SDB3_1", 0, -0.08999592858103246),
    ("enter", "PRE_1", 5, 5.940814124420141),
    ("enter", "RES_1", 5, 0.5591858755798587),
    ("enter", "ZPR_1", 5, -0.00666648126025846),
    ("enter", "ZRE_1", 5, 0.2585065104487638),
    ("enter", "SRE_1", 5, 0.2881004020423437),
    ("enter", "DRE_1", 5, 0.6945458989903956),
    ("enter", "SDR_1", 5, 0.27679406310691773),
    ("enter", "ADJ_1", 5, 5.805454101009643),
    ("enter", "SEP_1", 5, 0.9549473823719677),
    ("enter", "MAH_1", 5, 1.9858494202607502),
    ("enter", "COO_1", 5, 0.0050229859696265195),
    ("enter", "LEV_1", 5, 0.13238996135071668),
    ("enter", "DFF_1", 5, 0.1353600234104979),
    ("enter", "SDF_1", 5, 0.13618330967450565),
    ("enter", "COV_1", 5, 1.710966500831581),
    ("enter", "LMCI_1", 5, 3.8601625160546007),
    ("enter", "UMCI_1", 5, 8.021465732785682),
    ("enter", "LICI_1", 5, 0.788900323713408),
    ("enter", "UICI_1", 5, 11.092727925126875),
    ("enter", "DFB0_1", 5, -0.12511351978631424),
    ("enter", "SDB0_1", 5, -0.0377798673228717),
    ("enter", "DFB1_1", 5, 0.008591127072808291),
    ("enter", "SDB1_1", 5, 0.036146437979879646),
    ("enter", "DFB2_1", 5, 0.00955034860294246),
    ("enter", "SDB2_1", 5, 0.03480237566084313),
    ("enter", "DFB3_1", 5, 0.050795787905616785),
    ("enter", "SDB3_1", 5, 0.11067083390231468),
    ("enter", "PRE_1", 11, 10.402564775934303),
    ("enter", "RES_1", 11, 1.5974352240656966),
    ("enter", "ZPR_1", 11, 1.364925686957293),
    ("enter", "ZRE_1", 11, 0.7384796781802625),
    ("enter", "SRE_1", 11, 0.9671652197458164),
    ("enter", "DRE_1", 11, 2.7399806769926456),
    ("enter", "SDR_1", 11, 0.96433809186808),
    ("enter", "ADJ_1", 11, 9.260019323007354),
    ("enter", "SEP_1", 11, 1.3968433383386534),
    ("enter", "MAH_1", 11, 5.317354984128865),
    ("enter", "COO_1", 11, 0.16725980236442126),
    ("enter", "LEV_1", 11, 0.3544903322752577),
    ("enter", "DFF_1", 11, 1.1425454529269494),
    ("enter", "SDF_1", 11, 0.8155572199918882),
    ("enter", "COV_1", 11, 1.7558808060121915),
    ("enter", "LMCI_1", 11, 7.359104589332167),
    ("enter", "UMCI_1", 11, 13.44602496253644),
    ("enter", "LICI_1", 11, 4.792239063290634),
    ("enter", "UICI_1", 11, 16.012890488577973),
    ("enter", "DFB0_1", 11, 1.9897479900909651),
    ("enter", "SDB0_1", 11, 0.6235481656721007),
    ("enter", "DFB1_1", 11, 0.006034602221579588),
    ("enter", "SDB1_1", 11, 0.026349947672612447),
    ("enter", "DFB2_1", 11, -0.19362017476166393),
    ("enter", "SDB2_1", 11, -0.7322443326211732),
    ("enter", "DFB3_1", 11, -0.12786706311453777),
    ("enter", "SDB3_1", 11, -0.2891211858699399),
    ("regwgt", "PRE_1", 0, 7.337913363446865),
    ("regwgt", "RES_1", 0, 1.7620866365531347),
    ("regwgt", "SEP_1", 0, 1.7284799663657628),
    ("regwgt", "LEV_1", 0, 0.28869747023676906),
    ("regwgt", "SRE_1", 0, 0.7057645978208722),
    ("regwgt", "PRE_1", 7, -1.1614888090368423),
    ("regwgt", "RES_1", 7, -1.1385111909631576),
    ("regwgt", "SEP_1", 7, 1.4416930253739597),
    ("regwgt", "LEV_1", 7, 0.3007588502994423),
    ("regwgt", "SRE_1", 7, -0.5879242559884563),
    ("origin", "PRE_1", 2, 5.732032085177292),
    ("origin", "LEV_1", 2, 0.06977011414932434),
    ("origin", "MAH_1", 2, 1.1163218263891894),
    ("origin", "COO_1", 2, 0.088196136735291),
];

fn data_engine(data: &str) -> Engine {
    let mut engine = Engine::default();
    run(&mut engine, data);
    engine
}

#[test]
fn default_statistics_give_the_four_tables_and_charts_warn() {
    let mut engine = data_engine(DATA);
    let tables = run(
        &mut engine,
        "REGRESSION /DEPENDENT=y /METHOD=ENTER x1 /METHOD=ENTER x2 /SCATTERPLOT=(*ZRESID ,*ZPRED) \
         /RESIDUALS HISTOGRAM(ZRESID) NORMPROB(ZRESID).",
    );
    assert_eq!(
        titles(&tables),
        [
            "Variables Entered/Removed",
            "Model Summary",
            "ANOVA",
            "Coefficients",
            "Excluded Variables",
            "Residuals Statistics"
        ]
    );
    assert!(engine.warnings().is_empty(), "{:?}", engine.warnings());
    // the histogram, the P-P plot and the scatterplot
    assert_eq!(engine.take_charts().len(), 3);
    // model 2 holds every variable, so only model 1 lists x2 as excluded
    assert_eq!(row_keys(&tables[4]), ["1 / x2"]);
    let entered = &tables[0];
    assert_eq!(entered.rows[1][1], Cell::Text("x2".into()));
    assert_eq!(entered.rows[1][3], Cell::Text("Enter".into()));
}

#[test]
fn remove_takes_variables_out_in_one_model() {
    let tables = run(
        &mut data_engine(DATA),
        "REGRESSION /VARIABLES=y x1 x2 x3 /DEPENDENT=y /METHOD=ENTER /METHOD=REMOVE x3 x2.",
    );
    let entered = &tables[0];
    assert_eq!(row_keys(entered), ["1", "2"]);
    assert_eq!(entered.rows[1][2], Cell::Text("x2, x3".into()));
    assert_eq!(entered.rows[1][3], Cell::Text("Remove".into()));
    let after = number(cell(&tables, "Model Summary", "2", "R Square"));
    let one = run(
        &mut data_engine(DATA),
        "REGRESSION /DEPENDENT=y /METHOD=ENTER x1.",
    );
    assert!(close(
        after,
        number(cell(&one, "Model Summary", "1", "R Square"))
    ));
    let stepwise = run(
        &mut data_engine(DATA),
        "REGRESSION /CRITERIA=FIN(4) FOUT(3) /DEPENDENT=y /METHOD=STEPWISE x1 x2 x3.",
    );
    assert_eq!(
        stepwise[0].rows[0][3],
        Cell::Text("Stepwise (Criteria: F-to-enter >= 4.000, F-to-remove <= 3.000)".into())
    );
}

#[test]
fn pin_above_pout_moves_pout_with_a_warning() {
    let mut engine = data_engine(DATA);
    run(
        &mut engine,
        "REGRESSION /CRITERIA=PIN(.2) POUT(.1) /DEPENDENT=y /METHOD=STEPWISE x1 x2 x3.",
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("POUT is set to 0.2")),
        "{:?}",
        engine.warnings()
    );
}

/// A split group without valid cases is told so, not that the dependent has no variance.
#[test]
fn a_split_group_without_valid_cases_gets_no_equation() {
    let mut engine = data_engine(DATA);
    run(
        &mut engine,
        "COMPUTE part = $CASENUM > 6.\nIF part = 1 x1 = $SYSMIS.\nSPLIT FILE BY part.\n\
         REGRESSION /DEPENDENT=y /METHOD=ENTER x1.",
    );
    let warnings = engine.warnings();
    assert!(
        warnings
            .iter()
            .any(|w| w.starts_with("part = 1: too few cases have valid values")),
        "{warnings:?}"
    );
    assert!(
        !warnings
            .iter()
            .any(|w| w.contains("no variance") || w.starts_with("part = 0")),
        "{warnings:?}"
    );
}

#[test]
fn a_variable_that_breaks_the_tolerance_stays_out() {
    let mut engine = data_engine(DATA);
    let tables = run(
        &mut engine,
        "COMPUTE x4 = x1 + x2.\nREGRESSION /DEPENDENT=y /METHOD=ENTER x1 x2 x4.",
    );
    // the constant and two of the three variables
    assert_eq!(row_keys(&tables[3]).len(), 3, "{:?}", row_keys(&tables[3]));
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("not entered") && w.contains("tolerance")),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn saved_variables_get_names_labels_and_formats() {
    let mut engine = data_engine(DATA);
    run(
        &mut engine,
        "REGRESSION /DEPENDENT=y /METHOD=ENTER x1 x2 /SAVE=PRED RESID(r) DFBETA(dfb) MCIN.\n\
         REGRESSION /DEPENDENT=y /METHOD=ENTER x1 /SAVE=PRED.",
    );
    let data = engine.dataset().unwrap();
    for name in [
        "PRE_1", "r", "dfb0", "dfb1", "dfb2", "LMCI_1", "UMCI_1", "PRE_2",
    ] {
        assert!(data.variable_index(name).is_some(), "{name}");
    }
    let pre = data.variable("PRE_1").unwrap();
    assert_eq!(pre.label(), Some("Unstandardized Predicted Value"));
    assert_eq!(pre.format(), "F11.5");
    assert_eq!(data.variable("dfb1").unwrap().label(), Some("DFBETA x1"));
    assert_eq!(
        data.variable("LMCI_1").unwrap().label(),
        Some("95% Mean Confidence Interval Lower Bound for y")
    );
    let error = run_error(&format!(
        "{DATA}\nREGRESSION /DEPENDENT=y /METHOD=ENTER x1 /SAVE=PRED(x2)."
    ));
    assert_eq!(error, "REGRESSION /SAVE: variable x2 already exists");
}

#[test]
fn every_dependent_gets_its_equation_and_saved_variables() {
    let mut engine = data_engine(DATA);
    let tables = run(
        &mut engine,
        "REGRESSION /DEPENDENT=y x3 /METHOD=ENTER x1 x2 /SAVE=PRED.",
    );
    let summaries: Vec<&Table> = tables
        .iter()
        .filter(|t| t.title == "Model Summary")
        .collect();
    assert_eq!(summaries.len(), 2);
    let caption = summaries[1].caption.as_ref().unwrap();
    assert!(caption.ends_with("Dependent variable: x3."), "{caption}");
    assert!(engine.dataset().unwrap().variable_index("PRE_2").is_some());
}

#[test]
fn casewise_and_outlier_tables_list_the_cases() {
    let tables = run(
        &mut data_engine(DATA),
        "REGRESSION /DEPENDENT=y /METHOD=ENTER x1 x2 x3 /RESIDUALS=OUTLIERS(ZRESID COOK) ID(w) \
         /CASEWISE=PLOT(ZRESID) OUTLIERS(1.5) DEPENDENT PRED COOK.",
    );
    let casewise = tables
        .iter()
        .find(|t| t.title == "Casewise Diagnostics")
        .unwrap();
    assert_eq!(
        casewise.columns,
        [
            "Case Number",
            "w",
            "Std. Residual",
            "y",
            "Predicted Value",
            "Cook's Distance"
        ]
    );
    assert!(!casewise.rows.is_empty());
    for row in &casewise.rows {
        assert!(number(&row[2]).abs() >= 1.5);
    }
    let outliers = tables
        .iter()
        .find(|t| t.title == "Outlier Statistics")
        .unwrap();
    assert_eq!(outliers.rows.len(), 20);
    assert!(number(&outliers.rows[0][4]).abs() >= number(&outliers.rows[1][4]).abs());
    // the largest standardized residual of the casewise table leads the outliers
    let largest = casewise
        .rows
        .iter()
        .map(|r| number(&r[2]).abs())
        .fold(0.0, f64::max);
    assert!(close(number(&outliers.rows[0][4]).abs(), largest));
}

#[test]
fn casewise_defaults_keep_the_default_columns_and_label_is_noted() {
    let mut engine = data_engine(DATA);
    let tables = run(
        &mut engine,
        "REGRESSION /STATISTICS=DEFAULTS LABEL /DEPENDENT=y /METHOD=ENTER x1 x2 x3 \
         /CASEWISE=DEFAULTS ALL SRE.",
    );
    let casewise = tables
        .iter()
        .find(|t| t.title == "Casewise Diagnostics")
        .unwrap();
    assert_eq!(
        casewise.columns,
        [
            "Case Number",
            "Std. Residual",
            "y",
            "Predicted Value",
            "Residual",
            "Stud. Residual"
        ]
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("STATISTICS LABEL changes nothing")),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn errors_and_unsupported_methods() {
    assert_eq!(
        run_error(&format!(
            "{DATA}\nSTRING s (A3).\nREGRESSION /DEPENDENT=y /METHOD=ENTER x1 s."
        )),
        "REGRESSION needs numeric variables, but s is a string variable"
    );
    let (_, errors) = parse("REGRESSION /DEPENDENT=y /METHOD=ENTER x1 /SELECT=x2 IS 1.");
    assert!(errors[0].expected.contains(&"EQ".to_string()));
    let (_, errors) = parse("REGRESSION /DEPENDENT=y /METHOD=ENTER.");
    assert!(
        errors[0].message.contains("needs a variable list"),
        "{:?}",
        errors[0]
    );
}

// Thirty cases of y and four predictors. Expected values: the R square of lm() with and without
// each set, and anova() of the two fits for the change in sum of squares, F and its significance.
const TEST_DATA: &str = "DATA LIST FREE / y x1 x2 x3 x4.
BEGIN DATA
8.19 8.08 4.94 5.57 -0.85
10.87 9.41 5.56 5.92 -0.99
10.93 10.52 5.99 5.26 -0.65
8.88 7.7 4.59 5.35 1.05
11.77 10.39 4.84 6.17 -0.39
8.88 10.06 5.74 4.52 -0.07
10.12 10.17 6.39 4.58 -0.46
11 12.23 6.15 5.96 0.54
6.27 7.56 2.8 3.71 0.93
12.32 12.53 7.06 5.19 -0.21
10.07 8.51 5.04 4.97 0.62
9.62 7.74 3.56 5.47 -0.41
11.74 8.57 5.98 6.02 1.05
8.79 10.51 4.46 5.27 0.6
10.43 10.3 5.5 5.23 1.02
7.95 9.38 2.42 5.75 0.61
11.66 8.09 3.88 6.22 0.21
8.91 8.7 5.48 5.38 -1.9
8.88 12.45 5.77 4.01 -0.68
9.15 10.4 4.3 4.84 0.48
9.76 8.84 5.15 6.74 -0.46
6.99 8.12 3.25 4.65 -0.28
9.4 9.59 5.06 5.69 -0.41
9.49 6.67 1.6 6.22 1.62
11.16 9.03 3.1 5.79 -0.72
9.81 8.52 3.81 4.99 -0.45
9.86 12.32 5.12 5.22 0.01
9.45 12.02 7.37 4.11 0.22
12.23 9.86 5.85 5.44 0.19
8.79 7.73 3.08 4.11 -0.05
END DATA.
";

#[test]
fn method_test_enters_the_sets_and_tests_each_by_the_change_in_r_square() {
    let mut engine = Engine::default();
    let tables = run(
        &mut engine,
        &format!("{TEST_DATA}REGRESSION /DEPENDENT=y /METHOD=ENTER x4 /METHOD=TEST(x1 x2)(x3)."),
    );
    let entered = tables
        .iter()
        .find(|t| t.title == "Variables Entered/Removed")
        .unwrap();
    // x4 first, then the sets enter together as the second model
    assert_eq!(entered.rows.len(), 2);
    assert_eq!(entered.rows[1][3], Cell::Text("Test".into()));
    let tests = tables.iter().find(|t| t.title == "Subset Tests").unwrap();
    assert_eq!(tests.rows.len(), 3);
    let value = |r: usize, c: usize| match &tests.rows[r][c] {
        Cell::Number(n) => *n,
        other => panic!("{other:?}"),
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-8 * b.abs().max(1.0), "{a} vs {b}");
    // set 1 (x1, x2)
    near(value(0, 2), 0.278_209_771_671_84);
    near(value(0, 3), 17.307_894_506_023_9);
    near(value(0, 4), 2.0);
    near(value(0, 6), 7.630_293_244_296_07);
    near(value(0, 7), 0.002_589_696_647_778_05);
    // set 2 (x3)
    near(value(1, 2), 0.322_115_921_152_167);
    near(value(1, 3), 20.039_369_388_464_6);
    near(value(1, 6), 17.668_961_965_482);
    near(value(1, 7), 0.000_293_381_793_458_167);
    // the residual of the full equation: sum of squares and df
    near(value(2, 3), 28.353_914_377_671_8);
    near(value(2, 4), 25.0);
}

// Twenty-four cases, those with g = 1 (16) make the equation. The expected values are those of lm()
// on them; for an unselected case i the leverage, Mahalanobis distance and Cook's distance are
// the ones of case i in the equation with that case added (hatvalues, minus 1/(C+1) for the
// centred leverage, and cooks.distance); the manual's Cook formula uses 1/W where that refit has
// 1/(W + 1), which the test allows for.
const SELECT_DATA: &str = "DATA LIST FREE / y x1 x2 g.
BEGIN DATA
3.5 8.5 4 1
0.3 8.4 9 1
5.9 9.7 5.3 2
4.4 9.4 3.9 1
3.7 10.9 5.6 1
2.9 7.6 5.6 2
6.5 12.4 3.6 1
3.7 10 4.5 1
3.4 9.5 6.6 2
4.3 9.3 5.3 1
8 12.6 5 1
6.3 9.1 3.5 2
4.4 10.1 5.6 1
3.9 9.5 3.8 1
6.5 13.7 5.5 2
3.9 8.3 5.1 1
4.7 9.8 3.8 1
3.1 4.8 2 2
5.9 11.8 3.9 1
4.9 8.6 5.6 1
5 13.5 7.6 2
6.5 10.4 4.7 1
5.5 9.5 3.5 1
4.9 11.9 3 2
END DATA.
";

#[test]
fn select_fits_the_selected_cases_and_gives_the_others_leverage_and_cooks_distance() {
    let mut engine = Engine::default();
    let tables = run(
        &mut engine,
        &format!(
            "{SELECT_DATA}REGRESSION SELECT g EQ 1 /DEPENDENT=y /METHOD=ENTER x1 x2\n\
             /SAVE=PRED RESID ZRESID SRESID LEVER MAHAL COOK."
        ),
    );
    let coefficients = tables.iter().find(|t| t.title == "Coefficients").unwrap();
    let b = coefficients
        .column_titles()
        .iter()
        .position(|t| t == "Unstandardized Coefficients / B")
        .unwrap();
    let number = |cell: &Cell| match cell {
        Cell::Number(n) => *n,
        other => panic!("{other:?}"),
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-7 * b.abs().max(1.0), "{a} vs {b}");
    near(number(&coefficients.rows[0][b]), -0.119_126_571_122_113);
    near(number(&coefficients.rows[1][b]), 0.736_070_419_929_582);
    near(number(&coefficients.rows[2][b]), -0.538_325_186_486_534);
    let column = |name: &str| values(&engine, name);
    let pred = column("PRE_1");
    let resid = column("RES_1");
    let zresid = column("ZRE_1");
    let sresid = column("SRE_1");
    let lever = column("LEV_1");
    let mahal = column("MAH_1");
    let cook = column("COO_1");
    // (case number, prediction, residual, ZRESID, SRESID, centred leverage, MAHAL, COOK)
    for (case, p, e, z, sr, h, m, d) in [
        (
            3,
            4.167_633_013_816_2,
            1.732_366_986_186_1,
            1.678_842_202_295_65,
            1.621_580_187_795_83,
            0.008_229_189_330_701_74,
            0.131_667_029_291_228,
            0.056_428_333_399_845_6,
        ),
        (
            6,
            2.460_387_576_018_12,
            0.439_612_423_981_883,
            0.426_029_759_237_15,
            0.378_848_358_788_158,
            0.150_405_082_901_49,
            2.406_481_326_555_83,
            0.013_483_288_832_205_2,
        ),
        (
            15,
            7.004_249_656_232_19,
            -0.504_249_656_237_219,
            -0.488_669_900_855_694,
            -0.373_998_346_145_313,
            0.355_432_018_810_661,
            5.686_912_300_970_58,
            0.035_132_986_479_461_2,
        ),
    ] {
        let k = case - 1;
        near(pred[k].unwrap(), p);
        near(resid[k].unwrap(), e);
        near(zresid[k].unwrap(), z);
        near(sresid[k].unwrap(), sr);
        near(lever[k].unwrap(), h);
        near(mahal[k].unwrap(), m);
        // the manual's numerator is h' + 1/W where the equation with the case added has
        // h' + 1/(W + 1), so Cook's distance is that of the refit times the ratio of the two
        near(cook[k].unwrap(), d * (h + 1.0 / 16.0) / (h + 1.0 / 17.0));
    }
    // a selected case has the leverage of the equation itself: it lies between 0 and 1
    assert!(lever[0].unwrap() > 0.0 && lever[0].unwrap() < 1.0);
}

#[test]
fn select_reports_residuals_for_both_groups_apart_or_pooled_and_marks_the_casewise_list() {
    let mut engine = Engine::default();
    let tables = run(
        &mut engine,
        &format!(
            "{SELECT_DATA}REGRESSION SELECT g EQ 1 /DEPENDENT=y /METHOD=ENTER x1 x2\n\
             /RESIDUALS=DURBIN OUTLIERS(RESID) /CASEWISE=ALL PLOT(ZRESID)."
        ),
    );
    let n_of = |t: &Table| match t.rows[0].last() {
        Some(Cell::Number(n)) => *n,
        other => panic!("{other:?}"),
    };
    let selected = tables
        .iter()
        .find(|t| t.title == "Residuals Statistics")
        .unwrap();
    let unselected = tables
        .iter()
        .find(|t| t.title == "Residuals Statistics: Unselected Cases")
        .unwrap();
    assert_eq!(n_of(selected), 16.0);
    assert_eq!(n_of(unselected), 8.0);
    // one casewise list with a status for each case
    let casewise = tables
        .iter()
        .find(|t| t.title == "Casewise Diagnostics")
        .unwrap();
    let status = casewise
        .column_titles()
        .iter()
        .position(|t| t == "Selected Status")
        .unwrap();
    let marks: Vec<&Cell> = casewise.rows.iter().map(|r| &r[status]).collect();
    assert_eq!(marks.len(), 24);
    assert_eq!(
        marks
            .iter()
            .filter(|m| ***m == Cell::Text("S".into()))
            .count(),
        16
    );
    // outlier statistics apart
    assert!(tables.iter().any(|t| t.title == "Outlier Statistics"));
    assert!(
        tables
            .iter()
            .any(|t| t.title == "Outlier Statistics: Unselected Cases")
    );
    // POOLED: one table over all cases
    let pooled = run(
        &mut engine,
        "REGRESSION SELECT g EQ 1 /DEPENDENT=y /METHOD=ENTER x1 x2 /RESIDUALS=DURBIN POOLED.",
    );
    let all = pooled
        .iter()
        .find(|t| t.title == "Residuals Statistics")
        .unwrap();
    assert_eq!(n_of(all), 24.0);
    assert!(
        pooled
            .iter()
            .all(|t| t.title != "Residuals Statistics: Unselected Cases")
    );
    // without SELECT nothing changes: one table of every case
    let plain = run(
        &mut engine,
        "REGRESSION /DEPENDENT=y /METHOD=ENTER x1 x2 /RESIDUALS=DURBIN.",
    );
    assert_eq!(
        n_of(
            plain
                .iter()
                .find(|t| t.title == "Residuals Statistics")
                .unwrap()
        ),
        24.0
    );
}

#[test]
fn select_charts_come_apart_or_pooled_and_a_string_variable_selects_by_text() {
    let mut engine = Engine::default();
    run(&mut engine, SELECT_DATA);
    run(
        &mut engine,
        "STRING grp (A1).\nCOMPUTE grp = 'a'.\nIF (g = 2) grp = 'b'.",
    );
    let apart = run(
        &mut engine,
        "REGRESSION SELECT grp EQ 'a' /DEPENDENT=y /METHOD=ENTER x1 x2 /RESIDUALS=HISTOGRAM(ZRESID).",
    );
    assert!(!apart.is_empty());
    let titles: Vec<String> = engine
        .take_charts()
        .iter()
        .map(|c| c.title.clone())
        .collect();
    assert!(
        titles.iter().any(|t| t.ends_with("(selected cases)")),
        "{titles:?}"
    );
    assert!(
        titles.iter().any(|t| t.ends_with("(unselected cases)")),
        "{titles:?}"
    );
    run(
        &mut engine,
        "REGRESSION SELECT grp EQ 'a' /DEPENDENT=y /METHOD=ENTER x1 x2 /RESIDUALS=HISTOGRAM(ZRESID) POOLED.",
    );
    let titles: Vec<String> = engine
        .take_charts()
        .iter()
        .map(|c| c.title.clone())
        .collect();
    assert_eq!(titles.len(), 1, "{titles:?}");
    assert!(titles[0].ends_with("(all cases)"));
    // errors: a number against a string variable, the variable on the analysis
    let error = run_error(&format!(
        "{SELECT_DATA}\nREGRESSION SELECT g EQ 'a' /DEPENDENT=y /METHOD=ENTER x1."
    ));
    assert!(error.contains("not quoted text"), "{error}");
    let error = run_error(&format!(
        "{SELECT_DATA}\nREGRESSION SELECT x1 GT 5 /DEPENDENT=y /METHOD=ENTER x1."
    ));
    assert!(error.contains("cannot be on SELECT"), "{error}");
}

/// Algorithms: the residual sum of squares has C - p* degrees of freedom. When the case
/// weights add up to less than the coefficients (here 16 cases of weight 0.125 make C = 2
/// against p* = 4) there is no s2: its df, mean square, adjusted R square, the R square change
/// test, the standard errors and the saved values drawn from s2 are empty, with a warning.
/// Before, the df was -2, the mean square negative and the adjusted R square above 1.
#[test]
fn weights_below_the_coefficient_count_leave_the_residual_statistics_empty() {
    let mut engine = data_engine(DATA);
    let tables = run(
        &mut engine,
        "COMPUTE wt = 0.125.\nWEIGHT BY wt.\nREGRESSION /DEPENDENT=y /METHOD=ENTER x1 x2 x3 \
         /STATISTICS=DEFAULTS CHANGE SELECTION /SAVE PRED COOK SEPRED.",
    );
    for (title, row, column) in [
        ("ANOVA", "1 / Residual", "df"),
        ("ANOVA", "1 / Residual", "Mean Square"),
        ("Model Summary", "1", "Adjusted R Square"),
        ("Model Summary", "1", "Change Statistics / df2"),
        (
            "Coefficients",
            "1 / (Constant)",
            "Unstandardized Coefficients / Std. Error",
        ),
    ] {
        assert_eq!(
            cell(&tables, title, row, column),
            &Cell::Empty,
            "{title} {row} {column}"
        );
    }
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("no residual degrees of freedom")),
        "{:?}",
        engine.warnings()
    );
    let data = engine.dataset().unwrap();
    let saved = |name: &str| match data.variable(name).unwrap().values() {
        Values::Numeric(v) => (0..data.case_count()).map(|k| v.get(k)).collect::<Vec<_>>(),
        Values::String(_) => panic!("{name}"),
    };
    assert!(saved("PRE_1").iter().all(Option::is_some));
    assert!(saved("COO_1").iter().all(Option::is_none));
    assert!(saved("SEP_1").iter().all(Option::is_none));
}

/// 24 invented cases (the w3b audit's, seed 7 in R). Given x1, x2 and x3, z has a partial F of
/// 1.170 with a probability of 0.293 (R's anova of the two nested lm fits).
const CYCLE: &str = "DATA LIST FREE /id y x1 x2 x3 f g.
BEGIN DATA
1 12.7 16.9 7.5 5.2 2.67 3.24
2 4.4 6.4 5.4 2.9 2.25 2.95
3 4.1 7.9 6.5 2.1 0.65 2.28
4 5.4 8.8 6.2 2.6 1.59 1.3
5 6 7.1 3 2.5 1.33 1.47
6 6.2 7.2 4.4 3.9 2.76 2.68
7 11.4 12.2 3.3 4.4 1.6 2.77
8 9.9 9.6 6.4 3.4 1.46 2.99
9 8.6 10.5 5.2 1.6 2.25 3.01
10 14.5 16.6 4.8 5.3 2.68 1.12
11 9.9 11.1 4.2 3.5 2.3 2.97
12 15.6 18.2 3.9 4.6 1.61 1.18
13 12.7 16.8 7 5.1 1.67 0.91
14 10.1 11 2.8 3.5 2.67 3.64
15 13.5 15.7 4.7 5.3 0.8 3.77
16 9.2 11.4 5.6 4.1 0.54 3.88
17 3.1 7.3 7.4 2.5 2.05 0.61
18 9.2 9.1 3.6 3.8 1.63 1.67
19 10.6 10 4.4 3.8 0.64 3.49
20 12.1 13 2.4 5.1 1.49 1.7
21 12 12.5 4.2 5 2.6 3.38
22 11.1 12.1 4.2 4.3 1.79 0.4
23 11.5 13.9 7.7 4.6 2.62 2.55
24 3.2 5.8 6.2 0.8 1.35 2.21
END DATA.
COMPUTE z = id / 7 + f.
";

/// The manual: when entry is less strict than removal STEPWISE adjusts the removal criterion
/// and warns, so that no variable enters and leaves in turn. FIN(1) with the default POUT(0.10)
/// mixes an F and a probability: z (F 1.17 > 1, probability 0.293 > 0.10) entered and left
/// in turn until MAXSTEPS, and the last model depended on whether the count of steps was even.
/// Now z, which still meets the entry criterion, stays, with a warning, whatever MAXSTEPS is.
#[test]
fn stepwise_with_fin_and_the_default_pout_does_not_cycle() {
    let mut last = Vec::new();
    for steps in [7, 8, 20] {
        let mut engine = data_engine(CYCLE);
        let tables = run(
            &mut engine,
            &format!(
                "REGRESSION /CRITERIA=FIN(1) MAXSTEPS({steps}) /DEPENDENT=y \
                 /METHOD=STEPWISE x1 x2 x3 z /STATISTICS=R COEFF."
            ),
        );
        let entered = tables
            .iter()
            .find(|t| t.title == "Variables Entered/Removed")
            .expect("the steps");
        let removed: Vec<&Cell> = entered.rows.iter().map(|r| &r[2]).collect();
        assert!(
            removed
                .iter()
                .all(|c| !matches!(c, Cell::Text(t) if t.contains('z'))),
            "MAXSTEPS({steps}): {removed:?}"
        );
        assert!(
            engine
                .warnings()
                .iter()
                .any(|w| w.contains("less strict than the removal criterion")),
            "{:?}",
            engine.warnings()
        );
        let coefficients = tables
            .iter()
            .rev()
            .find(|t| t.title == "Coefficients")
            .unwrap();
        let keys = row_keys(coefficients);
        let last_model = keys
            .last()
            .unwrap()
            .split(" / ")
            .next()
            .unwrap()
            .to_string();
        let final_terms: Vec<String> = keys
            .iter()
            .filter_map(|k| k.strip_prefix(&format!("{last_model} / ")))
            .map(str::to_string)
            .collect();
        if !last.is_empty() {
            assert_eq!(final_terms, last, "MAXSTEPS({steps})");
        }
        last = final_terms;
    }
}

#[test]
fn a_case_without_a_positive_regression_weight_keeps_its_prediction_and_residual() {
    // Cases 2, 4 and 6 have a regression weight of 0, -1 and missing: they are left out of the
    // fit (5 cases, total df 4) with a warning, and like an unselected case they keep the
    // predicted value of the fitted equation and their residual; what needs the weight is empty
    let mut engine = data_engine(
        "DATA LIST FREE /y x.
BEGIN DATA
1 1  3 2  2 3  5 4  4 5  6 6  8 7  7 8
END DATA.
COMPUTE g = 1 + MOD($CASENUM, 3) / 2.
IF ($CASENUM = 2) g = 0.
IF ($CASENUM = 4) g = -1.
IF ($CASENUM = 6) g = $SYSMIS.
",
    );
    let tables = run(
        &mut engine,
        "REGRESSION /REGWGT=g /DEPENDENT=y /METHOD=ENTER x /SAVE PRED RESID SEPRED.",
    );
    let value = |row: &str, column: &str| match cell(&tables, "Coefficients", row, column) {
        Cell::Number(n) => *n,
        other => panic!("{row}: {other:?}"),
    };
    let b0 = value("1 / (Constant)", "Unstandardized Coefficients / B");
    let b1 = value("1 / x", "Unstandardized Coefficients / B");
    assert_eq!(
        cell(&tables, "ANOVA", "1 / Total", "df"),
        &Cell::Number(4.0)
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("3 cases were left out of the fit because the regression weight g")),
        "{:?}",
        engine.warnings()
    );
    let data = engine.dataset().unwrap();
    let saved = |name: &str| match data.variable(name).unwrap().values() {
        Values::Numeric(v) => (0..data.case_count()).map(|k| v.get(k)).collect::<Vec<_>>(),
        Values::String(_) => panic!("{name}"),
    };
    let (pre, res, sep) = (saved("PRE_1"), saved("RES_1"), saved("SEP_1"));
    let y = [1.0, 3.0, 2.0, 5.0, 4.0, 6.0, 8.0, 7.0];
    for k in 0..8 {
        let x = (k + 1) as f64;
        let p = pre[k].unwrap_or_else(|| panic!("no PRE_1 for case {}", k + 1));
        assert!(close(p, b0 + b1 * x), "case {}: {p}", k + 1);
        assert!(close(res[k].unwrap(), y[k] - p), "case {}", k + 1);
        assert_eq!(sep[k].is_none(), [1, 3, 5].contains(&k), "case {}", k + 1);
    }
}
