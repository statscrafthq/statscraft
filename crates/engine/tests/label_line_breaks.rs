//! "\n" in variable and value labels: a line break where labels show in tables (header and row
//! label cells) in Markdown, HTML and the text export; the tables and JSON keep the label as
//! written, and body cells (data values) keep it too. Invented data.

use statscraft_engine::Engine;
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

/// In Vega-Lite a broken category label carries a newline that the axes and legends split on,
/// the axis title becomes a list of lines, and the chart's title stays one line.
#[test]
fn vega_lite_splits_broken_labels() {
    let source = "DATA LIST FREE / g.
BEGIN DATA
1 1 2 3
END DATA.
XGRAPH CHART=([COUNT] [BAR]) BY g [c].
";
    let (commands, errors) = statscraft_syntax::parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in &commands {
        engine.execute(&command.command).expect("runs");
    }
    let mut chart = engine.take_charts().remove(0);
    // the labels set here, so the test is of the specification, not of where they come from
    chart.title = "Count by \\n group".into();
    chart.category_axis.title = "Group of \\n the case".into();
    chart.categories[0].label = "First \\n group".into();
    let spec = chart.vega_lite();
    let split = serde_json::json!("split(datum.label, '\\n')");
    assert_eq!(spec["config"]["axis"]["labelExpr"], split);
    assert_eq!(spec["config"]["legend"]["labelExpr"], split);
    let text = spec.to_string();
    assert!(text.contains("\"First\\ngroup\""), "{text}");
    assert!(text.contains("[\"Group of\",\"the case\"]"), "{text}");
    let title = spec["title"]["text"].as_str().unwrap();
    assert!(!title.contains('\\') && !title.contains('\n'), "{title}");
}

