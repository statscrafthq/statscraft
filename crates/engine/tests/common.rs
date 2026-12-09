//! Helpers the engine tests share: each was a copy in every file that used it, the copies
//! were identical, and `tests/main.rs` builds all of them as one binary.

use statscraft_data::{Dataset, Values};
use statscraft_engine::session::RunResult;
use statscraft_engine::{Cell, Chart, Engine, Table};
use statscraft_syntax::parse;

pub fn close(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{got:?} against {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-9, "{got:?} against {want:?}");
    }
}

pub fn column(table: &Table, name: &str) -> usize {
    table.columns.iter().position(|c| c == name).expect(name)
}

pub fn error(data: &str, syntax: &str) -> String {
    let (commands, errors) = parse(&format!("{data}{syntax}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in &commands {
        if let Err(e) = engine.execute(&command.command) {
            return e.to_string();
        }
    }
    panic!("no error");
}

pub fn execute_all(engine: &mut Engine, source: &str) -> Result<(), String> {
    let (commands, errors) = parse(source);
    if !errors.is_empty() {
        return Err(format!("{errors:?}"));
    }
    for command in &commands {
        engine
            .execute(&command.command)
            .map_err(|e| format!("line {}: {e}", command.first_line))?;
    }
    Ok(())
}

pub fn fails(source: &str) -> String {
    let mut engine = Engine::default();
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    for command in &commands {
        if let Err(error) = engine.execute(&command.command) {
            return error.to_string();
        }
    }
    panic!("{source} ran without an error");
}

pub fn find<'a>(tables: &'a [Table], title: &str) -> &'a Table {
    tables.iter().find(|t| t.title == title).unwrap_or_else(|| {
        panic!(
            "no table {title}: {:?}",
            tables.iter().map(|t| &t.title).collect::<Vec<_>>()
        )
    })
}

pub fn label(cell: &Cell) -> String {
    match cell {
        Cell::Text(t) => t.clone(),
        Cell::Number(n) => n.to_string(),
        Cell::Empty => String::new(),
    }
}

pub fn labels(chart: &Chart) -> Vec<&str> {
    chart.categories.iter().map(|c| c.label.as_str()).collect()
}

pub fn names(chart: &Chart) -> Vec<&str> {
    chart.series.iter().map(|s| s.name.as_str()).collect()
}

pub fn near(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= 1e-8 + 1e-7 * expected.abs(),
        "{what}: {actual} is not {expected}"
    );
}

pub fn num(cell: &Cell) -> f64 {
    match cell {
        Cell::Number(n) => *n,
        other => panic!("not a number: {other:?}"),
    }
}

pub fn number(cell: &Cell) -> f64 {
    match cell {
        Cell::Number(n) => *n,
        other => panic!("not a number: {other:?}"),
    }
}

pub fn numbers(data: &Dataset, name: &str) -> Vec<Option<f64>> {
    match data.variable(name).unwrap().values() {
        Values::Numeric(v) => v.iter().collect(),
        Values::String(_) => panic!("{name} is a string"),
    }
}

/// The row headers joined with " / ", an empty header taking the one above it.
pub fn row_keys(table: &Table) -> Vec<String> {
    let mut carried = vec![String::new(); table.row_headers];
    table
        .rows
        .iter()
        .map(|row| {
            for (level, cell) in row.iter().take(table.row_headers).enumerate() {
                let shown = match cell {
                    Cell::Text(t) if !t.is_empty() => Some(t.clone()),
                    Cell::Number(n) => Some(format!("{n}")),
                    _ => None,
                };
                if let Some(t) = shown {
                    carried[level] = t;
                    for deeper in carried.iter_mut().skip(level + 1) {
                        deeper.clear();
                    }
                }
            }
            carried
                .iter()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .collect()
}

pub fn run(engine: &mut Engine, source: &str) -> Vec<Table> {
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

pub fn run_error(source: &str) -> String {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in &commands {
        if let Err(error) = engine.execute(&command.command) {
            return error.0;
        }
    }
    panic!("no error");
}

pub fn run_on(data: &str, syntax: &str) -> Vec<Table> {
    let mut engine = Engine::default();
    let (commands, errors) = parse(&format!("{data}{syntax}"));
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

/// The same values: numbers to 12 significant digits (R shows 15), anything else exactly.
pub fn same(got: &str, want: &str) -> bool {
    let (got_numbers, want_numbers): (Vec<&str>, Vec<&str>) =
        (got.split(' ').collect(), want.split(' ').collect());
    let number = |t: &&str| *t == "." || t.parse::<f64>().is_ok();
    if got_numbers.len() == want_numbers.len() && got_numbers.iter().all(number) {
        return got_numbers.iter().zip(&want_numbers).all(|(g, w)| {
            match (g.parse::<f64>(), w.parse::<f64>()) {
                (Ok(g), Ok(w)) => (g - w).abs() <= 1e-12 * w.abs().max(1.0),
                _ => g == w,
            }
        });
    }
    got == want
}

pub fn saved(engine: &Engine, name: &str) -> Vec<Option<f64>> {
    let data = engine.dataset().unwrap();
    let Values::Numeric(values) = data.variable(name).unwrap().values() else {
        panic!("{name} is not numeric")
    };
    (0..data.case_count()).map(|c| values.get(c)).collect()
}

pub fn show(engine: &Engine, name: &str) -> Option<String> {
    let data = engine.dataset()?;
    Some(match data.variable(name).ok()?.values() {
        Values::Numeric(values) => {
            let text = values
                .iter()
                .map(|v| v.map_or(".".into(), |v| v.to_string()));
            text.collect::<Vec<_>>().join(" ")
        }
        Values::String(values) => values
            .iter()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("|"),
    })
}

pub fn strings(data: &Dataset, name: &str) -> Vec<String> {
    match data.variable(name).unwrap().values() {
        Values::String(v) => v.iter().map(str::to_string).collect(),
        Values::Numeric(_) => panic!("{name} is numeric"),
    }
}

pub fn table<'a>(tables: &'a [Table], title: &str) -> &'a Table {
    tables
        .iter()
        .find(|t| t.title == title)
        .unwrap_or_else(|| panic!("no table {title}"))
}

pub fn tables(result: &RunResult) -> Vec<&Table> {
    result.commands.iter().flat_map(|c| &c.tables).collect()
}

pub fn text(cell: &Cell) -> &str {
    match cell {
        Cell::Text(t) => t,
        Cell::Empty => "",
        other => panic!("not text: {other:?}"),
    }
}

pub fn titled<'a>(tables: &'a [Table], title: &str) -> &'a Table {
    tables
        .iter()
        .find(|t| t.title == title)
        .unwrap_or_else(|| panic!("no table {title}"))
}

pub fn titles(tables: &[Table]) -> Vec<&str> {
    tables.iter().map(|t| t.title.as_str()).collect()
}

pub fn values(engine: &Engine, name: &str) -> Vec<Option<f64>> {
    let data = engine.dataset().unwrap();
    match data.variable(name).unwrap().values() {
        Values::Numeric(v) => (0..data.case_count()).map(|k| v.get(k)).collect(),
        Values::String(_) => panic!("{name} is a string"),
    }
}

/// Carries the row headers down a table: each of the first `carried.len()` cells of the row that
/// shows something (text, or a number as its text) replaces the header of its level and clears
/// the headers of the levels under it, so that an inner header never outlives the outer one it
/// was shown under. The copies of this loop in the tests did not clear the inner levels.
pub fn carry_headers(carried: &mut [String], row: &[Cell]) {
    for level in 0..carried.len() {
        let Some(cell) = row.get(level) else { break };
        let shown = match cell {
            Cell::Text(t) if !t.is_empty() => t.clone(),
            Cell::Number(n) => format!("{n}"),
            _ => continue,
        };
        carried[level] = shown;
        for deeper in carried.iter_mut().skip(level + 1) {
            deeper.clear();
        }
    }
}

#[test]
fn carry_headers_clears_the_inner_levels() {
    let row = |a: &str, b: &str| vec![Cell::Text(a.into()), Cell::Text(b.into())];
    let mut carried = vec![String::new(); 2];
    carry_headers(&mut carried, &row("x", "p"));
    assert_eq!(carried, ["x", "p"]);
    carry_headers(&mut carried, &row("", "q"));
    assert_eq!(carried, ["x", "q"]);
    // the copies of the loop kept the inner header of the row above here
    carry_headers(&mut carried, &row("y", ""));
    assert_eq!(carried, ["y", ""]);
}

pub fn run_on_expect(data: &str, syntax: &str) -> Vec<Table> {
    let (commands, errors) = parse(&format!("{data}{syntax}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables.extend(engine.execute(&command.command).expect("runs"));
    }
    tables
}

/// The row headers joined with " / ", an empty header taking the one above it.
pub fn row_keys_text(table: &Table) -> Vec<String> {
    let mut carried = vec![String::new(); table.row_headers];
    table
        .rows
        .iter()
        .map(|row| {
            for (level, cell) in row.iter().take(table.row_headers).enumerate() {
                if let Cell::Text(t) = cell
                    && !t.is_empty()
                {
                    carried[level] = t.clone();
                    for deeper in carried.iter_mut().skip(level + 1) {
                        deeper.clear();
                    }
                }
            }
            carried
                .iter()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .collect()
}

pub fn run_expect(syntax: &str) -> Vec<Table> {
    let (commands, errors) = parse(syntax);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables.extend(engine.execute(&command.command).expect("runs"));
    }
    tables
}

pub fn engine_run_on(data: &str, syntax: &str) -> (Engine, Vec<Table>) {
    let mut engine = Engine::default();
    let (commands, errors) = parse(&format!("{data}{syntax}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut tables = Vec::new();
    for command in &commands {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error}", command.first_line),
        }
    }
    (engine, tables)
}

pub fn engine_run(source: &str) -> (Engine, Vec<Table>) {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error}", command.first_line),
        }
    }
    (engine, tables)
}

pub fn value(tables: &[Table], title: &str, row: &str, column: &str) -> f64 {
    let table = tables
        .iter()
        .find(|t| t.title == title)
        .unwrap_or_else(|| panic!("no table {title}"));
    let r = row_keys(table)
        .iter()
        .position(|k| k == row)
        .unwrap_or_else(|| panic!("{title}: no row {row} in {:?}", row_keys(table)));
    let c = table
        .column_titles()
        .iter()
        .position(|t| t == column)
        .unwrap_or_else(|| panic!("{title}: no column {column} in {:?}", table.column_titles()));
    match &table.rows[r][c] {
        Cell::Number(n) => *n,
        other => panic!("{title} / {row} / {column}: {other:?}"),
    }
}

