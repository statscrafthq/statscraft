//! PRINT, PRINT EJECT, PRINT SPACE, WRITE and XSAVE: transformations that give something for
//! every case the data pass reads.
//!
//! Rules, from the descriptions of these commands:
//! - They run case by case when the data are next read, in the order of the cases; their output
//!   comes before that of the procedure that reads the data.
//! - A slash starts a line. Variables without a format show in their print format (PRINT) or
//!   write format (WRITE); PRINT puts a blank after each. A format list or columns after a list
//!   of variables apply to all of them (an asterisk or a text ends the list), with no blank
//!   after. Columns are shared equally by the variables; a format list needs one format per
//!   variable; Tn goes to column n and nX skips n columns. A text goes where it stands, or from
//!   the column after it.
//! - User-missing values show as valid values. System-missing is a period on PRINT and blanks on
//!   WRITE.
//! - PRINT EJECT starts a new page; PRINT SPACE gives blank lines, as many as its expression.
//! - WRITE has no carriage control. ENCODING applies only with OUTFILE; a UTF encoding gets a
//!   byte order mark unless BOM=NO.
//! - XSAVE writes the cases as they reach it, scratch variables left out; KEEP, DROP and RENAME
//!   shape the file as on SAVE, and MAP lists its variables.
//!
//! Choices where the manual is silent:
//! - A system-missing value on PRINT shows its period where the decimal point would be (the
//!   last column when there are no decimals), as PSPP does.
//! - PRINT to a file starts every line with the carriage control: a blank, or 1 for the first
//!   line after PRINT EJECT, as PSPP does. On the screen a new page is a new table.
//! - Each data pass writes its files anew. PRINT and WRITE can share a file in case order.
//! - PRINT SPACE with a negative or missing number of lines prints one line, with a warning,
//!   as PSPP does; a fraction is cut off.
//! - Without ENCODING the file is UTF-8 without a byte order mark. RECORDS that does not match
//!   the lines gives a warning. A line has no length limit.
//! - The pass at the end of a run (see `Engine::finish`) also runs them.

mod xsave_path;

use crate::expr::Column;
use crate::{Cell, Engine, Error, Table};
use statscraft_data::{Dataset, Values};
use statscraft_syntax::{
    Command, Expr, FormatItem, Placement, Print, PrintItem, PrintKind, PrintSpace, VarItem, Xsave,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// What one of these commands gave for a case, collected in order during the pass.
#[derive(Clone)]
pub(crate) enum CaseOutput {
    Lines {
        /// As written; None: the output.
        file: Option<String>,
        encoding: Option<String>,
        bom: Option<bool>,
        /// PRINT: a carriage control character starts each line in a file.
        carriage: bool,
        /// PRINT EJECT: a new page starts with these lines.
        eject: bool,
        lines: Vec<String>,
    },
    /// One case for XSAVE or the dictionary from the pass on no cases.
    Case {
        xsave: Box<Xsave>,
        data: Dataset,
        /// XSAVE outside a branch can write a dictionary without cases.
        allow_empty: bool,
    },
}

/// One thing placed on a line: a variable in a format, or a text.
enum Piece {
    Value { name: String, format: String },
    Text(String),
}

struct Layout {
    /// Per line: (1-based column, piece).
    lines: Vec<Vec<(usize, Piece)>>,
}

struct Printed<'a> {
    width: Option<usize>,
    print: &'a str,
    write: &'a str,
}

fn printed<'a>(data: &'a Dataset, name: &str) -> Result<Printed<'a>, Error> {
    if name.starts_with('$') {
        let format = match name {
            "$CASENUM" => "F8.0",
            "$JDATE" => "F6.0",
            "$TIME" => "F20.0",
            "$LENGTH" => "F11.0",
            "$WIDTH" => "F3.0",
            "$SYSMIS" => "F8.2",
            "$DATE" => "A9",
            "$DATE11" => "A11",
            _ => return Err(Error(format!("unknown system variable {name}"))),
        };
        return Ok(Printed {
            width: format
                .strip_prefix('A')
                .and_then(|width| width.parse().ok()),
            print: format,
            write: format,
        });
    }
    let variable = data.variable(name)?;
    Ok(Printed {
        width: variable.string_width(),
        print: variable.format(),
        write: variable.write_format(),
    })
}

