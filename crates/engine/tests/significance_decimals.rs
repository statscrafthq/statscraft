//! Significance values without a format of their own show three decimals, in the text and in
//! the Excel export, so a p of 0.046 does not show as 0.05 beside a mark of significance at
//! 0.05. Invented 2 x 2 counts; Pearson chi-square 3.9707, p 0.046297 from R's chisq.test
//! without correction (lab/oracles/excel-3/oracle.R).

use crate::common::run_on;
use statscraft_engine::excel::excel_number;
use statscraft_engine::{Cell, Table, cell_text};

const DATA: &str = "DATA LIST FREE / r c n.
BEGIN DATA
1 1 4  2 1 13  1 2 17  2 2 15
END DATA.
WEIGHT BY n.
";

/// Every number in a column headed Sig., as (row, column).
fn significances(table: &Table) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for (c, header) in table.columns.iter().enumerate().skip(table.row_headers) {
        if header.contains("Sig.") {
            for (r, row) in table.rows.iter().enumerate() {
                if matches!(row[c], Cell::Number(_)) {
                    found.push((r, c));
                }
            }
        }
    }
    found
}

#[test]
fn significances_show_three_decimals_in_text_and_excel() {
    let tables = run_on(
        DATA,
        "CROSSTABS r BY c /STATISTICS=CHISQ.\n\
         CTABLES /TABLE r [COUNT] BY c /SIGTEST TYPE=CHISQUARE.",
    );
    let mut seen = 0;
    let mut pearson = Vec::new();
    for table in &tables {
        for (r, c) in significances(table) {
            seen += 1;
            let text = cell_text(table, r, c);
            let decimals = text.trim().rsplit_once('.').map_or(0, |(_, d)| d.len());
            assert_eq!(decimals, 3, "{}: {text}", table.title);
            let Cell::Number(v) = table.rows[r][c] else {
                unreachable!()
            };
            let (_, excel) = excel_number(&table.formats[r][c], v, &text).unwrap();
            assert_eq!(excel, "0.000", "{}", table.title);
            if (v - 0.046297383).abs() < 1e-8 {
                pearson.push(text.trim().to_string());
            }
        }
    }
    assert!(seen >= 3, "{seen}");
    // the crosstabs Pearson row and the CTABLES test
    assert_eq!(pearson, [".046", ".046"]);
}
