//! GENLINMIXED on invented data, drawn once in R with a fixed seed: 12 clinics of 8 patients
//! with a dose, an arm and a cured flag from a logistic model with a clinic effect, and 10
//! people seen at 6 visits with a count of events (Poisson, a random intercept and slope in
//! time) and a score. The expected numbers come from a separate R program written for this
//! check from the algorithms' description (restricted pseudo likelihood with the predicted
//! random effects in the expansion, scale 1, iterated until the covariance parameters change
//! by less than 1e-13 relative): the estimates, their standard errors from (X'V^-1 X)^-1,
//! the covariance parameters with standard errors from 2 H^-1 (H by numerical derivatives; for
//! the linear UN structure in closed form, as finite differences were good to 1e-5 only) and
//! the -2 restricted log pseudo likelihood. That program finds each inner maximum with a
//! derivative-free optimizer polished by numerical Newton steps, independently of the analytic
//! derivatives used here. MASS::glmmPQL was not used: it maximizes the full likelihood of the
//! working model and estimates the scale.
//!
//! The later tests (repeated measures, the negative binomial, robust covariance, EMMEANS and
//! SAVE) come from a second such R program on the same data: R side V = W^-1/2 R W^-1/2 with R
//! block diagonal over persons, the negative binomial k from MASS::glm.nb on the model without
//! random effects, the sandwich over clinics, the means and contrasts by the delta method with
//! the step-down adjustments written out, and the saved predictions with the prediction error
//! variance from the mixed model equations.
//!
//! An outside check, with lme4 (lab/oracles/genlinmixed/glmm.R): the normal target with a random
//! intercept is the linear mixed model, so its estimates, standard errors, variances and -2 REML
//! must equal lmer's. The pseudo likelihood fits of the binary and the Poisson target have no
//! package to equal (glmer's Laplace fit is another approximation of the same model), so they are
//! held to glmer's numbers within 15 percent, which finds a wrong sign or scale, not a small error.

use crate::common::engine_run as run_engine;
use crate::common::table;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

const BINARY: &str = "DATA LIST FREE /clinic arm dose cured.
BEGIN DATA
1 1 3 0 1 2 2.6 1 1 1 3.2 1 1 2 2.2 1 1 1 1.6 1 1 2 1.3 1 1 1 3.3 1 1 2 1.7 1
2 1 2.3 0 2 2 4.6 1 2 1 4.7 0 2 2 3 1 2 1 4.7 0 2 2 4.3 1 2 1 1.1 1 2 2 3.6 1
3 1 1.8 0 3 2 3.4 0 3 1 4.2 1 3 2 2.9 1 3 1 3.1 0 3 2 2.4 1 3 1 2 0 3 2 1.7 0
4 1 2.4 0 4 2 2.4 0 4 1 2.3 0 4 2 4.2 0 4 1 4.6 0 4 2 1 0 4 1 3.6 0 4 2 2.6 0
5 1 1.9 1 5 2 4.2 1 5 1 2.8 0 5 2 1.7 0 5 1 2 1 5 2 3.7 1 5 1 2.4 0 5 2 1 1
6 1 1.3 0 6 2 2.9 1 6 1 2 1 6 2 2.1 1 6 1 3.7 0 6 2 2.6 0 6 1 2.8 0 6 2 1.6 1
7 1 3.5 1 7 2 2.4 1 7 1 4.4 1 7 2 4.5 1 7 1 3.1 1 7 2 1.1 0 7 1 2.4 0 7 2 4.3 1
8 1 3.7 0 8 2 2.6 0 8 1 2.3 1 8 2 1.4 0 8 1 3.3 0 8 2 3.1 0 8 1 3.6 1 8 2 2.5 1
9 1 2.5 1 9 2 1.6 1 9 1 4.9 1 9 2 4.6 1 9 1 3.7 1 9 2 4.1 1 9 1 1.6 1 9 2 1.5 0
10 1 4.7 1 10 2 1.6 1 10 1 1.6 1 10 2 2.7 1 10 1 3.7 0 10 2 3.7 1 10 1 4.5 1 10 2 4.3 1
11 1 2.8 1 11 2 2.8 1 11 1 5 1 11 2 4.2 1 11 1 1.2 1 11 2 4.2 0 11 1 3.5 0 11 2 4.6 1
12 1 1.8 0 12 2 3.4 1 12 1 2.5 0 12 2 1.4 1 12 1 4.7 1 12 2 5 1 12 1 3.7 1 12 2 3.3 1
END DATA.
";

const COUNTS: &str = "DATA LIST FREE /person treat time visits score.
BEGIN DATA
1 1 0 0 8.76 1 1 0.2 3 7.78 1 1 0.4 0 10.83 1 1 0.6 3 10.79 1 1 0.8 5 10.64 1 1 1 4 9.04
2 1 0 1 11.29 2 1 0.2 3 12.63 2 1 0.4 3 10.89 2 1 0.6 0 10.66 2 1 0.8 5 11.44 2 1 1 2 11.81
3 1 0 13 11.18 3 1 0.2 7 13.19 3 1 0.4 5 13.77 3 1 0.6 7 15.06 3 1 0.8 4 14.32 3 1 1 4 14.05
4 1 0 2 10.34 4 1 0.2 4 11 4 1 0.4 2 12.75 4 1 0.6 3 11.09 4 1 0.8 8 12.61 4 1 1 1 12.75
5 1 0 2 10.07 5 1 0.2 2 10.31 5 1 0.4 2 10.32 5 1 0.6 0 12.27 5 1 0.8 4 10.95 5 1 1 2 10.04
6 2 0 0 9.31 6 2 0.2 1 10.08 6 2 0.4 0 11.27 6 2 0.6 3 11.82 6 2 0.8 4 9.68 6 2 1 1 12.28
7 2 0 1 9.91 7 2 0.2 6 9.32 7 2 0.4 2 11.39 7 2 0.6 0 12.17 7 2 0.8 2 12.45 7 2 1 3 10.45
8 2 0 0 9.84 8 2 0.2 0 10.31 8 2 0.4 1 10.33 8 2 0.6 1 8.41 8 2 0.8 1 10.12 8 2 1 5 11.14
9 2 0 0 10.67 9 2 0.2 2 8.43 9 2 0.4 1 8.75 9 2 0.6 0 9.12 9 2 0.8 2 10.92 9 2 1 0 10.96
10 2 0 5 12.62 10 2 0.2 5 13.84 10 2 0.4 7 15.59 10 2 0.6 9 15.32 10 2 0.8 12 14.56 10 2 1 17 16.1
END DATA.
";

fn run(source: &str) -> Vec<Table> {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error}", command.first_line),
        }
    }
    tables
}

fn run_err(source: &str) -> String {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in &commands {
        if let Err(error) = engine.execute(&command.command) {
            return error.to_string();
        }
    }
    panic!("no error");
}

/// The numbers of the row whose first cell starts with `first`, by column title.
fn value(tables: &[Table], title: &str, first: &str, column: &str) -> f64 {
    let t = table(tables, title);
    let c = t
        .column_titles()
        .iter()
        .position(|h| h == column)
        .unwrap_or_else(|| panic!("no column {column} in {title}"));
    let row = t
        .rows
        .iter()
        .find(|r| matches!(&r[0], Cell::Text(s) if s.starts_with(first)))
        .unwrap_or_else(|| panic!("no row {first} in {title}"));
    match row[c] {
        Cell::Number(n) => n,
        ref other => panic!("{title} {first} {column}: {other:?}"),
    }
}

/// The numbers of the `index`-th row of a table, by column title (the last part of a grouped
/// one).
fn nth(tables: &[Table], title: &str, index: usize, column: &str) -> f64 {
    let t = table(tables, title);
    let c = t
        .column_titles()
        .iter()
        .position(|h| h == column || h.ends_with(&format!("/ {column}")))
        .unwrap_or_else(|| panic!("no column {column} in {title}"));
    match t.rows[index][c] {
        Cell::Number(n) => n,
        ref other => panic!("{title} row {index} {column}: {other:?}"),
    }
}

fn close(got: f64, want: f64, what: &str) {
    close_to(got, want, 1e-6, what);
}

fn close_to(got: f64, want: f64, relative: f64, what: &str) {
    let tolerance = relative * want.abs().max(1.0);
    assert!((got - want).abs() < tolerance, "{what}: {got} vs {want}");
}

#[test]
fn binary_logit_with_a_random_intercept() {
    // cured has the values 0 and 1: the last (1) is the reference, so 0 is the event
    let tables = run(&format!(
        "{BINARY}GENLINMIXED /DATA_STRUCTURE SUBJECTS=clinic /FIELDS TARGET=cured\n\
         /FIXED EFFECTS=dose arm /RANDOM USE_INTERCEPT=TRUE SUBJECTS=clinic\n\
         /BUILD_OPTIONS PCONVERGE=1E-10."
    ));
    let summary = table(&tables, "Model Summary");
    assert_eq!(summary.rows[1][1], Cell::Text("Binomial".into()));
    assert_eq!(summary.rows[2][1], Cell::Text("Logit".into()));
    let fixed = "Estimates of Fixed Effects";
    let want = [
        (
            "Intercept",
            -0.134767981299,
            0.742376279773,
            0.8563419948855,
        ),
        ("dose", -0.297405937204, 0.218027116166, 0.1758352991013),
        ("[arm=1", 0.959357952205, 0.465279805046, 0.0420077429735),
    ];
    for (name, b, se, p) in want {
        close(value(&tables, fixed, name, "Estimate"), b, name);
        close(value(&tables, fixed, name, "Std. Error"), se, name);
        close(value(&tables, fixed, name, "Sig."), p, name);
        close(value(&tables, fixed, name, "df"), 93.0, name);
    }
    let cov = "Estimates of Covariance Parameters";
    close(
        nth(&tables, cov, 0, "Estimate"),
        0.925627384018,
        "intercept variance",
    );
    close(
        nth(&tables, cov, 0, "Std. Error"),
        0.696155736754,
        "its standard error",
    );
    assert_eq!(table(&tables, cov).rows.len(), 1, "no residual parameter");
    close(
        value(
            &tables,
            "Information Criteria",
            "-2 Restricted Log Pseudo",
            "Value",
        ),
        429.64223572583,
        "-2 REPL",
    );
}

#[test]
fn poisson_log_with_a_random_intercept_and_slope() {
    let tables = run(&format!(
        "{COUNTS}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person /FIELDS TARGET=visits\n\
         /TARGET_OPTIONS DISTRIBUTION=POISSON /FIXED EFFECTS=treat time\n\
         /RANDOM EFFECTS=time USE_INTERCEPT=TRUE SUBJECTS=person COVARIANCE_TYPE=UNSTRUCTURED\n\
         /BUILD_OPTIONS PCONVERGE=1E-10."
    ));
    let fixed = "Estimates of Fixed Effects";
    let want = [
        ("Intercept", 0.434563808860, 0.425800451061, 0.3117652846134),
        ("[treat=1", 0.232647396572, 0.463077072483, 0.6173254797116),
        ("time", 0.699985812598, 0.392280947601, 0.0796812361962),
    ];
    for (name, b, se, p) in want {
        close(value(&tables, fixed, name, "Estimate"), b, name);
        close(value(&tables, fixed, name, "Std. Error"), se, name);
        close(value(&tables, fixed, name, "Sig."), p, name);
        close(value(&tables, fixed, name, "df"), 57.0, name);
    }
    let cov = "Estimates of Covariance Parameters";
    let want = [
        (0.952216717378, 0.608235274330),
        (-0.679107285999, 0.581909819147),
        (0.925652192829, 0.683522526137),
    ];
    for (i, (est, se)) in want.into_iter().enumerate() {
        close(nth(&tables, cov, i, "Estimate"), est, "UN parameter");
        close(nth(&tables, cov, i, "Std. Error"), se, "its standard error");
    }
    close(
        value(
            &tables,
            "Information Criteria",
            "-2 Restricted Log Pseudo",
            "Value",
        ),
        149.97668549921,
        "-2 REPL",
    );
}

#[test]
fn normal_identity_is_mixed_itself() {
    let glmm = run(&format!(
        "{COUNTS}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person /FIELDS TARGET=score\n\
         /FIXED EFFECTS=treat time /RANDOM EFFECTS=time USE_INTERCEPT=TRUE SUBJECTS=person\n\
         COVARIANCE_TYPE=UNSTRUCTURED /BUILD_OPTIONS DF_METHOD=SATTERTHWAITE."
    ));
    let mixed = run(&format!(
        "{COUNTS}MIXED score BY treat WITH time /FIXED=treat time\n\
         /RANDOM=INTERCEPT time | SUBJECT(person) COVTYPE(UN) /CRITERIA=SCORING(0)\n\
         /PRINT=SOLUTION TESTCOV."
    ));
    for title in [
        "Estimates of Fixed Effects",
        "Estimates of Covariance Parameters",
        "Type III Tests of Fixed Effects",
    ] {
        let (a, b) = (table(&glmm, title), table(&mixed, title));
        assert_eq!(a.rows.len(), b.rows.len(), "{title}");
        for (ra, rb) in a.rows.iter().zip(&b.rows) {
            for (ca, cb) in ra.iter().zip(rb) {
                match (ca, cb) {
                    (Cell::Number(x), Cell::Number(y)) => {
                        assert!(
                            (x - y).abs() <= 1e-9 * y.abs().max(1.0),
                            "{title}: {x} vs {y}"
                        )
                    }
                    _ => assert_eq!(ca, cb, "{title}"),
                }
            }
        }
    }
    let m2 = |t: &[Table], label: &str| value(t, "Information Criteria", label, "Value");
    close(
        m2(&glmm, "-2 Restricted Log Pseudo"),
        m2(&mixed, "-2 Restricted Log Likelihood"),
        "-2 REPL",
    );
    // the maximum has the random intercept and slope correlated 1 (G singular), as lme4::lmer
    // finds it (lab/oracles/mixed-boundary); G is never allowed past positive semidefinite
    close(
        m2(&mixed, "-2 Restricted Log Likelihood"),
        189.811109473977,
        "-2 REML",
    );
    let cov = "Estimates of Covariance Parameters";
    for (i, want) in [
        0.919957440882883,
        1.909821966375816,
        0.819716883819833,
        0.351831626952328,
    ]
    .into_iter()
    .enumerate()
    {
        close(
            nth(&mixed, cov, i, "Estimate"),
            want,
            "covariance parameter",
        );
    }
    let fixed = "Estimates of Fixed Effects";
    for (i, (est, se)) in [
        (10.368325251358119, 0.690473673764696),
        (0.403444735379051, 0.974850656503120),
        (1.519571428571418, 0.408173558979426),
    ]
    .into_iter()
    .enumerate()
    {
        // the redundant [treat=2] row sits between treat=1 and time
        let row = if i == 2 { 3 } else { i };
        close(nth(&mixed, fixed, row, "Estimate"), est, "fixed effect");
        close(
            nth(&mixed, fixed, row, "Std. Error"),
            se,
            "its standard error",
        );
    }
}