/// (type, width, decimals) of a format text such as "F8.2".
fn split_format(format: &str) -> (String, usize, usize) {
    let format = format.split_once(' ').map_or(format, |(f, _)| f);
    let letters = format
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(format.len());
    let (kind, size) = format.split_at(letters);
    let (width, decimals) = size.split_once('.').unwrap_or((size, "0"));
    (
        kind.to_ascii_uppercase(),
        width.parse().unwrap_or(8),
        decimals.parse().unwrap_or(0),
    )
}

fn is_string_format(kind: &str) -> bool {
    kind == "A" || kind == "AHEX"
}

/// Writes `text` into `line` from the 1-based `column`, over what is there.
fn put(line: &mut Vec<char>, column: usize, text: &str) {
    let start = column.saturating_sub(1);
    for (i, c) in text.chars().enumerate() {
        if start + i < line.len() {
            line[start + i] = c;
        } else {
            line.resize(start + i, ' ');
            line.push(c);
        }
    }
}

/// A string in an AHEX format `width` wide: two hex digits a byte, blanks (20) filling out
/// the width.
pub(crate) fn ahex(value: &str, width: usize) -> String {
    let hex: String = value.bytes().map(|b| format!("{b:02X}")).collect();
    let filler = "20".repeat(width.div_ceil(2));
    pad(&(hex + &filler), width)
}

fn pad(text: &str, width: usize) -> String {
    let mut out: String = text.chars().take(width).collect();
    let n = out.chars().count();
    out.extend(std::iter::repeat_n(' ', width - n));
    out
}

fn encoding_key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_uppercase()
}

fn text_encoding(encoding: Option<&str>) -> Result<&'static encoding_rs::Encoding, Error> {
    let name = encoding.unwrap_or("UTF-8");
    match encoding_key(name).as_str() {
        "UTF8" | "LOCALE" => Ok(encoding_rs::UTF_8),
        "UTF16" | "UTF16LE" => Ok(encoding_rs::UTF_16LE),
        "UTF16BE" => Ok(encoding_rs::UTF_16BE),
        _ => statscraft_syntax::encoding_for(name)
            .ok_or_else(|| Error(format!("unknown encoding {name}"))),
    }
}

/// The bytes of `text` in an encoding named on ENCODING.
fn encode(text: &str, encoding: Option<&str>, bom: bool) -> Result<Vec<u8>, Error> {
    let codec = text_encoding(encoding)?;
    let utf16 = |big: bool| {
        let mut bytes = Vec::new();
        let units = (bom.then_some(0xFEFF))
            .into_iter()
            .chain(text.encode_utf16());
        for unit in units {
            bytes.extend(if big {
                unit.to_be_bytes()
            } else {
                unit.to_le_bytes()
            });
        }
        bytes
    };
    Ok(match codec.name() {
        "UTF-8" => {
            let mut bytes = if bom {
                vec![0xEF, 0xBB, 0xBF]
            } else {
                Vec::new()
            };
            bytes.extend(text.as_bytes());
            bytes
        }
        "UTF-16LE" => utf16(false),
        "UTF-16BE" => utf16(true),
        _ => {
            let (bytes, _, unmappable) = codec.encode(text);
            if unmappable {
                let name = codec.name();
                return Err(Error(format!(
                    "the text holds characters that {name} cannot write"
                )));
            }
            bytes.into_owned()
        }
    })
}

