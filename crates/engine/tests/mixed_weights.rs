//! MIXED with frequency weights: a case counts as many times as its weight, and the model is
//! fitted without writing the rows out. Invented data: 6 subjects with 3 cases each. Expected
//! values come from the R scripts in lab/oracles/mixed-weights: small.R fits nlme::lme to the
//! rows written out (weights 1 to 4); big.R maximizes a closed-form likelihood of the random
//! intercept model (eigenvalues of s2 I + sb2 J, checked against lme in the same script) at
//! weights a million times larger, where the rows cannot be written out (4E7 cases).

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

const DATA: &str = "DATA LIST FREE /s g (A1) x y w.\nBEGIN DATA\n\
    1 a 1 6.1 2  1 a 2.5 8.8 1  1 a 3 10.6 3\n\
    2 b 0.5 2.1 4  2 b 2 5.4 2  2 b 4 8.2 1\n\
    3 a 1.5 6.4 1  3 a 3.5 10.2 3  3 a 5 12.8 2\n\
    4 b 1 4.5 2  4 b 2 6.5 4  4 b 6 16.6 1\n\
    5 b 0 4.1 3  5 b 2.5 9.1 1  5 b 3.5 10.5 2\n\
    6 a 2 4.7 1  6 a 4.5 9.1 2  6 a 5.5 10.9 4\n\
    END DATA.\n";

fn run(syntax: &str) -> (Engine, Vec<Table>) {
    let (commands, errors) = parse(syntax);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables.extend(engine.execute(&command.command).expect("runs"));
    }
    (engine, tables)
}

/// Whether some row has `label` in a text cell and, for every value of `wants`, a number within
/// `tol` (relative) of it.
fn has_row(tables: &[Table], label: &str, wants: &[f64], tol: f64) -> bool {
    tables.iter().flat_map(|t| &t.rows).any(|row| {
        row.iter().any(|c| matches!(c, Cell::Text(s) if s == label))
            && wants.iter().all(|w| {
                row.iter()
                    .any(|c| matches!(c, Cell::Number(n) if (n - w).abs() <= tol * w.abs()))
            })
    })
}

fn shown(tables: &[Table]) -> String {
    tables
        .iter()
        .map(|t| format!("{}: {:?}", t.title, t.rows))
        .collect::<Vec<_>>()
        .join("\n")
}

// small.R: lme on the rows written out, REML and ML (the ML standard errors are from the closed
// form of big.R, which lme scales differently), a random intercept and a random
// intercept with slope (unstructured). The reference level of g is b, so [g=a] is minus the
// R coefficient of gb.
#[test]
fn frequency_weights_fit_as_the_rows_written_out() {
    let fixed = "/FIXED=g x /PRINT=SOLUTION";
    let weighted = |tail: &str| {
        run(&format!(
            "{DATA}WEIGHT BY w.\nMIXED y BY g WITH x {fixed} {tail}"
        ))
        .1
    };
    let t = weighted("/RANDOM=INTERCEPT | SUBJECT(s).");
    for (label, wants) in [
        ("-2 Restricted Log Likelihood", vec![74.3899601481]),
        ("Intercept", vec![2.5709983, 1.07276871]),
        ("[g=a]", vec![-0.1099519, 1.51417192]),
        ("x", vec![2.0079752, 0.05557603]),
        ("Residual", vec![0.2075566]),
    ] {
        assert!(has_row(&t, label, &wants, 1e-5), "{label}\n{}", shown(&t));
    }
    assert!(has_row(&t, "Variance", &[3.3923041], 1e-5), "{}", shown(&t));
    let t = weighted("/RANDOM=INTERCEPT | SUBJECT(s) /METHOD=ML.");
    for (label, wants) in [
        ("-2 Log Likelihood", vec![73.9373576859]),
        ("Intercept", vec![2.5741591, 0.87665666]),
        ("[g=a]", vec![-0.1067226, 1.23628006]),
        ("x", vec![2.0060214, 0.05469602]),
        ("Residual", vec![0.2013242]),
    ] {
        assert!(has_row(&t, label, &wants, 1e-5), "{label}\n{}", shown(&t));
    }
    let t = weighted("/RANDOM=INTERCEPT x | SUBJECT(s) COVTYPE(UN).");
    for (label, wants) in [
        ("-2 Restricted Log Likelihood", vec![43.0805379769]),
        ("Intercept", vec![2.3980049, 0.8760649]),
        ("[g=a]", vec![0.5212441, 1.2493563]),
        ("x", vec![1.986588, 0.1157152]),
        ("Residual", vec![0.05348615]),
    ] {
        assert!(has_row(&t, label, &wants, 1e-4), "{label}\n{}", shown(&t));
    }
}

