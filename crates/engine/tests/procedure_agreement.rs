//! The same statistic reached through two commands is the same number (1e-9 relative; 1e-6 where
//! the commands fit by iteration and stop at their own criteria): the t of a two-group t-test and
//! the F of ONEWAY, the paired t and the one-sample t of the differences, one linear model in
//! six commands, one binary model in four, the moments in four, Levene in four, the chi-squares
//! of a table in three, the tests of DISCRIMINANT and MANOVA, and the complex samples commands
//! with a unit weight against the plain ones. The 40 cases are invented.

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

/// 40 invented cases: g (two groups), k (three groups), y, x, z (scale), b (0/1), y2 (paired
/// with y).
fn data() -> String {
    let mut seed: u64 = 12345;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / ((1u64 << 31) as f64)
    };
    let mut text = String::from("DATA LIST FREE /g k x z y y2 b.\nBEGIN DATA\n");
    for i in 0..40 {
        let g = i % 2 + 1;
        let k = i % 3 + 1;
        let x = (next() * 10.0 * 100.0).round() / 100.0;
        let z = (next() * 5.0 * 100.0).round() / 100.0;
        let y = (2.0 + 0.8 * x - 0.5 * z + g as f64 * 1.5 + next() * 4.0) * 100.0;
        let y = y.round() / 100.0;
        let y2 = ((y + next() * 3.0 - 0.7) * 100.0).round() / 100.0;
        let b = if next() < 0.3 + 0.04 * x { 1 } else { 0 };
        text.push_str(&format!("{g} {k} {x} {z} {y} {y2} {b}\n"));
    }
    text.push_str("END DATA.\n");
    text
}

fn run(source: &str) -> Vec<Table> {
    let mut engine = Engine::default();
    let (commands, errors) = parse(&format!("{}{source}", data()));
    assert!(errors.is_empty(), "{errors:?}");
    let mut tables = Vec::new();
    for command in &commands {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error}", command.first_line),
        }
    }
    tables
}

/// The number in the `column` of the first row of the `nth` table of that title whose text
/// cells include every one of `labels`.
fn value(tables: &[Table], title: &str, nth: usize, labels: &[&str], column: &str) -> f64 {
    let table = tables
        .iter()
        .filter(|t| t.title == title)
        .nth(nth)
        .unwrap_or_else(|| panic!("no table {nth} of {title}"));
    // "Chi-Square#2" is the second column of that name
    let (column, skip) = match column.split_once('#') {
        Some((name, n)) => (name, n.parse::<usize>().unwrap() - 1),
        None => (column, 0),
    };
    let c = table
        .columns
        .iter()
        .enumerate()
        .filter(|(_, name)| *name == column)
        .nth(skip)
        .map(|(c, _)| c)
        .unwrap_or_else(|| panic!("{title}: no column {column} in {:?}", table.columns));
    // a blank row label repeats the one above it
    let mut carried: Vec<String> = vec![String::new(); table.row_headers];
    let mut found = None;
    for row in &table.rows {
        for (k, cell) in row.iter().take(table.row_headers).enumerate() {
            if let Cell::Text(t) = cell {
                carried[k] = t.clone();
            }
        }
        if labels.iter().all(|l| carried.iter().any(|c| c == l)) {
            found = Some(row);
            break;
        }
    }
    let row = found.unwrap_or_else(|| panic!("{title}: no row with {labels:?}"));
    match &row[c] {
        Cell::Number(n) => *n,
        other => panic!("{title} {labels:?} {column}: {other:?}"),
    }
}

/// Both numbers are the same to 1e-9 relative (1e-12 absolute near zero).
fn same(what: &str, a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 1e-9 * a.abs().max(b.abs()) + 1e-12,
        "{what}: {a} against {b}"
    );
}

/// The same, to 1e-6: the commands that fit by iteration stop at their own convergence criteria.
fn near(what: &str, a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 1e-6 * a.abs().max(b.abs()) + 1e-9,
        "{what}: {a} against {b}"
    );
}