impl Engine {
    /// PRINT, PRINT EJECT, WRITE, PRINT SPACE and XSAVE on the one case of a case-by-case pass,
    /// or on no case to check them and give their tables.
    pub(crate) fn case_output(&mut self, command: &Command) -> Result<Vec<Table>, Error> {
        let data = self.active()?;
        let cases = data.case_count();
        if cases > 1 {
            return Err(Error("PRINT, WRITE and XSAVE run case by case only".into()));
        }
        // a case outside the open DO IF branch or loop gives nothing
        let open = cases == 1 && self.active_cases().is_none_or(|active| active[0]);
        match command {
            Command::Print(print) => {
                let layout = self.layout(print)?;
                let mut tables = Vec::new();
                if cases == 0 {
                    let lines = print.lines.len() as u32;
                    if print.records.is_some_and(|records| records != lines) {
                        self.warn(format!(
                            "RECORDS={} does not match the {lines} lines given; RECORDS is ignored",
                            print.records.unwrap_or(0)
                        ));
                    }
                    if print.table {
                        tables.push(self.layout_table(print, &layout));
                    }
                }
                if open {
                    let lines = self.render(print.kind == PrintKind::Write, &layout)?;
                    self.case_outputs.push(CaseOutput::Lines {
                        file: print.outfile.clone(),
                        encoding: print.encoding.clone(),
                        bom: print.bom,
                        carriage: print.kind != PrintKind::Write,
                        eject: print.kind == PrintKind::PrintEject,
                        lines,
                    });
                }
                Ok(tables)
            }
            Command::PrintSpace(space) => {
                self.print_space(space, open)?;
                Ok(Vec::new())
            }
            Command::Xsave(xsave) => self.xsave(xsave, cases == 0 || open),
            _ => unreachable!("only case output comes here"),
        }
    }

    fn print_space(&mut self, space: &PrintSpace, open: bool) -> Result<(), Error> {
        let count = match &space.lines {
            None => 1,
            Some(expr) => match self.evaluator(None)?.eval(expr)? {
                crate::expr::Column::Number(values) => match values.first().copied().flatten() {
                    Some(n) if n >= 0.0 => n.min(1e6) as usize,
                    // a case outside the open branch, or the pass on no case, prints nothing
                    _ if !open => 0,
                    n => {
                        let shown = n.map_or("system-missing".to_string(), |n| n.to_string());
                        self.warn(format!(
                            "the expression on PRINT SPACE gave {shown}; one line is printed"
                        ));
                        1
                    }
                },
                crate::expr::Column::String(_) => {
                    return Err(Error(
                        "PRINT SPACE needs a number of lines, not a string".into(),
                    ));
                }
            },
        };
        if open {
            self.case_outputs.push(CaseOutput::Lines {
                file: space.outfile.clone(),
                encoding: space.encoding.clone(),
                bom: space.bom,
                carriage: true,
                eject: false,
                lines: vec![String::new(); count],
            });
        }
        Ok(())
    }

    fn xsave(&mut self, xsave: &Xsave, open: bool) -> Result<Vec<Table>, Error> {
        let mut data = self.active()?.clone();
        let scratch: Vec<String> = data
            .variable_names()
            .filter(|n| crate::rows::is_scratch(n))
            .map(str::to_string)
            .collect();
        if scratch.len() == data.variable_count() {
            return Err(Error("XSAVE has no variables to save".into()));
        }
        let names: Vec<&str> = scratch.iter().map(String::as_str).collect();
        data.delete_variables(&names)?;
        let mut tables = Vec::new();
        if data.case_count() == 0 && xsave.map {
            // the labels carry the names in the active dataset through KEEP, DROP and RENAME
            let mut named = data.clone();
            let all: Vec<String> = named.variable_names().map(str::to_string).collect();
            for name in &all {
                named.set_variable_label(name, Some(name))?;
            }
            let named = self.file_options(named, &xsave.options, false)?;
            let rows = named
                .variables()
                .map(|v| {
                    vec![
                        Cell::Text(v.name().into()),
                        Cell::Text(v.label().unwrap_or_default().into()),
                    ]
                })
                .collect();
            tables.push(Table {
                title: "Variables in the file".into(),
                columns: vec!["Name in the file".into(), "Variable".into()],
                rows,
                ..Table::default()
            });
        }
        let data = self.file_options(data, &xsave.options, false)?;
        if open {
            self.case_outputs.push(CaseOutput::Case {
                xsave: Box::new(xsave.clone()),
                data,
                allow_empty: self.blocks.is_empty(),
            });
        }
        Ok(tables)
    }

