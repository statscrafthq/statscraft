//! Tests that judge a pivot against the size of the whole matrix drop variables that are on an
//! ordinary scale of their own: salaries near 50000 squared, a clock reading near 1.3E9, items
//! with a variance of 0.02 in a determinant. Expected values come from R scripts in
//! lab/oracles/glm-scale (bp.R, lmatrix.R, hotelling.R), written out here to 8 digits.

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

fn run(syntax: &str) -> Vec<Table> {
    let (commands, errors) = parse(syntax);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables.extend(engine.execute(&command.command).expect("runs"));
    }
    tables
}

/// Whether some row has `label` in a text cell (any row when `label` is empty) and, for every
/// value of `wants`, a number within 1e-6 (relative) of it.
fn has_row(tables: &[Table], label: &str, wants: &[f64]) -> bool {
    tables.iter().flat_map(|t| &t.rows).any(|row| {
        (label.is_empty() || row.iter().any(|c| matches!(c, Cell::Text(s) if s == label)))
            && wants.iter().all(|w| {
                row.iter().any(
                    |c| matches!(c, Cell::Number(n) if (n - w).abs() <= 1e-6 * w.abs().max(1e-3)),
                )
            })
    })
}

/// Every table with its rows, for the message of a failed assertion.
fn titles(tables: &[Table]) -> String {
    tables
        .iter()
        .map(|t| format!("{}: {:?}", t.title, t.rows))
        .collect::<Vec<_>>()
        .join("\n")
}

// bp.R: three groups of six salaries; the auxiliary model is the intercept, the fitted values
// and their squares (rank 3), so every test has 2 degrees of freedom.
#[test]
fn heteroskedasticity_tests_of_salaries_keep_the_intercept_of_the_auxiliary_model() {
    let t = run("DATA LIST FREE /y g.\nBEGIN DATA\n\
         50010 1 50080 1 50030 1 50120 1 50060 1 50040 1\n\
         50150 2 50300 2 50210 2 50420 2 50250 2 50180 2\n\
         50500 3 50900 3 50650 3 51200 3 50700 3 50800 3\n\
         END DATA.\nUNIANOVA y BY g /PRINT=MBP BP F.");
    let names = titles(&t);
    assert!(
        has_row(
            &t,
            "Modified Breusch-Pagan Test",
            &[4.7527188035, 2.0, 0.0928881311]
        ),
        "{names}"
    );
    assert!(
        has_row(&t, "Breusch-Pagan Test", &[10.57861944, 2.0, 0.0050452417]),
        "{names}"
    );
    assert!(
        has_row(&t, "F Test", &[2.6907703171, 2.0, 15.0, 0.1003244701]),
        "{names}"
    );
}

// lmatrix.R: a clock reading near 1.3E9, spread over months, next to a covariate near 1: the
// variance of its slope is 1E-14 of the other's. The joint test of both slopes has 2 degrees of
// freedom, a hypothesis sum of squares of 77.531054 and F 426.45682. This one held before the
// fix as well (the audit's claim of a dropped row did not reproduce); it stays as a guard.
#[test]
fn a_custom_test_keeps_a_variable_measured_in_large_numbers() {
    let rows = [
        (0.5, 0, 3.1),
        (1.0, 3, 4.8),
        (0.5, 1, 3.9),
        (1.5, 4, 6.2),
        (1.0, 2, 5.0),
        (2.0, 6, 7.9),
        (1.5, 5, 6.1),
        (2.5, 7, 9.0),
        (2.0, 6, 7.2),
        (3.0, 9, 10.1),
        (2.5, 8, 9.4),
        (3.5, 10, 11.8),
    ];
    let data: String = rows
        .iter()
        .map(|(x1, t, y)| format!("{x1} {} {y}\n", 1_300_000_000_u64 + 10_000_000 * t))
        .collect();
    let t = run(&format!(
        "DATA LIST FREE /x1 x2 y.\nBEGIN DATA\n{data}END DATA.\n\
         UNIANOVA y WITH x1 x2 /LMATRIX = x1 1; x2 1."
    ));
    let names = titles(&t);
    assert!(
        has_row(&t, "", &[77.53105395, 2.0, 426.45681611]),
        "{names}"
    );
}

// hotelling.R: 20 items of variance 0.02, 30 cases. The determinant of the covariance matrix
// of the differences is 2.8E-35, below the old floor of 1E-30, though the matrix is well
// conditioned. T-squared 18.37651183, F 0.36686321 on 19 and 11 df, significance 0.97340371.
#[test]
fn hotelling_with_small_variances_is_not_dropped_for_its_determinant() {
    let items = 20;
    let names: Vec<String> = (1..=items).map(|j| format!("x{j}")).collect();
    let computes: String = (1..=items)
        .map(|j| {
            format!(
                "COMPUTE x{j} = 0.49 * (MOD(ABS(SIN(12.9898 * i + 78.233 * {j}) * 43758.5453), 1) - 0.5).\n"
            )
        })
        .collect();
    let t = run(&format!(
        "INPUT PROGRAM.\nLOOP #c = 1 TO 30.\nCOMPUTE i = #c.\nEND CASE.\nEND LOOP.\nEND FILE.\nEND INPUT PROGRAM.\n\
         {computes}RELIABILITY /VARIABLES={} /STATISTICS=HOTELLING.",
        names.join(" ")
    ));
    let titles = titles(&t);
    assert!(
        has_row(&t, "", &[18.37651183, 0.36686321, 19.0, 11.0, 0.97340371]),
        "{titles}"
    );
}
