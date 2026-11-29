//! QUANTILE REGRESSION numerical stability against R (`quantreg::rq`, the Barrodale-Roberts
//! simplex) on 48 invented cases (y on x1 and x2): x2 in hundred millions of its unit (times
//! 1E8) and in hundred-millionths (times 1E-8), at the median and at the first quartile. R fits
//! standardized columns and maps the coefficients back (a quantile regression is equivariant to a
//! linear change of its columns). The standard errors of the engine's own estimator (the
//! sparsity from the residual quantiles, checked elsewhere against the algorithm's formulas) must
//! move with the units as the coefficients do, so the scaled runs are held to the unscaled
//! standard errors times the scale. The simplex used to stop on "the design has no full set of
//! independent cases" for a column in hundred millions, and gave an empty standard error for
//! one in hundred-millionths. Scripts in lab/oracles/edge-qr.

use crate::common::DATA_4 as DATA;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

fn run(transform: &str, quantile: &str) -> Vec<Table> {
    let mut engine = Engine::default();
    let (commands, errors) = parse(&format!(
        "{DATA}{transform}QUANTILE REGRESSION y WITH x1 x2 /CRITERIA QUANTILE={quantile}."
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

/// The coefficient and standard error of each parameter row.
fn estimates(tables: &[Table]) -> Vec<(f64, f64)> {
    let table = tables
        .iter()
        .find(|t| t.title == "Parameter Estimates")
        .expect("Parameter Estimates");
    let titles = table.column_titles();
    let at = |name: &str| titles.iter().position(|t| t == name).expect("column");
    let (b, se) = (at("Coefficient"), at("Std. Error"));
    table
        .rows
        .iter()
        .map(|r| match (&r[b], &r[se]) {
            (Cell::Number(b), Cell::Number(se)) => (*b, *se),
            other => panic!("not numbers: {other:?}"),
        })
        .collect()
}

fn near(got: f64, want: f64, what: &str) {
    assert!(
        (got - want).abs() <= 1e-7 * want.abs() + 1e-14,
        "{what}: {got} is not {want}"
    );
}

/// The coefficients of R for the three parameters, and the scale of x2 against the unscaled run.
fn check(transform: &str, quantile: &str, scale: f64, r: [f64; 3]) {
    let plain = estimates(&run("", quantile));
    let got = estimates(&run(transform, quantile));
    let factors = [1.0, 1.0, scale];
    for i in 0..3 {
        near(got[i].0, r[i], &format!("coefficient {i}"));
        near(
            got[i].1,
            plain[i].1 * factors[i],
            &format!("standard error {i}"),
        );
    }
}

#[test]
fn the_unchanged_data_agrees_with_r() {
    check(
        "",
        "0.5",
        1.0,
        [3.93917913211, 0.636015254739, -0.3176898203],
    );
}

#[test]
fn a_predictor_in_hundred_millions_of_units_agrees_with_r() {
    check(
        "COMPUTE x2 = x2 * 1E8.\n",
        "0.5",
        1e-08,
        [3.93917913211, 0.636015254739, -3.176898203e-09],
    );
}

#[test]
fn a_predictor_in_hundred_millionths_of_a_unit_agrees_with_r() {
    check(
        "COMPUTE x2 = x2 * 1E-8.\n",
        "0.5",
        100000000.0,
        [3.93917913211, 0.636015254739, -31768982.03],
    );
}

#[test]
fn the_first_quartile_agrees_with_r() {
    check(
        "",
        "0.25",
        1.0,
        [4.09196111237, 0.504953571471, -0.328632718668],
    );
}
