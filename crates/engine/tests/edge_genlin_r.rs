//! GENLIN edge cases checked against R on synthetic data, including redundant and shifted
//! covariates, a binomial logit model and frequency weights. R centers the shifted predictors
//! before fitting and converts the coefficients and covariance back to their original scales.
//! Some of the oracle scripts are in lab/oracles/edge-gl.

use crate::common::first_column_keys as row_keys;
use crate::common::{numbers, run_on, tables};
use statscraft_engine::session::Session;
use statscraft_engine::{Cell, Table};

const DATA: &str = "DATA LIST FREE /y c x k w b (6F12.2).
BEGIN DATA.
2 3 1.2 7 1 0
3 5 2.1 7 2 0
7 4 3.3 7 1 1
1 6 0.8 7 1 0
4 2 1.9 7 0 1
9 7 3.1 7 1 1
5 3 2.5 7 1 0
6 8 2.9 7 1 1
3 4 1.5 7 1 0
8 5 3.6 7 1 1
END DATA.
";

const SHIFTED: &str = "DATA LIST FREE /y c x k w b (6F12.2).
BEGIN DATA.
2 3 10001.20 7 1 0
3 5 10002.10 7 2 0
7 4 10003.30 7 1 1
1 6 10000.80 7 1 0
4 2 10001.90 7 0 1
9 7 10003.10 7 1 1
5 3 10002.50 7 1 0
6 8 10002.90 7 1 1
3 4 10001.50 7 1 0
8 5 10003.60 7 1 1
END DATA.
";

fn run(syntax: &str) -> Vec<Table> {
    run_on(DATA, syntax)
}

/// Each expectation: the table title, the row, the column and the value (NaN: an empty cell).
fn check(tables: &[Table], expected: &[(&str, &str, &str, f64)]) {
    for (title, row, column, want) in expected {
        let t = tables
            .iter()
            .find(|t| t.title == *title)
            .unwrap_or_else(|| panic!("no table {title}"));
        let r = row_keys(t)
            .iter()
            .position(|k| k == row)
            .unwrap_or_else(|| panic!("{title}: no row {row} in {:?}", row_keys(t)));
        let c = t
            .column_titles()
            .iter()
            .position(|k| k == column)
            .unwrap_or_else(|| panic!("{title}: no column {column} in {:?}", t.column_titles()));
        if want.is_nan() {
            assert_eq!(t.rows[r][c], Cell::Empty, "{title} / {row} / {column}");
            continue;
        }
        let Cell::Number(n) = &t.rows[r][c] else {
            panic!("{title} / {row} / {column}: {:?}", t.rows[r][c]);
        };
        assert!(
            (n - want).abs() <= 1e-6 + 1e-5 * want.abs(),
            "{title} / {row} / {column}: {n} is not {want}"
        );
    }
}

#[test]
fn poisson_log_model() {
    let t = run("GENLIN y WITH x /MODEL x DISTRIBUTION=POISSON LINK=LOG /PRINT SOLUTION FIT.");
    check(
        &t,
        &[
            ("Parameter Estimates", "(Intercept)", "B", 0.0227886588686),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Std. Error",
                0.522003117555,
            ),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Hypothesis Test / Wald Chi-Square",
                0.00190586151829,
            ),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Hypothesis Test / Sig.",
                0.965178474059,
            ),
            ("Parameter Estimates", "x", "B", 0.612860879106),
            ("Parameter Estimates", "x", "Std. Error", 0.183391145149),
            (
                "Parameter Estimates",
                "x",
                "Hypothesis Test / Wald Chi-Square",
                11.1677857832,
            ),
            (
                "Parameter Estimates",
                "x",
                "Hypothesis Test / Sig.",
                0.000832299001974,
            ),
            ("Goodness of Fit", "Deviance", "Value", 1.5806548714),
            ("Goodness of Fit", "Deviance", "df", 8.0),
            (
                "Goodness of Fit",
                "Pearson Chi-Square",
                "Value",
                1.59115848076,
            ),
            ("Goodness of Fit", "Log Likelihood", "Value", -17.1905655958),
        ],
    );
}

