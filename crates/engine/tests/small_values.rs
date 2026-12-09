//! A variable of very small values: its minimum, maximum and mean show the decimals of its
//! format when it has more than two, and no number without a format shows as 0 when it is not,
//! unless it is below 1E-10, which is rounding noise.

use statscraft_engine::cell_text;
use statscraft_engine::session::Session;

#[test]
fn small_values_keep_their_digits_in_procedure_tables() {
    let mut s = Session::default();
    let result = s
        .run(
            "DATA LIST LIST /dose (F8.6) tiny (F8.2).\nBEGIN DATA\n\
             0.000004 0.0000031\n0.000006 0.0000052\n0.000005 0.0000047\nEND DATA.\n\
             DESCRIPTIVES dose tiny.",
            None,
        )
        .unwrap();
    let table = &result.commands.last().unwrap().tables[0];
    let rows = 0..table.rows.len();
    let row = |name: &str| {
        rows.clone()
            .find(|&r| cell_text(table, r, 0) == name)
            .unwrap()
    };
    let column = |title: &str| table.columns.iter().position(|c| c == title).unwrap();
    let text = |name: &str, title: &str| cell_text(table, row(name), column(title));
    // a variable with six decimals shows its values with them
    assert_eq!(text("dose", "Minimum"), "0.000004");
    assert_eq!(text("dose", "Maximum"), "0.000006");
    assert_eq!(text("dose", "Mean"), "0.000005");
    // with two decimals the numbers have no format, and show two significant digits, not 0.00
    assert_eq!(text("tiny", "Minimum"), "0.0000031");
    assert_eq!(text("tiny", "Maximum"), "0.0000052");
    assert_eq!(text("tiny", "Std Dev"), "0.0000011");
}

#[test]
fn a_number_without_a_format_shows_two_decimals_or_two_significant_digits() {
    let table = statscraft_engine::Table {
        columns: vec!["x".into()],
        rows: [12.0, 0.25, 0.006, 0.004, -0.000_123_4, 3.2e-15, 0.0]
            .map(|n| vec![statscraft_engine::Cell::Number(n)])
            .to_vec(),
        ..Default::default()
    };
    let shown: Vec<String> = (0..table.rows.len())
        .map(|r| cell_text(&table, r, 0))
        .collect();
    assert_eq!(
        shown,
        ["12", "0.25", "0.01", "0.0040", "-0.00012", "0.00", "0"]
    );
    // below 1E-10 a number is rounding noise: 0 in two decimals, never -0.00
    let noise = statscraft_engine::Table {
        columns: vec!["x".into()],
        rows: vec![vec![statscraft_engine::Cell::Number(-2.8e-17)]],
        ..Default::default()
    };
    assert_eq!(cell_text(&noise, 0, 0), "0.00");
    // and Excel gets a number format that shows the same digits, and 0 for noise
    let excel: Vec<(f64, String)> = [0.004, 3.2e-15, 1.5e-10]
        .iter()
        .map(|&n| statscraft_engine::excel::excel_number("", n, "").unwrap())
        .collect();
    assert_eq!(
        excel,
        [
            (0.004, "0.0000".to_string()),
            (0.0, "0.00".to_string()),
            (1.5e-10, "0.00000000000".to_string())
        ]
    );
}