#[test]
fn errors_for_what_is_not_supported_or_wrong() {
    let cases = [
        (
            format!(
                "{COUNTS}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person REPEATED_MEASURES=person /FIELDS TARGET=score."
            ),
            "cannot also be a subject",
        ),
        (
            format!(
                "{BINARY}GENLINMIXED /DATA_STRUCTURE SUBJECTS=clinic /FIELDS TARGET=cured /FIXED EFFECTS=dose\n\
                 /RANDOM USE_INTERCEPT=TRUE SUBJECTS=clinic /EMMEANS TABLES=arm."
            ),
            "on FIXED",
        ),
        (
            format!(
                "{BINARY}GENLINMIXED /DATA_STRUCTURE SUBJECTS=clinic /FIELDS TARGET=cured /RANDOM USE_INTERCEPT=TRUE SUBJECTS=arm."
            ),
            "SUBJECTS field of DATA_STRUCTURE",
        ),
        (
            format!(
                "{BINARY}GENLINMIXED /FIELDS TARGET=cured /FIXED EFFECTS=cured /RANDOM USE_INTERCEPT=TRUE."
            ),
            "on FIELDS",
        ),
        (
            format!(
                "{BINARY}GENLINMIXED /FIELDS TARGET=dose /TARGET_OPTIONS DISTRIBUTION=POISSON LINK=LOGIT /RANDOM USE_INTERCEPT=TRUE."
            ),
            "cannot be used",
        ),
        (
            format!(
                "{ORDINAL}GENLINMIXED /DATA_STRUCTURE SUBJECTS=school REPEATED_MEASURES=x /FIELDS TARGET=grade\n\
                 /RANDOM USE_INTERCEPT=TRUE SUBJECTS=school."
            ),
            "REPEATED_MEASURES cannot be used",
        ),
        (
            format!(
                "{ORDINAL}GENLINMIXED /DATA_STRUCTURE SUBJECTS=school /FIELDS TARGET=grade\n\
                 /TARGET_OPTIONS LINK=LOG /RANDOM USE_INTERCEPT=TRUE SUBJECTS=school."
            ),
            "cannot be used with an ordinal",
        ),
        (
            format!(
                "{NOMINAL}GENLINMIXED /DATA_STRUCTURE SUBJECTS=store /FIELDS TARGET=choice\n\
                 /TARGET_OPTIONS LINK=PROBIT /RANDOM USE_INTERCEPT=TRUE SUBJECTS=store."
            ),
            "logit link only",
        ),
        (
            format!(
                "{NOMINAL}GENLINMIXED /DATA_STRUCTURE SUBJECTS=store /FIELDS TARGET=choice\n\
                 /RANDOM USE_INTERCEPT=TRUE SUBJECTS=store /SAVE PEARSON_RESIDUALS."
            ),
            "not available with the multinomial distribution",
        ),
        (
            format!(
                "{COUNTS}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person REPEATED_MEASURES=time GROUPING=score\n\
                 /FIELDS TARGET=score."
            ),
            "GROUPING field only when it is categorical",
        ),
        (
            format!(
                "{BINARY}GENLINMIXED /DATA_STRUCTURE SUBJECTS=clinic /FIELDS TARGET=cured ANALYSIS_WEIGHT=dose\n\
                 /RANDOM USE_INTERCEPT=TRUE SUBJECTS=clinic GROUPING=dose."
            ),
            "on FIELDS",
        ),
    ];
    for (source, part) in cases {
        let message = run_err(&source);
        assert!(message.contains(part), "{message}");
    }
}

/// The value of a saved numeric field at a case.
fn saved(engine: &Engine, name: &str, case: usize) -> f64 {
    match engine.dataset().unwrap().variable(name).unwrap().values() {
        statscraft_data::Values::Numeric(v) => v.get(case).expect("a value"),
        _ => panic!("{name} is a string"),
    }
}

fn estimates(tables: &[Table], want: &[(&str, f64, f64)]) {
    let fixed = "Estimates of Fixed Effects";
    for &(name, b, se) in want {
        close(value(tables, fixed, name, "Estimate"), b, name);
        close(value(tables, fixed, name, "Std. Error"), se, name);
    }
}

#[test]
fn extreme_regression_weights_preserve_repeated_and_replicated_estimates() {
    let cov = "Estimates of Covariance Parameters";
    let corb = "Correlation Matrix for Estimates of Fixed Effects";
    for w in ["1", "1E200", "1E-200", "1E-160"] {
        let data = format!(
            "DATA LIST FREE /id wave raw.
             BEGIN DATA
             1 1 1  1 2 2  2 1 -1  2 2 -2  3 1 -2  3 2 1  4 1 2  4 2 -1
             END DATA.
             COMPUTE w={w}.
             COMPUTE y=raw/SQRT(w).
             VARIABLE LEVEL y w (SCALE)."
        );
        // Scaled pair sums and differences have REML variances 10/3 and 10/4.
        let (engine, tables) = run_engine(&format!(
            "{data}
             GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=wave COVARIANCE_TYPE=AR1
             /FIELDS TARGET=y ANALYSIS_WEIGHT=w /FIXED USE_INTERCEPT=TRUE
             /SAVE PEARSON_RESIDUALS(err)."
        ));
        close(nth(&tables, cov, 0, "Estimate"), 35.0 / 12.0, "variance");
        close(nth(&tables, cov, 1, "Estimate"), 1.0 / 7.0, "correlation");
        for i in 0..8 {
            let expected = saved(&engine, "raw", i) * (12.0_f64 / 35.0).sqrt();
            close(saved(&engine, "err", i), expected, "Pearson");
        }

        let tables = run(&format!(
            "{data}
             COMPUTE copies=2.
             WEIGHT BY copies.
             MIXED y /REGWGT=w /PRINT=CORB TESTCOV."
        ));
        let v = 40.0 / 15.0;
        close(nth(&tables, cov, 0, "Estimate"), v, "variance");
        close(
            nth(&tables, cov, 0, "Std. Error"),
            v * (2.0_f64 / 15.0).sqrt(),
            "SE",
        );
        close(nth(&tables, corb, 0, "Intercept"), 1.0, "CORB");
    }
}

#[test]
fn extreme_analysis_weights_preserve_long_spatial_pearson_residuals() {
    // At unit spacing the power correlation is AR1. Profile REML over rho
    // using the tridiagonal precision to get the intercept and variance.
    for w in ["1E200", "1E-200"] {
        let (engine, _) = run_engine(&format!(
            "INPUT PROGRAM.
             LOOP wave=1 TO 2001.
             COMPUTE id=1.
             COMPUTE raw=MOD(wave*19,151)-75.
             COMPUTE w={w}.
             COMPUTE y=raw/SQRT(w).
             END CASE.
             END LOOP.
             END FILE.
             END INPUT PROGRAM.
             VARIABLE LEVEL y w (SCALE).
             GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=wave
             COVARIANCE_TYPE=SP_POWER SPCOORDS=wave
             /FIELDS TARGET=y ANALYSIS_WEIGHT=w /FIXED USE_INTERCEPT=TRUE
             /SAVE PEARSON_RESIDUALS(err)."
        ));
        for i in 0..2001 {
            let expected =
                (saved(&engine, "raw", i) + 0.12674004026566668) / 1899.9522585352042_f64.sqrt();
            close(saved(&engine, "err", i), expected, "Pearson");
        }
    }
}

#[test]
fn poisson_with_ar1_repeated_measures_and_no_random_effects() {
    let tables = run(&format!(
        "{COUNTS}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person REPEATED_MEASURES=time COVARIANCE_TYPE=AR1\n\
         /FIELDS TARGET=visits /TARGET_OPTIONS DISTRIBUTION=POISSON /FIXED EFFECTS=treat time\n\
         /BUILD_OPTIONS PCONVERGE=1E-10."
    ));
    estimates(
        &tables,
        &[
            ("Intercept", 0.90720647677829, 0.5076789297060),
            ("[treat=1", -0.02792589474591, 0.5740688756182),
            ("time", 0.48228156469611, 0.4922861607244),
        ],
    );
    let cov = "Estimates of Covariance Parameters";
    close(
        nth(&tables, cov, 0, "Estimate"),
        4.6968162680458,
        "AR1 variance",
    );
    close(nth(&tables, cov, 1, "Estimate"), 0.7307402480839, "AR1 rho");
    close(
        nth(&tables, cov, 0, "Std. Error"),
        1.6174008760196,
        "its error",
    );
    close(
        nth(&tables, cov, 1, "Std. Error"),
        0.1037775854393,
        "its error",
    );
    close(
        value(
            &tables,
            "Information Criteria",
            "-2 Restricted Log Pseudo",
            "Value",
        ),
        153.35645362254,
        "-2 REPL",
    );
}

/// A Poisson target with AR1 repeated measures on a subject of 2057 cases: the working model's
/// residual block for that subject is the AR1 structure scaled by the weights, taken from its
/// structure. The numbers are the fixed point of the linearization in R with the restricted
/// likelihood evaluated by a Kalman filter.
#[test]
fn poisson_with_ar1_repeated_measures_on_a_subject_over_2000_cases() {
    let tables = run(&format!(
        "{}COMPUTE n = TRUNC(y).\n\
         GENLINMIXED /DATA_STRUCTURE SUBJECTS=s REPEATED_MEASURES=t COVARIANCE_TYPE=AR1\n\
         /FIELDS TARGET=n /TARGET_OPTIONS DISTRIBUTION=POISSON /FIXED EFFECTS=x\n\
         /BUILD_OPTIONS PCONVERGE=1E-10.",
        crate::mixed::LONG_SERIES
    ));
    estimates(
        &tables,
        &[
            ("Intercept", 1.48955553444, 0.00718683243573),
            ("x", 0.0658716589248, 0.00106242383103),
        ],
    );
    let cov = "Estimates of Covariance Parameters";
    close(
        nth(&tables, cov, 0, "Estimate"),
        0.145298917261,
        "AR1 variance",
    );
    close(nth(&tables, cov, 1, "Estimate"), 0.154363717829, "AR1 rho");
    close(
        nth(&tables, cov, 0, "Std. Error"),
        0.00455992608947,
        "its error",
    );
    close(
        nth(&tables, cov, 1, "Std. Error"),
        0.0214620892668,
        "its error",
    );
    close(
        value(
            &tables,
            "Information Criteria",
            "-2 Restricted Log Pseudo",
            "Value",
        ),
        -1972.86899887,
        "-2 REPL",
    );
}

#[test]
fn long_unstructured_subject_names_the_available_covariance_types() {
    let error = run_err(&format!(
        "{}GENLINMIXED /DATA_STRUCTURE SUBJECTS=s REPEATED_MEASURES=t COVARIANCE_TYPE=UNSTRUCTURED
         /FIELDS TARGET=y /FIXED EFFECTS=x.",
        crate::mixed::LONG_SERIES
    ));
    assert!(
        error.contains("IDENTITY, DIAGONAL, VARIANCE_COMPONENTS, AR1, ARMA11, COMPOUND_SYMMETRY, UN_AR1, UN_CS, SP_EXPONENTIAL or SP_POWER. Both spatial types require all but at most 32 distinct positions per subject to lie exactly on a straight line in SPCOORDS"),
        "{error}"
    );
}

#[test]
fn long_spatial_lines_match_distance_along_each_subject() {
    let mut data = String::from("DATA LIST FREE /id wave origin u v pos y.\nBEGIN DATA.\n");
    for i in 1..=2001 {
        let t = 4 * i + i % 3;
        let x = f64::from(i);
        let y = (x / 3.0).sin() + (2.0 * x).cos();
        data.push_str(&format!("1 {i} 7 {} {} {} {y}\n", 3 * t, -4 * t, 5 * t));
        data.push_str(&format!("2 {i} {} 9 2 {} {}\n", 5 * t, 5 * t, y + 0.1));
    }
    data.push_str("END DATA.\nCOMPUTE one=1.\nCOMPUTE z=MOD(wave+id,7)-3.\nCOMPUTE y=y+0.4*z.\nCOMPUTE w=1+MOD(wave,5)/8.\n");
    let mut bent = data.clone();
    for i in 0..33 {
        let wave = 1500 + 3 * i;
        let u = f64::from(12 * wave);
        let shifted = if wave % 2 == 0 {
            u.next_up()
        } else {
            u.next_down()
        };
        bent.push_str(&format!("IF id=1 AND wave={wave} u={shifted}.\n"));
    }
    for shape in ["SP_EXPONENTIAL", "SP_POWER"] {
        for fit in [
            format!(
                "MIXED y BY wave WITH z /REGWGT=w /RANDOM=z | SUBJECT(one)
                /REPEATED=wave | SUBJECT(one*id) COVTYPE({shape}) SPCOORDS(pos)
                /CRITERIA PCONVERGE(1E-8,RELATIVE) /PRINT SOLUTION TESTCOV /SAVE=PRED(pred)."
            ),
            format!(
                "GENLINMIXED /DATA_STRUCTURE SUBJECTS=one*id REPEATED_MEASURES=wave
                COVARIANCE_TYPE={shape} SPCOORDS=pos /FIELDS TARGET=y ANALYSIS_WEIGHT=w
                /RANDOM EFFECTS=z SUBJECTS=one /BUILD_OPTIONS PCONVERGE=1E-8(RELATIVE)
                /SAVE PREDICTED_VALUES(pred)."
            ),
        ] {
            let line = fit.replace("pos", "origin u v");
            assert!(crate::common::fails_on(&bent, &line).contains(
                "Both spatial types require all but at most 32 distinct positions per subject to lie exactly on a straight line in SPCOORDS"
            ));
            for order in ["", "COMPUTE k=MOD(31*wave,2001).\nSORT CASES BY k (D).\n"] {
                let results = |cmd: &str| {
                    let (engine, tables) = run_engine(&format!("{data}{order}{cmd}"));
                    assert!(engine.warnings().is_empty(), "{:?}", engine.warnings());
                    let mut values = vec![nth(&tables, "Information Criteria", 0, "Value")];
                    for (title, rows) in [
                        ("Estimates of Covariance Parameters", 3),
                        ("Estimates of Fixed Effects", 1),
                    ] {
                        for row in 0..rows {
                            values.push(nth(&tables, title, row, "Estimate"));
                            values.push(nth(&tables, title, row, "Std. Error"));
                        }
                    }
                    values.extend((0..4002).map(|i| saved(&engine, "pred", i)));
                    values
                };
                let expected = results(&fit);
                for (got, want) in results(&line).into_iter().zip(expected) {
                    close_to(got, want, 1e-10, &line);
                }
            }
        }
    }
}

// A dense Cholesky fit used all pairwise distances and profiled the fixed
// effects and variance out of the restricted likelihood.
#[test]
fn long_spatial_single_extra_site() {
    check_extra_sites(
        &extra_site_data(&[(3002.0, -3998.5)]),
        5575.4317573538,
        (1.25497357268, 0.04255257),
        [
            (2.00088451624, 0.02923144074),
            (0.29925457563, 0.00760332682),
        ],
        [
            ("SP_EXPONENTIAL", 3.73621455098, 0.23002473, 7.20987026931),
            ("SP_POWER", 0.76517510016, 0.01260874, 0.87049022342),
        ],
    );
}

#[test]
fn long_spatial_four_extra_sites() {
    // All four stations are near station 1000 and some are closer to one another.
    let data = extra_site_data(&[
        (3002.0, -3998.5),
        (3004.0, -3997.0),
        (3001.0, -3997.0),
        (2999.0, -4001.0),
    ]);
    let deviance = 5583.86419078311;
    check_extra_sites(
        &data,
        deviance,
        (1.25626125617, 0.04246099),
        [
            (2.00008312859, 0.02904831121),
            (0.29878324604, 0.00759861668),
        ],
        [
            ("SP_EXPONENTIAL", 3.66299895488, 0.22752134, 7.20125958183),
            ("SP_POWER", 0.76109252057, 0.01290583, 0.87034586910),
        ],
    );

    // A repeat at the first station adds one independent random contrast of 2.
    let paired = data.replace("END DATA.", "1 2001 3002 -3998.5 -5 5.5 1\nEND DATA.");
    for order in ["", "SORT CASES BY wave (D).\n"] {
        let (engine, tables) = run_engine(&format!(
            "{paired}{order}COMPUTE z = wave = 2001.
             MIXED y BY wave WITH x z /REGWGT=w /FIXED=x /RANDOM=z | SUBJECT(id)
             /REPEATED=wave | SUBJECT(id) COVTYPE(SP_EXPONENTIAL) SPCOORDS(u v)
             /CRITERIA PCONVERGE(1E-8,RELATIVE) /SAVE=PRED(pred)."
        ));
        assert!(engine.warnings().is_empty(), "{:?}", engine.warnings());
        close_to(
            nth(&tables, "Information Criteria", 0, "Value"),
            deviance + (8.0 * std::f64::consts::PI).ln() + 1.0,
            1e-10,
            "repeated station",
        );
        let i = if order.is_empty() { 2001 } else { 0 };
        close(
            saved(&engine, "pred", i),
            2.50616689837,
            "repeat prediction",
        );
    }
}

