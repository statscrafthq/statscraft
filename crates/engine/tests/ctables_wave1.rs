//! CTABLES rules found by an independent audit, each on a few invented cases:
//! - a blank EMPTY does not hide a TOTALN, or a percentage of it, that is above zero;
//! - the chi-square test and the column proportion test need two different variables and, with
//!   weights, weighted counts or weighted simple row or column percentages in the table;
//! - MEAN.SE and SUM.SE exist when the weight of the cell rounds to 1 (only a limit needs more)
//!   and is above 1 (the variance divides by W - 1);
//! - EMPTY=EXCLUDE judges a category by the cases that carry weight;
//! - KEY=LABEL puts the values without a label after the labelled ones, in both orders.
//!
//! The numbers are written out in comments from the formulas of the manual; the standard error
//! case is the one of lab/oracles/wave1-audit/ctables_check.R (R: 9.354143), as is the
//! chi-square of 3 on weights (1.4 -> 1, 2 -> 2) for the same table by itself.

use crate::common::{error, near, row_keys, run_on};
use statscraft_engine::{Cell, Table};

/// The numbers of a row after its headers, None for an empty cell.
fn cells(table: &Table, row: usize) -> Vec<Option<f64>> {
    table.rows[row][table.row_headers..]
        .iter()
        .map(|c| match c {
            Cell::Number(n) => Some(*n),
            // FORMAT MISSING: a statistic that cannot be computed shows a period
            Cell::Empty => None,
            Cell::Text(t) if t == "." => None,
            other => panic!("not a number: {other:?}"),
        })
        .collect()
}

const SET: &str = "DATA LIST FREE / g b x w m1 m2.
BEGIN DATA
1 . 10 0.7 0 0
1 . 20 0.7 0 0
2 1 30 1.0 1 0
2 2 40 1.0 0 1
END DATA.
MRSETS /MDGROUP NAME=$m VARIABLES=m1 m2 VALUE=1.
WEIGHT BY w.
";

#[test]
fn blank_empty_keeps_a_total_n_that_is_above_zero() {
    // g = 1 has no response in the set: its cases (weights 0.7 + 0.7 = 1.4) are in TOTALN only,
    // so its row total n is 1.4 and ROWPCT.TOTALN = 1.4 / 1.4 = 100%; its counts are 0
    let blank = run_on(
        SET,
        "CTABLES /FORMAT EMPTY=BLANK /TABLE g BY $m [COUNT, ROWPCT.TOTALN] \
         /CATEGORIES VARIABLES=$m TOTAL=YES.",
    );
    let zero = run_on(
        SET,
        "CTABLES /FORMAT EMPTY=ZERO /TABLE g BY $m [COUNT, ROWPCT.TOTALN] \
         /CATEGORIES VARIABLES=$m TOTAL=YES.",
    );
    // columns: m1 count, m1 %, m2 count, m2 %, total count, total %
    let (b, z) = (cells(&blank[0], 0), cells(&zero[0], 0));
    assert_eq!(b[..5], [None; 5], "the counts of 0 are blank");
    assert_eq!(b[5], Some(100.0));
    assert_eq!(z[4], Some(0.0));
    assert_eq!(z[5], Some(100.0));

    let blank = run_on(
        SET,
        "CTABLES /FORMAT EMPTY=BLANK /TABLE x [VALIDN, TOTALN] > g BY b \
         /CATEGORIES VARIABLES=b TOTAL=YES.",
    );
    // columns: 1 valid, 1 total, 2 valid, 2 total, all valid, all total; g = 1 has no valid x
    // in b = 1 or 2 (b is missing) but its 1.4 weight cases are in the total column
    let row = cells(&blank[0], 0);
    assert_eq!(row[..5], [None; 5]);
    near(row[5].expect("TOTALN of g = 1"), 1.4, "TOTALN");
}

const WEIGHTED: &str = "DATA LIST FREE / g b w.
BEGIN DATA
1 1 10
1 2 2
2 1 2
2 2 10
END DATA.
WEIGHT BY w.
";

#[test]
fn the_proportion_test_needs_weighted_counts_when_the_cases_are_weighted() {
    // one case in each cell, so UCOUNT shows 1, 1 / 1, 1: no column differs. The test works
    // from the weights 10 and 2, which the table does not show
    let e = error(
        WEIGHTED,
        "CTABLES /TABLE g [UCOUNT] BY b /COMPARETEST TYPE=PROP.",
    );
    assert!(e.contains("weighted counts"), "{e}");
    // with the weighted count in the table the same test runs and finds the columns different
    let tables = run_on(
        WEIGHTED,
        "CTABLES /TABLE g [COUNT] BY b /COMPARETEST TYPE=PROP.",
    );
    assert_eq!(tables.len(), 2, "{tables:?}");
    // a weighted simple column percentage is as good as the count
    let tables = run_on(
        WEIGHTED,
        "CTABLES /TABLE g [COLPCT.COUNT] BY b /COMPARETEST TYPE=PROP.",
    );
    assert_eq!(tables.len(), 2);
}

