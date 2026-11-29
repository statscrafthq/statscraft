//! Statistics that do not change when a variable is moved by a constant must not change when
//! the variable sits far from 0: sums of squares taken from raw values lose every digit there.
//! Expected values come from lab/oracles/centred-sums/centred.R and the hand formulas written in
//! it: F = (4 / 1) / (1 / 2) = 8, eta = sqrt(4 / 5) and r = 2 / sqrt(5) (both 0.894427191).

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

/// Whether some row has `label` in a text cell and, for every value of `wants`, a number within
/// `tolerance` (relative) of it.
fn has_row(tables: &[Table], label: &str, wants: &[f64], tolerance: f64) -> bool {
    tables.iter().flat_map(|t| &t.rows).any(|row| {
        row.iter().any(|c| matches!(c, Cell::Text(s) if s == label))
            && wants.iter().all(|w| {
                row.iter().any(|c| {
                    matches!(c, Cell::Number(n) if (n - w).abs() <= tolerance * w.abs().max(1e-3))
                })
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

#[test]
fn means_anova_does_not_depend_on_where_the_values_are() {
    for shift in ["1E8", "1E9"] {
        let t = run(&format!(
            "DATA LIST FREE /y g.\nBEGIN DATA\n1 1 2 1 3 2 4 2\nEND DATA.\nCOMPUTE y = y + {shift}.\n\
             MEANS y BY g /STATISTICS=ANOVA."
        ));
        assert!(
            has_row(&t, "Between Groups", &[4.0, 8.0], 1e-6),
            "{shift}: {}",
            shown(&t)
        );
    }
}

#[test]
fn eta_and_pearson_of_a_crosstabulation_do_not_depend_on_where_the_values_are() {
    let t = run(
        "DATA LIST FREE /y g.\nBEGIN DATA\n1 1 2 1 3 2 4 2\nEND DATA.\nCOMPUTE y = y + 1E9.\n\
         CROSSTABS g BY y /STATISTICS=ETA CORR.",
    );
    let r = 0.894427191;
    // eta of y on g; the other way round every y is alone in its category, so eta is 1
    assert!(has_row(&t, "y Dependent", &[r], 1e-6), "{}", shown(&t));
    assert!(has_row(&t, "g Dependent", &[1.0], 1e-6), "{}", shown(&t));
    assert!(has_row(&t, "Pearson's R", &[r], 1e-6), "{}", shown(&t));
}

// Seconds near 1.38E10: 0, 0.2, 0.4, 0.6 further on. R: W 0.9929120, p 0.9718771 (the values
// are held to about 2E-6 at that size, which moves W by 1E-5).
#[test]
fn shapiro_wilk_of_clock_readings_is_not_left_out() {
    let t = run(
        "DATA LIST FREE /x.\nBEGIN DATA\n0 0.2 0.4 0.6\nEND DATA.\nCOMPUTE x = x + 1.38E10.\n\
         EXAMINE x /PLOT=NPPLOT.",
    );
    assert!(
        has_row(&t, "x", &[0.9929120068, 0.9718770576], 1e-3),
        "{}",
        shown(&t)
    );
}

// The score statistic of x = 1E9 + 1..12 in the constant-only model; R's anova(test = "Rao").
#[test]
fn the_logistic_score_test_does_not_depend_on_where_the_covariate_is() {
    let rows: String = [0, 0, 1, 0, 0, 1, 1, 0, 1, 1, 1, 1]
        .iter()
        .enumerate()
        .map(|(i, y)| format!("{y} {}\n", 1_000_000_000_u64 + i as u64 + 1))
        .collect();
    let t = run(&format!(
        "DATA LIST FREE /y x.\nBEGIN DATA\n{rows}END DATA.\nLOGISTIC REGRESSION y WITH x."
    ));
    assert!(
        has_row(&t, "x", &[4.4955045081, 0.0339840844], 1e-6),
        "{}",
        shown(&t)
    );
}

// Two dependents near 1E7 with noise of about 1: Pillai's trace of the factor, R's manova.
#[test]
fn multivariate_tests_do_not_depend_on_where_the_dependents_are() {
    let y1 = [3.1, 4.8, 3.9, 6.2, 5.0, 4.4, 7.9, 6.1, 9.0, 7.2, 8.4, 6.6];
    let y2 = [1.2, 2.9, 2.1, 1.7, 3.4, 2.6, 4.8, 3.3, 5.9, 4.1, 5.2, 3.8];
    let rows: String = (0..12)
        .map(|i| format!("{} {} {}\n", y1[i], y2[i], 1 + i / 6))
        .collect();
    let t = run(&format!(
        "DATA LIST FREE /y1 y2 a.\nBEGIN DATA\n{rows}END DATA.\nCOMPUTE y1 = y1 + 1E7.\nCOMPUTE y2 = y2 + 1E7.\n\
         GLM y1 y2 BY a."
    ));
    assert!(
        has_row(
            &t,
            "Pillai's Trace",
            &[0.7113189261, 11.0881365501, 2.0, 9.0, 0.0037314911],
            1e-6
        ),
        "{}",
        shown(&t)
    );
}
