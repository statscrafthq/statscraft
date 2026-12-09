//! CROSSTABS /SHOWDIM=n: the variables after the n-th BY leave the row headers and become
//! layers, one table per combination of their categories; SHOWDIM=1 moves the column variable
//! too and turns the cell statistics into columns. Invented cases, counts worked by hand.

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

const DATA: &str = "DATA LIST FREE / r c l m.
BEGIN DATA
1 1 1 1  1 2 1 2  2 1 2 1  2 2 2 2  1 1 2 2  2 2 1 1
END DATA.
VALUE LABELS l 1 'low' 2 'high'.
";

fn run(syntax: &str) -> Vec<Table> {
    let (commands, errors) = parse(&format!("{DATA}{syntax}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables.extend(engine.execute(&command.command).expect("runs"));
    }
    tables
}

/// The crosstabulations: every table whose title starts with `title`, less the statistics.
fn crosstabs<'t>(tables: &'t [Table], title: &str) -> Vec<&'t Table> {
    tables
        .iter()
        .filter(|t| t.title.starts_with(title))
        .collect()
}

fn text(cell: &Cell) -> String {
    match cell {
        Cell::Text(s) => s.clone(),
        Cell::Number(n) => format!("{n:.2}"),
        _ => String::new(),
    }
}

fn row(table: &Table, i: usize) -> Vec<String> {
    table.rows[i].iter().map(text).collect()
}

#[test]
fn the_variables_after_the_nth_by_become_layers() {
    // SHOWDIM=3 of four dimensions: m moves, l stays a row header
    let tables = run("CROSSTABS r BY c BY l BY m /SHOWDIM=3.");
    let t = crosstabs(&tables, "r by c by l by m");
    let titles: Vec<&str> = t.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(
        titles,
        ["r by c by l by m (m: 1)", "r by c by l by m (m: 2)"]
    );
    assert_eq!(t[0].row_headers, 3);
    assert_eq!(t[0].columns[..3], ["l", "r", "Statistic"]);
    assert_eq!(row(t[0], 0), ["low", "1", "Count", "1.00", "0.00", "1.00"]);
    // the high block of m=1 has no case in c=2: its cell stays empty
    assert_eq!(row(t[0], 3), ["high", "2", "Count", "1.00", "", "1.00"]);
    // SHOWDIM=2: l and m both move, a table per block
    let tables = run("CROSSTABS r BY c BY l BY m /SHOWDIM=2.");
    let t = crosstabs(&tables, "r by c by l by m");
    let titles: Vec<&str> = t.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "r by c by l by m (l: low, m: 1)",
            "r by c by l by m (l: high, m: 1)",
            "r by c by l by m (l: low, m: 2)",
            "r by c by l by m (l: high, m: 2)",
        ]
    );
    assert_eq!(t[3].row_headers, 2);
    assert_eq!(t[3].columns[..2], ["r", "Statistic"]);
    assert_eq!(row(t[3], 2), ["Total", "Count", "1.00", "1.00", "2.00"]);
}

#[test]
fn showdim_at_or_above_the_dimensions_changes_nothing() {
    let plain = run("CROSSTABS r BY c BY l /CELLS=COUNT ROW.");
    for n in [3, 9] {
        let shown = run(&format!(
            "CROSSTABS r BY c BY l /CELLS=COUNT ROW /SHOWDIM={n}."
        ));
        assert_eq!(format!("{plain:?}"), format!("{shown:?}"), "SHOWDIM={n}");
    }
}

#[test]
fn showdim_one_puts_the_statistics_in_the_columns() {
    // r by c: (1,1) 2, (1,2) 1, (2,1) 1, (2,2) 2; a table per column category and Total
    let tables = run("CROSSTABS r BY c /CELLS=COUNT ROW /SHOWDIM=1.");
    let t = crosstabs(&tables, "r by c");
    let titles: Vec<&str> = t.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(
        titles,
        ["r by c (c: 1)", "r by c (c: 2)", "r by c (c: Total)"]
    );
    assert_eq!(t[0].columns, ["r", "Count", "Row %"]);
    assert_eq!(t[0].row_headers, 1);
    assert_eq!(row(t[0], 0), ["1", "2.00", "66.67"]);
    assert_eq!(row(t[0], 1), ["2", "1.00", "33.33"]);
    assert_eq!(row(t[0], 2), ["Total", "3.00", "50.00"]);
    assert_eq!(row(t[2], 2), ["Total", "6.00", "100.00"]);
    // with layers: the column comes first in the title; a block without the column gives
    // no table (the high block of m=1 has no case in c=2)
    let tables = run("CROSSTABS r BY c BY l BY m /SHOWDIM=1.");
    let titles: Vec<String> = (crosstabs(&tables, "r by c by l by m").iter())
        .map(|t| t.title.clone())
        .collect();
    assert_eq!(titles.len(), 3 * 4 - 2, "{titles:?}");
    assert!(titles.contains(&"r by c by l by m (c: 1, l: high, m: 1)".to_string()));
    assert!(!titles.contains(&"r by c by l by m (c: 2, l: high, m: 1)".to_string()));
}