#[test]
fn the_chi_square_test_needs_two_different_variables() {
    let e = error(
        WEIGHTED,
        "CTABLES /TABLE g [COUNT] BY g /SIGTEST TYPE=CHISQUARE.",
    );
    assert!(e.contains("two different variables"), "{e}");
    let e = error(
        WEIGHTED,
        "CTABLES /TABLE g [UCOUNT] BY b /SIGTEST TYPE=CHISQUARE.",
    );
    assert!(e.contains("weighted counts"), "{e}");
    // weights 10, 2, 2, 10 (N = 24, expected 6 and 6): chi-square = 4 * (10 - 6)^2 / 6 = 10.667
    let tables = run_on(
        WEIGHTED,
        "CTABLES /TABLE g [COUNT] BY b /SIGTEST TYPE=CHISQUARE.",
    );
    let Cell::Number(value) = tables[1].rows[0][2] else {
        panic!("{:?}", tables[1].rows[0]);
    };
    near(value, 64.0 / 6.0, "chi-square");
}

#[test]
fn unweighted_tests_still_work_from_counts_or_percentages() {
    let data = "DATA LIST FREE / g b.
BEGIN DATA
1 1
1 1
1 2
2 1
2 2
2 2
END DATA.
";
    for summary in ["COUNT", "UCOUNT", "ROWPCT.COUNT", "COLPCT.COUNT"] {
        let tables = run_on(
            data,
            &format!("CTABLES /TABLE g [{summary}] BY b /SIGTEST TYPE=CHISQUARE."),
        );
        assert_eq!(tables.len(), 2, "{summary}");
    }
    let e = error(
        data,
        "CTABLES /TABLE g [TABLEPCT.COUNT] BY b /SIGTEST TYPE=CHISQUARE.",
    );
    assert!(e.contains("counts or row or column percentages"), "{e}");
}

#[test]
fn a_cell_that_weighs_between_1_and_1_5_has_standard_errors() {
    // x = 10, 20 with weights 0.7 and 0.7: W = 1.4 rounds to 1; mean 15; the sum of squares
    // about the mean is 0.7 * 25 + 0.7 * 25 = 35; s^2 = 35 / (1.4 - 1) = 87.5; s = 9.354143;
    // MEAN.SE = s / sqrt(1), SUM.SE = sqrt(1) * s
    let data = "DATA LIST FREE / g x w.
BEGIN DATA
1 10 0.7
1 20 0.7
END DATA.
WEIGHT BY w.
";
    let tables = run_on(
        data,
        "CTABLES /TABLE x [MEAN, SEMEAN, MEAN.SE, SUM.SE, MEAN.LCL] BY g.",
    );
    let row = cells(&tables[0], 0);
    let s = 87.5_f64.sqrt();
    near(row[0].unwrap(), 15.0, "mean");
    near(row[1].unwrap(), s, "SEMEAN");
    near(row[2].unwrap(), s, "MEAN.SE");
    near(row[3].unwrap(), s, "SUM.SE");
    // a limit needs a t quantile with W' - 1 = 0 degrees of freedom, which does not exist
    assert_eq!(row[4], None);
}

#[test]
fn a_cell_that_weighs_1_or_less_has_no_standard_error() {
    // x = 4, 9 with weights 0.35 and 0.35: W = 0.7 rounds to 1, but the variance divides by
    // W - 1 = -0.3, so there is no standard deviation and no standard error or limit, as for
    // SEMEAN; the mean is (0.35 * 4 + 0.35 * 9) / 0.7 = 6.5. Before, MEAN.SE and SUM.SE were a
    // NaN shown as a letter in the table and in the Excel file.
    let data = "DATA LIST FREE / g x w.
BEGIN DATA
1 4 0.35
1 9 0.35
END DATA.
VARIABLE LEVEL x (SCALE).
WEIGHT BY w.
";
    let tables = run_on(
        data,
        "CTABLES /TABLE x [MEAN, STDDEV, SEMEAN, MEAN.SE, SUM.SE, MEAN.LCL, SUM.UCL] BY g.",
    );
    let row = cells(&tables[0], 0);
    near(row[0].unwrap(), 6.5, "mean");
    assert_eq!(row[1..], [None::<f64>; 6]);
}