// small.R: the conditional prediction and the residual of the first copy of cases 1 and 10.
#[test]
fn saved_predictions_of_weighted_cases_are_those_of_a_copy() {
    let (engine, _) = run(&format!(
        "{DATA}WEIGHT BY w.\nMIXED y BY g WITH x /FIXED=g x /RANDOM=INTERCEPT | SUBJECT(s) /SAVE=PRED RESID."
    ));
    let data = engine.dataset().unwrap();
    let value = |name: &str, case: usize| match data.variable(name).unwrap().values() {
        statscraft_data::Values::Numeric(v) => v.get(case).unwrap(),
        _ => panic!("{name} is a string"),
    };
    for (case, pred, resid) in [
        (0, 6.2716488065, -0.1716488065),
        (9, 4.7879198086, -0.2879198086),
    ] {
        assert!((value("PRED_1", case) - pred).abs() < 1e-5, "{case}");
        assert!((value("RESID_1", case) - resid).abs() < 1e-5, "{case}");
    }
}

// big.R: the same data with every weight times 1E6, 4E7 cases in all.
#[test]
fn weights_beyond_five_million_cases_are_fitted_without_the_rows() {
    let t = |method: &str| {
        run(&format!(
            "{DATA}COMPUTE n = w * 1E6.\nWEIGHT BY n.\nMIXED y BY g WITH x /FIXED=g x /RANDOM=INTERCEPT | SUBJECT(s) /CRITERIA=MXITER(200) HCONVERGE(1E-9,ABSOLUTE) LCONVERGE(0,ABSOLUTE) PCONVERGE(0,ABSOLUTE) /PRINT=SOLUTION {method}."
        ))
        .1
    };
    // The likelihood is very flat in the variance of the intercept here (4E7 cases, -2LL
    // within 3E-5 over a change of 0.4 percent in it), so the oracle and the fit stop at
    // slightly different values of it: the -2LL, the coefficients and the residual variance
    // are compared closely, that variance and the standard errors that follow from it to 3
    // percent. The start comes from the least squares fit, so a change in its last digits moves
    // the stop: 1.1 percent in the variance costs 2.6E-4 in the -2LL, as the flatness says.
    let check =
        |tables: &[Table], loglik: (&str, f64), rows: &[(&str, f64, f64)], s2: f64, sb2: f64| {
            assert!(
                has_row(tables, loglik.0, &[loglik.1], 1e-9),
                "{}",
                shown(tables)
            );
            for &(label, est, se) in rows {
                assert!(
                    has_row(tables, label, &[est], 1e-5),
                    "{label}\n{}",
                    shown(tables)
                );
                assert!(
                    has_row(tables, label, &[se], 3e-2),
                    "{label}\n{}",
                    shown(tables)
                );
            }
            assert!(
                has_row(tables, "Residual", &[s2], 1e-5),
                "{}",
                shown(tables)
            );
            assert!(
                has_row(tables, "Variance", &[sb2], 3e-2),
                "{}",
                shown(tables)
            );
        };
    check(
        &t(""),
        ("-2 Restricted Log Likelihood", 41637761.523095),
        &[
            ("Intercept", 2.56406073753, 1.06939538421),
            ("[g=a]", -0.117038011017, 1.512353446232),
            ("x", 2.01226230321, 5.04193565804e-05),
        ],
        0.170291208911,
        3.43081932263,
    );
    check(
        &t("/METHOD=ML"),
        ("-2 Log Likelihood", 41637747.082076),
        &[
            ("Intercept", 2.5640606567, 0.873152920168),
            ("[g=a]", -0.117037709701, 1.234824690702),
            ("x", 2.01226230145, 5.04193552363e-05),
        ],
        0.170291200051,
        2.28718799004,
    );
}
