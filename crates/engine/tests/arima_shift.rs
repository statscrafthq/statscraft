//! A regressor moved far from 0 (by 1E6) beside the constant of an ARIMA model, in ARIMA and in
//! TSMODEL: the move changes only the constant (by 1E6 times the coefficient), so the other
//! estimates and standard errors must stay those of the regressor near 0. Before the change the
//! estimates stopped early and the standard error of the regressor was about 7E-06 (t about
//! 208000). The expected numbers are from R arima(method = "ML") with the regressor near 0, the
//! constant and its standard error moved by the delta method (lab/oracles/arima-1/shift.R);
//! R's moving-average sign is the opposite of ours.

use crate::common::{find, label, num, run_on};
use statscraft_engine::Table;

/// An ARMA(1,1) around 20 + 1.5 x (invented draws, 60 cases), and x moved up by 1E6.
const DATA: &str = "DATA LIST FREE / y x.
BEGIN DATA
28.254 4.18
29.903 5.08
29.202 5.3
24.515 1.76
33.276 7.08
21.681 0.34
30.502 7.18
34.766 9.59
26.484 3.89
29.494 6.36
28.727 6.08
28.262 6.22
21.671 2.61
27.482 5.06
23.608 2.53
24.079 3.55
26.344 5.25
22.841 3.28
27.754 5.51
27.966 4.51
23.263 2.46
31.26 8.09
23.43 4
27.008 5.68
26.357 5.74
33.47 10.47
27.524 5.14
25.675 4.36
24.68 3.98
30.237 7.52
25.829 3.34
33.303 8
29.849 5.41
24.63 3.7
19.412 1.41
27.033 5.7
28.449 6.38
25.179 3.99
26.681 5.39
20.32 1.34
18.39 -0.26
28.924 5.44
33.547 8.72
25.655 3.37
28.019 6.54
22.084 1.81
31.286 7.94
30.675 7.02
30.46 5.73
25.761 3.32
32.86 8.48
27.739 6.04
27.135 5.78
19.968 1.79
25.027 5.49
22.862 3.97
28.077 7.12
28.051 6.44
25.674 4.41
29.533 6.9
END DATA.
COMPUTE xm = x + 1E6.
";

/// The numbers after the row headers of the row with `name` in it.
fn row(table: &Table, name: &str) -> Vec<f64> {
    let cells = table
        .rows
        .iter()
        .find(|r| r.iter().any(|c| label(c) == name))
        .unwrap_or_else(|| panic!("no row {name}"));
    cells[table.row_headers..].iter().map(num).collect()
}

fn close(actual: f64, expected: f64, relative: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= relative * expected.abs(),
        "{what}: {actual} is not {expected}"
    );
}

/// R: ar1 0.5914945 (SE 0.1433416), ma1 -0.2211506 in our sign (SE 0.1645758), x 1.5159302
/// (SE 0.0419279); the constant with x + 1E6 is -1515910.76 (SE 41928.1).
fn check(ar: &[f64], ma: &[f64], x: &[f64], constant: &[f64]) {
    close(ar[0], 0.5914945, 1e-3, "AR1");
    close(ar[1], 0.1433416, 1e-2, "SE of AR1");
    close(ma[0], -0.2211506, 1e-3, "MA1");
    close(ma[1], 0.1645758, 1e-2, "SE of MA1");
    close(x[0], 1.5159302, 1e-4, "coefficient of xm");
    close(x[1], 0.0419279, 1e-3, "SE of xm");
    // the constant is 1E6 times the coefficient, so it is as accurate as that
    close(constant[0], -1515910.76, 1e-4, "constant");
    close(constant[1], 41928.1, 1e-3, "SE of the constant");
}

#[test]
fn arima_regressor_moved_by_a_million() {
    // criteria tighter than the defaults (PAREPS 0.001 stops MA1 at -0.22072), as R's are
    let tables = run_on(
        DATA,
        "TSET PRINT=BRIEF.\n\
         ARIMA y WITH xm /MODEL=(1,0,1) /MXITER=50 /SSQPCT=1E-9 /PAREPS=1E-7.\n",
    );
    let t = find(&tables, "Parameter Estimates");
    check(
        &row(t, "AR1"),
        &row(t, "MA1"),
        &row(t, "xm"),
        &row(t, "Constant"),
    );
}

#[test]
fn tsmodel_arima_predictor_moved_by_a_million() {
    let tables = run_on(
        DATA,
        "TSMODEL /MODELDETAILS PRINT=PARAMETERS /MODEL DEPENDENT=y INDEPENDENT=xm
  /ARIMA AR=[1] MA=[1].\n",
    );
    let t = find(&tables, "ARIMA Model Parameters");
    check(
        &row(t, "AR Lag 1"),
        &row(t, "MA Lag 1"),
        &row(t, "Numerator Lag 0 (xm)"),
        &row(t, "Constant"),
    );
}