#[test]
fn long_spatial_32_extra_sites() {
    // At eight adjacent stations, sample four more points at right angles to the line.
    let mut sites = Vec::new();
    for station in 997..=1004 {
        let t = f64::from(station);
        for step in 1..=4 {
            let d = f64::from(step) / 2.0;
            sites.push((3.0 * t + 4.0 * d, -4.0 * t + 3.0 * d));
        }
    }
    check_extra_sites(
        &extra_site_data(&sites),
        5587.64300761279,
        (1.25876068257, 0.04254353),
        [
            (1.99844116848, 0.02904228882),
            (0.2991755224, 0.00757860933),
        ],
        [
            ("SP_EXPONENTIAL", 3.59966055877, 0.22522919, 7.14137650175),
            ("SP_POWER", 0.75744528767, 0.01316597, 0.86933300127),
        ],
    );
}

fn extra_site_data(sites: &[(f64, f64)]) -> String {
    let mut data = String::from("DATA LIST FREE /id wave u v x y w.\nBEGIN DATA.\n");
    for i in 0..=2000 {
        let t = f64::from(i);
        let (u, v) = match sites.get(i as usize) {
            Some(&site) => site,
            None => (3.0 * t, -4.0 * t),
        };
        let x = i % 11 - 5;
        let y = if i == 0 {
            3.5
        } else {
            2.0 + 0.3 * f64::from(x) + (t / 3.0).sin() + (2.0 * t).cos()
        };
        let w = 1.0 + f64::from(i % 5) / 8.0;
        data.push_str(&format!("1 {i} {u} {v} {x} {y} {w}\n"));
    }
    data.push_str("END DATA.\n");
    data
}

fn check_extra_sites(
    data: &str,
    deviance: f64,
    (variance, variance_se): (f64, f64),
    fixed: [(f64, f64); 2],
    kernels: [(&str, f64, f64, f64); 2],
) {
    for (shape, rate, se, start) in kernels {
        for fit in [
            format!(
                "MIXED y BY wave WITH x /REGWGT=w /FIXED=x
                 /REPEATED=wave | SUBJECT(id) COVTYPE({shape}) SPCOORDS(u v)
                 /CRITERIA PCONVERGE(1E-8,RELATIVE) /PRINT SOLUTION TESTCOV HISTORY /SAVE=PRED(pred)."
            ),
            format!(
                "GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=wave
                 COVARIANCE_TYPE={shape} SPCOORDS=u v /FIELDS TARGET=y ANALYSIS_WEIGHT=w
                 /FIXED EFFECTS=x /BUILD_OPTIONS PCONVERGE=1E-8(RELATIVE) /SAVE PREDICTED_VALUES(pred)."
            ),
        ] {
            for order in ["", "SORT CASES BY wave (D).\n"] {
                let (engine, tables) = run_engine(&format!("{data}{order}{fit}"));
                assert!(engine.warnings().is_empty(), "{:?}", engine.warnings());
                if fit.starts_with("MIXED") {
                    let history = table(&tables, "Iteration History");
                    close(crate::common::number(&history.rows[0][5]), start, "start");
                }
                close_to(
                    nth(&tables, "Information Criteria", 0, "Value"),
                    deviance,
                    1e-10,
                    &fit,
                );
                let cov = "Estimates of Covariance Parameters";
                close(nth(&tables, cov, 0, "Estimate"), variance, &fit);
                close(nth(&tables, cov, 0, "Std. Error"), variance_se, &fit);
                close(nth(&tables, cov, 1, "Estimate"), rate, &fit);
                close(nth(&tables, cov, 1, "Std. Error"), se, &fit);
                let [(intercept, intercept_se), (slope, slope_se)] = fixed;
                estimates(
                    &tables,
                    &[("Intercept", intercept, intercept_se), ("x", slope, slope_se)],
                );
                for i in 0..=2000 {
                    let wave = if order.is_empty() { i } else { 2000 - i };
                    let x = (wave % 11) as f64 - 5.0;
                    close(saved(&engine, "pred", i), intercept + slope * x, &fit);
                }
            }
        }
    }
}

#[test]
fn long_spatial_power_reports_the_group_with_an_unrepresentable_start() {
    let error = run_err(&format!(
        "{}COMPUTE pos = t.
         IF s = 1 pos = t * 1E20.
         GENLINMIXED /DATA_STRUCTURE SUBJECTS=s REPEATED_MEASURES=t GROUPING=s
         COVARIANCE_TYPE=SP_POWER SPCOORDS=s pos /FIELDS TARGET=y /FIXED EFFECTS=x.",
        crate::mixed::LONG_SERIES
    ));
    assert!(
        error.contains("GENLINMIXED: the SP_POWER starting correlation for s = 1 rounds to 1"),
        "{error}"
    );
}

#[test]
fn weighted_spatial_power_groups_keep_their_own_rate_units() {
    let (engine, t) = run_engine(
        "DATA LIST FREE /site id wave y w.
         BEGIN DATA.
         1 1 0 0.5 1   1 1 1 2.5 1   1 2 0 -0.5 1   1 2 1 -2.5 1
         1 3 0 0 4     1 3 1 0 4     1 4 0 0 4      1 4 1 0 4
         2 5 0 0.5 1   2 5 1 2.5 1   2 6 0 -0.5 1   2 6 1 -2.5 1
         2 7 0 0 4     2 7 1 0 4     2 8 0 0 4      2 8 1 0 4
         END DATA.
         VARIABLE LEVEL site (NOMINAL).
         COMPUTE pos = wave.
         IF site = 2 pos = wave * 0.0015.
         GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=wave GROUPING=site
         COVARIANCE_TYPE=SP_POWER SPCOORDS=pos /FIELDS TARGET=y ANALYSIS_WEIGHT=w
         /FIXED EFFECTS=site /BUILD_OPTIONS PCONVERGE=1E-8(RELATIVE).",
    );
    // The normalized pair sums and differences have variances 3 and 1 on 3 and 4 df.
    // Their difference divided by their sum gives 1/2 with delta-method variance 21/128.
    let cov = "Estimates of Covariance Parameters";
    for (row, gap) in [(1, 1.0), (3, 0.0015)] {
        let rho = 0.5_f64.powf(1.0 / gap);
        let se = rho * (21.0_f64 / 128.0).sqrt() / (0.5 * gap);
        close(nth(&t, cov, row, "Estimate") / rho, 1.0, "rate");
        close(nth(&t, cov, row, "Std. Error") / se, 1.0, "rate SE");
    }
    assert!(matches!(engine.warnings(), [w] if w.contains("GENLINMIXED: SP_POWER")));
}

// Independent conditional Gaussian calculation in R. Whiten adjacent positions
// within each subject and use QR with five penalty rows for the shared effects.
#[test]
fn long_spatial_grouped_weighted_predictions() {
    check_grouped_spatial("SP_EXPONENTIAL", 1e-170, 1e170);
    check_grouped_spatial("SP_POWER", 1.0, 1.0);
}

fn check_grouped_spatial(shape: &str, small: f64, large: f64) {
    let (engine, tables) = run_engine(&format!(
        "{}COMPUTE site = 1 + (s <= 3).
         IF site = 1 y = 5 + 0.4*x + 1.6*(y - 5 - 0.4*x).
         COMPUTE one = 1.
         COMPUTE off = 0.1*x.
         COMPUTE w = 0.6 + MOD(t,7)/5.
         COMPUTE pos = (t + MOD(t,3)/5)*{large:e}.
         IF site = 1 pos = (t + MOD(t,3)/5)*{small:e}.
         COMPUTE wave = MOD(t*101, 2401).
         VARIABLE LEVEL wd (NOMINAL).
         SORT CASES BY wd (A) t (D) s (A).
         GENLINMIXED /DATA_STRUCTURE SUBJECTS=one*s REPEATED_MEASURES=wave GROUPING=site
         COVARIANCE_TYPE={shape} SPCOORDS=pos
         /FIELDS TARGET=y OFFSET=off ANALYSIS_WEIGHT=w /FIXED EFFECTS=x
         /RANDOM EFFECTS=wd USE_INTERCEPT=FALSE SUBJECTS=one
         /BUILD_OPTIONS PCONVERGE=1E-10(RELATIVE) /SAVE PREDICTED_VALUES(pred) CONFIDENCE_INTERVALS(ci).",
        crate::mixed::LONG_SERIES
    ));
    // Prediction error from the inverse cross-product of the augmented design.
    close(
        saved(&engine, "ci_Lower", 0),
        5.56793229416,
        "first lower limit",
    );
    close(
        saved(&engine, "ci_Upper", 2131),
        5.75569750855,
        "last upper limit",
    );
    let effects = [
        -0.41656264011,
        -0.02696236728,
        0.71486982337,
        -0.70567681318,
        0.43433199720,
    ];
    for i in 0..2132 {
        let wd = saved(&engine, "wd", i) as usize;
        let expected = 4.76452997650 + 0.40300152970 * saved(&engine, "x", i) + effects[wd - 1];
        close(
            saved(&engine, "pred", i),
            expected,
            "prediction in input order",
        );
    }
    estimates(
        &tables,
        &[
            ("Intercept", 4.76452997650, 0.26410352747),
            ("x", 0.30300152970, 0.00342929317),
        ],
    );
    let cov = "Estimates of Covariance Parameters";
    // rho = exp(-1 / range), with the standard error on the rho scale.
    let rate = |unit: f64, range: f64, se: f64| {
        if shape == "SP_POWER" {
            let rho = (-1.0 / range).exp();
            (unit, rho, se * rho / range.powi(2))
        } else {
            (unit, range, se)
        }
    };
    for (row, (unit, estimate, se)) in [
        (1.0, 1.76725369989, 0.467476559),
        rate(small, 1.43020011371, 0.513799505),
        (1.0, 0.66821824821, 0.027976022),
        rate(large, 1.79612569590, 0.100002132),
        (1.0, 0.34358461496, 0.243261154),
    ]
    .into_iter()
    .enumerate()
    {
        close(
            nth(&tables, cov, row, "Estimate") / unit,
            estimate,
            "covariance",
        );
        close(
            nth(&tables, cov, row, "Std. Error") / unit,
            se,
            "covariance SE",
        );
    }
    close_to(
        value(
            &tables,
            "Information Criteria",
            "-2 Restricted Log",
            "Value",
        ),
        4212.0333363524,
        1e-10,
        "REML",
    );
}

// Iterate the log-link working response in R, profiling the conditional
// Gaussian likelihood at each step with weights equal to the current means.
#[test]
fn long_spatial_poisson() {
    check_spatial_poisson("SP_EXPONENTIAL", 0.35103081481, 0.05028458138);
    check_spatial_poisson("SP_POWER", 0.05791651205, 0.02363451822);
}

fn check_spatial_poisson(shape: &str, rate: f64, se: f64) {
    let tables = run(&format!(
        "{}COMPUTE n = TRUNC(y).
         COMPUTE pos = t + MOD(t,3)/5.
         GENLINMIXED /DATA_STRUCTURE SUBJECTS=s REPEATED_MEASURES=t
         COVARIANCE_TYPE={shape} SPCOORDS=pos
         /FIELDS TARGET=n /TARGET_OPTIONS DISTRIBUTION=POISSON /FIXED EFFECTS=x
         /BUILD_OPTIONS PCONVERGE=1E-10.",
        crate::mixed::LONG_SERIES
    ));
    estimates(
        &tables,
        &[
            ("Intercept", 1.48991210385, 0.00713807310),
            ("x", 0.06580223813, 0.00110464590),
        ],
    );
    let cov = "Estimates of Covariance Parameters";
    close(nth(&tables, cov, 0, "Estimate"), 0.14589933853, "variance");
    close(nth(&tables, cov, 1, "Estimate"), rate, "rate");
    close(nth(&tables, cov, 1, "Std. Error"), se, "rate SE");
    close(
        value(
            &tables,
            "Information Criteria",
            "-2 Restricted Log Pseudo",
            "Value",
        ),
        -1933.9134203789,
        "REPL",
    );
}

// R whitens successive observations within each subject by the AR1 innovations,
// then eliminates the five random coefficients from the penalized cross-products.
#[test]
fn long_second_group_with_gaps_offset_and_shared_random_effects() {
    let (engine, tables) = run_engine(&format!(
        "{}COMPUTE site = 1 + (s <= 3).
         IF site = 1 y = 5 + 0.4*x + 1.6*(y - 5 - 0.4*x).
         COMPUTE one = 1.
         COMPUTE off = 0.1*x.
         VARIABLE LEVEL wd (NOMINAL).
         SORT CASES BY wd t (D).
         GENLINMIXED /DATA_STRUCTURE SUBJECTS=one*s REPEATED_MEASURES=t GROUPING=site COVARIANCE_TYPE=AR1
         /FIELDS TARGET=y OFFSET=off /FIXED EFFECTS=x
         /RANDOM EFFECTS=wd USE_INTERCEPT=FALSE SUBJECTS=one
         /BUILD_OPTIONS PCONVERGE=1E-10 /SAVE PREDICTED_VALUES(pred).",
        crate::mixed::LONG_SERIES
    ));
    let effects = [
        -0.435812528172,
        -0.030084995084,
        0.702369179732,
        -0.701189890460,
        0.464718233939,
    ];
    for i in 0..2132 {
        let wd = saved(&engine, "wd", i) as usize;
        let expected = 4.748116103245 + 0.403812311007 * saved(&engine, "x", i) + effects[wd - 1];
        close(
            saved(&engine, "pred", i),
            expected,
            "prediction in input order",
        );
    }
    estimates(
        &tables,
        &[
            ("Intercept", 4.748116103245, 0.266371749301),
            ("x", 0.303812311007, 0.003384617803),
        ],
    );
    let cov = "Estimates of Covariance Parameters";
    for (row, (estimate, se)) in [
        (1.236577830509, 0.368440137481),
        (0.625774288885, 0.109480023328),
        (0.542033194667, 0.023846748632),
        (0.580349631879, 0.017870184981),
        (0.348512153769, 0.246741629186),
    ]
    .into_iter()
    .enumerate()
    {
        close(nth(&tables, cov, row, "Estimate"), estimate, "covariance");
        close(nth(&tables, cov, row, "Std. Error"), se, "covariance SE");
    }
    close(
        value(
            &tables,
            "Information Criteria",
            "-2 Restricted Log",
            "Value",
        ),
        3944.10774808,
        "REML",
    );
}

#[test]
fn normal_identity_with_repeated_measures_is_mixed_itself() {
    let glmm = run(&format!(
        "{COUNTS}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person REPEATED_MEASURES=time COVARIANCE_TYPE=ARH1\n\
         /FIELDS TARGET=score /FIXED EFFECTS=treat time /RANDOM USE_INTERCEPT=TRUE SUBJECTS=person\n\
         /BUILD_OPTIONS DF_METHOD=SATTERTHWAITE."
    ));
    let mixed = run(&format!(
        "{COUNTS}MIXED score BY treat WITH time /FIXED=treat time\n\
         /RANDOM=INTERCEPT | SUBJECT(person) /REPEATED=time | SUBJECT(person) COVTYPE(ARH1)\n\
         /CRITERIA=SCORING(0) /PRINT=SOLUTION TESTCOV."
    ));
    for title in [
        "Estimates of Fixed Effects",
        "Estimates of Covariance Parameters",
        "Type III Tests of Fixed Effects",
    ] {
        let (a, b) = (table(&glmm, title), table(&mixed, title));
        assert_eq!(a.rows.len(), b.rows.len(), "{title}");
        for (ra, rb) in a.rows.iter().zip(&b.rows) {
            for (ca, cb) in ra.iter().zip(rb) {
                match (ca, cb) {
                    (Cell::Number(x), Cell::Number(y)) => {
                        assert!(
                            (x - y).abs() <= 1e-9 * y.abs().max(1.0),
                            "{title}: {x} vs {y}"
                        )
                    }
                    _ => assert_eq!(ca, cb, "{title}"),
                }
            }
        }
    }
}