#[test]
fn an_oms_data_file_keeps_a_row_label_as_written() {
    // the row label columns of an OMS data file are data: no line break there
    let dir = std::env::temp_dir().join(format!("statscraft-label-lines-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("freq.sav");
    let source = format!(
        "DATA LIST FREE / g.\nBEGIN DATA\n1 1 2\nEND DATA.\nVALUE LABELS g 1 'First \\n group' 2 'Second'.\n\
         OMS /SELECT TABLES /IF SUBTYPES=['Frequencies'] /DESTINATION FORMAT=SAV OUTFILE='{}'.\n\
         FREQUENCIES g.\nOMSEND.",
        file.display().to_string().replace('\'', "''")
    );
    Session::default().run(&source, None).unwrap();
    let data = statscraft_data::Dataset::read_sav(&file).unwrap();
    let texts: Vec<String> = (data.variables())
        .filter_map(|v| match v.values() {
            statscraft_data::Values::String(values) => {
                Some(values.iter().map(str::to_string).collect::<Vec<_>>())
            }
            _ => None,
        })
        .flatten()
        .collect();
    assert!(
        texts.iter().any(|t| t.trim_end() == "First \\n group"),
        "{texts:?}"
    );
    assert!(!texts.iter().any(|t| t.contains('\n')), "{texts:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_string_value_shown_as_a_category_keeps_a_backslash_n() {
    // a value with no value label is data, not a label: no break, in rows or columns; a value
    // label of a string value still breaks
    let source = "DATA LIST LIST /path (A8) kind (A8).
BEGIN DATA
'C:\\new' 'a\\nb'
'C:\\old' 'x'
END DATA.
VALUE LABELS path 'C:\\old' 'Old \\n folder'.
CROSSTABS path BY kind.
";
    let result = Session::default().run(source, None).unwrap();
    let table = (result.commands.iter())
        .flat_map(|c| &c.tables)
        .find(|t| {
            t.rows
                .iter()
                .any(|r| r.contains(&Cell::Text("C:\\new".into())))
        })
        .expect("the crosstabulation")
        .clone();
    let shown: Vec<String> = (0..table.rows.len())
        .flat_map(|r| (0..table.row_headers).map(move |c| (r, c)))
        .map(|(r, c)| cell_text(&table, r, c))
        .collect();
    assert!(shown.contains(&"C:\\new".to_string()), "{shown:?}");
    assert!(shown.contains(&"Old\nfolder".to_string()), "{shown:?}");
    let headers: Vec<String> = header_rows(&table)
        .into_iter()
        .flatten()
        .map(|cell| cell.label)
        .collect();
    assert!(headers.contains(&"a\\nb".to_string()), "{headers:?}");
    let markdown = result.output(false, false);
    assert!(markdown.contains("| C:\\new |"), "{markdown}");
    assert!(markdown.contains("a\\nb"), "{markdown}");
}

#[test]
fn a_string_value_in_a_chart_keeps_a_backslash_n() {
    let source = "DATA LIST LIST /path (A8) kind (A8).
BEGIN DATA
'C:\\new' 'a\\nb'
'C:\\old' 'x'
END DATA.
VALUE LABELS path 'C:\\old' 'Old \\n folder'.
CROSSTABS path BY kind /BARCHART.
";
    let (commands, errors) = statscraft_syntax::parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut charts = Vec::new();
    for command in &commands {
        engine.execute(&command.command).expect("runs");
        charts.extend(engine.take_charts());
    }
    let chart = charts.first().expect("a bar chart");

    let table = chart.data_table();
    let shown: Vec<String> = (0..table.rows.len())
        .map(|r| cell_text(&table, r, 0))
        .collect();
    assert!(shown.contains(&"C:\\new".to_string()), "{shown:?}");
    assert!(shown.contains(&"Old\nfolder".to_string()), "{shown:?}");
    let headers: Vec<String> = header_rows(&table)
        .into_iter()
        .flatten()
        .map(|cell| cell.label)
        .collect();
    assert!(headers.contains(&"a\\nb".to_string()), "{headers:?}");

    let text = chart.vega_lite().to_string();
    assert!(text.contains("\"C:\\\\new\""), "{text}");
    assert!(text.contains("\"a\\\\nb\""), "{text}");
    assert!(text.contains("\"Old\\nfolder\""), "{text}");
    assert!(!text.contains("\"C:\\new\""), "{text}");

    let svg =
        statscraft_engine::picture::chart_svg(chart, statscraft_engine::picture::Paper::Light)
            .expect("a picture");
    assert!(svg.contains(">C:\\new</text>"), "{svg}");
    assert!(svg.contains(">a\\nb</text>"), "{svg}");
    assert!(
        svg.contains(">Old</text>") && svg.contains(">folder</text>"),
        "{svg}"
    );
    // the value stays one line and the layout state does not outlast the chart
    assert!(!svg.contains(">C:</text>"), "{svg}");
    let mut json = serde_json::to_value(chart).unwrap();
    let written = json.as_object_mut().unwrap().remove("as_written").unwrap();
    assert_eq!(written, serde_json::json!(["C:\\new", "a\\nb"]));
    let plain = serde_json::from_value(json).unwrap();
    let svg =
        statscraft_engine::picture::chart_svg(&plain, statscraft_engine::picture::Paper::Light)
            .expect("a picture");
    assert!(svg.contains(">C:</text>"), "{svg}");
}

#[test]
fn scatterplot_case_names_stay_literal_after_json_round_trip() {
    let result = Session::default()
        .run(
            r"DATA LIST FREE / x y (F4.0) code (A8).
BEGIN DATA.
1 8 'C:\new'
2 6 'C:\net'
END DATA.
GRAPH /SCATTERPLOT=x WITH y BY code (NAME).",
            None,
        )
        .unwrap();
    let chart = &result.commands.last().unwrap().charts[0];
    let chart: statscraft_engine::Chart =
        serde_json::from_value(serde_json::to_value(chart).unwrap()).unwrap();
    let svg =
        statscraft_engine::picture::chart_svg(&chart, statscraft_engine::picture::Paper::Light)
            .unwrap();
    for path in [r"C:\new", r"C:\net"] {
        assert!(svg.contains(&format!(">{path}</text>")), "{svg}");
        assert!(
            chart
                .vega_lite()
                .to_string()
                .contains(&serde_json::to_string(path).unwrap())
        );
    }
}
