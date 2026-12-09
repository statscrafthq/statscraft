//! GLM repeated measures: PRINT TEST(MMATRIX) shows the whole transformation (with the one of
//! MMATRIX, if given, before it), and the tests of heteroskedasticity, which belong to a univariate
//! model, are refused with a warning. Invented data.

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

#[test]
fn mmatrix_of_its_own_comes_with_the_wsfactor_transformation() {
    // in repeated measures the set of M matrices always holds the one of WSFACTOR, after the one
    // MMATRIX gives
    let (tables, _) = run(
        "GLM y1 y2 y3 y4 BY g /WSFACTOR=time 4 /MMATRIX=\"first two\" y1 1 y2 -1 \
         /PRINT=TEST(MMATRIX).\n",
    );
    let m: Vec<&Table> = tables
        .iter()
        .filter(|t| t.title == "Transformation Coefficients (M Matrix)")
        .collect();
    assert_eq!(m.len(), 2, "MMATRIX's and WSFACTOR's");
    assert_eq!(m[0].columns[1..], ["first two"]);
    assert_eq!(
        m[1].columns[1..],
        ["Average", "time: Linear", "time: Quadratic", "time: Cubic"]
    );
    assert!(m[1].caption.as_deref().unwrap_or("").contains("WSFACTOR"));
}