#[test]
fn poisson_log_retains_a_shifted_covariate_with_a_factor() {
    let data = "DATA LIST FREE /g x cnt w.
BEGIN DATA
1 0.81 1 1
2 1.43 3 2
3 1.05 2 1
1 1.68 3 2
2 0.96 1 1
3 2.92 4 2
1 2.42 4 1
2 3.78 8 1
3 1.48 2 2
1 3.24 7 2
2 2.67 3 2
3 3.55 8 1
1 2.88 3 1
2 3.05 6 1
3 2.16 5 1
1 0.81 . 1
END DATA.";
    let fit = |covariate, weighted, covariance| {
        let weight = if weighted { "WEIGHT BY w." } else { "" };
        let at = if covariate == "far" { 1000000.81 } else { 0.81 };
        let mut session = Session::default();
        let result = session
            .run(
                &format!(
                    "{data}\nCOMPUTE far = x + 1E6.\n{weight}\n\
                     GENLIN cnt BY g WITH {covariate} /MODEL g {covariate} DISTRIBUTION=POISSON LINK=LOG\n\
                       /CRITERIA ANALYSISTYPE=ALL COVB={covariance} /PRINT FIT SOLUTION COVB SUMMARY\n\
                       /EMMEANS TABLES=g CONTROL={covariate}({at}) SCALE=TRANSFORMED\n\
                       /SAVE MEANPRED(mu) XBSTDERROR(eta_se) LEVERAGE(hat)."
                ),
                None,
            )
            .unwrap();
        (session, result)
    };
    // R's Poisson glm on the stored predictors, with the shifted
    // coefficients and covariance converted back to the original origin.
    for (covariate, weighted, covariance, expected) in [
        (
            "far",
            false,
            "MODEL",
            [
                0.5710388392224334,
                0.1543770629094159,
                -571038.8138537927,
                154377.4791233218,
                -0.1166494453058374,
                3.45165040132812,
                11.0,
                1.449560859703102,
                0.360591268427982,
                0.1884806914726165,
                -23832.34180639427,
            ],
        ),
        (
            "far",
            true,
            "MODEL",
            [
                0.5532858769114665,
                0.1355649314598576,
                -553285.8701542781,
                135565.2874037622,
                0.01569042093813648,
                4.802709173822595,
                17.0,
                1.600969158029002,
                0.3111542518608066,
                0.1550009804640411,
                -18377.89889520841,
            ],
        ),
        (
            "far",
            true,
            "ROBUST",
            [
                0.5532858769114665,
                0.05294300449023979,
                -553285.8701542781,
                52943.14681620147,
                0.01569042093813648,
                4.802709173822595,
                17.0,
                1.600969158029002,
                0.1230271755728656,
                0.1550009804640411,
                -2802.969259613506,
            ],
        ),
        (
            "x",
            false,
            "MODEL",
            [
                0.5710388392211597,
                0.1543770629091642,
                0.0253686407128835,
                0.4699499279067193,
                -0.116649445316063,
                3.451650401409575,
                11.0,
                1.449560859674979,
                0.3605912684331303,
                0.1884806914743424,
                -0.06425385653287233,
            ],
        ),
    ] {
        let (session, result) = fit(covariate, weighted, covariance);
        let tables: Vec<_> = tables(&result).into_iter().cloned().collect();
        let [
            b,
            se,
            intercept,
            intercept_se,
            group,
            deviance,
            df,
            mu,
            eta_se,
            hat,
            cov,
        ] = expected;
        check(
            &tables,
            &[
                ("Parameter Estimates", covariate, "B", b),
                ("Parameter Estimates", covariate, "Std. Error", se),
                ("Parameter Estimates", "(Intercept)", "B", intercept),
                (
                    "Parameter Estimates",
                    "(Intercept)",
                    "Std. Error",
                    intercept_se,
                ),
                ("Parameter Estimates", "[g=1]", "B", group),
                ("Goodness of Fit", "Deviance", "Value", deviance),
                ("Goodness of Fit", "Deviance", "df", df),
                (
                    "Covariances of Parameter Estimates",
                    "(Intercept)",
                    covariate,
                    cov,
                ),
                (
                    "Tests of Model Effects",
                    covariate,
                    "Type I / Wald Chi-Square",
                    (b / se).powi(2),
                ),
                ("Tests of Model Effects", covariate, "Type I / df", 1.0),
                ("Tests of Model Effects", covariate, "Type III / df", 1.0),
                ("Estimated Marginal Means: g", "1", "Mean", mu.ln()),
                ("Estimated Marginal Means: g", "1", "Std. Error", eta_se),
            ],
        );
        let data = session.dataset().unwrap();
        for (name, expected, without_response) in [
            ("mu", mu, true),
            ("eta_se", eta_se, true),
            ("hat", hat, false),
        ] {
            let values = numbers(data, name);
            assert!(values[0].is_some());
            assert_eq!(values[15].is_some(), without_response);
            for actual in [values[0], values[15]].into_iter().flatten() {
                assert!(
                    (actual - expected).abs() < 1e-8,
                    "{covariate} {name}: {actual} vs {expected}"
                );
            }
        }
    }
}

