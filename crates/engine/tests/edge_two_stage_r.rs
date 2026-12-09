//! 2SLS numerical stability against R on 48 invented cases (y on x1 and x2 with instruments z1,
//! x1 and g, each with a constant): x2 in hundred millions of its unit (times 1E8), in
//! hundred-millionths (times 1E-8) and shifted by 1E6. R solves the same equations on
//! centred, scaled columns and maps the coefficients, their standard errors and the tests back
//! (the residual variance from the raw residuals). The cross-products of a column in other units
//! used to be judged singular by the size of their largest element, and a column far from 0 lost
//! its digits in raw cross-products (the coefficients were out in the fifth digit at a shift of
//! 1E6). Scripts in lab/oracles/edge-2s.

use crate::common::DATA_4 as DATA;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

fn run(transform: &str) -> Vec<Table> {
    let mut engine = Engine::default();
    let (commands, errors) = parse(&format!(
        "{DATA}{transform}2SLS y WITH x1 x2 /INSTRUMENTS=z1 x1 g."
    ));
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

fn check(tables: &[Table], what: &str, expected: &[(&str, &str, f64)]) {
    let table = tables
        .iter()
        .find(|t| t.title == "Coefficients")
        .expect("Coefficients");
    for (row, column, want) in expected {
        let r = table
            .rows
            .iter()
            .position(|r| matches!(&r[0], Cell::Text(t) if t == row))
            .unwrap_or_else(|| panic!("no row {row}"));
        let c = table
            .column_titles()
            .iter()
            .position(|t| t == column)
            .unwrap_or_else(|| panic!("no column {column} in {:?}", table.column_titles()));
        let Cell::Number(got) = table.rows[r][c] else {
            panic!("{row} / {column}: not a number")
        };
        assert!(
            (got - want).abs() <= 1e-8 * want.abs() + 1e-12,
            "{what}: {row} / {column}: {got} is not {want}"
        );
    }
}

#[test]
fn the_unchanged_data_agrees_with_r() {
    check(
        &run(""),
        "base",
        &[
            ("x1", "B", 0.359640168746),
            ("x1", "Std. Error", 0.334915127396),
            ("x1", "t", 1.07382479717),
            ("x1", "Sig.", 0.28862577706),
            ("x2", "B", -0.956167856252),
            ("x2", "Std. Error", 0.553126052862),
            ("x2", "t", -1.72866176038),
            ("x2", "Sig.", 0.0907261173129),
            ("Constant", "B", 11.9291184159),
            ("Constant", "Std. Error", 6.81633848289),
            ("Constant", "t", 1.75007717792),
            ("Constant", "Sig.", 0.0869213868455),
        ],
    );
}

/// z2 = z1 + 2 g spans nothing the other instruments do not: it is left out with a warning and
/// the estimates are those of the base run (R with a generalized inverse of X'X agrees to 1E-11,
/// lab/oracles/2sls-1).
#[test]
fn a_redundant_instrument_is_left_out_with_a_warning() {
    let mut engine = Engine::default();
    let (commands, errors) = parse(&format!(
        "{DATA}COMPUTE z2 = z1 + 2 * g.\n2SLS y WITH x1 x2 /INSTRUMENTS=z1 x1 g z2."
    ));
    assert!(errors.is_empty(), "{errors:?}");
    let mut tables = Vec::new();
    for command in &commands {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error}", command.first_line),
        }
    }
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("instrument z2 is a linear combination")),
        "{:?}",
        engine.warnings()
    );
    check(
        &tables,
        "redundant",
        &[
            ("x1", "B", 0.359640168746),
            ("x1", "Std. Error", 0.334915127396),
            ("x2", "B", -0.956167856252),
            ("x2", "Std. Error", 0.553126052862),
            ("Constant", "B", 11.9291184159),
            ("Constant", "Std. Error", 6.81633848289),
        ],
    );
}

#[test]
fn a_predictor_in_hundred_millions_of_units_agrees_with_r() {
    check(
        &run("COMPUTE x2 = x2 * 1E8.\n"),
        "big",
        &[
            ("x1", "B", 0.359640168746),
            ("x1", "Std. Error", 0.334915127396),
            ("x1", "t", 1.07382479717),
            ("x1", "Sig.", 0.28862577706),
            ("x2", "B", -9.56167856252e-09),
            ("x2", "Std. Error", 5.53126052862e-09),
            ("x2", "t", -1.72866176038),
            ("x2", "Sig.", 0.0907261173129),
            ("Constant", "B", 11.9291184159),
            ("Constant", "Std. Error", 6.81633848289),
            ("Constant", "t", 1.75007717792),
            ("Constant", "Sig.", 0.0869213868455),
        ],
    );
}

#[test]
fn a_predictor_in_hundred_millionths_of_a_unit_agrees_with_r() {
    check(
        &run("COMPUTE x2 = x2 * 1E-8.\n"),
        "small",
        &[
            ("x1", "B", 0.359640168746),
            ("x1", "Std. Error", 0.334915127396),
            ("x1", "t", 1.07382479717),
            ("x1", "Sig.", 0.28862577706),
            ("x2", "B", -95616785.6252),
            ("x2", "Std. Error", 55312605.2862),
            ("x2", "t", -1.72866176038),
            ("x2", "Sig.", 0.0907261173129),
            ("Constant", "B", 11.9291184159),
            ("Constant", "Std. Error", 6.81633848289),
            ("Constant", "t", 1.75007717792),
            ("Constant", "Sig.", 0.0869213868455),
        ],
    );
}

#[test]
fn a_predictor_shifted_by_a_million_agrees_with_r() {
    check(
        &run("COMPUTE x2 = x2 + 1E6.\n"),
        "shift",
        &[
            ("x1", "B", 0.359640168744),
            ("x1", "Std. Error", 0.334915127396),
            ("x1", "t", 1.07382479717),
            ("x1", "Sig.", 0.288625777063),
            ("x2", "B", -0.956167856255),
            ("x2", "Std. Error", 0.553126052864),
            ("x2", "t", -1.72866176038),
            ("x2", "Sig.", 0.090726117313),
            ("Constant", "B", 956179.785374),
            ("Constant", "Std. Error", 553132.737822),
            ("Constant", "t", 1.72866243488),
            ("Constant", "Sig.", 0.0907259953328),
        ],
    );
}