pub fn find_table<'t>(tables: &'t [Table], title: &str) -> &'t Table {
    tables
        .iter()
        .find(|t| t.title == title)
        .unwrap_or_else(|| panic!("no table {title}"))
}

pub fn find_or_list<'t>(tables: &'t [Table], title: &str) -> &'t Table {
    tables.iter().find(|t| t.title == title).unwrap_or_else(|| {
        panic!(
            "no table {title} in {:?}",
            tables.iter().map(|t| &t.title).collect::<Vec<_>>()
        )
    })
}

/// The row headers (the response category and the parameter, or the model) joined with " / ",
/// the first carried from the row above.
pub fn row_keys_two(table: &Table) -> Vec<String> {
    let mut carried = String::new();
    table
        .rows
        .iter()
        .map(|row| {
            let text = |c: &Cell| match c {
                Cell::Text(t) => t.clone(),
                Cell::Number(n) => format!("{n}"),
                Cell::Empty => String::new(),
            };
            let first = text(&row[0]);
            if !first.is_empty() {
                carried = first;
            }
            match row.get(1) {
                Some(Cell::Text(second)) if !second.is_empty() => format!("{carried} / {second}"),
                _ => carried.clone(),
            }
        })
        .collect()
}

pub fn near_9(got: f64, want: f64, what: &str) {
    assert!(
        (got - want).abs() <= 1e-9 * want.abs().max(1e-3),
        "{what}: {got} vs {want}"
    );
}

pub fn same_cell(a: &Cell, b: &Cell) -> bool {
    match (a, b) {
        (Cell::Number(x), Cell::Number(y)) => {
            (x - y).abs() <= 1e-7 * x.abs().max(y.abs()).max(1e-3)
        }
        (Cell::Text(x), Cell::Text(y)) => x == y,
        (Cell::Empty, Cell::Empty) => true,
        _ => false,
    }
}

pub fn run_showing_errors(source: &str) -> Vec<Table> {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?} in {source}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error}", command.first_line),
        }
    }
    tables
}

pub fn number_of(cell: &Cell) -> f64 {
    match cell {
        Cell::Number(n) => *n,
        other => panic!("{other:?} is no number"),
    }
}

pub fn fixture(name: &str) -> String {
    format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

pub fn near_8(got: f64, want: f64, what: &str) {
    assert!(
        (got - want).abs() <= 1e-8 * want.abs().max(1e-3),
        "{what}: {got} vs {want}"
    );
}

pub fn show_trimmed(engine: &Engine, name: &str) -> Option<String> {
    let data = engine.dataset()?;
    Some(match data.variable(name).ok()?.values() {
        Values::Numeric(values) => values
            .iter()
            .map(|v| v.map_or(".".into(), |v| v.to_string()))
            .collect::<Vec<_>>()
            .join(" "),
        Values::String(values) => values
            .iter()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("|"),
    })
}

/// The first cell of each row.
pub fn first_column_keys(table: &Table) -> Vec<String> {
    table
        .rows
        .iter()
        .map(|row| match &row[0] {
            Cell::Text(t) => t.clone(),
            _ => String::new(),
        })
        .collect()
}

pub fn num_plain(cell: &Cell) -> f64 {
    match cell {
        Cell::Number(n) => *n,
        other => panic!("{other:?}"),
    }
}

pub fn run_showing_source(source: &str) -> Vec<Table> {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?} in {source}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error} in {source}", command.first_line),
        }
    }
    tables
}

/// The row headers joined with " / ", an empty first header carried from the row above.
pub fn row_keys_one_sample(table: &Table) -> Vec<String> {
    let one = (table.title.starts_with("One-Sample") && !table.title.contains("Effect"))
        || table.title.starts_with("Report");
    let mut carried = String::new();
    table
        .rows
        .iter()
        .map(|row| {
            let text = |c: &Cell| match c {
                Cell::Text(t) => t.clone(),
                Cell::Number(n) => format!("{n}"),
                Cell::Empty => String::new(),
            };
            let first = text(&row[0]);
            if !first.is_empty() {
                carried = first;
            }
            let second = if one { String::new() } else { text(&row[1]) };
            if second.is_empty() {
                carried.clone()
            } else {
                format!("{carried} / {second}")
            }
        })
        .collect()
}