#[test]
fn binomial_logit_model() {
    let t = run("GENLIN b WITH x /MODEL x DISTRIBUTION=BINOMIAL LINK=LOGIT /PRINT SOLUTION FIT.");
    check(
        &t,
        &[
            ("Parameter Estimates", "(Intercept)", "B", 6.85256182928),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Std. Error",
                4.10315791688,
            ),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Hypothesis Test / Wald Chi-Square",
                2.78913452698,
            ),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Hypothesis Test / Sig.",
                0.0949054720824,
            ),
            ("Parameter Estimates", "x", "B", -2.95085774925),
            ("Parameter Estimates", "x", "Std. Error", 1.70200873729),
            (
                "Parameter Estimates",
                "x",
                "Hypothesis Test / Wald Chi-Square",
                3.00588926822,
            ),
            (
                "Parameter Estimates",
                "x",
                "Hypothesis Test / Sig.",
                0.0829624401855,
            ),
            ("Goodness of Fit", "Deviance", "Value", 6.75612365945),
            ("Goodness of Fit", "Deviance", "df", 8.0),
            (
                "Goodness of Fit",
                "Pearson Chi-Square",
                "Value",
                6.18241636103,
            ),
            ("Goodness of Fit", "Log Likelihood", "Value", -3.37806182973),
        ],
    );
}

#[test]
fn zero_weight_and_weight_of_two() {
    let t = run("WEIGHT BY w.
GENLIN y WITH x /MODEL x DISTRIBUTION=POISSON LINK=LOG /PRINT SOLUTION FIT.");
    check(
        &t,
        &[
            ("Parameter Estimates", "(Intercept)", "B", -0.112738548546),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Std. Error",
                0.548582013966,
            ),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Hypothesis Test / Wald Chi-Square",
                0.0422339546537,
            ),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Hypothesis Test / Sig.",
                0.837174456589,
            ),
            ("Parameter Estimates", "x", "B", 0.651198255137),
            ("Parameter Estimates", "x", "Std. Error", 0.191193909979),
            (
                "Parameter Estimates",
                "x",
                "Hypothesis Test / Wald Chi-Square",
                11.6005437659,
            ),
            (
                "Parameter Estimates",
                "x",
                "Hypothesis Test / Sig.",
                0.000659325387517,
            ),
            ("Goodness of Fit", "Deviance", "Value", 1.49282904671),
            ("Goodness of Fit", "Deviance", "df", 8.0),
            (
                "Goodness of Fit",
                "Pearson Chi-Square",
                "Value",
                1.53999933555,
            ),
            ("Goodness of Fit", "Log Likelihood", "Value", -17.0096989008),
        ],
    );
}

