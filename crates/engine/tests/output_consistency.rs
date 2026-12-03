//! The same tables in three outputs: the JSON `run --json` prints, the Markdown of `run`, and
//! the workbook of `--xlsx`. About 100 commands on invented data, with and without
//! SET DECIMAL=COMMA, and every table is read back from each form and compared with the table
//! itself: JSON cells are the cells (numbers raw, texts, empty), Markdown cells are what
//! `cell_text` shows (and a pipe in a text is escaped), workbook cells are numbers where the
//! cell is a number and the shown text where the format cannot be a number, blanks where it is
//! empty, with the title, the header labels, the row labels of each block and the caption in
//! their places. A table with labels that sheet names do not allow (brackets, slashes, a colon,
//! a star, a question mark, more than 31 characters, a title used twice) still gets one valid
//! sheet of its own.

use crate::common::COMMANDS;
use crate::common::DATA_5 as DATA;
use calamine::{Data, Reader, Xlsx, open_workbook};
use statscraft_engine::office::Item;
use statscraft_engine::session::Session;
use statscraft_engine::xlsx::write_xlsx;
use statscraft_engine::{Cell, Table, cell_text, header_rows};

/// The tables of a Markdown text as (title, header cells, rows of cells), pipes unescaped.
fn markdown_tables(text: &str) -> Vec<(String, Vec<String>, Vec<Vec<String>>)> {
    let split = |line: &str| -> Vec<String> {
        let inner = line
            .strip_prefix("| ")
            .and_then(|l| l.strip_suffix(" |"))
            .unwrap_or(line);
        let chars: Vec<char> = inner.chars().collect();
        let (mut cells, mut cell, mut k) = (Vec::new(), String::new(), 0);
        while k < chars.len() {
            if chars[k] == '\\' && chars.get(k + 1) == Some(&'|') {
                cell.push('|');
                k += 2;
            } else if chars[k] == ' '
                && chars.get(k + 1) == Some(&'|')
                && chars.get(k + 2) == Some(&' ')
            {
                cells.push(std::mem::take(&mut cell));
                k += 3;
            } else {
                cell.push(chars[k]);
                k += 1;
            }
        }
        cells.push(cell);
        cells
    };
    let lines: Vec<&str> = text.lines().collect();
    let mut tables = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        match lines[i].strip_prefix("### ") {
            Some(title) if i + 3 < lines.len() && lines[i + 2].starts_with("| ") => {
                let header = split(lines[i + 2]);
                let mut rows = Vec::new();
                let mut k = i + 4;
                while k < lines.len() && lines[k].starts_with("| ") {
                    rows.push(split(lines[k]));
                    k += 1;
                }
                tables.push((title.to_string(), header, rows));
                i = k;
            }
            _ => i += 1,
        }
    }
    tables
}

fn shown(cell: Option<&Data>) -> String {
    match cell {
        Some(Data::String(s)) => s.clone(),
        Some(Data::Float(f)) => format!("{f}"),
        Some(Data::Int(i)) => format!("{i}"),
        _ => String::new(),
    }
}