/// The tables and charts of the last command, and the warnings.
pub fn run_charts(data: &str, source: &str) -> (Vec<Table>, Vec<Chart>, Vec<String>) {
    let (commands, errors) = parse(&format!("{data}{source}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let (mut tables, mut charts) = (Vec::new(), Vec::new());
    for command in &commands {
        tables = engine
            .execute(&command.command)
            .unwrap_or_else(|e| panic!("line {}: {e}", command.first_line));
        charts = engine.take_charts();
    }
    (tables, charts, engine.warnings().to_vec())
}

pub fn near_within(got: f64, want: f64, tolerance: f64, what: &str) {
    assert!(
        (got - want).abs() <= tolerance * want.abs().max(1e-3),
        "{what}: {got} vs {want}"
    );
}

pub fn show_untrimmed(engine: &Engine, name: &str) -> Option<String> {
    let data = engine.dataset()?;
    Some(match data.variable(name).ok()?.values() {
        Values::Numeric(values) => {
            let text = values
                .iter()
                .map(|v| v.map_or(".".into(), |v| v.to_string()));
            text.collect::<Vec<_>>().join(" ")
        }
        Values::String(values) => values.iter().collect::<Vec<_>>().join("|"),
    })
}

/// The row headers (the columns before the first one titled Statistic, Case Number or with a
/// slash) joined with " / ", the empty ones left out.
pub fn row_keys_by_titles(table: &Table) -> Vec<String> {
    let titles = table.column_titles();
    let count = titles
        .iter()
        .position(|t| t.contains(" / ") || t == "Statistic" || t == "Case Number")
        .unwrap_or(1);
    table
        .rows
        .iter()
        .map(|row| {
            row[..count]
                .iter()
                .map(|c| match c {
                    Cell::Text(t) => t.clone(),
                    Cell::Number(n) => format!("{n}"),
                    Cell::Empty => String::new(),
                })
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .collect()
}

/// The number in `row` under the column whose full title is `column`.
pub fn at(table: &Table, row: usize, column: &str) -> f64 {
    let i = table
        .column_titles()
        .iter()
        .position(|c| c == column)
        .unwrap_or_else(|| panic!("no column {column} in {:?}", table.column_titles()));
    match &table.rows[row][i] {
        Cell::Number(n) => *n,
        other => panic!("{other:?} is no number"),
    }
}

pub fn fails_on(data: &str, syntax: &str) -> String {
    let (commands, errors) = parse(&format!("{data}{syntax}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in &commands {
        if let Err(e) = engine.execute(&command.command) {
            return e.0;
        }
    }
    panic!("no error");
}

pub fn value_nth(tables: &[Table], title: &str, nth: usize, row: &str, column: &str) -> f64 {
    let table = tables
        .iter()
        .filter(|t| t.title == title)
        .nth(nth)
        .unwrap_or_else(|| panic!("no table {title} number {nth}"));
    let r = row_keys(table)
        .iter()
        .position(|k| k == row)
        .unwrap_or_else(|| panic!("{title}: no row {row} in {:?}", row_keys(table)));
    let c = table
        .column_titles()
        .iter()
        .position(|t| t == column)
        .unwrap_or_else(|| panic!("{title}: no column {column} in {:?}", table.column_titles()));
    match &table.rows[r][c] {
        Cell::Number(n) => *n,
        other => panic!("{title} / {row} / {column}: {other:?}"),
    }
}

pub fn tokens(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut word = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() || matches!(c, '_' | '#' | '$' | '@') {
            word.push(c);
        } else {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            out.push(c.to_string());
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

pub fn text_or_panic(cell: &Cell) -> &str {
    match cell {
        Cell::Text(t) => t,
        other => panic!("{other:?}"),
    }
}

/// The last S-stress of the iteration history; how many iterations run before the roundoff
/// stops them is not part of the fit.
pub fn final_sstress(tables: &[Table]) -> f64 {
    let rows = &table(tables, "Iteration History").rows;
    number(&rows[rows.len() - 1][1])
}

/// The row headers (the coefficient, the variable and the statistic) joined with " / ", the
/// first two carried from the row above.
pub fn row_keys_three(table: &Table) -> Vec<String> {
    let mut carried = [String::new(), String::new()];
    table
        .rows
        .iter()
        .map(|row| {
            carry_headers(&mut carried, row);
            let last = match &row[2] {
                Cell::Text(t) => t.clone(),
                _ => String::new(),
            };
            format!("{} / {} / {}", carried[0], carried[1], last)
        })
        .collect()
}

pub const DATA: &str = "DATA LIST FREE / y y3 x1 x2 o g xm z r b v zv g4 gm.
BEGIN DATA
1 1 29.4 8 1 2 29.4 6 22.01 1 29.9 4.1 2 2
1 1 10.5 8 4 4 10.5 2 15.01 1 26.4 5.4 5 4
2 2 42.5 12 2 4 42.5 8 26.49 1 24.7 8 4 .
1 1 11.1 7 1 2 11.1 2 16.58 1 30.7 0.5 2 2
2 2 45.8 8 3 2 45.8 9 25.33 2 35.2 8 2 2
2 3 52 10 3 4 52 10 26.69 1 32.8 8 5 4
2 2 43.3 5 2 3 43.3 9 21.66 1 30.2 8 3 3
1 2 39.9 4 1 4 39.9 . 22.32 1 27.1 1.2 5 4
2 2 48.3 5 1 3 48.3 10 22.71 2 31.9 8 3 3
2 3 58.1 5 2 1 58.1 12 25.33 1 11.7 8 1 1
2 3 53.2 4 2 2 . 11 23.82 2 36 8 2 2
1 1 14.7 12 2 1 14.7 3 8.8 1 29.4 7.2 1 1
1 1 13.6 7 4 1 13.6 3 16.28 1 30.6 8.1 1 1
1 1 24.9 9 1 2 24.9 5 18.72 2 31 9.4 2 2
1 1 35.4 11 1 1 35.4 7 15.05 1 28.8 2.7 1 1
1 3 45.2 9 2 4 45.2 9 24.04 1 26.1 9.1 5 4
1 2 51.6 3 1 1 51.6 10 20.02 1 30.9 5 1 .
2 3 53.8 8 3 4 . 11 31.17 2 48.9 8 5 4
1 1 17.7 8 4 3 17.7 4 17.53 1 30.4 6.3 3 3
1 1 22.6 7 2 2 22.6 5 16.84 1 26.8 7.2 2 2
2 2 41.8 10 2 2 41.8 8 22.22 2 15.7 8 2 2
2 3 48.7 3 2 2 . 10 24.67 2 33.1 8 2 2
2 2 53 9 4 1 53 11 25.39 2 25.6 8 1 1
1 1 26 3 2 1 26 5 17.75 1 29.3 2.3 1 1
2 3 55.6 6 1 2 55.6 11 28.79 2 44.4 8 2 2
1 1 15.9 8 1 2 15.9 3 14.75 1 31.8 8.6 2 2
1 2 51.9 2 3 3 51.9 10 27.5 1 32.1 8.1 3 3
1 1 11.2 12 1 1 11.2 2 13.56 1 31.5 6.2 1 1
2 3 56.2 3 2 3 56.2 11 24.41 2 24.3 8 3 3
2 1 15.2 3 4 1 15.2 3 15.22 2 27.9 8 1 1
1 3 55.9 2 4 2 55.9 11 25.68 1 26.6 0.4 2 2
1 3 57.3 12 1 3 57.3 11 27.89 1 32.3 0.5 3 3
1 2 56.9 2 1 3 56.9 11 24.84 1 35 6.7 3 3
2 3 46.9 4 1 4 46.9 9 25.86 2 49 8 5 4
1 1 41 11 2 3 41 8 22.77 1 31.2 9.7 3 3
1 1 23.3 9 3 3 23.3 5 20.34 1 29.8 5.4 3 3
2 2 40.6 7 4 3 40.6 8 24.94 2 15.6 8 3 3
1 1 49.8 6 1 1 49.8 10 20.93 1 28.3 1.5 1 1
2 1 10.5 3 1 1 10.5 2 11.16 2 16.9 8 1 1
1 1 37.9 3 2 1 37.9 8 19.88 2 30.5 5.2 1 .
2 3 45.9 12 1 4 45.9 9 27.1 2 28.7 8 4 .
1 1 26.7 2 2 2 26.7 5 16.7 1 30.9 7.3 2 2
2 2 50.3 10 2 4 50.3 10 29.05 1 14.5 8 4 4
1 1 16.6 3 3 4 16.6 3 15.09 1 30.4 8.8 5 4
1 1 15.8 6 1 3 15.8 3 13.16 1 30 3.5 3 3
1 2 26.8 9 3 2 26.8 5 18.88 2 27.4 3 2 2
1 3 33 10 4 3 33 7 17.65 1 26 7.7 3 3
1 1 17.5 2 1 2 . 4 13.22 2 32.8 8 2 2
2 2 47.8 11 1 4 47.8 10 28.49 2 10.2 8 4 4
1 2 49.2 2 3 3 49.2 10 25.69 1 28.1 6.2 3 3
1 1 18.7 9 2 4 18.7 4 17.31 1 29.7 4.9 4 4
2 2 35 12 4 3 35 7 18.73 2 32.8 8 3 3
1 1 27.6 8 1 4 27.6 6 20.25 1 28.8 7.4 4 4
1 1 35.9 1 4 1 . 7 22.64 2 26.5 5.4 1 1
2 2 38.9 8 1 4 38.9 8 25.58 1 14 8 4 4
2 2 54 5 2 3 54 11 30.28 2 27.6 8 3 3
2 2 37.3 8 4 2 37.3 7 22.07 2 29.8 8 2 2
1 2 46.1 3 4 4 46.1 9 28.94 2 32.4 8.6 5 4
1 1 16.8 11 4 2 16.8 3 16.57 1 25.9 2.8 2 2
1 1 47.4 4 3 1 47.4 9 25.93 1 31.6 5.4 1 1
2 3 51.2 12 3 2 51.2 10 26.06 2 49.6 8 2 2
1 2 47.7 3 4 4 47.7 10 25.69 1 28.2 8.1 5 4
1 1 49.5 12 2 1 . 10 21.1 1 28.3 0.9 1 1
2 3 44.4 12 3 3 . 9 20.7 2 33.7 8 3 3
1 3 54 11 3 1 54 11 23.13 1 26.3 2.5 1 1
1 1 25 1 4 1 25 5 19.14 1 31 8.7 1 1
2 1 20.9 12 2 4 20.9 4 17.15 2 31.4 8 4 4
1 1 23.9 11 3 1 23.9 5 15.95 2 35.8 2.2 1 1
2 3 49.9 9 1 2 49.9 10 24.51 1 18.6 8 2 2
1 3 53.1 5 4 4 53.1 11 29.16 1 32.7 2.2 5 4
2 2 18 12 3 3 18 4 19.81 2 28.9 8 3 3
2 3 59.3 12 4 4 59.3 12 29.61 2 18.5 8 5 4
1 2 45.8 5 3 3 45.8 9 26.07 1 30.9 4.5 3 3
1 3 50.9 3 3 4 50.9 10 30.27 1 30.8 4.7 5 4
2 2 44.9 9 4 3 . 9 22.25 2 55.7 8 3 3
1 1 29.7 6 2 1 29.7 6 14.91 1 31.8 6.8 1 1
2 2 39.3 7 4 3 39.3 8 25.75 2 25.5 8 3 3
1 1 49.4 4 1 1 49.4 10 20.08 1 26.6 4.8 1 1
1 1 12.1 9 2 3 12.1 2 15.92 1 30.8 8.3 3 3
1 1 47.8 7 2 3 . 10 21.03 1 30.9 9.6 3 3
1 2 48.5 3 2 2 48.5 10 24.25 1 33.7 5.6 2 2
1 1 45 3 3 1 45 9 24.7 1 26.4 7.5 1 1
1 3 32.9 10 3 2 32.9 7 21.62 1 29.7 8.3 2 2
1 2 45.9 1 2 3 45.9 9 22.59 1 27.5 7.5 3 3
1 1 17.8 10 1 3 17.8 4 14.18 2 28.5 6.7 3 3
1 1 24.9 3 1 4 24.9 5 20.19 2 31.9 6.9 5 4
2 2 56.1 11 1 3 56.1 11 24.28 2 35.2 8 3 3
1 1 22.1 11 1 3 22.1 4 12.48 1 33.5 3.3 3 3
2 3 11.8 11 3 2 11.8 2 16.3 2 47.7 8 2 2
2 1 14.8 5 4 1 14.8 . 11.03 1 36.9 8 1 .
1 1 44.1 10 4 1 44.1 9 18.92 1 32.8 3.5 1 1
1 1 12.3 9 1 3 12.3 2 15.3 1 24.9 6.1 3 3
1 1 21.5 7 3 3 21.5 4 13.95 1 28.3 6.1 3 3
2 3 47.8 8 3 4 47.8 10 29.51 2 27.4 8 5 4
2 1 28.1 3 2 1 28.1 6 15.06 2 27.8 8 1 1
1 2 37.6 7 3 3 37.6 8 18.25 1 29.4 6.7 3 3
1 1 31 11 1 1 31 6 15.83 1 33.7 9.7 1 1
1 2 21.2 7 4 2 . 4 18.47 2 30.9 1 2 2
2 2 59.6 7 1 1 59.6 12 24.84 2 35.3 8 1 1
1 1 26.7 2 2 3 26.7 5 17.54 2 30.8 3.3 3 3
2 1 24.6 3 2 2 24.6 5 17.1 2 41.4 8 2 2
1 3 42.9 11 3 4 42.9 9 22.71 2 30.4 7.3 5 4
1 1 23.5 10 2 4 23.5 5 19.04 2 29.3 4 4 4
2 1 12 10 4 3 . 2 14.68 1 37.2 8 3 3
1 1 19.1 10 3 1 19.1 4 10.97 1 30 9.9 1 1
2 1 41.2 9 2 1 41.2 8 20.16 2 19.5 8 1 1
1 2 37.4 10 4 2 37.4 7 25.75 2 28.3 4.9 2 2
1 3 45 8 4 3 45 9 28.25 2 33.1 8.2 3 3
1 1 31.1 12 1 3 31.1 6 17.93 1 30.1 7.9 3 3
2 1 26.7 3 1 3 26.7 5 19.92 1 31.8 8 3 3
1 2 54.5 4 4 1 54.5 11 25.01 1 28.6 1.6 1 1
1 2 13.8 7 4 2 13.8 3 18.84 1 31 7.9 2 2
1 1 50.4 10 2 1 50.4 10 23.71 1 31.4 5.7 1 1
2 1 52.5 11 1 2 52.5 10 28.65 2 17.8 8 2 2
2 3 35.6 9 4 4 35.6 7 25.88 2 23.9 8 4 4
1 1 12.9 3 3 1 12.9 3 11.12 1 30.9 7.4 1 1
2 2 41.9 8 1 4 41.9 8 24.64 2 28.6 8 4 4
1 2 16.4 7 1 4 16.4 3 17.76 1 26.3 8.9 5 4
2 1 46.4 8 3 1 46.4 9 21.38 1 37.5 8 1 1
1 1 19 4 4 3 19 4 14.76 1 30.3 6.2 3 .
2 1 18.8 9 1 2 . 4 17.05 2 19.3 8 2 2
1 2 52.3 12 1 1 52.3 10 21.86 1 27.9 2.7 1 1
1 1 15.1 2 1 3 15.1 3 11.86 1 29.6 1.3 3 3
2 2 51.9 8 3 3 51.9 10 31.65 2 33.5 8 3 3
1 1 29.3 5 1 1 29.3 6 13.11 2 27.7 9 1 1
1 1 18.3 3 2 3 18.3 4 18.2 2 30.7 3.8 3 3
2 1 24.8 4 4 2 24.8 5 22.64 2 37.1 8 2 2
1 1 33.7 9 4 1 33.7 7 19.76 1 31.7 8.6 1 1
2 3 40.4 6 2 2 40.4 8 20.86 1 39.8 8 2 2
2 2 51.2 9 2 4 51.2 10 28.8 2 15.1 8 5 4
2 3 54.2 12 3 4 54.2 11 29.98 2 15.5 8 4 4
1 1 13.2 8 1 3 13.2 3 13.93 1 28.8 8.1 3 3
2 3 39.3 10 4 4 . 8 24.97 2 48.8 8 4 4
1 1 30.1 3 3 2 30.1 6 21.06 1 24.2 7.7 2 2
1 2 59.7 6 1 3 59.7 12 25.92 1 30.9 4.9 3 3
1 1 29.2 5 3 4 29.2 6 17.23 2 26.2 9.6 5 4
2 1 42 5 3 1 42 8 22.9 2 46.8 8 1 1
1 3 55 7 3 3 55 11 25.79 1 27.8 8 3 3
2 2 25.6 4 2 4 25.6 5 20.16 1 26.3 8 4 4
1 2 39.7 6 1 4 39.7 . 22.66 2 31.4 3 5 4
2 3 57.4 11 2 4 57.4 11 30.74 2 26.7 8 4 4
2 1 30.9 7 4 1 30.9 6 17.7 1 62.7 8 1 1
1 2 26.4 9 3 3 26.4 5 18.46 1 28.4 5 3 3
1 2 55.8 5 4 1 55.8 11 23.61 2 29.3 2.9 1 1
2 2 38.3 7 4 2 38.3 . 24.24 2 36.3 8 2 2
2 2 44.2 12 1 4 44.2 9 25.32 2 31.9 8 5 4
2 2 33.9 3 2 2 . . 22.31 2 30.4 8 2 2
1 1 45.7 11 1 3 45.7 . 23.08 1 29.9 3.6 3 3
2 3 59.4 7 3 3 59.4 12 29.38 2 34.2 8 3 3
2 2 53.2 8 2 3 53.2 11 28.96 2 41.6 8 3 3
END DATA.
";

pub const COMMANDS: &[&str] = &[
    "FREQUENCIES g h /STATISTICS=MEAN MEDIAN STDDEV SKEWNESS KURTOSIS /PERCENTILES=25 75.",
    "DESCRIPTIVES x z y /STATISTICS=MEAN STDDEV VARIANCE MIN MAX SKEWNESS KURTOSIS.",
    "MEANS y BY g h /CELLS=MEAN COUNT STDDEV MEDIAN.",
    "EXAMINE y BY g /PLOT=NONE /STATISTICS=DESCRIPTIVES.",
    "CROSSTABS g BY h /STATISTICS=CHISQ PHI LAMBDA /CELLS=COUNT EXPECTED.",
    "CORRELATIONS x z y /STATISTICS=DESCRIPTIVES.",
    "NONPAR CORR x z y.",
    "REGRESSION /DEPENDENT y /METHOD=ENTER x z.",
    "T-TEST GROUPS=h(1,2) /VARIABLES=y x.",
    "T-TEST PAIRS=x WITH z.",
    "T-TEST /TESTVAL=5 /VARIABLES=y.",
    "ONEWAY y BY g /STATISTICS=DESCRIPTIVES HOMOGENEITY /POSTHOC=TUKEY.",
    "GLM y BY g h WITH x.",
    "UNIANOVA y BY g WITH x /EMMEANS=TABLES(g).",
    "MANOVA y x BY g(1,3).",
    "LOGISTIC REGRESSION b WITH x z.",
    "NPAR TESTS /M-W=y BY h(1,2).",
    "NPAR TESTS /K-W=y BY g(1,3).",
    "NPAR TESTS /WILCOXON=x WITH z.",
    "NPAR TESTS /CHISQUARE=o.",
    "NPAR TESTS /RUNS(MEDIAN)=y.",
    "NPAR TESTS /K-S(NORMAL)=y.",
    "NPAR TESTS /BINOMIAL=b.",
    "FACTOR /VARIABLES x z y /PRINT=INITIAL EXTRACTION.",
    "RELIABILITY /VARIABLES=x z y /SUMMARY=TOTAL.",
    "DISCRIMINANT /GROUPS=g(1,3) /VARIABLES=x z y.",
    "QUICK CLUSTER x z y /CRITERIA=CLUSTER(2).",
    "NOMREG o BY g WITH x.",
    "PLUM o BY g WITH x.",
    "GENLIN y BY g WITH x.",
    "GENLIN b (REFERENCE=FIRST) BY g WITH x /MODEL g x DISTRIBUTION=BINOMIAL LINK=LOGIT.",
    "CURVEFIT y WITH x.",
    "PARTIAL CORR x WITH y BY z.",
    "COXREG y /STATUS=b(1) /METHOD=ENTER x.",
    "SORT CASES BY x.",
    "TWOSTEP CLUSTER /CONTINUOUS VARIABLES=x z y.",
    "SUMMARIZE /TABLES=x y /CELLS=COUNT MEAN.",
    "CTABLES /TABLE y BY g.",
    "OLAP CUBES y BY g /CELLS=MEAN COUNT.",
    "MODEL PROGRAM p1=1 p2=1.\nCOMPUTE PRED = p1 + p2*x.\nNLR y.",
    "SURVIVAL TABLE=y /INTERVALS=THRU 100 BY 10 /STATUS=b(1).",
    "CATREG VARIABLES=o x /ANALYSIS=o(LEVEL=NOMI) WITH x(LEVEL=NUME).",
    "VARCOMP y BY g h /RANDOM=g.",
    "MIXED y BY g h WITH x /FIXED=g x /RANDOM=h.",
    "CORRESPONDENCE TABLE=g(1,3) BY o(1,4).",
    "ANOVA y BY g(1,3) h(1,2).",
    "HILOGLINEAR g(1,3) h(1,2) o(1,4) /MAXORDER=2.",
    "LOGLINEAR g(1,3) h(1,2) /DESIGN=g h.",
    "GENLOG g h /MODEL=POISSON /DESIGN=g h.",
    "MULT RESPONSE GROUPS=$m 'm' (g h (1,3)) /FREQUENCIES=$m.",
    "2SLS y WITH x z /INSTRUMENTS=x g.",
    "QUANTILE REGRESSION y WITH x z.",
    "PROBIT b OF o WITH x /LOG=NONE.",
    "ROC y BY b(1).",
    "KNN b BY g WITH x z.",
    "NAIVEBAYES b BY g WITH x z.",
    "TREE b [n] BY g [n] x [s] z [s].",
    "MVA VARIABLES=x z y.",
    "PLS y WITH x z.",
    "HOMALS VARIABLES=g(3) h(2) o(4).",
    "CATPCA VARIABLES=x z y /ANALYSIS=x z y.",
    "REPORT /VARIABLES=y x /BREAK=g /SUMMARY=MEAN.",
    "RATIO STATISTICS x WITH z /PRINT=COD MEAN.",
    "NPTESTS /INDEPENDENT TEST (y) GROUP (h).",
    "WEIGHTED KAPPA g h.",
    "CODEBOOK x y /STATISTICS=COUNT PERCENT MEAN STDDEV QUARTILES.",
    "FREQUENCIES x /FORMAT=NOTABLE /NTILES=4 /STATISTICS=MODE.",
    "DESCRIPTIVES x /SAVE.\nLIST zx.",
    "REGRESSION /STATISTICS=COEFF R ANOVA CHANGE /DEPENDENT y /METHOD=STEPWISE x z /RESIDUALS=DURBIN /SAVE=PRED RESID.\nLIST pre_1 res_1.",
    "GRAPH /SCATTERPLOT=x WITH y.",
    "PPLOT /VARIABLES=y /DISTRIBUTION=NORMAL.",
    "FACTOR /VARIABLES x z y /EXTRACTION=PC /ROTATION=VARIMAX /PRINT=ROTATION.",
    "ALSCAL VARIABLES=x z y w s.",
    "PRINCALS VARIABLES=g(3) h(2) o(4) /ANALYSIS=g h o.",
    "OVERALS VARIABLES=g(3) h(2) o(4) /ANALYSIS=g h o /SETS=3(1,1,1).",
    "ANACOR TABLE=g(1,3) BY o(1,4).",
    "PROPORTIONS /ONESAMPLE b.",
    "BOOTSTRAP /CRITERIA NSAMPLES=20.\nDESCRIPTIVES y.",
    "GENLIN y BY g h WITH x /MODEL g h x /REPEATED SUBJECT=g.",
    "GLM y BY g /LMATRIX=g 1 -1 0.",
    "SPCHART /XR=x BY g.",
    "DETECTANOMALY /VARIABLES CATEGORICAL=g SCALE=x z y.",
    "OPTIMAL BINNING /VARIABLES GUIDE=b BIN=x.",
    "KM y BY g /STATUS=b(1) /PRINT=MEAN.",
    "PARTIAL CORR x y BY z.",
    "GLM y BY g /POSTHOC=g(TUKEY BONFERRONI SCHEFFE LSD SNK DUNCAN GH T2 T3 C DUNNETT GT2 GABRIEL QREGW FREGW BTUKEY).",
    "UNIANOVA y BY g h /POSTHOC=g h(TUKEY GH) /EMMEANS=TABLES(g*h) COMPARE(g).",
    "ONEWAY y BY g /POSTHOC=SNK DUNCAN GH T2 T3 C DUNNETT GT2 GABRIEL WALLER QREGW FREGW BTUKEY BONFERRONI SIDAK SCHEFFE LSD /STATISTICS=BROWNFORSYTHE WELCH.",
    "ONEWAY y BY g /CONTRAST=1 -1 0 /CONTRAST=1 0 -1 /POLYNOMIAL=2.",
    "EXAMINE y BY g h /PLOT=BOXPLOT HISTOGRAM NPPLOT SPREADLEVEL /STATISTICS=DESCRIPTIVES EXTREME /PERCENTILES.",
    "MEANS y BY g BY h /STATISTICS=ANOVA LINEARITY.",
    "CROSSTABS g BY h BY o /STATISTICS=ALL /CELLS=ALL.",
    "CROSSTABS g BY h /STATISTICS=CMH(1) RISK KAPPA MCNEMAR ETA.",
    "NPAR TESTS /FRIEDMAN=x z y.",
    "NPAR TESTS /COCHRAN=b o.",
    "NPAR TESTS /MCNEMAR=b WITH b.",
    "NPAR TESTS /MEDIAN=y BY g(1,3).",
    "NPAR TESTS /J-T=y BY g(1,3).",
    "T-TEST GROUPS=g(1,3) /VARIABLES=y.",
    "REGRESSION /DEPENDENT y /METHOD=STEPWISE x z /STATISTICS=ALL /RESIDUALS=DEFAULTS DURBIN OUTLIERS.",
    "LOGISTIC REGRESSION b WITH x z /METHOD=FSTEP(LR) /PRINT=ALL.",
    "NOMREG o BY g h WITH x z /PRINT=CPS MFI PARAMETER LRT FIT SUMMARY CLASSTABLE IC.",
    "COXREG y /STATUS=b(1) /METHOD=FSTEP(LR) x z /PRINT=ALL.",
    "KM y BY g /STATUS=b(1) /TEST=LOGRANK BRESLOW TARONE /PLOT=SURVIVAL HAZARD.",
    "FACTOR /VARIABLES x z y /PRINT=ALL /PLOT=EIGEN ROTATION(1 2) /EXTRACTION=ML /ROTATION=PROMAX.",
    "DISCRIMINANT /GROUPS=g(1,3) /VARIABLES=x z y /METHOD=WILKS /STATISTICS=ALL /CLASSIFY=SEPARATE.",
    "CLUSTER x z y /METHOD=BAVERAGE /PRINT=DISTANCE CLUSTER(2,3) /PLOT=DENDROGRAM.",
    "QUICK CLUSTER x z y /CRITERIA=CLUSTER(3) /PRINT=INITIAL CLUSTER DISTANCE ANOVA.",
    "RELIABILITY /VARIABLES=x z y /MODEL=ALPHA /STATISTICS=ALL /ICC=MODEL(MIXED).",
    "CORRELATIONS x z y /STATISTICS=ALL.",
    "PARTIAL CORR x WITH y BY z /STATISTICS=ALL.",
    "GENLIN b BY g /MODEL g DISTRIBUTION=BINOMIAL LINK=LOGIT /PRINT CPS DESCRIPTIVES MODELINFO FIT SOLUTION.",
    "PLUM o BY g h WITH x /PRINT=CELLINFO FIT PARAMETER SUMMARY TPARALLEL.",
    "MIXED y BY g h WITH x /FIXED=g h x /RANDOM=g | SUBJECT(h) /PRINT=SOLUTION TESTCOV.",
    "MANOVA y x z BY g(1,3) /PRINT=CELLINFO HOMOGENEITY SIGNIF.",
    "CORRESPONDENCE TABLE=g(1,3) BY o(1,3) /PRINT=TABLE RPROFILES CPROFILES RPOINTS CPOINTS RCONF CCONF.",
    "PROBIT b OF s WITH x.",
    "CURVEFIT y WITH x /MODEL=ALL.",
    "SURVIVAL TABLE=y BY g(1,3) /INTERVALS=THRU 20 BY 2 /STATUS=b(1).",
    "DESCRIPTIVES x z y /SAVE.",
    "FREQUENCIES g h y /HISTOGRAM /PIECHART /PERCENTILES=10 90 /GROUPED=y.",
    "RANK VARIABLES=y BY g /NTILES(4) /RANK /NORMAL /PROPORTION.",
    "ROC y BY b(1) /PLOT=CURVE /PRINT=SE COORDINATES.",
    "RATIO STATISTICS x WITH z /PRINT=MEAN MEDIAN COD PRD.",
    "UNIANOVA y BY g h WITH x /EMMEANS=TABLES(g) COMPARE ADJ(SIDAK) /PRINT=DESCRIPTIVE HOMOGENEITY PARAMETER ETASQ OPOWER.",
];

pub const DATA_2: &str = "DATA LIST FREE / y y3 x1 x2 o g xm z r b v zv g4 gm tr w.
BEGIN DATA
1 1 29.4 8 1 2 29.4 6 22.01 1 29.9 4.1 2 2 0 1
1 1 10.5 8 4 4 10.5 2 15.01 1 26.4 5.4 5 4 1 2
2 2 42.5 12 2 4 42.5 8 26.49 1 24.7 8 4 . 1 3
1 1 11.1 7 1 2 11.1 2 16.58 1 30.7 0.5 2 2 0 1
2 2 45.8 8 3 2 45.8 9 25.33 2 35.2 8 2 2 1 2
2 3 52 10 3 4 52 10 26.69 1 32.8 8 5 4 1 3
2 2 43.3 5 2 3 43.3 9 21.66 1 30.2 8 3 3 0 1
1 2 39.9 4 1 4 39.9 . 22.32 1 27.1 1.2 5 4 1 2
2 2 48.3 5 1 3 48.3 10 22.71 2 31.9 8 3 3 1 3
2 3 58.1 5 2 1 58.1 12 25.33 1 11.7 8 1 1 0 1
2 3 53.2 4 2 2 . 11 23.82 2 36 8 2 2 1 2
1 1 14.7 12 2 1 14.7 3 8.8 1 29.4 7.2 1 1 1 3
1 1 13.6 7 4 1 13.6 3 16.28 1 30.6 8.1 1 1 0 1
1 1 24.9 9 1 2 24.9 5 18.72 2 31 9.4 2 2 1 2
1 1 35.4 11 1 1 35.4 7 15.05 1 28.8 2.7 1 1 1 3
1 3 45.2 9 2 4 45.2 9 24.04 1 26.1 9.1 5 4 0 1
1 2 51.6 3 1 1 51.6 10 20.02 1 30.9 5 1 . 1 2
2 3 53.8 8 3 4 . 11 31.17 2 48.9 8 5 4 1 3
1 1 17.7 8 4 3 17.7 4 17.53 1 30.4 6.3 3 3 0 1
1 1 22.6 7 2 2 22.6 5 16.84 1 26.8 7.2 2 2 1 2
2 2 41.8 10 2 2 41.8 8 22.22 2 15.7 8 2 2 1 3
2 3 48.7 3 2 2 . 10 24.67 2 33.1 8 2 2 0 1
2 2 53 9 4 1 53 11 25.39 2 25.6 8 1 1 1 2
1 1 26 3 2 1 26 5 17.75 1 29.3 2.3 1 1 1 3
2 3 55.6 6 1 2 55.6 11 28.79 2 44.4 8 2 2 0 1
1 1 15.9 8 1 2 15.9 3 14.75 1 31.8 8.6 2 2 1 2
1 2 51.9 2 3 3 51.9 10 27.5 1 32.1 8.1 3 3 1 3
1 1 11.2 12 1 1 11.2 2 13.56 1 31.5 6.2 1 1 0 1
2 3 56.2 3 2 3 56.2 11 24.41 2 24.3 8 3 3 1 2
2 1 15.2 3 4 1 15.2 3 15.22 2 27.9 8 1 1 1 3
1 3 55.9 2 4 2 55.9 11 25.68 1 26.6 0.4 2 2 0 1
1 3 57.3 12 1 3 57.3 11 27.89 1 32.3 0.5 3 3 1 2
1 2 56.9 2 1 3 56.9 11 24.84 1 35 6.7 3 3 1 3
2 3 46.9 4 1 4 46.9 9 25.86 2 49 8 5 4 0 1
1 1 41 11 2 3 41 8 22.77 1 31.2 9.7 3 3 1 2
1 1 23.3 9 3 3 23.3 5 20.34 1 29.8 5.4 3 3 1 3
2 2 40.6 7 4 3 40.6 8 24.94 2 15.6 8 3 3 0 1
1 1 49.8 6 1 1 49.8 10 20.93 1 28.3 1.5 1 1 1 2
2 1 10.5 3 1 1 10.5 2 11.16 2 16.9 8 1 1 1 3
1 1 37.9 3 2 1 37.9 8 19.88 2 30.5 5.2 1 . 0 1
2 3 45.9 12 1 4 45.9 9 27.1 2 28.7 8 4 . 1 2
1 1 26.7 2 2 2 26.7 5 16.7 1 30.9 7.3 2 2 1 3
2 2 50.3 10 2 4 50.3 10 29.05 1 14.5 8 4 4 0 1
1 1 16.6 3 3 4 16.6 3 15.09 1 30.4 8.8 5 4 1 2
1 1 15.8 6 1 3 15.8 3 13.16 1 30 3.5 3 3 1 3
1 2 26.8 9 3 2 26.8 5 18.88 2 27.4 3 2 2 0 1
1 3 33 10 4 3 33 7 17.65 1 26 7.7 3 3 1 2
1 1 17.5 2 1 2 . 4 13.22 2 32.8 8 2 2 1 3
2 2 47.8 11 1 4 47.8 10 28.49 2 10.2 8 4 4 0 1
1 2 49.2 2 3 3 49.2 10 25.69 1 28.1 6.2 3 3 1 2
1 1 18.7 9 2 4 18.7 4 17.31 1 29.7 4.9 4 4 1 3
2 2 35 12 4 3 35 7 18.73 2 32.8 8 3 3 0 1
1 1 27.6 8 1 4 27.6 6 20.25 1 28.8 7.4 4 4 1 2
1 1 35.9 1 4 1 . 7 22.64 2 26.5 5.4 1 1 1 3
2 2 38.9 8 1 4 38.9 8 25.58 1 14 8 4 4 0 1
2 2 54 5 2 3 54 11 30.28 2 27.6 8 3 3 1 2
2 2 37.3 8 4 2 37.3 7 22.07 2 29.8 8 2 2 1 3
1 2 46.1 3 4 4 46.1 9 28.94 2 32.4 8.6 5 4 0 1
1 1 16.8 11 4 2 16.8 3 16.57 1 25.9 2.8 2 2 1 2
1 1 47.4 4 3 1 47.4 9 25.93 1 31.6 5.4 1 1 1 3
2 3 51.2 12 3 2 51.2 10 26.06 2 49.6 8 2 2 0 1
1 2 47.7 3 4 4 47.7 10 25.69 1 28.2 8.1 5 4 1 2
1 1 49.5 12 2 1 . 10 21.1 1 28.3 0.9 1 1 1 3
2 3 44.4 12 3 3 . 9 20.7 2 33.7 8 3 3 0 1
1 3 54 11 3 1 54 11 23.13 1 26.3 2.5 1 1 1 2
1 1 25 1 4 1 25 5 19.14 1 31 8.7 1 1 1 3
2 1 20.9 12 2 4 20.9 4 17.15 2 31.4 8 4 4 0 1
1 1 23.9 11 3 1 23.9 5 15.95 2 35.8 2.2 1 1 1 2
2 3 49.9 9 1 2 49.9 10 24.51 1 18.6 8 2 2 1 3
1 3 53.1 5 4 4 53.1 11 29.16 1 32.7 2.2 5 4 0 1
2 2 18 12 3 3 18 4 19.81 2 28.9 8 3 3 1 2
2 3 59.3 12 4 4 59.3 12 29.61 2 18.5 8 5 4 1 3
1 2 45.8 5 3 3 45.8 9 26.07 1 30.9 4.5 3 3 0 1
1 3 50.9 3 3 4 50.9 10 30.27 1 30.8 4.7 5 4 1 2
2 2 44.9 9 4 3 . 9 22.25 2 55.7 8 3 3 1 3
1 1 29.7 6 2 1 29.7 6 14.91 1 31.8 6.8 1 1 0 1
2 2 39.3 7 4 3 39.3 8 25.75 2 25.5 8 3 3 1 2
1 1 49.4 4 1 1 49.4 10 20.08 1 26.6 4.8 1 1 1 3
1 1 12.1 9 2 3 12.1 2 15.92 1 30.8 8.3 3 3 0 1
1 1 47.8 7 2 3 . 10 21.03 1 30.9 9.6 3 3 1 2
1 2 48.5 3 2 2 48.5 10 24.25 1 33.7 5.6 2 2 1 3
1 1 45 3 3 1 45 9 24.7 1 26.4 7.5 1 1 0 1
1 3 32.9 10 3 2 32.9 7 21.62 1 29.7 8.3 2 2 1 2
1 2 45.9 1 2 3 45.9 9 22.59 1 27.5 7.5 3 3 1 3
1 1 17.8 10 1 3 17.8 4 14.18 2 28.5 6.7 3 3 0 1
1 1 24.9 3 1 4 24.9 5 20.19 2 31.9 6.9 5 4 1 2
2 2 56.1 11 1 3 56.1 11 24.28 2 35.2 8 3 3 1 3
1 1 22.1 11 1 3 22.1 4 12.48 1 33.5 3.3 3 3 0 1
2 3 11.8 11 3 2 11.8 2 16.3 2 47.7 8 2 2 1 2
2 1 14.8 5 4 1 14.8 . 11.03 1 36.9 8 1 . 1 3
1 1 44.1 10 4 1 44.1 9 18.92 1 32.8 3.5 1 1 0 1
1 1 12.3 9 1 3 12.3 2 15.3 1 24.9 6.1 3 3 1 2
1 1 21.5 7 3 3 21.5 4 13.95 1 28.3 6.1 3 3 1 3
2 3 47.8 8 3 4 47.8 10 29.51 2 27.4 8 5 4 0 1
2 1 28.1 3 2 1 28.1 6 15.06 2 27.8 8 1 1 1 2
1 2 37.6 7 3 3 37.6 8 18.25 1 29.4 6.7 3 3 1 3
1 1 31 11 1 1 31 6 15.83 1 33.7 9.7 1 1 0 1
1 2 21.2 7 4 2 . 4 18.47 2 30.9 1 2 2 1 2
2 2 59.6 7 1 1 59.6 12 24.84 2 35.3 8 1 1 1 3
1 1 26.7 2 2 3 26.7 5 17.54 2 30.8 3.3 3 3 0 1
2 1 24.6 3 2 2 24.6 5 17.1 2 41.4 8 2 2 1 2
1 3 42.9 11 3 4 42.9 9 22.71 2 30.4 7.3 5 4 1 3
1 1 23.5 10 2 4 23.5 5 19.04 2 29.3 4 4 4 0 1
2 1 12 10 4 3 . 2 14.68 1 37.2 8 3 3 1 2
1 1 19.1 10 3 1 19.1 4 10.97 1 30 9.9 1 1 1 3
2 1 41.2 9 2 1 41.2 8 20.16 2 19.5 8 1 1 0 1
1 2 37.4 10 4 2 37.4 7 25.75 2 28.3 4.9 2 2 1 2
1 3 45 8 4 3 45 9 28.25 2 33.1 8.2 3 3 1 3
1 1 31.1 12 1 3 31.1 6 17.93 1 30.1 7.9 3 3 0 1
2 1 26.7 3 1 3 26.7 5 19.92 1 31.8 8 3 3 1 2
1 2 54.5 4 4 1 54.5 11 25.01 1 28.6 1.6 1 1 1 3
1 2 13.8 7 4 2 13.8 3 18.84 1 31 7.9 2 2 0 1
1 1 50.4 10 2 1 50.4 10 23.71 1 31.4 5.7 1 1 1 2
2 1 52.5 11 1 2 52.5 10 28.65 2 17.8 8 2 2 1 3
2 3 35.6 9 4 4 35.6 7 25.88 2 23.9 8 4 4 0 1
1 1 12.9 3 3 1 12.9 3 11.12 1 30.9 7.4 1 1 1 2
2 2 41.9 8 1 4 41.9 8 24.64 2 28.6 8 4 4 1 3
1 2 16.4 7 1 4 16.4 3 17.76 1 26.3 8.9 5 4 0 1
2 1 46.4 8 3 1 46.4 9 21.38 1 37.5 8 1 1 1 2
1 1 19 4 4 3 19 4 14.76 1 30.3 6.2 3 . 1 3
2 1 18.8 9 1 2 . 4 17.05 2 19.3 8 2 2 0 1
1 2 52.3 12 1 1 52.3 10 21.86 1 27.9 2.7 1 1 1 2
1 1 15.1 2 1 3 15.1 3 11.86 1 29.6 1.3 3 3 1 3
2 2 51.9 8 3 3 51.9 10 31.65 2 33.5 8 3 3 0 1
1 1 29.3 5 1 1 29.3 6 13.11 2 27.7 9 1 1 1 2
1 1 18.3 3 2 3 18.3 4 18.2 2 30.7 3.8 3 3 1 3
2 1 24.8 4 4 2 24.8 5 22.64 2 37.1 8 2 2 0 1
1 1 33.7 9 4 1 33.7 7 19.76 1 31.7 8.6 1 1 1 2
2 3 40.4 6 2 2 40.4 8 20.86 1 39.8 8 2 2 1 3
2 2 51.2 9 2 4 51.2 10 28.8 2 15.1 8 5 4 0 1
2 3 54.2 12 3 4 54.2 11 29.98 2 15.5 8 4 4 1 2
1 1 13.2 8 1 3 13.2 3 13.93 1 28.8 8.1 3 3 1 3
2 3 39.3 10 4 4 . 8 24.97 2 48.8 8 4 4 0 1
1 1 30.1 3 3 2 30.1 6 21.06 1 24.2 7.7 2 2 1 2
1 2 59.7 6 1 3 59.7 12 25.92 1 30.9 4.9 3 3 1 3
1 1 29.2 5 3 4 29.2 6 17.23 2 26.2 9.6 5 4 0 1
2 1 42 5 3 1 42 8 22.9 2 46.8 8 1 1 1 2
1 3 55 7 3 3 55 11 25.79 1 27.8 8 3 3 1 3
2 2 25.6 4 2 4 25.6 5 20.16 1 26.3 8 4 4 0 1
1 2 39.7 6 1 4 39.7 . 22.66 2 31.4 3 5 4 1 2
2 3 57.4 11 2 4 57.4 11 30.74 2 26.7 8 4 4 1 3
2 1 30.9 7 4 1 30.9 6 17.7 1 62.7 8 1 1 0 1
1 2 26.4 9 3 3 26.4 5 18.46 1 28.4 5 3 3 1 2
1 2 55.8 5 4 1 55.8 11 23.61 2 29.3 2.9 1 1 1 3
2 2 38.3 7 4 2 38.3 . 24.24 2 36.3 8 2 2 0 1
2 2 44.2 12 1 4 44.2 9 25.32 2 31.9 8 5 4 1 2
2 2 33.9 3 2 2 . . 22.31 2 30.4 8 2 2 1 3
1 1 45.7 11 1 3 45.7 . 23.08 1 29.9 3.6 3 3 0 1
2 3 59.4 7 3 3 59.4 12 29.38 2 34.2 8 3 3 1 2
2 2 53.2 8 2 3 53.2 11 28.96 2 41.6 8 3 3 1 3
END DATA.
";

pub const DATA_3: &str = "DATA LIST FREE /v1 v2 v3 v4 v5 v6.
BEGIN DATA
-0.63 -0.73 -0.85 1.01 0.49 0.83
0.74 0.52 1.25 -0.26 -0.31 1.58
0.28 0.83 1.07 -0.2 -0.11 0.47
0.37 0.95 -0.45 0.22 -0.12 -1.11
-0.6 0.64 0.09 -0.65 -0.84 0.14
0.89 -0.38 1.84 0.23 -0.27 -0.45
-1.27 -1.11 -0.89 1.1 0.32 1.03
-0.56 -0.96 0.45 0.52 0.86 -0.31
-0.21 0.15 -0.38 0.2 0.35 -0.79
0.34 0.34 1.41 -1.8 -1.52 -0.96
-2.62 -1.22 -1.43 -0.32 0.42 -0.06
0.24 0.84 0.89 0.54 1.56 0.93
-0.25 0.56 0.47 0.46 0.75 0.2
-0.59 -0.28 0.37 -2.06 -2.13 -2.95
-0.17 -0.09 -1.05 -1.83 -0.98 -0.07
-0.2 0.2 0.78 0.66 0.53 0.25
0.68 0.39 -0.32 0.41 -1.1 -0.19
0.94 1.14 1.56 1.39 0.95 0.09
-1.24 0.68 0.16 2.73 2.16 2.09
0 1.09 -1.1 -0.42 -0.15 0.43
-0.31 0.09 -0.05 -0.35 0.81 -0.37
1.84 1.35 -0.13 -0.92 -1.31 -0.66
0.09 1.44 1 1.04 -0.42 1.25
-0.79 -0.91 0.01 0.41 -0.57 -2.24
-1.13 -0.28 -0.17 -1.32 -1.74 0.5
0.98 -0.14 1.17 -0.37 -0.22 0.46
0.21 0.69 -0.87 -0.28 0.17 -0.21
-1.03 -0.98 -0.28 1.52 0.65 2.35
1.59 1.15 -0.7 -0.08 -0.11 -0.68
0.91 0.32 0.63 -0.13 -0.5 1.73
-1.55 -1.83 -0.24 0.76 1.49 0.84
-0.8 -1.39 -0.21 -0.07 0.86 2.26
0.09 1.2 -1.49 -0.72 -0.68 -1.16
-0.87 0.11 -0.75 0.11 -1.45 -1.34
0.53 1.41 -0.89 0.41 -0.16 -0.61
-0.48 0.08 -0.23 -0.53 0.05 0.13
-0.6 -0.2 0.22 -0.05 -1.24 -0.11
0.26 0.42 -0.74 0.81 0.4 0.39
-0.12 -0.3 -0.1 -0.29 0.46 -0.29
1.03 0.81 0.86 1 1.47 -0.01
-0.53 -0.55 -0.94 0.77 0.71 0.07
-0.58 -1.13 -0.73 0.82 1.51 0.73
-0.34 -2.23 -1.55 -0.48 -0.39 -0.86
-0.55 0.08 0.38 0.47 1.33 1.48
0.27 1.64 0.31 -0.12 -2.14 -1.03
0.76 0.73 -0.68 -0.01 0.02 -0.75
-0.41 -0.96 1.04 1.17 0.52 -1.38
1.17 0.93 0.61 0.75 0.93 0.31
0.81 0.72 2.03 0.32 0.05 0.99
0.59 1.17 0.39 0.91 1.12 0.6
-1.58 -0.67 -1.53 -0.55 -2.07 -0.44
0.35 0.73 0.71 0.13 -0.13 -0.72
2.15 1.65 1.48 -1.52 -0.43 0.8
1.24 0.71 -0.52 0.41 -0.03 -0.26
-2.16 -0.45 -2.82 -1.1 -1.11 0.76
-0.97 -0.45 -0.03 -0.36 -0.24 0.13
-0.2 0.79 1.14 1.21 1.32 0.98
-0.3 0 -0.65 0.37 0.96 0.54
0.75 1.47 1.07 1.24 1.78 -0.29
-1.6 -0.43 -1.08 -1.63 -1.84 0.59
1.1 -0.2 0.63 -0.41 -0.75 -0.26
-0.52 1.25 -0.91 -1.29 -1.1 -1.88
-0.17 -0.24 1.65 -0.11 -0.78 -0.2
0.06 0.74 0.86 0.36 1.32 -0.73
-0.37 -0.07 -0.19 -0.07 -0.49 0.9
-0.28 -0.47 -0.35 -1.39 -0.91 -0.67
-1.09 -0.19 -0.34 -0.21 1.21 -0.03
-0.88 0.33 -0.46 -1.15 -1.18 -1.39
0.05 -0.14 0.7 -0.61 -0.07 -0.04
0.95 1.13 0.48 1.81 1.14 0.29
-1.95 -0.59 -1.31 0.76 1.83 0.39
0.55 -0.13 -0.96 -0.06 -0.6 -0.89
0.81 0.13 1.46 0.86 0.66 0.08
-0.16 0 -0.02 1.15 0.84 0.01
0.47 -0.64 -0.42 0.23 1.9 1.03
1.02 1.97 2.14 1.65 1.36 2.82
-0.29 -0.32 0.23 0.33 -0.31 0.5
-0.37 1.16 -0.35 -1.2 -1.64 -0.44
-2.02 -1.73 -1.52 -0.61 -1.04 0.44
1.31 1.48 1.83 0.35 1.69 0.8
END DATA.
";

pub const DATA_4: &str = "DATA LIST FREE /g x1 x2 z1 y y2 dose n d w.
BEGIN DATA
1 4.62 11.53 -0.23 2.42 4.29 0.93 20 2 1.72
2 4.68 11.67 1.2 2.62 4.13 4.61 20 14 1.64
3 6.0 12.84 1.44 4.81 5.49 7.07 20 18 0.68
1 3.05 14.78 0.62 1.02 5.63 3.43 20 9 1.13
2 3.68 12.84 1.47 1.65 3.23 5.57 20 18 1.81
3 4.8 8.72 -0.37 4.71 4.87 3.23 20 8 1.54
1 4.9 12.86 0.86 4.05 3.92 2.97 20 6 1.05
2 4.47 10.4 0.71 3.68 5.15 5.18 20 10 0.76
3 5.6 11.23 1.5 3.59 5.98 7.85 20 19 1.87
1 7.23 7.98 0.88 4.01 4.73 3.65 20 7 0.92
2 5.25 6.46 -1.56 4.62 5.04 5.09 20 15 1.5
3 4.15 11.35 -2.08 4.31 5.45 5.45 20 15 1.0
1 3.72 7.48 2.67 4.37 4.59 1.29 20 3 1.7
2 1.11 15.11 0.99 1.18 4.59 3.9 20 15 0.52
3 4.8 6.22 0.42 6.53 3.88 6.64 20 19 1.76
1 4.72 13.07 -1.08 2.21 6.3 2.7 20 5 1.1
2 5.31 10.17 -0.24 4.88 3.83 6.13 20 17 1.74
3 4.06 4.52 -1.07 4.76 1.33 2.22 20 6 0.9
1 4.87 7.98 -0.17 1.28 3.65 4.09 20 11 0.68
2 5.06 11.57 -0.41 5.9 4.72 0.63 20 0 0.54
3 6.74 10.08 -0.81 6.13 5.77 2.87 20 4 1.9
1 6.07 10.01 0.79 3.71 5.59 3.3 20 6 1.61
2 6.15 9.65 -0.47 4.32 4.27 1.75 20 2 1.29
3 4.47 8.05 0.63 5.41 3.95 7.76 20 20 1.89
1 6.35 4.75 0.74 6.02 5.17 4.42 20 10 1.37
2 5.55 8.37 0.46 4.81 4.56 2.76 20 4 1.13
3 4.59 8.18 0.48 3.15 3.05 7.77 20 19 1.09
1 4.97 14.99 -1.24 1.6 2.64 7.49 20 19 1.15
2 6.62 11.03 -1.56 6.6 6.05 7.23 20 19 1.63
3 6.34 13.68 -0.71 4.68 5.63 2.25 20 1 1.63
1 5.01 11.1 1.24 3.45 4.04 7.13 20 19 0.8
2 8.74 10.04 0.75 8.17 8.28 4.84 20 12 1.06
3 6.09 7.56 -0.11 7.84 4.8 4.97 20 19 1.33
1 4.76 9.16 -0.34 4.36 6.13 3.57 20 8 0.74
2 6.89 10.35 -1.39 3.71 6.9 3.28 20 6 0.74
3 6.11 10.47 -0.69 3.65 6.04 6.72 20 20 1.37
1 3.04 11.98 -1.01 1.69 5.89 4.17 20 15 1.07
2 5.3 11.55 -0.16 5.85 2.55 5.99 20 14 0.89
3 3.69 9.9 0.62 3.63 4.87 5.6 20 15 1.65
1 7.99 8.25 0.22 6.4 5.93 6.65 20 19 1.04
2 5.32 13.92 -0.57 2.72 4.84 1.51 20 3 1.3
3 3.8 8.16 0.41 5.71 3.96 0.59 20 1 1.18
1 5.11 11.4 0.03 3.45 4.58 5.71 20 15 0.99
2 7.14 10.45 2.18 4.53 4.74 5.49 20 15 0.56
3 4.25 6.02 -0.53 3.55 4.35 3.23 20 8 0.81
1 5.8 8.67 0.95 5.3 5.33 2.62 20 5 0.8
2 5.32 1.74 1.16 6.77 1.43 1.88 20 2 0.63
3 5.14 10.52 -0.15 4.67 5.23 7.26 20 20 1.19
END DATA.
";

pub const DATA_5: &str = "\
DATA LIST FREE /g h x z y b o s w.
BEGIN DATA
1 1 8.65 4.74 14.77 0 1 1 1
2 1 7.68 3.68 14.04 1 2 2 2
3 1 6.36 1.54 11.42 0 3 3 3
1 2 5.65 0.79 9.31 1 4 4 1
2 2 4.45 1.97 9.12 0 1 1 2
3 2 8.6 2.72 10.92 1 2 2 3
1 1 4.56 1.34 9.62 0 3 3 1
2 1 4.72 1.59 10.34 1 4 4 2
3 1 4.04 4.46 8.35 0 1 1 3
1 2 2.89 0.12 6.96 1 2 2 1
2 2 3.6 0.68 3.47 0 3 3 2
3 2 6.4 0.91 12.73 1 4 4 3
1 1 8.15 3.98 13.26 0 1 1 1
2 1 7.1 3.95 9.87 1 2 2 2
3 1 3.83 4.9 10.86 0 3 3 3
1 2 7.03 3.58 12.03 1 4 4 1
2 2 4.69 2.65 6.82 0 1 1 2
3 2 5.01 4.16 11.63 1 2 2 3
1 1 3.83 4.41 9.74 0 3 3 1
2 1 5.54 4.6 10.27 1 4 4 2
3 1 6.79 2.43 13.78 0 1 1 3
1 2 6.6 0.83 13.03 1 2 2 1
2 2 8.26 1.34 15.61 0 3 3 2
3 2 8.66 3.53 15.11 1 4 4 3
1 1 5.03 2.59 8.68 0 1 1 1
2 1 3.49 1.04 7.16 1 2 2 2
3 1 5.1 4.67 11.1 0 3 3 3
1 2 7.56 3.63 12.46 1 4 4 1
2 2 8.26 0.96 14.49 0 1 1 2
3 2 6.22 1.37 12.34 1 2 2 3
END DATA.
VALUE LABELS g 1 'a' 2 'b' 3 'c'.
";

pub const DATA_6: &str = "DATA LIST FREE /y a b x w (5F8.2).
BEGIN DATA.
28.7 2 2 20.2 2
12.28 1 1 28.5 2
31.59 1 2 39.4 3
24.43 1 2 28.8 3
. 1 2 25.3 1
32.47 3 2 31.1 2
26.19 3 2 25.2 2
27.23 3 1 20.1 2
22.8 3 1 27.3 1
28.84 3 1 28.4 1
16.92 3 1 . 2
27.21 2 2 24.3 2
25.19 2 1 26 1
24.22 3 1 31.9 3
32.2 1 2 41.5 3
26.36 3 1 27.1 1
26.08 3 2 26.1 2
21.52 1 2 34.1 3
19.6 1 1 28.4 2
26.04 3 2 18.9 2
25.36 2 1 31 1
30.45 1 2 44.6 3
23.52 1 1 39.5 1
23.23 1 1 30.3 1
22.27 3 1 24.2 1
16.28 1 2 27.7 2
21.87 2 1 27.3 3
25.77 2 1 37.1 2
34.49 3 2 27.3 2
30.28 2 2 30.9 1
31.27 3 1 37.6 1
24.34 1 1 37.8 3
25.88 2 2 36 1
35.22 3 2 39.7 1
20.01 1 1 23.3 1
31.23 3 1 40.7 2
28.44 1 1 43.3 1
16.84 3 1 18.6 3
25.02 2 2 29.8 3
. 1 2 19.7 1
24.36 3 1 24.6 1
29.15 3 1 34.4 2
19.79 1 1 32.3 2
21.8 1 1 30.8 3
24.6 2 1 28.3 1
25.35 3 2 25.3 1
22.14 3 2 21.6 2
27.06 1 1 33.1 1
24.41 2 2 25.9 1
22.97 1 2 30.5 2
28.93 2 2 32.7 3
21.58 3 1 31 1
20.31 2 1 23.2 1
25.44 1 1 35.1 1
30.57 1 2 36.3 2
34.93 3 2 39 1
25.29 1 1 31 2
28.85 2 1 36.7 1
21.74 2 2 28 1
15.27 1 1 28.2 2
19.38 2 1 28.2 1
18.95 1 1 18.4 2
29 2 1 43.5 1
23.5 3 1 23.8 1
29.41 2 2 26.8 2
19.47 2 1 17.6 1
END DATA.
";

pub const DATA_7: &str = "DATA LIST FREE /g x1 x2 x3 x4.
BEGIN DATA
1 3.63 10.95 0.98 7.84
1 5.3 11.14 2.65 7.95
1 4.52 10.47 3.7 9.47
1 4.8 9.9 1.58 6.79
1 5.07 10.55 3.01 9.14
1 4.6 11.42 2.11 8.33
1 5.04 10.91 2.32 6.62
1 6.07 11.77 2.83 7.59
1 7.24 9.83 1.2 5.03
1 5.28 11.55 3.67 6.17
1 5.23 9.75 2.66 7.42
1 4.82 8.88 2.09 7.52
1 5.51 10.35 1.91 5.83
1 5.8 11.36 3.13 6.1
1 5.07 10.71 3.92 6.95
1 5.45 10.9 4.01 6.93
1 4.82 10.25 3.56 7.95
1 4.47 9.67 1.02 9.14
2 4.5 10.58 5.02 9.43
2 5.18 9.69 4.22 9.38
2 6.11 10.49 3.08 7.68
2 5.28 10.73 2.6 6.82
2 6.93 10.84 2.67 8.47
2 6.03 9.15 2.94 6.47
2 7.11 11.36 3.53 6.53
2 7.06 11.57 2.01 8.31
2 4.88 9.84 3.12 7.4
2 5.38 10.63 0.72 7.68
2 6.02 9.04 2.92 7.89
2 7.15 9.91 2.82 8.68
2 7.36 9.64 3.96 7.15
2 6.45 10.83 2.07 5.79
2 6.69 11.23 3.69 10.42
2 7.81 11.68 2.7 6.18
2 6.78 11.49 4.07 5.84
2 4.73 10.6 4.7 6.37
2 3.57 12.26 2.92 6.73
2 7.41 10.76 3.48 4.97
2 8.52 10.32 3.14 5.92
2 7.26 10.93 3.91 7.5
3 4.56 8.31 4.06 7.53
3 6.44 9.58 4.91 7.54
3 7.13 8.65 3.92 6.19
3 5.02 8.94 3.55 8.76
3 5.83 10.92 3.6 7.95
3 4.39 7.49 5.28 5.24
3 5.87 9.28 4.5 8.57
3 5.75 9.59 3.04 8.08
3 7.33 11.88 7.16 7.42
3 6.96 8.95 4.2 6.61
3 4.97 10.7 5.69 10.32
3 4.67 9.32 4.45 7.75
3 5.29 8.79 6.06 9.07
3 5.81 7.33 5.22 7.16
3 4.91 9.55 2.96 7.15
3 6.49 9.85 3.23 6.09
3 5.7 10.22 3.35 8.08
3 5.68 8.22 2.41 8.04
3 7 8.83 4.61 9.01
3 5.14 10.73 3.09 6.99
END DATA.
";

pub const DATA_8: &str = "DATA LIST FREE /g big big2 tiny off small yb (7F20.12).
BEGIN DATA.
1 1000000005.000000000000 1000000002.250000000000 0.000000006000 1000000.000000000000 0.000004250000 0.000000000000
2 1000000000.750000000000 1000000001.000000000000 0.000000001750 1000000.500000000000 0.000003000000 0.000000000000
3 1000000001.500000000000 1000000005.750000000000 0.000000002500 1000001.000000000000 0.000007750000 0.000000000000
1 1000000008.000000000000 1000000003.250000000000 0.000000009000 1000001.500000000000 0.000005250000 1.000000000000
2 1000000006.750000000000 1000000006.500000000000 0.000000007750 1000002.000000000000 0.000008500000 1.000000000000
3 1000000001.250000000000 1000000008.750000000000 0.000000002250 1000000.000000000000 0.000010750000 1.000000000000
1 1000000009.000000000000 1000000001.750000000000 0.000000010000 1000000.500000000000 0.000003750000 1.000000000000
2 1000000010.000000000000 1000000010.000000000000 0.000000011000 1000001.000000000000 0.000012000000 1.000000000000
3 1000000000.750000000000 1000000009.000000000000 0.000000001750 1000001.500000000000 0.000011000000 1.000000000000
1 1000000000.750000000000 1000000003.500000000000 0.000000001750 1000002.000000000000 0.000005500000 0.000000000000
2 1000000002.000000000000 1000000004.500000000000 0.000000003000 1000000.000000000000 0.000006500000 0.000000000000
3 1000000008.500000000000 1000000001.750000000000 0.000000009500 1000000.500000000000 0.000003750000 1.000000000000
1 1000000008.750000000000 1000000002.750000000000 0.000000009750 1000001.000000000000 0.000004750000 1.000000000000
2 1000000009.000000000000 1000000010.000000000000 0.000000010000 1000001.500000000000 0.000012000000 1.000000000000
3 1000000001.500000000000 1000000008.750000000000 0.000000002500 1000002.000000000000 0.000010750000 1.000000000000
1 1000000009.000000000000 1000000000.750000000000 0.000000010000 1000000.000000000000 0.000002750000 1.000000000000
2 1000000007.750000000000 1000000008.500000000000 0.000000008750 1000000.500000000000 0.000010500000 1.000000000000
3 1000000005.000000000000 1000000007.250000000000 0.000000006000 1000001.000000000000 0.000009250000 1.000000000000
1 1000000007.250000000000 1000000005.750000000000 0.000000008250 1000001.500000000000 0.000007750000 1.000000000000
2 1000000002.750000000000 1000000003.750000000000 0.000000003750 1000002.000000000000 0.000005750000 0.000000000000
3 1000000004.750000000000 1000000008.250000000000 0.000000005750 1000000.000000000000 0.000010250000 1.000000000000
1 1000000005.250000000000 1000000007.000000000000 0.000000006250 1000000.500000000000 0.000009000000 1.000000000000
2 1000000001.000000000000 1000000001.750000000000 0.000000002000 1000001.000000000000 0.000003750000 0.000000000000
3 1000000002.500000000000 1000000005.250000000000 0.000000003500 1000001.500000000000 0.000007250000 0.000000000000
END DATA.
";

pub const DATA_9: &str = "DATA LIST FREE /g y1 y2 y3 y4 y5 y6.
BEGIN DATA.
1 8.56 12.42 12.99 12.2 14.09 12.51
1 10.38 9.13 12.95 15.24 16.79 19.01
1 9.72 12.02 11.28 11.62 11.45 16.53
1 12.21 17.36 13.74 17.62 19.24 18.45
1 14.18 14.89 15.38 19.33 16.92 16.9
1 9.28 13.26 10.38 10.77 16.56 17.61
1 13.04 15.94 14.27 16.99 17.71 18.66
1 12.47 14.44 12.54 13.3 18.74 16.51
1 8.2 9.29 7.66 12.14 15.04 17.3
1 9.35 10.12 11.21 10.96 14.2 12.12
2 9.29 10.1 12.05 14.91 15.05 15.53
2 7.77 9.65 9.03 11.47 12.14 14.56
2 13.89 11.62 12.24 17.43 17.19 19.11
2 11.52 13.36 14.3 14.22 19 17.53
2 11.32 13.35 12.42 13.87 15.06 20.33
2 9.77 8.9 9.84 13.17 12.86 19.15
2 12.1 15.82 15.51 15.81 17.3 23.82
2 9.87 8.16 10.73 14.61 12.78 12.94
2 9.21 8.32 9.81 12.61 14.01 13.8
2 9.05 9.26 9.28 14.26 13.78 13.19
2 8.22 8.56 8.46 12.99 13.59 12.79
2 12.95 12.99 13.17 14.71 16.76 15.68
2 10.86 9.28 12.23 11.84 15.92 18.11
2 8.27 11.71 10.57 13.02 12.16 13.81
END DATA.
";

/// Three judges' distances among seven items, each judge stretching the two axes of one
/// layout differently, with noise.
pub const JUDGES: &str = "DATA LIST FREE /a1 TO a7.
BEGIN DATA.
0 6.92 12.24 3.57 2.46 7.61 5.11
6.92 0 6.47 6.38 8.96 4.19 3.82
12.24 6.47 0 10.21 11.19 3.72 7.02
3.57 6.38 10.21 0 3.14 6.9 4.69
2.46 8.96 11.19 3.14 0 9.43 6.03
7.61 4.19 3.72 6.9 9.43 0 2.81
5.11 3.82 7.02 4.69 6.03 2.81 0
0 4.1 10.87 7.72 4.45 7.66 4.04
4.1 0 11.67 9.22 7.39 8.68 5.62
10.87 11.67 0 4.88 9.05 3.45 6.6
7.72 9.22 4.88 0 2.98 3.33 4.68
4.45 7.39 9.05 2.98 0 4.8 3.43
7.66 8.68 3.45 3.33 4.8 0 3.51
4.04 5.62 6.6 4.68 3.43 3.51 0
0 5.83 9.05 5.15 3.56 6.41 4.46
5.83 0 8.8 8.89 7.29 6.54 4.04
9.05 8.8 0 5.77 8.56 3.58 5.93
5.15 8.89 5.77 0 3.09 4.06 3.8
3.56 7.29 8.56 3.09 0 6.35 4.59
6.41 6.54 3.58 4.06 6.35 0 2.88
4.46 4.04 5.93 3.8 4.59 2.88 0
END DATA.
";