/// The invented visits of the MIXED tests (tests/fixtures/mixed_spatial.csv).
fn spatial() -> String {
    let csv = include_str!("../../../tests/fixtures/mixed_spatial.csv");
    let body: Vec<&str> = csv.lines().skip(1).collect();
    format!(
        "DATA LIST LIST(\",\") /person arm visit t day x y dose level score mark.\n\
         BEGIN DATA\n{}\nEND DATA.\nVARIABLE LEVEL arm (NOMINAL).\nVARIABLE LEVEL dose level (SCALE).\n",
        body.join("\n")
    )
}

/// A spatial residual structure of a normal target with the identity link is that of MIXED:
/// the same constants as the MIXED test of SP_EXPONENTIAL with SPCOORDS(t x), from nlme's gls
/// with corExp(form = ~ t + x | person), polished by the separate dense check
/// (lab/oracles/r1-spatial).
#[test]
fn a_spatial_residual_structure_of_a_normal_target_is_that_of_mixed() {
    let tables = run(&format!(
        "{}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person REPEATED_MEASURES=visit\n\
         COVARIANCE_TYPE=SP_EXPONENTIAL SPCOORDS=t x /FIELDS TARGET=level\n\
         /FIXED EFFECTS=arm dose /BUILD_OPTIONS PCONVERGE=1E-10.",
        spatial()
    ));
    estimates(
        &tables,
        &[
            ("Intercept", 19.7865860468, 0.576188543273),
            ("[arm=1", 2.17769823682, 0.628045788442),
            ("dose", 1.02995081291, 0.122384957288),
        ],
    );
    let cov = "Estimates of Covariance Parameters";
    close(nth(&tables, cov, 0, "Estimate"), 4.9456996244, "variance");
    close(nth(&tables, cov, 1, "Estimate"), 3.34909554944, "range");
    let se = |row: usize, want: f64| {
        let got = nth(&tables, cov, row, "Std. Error");
        assert!((got - want).abs() <= 1e-3 * want, "{got} vs {want}");
    };
    se(0, 0.869198954051);
    se(1, 0.907901999442);
}

/// The invented doubly repeated measurements of the MIXED tests
/// (tests/fixtures/mixed_kronecker.csv): two kinds of outcome at four times per person.
fn kronecker() -> String {
    let csv = include_str!("../../../tests/fixtures/mixed_kronecker.csv");
    let body: Vec<&str> = csv.lines().skip(1).collect();
    format!(
        "DATA LIST LIST(\",\") /person arm kind time dose y.\n\
         BEGIN DATA\n{}\nEND DATA.\nVARIABLE LEVEL arm kind (NOMINAL).\nVARIABLE LEVEL dose y (SCALE).\n",
        body.join("\n")
    )
}

/// A Kronecker residual structure of a normal target with the identity link is that of MIXED:
/// UN_CS with KRONECKER_MEASURES=kind and REPEATED_MEASURES=time against the same constants as
/// the MIXED test of UN_CS, from the REML likelihood written out in R with kronecker()
/// (lab/oracles/r1-kronecker).
#[test]
fn a_kronecker_residual_structure_of_a_normal_target_is_that_of_mixed() {
    let tables = run(&format!(
        "{}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person REPEATED_MEASURES=time\n\
         KRONECKER_MEASURES=kind COVARIANCE_TYPE=UN_CS /FIELDS TARGET=y\n\
         /FIXED EFFECTS=kind arm dose /BUILD_OPTIONS PCONVERGE=1E-10.",
        kronecker()
    ));
    estimates(
        &tables,
        &[
            ("Intercept", 10.5354742948, 0.611477550962),
            ("[kind=1", 1.96963770147, 0.250228332956),
            ("[arm=1", 1.64769344825, 0.403863878853),
            ("dose", 0.601091762057, 0.157697650516),
        ],
    );
    let cov = "Estimates of Covariance Parameters";
    for (row, est, se) in [
        (0, 4.86164123948, 0.696797567068),
        (1, 1.99692298341, 0.466233320416),
        (2, 3.90894547265, 0.521440619829),
        (3, 0.152353422789, 0.0721091767862),
    ] {
        close(
            nth(&tables, cov, row, "Estimate"),
            est,
            "covariance parameter",
        );
        let got = nth(&tables, cov, row, "Std. Error");
        assert!((got - se).abs() <= 1e-3 * se, "{row}: {got} vs {se}");
    }
}

/// The invented visits of tests/fixtures/mixed_grouping.csv: 36 people at two sites, whose
/// person intercept and residual parameters differ by site.
fn grouping() -> String {
    let csv = include_str!("../../../tests/fixtures/mixed_grouping.csv");
    let body: Vec<&str> = csv.lines().skip(1).collect();
    format!(
        "DATA LIST LIST(\",\") /person site arm visit t dose y.\n\
         BEGIN DATA\n{}\nEND DATA.\nVARIABLE LEVEL site arm (NOMINAL).\nVARIABLE LEVEL t dose y (SCALE).\n",
        body.join("\n")
    )
}

/// A grouped fit against its oracle: the covariance parameters (estimate, standard error) in
/// the order of the table, the fixed effects and -2 REPL.
fn grouped_agrees(tables: &[Table], theta: &[(f64, f64)], fixed: &[(&str, f64, f64)], m2: f64) {
    estimates(tables, fixed);
    let cov = "Estimates of Covariance Parameters";
    assert_eq!(table(tables, cov).rows.len(), theta.len(), "parameters");
    for (row, &(est, se)) in theta.iter().enumerate() {
        close(
            nth(tables, cov, row, "Estimate"),
            est,
            "covariance parameter",
        );
        let got = nth(tables, cov, row, "Std. Error");
        assert!((got - se).abs() <= 1e-3 * se, "{row}: {got} vs {se}");
    }
    close(
        value(
            tables,
            "Information Criteria",
            "-2 Restricted Log Pseudo",
            "Value",
        ),
        m2,
        "-2 REPL",
    );
}

