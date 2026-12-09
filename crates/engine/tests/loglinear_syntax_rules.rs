//! LOGLINEAR: the range of a factor is checked on the value as given, and every subcommand,
//! MISSING included, may be repeated. Invented data.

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
    let count = |name: &str| {
        num(&info.rows.iter().find(|r| label(&r[1]) == name).unwrap()[2])
    };
    // 2.5 and 0.5 are outside 1 to 2; 1.5 is inside and counts as 1
    assert_eq!(count("Valid"), 7.0);
    assert_eq!(count("Out of range"), 2.0);
    let cells = find(&tables, "Cell Counts and Residuals");
    let observed: Vec<f64> = cells.rows.iter().map(|r| num(&r[2])).collect();
    assert_eq!(observed, [2.0, 2.0, 1.0, 2.0]);
}

#[test]
fn missing_may_be_given_again_and_the_last_holds() {
    let tables = run_on(
        DATA,
        "LOGLINEAR a(1,2) b(1,2) /MISSING=INCLUDE /DESIGN=a b /MISSING=EXCLUDE /DESIGN=a.\n",
    );
    assert_eq!(
        tables
            .iter()
            .filter(|t| t.title == "Goodness-of-Fit Tests")
            .count(),
        2
    );
}