/// Everything the three forms disagree about for the tables of one run.
fn disagreements(what: &str, source: &str, dir: &std::path::Path) -> Vec<String> {
    let result = match Session::default().run(source, None) {
        Ok(result) => result,
        Err(error) => return vec![format!("{what}: the run fails: {error:?}")],
    };
    let tables: Vec<&Table> = result
        .commands
        .iter()
        .flat_map(|c| &c.tables)
        .filter(|t| !t.hidden)
        .collect();
    let mut bad: Vec<String> = Vec::new();

    // Markdown: visible tables and each chart's data table, in command order
    let md_tables: Vec<Table> = result
        .commands
        .iter()
        .flat_map(|c| {
            c.tables
                .iter()
                .filter(|t| !t.hidden)
                .cloned()
                .chain(c.charts.iter().map(|ch| ch.data_table()))
        })
        .collect();
    let parsed = markdown_tables(&result.output_with(false, false, false));
    if parsed.len() != md_tables.len() {
        bad.push(format!(
            "{what}: {} Markdown tables for {}",
            parsed.len(),
            md_tables.len()
        ));
    } else {
        for (t, (title, header, rows)) in md_tables.iter().zip(&parsed) {
            if &t.title != title || header.len() != t.columns.len() || rows.len() != t.rows.len() {
                bad.push(format!("{what}: Markdown shape of {}", t.title));
                continue;
            }
            for (r, row) in rows.iter().enumerate() {
                for (c, got) in row.iter().enumerate() {
                    let want = cell_text(t, r, c);
                    if got != &want {
                        bad.push(format!(
                            "{what}: Markdown {} r{r}c{c}: {want:?} is {got:?}",
                            t.title
                        ));
                    }
                }
            }
        }
    }

    // JSON
    let json: serde_json::Value =
        serde_json::from_str(&result.output_with(true, false, false)).expect("JSON");
    let in_json: Vec<&serde_json::Value> = json["commands"]
        .as_array()
        .expect("commands")
        .iter()
        .flat_map(|c| c["tables"].as_array().expect("tables"))
        .filter(|t| !t["hidden"].as_bool().unwrap_or(false))
        .collect();
    if in_json.len() != tables.len() {
        bad.push(format!(
            "{what}: {} JSON tables for {}",
            in_json.len(),
            tables.len()
        ));
    } else {
        for (t, j) in tables.iter().zip(&in_json) {
            let rows = j["rows"].as_array().expect("rows");
            if j["title"].as_str() != Some(&t.title) || rows.len() != t.rows.len() {
                bad.push(format!("{what}: JSON shape of {}", t.title));
                continue;
            }
            for (r, row) in rows.iter().enumerate() {
                for (c, cell) in row.as_array().expect("row").iter().enumerate() {
                    let same = match &t.rows[r][c] {
                        Cell::Number(n) => cell.as_f64() == Some(*n),
                        Cell::Text(s) => cell.as_str() == Some(s),
                        Cell::Empty => cell.is_null(),
                    };
                    if !same {
                        bad.push(format!(
                            "{what}: JSON {} r{r}c{c}: {:?} is {cell}",
                            t.title, t.rows[r][c]
                        ));
                    }
                }
            }
        }
    }

    // the workbook (a run that makes no table has none to read back)
    if tables.is_empty() {
        return bad;
    }
    let path = dir.join("tables.xlsx");
    if let Err(error) = write_xlsx(&path, tables.iter().map(|t| Item::Table(t)), false) {
        bad.push(format!("{what}: the workbook was not written: {error}"));
        return bad;
    }
    let mut book: Xlsx<_> = open_workbook(&path).expect("workbook");
    let names = book.sheet_names();
    let mut seen: Vec<String> = Vec::new();
    for name in &names {
        let valid = !name.is_empty()
            && name.chars().count() <= 31
            && !name.contains(['[', ']', ':', '*', '?', '/', '\\']);
        if !valid || seen.iter().any(|s| s.eq_ignore_ascii_case(name)) {
            bad.push(format!("{what}: sheet name {name:?}"));
        }
        seen.push(name.clone());
    }
    if names.len() != tables.len() {
        bad.push(format!(
            "{what}: {} sheets for {} tables",
            names.len(),
            tables.len()
        ));
        return bad;
    }
    for (t, name) in tables.iter().zip(&names) {
        let range = book.worksheet_range(name).expect("sheet");
        let at = |r: usize, c: usize| range.get_value((r as u32, c as u32));
        let title_rows = usize::from(!t.title.is_empty());
        if title_rows == 1 && shown(at(0, 0)) != t.title {
            bad.push(format!("{what}: workbook title of {}", t.title));
        }
        let headers = header_rows(t);
        for (line, cells) in headers.iter().enumerate() {
            for cell in cells
                .iter()
                .filter(|c| c.first >= t.row_headers && !c.label.is_empty())
            {
                if shown(at(title_rows + line, cell.first)) != cell.label {
                    bad.push(format!(
                        "{what}: workbook header {:?} of {}",
                        cell.label, t.title
                    ));
                }
            }
        }
        let body = title_rows + headers.len();
        for (r, row) in t.rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let got = at(body + r, c);
                let text = cell_text(t, r, c);
                let ok = match cell {
                    Cell::Number(n) if c >= t.row_headers && n.is_finite() => match got {
                        Some(Data::Float(f)) => (f - n).abs() <= 1e-6 * n.abs().max(1.0),
                        Some(Data::Int(i)) => (*i as f64 - n).abs() <= 1e-6 * n.abs().max(1.0),
                        Some(Data::String(s)) => s == &text,
                        _ => false,
                    },
                    Cell::Text(s) if c >= t.row_headers => shown(got) == *s || shown(got) == text,
                    Cell::Text(s) if c < t.row_headers => {
                        // a label repeated down a column is one merged cell, shown on its first row
                        let first = r == 0 || t.rows[r - 1][c] != t.rows[r][c];
                        s.is_empty() || !first || shown(got) == *s
                    }
                    Cell::Empty if c >= t.row_headers => matches!(got, None | Some(Data::Empty)),
                    _ => true,
                };
                if !ok {
                    bad.push(format!(
                        "{what}: workbook {} r{r}c{c}: {:?} is {got:?}",
                        t.title, cell
                    ));
                }
            }
        }
        if let Some(caption) = &t.caption {
            let from = body + t.rows.len();
            if !(from..from + 3).any(|r| shown(at(r, 0)) == *caption) {
                bad.push(format!("{what}: workbook caption of {}", t.title));
            }
        }
    }
    bad
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("statscraft-output-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn json_markdown_and_workbook_show_the_same_tables() {
    let dir = scratch("tables");
    let mut bad = Vec::new();
    for setting in ["", "SET DECIMAL=COMMA.\n"] {
        for command in COMMANDS {
            // a file written or read by the command is not what is compared here
            if ["OUTFILE", "SAVE ", "GET ", "EXPORT", "IMPORT"]
                .iter()
                .any(|w| command.contains(w))
            {
                continue;
            }
            let source = format!("{DATA}{setting}{command}\n");
            bad.extend(disagreements(command, &source, &dir));
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn labels_the_workbook_and_markdown_must_cope_with_do_not_break_them() {
    let source = "DATA LIST LIST(',') /g (F1) income (F6.2) tax (F6.2).
BEGIN DATA
1,10.5,2.1
2,11.5,2.3
1,12.5,2.9
2,13.5,3.1
1,14.5,3.3
2,15.5,3.9
END DATA.
VARIABLE LABELS income 'Income [USD]: 2020/21 *x? | pipe' tax 'A very long variable label that goes on and on and on and on and on and on and on'.
VALUE LABELS g 1 'pipe | one' 2 'two ''quoted'' <b>bold</b> & more'.
MEANS income BY g.
DESCRIPTIVES income tax.
FREQUENCIES g.
REGRESSION /DEPENDENT tax /METHOD=ENTER income.
GLM tax BY g WITH income.
ONEWAY income BY g /STATISTICS=DESCRIPTIVES.
T-TEST GROUPS=g(1,2) /VARIABLES=income tax.
CORRELATIONS income tax.
";
    let dir = scratch("labels");
    let bad = disagreements("labels", source, &dir);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // and with every table on one sheet
    let result = Session::default().run(source, None).unwrap();
    let tables: Vec<&Table> = result.commands.iter().flat_map(|c| &c.tables).collect();
    write_xlsx(
        &dir.join("one.xlsx"),
        tables.iter().map(|t| Item::Table(t)),
        true,
    )
    .expect("one sheet");
}
