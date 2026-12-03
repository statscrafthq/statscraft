//! A text variable named where a statistic needs numbers: the cell stays empty and the run
//! says so, naming the variable. Eight invented cases: tag is red, blue, red, green, blue,
//! red, blue, green (red 3, blue 3, green 2; the highest value in sort order is red) and x
//! sums to 46.5 (mean 5.8125). Every number below was counted by hand.

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

const DATA: &str = "DATA LIST LIST /id (F2.0) x (F4.1) tag (A6) grp (F1.0).
BEGIN DATA
1 2.5 red 1
2 3.5 blue 1
3 4.0 red 2
4 5.5 green 2
5 6.0 blue 1
6 7.5 red 2
7 8.0 blue 1
8 9.5 green 2
END DATA.
";

/// The tables of the last command and the warnings of the run.
fn run(source: &str) -> (Vec<Table>, Vec<String>) {
    let (commands, errors) = parse(&format!("{DATA}{source}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables = engine
            .execute(&command.command)
            .unwrap_or_else(|e| panic!("line {}: {e}", command.first_line));
    }
    (tables, engine.warnings().to_vec())
}

fn text(cell: &Cell) -> String {
    match cell {
        Cell::Text(t) => t.clone(),
        other => format!("{other:?}"),
    }
}

/// The cells of the row whose first cell reads `label`, after the row headers.
fn row<'a>(table: &'a Table, label: &str) -> &'a [Cell] {
    let found = table
        .rows
        .iter()
        .find(|r| r.iter().take(table.row_headers).any(|c| text(c) == label))
        .unwrap_or_else(|| panic!("no row {label} in {}", table.title));
    &found[table.row_headers..]
}

fn number(cell: &Cell) -> f64 {
    match cell {
        Cell::Number(n) => *n,
        other => panic!("not a number: {other:?}"),
    }
}

/// The warnings that name `tag` and say it is a string variable.
fn about_tag(warnings: &[String]) -> Vec<&String> {
    warnings
        .iter()
        .filter(|w| w.contains("tag") && w.contains("string variable"))
        .collect()
}

#[test]
fn frequencies_statistics_of_a_text_variable_say_they_are_not_computed() {
    let (tables, warnings) = run("FREQUENCIES VARIABLES=tag x /STATISTICS=MEAN.");
    assert_eq!(about_tag(&warnings).len(), 1, "{warnings:?}");
    assert!(
        !warnings.iter().any(|w| w.contains(" x ")),
        "x is numeric: {warnings:?}"
    );
    // the result of the run stays: valid 8 for both, a mean for x only
    let table = &tables[0];
    assert_eq!(number(&row(table, "Valid")[0]), 8.0);
    let mean = row(table, "Mean");
    assert!(matches!(mean[0], Cell::Empty));
    assert!((number(&mean[1]) - 5.8125).abs() < 1e-12);
}

#[test]
fn frequencies_percentiles_of_a_text_variable_say_they_are_not_computed() {
    let (_, warnings) = run("FREQUENCIES VARIABLES=tag /PERCENTILES=25 50.");
    assert_eq!(about_tag(&warnings).len(), 1, "{warnings:?}");
}

#[test]
fn frequencies_of_a_text_variable_with_no_statistics_say_nothing() {
    let (tables, warnings) = run("FREQUENCIES VARIABLES=tag.");
    assert!(warnings.is_empty(), "{warnings:?}");
    // red, blue, green: 3, 3, 2 of 8
    let counts: Vec<f64> = tables
        .iter()
        .find(|t| t.title == "tag")
        .unwrap()
        .rows
        .iter()
        .take(3)
        .map(|r| number(&r[3]))
        .collect();
    assert_eq!(counts, vec![3.0, 2.0, 3.0]);
}

#[test]
fn codebook_scale_statistics_of_a_text_variable_say_they_are_not_computed() {
    let (tables, warnings) = run("CODEBOOK tag x /STATISTICS=MEAN QUARTILES.");
    assert_eq!(about_tag(&warnings).len(), 1, "{warnings:?}");
    assert!(
        !warnings.iter().any(|w| w.contains(" x ")),
        "x is numeric: {warnings:?}"
    );
    // x keeps its mean
    let x = tables.iter().find(|t| t.title == "x").unwrap();
    let mean = x
        .rows
        .iter()
        .find(|r| r.iter().any(|c| text(c) == "Mean"))
        .unwrap();
    assert!((number(&mean[mean.len() - 1]) - 5.8125).abs() < 1e-12);
}