#[test]
fn two_group_t_squared_is_the_f_of_oneway_and_glm() {
    let t = run("T-TEST GROUPS=g(1,2) /VARIABLES=y.
ONEWAY y BY g.
UNIANOVA y BY g.
MEANS y BY g /STATISTICS=ANOVA.
ANOVA y BY g(1,2).");
    let it = "Independent Samples Test";
    let tv = value(&t, it, 0, &["y", "Equal variances assumed"], "t");
    let df = value(&t, it, 0, &["y", "Equal variances assumed"], "df");
    let p = value(
        &t,
        it,
        0,
        &["y", "Equal variances assumed"],
        "Sig. (2-tailed)",
    );
    let f = value(&t, "ANOVA", 0, &["Between Groups"], "F");
    same("t squared and the ONEWAY F", tv * tv, f);
    same(
        "the t-test df and the ONEWAY within df",
        df,
        value(&t, "ANOVA", 0, &["Within Groups"], "df"),
    );
    same(
        "the t-test p and the ONEWAY p",
        p,
        value(&t, "ANOVA", 0, &["Between Groups"], "Sig."),
    );
    let glm = "Tests of Between-Subjects Effects";
    same("F of UNIANOVA", f, value(&t, glm, 0, &["g"], "F"));
    same(
        "error df of UNIANOVA",
        df,
        value(&t, glm, 0, &["Error"], "df"),
    );
    same("p of UNIANOVA", p, value(&t, glm, 0, &["g"], "Sig."));
    same(
        "F of MEANS",
        f,
        value(&t, "ANOVA Table: y by g", 0, &["Between Groups"], "F"),
    );
    same("F of ANOVA", f, value(&t, "ANOVA", 1, &["g"], "F"));
}

#[test]
fn paired_t_is_the_one_sample_t_of_the_differences() {
    let t = run("T-TEST PAIRS=y WITH y2 (PAIRED).
COMPUTE d = y - y2.
EXECUTE.
T-TEST /TESTVAL=0 /VARIABLES=d.");
    let paired = "Paired Samples Test";
    let one = "One-Sample Test (Test Value = 0)";
    for (a, b) in [
        ("t", "t"),
        ("df", "df"),
        ("Sig. (2-tailed)", "Sig. (2-tailed)"),
        ("Mean", "Mean Difference"),
        ("Lower", "Lower"),
        ("Upper", "Upper"),
    ] {
        same(
            a,
            value(&t, paired, 0, &["y - y2"], a),
            value(&t, one, 0, &["d"], b),
        );
    }
    same(
        "standard deviation",
        value(&t, paired, 0, &["y - y2"], "Std. Deviation"),
        value(&t, "One-Sample Statistics", 0, &["d"], "Std. Deviation"),
    );
    same(
        "Cohen's d",
        value(
            &t,
            "Paired Samples Effect Sizes",
            0,
            &["Cohen's d"],
            "Point Estimate",
        ),
        value(
            &t,
            "One-Sample Effect Sizes",
            0,
            &["Cohen's d"],
            "Point Estimate",
        ),
    );
}

#[test]
fn regression_and_glm_fit_the_same_linear_model() {
    let t = run("REGRESSION /DEPENDENT y /METHOD=ENTER x z.
GLM y WITH x z /PRINT=PARAMETER.");
    let glm = "Tests of Between-Subjects Effects";
    for (reg, glm_row, column) in [
        ("Regression", "Corrected Model", "Sum of Squares"),
        ("Regression", "Corrected Model", "df"),
        ("Regression", "Corrected Model", "F"),
        ("Regression", "Corrected Model", "Sig."),
        ("Residual", "Error", "Sum of Squares"),
        ("Residual", "Error", "df"),
        ("Total", "Corrected Total", "Sum of Squares"),
    ] {
        let glm_column = if column == "Sum of Squares" {
            "Type III Sum of Squares"
        } else {
            column
        };
        same(
            &format!("{reg} {column}"),
            value(&t, "ANOVA", 0, &[reg], column),
            value(&t, glm, 0, &[glm_row], glm_column),
        );
    }
    for name in ["x", "z"] {
        for (a, b) in [
            ("B", "B"),
            ("Std. Error", "Std. Error"),
            ("t", "t"),
            ("Sig.", "Sig."),
        ] {
            same(
                &format!("{name} {a}"),
                value(&t, "Coefficients", 0, &[name], a),
                value(&t, "Parameter Estimates", 0, &[name], b),
            );
        }
    }
    same(
        "constant",
        value(&t, "Coefficients", 0, &["(Constant)"], "B"),
        value(&t, "Parameter Estimates", 0, &["Intercept"], "B"),
    );
    // the squared t of a coefficient is the F of its Type III row
    same(
        "t squared of x and the F of x",
        value(&t, "Coefficients", 0, &["x"], "t").powi(2),
        value(&t, glm, 0, &["x"], "F"),
    );
}

#[test]
fn one_predictor_regression_is_the_correlation() {
    let t = run("REGRESSION /DEPENDENT y /METHOD=ENTER x.
CORRELATIONS x y.");
    let r = value(&t, "Correlations", 0, &["x", "Pearson Correlation"], "y");
    same(
        "R and |r|",
        value(&t, "Model Summary", 0, &[], "R"),
        r.abs(),
    );
    same(
        "p of the slope and of r",
        value(&t, "Coefficients", 0, &["x"], "Sig."),
        value(&t, "Correlations", 0, &["x", "Sig. (2-tailed)"], "y"),
    );
    same(
        "Beta and r",
        value(&t, "Coefficients", 0, &["x"], "Beta"),
        r,
    );
}

#[test]
fn spearman_is_the_pearson_correlation_of_the_ranks() {
    let t = run("RANK VARIABLES=x y /RANK INTO rx ry.
CORRELATIONS rx ry.
NONPAR CORR x y.");
    same(
        "rho and the r of the ranks",
        value(
            &t,
            "Correlations",
            1,
            &["x", "Correlation Coefficient"],
            "y",
        ),
        value(
            &t,
            "Correlations",
            0,
            &["RANK of x", "Pearson Correlation"],
            "RANK of y",
        ),
    );
    same(
        "p of rho and of the r of the ranks",
        value(&t, "Correlations", 1, &["x", "Sig. (2-tailed)"], "y"),
        value(
            &t,
            "Correlations",
            0,
            &["RANK of x", "Sig. (2-tailed)"],
            "RANK of y",
        ),
    );
}

#[test]
fn moments_are_the_same_in_four_commands() {
    let t = run(
        "DESCRIPTIVES y /STATISTICS=MEAN STDDEV VARIANCE SKEWNESS KURTOSIS SEMEAN MIN MAX SUM.
FREQUENCIES y /FORMAT=NOTABLE /STATISTICS=MEAN STDDEV VARIANCE SKEWNESS KURTOSIS SEMEAN MIN MAX SUM.
MEANS y /CELLS=MEAN STDDEV VARIANCE SKEW KURT SEMEAN SUM MIN MAX.
EXAMINE y /PLOT=NONE /STATISTICS=DESCRIPTIVES.",
    );
    let d = |column: &str| value(&t, "Descriptive Statistics", 0, &["y"], column);
    let f = |row: &str| value(&t, "Statistics", 0, &[row], "y");
    let m = |column: &str| value(&t, "Report: y", 0, &[], column);
    let e = |row: &str| value(&t, "Descriptives", 0, &["y", row], "Statistic");
    for (what, from_descriptives, freq, means, examine) in [
        ("mean", d("Mean"), f("Mean"), m("Mean"), e("Mean")),
        (
            "sd",
            d("Std Dev"),
            f("Std. Deviation"),
            m("Std. Deviation"),
            e("Std. Deviation"),
        ),
        (
            "variance",
            d("Variance"),
            f("Variance"),
            m("Variance"),
            e("Variance"),
        ),
        (
            "skewness",
            d("Skewness"),
            f("Skewness"),
            m("Skewness"),
            e("Skewness"),
        ),
        (
            "kurtosis",
            d("Kurtosis"),
            f("Kurtosis"),
            m("Kurtosis"),
            e("Kurtosis"),
        ),
        (
            "minimum",
            d("Minimum"),
            f("Minimum"),
            m("Minimum"),
            e("Minimum"),
        ),
        (
            "maximum",
            d("Maximum"),
            f("Maximum"),
            m("Maximum"),
            e("Maximum"),
        ),
    ] {
        same(&format!("{what}: FREQUENCIES"), from_descriptives, freq);
        same(&format!("{what}: MEANS"), from_descriptives, means);
        same(&format!("{what}: EXAMINE"), from_descriptives, examine);
    }
    same("sum: FREQUENCIES", d("Sum"), f("Sum"));
    same("sum: MEANS", d("Sum"), m("Sum"));
    same(
        "se of the mean: FREQUENCIES",
        d("S.E. Mean"),
        f("Std. Error of Mean"),
    );
    same(
        "se of the mean: MEANS",
        d("S.E. Mean"),
        m("Std. Error of Mean"),
    );
    same(
        "se of the mean: EXAMINE",
        d("S.E. Mean"),
        value(&t, "Descriptives", 0, &["y", "Mean"], "Std. Error"),
    );
    same(
        "se of skewness: EXAMINE",
        d("S.E. Skew"),
        value(&t, "Descriptives", 0, &["y", "Skewness"], "Std. Error"),
    );
    same(
        "se of kurtosis: EXAMINE",
        d("S.E. Kurt"),
        value(&t, "Descriptives", 0, &["y", "Kurtosis"], "Std. Error"),
    );
}

#[test]
fn three_group_f_is_the_same_in_four_commands() {
    let t = run("ONEWAY y BY k.
UNIANOVA y BY k /EMMEANS=TABLES(k).
MEANS y BY k /STATISTICS=ANOVA.
ANOVA y BY k(1,3).");
    let glm = "Tests of Between-Subjects Effects";
    for (column, glm_column) in [
        ("Sum of Squares", "Type III Sum of Squares"),
        ("df", "df"),
        ("Mean Square", "Mean Square"),
        ("F", "F"),
        ("Sig.", "Sig."),
    ] {
        let one = value(&t, "ANOVA", 0, &["Between Groups"], column);
        same(column, one, value(&t, glm, 0, &["k"], glm_column));
        same(
            column,
            one,
            value(&t, "ANOVA Table: y by k", 0, &["Between Groups"], column),
        );
        same(column, one, value(&t, "ANOVA", 1, &["k"], column));
    }
    same(
        "eta squared of MEANS and SSB / SST",
        value(
            &t,
            "Measures of Association: y by k",
            0,
            &["y * k"],
            "Eta Squared",
        ),
        value(&t, "ANOVA", 0, &["Between Groups"], "Sum of Squares")
            / value(&t, "ANOVA", 0, &["Total"], "Sum of Squares"),
    );
    for level in ["1", "2", "3"] {
        same(
            &format!("mean of k={level}"),
            value(&t, "Estimated Marginal Means: k", 0, &[level], "Mean"),
            value(&t, "Report: y by k", 0, &[level], "Mean"),
        );
    }
}

#[test]
fn a_binary_logit_model_is_the_same_in_four_commands() {
    let t = run("COMPUTE one=1.
EXECUTE.
LOGISTIC REGRESSION b WITH x z.
GENLIN b WITH x z /MODEL x z DISTRIBUTION=BINOMIAL LINK=LOGIT.
NOMREG b WITH x z /PRINT=PARAMETER SUMMARY.
PROBIT b OF one WITH x /LOG=NONE /MODEL=LOGIT.
LOGISTIC REGRESSION b WITH x.");
    // LOGISTIC REGRESSION models the category 1, GENLIN and NOMREG the category 0 against it:
    // the coefficients change sign
    for name in ["x", "z"] {
        let b = value(&t, "Variables in the Equation", 1, &[name], "B");
        let se = value(&t, "Variables in the Equation", 1, &[name], "S.E.");
        let wald = value(&t, "Variables in the Equation", 1, &[name], "Wald");
        let p = value(&t, "Variables in the Equation", 1, &[name], "Sig.");
        let genlin = |column: &str| value(&t, "Parameter Estimates", 0, &[name], column);
        let nomreg = |column: &str| value(&t, "Parameter Estimates", 1, &[name], column);
        near(&format!("{name}: B of GENLIN"), b, -genlin("B"));
        near(&format!("{name}: SE of GENLIN"), se, genlin("Std. Error"));
        near(
            &format!("{name}: Wald of GENLIN"),
            wald,
            genlin("Wald Chi-Square"),
        );
        near(&format!("{name}: p of GENLIN"), p, genlin("Sig."));
        near(&format!("{name}: B of NOMREG"), b, -nomreg("B"));
        near(&format!("{name}: SE of NOMREG"), se, nomreg("Std. Error"));
        near(&format!("{name}: Wald of NOMREG"), wald, nomreg("Wald"));
        near(&format!("{name}: p of NOMREG"), p, nomreg("Sig."));
        near(
            &format!("{name}: Exp(B) of NOMREG is the inverse"),
            value(&t, "Variables in the Equation", 1, &[name], "Exp(B)"),
            1.0 / nomreg("Exp(B)"),
        );
        // the Wald test of x in GENLIN's table of effects
        near(
            &format!("{name}: Wald in the tests of effects"),
            wald,
            value(&t, "Tests of Model Effects", 0, &[name], "Wald Chi-Square"),
        );
    }
    near(
        "constant: LOGISTIC and GENLIN",
        value(&t, "Variables in the Equation", 1, &["Constant"], "B"),
        -value(&t, "Parameter Estimates", 0, &["(Intercept)"], "B"),
    );
    // the fit: -2 log likelihood is the deviance of the binary model, the same model chi-square
    let minus2 = value(&t, "Model Summary", 0, &[], "-2 Log likelihood");
    near(
        "-2 log likelihood and the deviance",
        minus2,
        value(&t, "Goodness of Fit", 0, &["Deviance"], "Value"),
    );
    near(
        "-2 log likelihood and the log likelihood of GENLIN",
        minus2,
        -2.0 * value(&t, "Goodness of Fit", 0, &["Log Likelihood"], "Value"),
    );
    near(
        "model chi-square: GENLIN",
        value(
            &t,
            "Omnibus Tests of Model Coefficients",
            0,
            &["Model"],
            "Chi-square",
        ),
        value(&t, "Omnibus Test", 0, &[], "Likelihood Ratio Chi-Square"),
    );
    for (what, row) in [
        ("Cox and Snell", "Cox and Snell"),
        ("Nagelkerke", "Nagelkerke"),
    ] {
        let column = if what == "Cox and Snell" {
            "Cox & Snell R Square"
        } else {
            "Nagelkerke R Square"
        };
        let logistic = value(&t, "Model Summary", 0, &[], column);
        near(
            what,
            logistic,
            value(&t, "Pseudo R-Square", 0, &[row], "Value"),
        );
    }
    // PROBIT with the logit model and no logarithm of the dose: the one-covariate model
    near(
        "slope of PROBIT and LOGISTIC",
        value(&t, "Parameter Estimates", 2, &["x"], "Estimate"),
        value(&t, "Variables in the Equation", 3, &["x"], "B"),
    );
    near(
        "intercept of PROBIT and LOGISTIC",
        value(&t, "Parameter Estimates", 2, &["Intercept"], "Estimate"),
        value(&t, "Variables in the Equation", 3, &["Constant"], "B"),
    );
}

#[test]
fn a_binary_probit_model_is_the_same_in_probit_and_genlin() {
    let t = run("COMPUTE one=1.
EXECUTE.
PROBIT b OF one WITH x /LOG=NONE /MODEL=PROBIT.
GENLIN b WITH x /MODEL x DISTRIBUTION=BINOMIAL LINK=PROBIT.");
    for (probit, genlin, sign) in [("x", "x", -1.0), ("Intercept", "(Intercept)", -1.0)] {
        near(
            &format!("{probit}: estimate"),
            value(&t, "Parameter Estimates", 0, &[probit], "Estimate"),
            sign * value(&t, "Parameter Estimates", 1, &[genlin], "B"),
        );
        near(
            &format!("{probit}: standard error"),
            value(&t, "Parameter Estimates", 0, &[probit], "Std. Error"),
            value(&t, "Parameter Estimates", 1, &[genlin], "Std. Error"),
        );
    }
}

#[test]
fn the_chi_squares_of_a_two_way_table_are_the_same_in_three_commands() {
    let t = run("CROSSTABS g BY b /STATISTICS=CHISQ.
LOGLINEAR g(1,2) b(0,1) /DESIGN=g b.
HILOGLINEAR g(1,2) b(0,1) /DESIGN=g*b.");
    let c = "Chi-Square Tests: g by b";
    let pearson = value(&t, c, 0, &["Pearson Chi-Square"], "Value");
    let lr = value(&t, c, 0, &["Likelihood Ratio"], "Value");
    let df = value(&t, c, 0, &["Pearson Chi-Square"], "df");
    let g = "Goodness-of-Fit Tests";
    near(
        "Pearson: LOGLINEAR",
        pearson,
        value(&t, g, 0, &["Pearson"], "Chi-Square"),
    );
    near(
        "likelihood ratio: LOGLINEAR",
        lr,
        value(&t, g, 0, &["Likelihood Ratio"], "Chi-Square"),
    );
    same("df: LOGLINEAR", df, value(&t, g, 0, &["Pearson"], "df"));
    near(
        "p: LOGLINEAR",
        value(
            &t,
            c,
            0,
            &["Pearson Chi-Square"],
            "Asymptotic Sig. (2-tailed)",
        ),
        value(&t, g, 0, &["Pearson"], "Sig."),
    );
    // the test of the two-factor effect is the test of independence
    let k = "K-Way and Higher-Order Effects";
    // the fourth row: the effects of order 2 alone
    let two = |column: &str| {
        let table = t.iter().find(|t| t.title == k).unwrap();
        let c = table
            .columns
            .iter()
            .position(|n| n == column.split('#').next().unwrap())
            .unwrap();
        let c = if column.ends_with("#2") {
            table
                .columns
                .iter()
                .rposition(|n| n == "Chi-Square")
                .unwrap()
        } else {
            c
        };
        match table.rows[3][c] {
            Cell::Number(n) => n,
            _ => panic!("{column}"),
        }
    };
    same("likelihood ratio: HILOGLINEAR", lr, two("Chi-Square"));
    same("Pearson: HILOGLINEAR", pearson, two("Chi-Square#2"));
    same("df: HILOGLINEAR", df, two("df"));
}

#[test]
fn one_linear_model_in_six_commands() {
    let t = run("REGRESSION /DEPENDENT y /METHOD=ENTER x z.
GENLIN y WITH x z /MODEL x z DISTRIBUTION=NORMAL LINK=IDENTITY /CRITERIA SCALE=PEARSON.
WLS y WITH x z /SOURCE=x /POWER=0.
2SLS y WITH x z /INSTRUMENTS=x z.
MIXED y WITH x z /FIXED=x z | SSTYPE(3) /METHOD=REML.
GLM y WITH x z.");
    let coefficients = "Coefficients";
    // REGRESSION is the first table of that title, WLS the second, 2SLS the third
    for (name, genlin_name) in [("x", "x"), ("z", "z"), ("(Constant)", "(Intercept)")] {
        let reg = |column: &str| value(&t, coefficients, 0, &[name], column);
        let genlin = |column: &str| value(&t, "Parameter Estimates", 0, &[genlin_name], column);
        same(&format!("{name}: B of GENLIN"), reg("B"), genlin("B"));
        same(
            &format!("{name}: SE of GENLIN"),
            reg("Std. Error"),
            genlin("Std. Error"),
        );
        same(
            &format!("{name}: Wald of GENLIN is t squared"),
            reg("t").powi(2),
            genlin("Wald Chi-Square"),
        );
        for (k, command) in [(1, "WLS"), (2, "2SLS")] {
            // 2SLS names its constant without the parentheses
            let wls_name = if name == "(Constant)" && k == 2 {
                "Constant"
            } else {
                name
            };
            for column in ["B", "Std. Error", "t", "Sig."] {
                same(
                    &format!("{name}: {column} of {command}"),
                    reg(column),
                    value(&t, coefficients, k, &[wls_name], column),
                );
            }
        }
    }
    for (k, command) in [(1, "WLS"), (2, "2SLS")] {
        for (row, column) in [
            ("Regression", "Sum of Squares"),
            ("Regression", "F"),
            ("Residual", "Sum of Squares"),
            ("Residual", "df"),
        ] {
            same(
                &format!("{row} {column} of {command}"),
                value(&t, "ANOVA", 0, &[row], column),
                value(&t, "ANOVA", k, &[row], column),
            );
        }
        for row in [
            "Multiple R",
            "R Square",
            "Adjusted R Square",
            "Std. Error of the Estimate",
        ] {
            let first = |title: &str, nth: usize| value(&t, title, nth, &[row], "Value");
            let reg = value(
                &t,
                "Model Summary",
                0,
                &[],
                match row {
                    "Multiple R" => "R",
                    "R Square" => "R Square",
                    "Adjusted R Square" => "Adjusted R Square",
                    _ => "Std. Error of the Estimate",
                },
            );
            // WLS has its summary as the first "Model Summary" table with Value rows after
            // REGRESSION's, 2SLS the second
            same(
                &format!("{row} of {command}"),
                reg,
                first("Model Summary", k),
            );
        }
    }
    // MIXED: the F tests of the fixed effects are the Type III F tests of GLM
    for name in ["x", "z"] {
        let f = value(&t, "Type III Tests of Fixed Effects", 0, &[name], "F");
        same(
            &format!("{name}: F of MIXED"),
            f,
            value(&t, "Tests of Between-Subjects Effects", 0, &[name], "F"),
        );
        same(
            &format!("{name}: denominator df of MIXED"),
            value(
                &t,
                "Type III Tests of Fixed Effects",
                0,
                &[name],
                "Denominator df",
            ),
            value(&t, "ANOVA", 0, &["Residual"], "df"),
        );
    }
    same(
        "residual variance of MIXED and the mean square of REGRESSION",
        value(
            &t,
            "Estimates of Covariance Parameters",
            0,
            &["Residual"],
            "Estimate",
        ),
        value(&t, "ANOVA", 0, &["Residual"], "Mean Square"),
    );
}

#[test]
fn curvefit_linear_is_the_simple_regression() {
    let t = run("REGRESSION /DEPENDENT y /METHOD=ENTER x.
CURVEFIT y WITH x /MODEL=LINEAR.");
    let c = "Model Summary and Parameter Estimates";
    same(
        "R square",
        value(&t, "Model Summary", 0, &[], "R Square"),
        value(&t, c, 0, &["Linear"], "R Square"),
    );
    same(
        "F",
        value(&t, "ANOVA", 0, &["Regression"], "F"),
        value(&t, c, 0, &["Linear"], "F"),
    );
    same(
        "df2",
        value(&t, "ANOVA", 0, &["Residual"], "df"),
        value(&t, c, 0, &["Linear"], "df2"),
    );
    same(
        "p",
        value(&t, "ANOVA", 0, &["Regression"], "Sig."),
        value(&t, c, 0, &["Linear"], "Sig."),
    );
    same(
        "constant",
        value(&t, "Coefficients", 0, &["(Constant)"], "B"),
        value(&t, c, 0, &["Linear"], "Constant"),
    );
    same(
        "slope",
        value(&t, "Coefficients", 0, &["x"], "B"),
        value(&t, c, 0, &["Linear"], "b1"),
    );
}

#[test]
fn levene_is_the_same_in_four_commands() {
    let t = run("EXAMINE y BY k /PLOT=SPREADLEVEL /STATISTICS=NONE.
ONEWAY y BY k /STATISTICS=HOMOGENEITY.
GLM y BY k /PRINT=HOMOGENEITY.
T-TEST GROUPS=g(1,2) /VARIABLES=y.
ONEWAY y BY g /STATISTICS=HOMOGENEITY.");
    for row in [
        "Based on Mean",
        "Based on Median",
        "Based on Median and with adjusted df",
        "Based on trimmed mean",
    ] {
        for column in ["Levene Statistic", "df1", "df2", "Sig."] {
            let examine = value(&t, "Test of Homogeneity of Variance", 0, &[row], column);
            same(
                &format!("{row} {column}: ONEWAY"),
                examine,
                value(&t, "Test of Homogeneity of Variances", 0, &[row], column),
            );
            same(
                &format!("{row} {column}: GLM"),
                examine,
                value(
                    &t,
                    "Levene's Test of Equality of Error Variances",
                    0,
                    &[row],
                    column,
                ),
            );
        }
    }
    // two groups: the Levene test of the t-test is the one of ONEWAY
    let it = "Independent Samples Test";
    let both = &["y", "Equal variances assumed"];
    same(
        "t-test and ONEWAY Levene F",
        value(&t, it, 0, both, "F"),
        value(
            &t,
            "Test of Homogeneity of Variances",
            1,
            &["Based on Mean"],
            "Levene Statistic",
        ),
    );
    same(
        "t-test and ONEWAY Levene p",
        value(&t, it, 0, both, "Sig."),
        value(
            &t,
            "Test of Homogeneity of Variances",
            1,
            &["Based on Mean"],
            "Sig.",
        ),
    );
}

#[test]
fn discriminant_tests_are_the_manova_and_oneway_tests() {
    let t = run("ONEWAY x z y BY k.
DISCRIMINANT GROUPS=k(1,3) /VARIABLES=x z y /STATISTICS=ALL.
MANOVA x z y BY k(1,3).");
    for name in ["x", "z", "y"] {
        let eq = |column: &str| value(&t, "Tests of Equality of Group Means", 0, &[name], column);
        // ONEWAY of three variables makes one table with a block of rows for each
        let anova = |row: &str, column: &str| value(&t, "ANOVA", 0, &[name, row], column);
        same(&format!("{name}: F"), eq("F"), anova("Between Groups", "F"));
        same(
            &format!("{name}: p"),
            eq("Sig."),
            anova("Between Groups", "Sig."),
        );
        same(
            &format!("{name}: df2"),
            eq("df2"),
            anova("Within Groups", "df"),
        );
        // the univariate Wilks lambda is the within sum of squares over the total
        same(
            &format!("{name}: Wilks"),
            eq("Wilks' Lambda"),
            anova("Within Groups", "Sum of Squares") / anova("Total", "Sum of Squares"),
        );
    }
    same(
        "Wilks of the two functions",
        value(&t, "Wilks' Lambda", 0, &["1 through 2"], "Wilks' Lambda"),
        value(
            &t,
            "Multivariate Tests of Significance",
            0,
            &["Wilks"],
            "Value",
        ),
    );
}

#[test]
fn aggregate_gives_the_moments_of_descriptives() {
    let t = run("DESCRIPTIVES y /STATISTICS=MEAN STDDEV SUM.
AGGREGATE /OUTFILE=* MODE=ADDVARIABLES /am=MEAN(y) /asd=SD(y) /an=N(y) /asum=SUM(y).
DESCRIPTIVES am asd an asum /STATISTICS=MEAN.");
    let d = |column: &str| value(&t, "Descriptive Statistics", 0, &["y"], column);
    for (aggregate, column) in [
        ("am", "Mean"),
        ("asd", "Std Dev"),
        ("asum", "Sum"),
        ("an", "N"),
    ] {
        same(
            aggregate,
            value(&t, "Descriptive Statistics", 1, &[aggregate], "Mean"),
            d(column),
        );
    }
}

/// With a unit weight on every case and no strata or clusters, the with-replacement estimator
/// gives the plain procedures' numbers.
#[test]
fn complex_samples_with_unit_weights_are_the_plain_procedures() {
    let dir = std::env::temp_dir().join(format!("statscraft-agree-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plan = dir.join("plan.json").display().to_string();
    let t = run(&format!(
        "COMPUTE one=1.
EXECUTE.
DESCRIPTIVES y /STATISTICS=MEAN SEMEAN SUM.
FREQUENCIES g /FORMAT=NOTABLE.
REGRESSION /DEPENDENT y /METHOD=ENTER x z.
CSPLAN ANALYSIS /PLAN FILE='{plan}' /PLANVARS ANALYSISWEIGHT=one /DESIGN /ESTIMATOR TYPE=WR.
CSDESCRIPTIVES /PLAN FILE='{plan}' /SUMMARY VARIABLES=y /MEAN /SUM /STATISTICS SE COUNT.
CSGLM y WITH x z /PLAN FILE='{plan}' /MODEL x z.
CSTABULATE /PLAN FILE='{plan}' /TABLES VARIABLES=g /CELLS POPSIZE TABLEPCT /STATISTICS SE COUNT."
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let d = |column: &str| value(&t, "Descriptive Statistics", 0, &["y"], column);
    let cs = |row: &str, column: &str| value(&t, "Univariate Statistics", 0, &["y", row], column);
    same("mean", d("Mean"), cs("Mean", "Estimate"));
    same(
        "standard error of the mean",
        d("S.E. Mean"),
        cs("Mean", "Standard Error"),
    );
    same("sum", d("Sum"), cs("Sum", "Estimate"));
    same(
        "standard error of the sum",
        40.0 * d("S.E. Mean"),
        cs("Sum", "Standard Error"),
    );
    for name in ["x", "z", "(Constant)"] {
        let intercept = if name == "(Constant)" {
            "Intercept"
        } else {
            name
        };
        same(
            &format!("{name}: B"),
            value(&t, "Coefficients", 0, &[name], "B"),
            value(&t, "Parameter Estimates", 0, &[intercept], "Estimate"),
        );
    }
    same(
        "R square",
        value(&t, "Model Summary", 0, &[], "R Square"),
        value(&t, "Model Summary", 1, &[], "R Square"),
    );
    // the counts of the two groups: 20 of 40, the share 50 per cent, and the standard error of a
    // share p of n cases with replacement, sqrt(p (1 - p) / (n - 1))
    let counts = value(&t, "g", 0, &["1"], "Estimate");
    same("count", counts, 20.0);
    let se = value(&t, "g", 0, &["1"], "Standard Error");
    same(
        "standard error of the count",
        se,
        40.0 * (0.25f64 / 39.0).sqrt(),
    );
}

#[test]
fn the_measures_of_a_table_are_the_correlations_of_its_variables() {
    let t = run("CROSSTABS g BY b /STATISTICS=CHISQ PHI.
CORRELATIONS g b.
CROSSTABS b BY k /STATISTICS=BTAU CORR.
NONPAR CORR b k /PRINT=BOTH.");
    // two 0/1 style variables: phi is Pearson's r and the chi-square is n r squared
    let r = value(&t, "Correlations", 0, &["g", "Pearson Correlation"], "b");
    same(
        "phi and r",
        value(&t, "Symmetric Measures: g by b", 0, &["Phi"], "Value").abs(),
        r.abs(),
    );
    same(
        "chi-square and n r squared",
        value(
            &t,
            "Chi-Square Tests: g by b",
            0,
            &["Pearson Chi-Square"],
            "Value",
        ),
        40.0 * r * r,
    );
    let sm = "Symmetric Measures: b by k";
    same(
        "Kendall's tau-b of the table and of NONPAR CORR",
        value(&t, sm, 0, &["Kendall's tau-b"], "Value"),
        value(
            &t,
            "Correlations",
            1,
            &["Kendall's tau_b", "b", "Correlation Coefficient"],
            "k",
        ),
    );
    same(
        "Spearman of the table and of NONPAR CORR",
        value(&t, sm, 0, &["Spearman Correlation"], "Value"),
        value(
            &t,
            "Correlations",
            1,
            &["Spearman's rho", "b", "Correlation Coefficient"],
            "k",
        ),
    );
}

#[test]
fn a_partial_correlation_is_the_t_of_the_regression() {
    let t = run("PARTIAL CORR x y BY z.
REGRESSION /DEPENDENT y /METHOD=ENTER x z.");
    let tv = value(&t, "Coefficients", 0, &["x"], "t");
    let df = value(&t, "ANOVA", 0, &["Residual"], "df");
    same(
        "partial r and t / sqrt(t squared + df)",
        value(&t, "Correlations", 0, &["x", "Correlation"], "y"),
        tv / (tv * tv + df).sqrt(),
    );
    same("df", value(&t, "Correlations", 0, &["x", "df"], "y"), df);
    same(
        "p",
        value(
            &t,
            "Correlations",
            0,
            &["x", "Significance (2-tailed)"],
            "y",
        ),
        value(&t, "Coefficients", 0, &["x"], "Sig."),
    );
}

#[test]
fn kruskal_wallis_is_the_anova_of_the_ranks() {
    let t = run("RANK VARIABLES=y /RANK INTO ry.
ONEWAY ry BY k.
NPAR TESTS /K-W=y BY k(1,3).");
    let ss = |row: &str| value(&t, "ANOVA", 0, &[row], "Sum of Squares");
    same(
        "H and (N - 1) SSB / SST",
        value(&t, "Kruskal-Wallis Test", 0, &["Chi-Square"], "y"),
        39.0 * ss("Between Groups") / ss("Total"),
    );
}

#[test]
fn an_ordinal_model_of_two_categories_is_the_binary_logit() {
    let t = run("PLUM b WITH x z.
LOGISTIC REGRESSION b WITH x z.");
    let plum = |row: &str, column: &str| value(&t, "Parameter Estimates", 0, &[row], column);
    let logistic =
        |row: &str, column: &str| value(&t, "Variables in the Equation", 1, &[row], column);
    for name in ["x", "z"] {
        for (a, b) in [
            ("Estimate", "B"),
            ("Std. Error", "S.E."),
            ("Wald", "Wald"),
            ("Sig.", "Sig."),
        ] {
            near(&format!("{name}: {a}"), plum(name, a), logistic(name, b));
        }
    }
    // the threshold is minus the constant
    near(
        "threshold",
        plum("[b=0]", "Estimate"),
        -logistic("Constant", "B"),
    );
    near(
        "-2 log likelihood",
        value(
            &t,
            "Model Fitting Information",
            0,
            &["Final"],
            "-2 Log Likelihood",
        ),
        value(&t, "Model Summary", 0, &[], "-2 Log likelihood"),
    );
    near(
        "model chi-square",
        value(&t, "Model Fitting Information", 0, &["Final"], "Chi-Square"),
        value(
            &t,
            "Omnibus Tests of Model Coefficients",
            0,
            &["Model"],
            "Chi-square",
        ),
    );
}
