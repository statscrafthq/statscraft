//! LOGLINEAR: the range of a factor is checked on the value as given, and every subcommand,
//! MISSING included, may be repeated and holds for the designs after it. Invented data.

use crate::common::{find, label, num, run_on};

const DATA: &str = "DATA LIST FREE / a b.
BEGIN DATA
1 1
1 2
2 1
2 2
2 2
1 1
2.5 1
0.5 2
1.5 2
END DATA.
";

#[test]
fn a_fraction_outside_the_range_is_out_of_range_and_one_inside_is_truncated() {
    let tables = run_on(DATA, "LOGLINEAR a(1,2) b(1,2) /PRINT=FREQ /DESIGN=a b.\n");
    let info = find(&tables, "Data Information");
    let count = |name: &str| num(&info.rows.iter().find(|r| label(&r[1]) == name).unwrap()[2]);
    // 2.5 and 0.5 are outside 1 to 2; 1.5 is inside and counts as 1
    assert_eq!(count("Valid"), 7.0);
    assert_eq!(count("Out of range"), 2.0);
    let cells = find(&tables, "Cell Counts and Residuals");
    let observed: Vec<f64> = cells.rows.iter().map(|r| num(&r[2])).collect();
    assert_eq!(observed, [2.0, 2.0, 1.0, 2.0]);
}

#[test]
fn missing_holds_for_the_designs_after_it() {
    // b = 2 is user-missing: counted for the first design (INCLUDE), left out for the second
    let tables = run_on(
        &format!("{DATA}MISSING VALUES b (2).\n"),
        "LOGLINEAR a(1,2) b(1,2) /MISSING=INCLUDE /DESIGN=a b /MISSING=EXCLUDE /DESIGN=a.\n",
    );
    assert_eq!(
        tables
            .iter()
            .filter(|t| t.title == "Goodness-of-Fit Tests")
            .count(),
        2
    );
    let infos: Vec<_> = tables
        .iter()
        .filter(|t| t.title == "Data Information")
        .collect();
    assert_eq!(infos.len(), 2, "one per MISSING setting");
    let count = |info: &statscraft_engine::Table, name: &str| {
        num(&info.rows.iter().find(|r| label(&r[1]) == name).unwrap()[2])
    };
    // included: 7 valid, 2.5 and 0.5 out of range
    assert_eq!(
        ["Valid", "Out of range", "Missing"].map(|n| count(infos[0], n)),
        [7.0, 2.0, 0.0]
    );
    // excluded: the five cases with b = 2 are missing, 2.5 is out of range
    assert_eq!(
        ["Valid", "Out of range", "Missing"].map(|n| count(infos[1], n)),
        [3.0, 1.0, 5.0]
    );
    assert!(
        infos[0]
            .caption
            .as_deref()
            .unwrap()
            .contains("Design 1: user-missing values are included")
    );
    assert!(
        infos[1]
            .caption
            .as_deref()
            .unwrap()
            .contains("Design 2: user-missing values are excluded")
    );
}

#[test]
fn a_missing_setting_without_cases_leaves_the_other_designs() {
    // every b is user-missing: the INCLUDE design is fitted, the EXCLUDE one has no case and is
    // left out with a warning, and the first design keeps its output
    let mut engine = statscraft_engine::Engine::default();
    let tables = crate::common::run(
        &mut engine,
        &format!(
            "{DATA}MISSING VALUES b (1, 2).\nLOGLINEAR a(1,2) b(1,2) /MISSING=INCLUDE /DESIGN=a b \
             /MISSING=EXCLUDE /DESIGN=a.\n"
        ),
    );
    assert_eq!(
        tables
            .iter()
            .filter(|t| t.title == "Goodness-of-Fit Tests")
            .count(),
        1
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("so design 2 is not fitted")),
        "{:?}",
        engine.warnings()
    );
}