#[test]
fn codebook_of_a_text_variable_with_the_default_or_count_statistics_says_nothing() {
    for source in [
        "CODEBOOK tag.",
        "CODEBOOK tag /STATISTICS=COUNT PERCENT.",
        "CODEBOOK ALL.",
    ] {
        let (_, warnings) = run(source);
        assert!(warnings.is_empty(), "{source}: {warnings:?}");
    }
}

#[test]
fn summarize_statistics_of_a_text_variable_say_they_are_not_computed() {
    let (tables, warnings) = run("SUMMARIZE /TABLES=tag x /CELLS=MEAN COUNT.");
    assert_eq!(about_tag(&warnings).len(), 1, "{warnings:?}");
    // the table stays: no mean for tag, a count of 8, a mean for x
    let summary = tables.iter().find(|t| t.title == "Case Summaries").unwrap();
    assert!(matches!(row(summary, "Mean")[0], Cell::Empty));
    assert_eq!(number(&row(summary, "N")[0]), 8.0);
    assert!((number(&row(summary, "Mean")[1]) - 5.8125).abs() < 1e-12);
}

#[test]
fn summarize_counts_first_and_last_of_a_text_variable_say_nothing() {
    let (tables, warnings) = run("SUMMARIZE /TABLES=tag /CELLS=COUNT FIRST LAST NPCT.");
    assert!(warnings.is_empty(), "{warnings:?}");
    let summary = tables.iter().find(|t| t.title == "Case Summaries").unwrap();
    assert_eq!(text(&row(summary, "First")[0]), "red");
    assert_eq!(text(&row(summary, "Last")[0]), "green");
}

#[test]
fn proportions_of_a_text_variable_count_its_highest_value_as_the_success() {
    // the last value in sort order is the success by default: red, 3 of 8
    let (tables, warnings) = run("PROPORTIONS /ONESAMPLE tag.");
    assert!(warnings.is_empty(), "{warnings:?}");
    let tests = tables
        .iter()
        .find(|t| t.title == "One-Sample Proportions Tests")
        .unwrap();
    let column = |name: &str| tests.columns.iter().position(|c| c == name).unwrap();
    assert_eq!(number(&tests.rows[0][column("Successes")]), 3.0);
    assert_eq!(number(&tests.rows[0][column("Trials")]), 8.0);
}

#[test]
fn mva_does_not_report_a_mean_for_a_text_variable_and_says_nothing() {
    // the manual: a string variable is categorical, and means are not reported for those
    let (tables, warnings) = run("MVA VARIABLES=tag x.");
    assert!(warnings.is_empty(), "{warnings:?}");
    let t = tables
        .iter()
        .find(|t| t.title == "Univariate Statistics")
        .unwrap();
    let tag = row(t, "tag");
    assert_eq!(number(&tag[0]), 8.0);
    assert!(matches!(tag[1], Cell::Empty));
}

#[test]
fn means_statistics_of_a_text_variable_say_they_are_not_computed() {
    let (tables, warnings) = run("MEANS TABLES=tag BY grp /CELLS=MEAN COUNT FIRST.");
    assert_eq!(about_tag(&warnings).len(), 1, "{warnings:?}");
    // the report stays: group 1 holds four cases and the first of them is red
    let report = tables
        .iter()
        .find(|t| t.title.starts_with("Report"))
        .unwrap();
    let group_one = row(report, "1");
    assert!(matches!(group_one[0], Cell::Empty));
    assert_eq!(number(&group_one[1]), 4.0);
    assert_eq!(text(&group_one[2]), "red");
}

#[test]
fn means_counts_first_and_last_of_a_text_variable_say_nothing() {
    let (_, warnings) = run("MEANS TABLES=tag BY grp /CELLS=COUNT FIRST LAST NPCT.");
    assert!(warnings.is_empty(), "{warnings:?}");
}
