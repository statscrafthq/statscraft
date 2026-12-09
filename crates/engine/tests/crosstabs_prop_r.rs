//! CROSSTABS /CELLS PROP and BPROP: pairwise z tests of the column proportions in each row,
//! shown as letters (columns sharing a letter do not differ at the 0.05 level). Invented 3 x 4
//! table of weighted cells; one weight has a fraction, so the column totals 60.4 is rounded to
//! 60 in the pooled variance while the proportion keeps it, and one cell is 0, so its column is
//! left out of that row. The p-values and which pairs differ are from R:
//! lab/oracles/crosstabs-prop/prop.R and prop.out.

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

const DATA: &str = "DATA LIST FREE / r c w.
BEGIN DATA
1 1 5  1 2 5  1 3 21  1 4 18
2 1 15  2 2 20  2 3 15.4  2 4 27
3 1 30  3 2 15  3 3 24  3 4 0
END DATA.
WEIGHT BY w.
";

fn run(syntax: &str) -> (Vec<Table>, Vec<String>) {
    let (commands, errors) = parse(&format!("{DATA}{syntax}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables.extend(engine.execute(&command.command).expect("runs"));
    }
    (tables, engine.warnings().to_vec())
}

fn text(cell: &Cell) -> &str {
    match cell {
        Cell::Text(s) => s,
        _ => "",
    }
}

/// The statistic names of the rows of the crosstabulation, and the letters of its Column Test
/// rows, the four columns of each.
fn crosstab(tables: &[Table]) -> (Vec<String>, Vec<[String; 4]>) {
    let table = tables
        .iter()
        .find(|t| t.title == "r by c")
        .expect("the table");
    let names = table
        .rows
        .iter()
        .map(|row| text(&row[1]).to_string())
        .collect();
    let letters = (table.rows.iter())
        .filter(|row| text(&row[1]) == "Column Test")
        .map(|row| {
            assert_eq!(row[6], Cell::Empty, "the Total column has no letters");
            std::array::from_fn(|j| text(&row[2 + j]).to_string())
        })
        .collect();
    (names, letters)
}

fn rows(letters: [[&str; 4]; 3]) -> Vec<[String; 4]> {
    letters.iter().map(|row| row.map(String::from)).collect()
}

#[test]
fn prop_letters_follow_the_pairwise_z_tests() {
    // row 1: 1-2 and 3-4 do not differ, the other four pairs do (p 0.0007 to 0.0127);
    // row 2: 1-4, 2-3 and 3-4 differ, so 1 shares a letter with 2 and with 3, and 2 with 4;
    // row 3: column 4 has 0 and is left out; 1 differs from 2 and 3 (p 0.034)
    let (tables, _) = run("CROSSTABS r BY c /CELLS=COUNT COLUMN PROP.");
    let (names, letters) = crosstab(&tables);
    assert_eq!(&names[..3], ["Count", "Column %", "Column Test"]);
    assert_eq!(
        letters,
        rows([
            ["a", "a", "b", "b"],
            ["ab", "ac", "b", "c"],
            ["a", "b", "b", "."],
        ])
    );
    let table = tables.iter().find(|t| t.title == "r by c").unwrap();
    let caption = table.caption.as_deref().unwrap_or("");
    assert!(
        caption.contains("0.05 level (pairwise z tests)"),
        "{caption}"
    );
}

#[test]
fn bprop_multiplies_each_p_by_the_number_of_pairs() {
    // six pairs in rows 1 and 2, three in row 3: 2-3 of row 1 (0.0763), 2-3 of row 2 (0.0721)
    // and both pairs of row 3 (0.10) no longer differ
    let (tables, _) = run("CROSSTABS r BY c /CELLS=COLUMN BPROP.");
    let (_, letters) = crosstab(&tables);
    assert_eq!(
        letters,
        rows([
            ["a", "ab", "bc", "c"],
            ["a", "ab", "a", "b"],
            ["a", "a", "a", "."],
        ])
    );
    let table = tables.iter().find(|t| t.title == "r by c").unwrap();
    assert!(
        table
            .caption
            .as_deref()
            .unwrap_or("")
            .contains("Bonferroni-adjusted")
    );
}

#[test]
fn prop_alone_shows_the_counts_and_all_includes_bprop() {
    let (tables, _) = run("CROSSTABS r BY c /CELLS=PROP.");
    let (names, _) = crosstab(&tables);
    assert_eq!(&names[..2], ["Count", "Column Test"]);
    // the Total row has no letters
    assert_eq!(names.last().map(String::as_str), Some("Count"));
    let (tables, _) = run("CROSSTABS r BY c /CELLS=ALL.");
    let (_, letters) = crosstab(&tables);
    assert_eq!(letters[0], ["a", "ab", "bc", "c"].map(String::from));
}

#[test]
fn integer_mode_does_not_test_and_says_so() {
    let (tables, warnings) =
        run("CROSSTABS VARIABLES=r (1,3) c (1,4) /TABLES=r BY c /CELLS=COUNT PROP.");
    let (names, letters) = crosstab(&tables);
    assert!(letters.is_empty() && !names.iter().any(|n| n == "Column Test"));
    assert!(
        warnings.iter().any(|w| w.contains("general mode only")),
        "{warnings:?}"
    );
}