/// GROUPING on DATA_STRUCTURE: each site has its own residual parameters, site 1 first. A
/// normal target with the identity link is the linear mixed model, so the oracle is REML of the
/// block diagonal likelihood: nlme's gls with varIdent over site by visit for DIAGONAL (same
/// -2LL), and the likelihood written out for AR1 and SP_EXPONENTIAL, each polished and
/// differentiated by the separate dense check (lab/oracles/r2-grouping/normal.R).
#[test]
fn grouped_residual_structures_of_a_normal_target() {
    type Case<'a> = (&'a str, Vec<(f64, f64)>, [(&'a str, f64, f64); 3], f64);
    let cases: [Case; 3] = [
        (
            "DIAGONAL",
            vec![
                (2.68463115556, 0.96599461649),
                (6.30839210591, 2.20139394138),
                (4.02739002133, 1.36515459197),
                (3.38726572308, 1.14141975893),
                (10.0432541626, 3.55900386629),
                (10.3859203129, 3.69801608287),
                (3.78930232797, 1.29077972405),
                (7.66643613583, 2.60580529064),
            ],
            [
                ("Intercept", 10.4958466517, 0.545373400021),
                ("[arm=1", 0.269713195348, 0.373969775358),
                ("dose", 0.950634190153, 0.161083979763),
            ],
            618.401625137,
        ),
        (
            "AR1",
            vec![
                (3.90352671826, 0.978976021959),
                (0.753609169816, 0.0686114617407),
                (7.79275472844, 1.43350898768),
                (0.248729118603, 0.148855800818),
            ],
            [
                ("Intercept", 10.6105156006, 0.509346117267),
                ("[arm=1", 0.59888240075, 0.561671247044),
                ("dose", 0.873696890109, 0.112843945704),
            ],
            576.506137616,
        ),
        (
            "SP_EXPONENTIAL SPCOORDS=t",
            vec![
                (4.70141152216, 1.06664580248),
                (2.73484627346, 0.965241492833),
                (8.52628202136, 1.69272616028),
                (1.21480867624, 0.446261310267),
            ],
            [
                ("Intercept", 11.5578739882, 0.526725102675),
                ("[arm=1", 0.548486909344, 0.574394824369),
                ("dose", 0.568494206849, 0.114452555341),
            ],
            591.338363701,
        ),
    ];
    for (structure, theta, fixed, m2) in cases {
        let tables = run(&format!(
            "{}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person REPEATED_MEASURES=visit GROUPING=site\n\
             COVARIANCE_TYPE={structure} /FIELDS TARGET=y /FIXED EFFECTS=arm dose\n\
             /BUILD_OPTIONS PCONVERGE=1E-10.",
            grouping()
        ));
        grouped_agrees(&tables, &theta, &fixed, m2);
        if structure.starts_with("SP_EXPONENTIAL") {
            // Same dense REML oracle, with independent units and a constant axis per subject.
            let scaled = run(&format!(
                "{}COMPUTE pos = t * 1E-170.\nIF site = 2 pos = t * 1E170.\n\
                 COMPUTE origin = person * 1E280.\n\
                 GENLINMIXED /DATA_STRUCTURE SUBJECTS=person REPEATED_MEASURES=visit GROUPING=site\n\
                 COVARIANCE_TYPE=SP_EXPONENTIAL SPCOORDS=pos origin /FIELDS TARGET=y\n\
                 /FIXED EFFECTS=arm dose /BUILD_OPTIONS PCONVERGE=1E-10(RELATIVE).",
                grouping()
            ));
            let cov = "Estimates of Covariance Parameters";
            let mut expected = theta.clone();
            for (row, unit) in [(1, 1e-170), (3, 1e170)] {
                for col in [
                    "Estimate",
                    "Std. Error",
                    "Lower Bound",
                    "Upper Bound",
                    "Wald Z",
                    "Sig.",
                ] {
                    let factor = if matches!(col, "Wald Z" | "Sig.") {
                        1.0
                    } else {
                        unit
                    };
                    close(
                        nth(&scaled, cov, row, col) / factor,
                        nth(&tables, cov, row, col),
                        col,
                    );
                }
                expected[row].0 *= unit;
                expected[row].1 *= unit;
            }
            grouped_agrees(&scaled, &expected, &fixed, m2);
        }
        // each site's block is labelled with its site, and Model Dimension has a row for each
        let cov = table(&tables, "Estimates of Covariance Parameters");
        let label = |row: usize| match &cov.rows[row][0] {
            Cell::Text(t) => t.clone(),
            other => panic!("{other:?}"),
        };
        let second = theta.len() / 2;
        assert!(
            label(0).starts_with("Repeated Measures [site = "),
            "{}",
            label(0)
        );
        assert!(label(second).starts_with("Repeated Measures [site = "));
        assert_ne!(label(0), label(second));
        let dimension = table(&tables, "Model Dimension");
        let repeated = dimension
            .rows
            .iter()
            .filter(|r| matches!(&r[1], Cell::Text(t) if t.starts_with("visit [site = ")))
            .count();
        assert_eq!(repeated, 2, "{structure}");
    }
}

/// GROUPING on RANDOM: a person intercept with a variance per site, beside one residual
/// variance (nlme's lme with pdDiag over the site indicators gives the same -2LL), and beside a
/// residual variance per site (IDENTITY grouped by site on DATA_STRUCTURE: lme with varIdent by
/// site as well), where the residual blocks come first (lab/oracles/r2-grouping/normal.R).
#[test]
fn a_grouped_random_intercept_of_a_normal_target() {
    let tables = run(&format!(
        "{}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person /FIELDS TARGET=y /FIXED EFFECTS=arm dose\n\
         /RANDOM USE_INTERCEPT=TRUE SUBJECTS=person GROUPING=site /BUILD_OPTIONS PCONVERGE=1E-10.",
        grouping()
    ));
    grouped_agrees(
        &tables,
        &[
            (3.93984178978, 0.555927088217),
            (2.41190939991, 1.19157286528),
            (1.75860575089, 0.991209118053),
        ],
        &[
            ("Intercept", 10.4770818753, 0.641554663727),
            ("[arm=1", 0.660265383973, 0.586722931624),
            ("dose", 0.925310987633, 0.163640222403),
        ],
        614.700885914,
    );
    let cov = table(&tables, "Estimates of Covariance Parameters");
    assert!(
        matches!(&cov.rows[1][0], Cell::Text(t) if t.starts_with("Intercept [subject = person] [site = ")),
        "{:?}",
        cov.rows[1][0]
    );
    let tables = run(&format!(
        "{}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person REPEATED_MEASURES=visit GROUPING=site\n\
         COVARIANCE_TYPE=IDENTITY /FIELDS TARGET=y /FIXED EFFECTS=arm dose\n\
         /RANDOM USE_INTERCEPT=TRUE SUBJECTS=person GROUPING=site /BUILD_OPTIONS PCONVERGE=1E-10.",
        grouping()
    ));
    grouped_agrees(
        &tables,
        &[
            (1.17871761929, 0.234710849753),
            (6.74088765539, 1.3489101514),
            (3.10546214326, 1.17938858502),
            (0.992014510132, 1.03375708128),
        ],
        &[
            ("Intercept", 10.5510634948, 0.548323423389),
            ("[arm=1", 0.677260412158, 0.583969914884),
            ("dose", 0.895268080206, 0.120911289426),
        ],
        580.329851097,
    );
}

/// A Kronecker structure grouped by arm, which is also a fixed effect: each arm has its own U
/// and rho, from the REML likelihood written out over the two arms' blocks
/// (lab/oracles/r2-grouping/normal.R, the data of lab/oracles/r1-kronecker).
#[test]
fn a_grouped_kronecker_structure_of_a_normal_target() {
    let tables = run(&format!(
        "{}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person REPEATED_MEASURES=time\n\
         KRONECKER_MEASURES=kind GROUPING=arm COVARIANCE_TYPE=UN_CS /FIELDS TARGET=y\n\
         /FIXED EFFECTS=kind arm dose /BUILD_OPTIONS PCONVERGE=1E-10.",
        kronecker()
    ));
    grouped_agrees(
        &tables,
        &[
            (4.3314306585, 0.888715529473),
            (1.09708566472, 0.584781425814),
            (3.50438265859, 0.663742802529),
            (0.159623405763, 0.104831193871),
            (5.43404726908, 1.10819441442),
            (2.84553778337, 0.760695773532),
            (4.29655123515, 0.808625889289),
            (0.168084657057, 0.104595159803),
        ],
        &[
            ("Intercept", 10.3668118286, 0.612831115489),
            ("[kind=1", 2.03942287005, 0.25121230201),
            ("[arm=1", 1.67497263801, 0.407027834821),
            ("dose", 0.641355751418, 0.153776337111),
        ],
        926.035811688,
    );
}

/// A binary target with a clinic intercept grouped by arm, which varies within each clinic: by
/// our rule each clinic has one intercept per arm, independent, with the variance of its arm
/// (G diagonal over the clinic by arm columns, arm 1 first). The working model is iterated as
/// for every binary target; the oracle is a separate program written from the Algorithms
/// manual's pseudo likelihood method (lab/oracles/r2-grouping/pql.R).
#[test]
fn a_binary_target_with_an_intercept_grouped_within_its_subjects() {
    let tables = run(&format!(
        "{BINARY}GENLINMIXED /DATA_STRUCTURE SUBJECTS=clinic /FIELDS TARGET=cured\n\
         /FIXED EFFECTS=dose arm /RANDOM USE_INTERCEPT=TRUE SUBJECTS=clinic GROUPING=arm\n\
         /BUILD_OPTIONS PCONVERGE=1E-10."
    ));
    grouped_agrees(
        &tables,
        &[
            (0.38619973457, 0.624027535908),
            (1.21053906628, 1.11452111093),
        ],
        &[
            ("Intercept", -0.198436209098, 0.745418432292),
            ("dose", -0.276885780829, 0.21108308947),
            ("[arm=1", 0.950081654143, 0.586061942789),
        ],
        423.776289681,
    );
}

/// A nominal target with a store intercept grouped by the target: each category's logit has its
/// own intercept variance (a first, then b; c is the reference). Invented data of 20 stores of
/// 10 shoppers (tests/fixtures/glmm_nominal_grouping.csv); the oracle is the pseudo likelihood
/// program of lab/oracles/r2-grouping/pql.R, which also reproduces the one-variance test above.
#[test]
fn a_nominal_target_with_an_intercept_variance_per_category() {
    let csv = include_str!("../../../tests/fixtures/glmm_nominal_grouping.csv");
    let body: Vec<&str> = csv.lines().skip(1).collect();
    let tables = run(&format!(
        "DATA LIST LIST(\",\") /store x2 (F8.1) choice (A1).\nBEGIN DATA\n{}\nEND DATA.\n\
         GENLINMIXED /DATA_STRUCTURE SUBJECTS=store /FIELDS TARGET=choice /FIXED EFFECTS=x2\n\
         /RANDOM USE_INTERCEPT=TRUE SUBJECTS=store GROUPING=choice /BUILD_OPTIONS PCONVERGE=1E-10.",
        body.join("\n")
    ));
    grouped_agrees(
        &tables,
        &[
            (2.53094372613, 1.21620047549),
            (1.1369248627, 0.654888147998),
        ],
        &[
            ("choice = a: Intercept", -0.728627159482, 0.615469297524),
            ("choice = a: x2", -0.272158503713, 0.199277871688),
            ("choice = b: Intercept", 0.802931504046, 0.440293181749),
            ("choice = b: x2", -0.778816209871, 0.170617827246),
        ],
        1604.87506031,
    );
    let cov = table(&tables, "Estimates of Covariance Parameters");
    for (row, category) in [(0, "choice = a"), (1, "choice = b")] {
        assert!(
            matches!(&cov.rows[row][0], Cell::Text(t) if t.contains(category)),
            "{:?}",
            cov.rows[row][0]
        );
    }
}

#[test]
fn robust_covariance_and_marginal_means_of_a_binary_target() {
    let tables = run(&format!(
        "{BINARY}GENLINMIXED /DATA_STRUCTURE SUBJECTS=clinic /FIELDS TARGET=cured\n\
         /FIXED EFFECTS=dose arm /RANDOM USE_INTERCEPT=TRUE SUBJECTS=clinic\n\
         /BUILD_OPTIONS PCONVERGE=1E-10 COVB=ROBUST\n\
         /EMMEANS TABLES=arm COMPARE=arm CONTRAST=SIMPLE."
    ));
    estimates(
        &tables,
        &[
            ("Intercept", -0.1347679812211, 0.7593674828174),
            ("dose", -0.2974059371989, 0.2150848030421),
            ("[arm=1", 0.9593579520799, 0.3948777799728),
        ],
    );
    let fixed = "Estimates of Fixed Effects";
    close(
        value(&tables, fixed, "[arm=1", "Sig."),
        0.01704018543413,
        "robust p",
    );
    let means = "Estimated Marginal Means: arm";
    let want = [
        (
            0.4861171381130,
            0.08948881555905,
            0.3171452374886,
            0.6583232393553,
        ),
        (
            0.2660212905765,
            0.08640083447823,
            0.1308310534883,
            0.4660083487230,
        ),
    ];
    for (i, (m, se, lo, hi)) in want.into_iter().enumerate() {
        close(nth(&tables, means, i, "Mean"), m, "mean");
        close(nth(&tables, means, i, "Std. Error"), se, "its error");
        close(nth(&tables, means, i, "Lower Bound"), lo, "lower");
        close(nth(&tables, means, i, "Upper Bound"), hi, "upper");
    }
    let c = "Contrast Estimates: arm";
    close(
        nth(&tables, c, 0, "Contrast Estimate"),
        0.22009584753652,
        "contrast",
    );
    close(
        nth(&tables, c, 0, "Std. Error"),
        0.08525651478379,
        "its error",
    );
    close(nth(&tables, c, 0, "Adj. Sig."), 0.01139766745432, "its p");
    let f = nth(&tables, "Overall Test: arm", 0, "F");
    close(f, 2.58157218946470_f64.powi(2), "F of one contrast");
}

#[test]
fn negative_binomial_k_does_not_depend_on_the_units_of_a_covariate() {
    // invented counts below their Poisson spread: MASS::glm.nb puts k at 2e-6, with x in units
    // or in tens of millions (lab/oracles/scaled-inverse/negbin_k.R). Before, x in tens of
    // millions lost the intercept in the fit for k, which came out near 4.
    let source = "DATA LIST FREE / grp x y.
BEGIN DATA
1 -10000000 5 1 10000000 15 2 -10000000 6 2 10000000 18
3 -10000000 4 3 10000000 12 4 -10000000 7 4 10000000 20
END DATA.
";
    let model = "GENLINMIXED /DATA_STRUCTURE SUBJECTS=grp /FIELDS TARGET=y
  /TARGET_OPTIONS DISTRIBUTION=NEGATIVE_BINOMIAL LINK=LOG /FIXED EFFECTS=x
  /RANDOM USE_INTERCEPT=TRUE SUBJECTS=grp.
";
    let k = |tables: &[Table]| -> f64 {
        let summary = table(tables, "Model Summary");
        let Cell::Text(name) = &summary.rows[1][1] else {
            panic!("{:?}", summary.rows[1][1])
        };
        name.trim_start_matches("Negative binomial (")
            .trim_end_matches(')')
            .parse()
            .unwrap()
    };
    let large = run(&format!("{source}{model}"));
    let units = run(&format!("{source}COMPUTE x = x / 10000000.\n{model}"));
    assert!(k(&large) < 1e-4, "k {}", k(&large));
    assert!(k(&units) < 1e-4, "k {}", k(&units));
    // a change of units leaves the test of x as it is
    let f = "Type III Tests of Fixed Effects";
    close(nth(&large, f, 1, "F"), nth(&units, f, 1, "F"), "F of x");
}

#[test]
fn negative_binomial_with_k_from_the_model_without_random_effects() {
    let tables = run(&format!(
        "{COUNTS}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person /FIELDS TARGET=visits\n\
         /TARGET_OPTIONS DISTRIBUTION=NEGATIVE_BINOMIAL /FIXED EFFECTS=treat time\n\
         /RANDOM USE_INTERCEPT=TRUE SUBJECTS=person /BUILD_OPTIONS PCONVERGE=1E-10."
    ));
    let summary = table(&tables, "Model Summary");
    let Cell::Text(name) = &summary.rows[1][1] else {
        panic!("{:?}", summary.rows[1][1])
    };
    let k: f64 = name
        .trim_start_matches("Negative binomial (")
        .trim_end_matches(')')
        .parse()
        .unwrap();
    close(k, 0.6984394401926, "k");
    estimates(
        &tables,
        &[
            ("Intercept", 0.4341251565846, 0.4086046918268),
            ("[treat=1", 0.3744865917015, 0.4882312145654),
            ("time", 0.6370681541530, 0.3990057014688),
        ],
    );
    let cov = "Estimates of Covariance Parameters";
    close(nth(&tables, cov, 0, "Estimate"), 0.407413334663, "variance");
    close(
        nth(&tables, cov, 0, "Std. Error"),
        0.2877848609233,
        "its error",
    );
}

/// A Poisson model with a three-level group (person modulo 3) and a person intercept.
fn grouped(rest: &str) -> String {
    format!(
        "{COUNTS}COMPUTE grp = MOD(person, 3).\n\
         GENLINMIXED /DATA_STRUCTURE SUBJECTS=person /FIELDS TARGET=visits\n\
         /TARGET_OPTIONS DISTRIBUTION=POISSON /FIXED EFFECTS=grp time\n\
         /RANDOM USE_INTERCEPT=TRUE SUBJECTS=person /BUILD_OPTIONS PCONVERGE=1E-10\n{rest}."
    )
}

#[test]
fn pairwise_means_with_sequential_bonferroni() {
    let tables = run(&grouped(
        "/EMMEANS TABLES=grp COMPARE=grp /EMMEANS_OPTIONS PADJUST=SEQBONFERRONI",
    ));
    let means = "Estimated Marginal Means: grp";
    let want = [
        (
            2.189849984133,
            0.9476564419167,
            0.9202882541229,
            5.210805344438,
        ),
        (
            3.670327558322,
            1.3254077059035,
            1.7804783683404,
            7.566115165966,
        ),
        (
            1.823788311760,
            0.7903571690213,
            0.7655131677078,
            4.345064130083,
        ),
    ];
    for (i, (m, se, lo, hi)) in want.into_iter().enumerate() {
        close(nth(&tables, means, i, "Mean"), m, "mean");
        close(nth(&tables, means, i, "Std. Error"), se, "its error");
        close(nth(&tables, means, i, "Lower Bound"), lo, "lower");
        close(nth(&tables, means, i, "Upper Bound"), hi, "upper");
    }
    let c = "Contrast Estimates: grp";
    let want = [
        (
            -1.4804775741884,
            1.628463812587,
            0.7343604682649,
            -5.231271080181,
        ),
        (
            0.3660616723727,
            1.233407514891,
            0.7677257077371,
            -2.104750484389,
        ),
        (
            1.8465392465612,
            1.542395816398,
            0.7088287934725,
            -1.960129209643,
        ),
    ];
    for (i, (est, se, p, lo)) in want.into_iter().enumerate() {
        close(nth(&tables, c, i, "Contrast Estimate"), est, "contrast");
        close(nth(&tables, c, i, "Std. Error"), se, "its error");
        close(nth(&tables, c, i, "Adj. Sig."), p, "adjusted p");
        close(
            nth(&tables, c, i, "Lower Bound"),
            lo,
            "adjusted lower bound",
        );
    }
    let o = "Overall Test: grp";
    close(nth(&tables, o, 0, "F"), 0.7217965170991, "F");
    close(nth(&tables, o, 0, "Sig."), 0.4903430766602, "its p");
    close(nth(&tables, o, 0, "df1"), 2.0, "df1");
}

#[test]
fn deviation_contrasts_of_the_linear_predictor_with_sequential_sidak() {
    let tables = run(&grouped(
        "/EMMEANS TABLES=grp COMPARE=grp CONTRAST=DEVIATION\n\
         /EMMEANS_OPTIONS SCALE=TRANSFORMED PADJUST=SEQSIDAK",
    ));
    let c = "Contrast Estimates: grp";
    let want = [
        (
            -0.1111768855426,
            0.3441937477926,
            0.7478931968115,
            0.5783260452085,
        ),
        (
            0.4052709844034,
            0.3154570341900,
            0.3666741984455,
            1.1301841725324,
        ),
    ];
    for (i, (est, se, p, hi)) in want.into_iter().enumerate() {
        close(nth(&tables, c, i, "Contrast Estimate"), est, "contrast");
        close(nth(&tables, c, i, "Std. Error"), se, "its error");
        close(nth(&tables, c, i, "Adj. Sig."), p, "adjusted p");
        close(
            nth(&tables, c, i, "Upper Bound"),
            hi,
            "adjusted upper bound",
        );
    }
}

#[test]
fn save_and_the_model_file() {
    let file = std::env::temp_dir().join(format!("statscraft-glmm-{}.json", std::process::id()));
    let (engine, _) = run_engine(&grouped(&format!(
        "/SAVE PREDICTED_VALUES CONFIDENCE_INTERVALS(ci) PEARSON_RESIDUALS /OUTFILE MODEL='{}'",
        file.display()
    )));
    let want = [
        (
            0,
            1.970277010971,
            1.150007804714,
            3.375621873215,
            -1.403665562365,
        ),
        (
            1,
            2.1947853004005,
            1.3232620972741,
            3.6403086922667,
            0.5435201797238,
        ),
        (
            30,
            1.2115385316912,
            0.6326513763385,
            2.3201176329806,
            -1.1006991104254,
        ),
        (
            59,
            11.410677286623,
            8.209819349413,
            15.859491006799,
            1.654639828488,
        ),
    ];
    for (case, mu, lo, hi, r) in want {
        close(saved(&engine, "PredictedValue", case), mu, "predicted");
        close(saved(&engine, "ci_Lower", case), lo, "lower");
        close(saved(&engine, "ci_Upper", case), hi, "upper");
        close(
            saved(&engine, "PearsonResidual", case),
            r,
            "Pearson residual",
        );
    }
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(&file).ok();
    assert!(
        text.contains("\"format\": \"statscraft-glmm-model\""),
        "{text}"
    );
    assert!(text.contains("\"link\": \"Log\""), "{text}");
    assert!(text.contains("0.5395504057"), "{text}");
}

#[test]
fn save_the_category_and_probabilities_of_a_binary_target() {
    let (engine, _) = run_engine(&format!(
        "{BINARY}GENLINMIXED /DATA_STRUCTURE SUBJECTS=clinic /FIELDS TARGET=cured\n\
         /FIXED EFFECTS=dose arm /RANDOM USE_INTERCEPT=TRUE SUBJECTS=clinic\n\
         /SAVE PREDICTED_VALUES(cat) PREDICTED_PROBABILITY(p) CONFIDENCE(conf)."
    ));
    for case in 0..96 {
        let (p0, p1) = (saved(&engine, "p_1", case), saved(&engine, "p_2", case));
        assert!((p0 + p1 - 1.0).abs() < 1e-12);
        let category = saved(&engine, "cat", case);
        assert_eq!(category, if p0 >= 0.5 { 0.0 } else { 1.0 });
        assert!((saved(&engine, "conf", case) - p0.max(p1)).abs() < 1e-12);
    }
}

// Multinomial targets, invented and drawn once in R with a fixed seed: 12 schools of 8 pupils
// with a score x, an arm and a grade 1 to 4 from a cumulative logit with a school effect, and
// 12 stores of 10 shoppers with a price x2 and a choice a, b or c from a generalized logit with
// a store effect for each category. The expected numbers come from a third R program written
// from the algorithms' description of the multinomial models (the expanded design with
// thresholds or a parameter set per category, a residual block (D' A^-1 D)^-1 per case, the
// start (y + 1/J) / 2, restricted pseudo likelihood with N the cases), its inner fits a
// derivative-free search over the variance polished by numerical Newton steps, the standard
// error of the variance from a numerical Hessian, and the prediction error covariance from
// the inverse of the mixed model equations.

const ORDINAL: &str = "DATA LIST FREE /school arm x grade.
BEGIN DATA
1 1 2.3 3 1 2 3.1 3 1 1 4.3 4 1 2 1.7 2 1 1 1.6 1 1 2 1.2 3 1 1 2.8 3 1 2 1.2 2
2 1 4.2 4 2 2 2.8 4 2 1 4.4 4 2 2 4.7 1 2 1 3.3 3 2 2 4.6 4 2 1 3.9 4 2 2 1.9 4
3 1 3 3 3 2 4.6 4 3 1 4.8 3 3 2 1 3 3 1 3.4 4 3 2 1.5 4 3 1 3.7 3 3 2 3.1 3
4 1 3.9 4 4 2 1.2 4 4 1 3.8 4 4 2 4.5 4 4 1 1.9 1 4 2 3.2 4 4 1 3.8 4 4 2 3.7 4
5 1 3.1 2 5 2 1 3 5 1 1.5 3 5 2 2.6 4 5 1 3.7 4 5 2 2 1 5 1 0.2 2 5 2 4.5 4
6 1 5 3 6 2 0.7 3 6 1 1.2 4 6 2 1.2 1 6 1 1.5 2 6 2 3.9 3 6 1 4.5 4 6 2 0.8 2
7 1 1.9 2 7 2 1.3 3 7 1 3.1 4 7 2 1 1 7 1 1.6 2 7 2 3.1 4 7 1 3 4 7 2 1.9 3
8 1 3.3 4 8 2 4 3 8 1 1.5 3 8 2 0.6 3 8 1 2.6 2 8 2 0.3 2 8 1 3.2 2 8 2 1.2 2
9 1 3.1 3 9 2 1.4 1 9 1 2.4 4 9 2 4.3 4 9 1 2.4 3 9 2 3.8 4 9 1 3.2 3 9 2 4 4
10 1 1.9 2 10 2 2.3 3 10 1 2.3 2 10 2 5 2 10 1 3.6 2 10 2 3.9 3 10 1 2.1 2 10 2 1.5 2
11 1 3.9 4 11 2 1.7 2 11 1 1.9 3 11 2 3.4 2 11 1 3.9 3 11 2 4.6 2 11 1 0.7 1 11 2 0.9 1
12 1 2.1 1 12 2 1.3 2 12 1 4.9 4 12 2 1.8 3 12 1 4.3 1 12 2 3.1 4 12 1 0.5 1 12 2 2.8 2
END DATA.
VARIABLE LEVEL grade arm (ORDINAL).
";

const NOMINAL: &str = "DATA LIST FREE /store x2 (F8.1) choice (A1).
BEGIN DATA
1 2.8 c 1 1.4 b 1 2.1 b 1 3.4 c 1 0 a 1 1.5 a 1 0.8 b 1 2.6 b 1 2.8 c 1 0.2 b
2 3.3 c 2 3.1 c 2 2.2 c 2 0.5 c 2 1.7 c 2 3.8 c 2 0.5 a 2 0.4 b 2 3.6 a 2 1.6 a
3 1.8 a 3 1.5 a 3 2.4 c 3 3.6 b 3 3.5 c 3 2.1 a 3 2.1 a 3 3.6 b 3 1.2 b 3 0.2 b
4 0.7 c 4 3.4 c 4 1.4 c 4 1.8 a 4 3.5 c 4 0.4 c 4 1.8 c 4 1.6 a 4 2 c 4 2.8 c
5 0.5 c 5 3.6 c 5 2.9 c 5 3.4 c 5 3.6 c 5 1.6 a 5 3.6 c 5 2.3 c 5 0.2 c 5 1.6 c
6 2 b 6 2.6 a 6 3.9 c 6 3.1 b 6 2 c 6 0.6 b 6 1.4 a 6 0.8 a 6 2.5 c 6 3.3 a
7 3.5 c 7 0.5 a 7 2.4 c 7 3.6 c 7 0.8 c 7 2.4 c 7 3.2 c 7 0 b 7 2.4 a 7 2.4 a
8 0.3 c 8 2.3 c 8 1.2 c 8 2.5 c 8 2 a 8 2.1 c 8 0.9 b 8 3.4 a 8 3 c 8 1 a
9 3.9 a 9 1 c 9 1.7 a 9 2.2 c 9 2.3 c 9 2.3 c 9 3.8 c 9 2.5 c 9 1.8 a 9 0.7 b
10 0.8 c 10 1.3 a 10 0.8 a 10 0.7 c 10 2.3 c 10 0.5 c 10 3.5 c 10 0.9 b 10 1.2 c 10 1 c
11 0.2 b 11 1.4 c 11 3.5 c 11 0.7 a 11 1.9 c 11 4 c 11 3.7 c 11 3.6 b 11 2.8 a 11 2.7 a
12 3.2 a 12 3 b 12 3.8 c 12 0.7 b 12 2.6 c 12 1.9 b 12 3.6 c 12 0.8 a 12 0.9 b 12 1.1 b
END DATA.
VARIABLE LEVEL choice (NOMINAL).
";

/// The same cases in every group: `rows` (without the group) repeated for groups 1 to 4.
fn copies(header: &str, rows: &str, tail: &str) -> String {
    let mut out = format!("{header}\nBEGIN DATA\n");
    for g in 1..=4 {
        for row in rows.lines() {
            out.push_str(&format!("{g} {row}\n"));
        }
    }
    out.push_str("END DATA.\n");
    out.push_str(tail);
    out
}

const SAME_ORDINAL: &str = "1 2.3 3\n2 3.1 3\n1 4.3 4\n2 1.7 2\n1 1.6 1\n2 1.2 3\n1 2.8 3\n2 1.2 2\n\
1 4.2 4\n2 2.8 4\n1 4.4 4\n2 4.7 1\n1 3.3 3\n2 4.6 4\n1 3.9 4\n2 1.9 4";

const SAME_NOMINAL: &str = "2.8 c\n1.4 b\n2.1 b\n3.4 c\n0 a\n1.5 a\n0.8 b\n2.6 b\n2.8 c\n0.2 b\n\
1.8 a\n1.5 a\n2.4 c\n3.6 b\n3.5 c\n2.1 a\n2.1 a\n3.6 b\n1.2 b\n0.2 b";

#[test]
fn ordinal_cumulative_logit_with_a_random_intercept() {
    let (engine, tables) = run_engine(&format!(
        "{ORDINAL}GENLINMIXED /DATA_STRUCTURE SUBJECTS=school /FIELDS TARGET=grade\n\
         /FIXED EFFECTS=x arm /RANDOM USE_INTERCEPT=TRUE SUBJECTS=school SOLUTION=TRUE\n\
         /BUILD_OPTIONS PCONVERGE=1E-10 /EMMEANS TABLES=arm\n\
         /SAVE PREDICTED_VALUES(cat) PREDICTED_PROBABILITY(p) CONFIDENCE_INTERVALS(ci)."
    ));
    let summary = table(&tables, "Model Summary");
    assert_eq!(summary.rows[1][1], Cell::Text("Ordinal Multinomial".into()));
    assert_eq!(summary.rows[2][1], Cell::Text("Cumulative logit".into()));
    estimates(
        &tables,
        &[
            (
                "Threshold [grade = 1]",
                -0.58776380294061,
                0.533098281831191,
            ),
            ("Threshold [grade = 2]", 1.06033641336495, 0.521174506507039),
            ("Threshold [grade = 3]", 2.6578055891352, 0.58592050607979),
            ("x", 0.75407792622702, 0.17202636614446),
            ("[arm=1]", -0.354633119173736, 0.393631383763362),
        ],
    );
    let cov = "Estimates of Covariance Parameters";
    close(
        nth(&tables, cov, 0, "Estimate"),
        0.42636059936065,
        "variance",
    );
    close(
        nth(&tables, cov, 0, "Std. Error"),
        0.386326958845806,
        "its se",
    );
    let ic = "Information Criteria";
    close(nth(&tables, ic, 0, "Value"), 1094.12311053564, "-2 RLPL");
    // the thresholds are not tested
    let tests = "Type III Tests of Fixed Effects";
    assert_eq!(table(&tables, tests).rows.len(), 2);
    close(value(&tables, tests, "x", "F"), 19.2150900989586, "F x");
    close(
        value(&tables, tests, "arm", "F"),
        0.811669356307248,
        "F arm",
    );
    close(value(&tables, tests, "arm", "Denominator df"), 91.0, "df");
    let random = "Estimates of Random Effects";
    close(
        nth(&tables, random, 0, "Estimate"),
        -0.122337700299239,
        "school 1",
    );
    close(
        nth(&tables, random, 1, "Estimate"),
        0.489554441980363,
        "school 2",
    );
    // cases 1 and 5: cumulative probabilities and their intervals
    let want = [
        (
            0,
            [0.13644073151133, 0.45089083708081, 0.802246907189807],
            [0.0474251772052016, 0.221958280035495, 0.576075607924224],
            [0.333959884685866, 0.702691306602422, 0.923727915591091],
        ),
        (
            4,
            [0.211264910214878, 0.581949771332975, 0.873055786163034],
            [0.0767435598967738, 0.316458426182763, 0.680989212648156],
            [0.463266857753701, 0.807159940636676, 0.956817688140464],
        ),
    ];
    for (case, cum, lo, hi) in want {
        for j in 0..3 {
            close(saved(&engine, &format!("p_{}", j + 1), case), cum[j], "p");
            close(
                saved(&engine, &format!("ci_Lower_{}", j + 1), case),
                lo[j],
                "lo",
            );
            close(
                saved(&engine, &format!("ci_Upper_{}", j + 1), case),
                hi[j],
                "hi",
            );
        }
        assert_eq!(saved(&engine, "p_4", case), 1.0);
        assert!(engine.dataset().unwrap().variable("ci_Lower_4").is_err());
    }
    // case 1: 0.136, 0.314, 0.351, 0.198, so grade 3; case 5 has grade 2 most likely
    assert_eq!(saved(&engine, "cat", 0), 3.0);
    assert_eq!(saved(&engine, "cat", 4), 2.0);
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("EMMEANS is ignored"))
    );
}