#[test]
fn empty_exclude_ignores_cases_without_weight() {
    // 3 has weight 0, 4 a negative weight, 5 a missing weight: they carry no weight, so the
    // procedure does not see them and their values are not categories
    let data = "DATA LIST FREE / g w.
BEGIN DATA
1 1
2 1
3 0
4 -1
5 .
6 2
END DATA.
WEIGHT BY w.
";
    let exclude = run_on(
        data,
        "CTABLES /TABLE g [COUNT] /CATEGORIES VARIABLES=g EMPTY=EXCLUDE.",
    );
    assert_eq!(row_keys(&exclude[0]), ["g / 1.00", "g / 2.00", "g / 6.00"]);
    assert_eq!(cells(&exclude[0], 2), [Some(2.0)]);
    // EMPTY=INCLUDE lists the values of the cases with weight, and an unlabelled value that
    // only cases without weight have is not in the data the procedure sees
    let include = run_on(data, "CTABLES /TABLE g [COUNT].");
    assert_eq!(row_keys(&include[0]), ["g / 1.00", "g / 2.00", "g / 6.00"]);
    // a labelled value is an empty category whatever the cases without weight hold
    let labelled = format!("{data}VALUE LABELS g 3 'three'.\n");
    let include = run_on(&labelled, "CTABLES /TABLE g [COUNT].");
    assert_eq!(
        row_keys(&include[0]),
        ["g / 1.00", "g / 2.00", "g / three", "g / 6.00"]
    );
    assert_eq!(cells(&include[0], 2), [Some(0.0)]);
}

#[test]
fn empty_exclude_of_a_dichotomy_set_ignores_cases_without_weight() {
    // m2 is 1 only in a case of weight 0, so its count is 0 and EMPTY=EXCLUDE drops it
    let data = "DATA LIST FREE / m1 m2 w.
BEGIN DATA
1 0 1
0 1 0
END DATA.
MRSETS /MDGROUP NAME=$m VARIABLES=m1 m2 VALUE=1.
WEIGHT BY w.
";
    let tables = run_on(
        data,
        "CTABLES /TABLE $m [COUNT] /CATEGORIES VARIABLES=$m EMPTY=EXCLUDE.",
    );
    assert_eq!(tables[0].rows.len(), 1, "{:?}", row_keys(&tables[0]));
}

#[test]
fn key_label_puts_unlabelled_values_after_the_labelled_ones() {
    // 1, 2 and 10 have no label; 3 is Beta and 4 is Alpha. Labelled values sort by label,
    // the others by value after them; descending reverses both groups, the unlabelled ones
    // staying last
    let data = "DATA LIST FREE / g.
BEGIN DATA
1
2
3
4
10
END DATA.
VALUE LABELS g 3 'Beta' 4 'Alpha'.
";
    let up = run_on(
        data,
        "CTABLES /TABLE g [COUNT] /CATEGORIES VARIABLES=g ORDER=A KEY=LABEL.",
    );
    assert_eq!(
        row_keys(&up[0]),
        ["g / Alpha", "g / Beta", "g / 1.00", "g / 2.00", "g / 10.00"]
    );
    let down = run_on(
        data,
        "CTABLES /TABLE g [COUNT] /CATEGORIES VARIABLES=g ORDER=D KEY=LABEL.",
    );
    assert_eq!(
        row_keys(&down[0]),
        ["g / Beta", "g / Alpha", "g / 10.00", "g / 2.00", "g / 1.00"]
    );
}

#[test]
fn a_percentage_of_the_responses_of_a_set_gives_the_tests_their_counts() {
    // the shipped example reads COLPCT.RESPONSES.COUNT of a set by a category: it must be tested
    let data = "DATA LIST FREE / g m1 m2.
BEGIN DATA
1 1 0
1 1 1
1 0 1
2 0 1
2 1 0
2 0 1
2 1 1
1 1 0
END DATA.
MRSETS /MDGROUP NAME=$m VARIABLES=m1 m2 VALUE=1.
";
    for test in ["/SIGTEST TYPE=CHISQUARE", "/COMPARETEST TYPE=PROP"] {
        let tables = run_on(
            data,
            &format!("CTABLES /TABLE $m [COLPCT.RESPONSES.COUNT PCT5.1] BY g {test}."),
        );
        assert!(tables.len() > 1, "{test}: no test table");
    }
    // a percentage of the valid N is not one the tests work from
    let e = error(
        data,
        "CTABLES /TABLE $m [COLPCT.VALIDN PCT5.1] BY g /SIGTEST TYPE=CHISQUARE.",
    );
    assert!(e.contains("nothing is left to test"), "{e}");
}

