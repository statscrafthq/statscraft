//! ARIMA start values outside the stationary or invertible region, and the end of the
//! Marquardt search. Invented series (60 cases: y with a regressor x, s with a period of 4);
//! the expected values are R's arima() maximum likelihood fits of the same series, with R's MA
//! signs turned to ours.

use crate::common::{find, num};
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

const DATA: &str = "DATA LIST FREE /y x s.
BEGIN DATA
28.254 4.18 109.921
29.903 5.08 101.611
29.202 5.3 92.562
24.515 1.76 102.72
33.276 7.08 113.001
21.681 0.34 101.834
30.502 7.18 91.289
34.766 9.59 100.736
26.484 3.89 109.475
29.494 6.36 99.28
28.727 6.08 88.849
28.262 6.22 97.982
21.671 2.61 109.066
27.482 5.06 98.399
23.608 2.53 90.901
24.079 3.55 101.048
26.344 5.25 112.756
22.841 3.28 103.005
27.754 5.51 92.431
27.966 4.51 103.408
23.263 2.46 113.835
31.26 8.09 104.828
23.43 4 96.296
27.008 5.68 106.389
26.357 5.74 115.823
33.47 10.47 105.406
27.524 5.14 96.184
25.675 4.36 107.542
24.68 3.98 117.005
30.237 7.52 106.342
25.829 3.34 97.526
33.303 8 108.297
29.849 5.41 117.543
24.63 3.7 108.131
19.412 1.41 98.219
27.033 5.7 106.088
28.449 6.38 116.649
25.179 3.99 106.706
26.681 5.39 96.767
20.32 1.34 106.681
18.39 -0.26 116.682
28.924 5.44 108.17
33.547 8.72 97.777
25.655 3.37 106.506
28.019 6.54 117.558
22.084 1.81 107.783
31.286 7.94 97.016
30.675 7.02 107.531
30.46 5.73 116.185
25.761 3.32 106.411
32.86 8.48 97.384
27.739 6.04 106.212
27.135 5.78 115.449
19.968 1.79 104.381
25.027 5.49 93.859
22.862 3.97 103.99
28.077 7.12 113.958
28.051 6.44 104.256
25.674 4.41 94.458
29.533 6.9 106.493
END DATA.
TSET NEWVAR=NONE.
";

fn run(syntax: &str) -> (Vec<Table>, Vec<String>) {
    let (commands, errors) = parse(&format!("{DATA}{syntax}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables = engine
            .execute(&command.command)
            .unwrap_or_else(|e| panic!("line {}: {e}", command.first_line));
    }
    (tables, engine.warnings().to_vec())
}

/// The estimate and its standard error in the row named `name`.
fn estimate(tables: &[Table], name: &str) -> (f64, f64) {
    let t = find(tables, "Parameter Estimates");
    let row = t
        .rows
        .iter()
        .find(|r| matches!(&r[0], Cell::Text(s) if s == name))
        .unwrap_or_else(|| panic!("no row {name}"));
    (num(&row[1]), num(&row[2]))
}

fn near(got: f64, want: f64, tolerance: f64, what: &str) {
    assert!(
        (got - want).abs() <= tolerance,
        "{what}: {got} is not {want}"
    );
}

#[test]
fn a_given_ma_value_that_is_not_invertible_is_replaced_with_a_warning() {
    let (tables, warnings) = run("ARIMA y /MODEL=(0,0,1) /MA=1.5.");
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("given MA values make a model that is not invertible")),
        "{warnings:?}"
    );
    // R: ma1 -0.005409528 (ours +), SE 0.1278058; intercept 27.034875
    let (ma, ma_se) = estimate(&tables, "MA1");
    near(ma, 0.005409528, 1e-4, "MA1");
    near(ma_se, 0.1278058, 3e-3, "MA1 SE");
    near(estimate(&tables, "Constant").0, 27.034875, 1e-3, "Constant");
}

#[test]
fn a_given_ar_value_that_is_not_stationary_is_replaced_with_a_warning() {
    let (tables, warnings) = run("ARIMA y /MODEL=(1,0,0) /AR=1.5.");
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("given AR values make a model that is not stationary")),
        "{warnings:?}"
    );
    // R: ar1 -0.00549021555, SE 0.1286533; intercept 27.03487074
    let (ar, ar_se) = estimate(&tables, "AR1");
    near(ar, -0.00549021555, 1e-4, "AR1");
    near(ar_se, 0.1286533, 3e-3, "AR1 SE");
    near(
        estimate(&tables, "Constant").0,
        27.03487074,
        1e-3,
        "Constant",
    );
}

#[test]
fn a_usable_given_value_is_kept() {
    let (tables, warnings) = run("ARIMA y /MODEL=(1,0,0) /AR=0.5 /MXITER=0.");
    assert!(
        !warnings.iter().any(|w| w.contains("given")),
        "{warnings:?}"
    );
    near(estimate(&tables, "AR1").0, 0.5, 0.0, "AR1");
}

#[test]
fn the_run_goes_on_after_a_replaced_value() {
    let (tables, _) = run("ARIMA y /MODEL=(1,0,0) /AR=1.5.\nDESCRIPTIVES y.");
    assert!(tables.iter().any(|t| t.title == "Descriptive Statistics"));
}

#[test]
fn with_no_iterations_an_unusable_given_value_is_replaced_too() {
    let (tables, warnings) = run("ARIMA y /MODEL=(1,0,0) /AR=1.5 /MXITER=0.");
    assert!(
        warnings.iter().any(|w| w.contains("given AR values")),
        "{warnings:?}"
    );
    let ar = estimate(&tables, "AR1").0;
    assert!(ar.abs() < 1.0, "{ar}");
}

// The seasonal model of s: the search must reach the maximum of the likelihood, in the units of
// s and in units ten million times smaller alike. R: ar1 0.9274529 (SE 0.0589983), sma1
// -0.9999920 (ours +), drift per case 0.1097544, so a constant of 4 times it per season, 0.4390176.
#[test]
fn the_seasonal_search_ends_at_the_maximum_in_any_unit() {
    let (tables, _) = run("ARIMA s /MODEL=(1,0,0)(0,1,1) 4.");
    let (ar, ar_se) = estimate(&tables, "AR1");
    near(ar, 0.9274529, 2e-3, "AR1");
    near(ar_se, 0.0589983, 3e-3, "AR1 SE");
    near(estimate(&tables, "SMA1").0, 0.999992, 2e-3, "SMA1");
    near(estimate(&tables, "Constant").0, 0.4390176, 5e-3, "Constant");
    let (small, _) = run("COMPUTE ys = s * 1E-7.\nARIMA ys /MODEL=(1,0,0)(0,1,1) 4.");
    let (ar_small, _) = estimate(&small, "AR1");
    near(ar_small, 0.9274529, 2e-3, "AR1 of s * 1E-7");
    near(
        estimate(&small, "Constant").0 * 1e7,
        0.4390176,
        5e-3,
        "Constant of s * 1E-7",
    );
}