const CLOGLOG: [(&str, f64, f64); 5] = [
    (
        "Threshold [grade = 1]",
        -0.919828581621173,
        0.402350618887837,
    ),
    (
        "Threshold [grade = 2]",
        0.433671402308107,
        0.339906143073284,
    ),
    ("Threshold [grade = 3]", 1.54472551694959, 0.359306384879572),
    ("x", 0.553837255355936, 0.117163299411195),
    ("[arm=1]", -0.243114142000935, 0.265697482637268),
];

/// The variance, its standard error and the -2 restricted log pseudo likelihood.
const CLOGLOG_S2: (f64, f64, f64) = (0.256605185135404, 0.208357204550456, 859.924475023831);

#[test]
fn ordinal_complementary_log_log() {
    let tables = run(&format!(
        "{ORDINAL}GENLINMIXED /DATA_STRUCTURE SUBJECTS=school /FIELDS TARGET=grade\n\
         /TARGET_OPTIONS DISTRIBUTION=MULTINOMIAL LINK=CLOGLOG\n\
         /FIXED EFFECTS=x arm /RANDOM USE_INTERCEPT=TRUE SUBJECTS=school\n\
         /BUILD_OPTIONS PCONVERGE=1E-10."
    ));
    let summary = table(&tables, "Model Summary");
    assert_eq!(
        summary.rows[2][1],
        Cell::Text("Cumulative complementary log-log".into())
    );
    estimates(&tables, &CLOGLOG);
    let cov = "Estimates of Covariance Parameters";
    close(nth(&tables, cov, 0, "Estimate"), CLOGLOG_S2.0, "variance");
    close(nth(&tables, cov, 0, "Std. Error"), CLOGLOG_S2.1, "its se");
    close(
        nth(&tables, "Information Criteria", 0, "Value"),
        CLOGLOG_S2.2,
        "-2 RLPL",
    );
}

#[test]
fn nominal_generalized_logit_with_a_random_intercept_per_category() {
    let (engine, tables) = run_engine(&format!(
        "{NOMINAL}GENLINMIXED /DATA_STRUCTURE SUBJECTS=store /FIELDS TARGET=choice\n\
         /FIXED EFFECTS=x2 /RANDOM USE_INTERCEPT=TRUE SUBJECTS=store SOLUTION=TRUE\n\
         /BUILD_OPTIONS PCONVERGE=1E-10\n\
         /SAVE PREDICTED_VALUES(cat) PREDICTED_PROBABILITY(p) CONFIDENCE(conf)\n\
         CONFIDENCE_INTERVALS(ci)."
    ));
    let summary = table(&tables, "Model Summary");
    assert_eq!(summary.rows[1][1], Cell::Text("Nominal Multinomial".into()));
    assert_eq!(summary.rows[2][1], Cell::Text("Generalized logit".into()));
    // c, the last value, is the reference
    estimates(
        &tables,
        &[
            (
                "choice = a: Intercept",
                0.237465565007071,
                0.490491914334931,
            ),
            ("choice = a: x2", -0.442312749892767, 0.203350584274511),
            (
                "choice = b: Intercept",
                0.459763729591169,
                0.511742251825917,
            ),
            ("choice = b: x2", -0.761038264368251, 0.240942561749377),
        ],
    );
    let cov = "Estimates of Covariance Parameters";
    close(
        nth(&tables, cov, 0, "Estimate"),
        0.252117835731447,
        "variance",
    );
    close(
        nth(&tables, cov, 0, "Std. Error"),
        0.317370637487149,
        "its se",
    );
    close(
        nth(&tables, "Information Criteria", 0, "Value"),
        910.386435717094,
        "-2 RLPL",
    );
    let tests = "Type III Tests of Fixed Effects";
    close(
        value(&tables, tests, "Intercept", "F"),
        0.412363033319602,
        "F",
    );
    close(value(&tables, tests, "x2", "F"), 5.72323989929041, "F x2");
    close(value(&tables, tests, "x2", "Numerator df"), 2.0, "df1");
    close(value(&tables, tests, "x2", "Denominator df"), 116.0, "df2");
    let random = "Estimates of Random Effects";
    close(
        nth(&tables, random, 0, "Estimate"),
        -0.0771011789070554,
        "a",
    );
    close(nth(&tables, random, 1, "Estimate"), 0.471811446809093, "b");
    // cases 1 and 7: the probabilities of a, b and c with their intervals
    let want = [
        (
            0,
            [0.207255531119361, 0.183594924153139, 0.609149544727501],
            [0.0477019314945132, 0.0259501369087161, 0.425196634398896],
            [0.366809130744209, 0.341239711397561, 0.793102455056105],
        ),
        (
            6,
            [0.257124194687875, 0.430862750339355, 0.312013054972771],
            [0.058650033788472, 0.187245323532977, 0.133541547343887],
            [0.455598355587277, 0.674480177145732, 0.490484562601654],
        ),
    ];
    for (case, p, lo, hi) in want {
        for j in 0..3 {
            close(saved(&engine, &format!("p_{}", j + 1), case), p[j], "p");
            close(
                saved(&engine, &format!("ci_Lower_{}", j + 1), case),
                lo[j],
                "lo",
            );
            close(
                saved(&engine, &format!("ci_Upper_{}", j + 1), case),
                hi[j],
                "hi",
            );
        }
        close(
            saved(&engine, "conf", case),
            p[0].max(p[1]).max(p[2]),
            "conf",
        );
    }
    let category = |case: usize| match engine.dataset().unwrap().variable("cat").unwrap().values() {
        statscraft_data::Values::String(v) => v.get(case).trim_end().to_string(),
        _ => panic!("a string field"),
    };
    assert_eq!(category(0), "c");
    assert_eq!(category(6), "b");
}

#[test]
fn without_group_differences_the_fit_is_plum_and_nomreg() {
    // every group has the same cases, so the predicted random effects are 0 and the fixed
    // effects are the maximum likelihood estimates of the model without them
    let ord = copies(
        "DATA LIST FREE /school arm x grade.",
        SAME_ORDINAL,
        "VARIABLE LEVEL grade arm (ORDINAL).\n",
    );
    let tables = run(&format!(
        "{ord}GENLINMIXED /DATA_STRUCTURE SUBJECTS=school /FIELDS TARGET=grade\n\
         /FIXED EFFECTS=x arm /RANDOM USE_INTERCEPT=TRUE SUBJECTS=school\n\
         /BUILD_OPTIONS PCONVERGE=1E-10.\n\
         PLUM grade BY arm WITH x /PRINT=PARAMETER."
    ));
    let plum = &table(&tables, "Parameter Estimates").rows;
    let fixed = &table(&tables, "Estimates of Fixed Effects").rows;
    for row in 0..5 {
        let (Cell::Number(a), Cell::Number(b)) = (&fixed[row][1], &plum[row][2]) else {
            panic!("row {row}");
        };
        assert!((a - b).abs() < 1e-6, "row {row}: {a} vs {b}");
    }
    let nom = copies(
        "DATA LIST FREE /store x2 (F8.1) choice (A1).",
        SAME_NOMINAL,
        "",
    );
    let tables = run(&format!(
        "{nom}GENLINMIXED /DATA_STRUCTURE SUBJECTS=store /FIELDS TARGET=choice\n\
         /FIXED EFFECTS=x2 /RANDOM USE_INTERCEPT=TRUE SUBJECTS=store\n\
         /BUILD_OPTIONS PCONVERGE=1E-10.\n\
         NOMREG choice WITH x2 /PRINT=PARAMETER."
    ));
    let nomreg = &table(&tables, "Parameter Estimates").rows;
    let fixed = &table(&tables, "Estimates of Fixed Effects").rows;
    // for the canonical logit the expected information is the observed one, so the standard
    // errors agree too while the variance is near 0
    for row in 0..4 {
        for (ours, theirs) in [(1, 2), (2, 3)] {
            let (Cell::Number(a), Cell::Number(b)) = (&fixed[row][ours], &nomreg[row][theirs])
            else {
                panic!("row {row}");
            };
            assert!(
                (a - b).abs() < 1e-4 * b.abs().max(1.0),
                "row {row}: {a} vs {b}"
            );
        }
    }
}