#[test]
fn covariate_near_ten_thousand_keeps_its_slope() {
    let t = run_on(
        SHIFTED,
        "GENLIN y WITH x /MODEL x DISTRIBUTION=POISSON LINK=LOG /PRINT SOLUTION FIT.",
    );
    check(
        &t,
        &[
            ("Parameter Estimates", "(Intercept)", "B", -6128.5860024),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Std. Error",
                1834.41308412,
            ),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Hypothesis Test / Wald Chi-Square",
                11.1615957984,
            ),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Hypothesis Test / Sig.",
                0.000835080602141,
            ),
            ("Parameter Estimates", "x", "B", 0.612860879106),
            ("Parameter Estimates", "x", "Std. Error", 0.183391142726),
            (
                "Parameter Estimates",
                "x",
                "Hypothesis Test / Wald Chi-Square",
                11.1677860783,
            ),
            (
                "Parameter Estimates",
                "x",
                "Hypothesis Test / Sig.",
                0.000832298869577,
            ),
            ("Goodness of Fit", "Deviance", "Value", 1.5806548714),
            ("Goodness of Fit", "Deviance", "df", 8.0),
            (
                "Goodness of Fit",
                "Pearson Chi-Square",
                "Value",
                1.59115848076,
            ),
            ("Goodness of Fit", "Log Likelihood", "Value", -17.1905655958),
        ],
    );
}

#[test]
fn constant_covariate_is_left_out() {
    let t = run("GENLIN y WITH x k /MODEL x k DISTRIBUTION=POISSON LINK=LOG /PRINT SOLUTION.");
    let table = t.iter().find(|t| t.title == "Parameter Estimates").unwrap();
    let keys = row_keys(table);
    let k = keys.iter().position(|k| k == "k").unwrap();
    // the parameter of a redundant column is set to 0 and has no standard error
    assert_eq!(table.rows[k][1], Cell::Number(0.0));
    assert_eq!(table.rows[k][2], Cell::Empty);
}

/// Invented data with a centred covariate in units of ten million, orthogonal to the intercept.
const MILLIONS: &str = "DATA LIST FREE / id t x y yp.
BEGIN DATA
1 1 -20000000 10.2 2
1 2 -10000000 11.8 3
2 1 0 14.5 5
2 2 10000000 15.1 7
3 1 20000000 18.4 9
3 2 -20000000 12.1 3
4 1 -10000000 13.9 4
4 2 0 16.0 6
5 1 10000000 17.8 8
5 2 20000000 20.2 11
END DATA.
";

#[test]
fn covariate_in_tens_of_millions_keeps_the_intercept() {
    // a pivot is judged against its own variable: before, the intercept (information 10) fell
    // below 1e-12 of the covariate's (1e15) and was left out. R glm, geepack::geeglm
    // (lab/oracles/scaled-inverse/genlin.R); the normal scale and its covariance are the
    // maximum likelihood ones (deviance / n).
    let t = run_on(
        MILLIONS,
        "GENLIN y WITH x /MODEL x DISTRIBUTION=NORMAL LINK=IDENTITY /PRINT SOLUTION.",
    );
    check(
        &t,
        &[
            ("Parameter Estimates", "(Intercept)", "B", 15.0),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Std. Error",
                0.3376092416,
            ),
            ("Parameter Estimates", "x", "B", 1.99e-7),
            ("Parameter Estimates", "x", "Std. Error", 2.387257841e-8),
            (
                "Parameter Estimates",
                "x",
                "Hypothesis Test / Wald Chi-Square",
                69.48762941,
            ),
            ("Parameter Estimates", "(Scale)", "B", 1.1398),
        ],
    );
    let t = run_on(
        MILLIONS,
        "GENLIN yp WITH x /MODEL x DISTRIBUTION=POISSON LINK=LOG /PRINT SOLUTION.",
    );
    check(
        &t,
        &[
            ("Parameter Estimates", "(Intercept)", "B", 1.642369595),
            (
                "Parameter Estimates",
                "(Intercept)",
                "Std. Error",
                0.1467372056,
            ),
            ("Parameter Estimates", "x", "B", 3.440781094e-8),
            ("Parameter Estimates", "x", "Std. Error", 9.997576093e-9),
            (
                "Parameter Estimates",
                "x",
                "Hypothesis Test / Wald Chi-Square",
                11.84471594,
            ),
        ],
    );
    let t = run_on(
        MILLIONS,
        "GENLIN y WITH x /MODEL x DISTRIBUTION=NORMAL LINK=IDENTITY
          /REPEATED SUBJECT=id WITHINSUBJECT=t CORRTYPE=EXCHANGEABLE /PRINT SOLUTION.",
    );
    check(
        &t,
        &[
            ("Parameter Estimates", "(Intercept)", "B", 15.0),
            ("Parameter Estimates", "x", "B", 1.65167673e-7),
        ],
    );
}
