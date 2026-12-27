//! The median under weights below 1 and the sum beyond the range of numbers, the same in every
//! procedure that prints them.
//!
//! Median: the Algorithms manual gives MEANS the rule of FREQUENCIES. With the values sorted, the
//! cumulated weights cc and t = (W + 1) / 2, take x1 with cc1 <= t < cc2 (cc2 at the next value
//! x2); the median is x2 when t - cc1 >= 1, else (1 - g) x1 + g x2 with g = t - cc1. The step g
//! is not divided by the weight of x2, as EXAMINE's HAVERAGE does for weights below 1.
//! For y = 10, 20, 30 with weights 1, 0.5, 0.7: W = 2.2, t = 1.6, cc = 1, 1.5, 2.2, so
//! x1 = 20, g = 0.1 and the median is 0.9 * 20 + 0.1 * 30 = 21.
//!
//! Sum: the sum of 1E308 and 1E308 is beyond the largest number, so it is empty, never 0; a
//! variable without valid values keeps its sum of 0 in DESCRIPTIVES.

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

fn run(source: &str) -> Vec<Table> {
    let mut engine = Engine::default();
    let (commands, errors) = parse(source);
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

/// The cell of the first row whose first cell is `row` under the column headed `column`, in the
/// first table whose title starts with `title`.
fn cell(tables: &[Table], title: &str, row: &str, column: &str) -> Cell {
    let table = tables
        .iter()
        .find(|t| t.title.starts_with(title))
        .unwrap_or_else(|| panic!("no table {title}: {tables:#?}"));
    let c = table
        .columns
        .iter()
        .position(|h| h == column)
        .unwrap_or_else(|| panic!("no column {column}: {table:#?}"));
    let r = table
        .rows
        .iter()
        .find(|r| r[0] == Cell::Text(row.into()))
        .unwrap_or_else(|| panic!("no row {row}: {table:#?}"));
    r[c].clone()
}

const WEIGHTED: &str = "DATA LIST FREE /y w g.
BEGIN DATA.
10 1 1 20 0.5 1 30 0.7 1
END DATA.
WEIGHT BY w.
";

#[test]
fn the_median_under_weights_below_one_is_that_of_frequencies() {
    let tables = run(&format!(
        "{WEIGHTED}FREQUENCIES y /FORMAT=NOTABLE /STATISTICS=MEDIAN.
MEANS y BY g /CELLS=MEDIAN.
"
    ));
    let median = |c: Cell| match c {
        Cell::Number(n) => n,
        other => panic!("{other:?}"),
    };
    let frequencies = median(cell(&tables, "Statistics", "Median", "y"));
    assert!((frequencies - 21.0).abs() < 1e-12, "{frequencies}");
    let means = median(cell(&tables, "Report", "Total", "Median"));
    assert!((means - 21.0).abs() < 1e-12, "{means}");
}

#[test]
fn a_sum_beyond_the_largest_number_is_empty_and_the_sum_of_nothing_is_zero() {
    let tables = run("DATA LIST FREE /x z g.
BEGIN DATA.
1E308 . 1 1E308 . 1
END DATA.
DESCRIPTIVES x z /STATISTICS=MEAN SUM.
FREQUENCIES x /FORMAT=NOTABLE /STATISTICS=MEAN SUM.
MEANS x BY g /CELLS=MEAN SUM.
");
    for mean in [
        cell(&tables, "Descriptive Statistics", "x", "Mean"),
        cell(&tables, "Statistics", "Mean", "x"),
        cell(&tables, "Report", "Total", "Mean"),
    ] {
        assert_eq!(mean, Cell::Number(1e308));
    }
    assert_eq!(
        cell(&tables, "Descriptive Statistics", "z", "Mean"),
        Cell::Empty
    );
    assert_eq!(
        cell(&tables, "Descriptive Statistics", "x", "Sum"),
        Cell::Empty
    );
    assert_eq!(
        cell(&tables, "Descriptive Statistics", "z", "Sum"),
        Cell::Number(0.0)
    );
    assert_eq!(cell(&tables, "Statistics", "Sum", "x"), Cell::Empty);
    assert_eq!(cell(&tables, "Report", "Total", "Sum"), Cell::Empty);
}

#[test]
fn a_representable_remainder_survives_cancellation_in_either_order() {
    for values in ["1E308 1E308 -1E308 -1E308 1", "1 -1E308 1E308 -1E308 1E308"] {
        let tables = run(&format!(
            "DATA LIST FREE /x.
BEGIN DATA.
{values}
END DATA.
DESCRIPTIVES x /STATISTICS=MEAN SUM.
"
        ));
        assert_eq!(
            cell(&tables, "Descriptive Statistics", "x", "Sum"),
            Cell::Number(1.0)
        );
        assert_eq!(
            cell(&tables, "Descriptive Statistics", "x", "Mean"),
            Cell::Number(0.2)
        );
    }
}

#[test]
fn weighted_sum_and_mean_round_independently() {
    let tiny = Cell::Number(f64::from_bits(1));
    let large = "2.9961552247705263E307 1 ".repeat(6);
    for (rows, sum, mean) in [
        (".1 3", Cell::Number(0.1 * 3.0), Cell::Number(0.1)),
        ("1E16 1 3 1 -1E16 1", Cell::Number(3.0), Cell::Number(1.0)),
        ("-1E16 1 3 1 1E16 1", Cell::Number(3.0), Cell::Number(1.0)),
        (
            ".1 1 .1 1 .1 1 -.1 1 -.1 1 -.1 1",
            Cell::Number(0.0),
            Cell::Number(0.0),
        ),
        (
            large.as_str(),
            Cell::Empty,
            Cell::Number(2.9961552247705263e307),
        ),
        ("1E150 1E180 3E150 1E180", Cell::Empty, Cell::Number(2e150)),
        (
            "1E-150 1E-180 3E-150 1E-180",
            Cell::Empty,
            Cell::Number(2e-150),
        ),
        ("5E-324 .5 5E-324 .5", tiny.clone(), tiny.clone()),
        ("5E-324 1 0 2", tiny, Cell::Empty),
        (
            "1E150 1E180 -1E150 1E180",
            Cell::Number(0.0),
            Cell::Number(0.0),
        ),
    ] {
        let tables = run(&format!(
            "DATA LIST FREE /x w.
BEGIN DATA.
{rows}
END DATA.
WEIGHT BY w.
DESCRIPTIVES x /STATISTICS=MEAN SUM.
"
        ));
        assert_eq!(
            cell(&tables, "Descriptive Statistics", "x", "Mean"),
            mean,
            "{rows}"
        );
        assert_eq!(
            cell(&tables, "Descriptive Statistics", "x", "Sum"),
            sum,
            "{rows}"
        );
    }
}

#[test]
fn aggregate_can_divide_even_when_the_weight_total_overflows() {
    let tables = run("DATA LIST FREE /x w.
BEGIN DATA.
1 1E308 3 1E308
END DATA.
WEIGHT BY w.
AGGREGATE OUTFILE=* /m=MEAN(x) /s=SUM(x).
DESCRIPTIVES m s /STATISTICS=MEAN.
");
    assert_eq!(
        cell(&tables, "Descriptive Statistics", "m", "Mean"),
        Cell::Number(2.0)
    );
    assert_eq!(
        cell(&tables, "Descriptive Statistics", "s", "Mean"),
        Cell::Empty
    );
}