#[test]
fn a_statistic_that_cannot_be_computed_shows_a_period() {
    // g = 1 has one case: its standard deviation has no value, and a cell with cases shows the
    // text of FORMAT MISSING, a period by default
    let data = "DATA LIST FREE / g x.
BEGIN DATA
1 4
2 4
2 9
END DATA.
VARIABLE LEVEL x (SCALE).
";
    let shown = |syntax: &str| -> Vec<Vec<Cell>> {
        let tables = run_on(data, syntax);
        tables[0]
            .rows
            .iter()
            .map(|r| r[tables[0].row_headers..].to_vec())
            .collect()
    };
    let rows = shown("CTABLES /TABLE g [C] > x [COUNT, MEAN, STDDEV].");
    assert_eq!(
        rows[0],
        [Cell::Number(1.0), Cell::Number(4.0), Cell::Text(".".into())]
    );
    assert!(matches!(rows[1][2], Cell::Number(_)), "{:?}", rows[1]);
    let rows = shown("CTABLES /FORMAT MISSING='n/a' /TABLE g [C] > x [COUNT, MEAN, STDDEV].");
    assert_eq!(rows[0][2], Cell::Text("n/a".into()));
}

#[test]
fn the_totals_of_a_set_have_validn_and_totaln() {
    // the second case has no response: it is out of the set's count but in its total n, as
    // for a categorical variable; ETOTALN stays out of sets
    let data = "DATA LIST FREE / m1 m2 g.
BEGIN DATA
1 0 1
0 0 2
END DATA.
MRSETS /MDGROUP NAME=$m VARIABLES=m1 m2 VALUE=1.
";
    let tables = run_on(
        data,
        "CTABLES /TABLE $m [COUNT, TOTALS [COUNT, VALIDN, TOTALN]] /CATEGORIES VARIABLES=$m TOTAL=YES.",
    );
    // the total row: COUNT 1, then VALIDN, then TOTALN 2
    let t = &tables[0];
    let total: Vec<f64> = t.rows[t.rows.len() - 1][t.row_headers..]
        .iter()
        .filter_map(|c| match c {
            Cell::Number(n) => Some(*n),
            _ => None,
        })
        .collect();
    assert_eq!(total.len(), 3, "{:?}", t.rows);
    assert_eq!((total[0], total[2]), (1.0, 2.0), "{total:?}");
    let e = error(
        data,
        "CTABLES /TABLE $m [COUNT, TOTALS [ETOTALN]] /CATEGORIES VARIABLES=$m TOTAL=YES.",
    );
    assert!(e.contains("ETOTALN"), "{e}");
}

#[test]
fn quoted_dates_and_quoted_ranges_name_categories() {
    // a date is written in quotes in the variable's format, in a category list and in a
    // computed category; a range takes quoted ends, by text order for a string variable
    let data = "DATA LIST FREE / d (DATE11) s (A8) g.
BEGIN DATA
15-OCT-1582 a 1
01-JAN-2020 b 1
01-JAN-2020 m 2
31-DEC-9999 z 2
END DATA.
";
    let counts = |syntax: &str| -> Vec<f64> {
        let tables = run_on(data, syntax);
        let t = &tables[0];
        t.rows
            .iter()
            .map(|r| match r.last() {
                Some(Cell::Number(n)) => *n,
                other => panic!("{other:?} in {:?}", t.rows),
            })
            .collect()
    };
    assert_eq!(
        counts(
            "CTABLES /TABLE d [C][COUNT] /CATEGORIES VARIABLES=d ['01-JAN-2020', '15-OCT-1582']."
        ),
        [2.0, 1.0]
    );
    assert_eq!(
        counts(
            "CTABLES /PCOMPUTE &x=EXPR(['01-JAN-2020'] + ['15-OCT-1582']) \
             /TABLE d [C][COUNT] /CATEGORIES VARIABLES=d [OTHERNM, &x]."
        ),
        [1.0, 2.0, 1.0, 3.0]
    );
    assert_eq!(
        counts("CTABLES /TABLE d [C][COUNT] /CATEGORIES VARIABLES=d ['01-JAN-2000' THRU HI]."),
        [2.0, 1.0]
    );
    assert_eq!(
        counts("CTABLES /TABLE s [COUNT] /CATEGORIES VARIABLES=s ['a' THRU 'm']."),
        [1.0, 1.0, 1.0]
    );
    assert_eq!(
        counts("CTABLES /TABLE s [COUNT] /CATEGORIES VARIABLES=s [LO THRU 'b', 'z']."),
        [1.0, 1.0, 1.0]
    );
    assert_eq!(
        counts(
            "CTABLES /PCOMPUTE &early=EXPR([LO THRU 'm']) \
             /TABLE s [COUNT] /CATEGORIES VARIABLES=s [OTHERNM, &early]."
        ),
        [1.0, 1.0, 1.0, 1.0, 3.0]
    );
    let e = error(
        data,
        "CTABLES /TABLE g [COUNT] /CATEGORIES VARIABLES=g ['1'].",
    );
    assert!(e.contains("g is numeric"), "{e}");
    let e = error(
        data,
        "CTABLES /TABLE d [C][COUNT] /CATEGORIES VARIABLES=d ['2020-13-45'].",
    );
    assert!(e.contains("not a value in the DATE11 format of d"), "{e}");
}