#[test]
fn pearson_residual_of_events_and_trials_is_on_the_proportion_scale() {
    // 8 groups of 5 rows drawn once in R (seed 20261118): a covariate x, m trials and r events
    // from a logistic model with a group intercept. The expected numbers come from a separate
    // R program for this check: restricted pseudo likelihood iterated to a relative change of
    // the group variance below 1e-11, then (r/m - mu) / sqrt(mu (1 - mu) / m). On the counts,
    // (r - m mu) / sqrt(mu (1 - mu)), the first residual would be 0.0526968 instead.
    let (engine, _) = run_engine(
        "DATA LIST FREE /grp x r m.
BEGIN DATA
1 1.9 5 6 1 2.5 6 7 1 3.4 13 14 1 1.4 11 13 1 1.3 8 9 2 1 3 8 2 2.2 4 8 2 0.9 6 11
2 3.4 7 14 2 2.3 10 15 3 3.5 7 7 3 3.8 13 15 3 2.6 6 8 3 3.7 10 12 3 3.1 10 11
4 1.5 3 9 4 2.4 8 13 4 3.7 10 10 4 3.8 6 8 4 0.8 2 7 5 2.7 5 9 5 1.2 5 13 5 3 9 13
5 2.5 4 9 5 3.1 11 14 6 0.9 2 5 6 3 7 14 6 3.6 3 5 6 1.5 5 7 6 2.6 5 7 7 3 1 7
7 3 4 9 7 2.5 5 11 7 0.8 4 14 7 1.2 2 14 8 2.1 4 5 8 2.9 9 11 8 1.6 11 14 8 0.2 3 6
8 3.6 5 7
END DATA.
GENLINMIXED /DATA_STRUCTURE SUBJECTS=grp /FIELDS TARGET=r TRIALS=FIELD(m)
 /TARGET_OPTIONS DISTRIBUTION=BINOMIAL LINK=LOGIT /FIXED EFFECTS=x
 /RANDOM USE_INTERCEPT=TRUE SUBJECTS=grp /BUILD_OPTIONS PCONVERGE=1E-12
 /SAVE PREDICTED_VALUES PEARSON_RESIDUALS.",
    );
    // case, predicted events, Pearson residual
    let want = [
        (0, 4.9802069384143, 0.021513391483724),
        (1, 6.0456041888311, -0.050230747136051),
        (16, 8.0404526267228, -0.023097082892074),
        (39, 5.8822038301413, -0.9102624246984),
    ];
    for (case, events, r) in want {
        close(saved(&engine, "PredictedValue", case), events, "predicted");
        close(
            saved(&engine, "PearsonResidual", case),
            r,
            "Pearson residual",
        );
    }
}

#[test]
fn a_model_with_fixed_effects_only_is_a_generalized_linear_model() {
    // R: glm(I(cured == 0) ~ dose + relevel(factor(arm), "2"), binomial) with epsilon 1e-14, the
    // t tests on n - p = 93 degrees of freedom
    let tables = run(&format!(
        "{BINARY}GENLINMIXED /FIELDS TARGET=cured\n/FIXED EFFECTS=dose arm /BUILD_OPTIONS PCONVERGE=1E-10."
    ));
    let fixed = "Estimates of Fixed Effects";
    for (row, b, se, t, sig) in [
        (
            "Intercept",
            -0.0250061190935,
            0.625059604912,
            -0.0400059752653,
            0.9681741208815,
        ),
        (
            "dose",
            -0.3076394568578,
            0.197113647426,
            -1.5607212431758,
            0.1219861701231,
        ),
        (
            "[arm=1]",
            0.8714343766572,
            0.438794326699,
            1.9859745754077,
            0.0499804797509,
        ),
    ] {
        close(value(&tables, fixed, row, "Estimate"), b, row);
        close(value(&tables, fixed, row, "Std. Error"), se, row);
        close(value(&tables, fixed, row, "t"), t, row);
        close(value(&tables, fixed, row, "Sig."), sig, row);
        close(value(&tables, fixed, row, "df"), 93.0, row);
    }
    close(
        nth(&tables, fixed, 2, "Lower Bound"),
        7.58065738209e-5,
        "lower",
    );
    close(
        nth(&tables, fixed, 2, "Upper Bound"),
        1.7427929467405,
        "upper",
    );
    let tests = "Type III Tests of Fixed Effects";
    close(
        value(&tables, tests, "arm", "F"),
        1.9859745754077_f64.powi(2),
        "F of arm",
    );
    // the scale of a binomial model is 1: no covariance parameter, so no such table
    assert!(
        tables
            .iter()
            .all(|t| t.title != "Estimates of Covariance Parameters")
    );
    // a normal target: lm() with the residual variance on n - p degrees of freedom
    let tables = run(&format!(
        "{COUNTS}GENLINMIXED /FIELDS TARGET=score\n/FIXED EFFECTS=treat time /BUILD_OPTIONS PCONVERGE=1E-10."
    ));
    for (row, b, se) in [
        ("Intercept", 10.478880952380937, 0.483183605105),
        ("[treat=1]", 0.182333333333, 0.474779770899),
        ("time", 1.519571428571, 0.695006419582),
    ] {
        close(value(&tables, fixed, row, "Estimate"), b, row);
        close(value(&tables, fixed, row, "Std. Error"), se, row);
        close(value(&tables, fixed, row, "df"), 57.0, row);
    }
    let covariance = table(&tables, "Estimates of Covariance Parameters");
    assert_eq!(covariance.rows.len(), 1);
    close(
        nth(&tables, "Estimates of Covariance Parameters", 0, "Estimate"),
        3.381237462824,
        "residual",
    );
}

// INPUTS_CATEGORY_ORDER sorts the levels of a factor, the last one the reference: DESCENDING
// makes arm 1 the reference. R (lab/oracles/doc-genlinmixed-1/inputs_order.R): glm(I(cured ==
// 0) ~ dose + relevel(factor(arm), "1"), binomial). DATA keeps the order met, which in this file
// is 1 then 2, so arm 2 stays the reference as with ASCENDING (the test above).
#[test]
fn inputs_category_order_picks_the_reference_level_of_a_factor() {
    let fit_after = |before: &str, order: &str| {
        run(&format!(
            "{BINARY}{before}GENLINMIXED /FIELDS TARGET=cured\n/FIXED EFFECTS=dose arm\n\
             /BUILD_OPTIONS PCONVERGE=1E-10 INPUTS_CATEGORY_ORDER={order}."
        ))
    };
    let fit = |order: &str| fit_after("", order);
    let fixed = "Estimates of Fixed Effects";
    let tables = fit("DESCENDING");
    for (row, b, se) in [
        ("Intercept", 0.8464282575637, 0.6621090148633),
        ("dose", -0.3076394568578, 0.1971136474261),
        ("[arm=2]", -0.8714343766572, 0.4387943266989),
    ] {
        close(value(&tables, fixed, row, "Estimate"), b, row);
        close(value(&tables, fixed, row, "Std. Error"), se, row);
    }
    // DATA follows the order the cases meet the levels: with arm 2 first, 1 comes last and is
    // the reference, which ASCENDING never makes it; in file order (1 first) it is 2 again
    let tables = fit_after("SORT CASES BY arm (D).\n", "DATA");
    close(
        value(&tables, fixed, "[arm=2]", "Estimate"),
        -0.8714343766572,
        "data order, arm 2 first",
    );
    let tables = fit("DATA");
    close(
        value(&tables, fixed, "[arm=1]", "Estimate"),
        0.8714343766572,
        "data order, arm 1 first",
    );
}

#[test]
fn a_nominal_target_with_fixed_effects_only_is_the_multinomial_logit() {
    // R: nnet::multinom, the last category (c) as the reference; its optimizer is good to
    // about 1e-6, so these agree to 1e-5
    let tables = run(&format!(
        "{NOMINAL}GENLINMIXED /FIELDS TARGET=choice\n/FIXED EFFECTS=x2 /BUILD_OPTIONS PCONVERGE=1E-10."
    ));
    let fixed = "Estimates of Fixed Effects";
    for (row, b, se) in [
        ("choice = a: Intercept", 0.197608165, 0.4632699355),
        ("choice = a: x2", -0.4221423171, 0.2004291782),
        ("choice = b: Intercept", 0.432773240, 0.4826063795),
        ("choice = b: x2", -0.7362171148, 0.2374469122),
    ] {
        let near = |got: f64, want: f64| (got - want).abs() < 1e-5;
        let (got_b, got_se) = (
            value(&tables, fixed, row, "Estimate"),
            value(&tables, fixed, row, "Std. Error"),
        );
        assert!(near(got_b, b), "{row}: {got_b} vs {b}");
        assert!(near(got_se, se), "{row}: {got_se} vs {se}");
        close(value(&tables, fixed, row, "df"), 116.0, row);
    }
}

#[test]
fn the_normal_target_equals_lmer_and_the_pseudo_likelihood_fits_stay_near_glmer() {
    let lmer = |tables: &[Table], want: &[(&str, f64, f64)], variances: [f64; 2], deviance: f64| {
        let fixed = "Estimates of Fixed Effects";
        for (name, b, se) in want {
            let tolerance = |x: f64| 1e-5 * x.abs().max(1.0);
            let got = value(tables, fixed, name, "Estimate");
            assert!((got - b).abs() < tolerance(*b), "{name}: {got} vs {b}");
            let got = value(tables, fixed, name, "Std. Error");
            assert!(
                (got - se).abs() < tolerance(*se),
                "{name} se: {got} vs {se}"
            );
        }
        let cov = "Estimates of Covariance Parameters";
        for (i, want) in variances.into_iter().enumerate() {
            let got = nth(tables, cov, i, "Estimate");
            assert!(
                (got - want).abs() < 1e-5 * want,
                "variance {i}: {got} vs {want}"
            );
        }
        let got = value(
            tables,
            "Information Criteria",
            "-2 Restricted Log Pseudo",
            "Value",
        );
        assert!(
            (got - deviance).abs() < 1e-5 * deviance,
            "-2 REML: {got} vs {deviance}"
        );
    };
    let normal = run(&format!(
        "{COUNTS}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person /FIELDS TARGET=score\n\
         /FIXED EFFECTS=treat time /RANDOM USE_INTERCEPT=TRUE SUBJECTS=person\n\
         /BUILD_OPTIONS DF_METHOD=SATTERTHWAITE."
    ));
    // the residual variance, then the person variance (lmer prints them the other way round)
    lmer(
        &normal,
        &[
            ("Intercept", 10.4788809524, 0.8001427173),
            ("[treat=1", 0.1823333333, 1.1006445141),
            ("time", 1.5195714286, 0.3715868395),
        ],
        [0.966537455036, 2.867456290464],
        192.0383080264,
    );
    // within 15 percent of glmer's Laplace fit
    let near = |got: f64, want: f64, what: &str| {
        assert!(
            (got - want).abs() <= 0.15 * want.abs(),
            "{what}: {got} vs glmer {want}"
        );
    };
    let binary = run(&format!(
        "{BINARY}GENLINMIXED /DATA_STRUCTURE SUBJECTS=clinic /FIELDS TARGET=cured\n\
         /FIXED EFFECTS=dose arm /RANDOM USE_INTERCEPT=TRUE SUBJECTS=clinic\n\
         /BUILD_OPTIONS PCONVERGE=1E-10."
    ));
    let fixed = "Estimates of Fixed Effects";
    near(
        value(&binary, fixed, "Intercept", "Estimate"),
        -0.144155307901,
        "binary intercept",
    );
    near(
        value(&binary, fixed, "dose", "Estimate"),
        -0.322110255456,
        "binary dose",
    );
    near(
        value(&binary, fixed, "[arm=1", "Estimate"),
        1.033344262680,
        "binary arm",
    );
    near(
        nth(&binary, "Estimates of Covariance Parameters", 0, "Estimate"),
        0.938079293851,
        "clinic variance",
    );
    let poisson = run(&format!(
        "{COUNTS}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person /FIELDS TARGET=visits\n\
         /TARGET_OPTIONS DISTRIBUTION=POISSON /FIXED EFFECTS=treat time\n\
         /RANDOM EFFECTS=time USE_INTERCEPT=TRUE SUBJECTS=person COVARIANCE_TYPE=UNSTRUCTURED\n\
         /BUILD_OPTIONS PCONVERGE=1E-10."
    ));
    near(
        value(&poisson, fixed, "Intercept", "Estimate"),
        0.383796914461,
        "poisson intercept",
    );
    near(
        value(&poisson, fixed, "[treat=1", "Estimate"),
        0.229678397268,
        "poisson treat",
    );
    near(
        value(&poisson, fixed, "time", "Estimate"),
        0.722802506927,
        "poisson time",
    );
}

// A27: six identical clusters of four cases (lab/oracles/glmm-boundary/glm.R). The working
// responses of the pseudo likelihood are the same in every cluster, so the REML variance of
// the cluster intercept is 0 (the likelihood only falls from the start; glmmPQL's optimizer
// gets 2E-13), and the fit is the Poisson regression: glm() gives the intercept 0.189335767943
// (SE 0.3035219423550) and the slope 0.471889448890 (SE 0.0942104102413). The variance stays
// at the bound 0 instead of stopping a hair above it with a warning that no step improved;
// the only warning names it as redundant, without a standard error.
#[test]
fn a_variance_at_its_bound_is_found_and_not_a_warning() {
    let data = "DATA LIST FREE /c x y.\nBEGIN DATA\n\
        1 1 2 1 2 3 1 3 5 1 4 8  2 1 2 2 2 3 2 3 5 2 4 8  3 1 2 3 2 3 3 3 5 3 4 8\n\
        4 1 2 4 2 3 4 3 5 4 4 8  5 1 2 5 2 3 5 3 5 5 4 8  6 1 2 6 2 3 6 3 5 6 4 8\n\
        END DATA.\nVARIABLE LEVEL x y (SCALE).\n";
    let (engine, t) = run_engine(&format!(
        "{data}GENLINMIXED /DATA_STRUCTURE SUBJECTS=c /FIELDS TARGET=y\n\
         /TARGET_OPTIONS DISTRIBUTION=POISSON LINK=LOG /FIXED EFFECTS=x\n\
         /RANDOM USE_INTERCEPT=TRUE SUBJECTS=c."
    ));
    estimates(
        &t,
        &[
            ("Intercept", 0.189335767943, 0.3035219423550),
            ("x", 0.471889448890, 0.0942104102413),
        ],
    );
    let cov = table(&t, "Estimates of Covariance Parameters");
    assert_eq!(cov.rows[0][2], Cell::Number(0.0), "{:?}", cov.rows);
    let warnings = engine.warnings();
    assert!(
        warnings.len() == 1 && warnings[0].contains("Intercept [subject = c] is at the bound 0"),
        "{warnings:?}"
    );
}

// GENLINMIXED-1: the exact-fit check of the start belongs to a linear model only. y = 1 + x is
// no exact fit on the log scale; the three groups are identical, so the random intercept
// variance is 0 and the fit is the Poisson regression of glm() (lab/oracles/glmm-data).
#[test]
fn a_target_linear_in_x_is_no_exact_fit_on_the_log_scale() {
    let tables = run("DATA LIST FREE / grp x y.\nBEGIN DATA\n\
        1 1 2 1 2 3 1 3 4 2 1 2 2 2 3 2 3 4 3 1 2 3 2 3 3 3 4\nEND DATA.\n\
        VARIABLE LEVEL x (SCALE).\n\
        GENLINMIXED /DATA_STRUCTURE SUBJECTS=grp /FIELDS TARGET=y\n\
        /TARGET_OPTIONS DISTRIBUTION=POISSON LINK=LOG /FIXED EFFECTS=x\n\
        /RANDOM USE_INTERCEPT=TRUE SUBJECTS=grp.");
    estimates(
        &tables,
        &[
            ("Intercept", 0.381093215956262, 0.572249634357949),
            ("x", 0.339707900936054, 0.242513127956758),
        ],
    );
}

