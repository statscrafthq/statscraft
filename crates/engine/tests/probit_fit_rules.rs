//! PROBIT on a dose far from 0, with as many dose groups as parameters, and with an estimated
//! natural response rate whose start makes the information singular. Invented data; the expected
//! numbers are from R (glm and the observed information of the likelihood, Fieller's limits as the
//! Algorithms chapter gives them): lab/oracles/probit-1, probit-2 and probit-3, output next to
//! each script.

use crate::common::{find, label, num, run_on};
use statscraft_engine::{Cell, Table};

const STRAINS: &str = "DATA LIST FREE / f dose n r.
BEGIN DATA
1 1.5 40 4
1 2.5 38 9
1 4 41 17
1 6 40 26
1 9 39 33
1 14 40 38
2 1.5 40 2
2 2.5 40 5
2 4 39 11
2 6 40 19
2 9 40 28
2 14 38 34
END DATA.
";

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} vs {expected}"
    );
}

/// The row whose first cells read `heads`.
fn row<'a>(t: &'a Table, heads: &[&str]) -> &'a [Cell] {
    t.rows
        .iter()
        .find(|r| heads.iter().zip(r.iter()).all(|(h, c)| label(c) == *h))
        .unwrap_or_else(|| panic!("no row {heads:?} in {}", t.title))
}

/// Estimate, lower and upper limit of level `f` at probability `rate`.
fn limits(t: &Table, f: &str, rate: f64) -> [f64; 3] {
    let r = t
        .rows
        .iter()
        .find(|r| label(&r[0]) == f && (num(&r[1]) - rate).abs() < 1e-9)
        .unwrap_or_else(|| panic!("no limits for {f} at {rate}"));
    [num(&r[2]), num(&r[3]), num(&r[4])]
}

#[test]
fn fiducial_limits_move_with_a_shifted_dose() {
    // R, for the dose as given: (probability, level, estimate, lower, upper); every one moves by
    // exactly the shift, and the relative median potency does not change
    let expected = [
        (0.01, "1", [-4.6797099862, -6.8128267605, -3.1023820459]),
        (0.50, "1", [5.2944719460, 4.4963995170, 6.1030633993]),
        (0.99, "1", [15.2686538782, 13.6445704375, 17.4695642015]),
        (0.01, "2", [-2.9106117571, -4.8851931016, -1.4398986531]),
        (0.50, "2", [7.0635701751, 6.2559976151, 7.9335823528]),
        (0.99, "2", [17.0377521073, 15.2909510055, 19.4133006851]),
    ];
    let potency = [-1.7690982291, -2.9513536385, -0.6387634132];
    for shift in [0.0, 1e6, 1e8] {
        let tables = run_on(
            STRAINS,
            &format!(
                "COMPUTE d = dose + {shift}.\nPROBIT r OF n BY f(1,2) WITH d /LOG=NONE /PRINT=CI RMP.\n"
            ),
        );
        let t = find(&tables, "Confidence Limits");
        for (rate, f, want) in expected {
            let got = limits(t, f, rate);
            for k in 0..3 {
                // the doses near 1E8 are stored to about 1.5E-8
                close(got[k] - shift, want[k], 1e-5);
            }
        }
        let rmp = &find(&tables, "Relative Median Potency Estimates").rows[0];
        for k in 0..3 {
            close(num(&rmp[2 + k]), potency[k], 1e-6);
        }
    }
}

#[test]
fn as_many_dose_groups_as_parameters_is_a_saturated_fit() {
    let data = "DATA LIST FREE / dose n r.\nBEGIN DATA\n2 40 10\n8 40 30\nEND DATA.\n";
    let tables = run_on(data, "PROBIT r OF n WITH dose /LOG=NONE /PRINT=CI.\n");
    let t = find(&tables, "Parameter Estimates");
    close(num(&row(t, &["dose"])[1]), 0.2248299167, 1e-7);
    close(num(&row(t, &["dose"])[2]), 0.0507823169, 1e-7);
    close(num(&row(t, &["Intercept"])[1]), -1.1241495837, 1e-7);
    close(num(&row(t, &["Intercept"])[2]), 0.2961092468, 1e-7);
    // the curve passes through both rates: chi-square 0 on 0 df, no significance
    let fit = row(
        find(&tables, "Chi-Square Tests"),
        &["Pearson Goodness-of-Fit Test"],
    );
    close(num(&fit[1]), 0.0, 1e-9);
    assert_eq!(num(&fit[2]), 0.0);
    assert_eq!(fit[3], Cell::Empty);
    // with its reason under the table
    let caption = find(&tables, "Chi-Square Tests").caption.clone().unwrap();
    assert!(
        caption.contains("(df 0), so the goodness-of-fit Sig. is empty"),
        "{caption}"
    );
    // a heterogeneity factor asked for in every case cannot be formed: a warning, not silence
    let (engine, _) = crate::common::engine_run_on(
        data,
        "PROBIT r OF n WITH dose /LOG=NONE /CRITERIA=P(1) /PRINT=CI.\n",
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("CRITERIA P(1)")),
        "{:?}",
        engine.warnings()
    );
    let t = find(&tables, "Confidence Limits");
    let median = t
        .rows
        .iter()
        .find(|r| (num(&r[0]) - 0.5).abs() < 1e-9)
        .unwrap();
    close(num(&median[1]), 5.0, 1e-7);
    close(num(&median[2]), 3.5188655488, 1e-6);
    close(num(&median[3]), 6.4811344512, 1e-6);
}

/// Each parameter's name, estimate and standard error.
type Estimates<'a> = &'a [(&'a str, f64, f64)];

#[test]
fn an_estimated_natural_rate_is_fitted_where_the_start_is_singular() {
    // a control batch at dose 0 (out of the fit under the log) and two levels of f
    let data = "DATA LIST FREE / f dose n r.
BEGIN DATA
1 0 50 6
1 1.5 40 8
1 2.5 38 12
1 4 41 19
1 6 40 27
1 9 39 34
1 14 40 38
2 1.5 40 6
2 2.5 40 8
2 4 39 14
2 6 40 21
2 9 40 29
2 14 38 34
END DATA.
";
    // (slope, intercepts, natural rate) and their standard errors
    let cases: [(&str, Estimates, (f64, f64)); 2] = [
        (
            "PROBIT r OF n BY f(1,2) WITH dose /NATRES.\n",
            &[
                ("dose", 3.4217711892, 0.5485138592),
                ("Intercept, f = 1", -2.3185843085, 0.5073610186),
                ("Intercept, f = 2", -2.7943053434, 0.5580274672),
            ],
            (0.1486449673, 0.0556820042),
        ),
        (
            "PROBIT r OF n WITH dose /NATRES.\n",
            &[
                ("dose", 3.4032388158, 0.5498553717),
                ("Intercept", -2.5614418795, 0.5309974693),
            ],
            (0.1559650183, 0.0562640855),
        ),
    ];
    for (syntax, params, (c, c_se)) in cases {
        let tables = run_on(data, syntax);
        let t = find(&tables, "Parameter Estimates");
        for (name, est, se) in params {
            close(num(&row(t, &[name])[1]), *est, 1e-6);
            close(num(&row(t, &[name])[2]), *se, 1e-6);
        }
        let natural = &find(&tables, "Natural Response Rate").rows[0];
        close(num(&natural[1]), c, 1e-6);
        close(num(&natural[2]), c_se, 1e-6);
    }
}