    /// Where every variable and text of the command goes.
    fn layout(&self, print: &Print) -> Result<Layout, Error> {
        let data = self.active()?;
        let write = print.kind == PrintKind::Write;
        let mut lines = Vec::new();
        for items in &print.lines {
            let mut cursor = 1;
            let mut placed = Vec::new();
            for item in items {
                match item {
                    PrintItem::Text { text, columns } => {
                        let text = match columns {
                            Some((first, last)) => {
                                cursor = *first as usize;
                                match last {
                                    Some(last) if *last >= *first => {
                                        pad(text, (last - first + 1) as usize)
                                    }
                                    _ => text.clone(),
                                }
                            }
                            None => text.clone(),
                        };
                        let width = text.chars().count();
                        placed.push((cursor, Piece::Text(text)));
                        cursor += width;
                    }
                    PrintItem::Variables(vars, placement) => {
                        let mut names = Vec::new();
                        for item in vars {
                            match item {
                                VarItem::Name(name) if name.starts_with('$') => {
                                    names.push(name.to_ascii_uppercase())
                                }
                                _ => names.extend(self.expand(std::slice::from_ref(item))?),
                            }
                        }
                        let fits = |name: &str, kind: &str, width: usize| -> Result<(), Error> {
                            let variable = printed(data, name)?;
                            let string = variable.width.is_some();
                            // WRITE writes a string in its full width
                            let full = match kind {
                                "AHEX" => variable.width.map(|w| w * 2),
                                _ => variable.width,
                            };
                            if write && string && full.is_some_and(|full| full != width) {
                                return Err(Error(format!(
                                    "{name} is {} bytes wide; WRITE needs {kind}{} for it",
                                    variable.width.unwrap_or(0),
                                    full.unwrap_or(0)
                                )));
                            }
                            match (string, is_string_format(kind)) {
                                (true, false) => Err(Error(format!(
                                    "{name} is a string variable; give it an A format"
                                ))),
                                (false, true) => Err(Error(format!(
                                    "{name} is numeric and cannot take format {kind}"
                                ))),
                                _ => Ok(()),
                            }
                        };
                        match placement {
                            None => {
                                for name in names {
                                    let v = printed(data, &name)?;
                                    let format = if write { v.write } else { v.print };
                                    let width = split_format(format).1;
                                    let format = format.to_string();
                                    placed.push((cursor, Piece::Value { name, format }));
                                    cursor += width;
                                    if !write {
                                        placed.push((cursor, Piece::Text(" ".into())));
                                        cursor += 1;
                                    }
                                }
                            }
                            Some(Placement::Columns {
                                first,
                                last,
                                kind,
                                decimals,
                            }) => {
                                let columns = (last - first + 1) as usize;
                                if !columns.is_multiple_of(names.len()) {
                                    return Err(Error(format!(
                                        "columns {first}-{last} cannot be shared equally by {} \
                                         variables",
                                        names.len()
                                    )));
                                }
                                let share = columns / names.len();
                                for (i, name) in names.into_iter().enumerate() {
                                    let string = printed(data, &name)?.width.is_some();
                                    let kind = match kind {
                                        Some(kind) => kind.name(),
                                        None if string => "A",
                                        None => "F",
                                    };
                                    fits(&name, kind, share)?;
                                    let format = match (is_string_format(kind), decimals) {
                                        (false, d) if *d > 0 => format!("{kind}{share}.{d}"),
                                        _ => format!("{kind}{share}"),
                                    };
                                    let column = *first as usize + i * share;
                                    placed.push((column, Piece::Value { name, format }));
                                }
                                cursor = *last as usize + 1;
                            }
                            Some(Placement::Formats(items)) => {
                                let formats = items
                                    .iter()
                                    .filter(|i| matches!(i, FormatItem::Format(_)))
                                    .count();
                                let repeat = formats == 1 && names.len() > 1;
                                if formats != names.len() && !repeat {
                                    return Err(Error(format!(
                                        "{} variables but {formats} formats. Give one format per \
                                         variable or one shared format",
                                        names.len()
                                    )));
                                }
                                let repeats = if repeat { names.len() } else { 1 };
                                let mut names = names.into_iter();
                                for (i, item) in (0..repeats).flat_map(|_| items).enumerate() {
                                    match item {
                                        FormatItem::Tab(column) if i < items.len() => {
                                            cursor = *column as usize
                                        }
                                        FormatItem::Tab(_) => {}
                                        FormatItem::Skip(n) => cursor += *n as usize,
                                        FormatItem::Format(format) => {
                                            let name = names.next().expect("counted");
                                            fits(&name, format.kind.name(), format.width as usize)?;
                                            let mut text =
                                                format!("{}{}", format.kind.name(), format.width);
                                            if format.decimals > 0 {
                                                text.push_str(&format!(".{}", format.decimals));
                                            }
                                            placed.push((
                                                cursor,
                                                Piece::Value { name, format: text },
                                            ));
                                            cursor += format.width as usize;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            lines.push(placed);
        }
        Ok(Layout { lines })
    }

    /// The lines of the one case.
    fn render(&self, write: bool, layout: &Layout) -> Result<Vec<String>, Error> {
        let data = self.active()?;
        let comma = self.setting("DECIMAL").eq_ignore_ascii_case("COMMA");
        let mut out = Vec::new();
        for placed in &layout.lines {
            let mut line = Vec::new();
            for (column, piece) in placed {
                match piece {
                    Piece::Text(text) => put(&mut line, *column, text),
                    Piece::Value { name, format } => {
                        let text = self.value_text(data, name, format, write, comma)?;
                        put(&mut line, *column, &text);
                    }
                }
            }
            out.push(line.into_iter().collect());
        }
        Ok(out)
    }

    /// The value of the variable in the one case, exactly as wide as the format.
    fn value_text(
        &self,
        data: &Dataset,
        name: &str,
        format: &str,
        write: bool,
        comma: bool,
    ) -> Result<String, Error> {
        let (kind, width, decimals) = split_format(format);
        let string = |value| {
            if kind == "AHEX" {
                ahex(value, width)
            } else {
                pad(value, width)
            }
        };
        let numeric = |value| match value {
            None if write => " ".repeat(width),
            None => {
                let at = if decimals > 0 && decimals + 1 < width {
                    width - decimals - 1
                } else {
                    width - 1
                };
                let mut text = " ".repeat(width);
                text.replace_range(at..at + 1, ".");
                text
            }
            Some(value) => {
                let text = crate::format::format_value_decimal(
                    value,
                    &self.currency_format(format),
                    false,
                    comma,
                );
                if text.chars().count() > width {
                    "*".repeat(width)
                } else {
                    format!("{text:>width$}")
                }
            }
        };
        if name.starts_with('$') {
            let value = self
                .evaluator(None)?
                .eval(&Expr::Variable(name.to_string()))?;
            return Ok(match value {
                Column::String(values) => string(values.first().map_or("", |v| v.trim_end())),
                Column::Number(values) => numeric(values.first().copied().flatten()),
            });
        }
        Ok(match data.variable(name)?.values() {
            Values::String(values) => string(values.get(0)),
            Values::Numeric(values) => numeric(values.get(0)),
        })
    }

    fn layout_table(&self, print: &Print, layout: &Layout) -> Table {
        let mut rows = Vec::new();
        for (record, placed) in layout.lines.iter().enumerate() {
            for (column, piece) in placed {
                if let Piece::Value { name, format } = piece {
                    let width = split_format(format).1;
                    rows.push(vec![
                        Cell::Text(name.clone()),
                        Cell::Number(record as f64 + 1.0),
                        Cell::Text(format!("{column}-{}", column + width - 1)),
                        Cell::Text(format.clone()),
                    ]);
                }
            }
        }
        let count = print.lines.len();
        Table {
            title: format!(
                "Writing {count} record{}",
                if count == 1 { "" } else { "s" }
            ),
            columns: vec![
                "Variable".into(),
                "Record".into(),
                "Columns".into(),
                "Format".into(),
            ],
            rows,
            ..Table::default()
        }
    }

    /// Checks the destinations before any of the pass's queued output can be written.
    pub(crate) fn check_xsave_files(&self, commands: &[Command]) -> Result<(), Error> {
        if commands
            .iter()
            .filter(|command| matches!(command, Command::Xsave(_)))
            .take(2)
            .count()
            < 2
        {
            return Ok(());
        }
        let mut destinations = Vec::new();
        let mut saves = Vec::new();
        for command in commands {
            let outfile = match command {
                Command::Xsave(xsave) => Some(xsave.outfile.as_str()),
                Command::Print(print) => print.outfile.as_deref(),
                Command::PrintSpace(space) => space.outfile.as_deref(),
                _ => None,
            };
            if let Some(outfile) = outfile {
                let path = self.path(outfile);
                if matches!(command, Command::Xsave(_)) {
                    let destination = output_entry(path.clone());
                    saves.push((destinations.len(), path));
                    destinations.push(destination);
                } else {
                    destinations.push(path);
                }
            }
        }
        let staging_outputs = (!cfg!(windows) && !self.dry_run).then_some(destinations.as_slice());
        let paths = saves
            .iter()
            .map(|(index, path)| (path.as_path(), destinations[*index].as_path()));
        check_xsave_destinations(paths, staging_outputs, self.dry_run)
    }

    /// At the end of a case-by-case pass: shows the lines, writes the files.
    pub(crate) fn emit_case_output(&mut self, mut outputs: Vec<CaseOutput>) -> Result<(), Error> {
        struct TextFile {
            path: PathBuf,
            entry: PathBuf,
            encoding: Option<String>,
            bom: Option<bool>,
            default_bom: bool,
            text: String,
        }
        // The display rows are complete even if a file destination fails validation.
        let start = self.flushed.len();
        for output in &mut outputs {
            if let CaseOutput::Lines {
                file: None,
                eject,
                lines,
                ..
            } = output
            {
                if *eject || self.flushed.len() == start {
                    self.flushed.push(Table {
                        title: "Text output".into(),
                        columns: vec!["Line".into()],
                        ..Table::default()
                    });
                }
                let table = self.flushed.last_mut().expect("pushed above");
                table
                    .rows
                    .extend(lines.drain(..).map(|l| vec![Cell::Text(l)]));
            }
        }
        let mut texts: Vec<TextFile> = Vec::new();
        let mut text_paths = std::collections::HashMap::new();
        let mut saves: Vec<(PathBuf, Box<Xsave>, Vec<Dataset>, bool)> = Vec::new();
        for output in outputs {
            match output {
                CaseOutput::Lines { file: None, .. } => {}
                CaseOutput::Lines {
                    file: Some(file),
                    encoding,
                    bom,
                    carriage,
                    eject,
                    lines,
                } => {
                    let path = self.path(&file);
                    if Self::requires_directory(&path) {
                        return Err(Error(format!("{} requires a directory", path.display())));
                    }
                    let at = *text_paths.entry(path.clone()).or_insert_with(|| {
                        let destination = output_entry(path.clone());
                        match texts.iter().position(|t| {
                            xsave_path::same_destination(&t.entry, &destination, None) == Some(true)
                        }) {
                            Some(at) => at,
                            None => {
                                texts.push(TextFile {
                                    path: path.clone(),
                                    entry: destination,
                                    default_bom: (!carriage || encoding.is_some())
                                        && !encoding
                                            .as_deref()
                                            .is_some_and(|s| encoding_key(s) == "LOCALE"),
                                    encoding: encoding.clone(),
                                    bom: None,
                                    text: String::new(),
                                });
                                texts.len() - 1
                            }
                        }
                    });
                    let file = &mut texts[at];
                    if encoding != file.encoding
                        && text_encoding(encoding.as_deref())?
                            != text_encoding(file.encoding.as_deref())?
                    {
                        return Err(Error(format!(
                            "conflicting encodings for {} in one data pass",
                            path.display()
                        )));
                    }
                    if let Some(bom) = bom {
                        if file.bom.is_some_and(|earlier| earlier != bom) {
                            return Err(Error(format!(
                                "conflicting BOM settings for {} in one data pass",
                                path.display()
                            )));
                        }
                        file.bom = Some(bom);
                    }
                    let text = &mut file.text;
                    for (i, line) in lines.iter().enumerate() {
                        if carriage {
                            text.push(if eject && i == 0 { '1' } else { ' ' });
                        }
                        text.push_str(line);
                        text.push('\n');
                    }
                }
                CaseOutput::Case {
                    xsave,
                    data,
                    allow_empty,
                } => {
                    let path = self.data_output_path(&xsave.outfile)?;
                    match saves.iter_mut().find(|s| s.0 == path) {
                        Some(save) if save.1 != xsave => {
                            return Err(Error(format!(
                                "two XSAVE commands write {} in one data pass",
                                path.display()
                            )));
                        }
                        Some(save) => save.2.push(data),
                        None => saves.push((path, xsave, vec![data], allow_empty)),
                    }
                }
            }
        }
        if self.dry_run {
            return Ok(());
        }
        // A branch that never runs for a case can still have queued a dictionary.
        saves.retain(|(_, _, parts, allow_empty)| {
            *allow_empty || parts.iter().any(|part| part.case_count() != 0)
        });
        let wrote_text = !texts.is_empty();
        for file in texts {
            let bytes = encode(
                &file.text,
                file.encoding.as_deref(),
                file.bom.unwrap_or(file.default_bom),
            )?;
            statscraft_data::write_bytes(&file.path, &bytes)
                .map_err(|e| Error(format!("{}: {e}", file.path.display())))?;
        }
        // A filesystem can assign a short name that matches a later target.
        let initially_absent = if saves.len() > 1 {
            snapshot_xsave_destinations(saves.iter().map(|(path, ..)| path.as_path()), wrote_text)?
        } else {
            HashSet::new()
        };
        for (path, xsave, parts, _) in saves {
            let data = Dataset::from_parts(&parts[0], &parts)?;
            xsave_path::check_before_write(&path, &initially_absent)?;
            self.write_sav_file(&data, &path, crate::sav_compression(xsave.compression))?;
            if let Some(read_only) = xsave.read_only {
                crate::output::set_permissions(&path, read_only)?;
            }
        }
        Ok(())
    }
}

impl Engine {
    pub(crate) fn check_model_outputs<'a>(
        &self,
        files: impl IntoIterator<Item = &'a str>,
        matrix: Option<&str>,
    ) -> Result<(), Error> {
        let mut paths = files
            .into_iter()
            .map(|file| self.path(file))
            .collect::<Vec<_>>();
        if paths.is_empty() {
            return Ok(());
        }
        if let Some(file) = matrix {
            if self.is_active_name(file) {
                return Err(Error(format!(
                    "{file} is the active dataset; write to it with OUTFILE=*"
                )));
            }
            if !self.is_dataset_name(file) {
                paths.push(self.path(file));
            }
        }
        let entries = paths.into_iter().map(output_entry).collect::<Vec<_>>();
        let staging = (!cfg!(windows) && !self.dry_run).then_some(entries.as_slice());
        for (i, path) in entries.iter().enumerate() {
            for earlier in &entries[..i] {
                match xsave_path::same_destination(earlier, path, staging) {
                    Some(true) => {
                        return Err(Error(format!(
                            "OUTFILE destinations {} and {} refer to the same file",
                            earlier.display(),
                            path.display()
                        )));
                    }
                    None if !self.dry_run => {
                        return Err(Error(format!(
                            "cannot verify that OUTFILE destinations {} and {} are distinct",
                            earlier.display(),
                            path.display()
                        )));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

fn check_xsave_destinations<'a, P: AsRef<Path>>(
    paths: impl IntoIterator<Item = (&'a Path, P)>,
    staging_outputs: Option<&[PathBuf]>,
    dry_run: bool,
) -> Result<(), Error> {
    let mut seen: Vec<(&Path, P)> = Vec::new();
    let mut unverified = None;
    for (path, destination) in paths {
        for (earlier, previous) in &seen {
            match xsave_path::same_destination(
                previous.as_ref(),
                destination.as_ref(),
                staging_outputs,
            ) {
                Some(true) => {
                    return Err(Error(format!(
                        "two XSAVE commands write {} in one data pass",
                        path.display()
                    )));
                }
                None if !dry_run => {
                    unverified.get_or_insert((*earlier, path));
                }
                _ => {}
            }
        }
        seen.push((path, destination));
    }
    if let Some((first, second)) = unverified {
        let suggestion = if cfg!(windows) {
            "Use separate directories."
        } else {
            "Use separate directories or a directory that allows a private temporary subdirectory."
        };
        return Err(Error(format!(
            "cannot verify that XSAVE destinations {} and {} are distinct in one data pass. {suggestion}",
            first.display(),
            second.display()
        )));
    }
    Ok(())
}

/// Identifies the output by its directory entry, following symlinks even when the file is new.
pub(crate) fn output_entry(mut path: PathBuf) -> PathBuf {
    let mut links = HashSet::new();
    loop {
        // Normalize ordinary Windows paths before the canonical parent adds a verbatim prefix.
        #[cfg(windows)]
        if let Ok(absolute) = std::path::absolute(&path) {
            path = absolute;
        }
        if let Ok(existing) = path.canonicalize() {
            return existing;
        }
        if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
            let folder = if parent.as_os_str().is_empty() {
                Path::new(".")
            } else {
                parent
            };
            if let Ok(folder) = folder.canonicalize() {
                path = folder.join(name);
            }
        }
        if let Ok(target) = path.read_link()
            && links.insert(path.clone())
        {
            path.set_file_name(target);
        } else {
            return path;
        }
    }
}

fn snapshot_xsave_destinations<'a>(
    paths: impl Iterator<Item = &'a Path> + Clone,
    wrote_text: bool,
) -> Result<HashSet<PathBuf>, Error> {
    if wrote_text {
        let refreshed: Vec<_> = paths
            .clone()
            .map(|path| output_entry(path.to_path_buf()))
            .collect();
        let staging_outputs = (!cfg!(windows)).then_some(refreshed.as_slice());
        check_xsave_destinations(paths.clone().zip(&refreshed), staging_outputs, false)
            .map_err(|error| Error(format!("after writing queued text output, {}", error.0)))?;
    }
    xsave_path::absent_destinations(paths)
}

#[cfg(all(test, unix))]
#[test]
fn xsave_rechecks_aliases_created_by_queued_text() {
    use std::fs;
    use std::os::unix::fs::symlink;

    let dir = std::env::temp_dir().join(format!("statscraft-xsave-text-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let first = dir.join("results.sav");
    let second = dir.join("alternate.sav");
    assert_eq!(
        xsave_path::same_destination(&first, &second, Some(&[])),
        Some(false)
    );

    let paths = [first.as_path(), second.as_path()];
    let distinct = snapshot_xsave_destinations(paths.into_iter(), true);
    fs::write(&first, b"queued text").unwrap();
    assert_eq!(
        snapshot_xsave_destinations(paths.into_iter(), true).unwrap(),
        HashSet::from([second.clone()])
    );
    symlink("results.sav", &second).unwrap();
    let result = snapshot_xsave_destinations(paths.into_iter(), true);
    let contents = fs::read(&first).unwrap();
    fs::remove_dir_all(dir).unwrap();

    assert_eq!(distinct.unwrap(), HashSet::from([first, second]));
    let error = result.unwrap_err();
    assert!(
        error.0.contains("after writing queued text output")
            && error.0.contains("two XSAVE commands")
    );
    assert_eq!(contents, b"queued text");
}

#[cfg(all(test, windows))]
#[test]
fn xsave_destination_distinguishes_ordinary_and_verbatim_names() {
    let name = format!("statscraft-xsave-name-{}.sav", std::process::id());
    let ordinary = output_entry(PathBuf::from(&name));
    let folder = PathBuf::from(".").canonicalize().unwrap();
    for suffix in [".", " "] {
        let alias = format!("{name}{suffix}");
        assert_eq!(output_entry(PathBuf::from(&alias)), ordinary);
        let literal = folder.join(alias);
        assert_eq!(output_entry(literal.clone()), literal);
        assert_ne!(literal, ordinary);
    }
}
