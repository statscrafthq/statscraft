//! "\n" in variable and value labels: a line break where labels show in tables (header and row
//! label cells) in Markdown, HTML and the text export; the tables and JSON keep the label as
//! written, and body cells (data values) keep it too. Invented data.

use statscraft_engine::session::Session;
use statscraft_engine::{Cell, Table, cell_text, header_rows, label_lines, table_html, title_line};

const SOURCE: &str = "DATA LIST FREE / g r.
BEGIN DATA
1 1  1 2  2 1  2 2  3 1
END DATA.
VARIABLE LABELS g 'Group of \\n the case'.
VALUE LABELS g 1 'First \\n group' 2 'Second' 3 'Third'.
CROSSTABS g BY r.
";

fn crosstab() -> (Table, String) {
    let result = Session::default().run(SOURCE, None).unwrap();
    let table = (result.commands.iter())
        .flat_map(|c| &c.tables)
        .find(|t| {
            t.rows
                .iter()
                .any(|r| r.contains(&Cell::Text("First \\n group".into())))
        })
        .expect("the crosstabulation keeps the label as written")
        .clone();
    (table, result.output(false, false))
}

#[test]
fn a_label_breaks_where_it_says_and_the_spaces_around_go() {
    assert_eq!(label_lines("First \\n group"), "First\ngroup");
    assert_eq!(label_lines("a\\nb \\n  c"), "a\nb\nc");
    assert_eq!(label_lines("no break"), "no break");
    assert_eq!(label_lines("ends \\n"), "ends\n");
    // a title stays one line
    assert_eq!(
        title_line("Group of \\n the case by r"),
        "Group of the case by r"
    );
}

#[test]
fn headers_and_row_labels_show_the_breaks_and_the_table_keeps_the_text() {
    let (table, markdown) = crosstab();
    assert_eq!(table.title, "Group of the case by r");
    // the header of the row variable and the row label of value 1
    let labels: Vec<String> = header_rows(&table)
        .into_iter()
        .flatten()
        .map(|cell| cell.label)
        .collect();
    assert!(
        labels.contains(&"Group of\nthe case".to_string()),
        "{labels:?}"
    );
    let r = (0..table.rows.len())
        .find(|&r| table.rows[r].contains(&Cell::Text("First \\n group".into())))
        .unwrap();
    let c = table.rows[r]
        .iter()
        .position(|cell| *cell == Cell::Text("First \\n group".into()));
    let c = c.unwrap();
    assert!(c < table.row_headers);
    assert_eq!(cell_text(&table, r, c), "First\ngroup");
    // Markdown: a table row is one line, so the break is <br>
    assert!(markdown.contains("Group of<br>the case"), "{markdown}");
    assert!(markdown.contains("| First<br>group |"), "{markdown}");
    // HTML: <br> in the header and in the row label
    let html = table_html(&table, false);
    assert!(html.contains("Group of<br>the case"), "{html}");
    assert!(html.contains("First<br>group"), "{html}");
    // JSON keeps the label as written
    let json = serde_json::to_string(&table).unwrap();
    assert!(json.contains(r#"First \\n group"#), "{json}");
}

#[test]
fn body_cells_keep_a_backslash_n() {
    let table = Table {
        title: "t".into(),
        row_headers: 1,
        columns: vec!["Label \\n here".into(), "Path".into()],
        rows: vec![vec![
            Cell::Text("Row \\n label".into()),
            Cell::Text("C:\\new".into()),
        ]],
        ..Table::default()
    };
    assert_eq!(cell_text(&table, 0, 0), "Row\nlabel");
    assert_eq!(cell_text(&table, 0, 1), "C:\\new");
    assert_eq!(header_rows(&table)[0][0].label, "Label\nhere");
}