// GENLINMIXED-2: without RANDOM or REPEATED_MEASURES the robust covariance still sums over the
// subjects of DATA_STRUCTURE (four of four cases), not over single cases: SEs sqrt(2) and 2,
// F 25 (lab/oracles/glmm-data; by case they would be 0.707 and 1, F 100).
#[test]
fn the_robust_covariance_sums_over_the_data_structure_subjects() {
    let tables = run("DATA LIST FREE / grp x y.\nBEGIN DATA\n\
        1 0 10 1 0 10 1 0 10 1 0 10 2 0 14 2 0 14 2 0 14 2 0 14\n\
        3 1 20 3 1 20 3 1 20 3 1 20 4 1 24 4 1 24 4 1 24 4 1 24\nEND DATA.\n\
        GENLINMIXED /DATA_STRUCTURE SUBJECTS=grp /FIELDS TARGET=y\n\
        /TARGET_OPTIONS DISTRIBUTION=NORMAL LINK=IDENTITY /FIXED EFFECTS=x\n\
        /BUILD_OPTIONS COVB=ROBUST.");
    estimates(
        &tables,
        &[
            ("Intercept", 22.0, std::f64::consts::SQRT_2),
            ("[x=0", -10.0, 2.0),
        ],
    );
    close(
        value(&tables, "Type III Tests of Fixed Effects", "x", "F"),
        25.0,
        "F of x",
    );
}

// GENLINMIXED-3: the categories of the target come from the cases the model uses. The case with
// y = 2 is left out (a missing x, then a frequency weight of 0), so y has two values and is a
// BINOMIAL target, also without DISTRIBUTION. With no random variance (the two groups are
// mirror images) the fit is the logit model of three cells of two cases with one event each:
// all estimates 0, SEs sqrt(1 / (2 * 0.25)) for the intercept and sqrt(2) times that for a
// difference.
#[test]
fn target_categories_come_from_the_cases_used() {
    let cases = "1 1 0 1 1 2 1 1 1 3 0 1 2 1 1 1 2 2 0 1 2 3 1 1 3 . 2 1";
    for (weighted, distribution) in [
        (false, "/TARGET_OPTIONS DISTRIBUTION=BINOMIAL LINK=LOGIT"),
        (false, ""),
        (true, ""),
    ] {
        // with WEIGHT BY w one more case of y = 2 has the weight 0
        let (more, weight) = if weighted {
            (" 3 1 2 0", "WEIGHT BY w.\n")
        } else {
            ("", "")
        };
        let data = format!("DATA LIST FREE / grp x y w.\nBEGIN DATA\n{cases}{more}\nEND DATA.\n");
        let tables = run(&format!(
            "{data}{weight}GENLINMIXED /DATA_STRUCTURE SUBJECTS=grp /FIELDS TARGET=y {distribution}\n\
             /FIXED EFFECTS=x /RANDOM USE_INTERCEPT=TRUE SUBJECTS=grp."
        ));
        assert!(
            table(&tables, "Model Summary").rows[1][1] == Cell::Text("Binomial".into()),
            "{:?}",
            table(&tables, "Model Summary").rows
        );
        estimates(
            &tables,
            &[
                ("Intercept", 0.0, std::f64::consts::SQRT_2),
                ("[x=1", 0.0, 2.0),
            ],
        );
    }
}

#[test]
fn emmeans_say_why_their_degrees_of_freedom_are_empty() {
    // Two subjects with an unstructured 2 x 2 covariance and Satterthwaite's df: the Hessian of
    // the covariance parameters is not positive definite, so the df, intervals and Sig. of
    // EMMEANS are empty and a warning names that reason for EMMEANS. The means are the group
    // means by hand: (2.7 + 6.1) / 2 = 4.4 and (5.3 + 4.0) / 2 = 4.65.
    let (commands, errors) = parse(
        "DATA LIST FREE /y g s.
BEGIN DATA
2.7 1 1  5.3 2 1  6.1 1 2  4.0 2 2
END DATA.
GENLINMIXED /DATA_STRUCTURE SUBJECTS=s REPEATED_MEASURES=g COVARIANCE_TYPE=UNSTRUCTURED
  /FIELDS TARGET=y /FIXED EFFECTS=g /BUILD_OPTIONS DF_METHOD=SATTERTHWAITE
  /EMMEANS TABLES=g COMPARE=g CONTRAST=PAIRWISE.",
    );
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables.extend(engine.execute(&command.command).expect("runs"));
    }
    let means = table(&tables, "Estimated Marginal Means: g");
    for (row, want) in means.rows.iter().zip([4.4, 4.65]) {
        assert!(
            matches!(row[1], Cell::Number(m) if (m - want).abs() < 1e-6),
            "{row:?}"
        );
        assert!(row[3..].iter().all(|c| matches!(c, Cell::Empty)), "{row:?}");
    }
    let contrasts = table(&tables, "Contrast Estimates: g");
    assert!(
        matches!(contrasts.rows[0][5], Cell::Empty),
        "{:?}",
        contrasts.rows[0]
    );
    assert!(
        engine.warnings().iter().any(|w| w.contains(
            "GENLINMIXED: EMMEANS for y: the Hessian of the covariance parameters is not positive definite"
        )),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn saved_intervals_say_why_they_are_empty() {
    // A nominal target whose only covariance parameter, the random intercept's variance, ends
    // at the bound 0, with Satterthwaite's df: the df of the predictions are not defined, so the
    // saved intervals are empty, and a warning now names the reason for SAVE. At variance 0 the
    // probabilities are those of the plain multinomial logit model with the last value as
    // reference, at its exact maximum (lab/oracles/og4-genlinmixed-bound: gradient 2E-16).
    let (engine, _) = run_engine(
        "DATA LIST FREE /c x s.
BEGIN DATA
1 0.3 1  2 1.1 1  3 0.8 1  1 1.9 1  2 0.2 2  3 1.4 2  2 0.7 2  1 1.2 2
3 0.5 3  1 1.6 3  2 0.9 3  3 1.3 3  1 0.4 4  2 1.8 4  3 1.0 4  2 0.6 4
END DATA.
GENLINMIXED /DATA_STRUCTURE SUBJECTS=s /FIELDS TARGET=c
  /TARGET_OPTIONS DISTRIBUTION=MULTINOMIAL
  /FIXED EFFECTS=x /RANDOM USE_INTERCEPT=TRUE SUBJECTS=s
  /BUILD_OPTIONS DF_METHOD=SATTERTHWAITE
  /SAVE PREDICTED_PROBABILITY(p) CONFIDENCE_INTERVALS(ci).",
    );
    for (case, p) in [
        (0, [0.233265813636953, 0.473991891743836, 0.292742294619211]),
        (3, [0.424342568938143, 0.249779780125442, 0.325877650936414]),
    ] {
        for (j, want) in p.iter().enumerate() {
            close_to(
                saved(&engine, &format!("p_{}", j + 1), case),
                *want,
                1e-9,
                "p",
            );
            let data = engine.dataset().unwrap();
            for side in ["Lower", "Upper"] {
                let name = format!("ci_{side}_{}", j + 1);
                match data.variable(&name).unwrap().values() {
                    statscraft_data::Values::Numeric(v) => {
                        assert_eq!(v.get(case), None, "{name} of case {case}")
                    }
                    _ => panic!("{name} is a string"),
                }
            }
        }
    }
    assert!(
        engine.warnings().iter().any(|w| w
            .contains("GENLINMIXED: SAVE CONFIDENCE_INTERVALS for c: ")
            && w.ends_with("; the confidence intervals that need them are empty")),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn a_variance_held_at_its_bound_leaves_the_df_empty_with_a_note() {
    // The data of the test above: the only covariance parameter is held at the bound 0, so
    // Satterthwaite's df have no estimated covariance parameter to come from. The df of the
    // fixed effects are empty, the tables say why in a note, and the bound warning says the
    // same instead of claiming df. At variance 0 the estimates and standard errors are those of
    // the plain multinomial logit model at its exact maximum, standard errors from the inverse
    // of its Hessian (lab/oracles/og4-genlinmixed-bound). The standard errors get 1E-7: the
    // engine's are within about 1.5E-8 of that inverse.
    let (engine, tables) = run_engine(
        "DATA LIST FREE /c x s.
BEGIN DATA
1 0.3 1  2 1.1 1  3 0.8 1  1 1.9 1  2 0.2 2  3 1.4 2  2 0.7 2  1 1.2 2
3 0.5 3  1 1.6 3  2 0.9 3  3 1.3 3  1 0.4 4  2 1.8 4  3 1.0 4  2 0.6 4
END DATA.
GENLINMIXED /DATA_STRUCTURE SUBJECTS=s /FIELDS TARGET=c
  /TARGET_OPTIONS DISTRIBUTION=MULTINOMIAL
  /FIXED EFFECTS=x /RANDOM USE_INTERCEPT=TRUE SUBJECTS=s
  /BUILD_OPTIONS DF_METHOD=SATTERTHWAITE.",
    );
    let fixed = "Estimates of Fixed Effects";
    for (name, b, se) in [
        ("c = 1: Intercept", -0.319201506071055, 1.43918267478881),
        ("c = 1: x", 0.306958196659437, 1.24253751383599),
        ("c = 2: Intercept", 0.622117513632999, 1.30293510692505),
        ("c = 2: x", -0.467399931851511, 1.21882862400347),
    ] {
        close_to(value(&tables, fixed, name, "Estimate"), b, 1e-9, name);
        close_to(value(&tables, fixed, name, "Std. Error"), se, 1e-7, name);
    }
    let note = "every covariance parameter is held at its bound 0, which leaves none estimated";
    for title in [
        "Estimates of Fixed Effects",
        "Type III Tests of Fixed Effects",
    ] {
        let t = table(&tables, title);
        let df = t
            .column_titles()
            .iter()
            .position(|h| h == "df" || h == "Denominator df")
            .expect("a df column");
        assert!(t.rows.iter().all(|r| r[df] == Cell::Empty), "{title}");
        assert!(
            t.caption.as_deref().is_some_and(|c| c.contains(note)),
            "{title}: {:?}",
            t.caption
        );
    }
    assert!(
        engine.warnings().iter().any(|w| w.contains(
            "is at the bound 0 (redundant): no standard error, Wald test or confidence interval. It is held there; with no covariance parameter left to estimate, Satterthwaite's degrees of freedom are empty"
        )),
        "{:?}",
        engine.warnings()
    );
}

/// Each GROUPING combination's block covers only the levels and random effect columns its own
/// cases have, so a level one combination lacks takes no parameter there (it would enter
/// nothing and stop the fit). Each grouped fit is compared with an ungrouped fit of the same
/// model: with every person at one site, DIAGONAL grouped by site where site 2 has no visit 4 is
/// DIAGONAL over the seven site by visit levels; AR1 grouped by its own repeated field has
/// blocks of one level, a variance each, so it is DIAGONAL over visit; and a random effect of
/// site grouped by site is the ungrouped DIAGONAL over the site columns, which is also the
/// person intercept with a variance per site checked above (-2 REPL 614.700885914).
#[test]
fn a_grouping_combination_covers_only_its_own_levels() {
    let g = grouping();
    let fit = |extra: &str, structure: &str, random: &str| {
        run(&format!(
            "{g}{extra}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person {structure}\n\
             /FIELDS TARGET=y /FIXED EFFECTS=arm dose {random}/BUILD_OPTIONS PCONVERGE=1E-10."
        ))
    };
    let lacking = "SELECT IF NOT (site = 2 AND visit = 4).\n";
    let pairs = [
        (
            fit(
                lacking,
                "REPEATED_MEASURES=visit GROUPING=site COVARIANCE_TYPE=DIAGONAL",
                "",
            ),
            fit(
                lacking,
                "REPEATED_MEASURES=site*visit COVARIANCE_TYPE=DIAGONAL",
                "",
            ),
            7,
        ),
        (
            fit(
                "",
                "REPEATED_MEASURES=visit GROUPING=visit COVARIANCE_TYPE=AR1",
                "",
            ),
            fit("", "REPEATED_MEASURES=visit COVARIANCE_TYPE=DIAGONAL", ""),
            4,
        ),
        (
            fit(
                "",
                "",
                "/RANDOM EFFECTS=site USE_INTERCEPT=FALSE SUBJECTS=person GROUPING=site \
                 COVARIANCE_TYPE=DIAGONAL ",
            ),
            fit(
                "",
                "",
                "/RANDOM EFFECTS=site USE_INTERCEPT=FALSE SUBJECTS=person COVARIANCE_TYPE=DIAGONAL ",
            ),
            3,
        ),
    ];
    let cov = "Estimates of Covariance Parameters";
    for (k, (grouped, plain, count)) in pairs.iter().enumerate() {
        assert_eq!(table(grouped, cov).rows.len(), *count, "case {k}");
        assert_eq!(table(plain, cov).rows.len(), *count, "case {k}");
        let m2 = |t: &[Table]| {
            value(
                t,
                "Information Criteria",
                "-2 Restricted Log Pseudo",
                "Value",
            )
        };
        close(m2(grouped), m2(plain), "-2 REPL");
        if k == 2 {
            close(m2(grouped), 614.700885914, "-2 REPL");
        }
        for row in 0..*count {
            let (a, b) = (
                nth(grouped, cov, row, "Estimate"),
                nth(plain, cov, row, "Estimate"),
            );
            assert!(
                (a - b).abs() <= 1e-6 * b.abs().max(1.0),
                "case {k} row {row}: {a} vs {b}"
            );
        }
    }
}

/// A normal target with people crossed with items: no SUBJECT keeps them apart, so all 2400
/// invented cases are one linked set, more than the 2000 formed in full; V is taken in the
/// Woodbury form instead of the model being refused. NORMAL with IDENTITY is the linear mixed
/// model, so the numbers are those of lmer (lab/oracles/mixed-nosubject/crossed_fast.R, the data
/// from crate::mixed::crossed).
#[test]
fn crossed_random_effects_linking_2400_cases_agree_with_lmer() {
    let t = run(&format!(
        "{}GENLINMIXED /DATA_STRUCTURE SUBJECTS=person*item /FIELDS TARGET=y /FIXED EFFECTS=x\n\
         /RANDOM USE_INTERCEPT=TRUE SUBJECTS=person /RANDOM USE_INTERCEPT=TRUE SUBJECTS=item.",
        crate::mixed::crossed(2400)
    ));
    let cov = "Estimates of Covariance Parameters";
    let fixed = "Estimates of Fixed Effects";
    let criteria = "Information Criteria";
    let near = |got: f64, want: f64, what: &str| {
        assert!(
            (got - want).abs() <= 1e-5 * want.abs(),
            "{what}: {got} vs {want}"
        );
    };
    close(
        value(&t, criteria, "-2 Restricted Log Pseudo Likelihood", "Value"),
        6979.41252164,
        "-2 restricted log pseudo likelihood",
    );
    close(
        value(&t, cov, "Residual", "Estimate"),
        0.819650166831,
        "residual",
    );
    near(
        value(&t, cov, "Residual", "Std. Error"),
        0.0249399493553,
        "residual SE",
    );
    close(
        value(&t, cov, "Intercept [subject = person]", "Estimate"),
        0.792210891556,
        "person",
    );
    near(
        value(&t, cov, "Intercept [subject = person]", "Std. Error"),
        0.0864491045685,
        "person SE",
    );
    close(
        value(&t, cov, "Intercept [subject = item]", "Estimate"),
        0.391367842267,
        "item",
    );
    near(
        value(&t, cov, "Intercept [subject = item]", "Std. Error"),
        0.0923756454312,
        "item SE",
    );
    close(
        value(&t, fixed, "Intercept", "Estimate"),
        4.97439787911,
        "intercept",
    );
    near(
        value(&t, fixed, "Intercept", "Std. Error"),
        0.12290533782,
        "intercept SE",
    );
    close(value(&t, fixed, "x", "Estimate"), 0.400803772628, "x");
    near(
        value(&t, fixed, "x", "Std. Error"),
        0.00638537192441,
        "x SE",
    );
}
