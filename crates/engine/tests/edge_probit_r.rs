//! PROBIT numerical stability against R on 48 invented cases (20 subjects each, three groups, two
//! covariates, one intercept per group, no log transform): a covariate in hundred millions of its
//! unit (dose times 1E8), in hundred-millionths (times 1E-8), and two covariates shifted by 1E6
//! and 5E5. R fits the same model on covariates centred and scaled, takes the observed
//! information from a numerical Hessian of the binomial log likelihood (`numDeriv`), and maps the
//! estimates and their covariance matrix back. Newton's method from 0 used to stop on "the
//! information matrix is singular" for the covariate in hundred millions. Scripts in
//! lab/oracles/edge-pb.

use crate::common::DATA_4 as DATA;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

fn run(transform: &str) -> Vec<Table> {
    let mut engine = Engine::default();
    let (commands, errors) = parse(&format!(
        "{DATA}{transform}PROBIT d OF n BY g(1,3) WITH dose x1 /MODEL=PROBIT /LOG=NONE."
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
        .find(|t| t.title == "Parameter Estimates")
        .expect("Parameter Estimates");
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
            .unwrap_or_else(|| panic!("no column {column}"));
        let Cell::Number(got) = table.rows[r][c] else {
            panic!("{row} / {column}: not a number")
        };
        assert!(
            (got - want).abs() <= 1e-6 * want.abs() + 1e-12,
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
            ("dose", "Estimate", 0.517276191217),
            ("dose", "Std. Error", 0.0294787458271),
            ("dose", "Z", 17.5474287221),
            ("x1", "Estimate", -0.0970883579338),
            ("x1", "Std. Error", 0.0341763460858),
            ("x1", "Z", -2.84080567565),
            ("Intercept, g = 1", "Estimate", -1.53297620958),
            ("Intercept, g = 1", "Std. Error", 0.210736139177),
            ("Intercept, g = 1", "Z", -7.27438689712),
            ("Intercept, g = 2", "Estimate", -1.59229873465),
            ("Intercept, g = 2", "Std. Error", 0.225664382017),
            ("Intercept, g = 2", "Z", -7.05604810302),
            ("Intercept, g = 3", "Estimate", -1.48976419417),
            ("Intercept, g = 3", "Std. Error", 0.22141187854),
            ("Intercept, g = 3", "Z", -6.72847456962),
        ],
    );
}

#[test]
fn a_covariate_in_hundred_millions_of_units_agrees_with_r() {
    check(
        &run("COMPUTE dose = dose * 1E8.\n"),
        "big",
        &[
            ("dose", "Estimate", 5.17276191217e-09),
            ("dose", "Std. Error", 2.94787458271e-10),
            ("dose", "Z", 17.547428722),
            ("x1", "Estimate", -0.0970883579338),
            ("x1", "Std. Error", 0.0341763460862),
            ("x1", "Z", -2.84080567563),
            ("Intercept, g = 1", "Estimate", -1.53297620958),
            ("Intercept, g = 1", "Std. Error", 0.210736139177),
            ("Intercept, g = 1", "Z", -7.2743868971),
            ("Intercept, g = 2", "Estimate", -1.59229873465),
            ("Intercept, g = 2", "Std. Error", 0.225664382019),
            ("Intercept, g = 2", "Z", -7.05604810297),
            ("Intercept, g = 3", "Estimate", -1.48976419417),
            ("Intercept, g = 3", "Std. Error", 0.221411878541),
            ("Intercept, g = 3", "Z", -6.72847456959),
        ],
    );
}

#[test]
fn a_covariate_in_hundred_millionths_of_a_unit_agrees_with_r() {
    check(
        &run("COMPUTE dose = dose * 1E-8.\n"),
        "small",
        &[
            ("dose", "Estimate", 51727619.1217),
            ("dose", "Std. Error", 2947874.58271),
            ("dose", "Z", 17.5474287221),
            ("x1", "Estimate", -0.0970883579338),
            ("x1", "Std. Error", 0.0341763460859),
            ("x1", "Z", -2.84080567565),
            ("Intercept, g = 1", "Estimate", -1.53297620958),
            ("Intercept, g = 1", "Std. Error", 0.210736139176),
            ("Intercept, g = 1", "Z", -7.27438689715),
            ("Intercept, g = 2", "Estimate", -1.59229873465),
            ("Intercept, g = 2", "Std. Error", 0.225664382018),
            ("Intercept, g = 2", "Z", -7.05604810301),
            ("Intercept, g = 3", "Estimate", -1.48976419417),
            ("Intercept, g = 3", "Std. Error", 0.22141187854),
            ("Intercept, g = 3", "Z", -6.72847456963),
        ],
    );
}

#[test]
fn covariates_shifted_far_from_zero_agrees_with_r() {
    check(
        &run("COMPUTE dose = dose + 1E6.\nCOMPUTE x1 = x1 + 5E5.\n"),
        "shift",
        &[
            ("dose", "Estimate", 0.517276191217),
            ("dose", "Std. Error", 0.0294787458272),
            ("dose", "Z", 17.547428722),
            ("x1", "Estimate", -0.0970883579325),
            ("x1", "Std. Error", 0.0341763460856),
            ("x1", "Z", -2.84080567564),
            ("Intercept, g = 1", "Estimate", -468733.545227),
            ("Intercept, g = 1", "Std. Error", 32144.6555627),
            ("Intercept, g = 1", "Z", -14.5820055316),
            ("Intercept, g = 2", "Estimate", -468733.60455),
            ("Intercept, g = 2", "Std. Error", 32144.6728005),
            ("Intercept, g = 2", "Z", -14.5819995574),
            ("Intercept, g = 3", "Estimate", -468733.502015),
            ("Intercept, g = 3", "Std. Error", 32144.6687325),
            ("Intercept, g = 3", "Z", -14.581998213),
        ],
    );
}
