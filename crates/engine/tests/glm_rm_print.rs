//! GLM repeated measures: PRINT TEST(MMATRIX) shows the whole transformation, the tests of
//! heteroskedasticity, which belong to a univariate model, are refused with a warning, and
//! PLOT SPREADLEVEL and RESIDUALS come for each dependent variable. Invented data.

use crate::common::find;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

const DATA: &str = "DATA LIST FREE / g y1 y2 y3 y4.
BEGIN DATA
1 10 12 15 13
1 11 12 13 17
1 9 13 15 16
2 9 14 14 18
2 12 15 17 19
2 10 13 16 20
END DATA.
";

fn run(syntax: &str) -> (Vec<Table>, Vec<String>) {
    let (commands, errors) = parse(&format!("{DATA}{syntax}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables.extend(engine.execute(&command.command).unwrap());
    }
    (tables, engine.warnings().to_vec())
}

#[test]
fn mmatrix_shows_the_average_and_every_within_contrast() {
    let (tables, _) = run("GLM y1 y2 y3 y4 BY g /WSFACTOR=time 4 /PRINT=TEST(MMATRIX).\n");
    let t = find(&tables, "Transformation Coefficients (M Matrix)");
    let names: Vec<&str> = t.columns[1..].iter().map(String::as_str).collect();
    assert_eq!(
        names,
        ["Average", "time: Linear", "time: Quadratic", "time: Cubic"]
    );
    // orthonormal polynomials of 4 levels, and the average over the root of 4
    let a = 0.5;
    let (l1, l3) = (3.0 / 20f64.sqrt(), 1.0 / 20f64.sqrt());
    let want = [
        [a, -l1, 0.5, -l3],
        [a, -l3, -0.5, l1],
        [a, l3, -0.5, -l1],
        [a, l1, 0.5, l3],
    ];
    for (row, w) in t.rows.iter().zip(want) {
        for (c, v) in row[1..].iter().zip(w) {
            let Cell::Number(x) = c else { panic!("{c:?}") };
            assert!((x - v).abs() < 1e-12, "{x} vs {v}");
        }
    }
}

#[test]
fn heteroskedasticity_tests_are_refused_with_wsfactor() {
    let (tables, warnings) = run("GLM y1 y2 y3 y4 BY g /WSFACTOR=time 4 /PRINT=MBP WHITE.\n");
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("not available with WSFACTOR")),
        "{warnings:?}"
    );
    assert!(
        !tables
            .iter()
            .any(|t| t.title.contains("Breusch-Pagan") || t.title.contains("White"))
    );
}

/// The charts of a run.
fn charts(syntax: &str) -> (Vec<statscraft_engine::Chart>, Vec<String>) {
    let (commands, errors) = parse(&format!("{DATA}{syntax}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in &commands {
        engine.execute(&command.command).unwrap();
    }
    (engine.take_charts(), engine.warnings().to_vec())
}

#[test]
fn spread_level_and_residual_plots_come_for_each_dependent_variable() {
    let (rm, warnings) =
        charts("GLM y1 y2 y3 y4 BY g /WSFACTOR=time 4 /PLOT=SPREADLEVEL RESIDUALS.\n");
    assert!(!warnings.iter().any(|w| w.contains("PLOT")), "{warnings:?}");
    // per dependent: spread against level by standard deviation and by variance, then the
    // residual plot
    assert_eq!(
        rm.len(),
        12,
        "{:?}",
        rm.iter().map(|c| &c.title).collect::<Vec<_>>()
    );
    // each equals the plots of that variable's own univariate model
    for (j, y) in ["y1", "y2", "y3", "y4"].iter().enumerate() {
        let (own, _) = charts(&format!("GLM {y} BY g /PLOT=SPREADLEVEL RESIDUALS.\n"));
        assert_eq!(own.len(), 3);
        for (k, chart) in own.iter().enumerate() {
            let got = &rm[3 * j + k];
            assert_eq!(got.title, chart.title);
            assert_eq!(got.plot, chart.plot, "{y}: {}", chart.title);
        }
    }
}
