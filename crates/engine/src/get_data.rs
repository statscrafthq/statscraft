//! GET DATA /TYPE=TXT: a delimited or fixed-column text file as the new active dataset. The
//! workbook types are in `workbook`.
//!
//! Choices where the manual is silent:
//! - Without DELIMITERS a tab or a comma separates values, and blanks around values go.
//! - A value between qualifiers may hold delimiters and line breaks; a doubled qualifier
//!   inside stands for one. Blanks around a qualified value are dropped.
//! - A width left out: a string is as wide as its longest value (at least 1), a number keeps
//!   the format's usual width (F8.2 for F).
//! - DATETIME and YMDHMS values are a date (year-month-day, day-month-year or month/day/year)
//!   and a time of day h:m[:s]; TIME values are h:m[:s].
//! - A value that cannot be read is system-missing, with a warning naming the line.

use crate::{Cell, Engine, Error, Table};
use statscraft_data::Dataset;
use statscraft_openstatspec::{apply, catalog, db};
use statscraft_syntax::{DatabaseKind, DatabaseSource, Format, FormatType, GetData, TextDecoder};

const SHOWN_WARNINGS: usize = 20;

/// Splits delimited text into records of values, honouring the qualifier across lines (GET DATA
/// /TYPE=TXT, and the window when it looks at a file to open). Each
/// record comes with its 1-based line number.
pub fn delimited(
    text: &str,
    delimiters: &[char],
    qualifier: Option<char>,
    ignore_multiple_spaces: bool,
) -> Vec<(usize, Vec<Option<String>>)> {
    let mut records = Vec::new();
    delimited_each(
        text,
        delimiters,
        qualifier,
        ignore_multiple_spaces,
        &mut |line, values| {
            let owned = values.iter().map(|v| v.map(str::to_string));
            records.push((line, owned.collect()));
            true
        },
    );
    records
}

/// `delimited`, one record at a time: `each` gets the line the record starts on and its values
/// and says whether to go on. A large file never has all its records in memory at once, and no
/// value is a string of its own.
pub(crate) fn delimited_each(
    text: &str,
    delimiters: &[char],
    qualifier: Option<char>,
    ignore_multiple_spaces: bool,
    each: &mut dyn FnMut(usize, &[Option<&str>]) -> bool,
) {
    let mut reader = DelimitedReader::new(delimiters, qualifier, ignore_multiple_spaces);
    reader.feed(text, true, each);
}

/// The reading of delimited text as a state that takes the text in pieces: a file of gigabytes
/// goes through it a block at a time. `feed` of the whole text with `last` set is `delimited`.
pub(crate) struct DelimitedReader<'d> {
    delimiters: &'d [char],
    qualifier: Option<char>,
    ignore_multiple_spaces: bool,
    // the texts of the values of the record being read, one after the other; a value is the
    // part of it between two offsets, or None when it is empty
    record: String,
    spans: Vec<Option<(usize, usize)>>,
    // where the value being read starts in `record`
    start: usize,
    quoted: bool,
    was_quoted: bool,
    line: usize,
    record_line: usize,
    // the last character of a piece waits for the one after it (a doubled qualifier, a run of
    // blanks), which is the first of the next piece
    carry: String,
}

impl<'d> DelimitedReader<'d> {
    pub(crate) fn new(
        delimiters: &'d [char],
        qualifier: Option<char>,
        ignore_multiple_spaces: bool,
    ) -> Self {
        Self {
            delimiters,
            qualifier,
            ignore_multiple_spaces,
            record: String::new(),
            spans: Vec::new(),
            start: 0,
            quoted: false,
            was_quoted: false,
            line: 1,
            record_line: 1,
            carry: String::new(),
        }
    }

    /// Ends the value being read.
    fn finish_value(&mut self) {
        let value = &self.record[self.start..];
        let span = if self.was_quoted {
            Some((self.start, self.record.len()))
        } else {
            let trimmed = value.trim();
            (!trimmed.is_empty()).then(|| {
                let lead = self.start + value.len() - value.trim_start().len();
                (lead, lead + trimmed.len())
            })
        };
        self.spans.push(span);
        self.start = self.record.len();
        self.was_quoted = false;
    }

    /// Hands the record to `each`; false when `each` says to stop.
    fn give(&self, each: &mut dyn FnMut(usize, &[Option<&str>]) -> bool) -> bool {
        let cells: Vec<Option<&str>> = self
            .spans
            .iter()
            .map(|span| span.map(|(a, b)| &self.record[a..b]))
            .collect();
        each(self.record_line, &cells)
    }

    /// Reads the next piece of the text; with `last` it is the end of the text, and the record
    /// that has no line break after it is given too. False when `each` said to stop.
    pub(crate) fn feed(
        &mut self,
        text: &str,
        last: bool,
        each: &mut dyn FnMut(usize, &[Option<&str>]) -> bool,
    ) -> bool {
        let joined;
        let text = if self.carry.is_empty() {
            text
        } else {
            joined = format!("{}{}", std::mem::take(&mut self.carry), text);
            &joined
        };
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if !last && chars.peek().is_none() {
                self.carry.push(c);
                break;
            }
            if self.quoted {
                if Some(c) == self.qualifier {
                    if chars.peek() == Some(&c) {
                        self.record.push(c);
                        chars.next();
                    } else {
                        self.quoted = false;
                    }
                } else {
                    if c == '\n' {
                        self.line += 1;
                    }
                    if c != '\r' {
                        self.record.push(c);
                    }
                }
                continue;
            }
            match c {
                '\r' => {}
                '\n' => {
                    if !(self.spans.is_empty()
                        && self.record[self.start..].trim().is_empty()
                        && !self.was_quoted)
                    {
                        self.finish_value();
                        if !self.give(each) {
                            return false;
                        }
                        self.record.clear();
                        self.spans.clear();
                        self.start = 0;
                    }
                    self.line += 1;
                    self.record_line = self.line;
                }
                c if Some(c) == self.qualifier && self.record[self.start..].trim().is_empty() => {
                    self.record.truncate(self.start);
                    self.quoted = true;
                    self.was_quoted = true;
                }
                c if self.delimiters.contains(&c) => {
                    // with MULTIPLESPACES IGNORE=YES a run of blanks is one delimiter, and blanks
                    // at the start of a line are none
                    let run = c == ' '
                        && self.ignore_multiple_spaces
                        && (chars.peek() == Some(&' ')
                            || (self.spans.is_empty()
                                && self.record.len() == self.start
                                && !self.was_quoted));
                    if !run {
                        self.finish_value();
                    }
                }
                c => {
                    if !self.was_quoted {
                        self.record.push(c);
                    }
                }
            }
        }
        if last
            && (!self.spans.is_empty()
                || !self.record[self.start..].trim().is_empty()
                || self.was_quoted)
        {
            self.finish_value();
            self.give(each);
        }
        true
    }
}

/// One value in a numeric input format; a two-digit year falls in the window from `epoch`
/// (SET EPOCH, None: AUTOMATIC).
pub(crate) fn number(
    text: &str,
    format: Format,
    comma_decimal: bool,
    epoch: Option<f64>,
) -> Result<Option<f64>, &'static str> {
    number_in(text, format, comma_decimal, epoch, false)
}

/// As `number`; the decimals of the format are implied in a number without a decimal point when
/// the columns are fixed, as in DATA LIST (delimited values are read as they are written).
pub(crate) fn number_in(
    text: &str,
    format: Format,
    comma_decimal: bool,
    epoch: Option<f64>,
    fixed: bool,
) -> Result<Option<f64>, &'static str> {
    let decimals = if fixed { format.decimals } else { 0 };
    let text = text.trim();
    if text.is_empty() || text == "." {
        return Ok(None);
    }
    match format.kind {
        FormatType::Datetime | FormatType::Ymdhms => {
            crate::date_input::datetime(text, format.kind == FormatType::Ymdhms, epoch)
        }
        FormatType::Time => crate::date_input::clock(text, false).map(Some),
        // MTIME is minutes and seconds
        FormatType::Mtime => crate::date_input::clock(text, true).map(Some),
        FormatType::Date
        | FormatType::Adate
        | FormatType::Edate
        | FormatType::Sdate
        | FormatType::Jdate
        | FormatType::Qyr
        | FormatType::Moyr
        | FormatType::Wkyr => crate::data_list::date(text, format.kind, epoch),
        // F, E, N and PCT take the decimal indicator of the setting only: under a comma a period is
        // no decimal indicator (nor a grouping mark), and the value is not a number
        FormatType::F | FormatType::N | FormatType::E | FormatType::Pct if comma_decimal => {
            if text.contains('.') {
                return Err("is not a number: the decimal indicator is a comma");
            }
            let point = text.contains(',');
            let kind = match format.kind {
                FormatType::Pct => FormatType::Pct,
                _ => FormatType::F,
            };
            crate::data_list::number(
                &text.replace(',', "."),
                kind,
                if point { 0 } else { decimals },
            )
        }
        kind => crate::data_list::number(text, kind, decimals),
    }
}

/// The cases of a GET DATA read so far: the values in the columns of their variables.
struct Collect<'a> {
    command: &'a GetData,
    comma: bool,
    reading: crate::data_list::Reading,
    wanted: usize,
    columns: Vec<Column>,
    lines: Vec<usize>,
    /// FREE with VALUESPERCASE: the values of a case not complete yet, and the line it began on.
    pending: Vec<Option<String>>,
    first_line: usize,
}

impl<'a> Collect<'a> {
    fn new(
        command: &'a GetData,
        comma: bool,
        reading: crate::data_list::Reading,
        wanted: usize,
    ) -> Self {
        let columns = command
            .variables
            .iter()
            .map(|variable| match variable.format {
                _ if variable.skip => Column::Skipped,
                Some(format) if matches!(format.kind, FormatType::A | FormatType::Ahex) => {
                    match format.width {
                        0 => Column::Raw(Vec::new()),
                        w => Column::Text(TextColumn::new(usize::from(w))),
                    }
                }
                Some(format) => Column::Number(NumberColumn::new(format, false, command.fixed)),
                None => Column::Raw(Vec::new()),
            })
            .collect();
        Self {
            command,
            comma,
            reading,
            wanted,
            columns,
            lines: Vec::new(),
            pending: Vec::new(),
            first_line: 0,
        }
    }

    /// One case: its values go to the columns. False when the cases wanted are read.
    fn take(&mut self, line: usize, values: &[Option<&str>]) -> bool {
        if self.lines.len() >= self.wanted {
            return false;
        }
        let number = (self.comma, &self.reading);
        for (index, column) in self.columns.iter_mut().enumerate() {
            let value = values.get(index).copied().flatten();
            let name = &self.command.variables[index].name;
            match column {
                Column::Skipped => {}
                Column::Raw(raw) => raw.push(value.map(str::to_string)),
                Column::Text(text) => text.push(name, line, value.unwrap_or_default()),
                Column::Number(numbers) => numbers.push(name, line, value, number),
            }
        }
        self.lines.push(line);
        self.lines.len() < self.wanted
    }

    /// A record of a delimited file: a case, or some of the values of cases (VALUESPERCASE).
    /// False when the cases wanted are read.
    fn record(&mut self, line: usize, values: &[Option<&str>]) -> bool {
        if line < self.command.first_case as usize {
            return true;
        }
        let trimmed: Vec<Option<&str>>;
        let values = if self.command.ignore_leading_spaces {
            trimmed = values.iter().map(|v| v.map(str::trim_start)).collect();
            &trimmed[..]
        } else {
            values
        };
        let Some(n) = self.command.values_per_case else {
            return self.take(line, values);
        };
        for &value in values {
            if self.pending.is_empty() {
                self.first_line = line;
            }
            self.pending.push(value.map(str::to_string));
            if self.pending.len() == n as usize {
                let case = std::mem::take(&mut self.pending);
                let case: Vec<Option<&str>> = case.iter().map(Option::as_deref).collect();
                if !self.take(self.first_line, &case) {
                    return false;
                }
            }
        }
        true
    }
}

/// How much of a file is read at a time.
const BLOCK: usize = 16 * 1024 * 1024;

/// Reads a delimited file a block at a time into `collect`: as UTF-8 text when `decoder` is None,
/// else decoded by it (UTF-16, a code page). True when the file was read to its end or until the
/// cases wanted were in; false only for a file read as UTF-8 that is not (bytes that are not
/// UTF-8), and then `collect` is to be started again and the file read with
/// `TextDecoder::after_invalid_utf8`.
fn stream_delimited(
    path: &std::path::Path,
    command: &GetData,
    mut decoder: Option<TextDecoder>,
    collect: &mut Collect,
    block: usize,
) -> std::io::Result<bool> {
    use std::io::Read;
    // the first block holds the byte order mark, if there is one
    let block = block.max(4);
    let mut file = std::fs::File::open(path)?;
    let default = [',', '\t'];
    let delimiters = command.delimiters.as_deref().unwrap_or(&default);
    let mut reader = DelimitedReader::new(
        delimiters,
        command.qualifier,
        command.ignore_multiple_spaces,
    );
    // room for the bytes of a character that a block cut in two
    let mut buffer = vec![0u8; block + 4];
    let mut held = 0;
    let mut first = true;
    let mut text = String::new();
    loop {
        let mut read = 0;
        while read < block {
            match file.read(&mut buffer[held + read..held + block]) {
                Ok(0) => break,
                Ok(n) => read += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        let end = held + read;
        let eof = read < block;
        if let Some(decoder) = decoder.as_mut() {
            // the decoder keeps a character a block cut in two, and the mark of UTF-16
            text.clear();
            decoder.decode(&buffer[..end], eof, &mut text);
            if !reader.feed(&text, false, &mut |line, values| {
                collect.record(line, values)
            }) {
                return Ok(true);
            }
        } else {
            let mut from = 0;
            if first {
                first = false;
                if buffer[..end].starts_with(&[0xEF, 0xBB, 0xBF]) {
                    from = 3;
                }
            }
            let valid = match std::str::from_utf8(&buffer[from..end]) {
                Ok(_) => end - from,
                // not UTF-8, or a file that ends inside a character
                Err(e) if e.error_len().is_some() || eof => return Ok(false),
                Err(e) => e.valid_up_to(),
            };
            let text = std::str::from_utf8(&buffer[from..from + valid]).expect("checked");
            if !reader.feed(text, false, &mut |line, values| {
                collect.record(line, values)
            }) {
                return Ok(true);
            }
            // a character cut by the end of the block goes first in the next one
            held = end - (from + valid);
            buffer.copy_within(from + valid..end, 0);
        }
        if eof {
            break;
        }
    }
    reader.feed("", true, &mut |line, values| collect.record(line, values));
    Ok(true)
}

/// A delimited file read in blocks into a new `Collect`. A file with a mark of UTF-16, or named
/// as a code page, is decoded as it is read; a UTF-8 file is read as it is, and one found not to
/// be UTF-8 is read again from its start in the system's code page, as `decode_text` takes it.
fn read_streamed<'a>(
    path: &std::path::Path,
    command: &GetData,
    encoding: Option<&str>,
    block: usize,
    new_collect: &dyn Fn() -> Collect<'a>,
    cannot: &dyn Fn(std::io::Error) -> Error,
) -> Result<Collect<'a>, Error> {
    use std::io::Read;
    // the first bytes say whether a mark of UTF-16 or UTF-8 starts the file
    let mut head = Vec::new();
    let file = std::fs::File::open(path).map_err(cannot)?;
    file.take(4).read_to_end(&mut head).map_err(cannot)?;
    let decoder = TextDecoder::for_file(&head, encoding).map_err(Error)?;
    let mut collect = new_collect();
    if stream_delimited(path, command, decoder, &mut collect, block).map_err(cannot)? {
        return Ok(collect);
    }
    let mut collect = new_collect();
    let marked = head.starts_with(&[0xEF, 0xBB, 0xBF]);
    let decoder = Some(TextDecoder::after_invalid_utf8(marked));
    stream_delimited(path, command, decoder, &mut collect, block).map_err(cannot)?;
    Ok(collect)
}

/// The values of one variable as its cases are read.
enum Column {
    Skipped,
    /// The text of every value, for a variable whose type or width the whole file decides.
    Raw(Vec<Option<String>>),
    Text(TextColumn),
    Number(NumberColumn),
}

/// A string variable of a known width; a value is cut to it with a warning.
struct TextColumn {
    width: usize,
    values: Vec<String>,
    warnings: Vec<String>,
}

impl TextColumn {
    fn new(width: usize) -> Self {
        TextColumn {
            width,
            values: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn push(&mut self, name: &str, line: usize, value: &str) {
        let cut = statscraft_data::cut_to(value, self.width);
        if cut.len() < value.trim_end().len() {
            self.warnings.push(format!(
                "line {line}: {name} is cut to {} bytes",
                self.width
            ));
        }
        self.values.push(cut.to_string());
    }
}

/// A numeric variable read in one input format.
struct NumberColumn {
    format: Format,
    /// The type was chosen by AUTO: a value that is no number is expected, not a warning.
    auto: bool,
    /// The decimals of the format are implied (fixed columns, a stated format).
    implied: bool,
    /// The values, 0 where there is none, and a bitmap of which cases have one (bit `i % 8` of byte
    /// `i / 8`): 8 bytes and a bit a case, not the 16 of an optional double.
    values: Vec<f64>,
    present: Vec<u8>,
    odd: usize,
    warnings: Vec<String>,
}

impl NumberColumn {
    fn new(format: Format, auto: bool, fixed: bool) -> Self {
        NumberColumn {
            format,
            auto,
            implied: fixed && !auto,
            values: Vec::new(),
            present: Vec::new(),
            odd: 0,
            warnings: Vec::new(),
        }
    }

    /// `settings`: the decimal comma and the SET values of the reading.
    fn push(
        &mut self,
        name: &str,
        line: usize,
        value: Option<&str>,
        (comma, reading): (bool, &crate::data_list::Reading),
    ) {
        let value = value.filter(|v| !v.trim().is_empty());
        let read =
            match value.map(|v| number_in(v, self.format, comma, reading.epoch, self.implied)) {
                // an empty value is a blank field
                None => reading.blanks,
                Some(Ok(None)) => None,
                Some(Ok(value)) => value,
                // AUTO chose the type by the share of numbers, so the others are expected
                Some(Err(_)) if self.auto => {
                    self.odd += 1;
                    None
                }
                Some(Err(why)) => {
                    self.warnings.push(format!(
                        "line {line}: {name} is system-missing: the value {why}"
                    ));
                    None
                }
            };
        let case = self.values.len();
        if case.is_multiple_of(8) {
            self.present.push(0);
        }
        if let Some(read) = read {
            self.present[case / 8] |= 1 << (case % 8);
            self.values.push(read);
        } else {
            self.values.push(0.0);
        }
    }

    fn finish(
        self,
        variable: &statscraft_syntax::GetDataVariable,
        data: &mut Dataset,
        warnings: &mut Vec<String>,
    ) -> Result<(), Error> {
        let format = self.format;
        warnings.extend(self.warnings);
        if self.odd > 0 {
            warnings.push(format!(
                "{} values of {} are not numbers and are system-missing",
                self.odd, variable.name
            ));
        }
        data.set_numeric_column(&variable.name, self.values, self.present)?;
        let shown = match (format.width, format.kind) {
            (0, FormatType::F) => "F8.2".to_string(),
            (0, kind) => kind.name().to_string(),
            (w, kind) if format.decimals > 0 => {
                format!("{}{w}.{}", kind.name(), format.decimals)
            }
            (w, kind) => format!("{}{w}", kind.name()),
        };
        // a format without a width takes the type's own
        if data.set_format(&variable.name, &shown).is_err() {
            data.set_format(&variable.name, "F8.2")?;
        }
        Ok(())
    }
}

impl Engine {
    pub(crate) fn get_data(&mut self, command: &GetData) -> Result<(), Error> {
        if let Some(options) = &command.spreadsheet {
            let data = self.read_workbook(command, options)?;
            self.make_active(data);
            return Ok(());
        }
        let path = self.path(&command.file);
        let handle = self.handle_encoding(&command.file);
        let encoding = command
            .encoding
            .as_deref()
            .or(handle.as_deref())
            .filter(|e| !e.eq_ignore_ascii_case("locale"));
        let comma = self.setting("DECIMAL").eq_ignore_ascii_case("COMMA");
        let reading = self.reading();
        let wanted = command.first_cases.map_or(usize::MAX, |n| n as usize);
        let cannot =
            |e: std::io::Error| Error(format!("GET DATA: cannot read {}: {e}", command.file));
        // each value goes to its variable's column as its case is read, so a large file is
        // never held as text twice, and a delimited UTF-8 file is not held as text at all
        let new_collect = || Collect::new(command, comma, reading, wanted);
        let mut collect = match command.fixed {
            true => new_collect(),
            false => read_streamed(&path, command, encoding, BLOCK, &new_collect, &cannot)?,
        };
        if command.fixed {
            // columns of fixed width: the whole file as text, a code page and UTF-16 included
            let bytes = std::fs::read(&path).map_err(cannot)?;
            // columns of a code page or UTF-16 file count letters, of a UTF-8 file bytes
            let (text, by_chars) =
                statscraft_syntax::decode_text_owned(bytes, encoding).map_err(Error)?;
            let rows: Vec<&str> = text.lines().collect();
            let start = (command.first_case as usize - 1).min(rows.len());
            let per_case = command.lines_per_case as usize;
            for (k, chunk) in rows[start..].chunks(per_case).enumerate() {
                if chunk.len() < per_case {
                    break;
                }
                let values: Vec<Option<String>> = command
                    .variables
                    .iter()
                    .map(|v| {
                        let line = chunk.get(v.record as usize - 1).copied().unwrap_or("");
                        let (first, last) = v.columns.unwrap_or((0, 0));
                        let text = if by_chars {
                            let letters = line.chars().skip(first as usize);
                            letters
                                .take((last as usize + 1).saturating_sub(first as usize))
                                .collect()
                        } else {
                            let bytes = line.as_bytes();
                            let a = (first as usize).min(bytes.len());
                            let b = (last as usize + 1).min(bytes.len());
                            String::from_utf8_lossy(&bytes[a..b]).into_owned()
                        };
                        (!text.trim().is_empty()).then_some(text)
                    })
                    .collect();
                let values: Vec<Option<&str>> = values.iter().map(Option::as_deref).collect();
                if !collect.take(start + k * per_case + 1, &values) {
                    break;
                }
            }
            drop(text);
        }
        let Collect { columns, lines, .. } = collect;
        let cases = lines.len();
        let mut data = Dataset::new(cases);
        let mut warnings = Vec::new();
        for (variable, column) in command.variables.iter().zip(columns) {
            match column {
                Column::Skipped => {}
                Column::Text(mut text) => {
                    warnings.append(&mut text.warnings);
                    data.set_string_values(&variable.name, text.width, text.values)?;
                }
                Column::Number(numbers) => {
                    numbers.finish(variable, &mut data, &mut warnings)?;
                }
                Column::Raw(raw) => {
                    let column = || {
                        lines
                            .iter()
                            .zip(&raw)
                            .map(|(line, v)| (*line, v.as_deref()))
                    };
                    let format = match variable.format {
                        Some(format) => format,
                        None => {
                            // AUTO: a number when DATATYPEMIN percent (95 unless given) of the
                            // non-blank values read as one; the others are then system-missing
                            let (mut filled, mut numbers) = (0_usize, 0_usize);
                            for (_, v) in column() {
                                // a blank and a lone period (system-missing) say nothing about the type
                                let Some(v) = v.filter(|v| !matches!(v.trim(), "" | ".")) else {
                                    continue;
                                };
                                filled += 1;
                                let format = Format {
                                    kind: FormatType::F,
                                    width: 8,
                                    decimals: 2,
                                };
                                if number(v, format, comma, reading.epoch).is_ok() {
                                    numbers += 1;
                                }
                            }
                            let needed = command.type_min.unwrap_or(95.0);
                            let numeric = numbers as f64 * 100.0 >= needed * filled as f64;
                            let kind = if numeric {
                                FormatType::F
                            } else {
                                FormatType::A
                            };
                            Format {
                                kind,
                                width: 0,
                                decimals: if numeric { 2 } else { 0 },
                            }
                        }
                    };
                    if matches!(format.kind, FormatType::A | FormatType::Ahex) {
                        // a width left out: as wide as the longest value
                        let longest = raw
                            .iter()
                            .map(|v| v.as_deref().unwrap_or_default().trim_end().len())
                            .max()
                            .unwrap_or(0);
                        let mut text = TextColumn::new(longest.max(1));
                        for (line, v) in column() {
                            text.push(&variable.name, line, v.unwrap_or_default());
                        }
                        warnings.append(&mut text.warnings);
                        data.set_string_values(&variable.name, text.width, text.values)?;
                    } else {
                        // an AUTO number has no decimals of its own to imply
                        let auto = variable.format.is_none();
                        let mut numbers = NumberColumn::new(format, auto, command.fixed);
                        for (line, v) in column() {
                            numbers.push(&variable.name, line, v, (comma, &reading));
                        }
                        numbers.finish(variable, &mut data, &mut warnings)?;
                    }
                }
            }
        }
        self.warn_some(warnings);
        self.make_active(data);
        Ok(())
    }

    /// GET DATA /TYPE=OPENSTATSPEC: a dataset of an OpenStatSpec database as the active
    /// dataset. The driver records the read as it does for `statscraft db import`; a syntax
    /// check reads without recording anything. On Dolt a table names the branch and HEAD read.
    pub(crate) fn get_database(&mut self, source: &DatabaseSource) -> Result<Vec<Table>, Error> {
        let path = self.path(&source.location);
        let url = source.location.as_str();
        let location = match source.kind {
            DatabaseKind::Sqlite => db::Location::Sqlite(&path),
            DatabaseKind::Postgres => db::Location::Postgres(url),
            DatabaseKind::Mysql => db::Location::Mysql(url),
            DatabaseKind::Dolt => db::Location::Dolt(url),
        };
        let failed = |e: db::DbError| Error(format!("GET DATA: {} ({})", e.message, e.code));
        let mut db = db::open(location, false).map_err(failed)?;
        let context = match source.kind {
            DatabaseKind::Dolt => Some(apply::dolt_context(db.as_mut()).map_err(failed)?),
            _ => None,
        };
        if context.is_some() {
            let changes = apply::dolt_uncommitted(db.as_mut()).map_err(failed)?;
            if changes > 0 {
                self.warn(format!(
                    "the working set has {changes} uncommitted table changes, so the data read \
                     differs from HEAD, and an apply is refused until they are committed"
                ));
            }
        }
        let read = if self.dry_run {
            catalog::read_dataset_unrecorded
        } else {
            catalog::read_dataset
        };
        let (data, losses) =
            read(db.as_mut(), &source.dataset, source.allow_loss).map_err(failed)?;
        for loss in losses {
            self.warn(format!("not read: {loss}"));
        }
        self.make_active(data);
        let text = |s: &str| Cell::Text(s.to_string());
        Ok(context
            .map(|c| Table {
                title: "Dolt Context".into(),
                row_headers: 1,
                columns: vec![String::new(), "Value".into()],
                rows: vec![
                    vec![text("Dataset"), text(&source.dataset)],
                    vec![text("Branch"), text(&c.branch)],
                    vec![text("HEAD"), text(&c.head)],
                ],
                ..Table::default()
            })
            .into_iter()
            .collect())
    }

    /// The first warnings about values, and how many more there are.
    pub(crate) fn warn_some(&mut self, mut warnings: Vec<String>) {
        let hidden = warnings.len().saturating_sub(SHOWN_WARNINGS);
        warnings.truncate(SHOWN_WARNINGS);
        warnings.into_iter().for_each(|w| self.warn(w));
        if hidden > 0 {
            self.warn(format!("{hidden} more values could not be read"));
        }
    }

    pub(crate) fn make_active(&mut self, data: Dataset) {
        self.park_active();
        self.dataset = Some(data);
        self.scratch_assigned.clear();
        self.temporary = None;
        self.case_limit = None;
        self.default_measures();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delimited_values_with_qualifiers_over_lines() {
        let text = "id,name\n1,'a, b'\n2,'it''s\nlong'\n3,,x\n";
        let records = delimited(text, &[','], Some('\''), false);
        let values: Vec<Vec<Option<&str>>> = records
            .iter()
            .map(|(_, v)| v.iter().map(|x| x.as_deref()).collect())
            .collect();
        assert_eq!(values[1], [Some("1"), Some("a, b")]);
        assert_eq!(values[2], [Some("2"), Some("it's\nlong")]);
        assert_eq!(values[3], [Some("3"), None, Some("x")]);
        assert_eq!(records[3].0, 5);
        let blanks = delimited("1   2\n", &[' '], None, true);
        assert_eq!(blanks[0].1, [Some("1".to_string()), Some("2".to_string())]);
        let blanks = delimited("1  2\n", &[' '], None, false);
        assert_eq!(
            blanks[0].1,
            [Some("1".to_string()), None, Some("2".to_string())]
        );
    }

    #[test]
    fn delimited_each_stops_when_told_and_keeps_the_values_of_delimited() {
        let text = " a , 'b ' ,c\n\n1,,'x'y\n3,4\n";
        let mut seen = Vec::new();
        delimited_each(text, &[','], Some('\''), false, &mut |line, values| {
            seen.push((
                line,
                values
                    .iter()
                    .map(|v| v.map(str::to_string))
                    .collect::<Vec<_>>(),
            ));
            seen.len() < 3
        });
        let owned = |values: &[Option<&str>]| -> Vec<Option<String>> {
            values.iter().map(|v| v.map(str::to_string)).collect()
        };
        assert_eq!(seen.len(), 3);
        assert_eq!(seen[0], (1, owned(&[Some("a"), Some("b "), Some("c")])));
        assert_eq!(seen[1], (3, owned(&[Some("1"), None, Some("x")])));
        assert_eq!(seen[2], (4, owned(&[Some("3"), Some("4")])));
        // the same records as `delimited` gives, which reads on to the end
        assert_eq!(delimited(text, &[','], Some('\''), false).len(), 3);
    }

    #[test]
    fn numbers_without_an_exponent_read_as_written() {
        let f = Format {
            kind: FormatType::F,
            width: 8,
            decimals: 2,
        };
        for (text, want) in [
            ("5.", 5.0),
            (".5", 0.5),
            ("-1.50", -1.5),
            ("+12", 12.0),
            ("1e3", 1000.0),
            ("1.5E-2", 0.015),
            ("007", 7.0),
        ] {
            assert_eq!(number(text, f, false, None), Ok(Some(want)), "{text}");
        }
        assert!(number("1.2.3", f, false, None).is_err());
        assert!(number("-", f, false, None).is_err());
    }

    #[test]
    fn datetimes_read_in_the_usual_orders() {
        let format = Format {
            kind: FormatType::Datetime,
            width: 23,
            decimals: 2,
        };
        let a = number("2024-03-05 10:30:15", format, false, None)
            .unwrap()
            .unwrap();
        let b = number("05-MAR-2024 10:30:15", format, false, None)
            .unwrap()
            .unwrap();
        let c = number("03/05/2024 10:30:15", format, false, None)
            .unwrap()
            .unwrap();
        assert_eq!(a, b);
        assert_eq!(a, c);
        let midnight = number("2024-03-05", format, false, None).unwrap().unwrap();
        assert_eq!(a - midnight, 10.0 * 3600.0 + 30.0 * 60.0 + 15.0);
        assert!(number("yesterday", format, false, None).is_err());
        let f = Format {
            kind: FormatType::F,
            width: 8,
            decimals: 2,
        };
        assert_eq!(number("1234,5", f, true, None), Ok(Some(1234.5)));
        // F takes the decimal indicator of the setting only, so a period is not a number there
        assert!(number("1.234,5", f, true, None).is_err());
        assert!(number("3.5", f, true, None).is_err());
        assert!(number("3,5", f, false, None).is_err());
    }

    /// The records of `text` fed in pieces of `size` characters.
    fn records_in_pieces(
        text: &str,
        size: usize,
        spaces: bool,
    ) -> Vec<(usize, Vec<Option<String>>)> {
        let mut reader = DelimitedReader::new(&[',', ' '], Some('"'), spaces);
        let mut seen = Vec::new();
        let mut each = |line: usize, values: &[Option<&str>]| {
            seen.push((line, values.iter().map(|v| v.map(str::to_string)).collect()));
            true
        };
        let chars: Vec<char> = text.chars().collect();
        for piece in chars.chunks(size) {
            let piece: String = piece.iter().collect();
            reader.feed(&piece, false, &mut each);
        }
        reader.feed("", true, &mut each);
        seen
    }

    const AWKWARD: &str = "a,\"b, c\",d\r\n\"say \"\"hi\"\"\",,\"two\nlines\"\n  x  y   z\n\n5\" pipe,\"\"\"\",\"\n\n\"q\n\u{e4}\u{20ac}\u{1f600},\"tail";

    #[test]
    fn text_fed_in_pieces_gives_the_records_of_the_whole_text() {
        let text = AWKWARD;
        for spaces in [false, true] {
            let whole = {
                let mut seen = Vec::new();
                delimited_each(text, &[',', ' '], Some('"'), spaces, &mut |line, values| {
                    seen.push((line, values.iter().map(|v| v.map(str::to_string)).collect()));
                    true
                });
                seen
            };
            assert!(whole.len() >= 5, "{whole:?}");
            for size in [1, 2, 3, 4, 5, 7, 11, 64, 10_000] {
                assert_eq!(
                    records_in_pieces(text, size, spaces),
                    whole,
                    "pieces of {size}, spaces {spaces}"
                );
            }
        }
    }

    /// A file read in blocks of `block` bytes gives the same records as the text of it.
    #[test]
    fn a_file_read_in_blocks_gives_the_records_of_its_text_whatever_the_block() {
        let dir = std::env::temp_dir().join(format!("get-data-blocks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (parsed, errors) = statscraft_syntax::parse(
            "GET DATA /TYPE=TXT /FILE='x.csv' /DELIMITERS=\",\" /QUALIFIER='\"' /ARRANGEMENT=DELIMITED /VARIABLES=a AUTO b AUTO c AUTO.",
        );
        assert!(errors.is_empty(), "{errors:?}");
        let statscraft_syntax::Command::GetData(command) = &parsed[0].command else {
            panic!("not GET DATA");
        };
        let mut body = String::new();
        for i in 0..300 {
            body.push_str(&format!(
                "{i},\"\u{f5}ie {i}, \"\"\u{20ac}\"\"\n{i}\",\u{1f600}{i}\r\n"
            ));
        }
        for (name, text) in [
            ("plain.csv", body.clone()),
            ("bom.csv", format!("\u{feff}{body}")),
            ("no-final-newline.csv", body.trim_end().to_string()),
            ("empty.csv", String::new()),
        ] {
            let path = dir.join(name);
            std::fs::write(&path, &text).unwrap();
            let want = {
                let mut collect = Collect::new(command, false, Default::default(), usize::MAX);
                delimited_each(
                    text.trim_start_matches('\u{feff}'),
                    &[','],
                    Some('"'),
                    false,
                    &mut |line, values| collect.record(line, values),
                );
                (raw(&collect), collect.lines)
            };
            for block in [1, 2, 3, 5, 8, 13, 100, 4096, 1 << 20] {
                let collect = streamed(&path, command, None, block);
                assert_eq!(
                    (raw(&collect), collect.lines),
                    want,
                    "{name}, block {block}"
                );
            }
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A delimited file read in blocks as `encoding` says, or as its marks and bytes say.
    fn streamed<'a>(
        path: &std::path::Path,
        command: &'a statscraft_syntax::GetData,
        encoding: Option<&str>,
        block: usize,
    ) -> Collect<'a> {
        read_streamed(
            path,
            command,
            encoding,
            block,
            &|| Collect::new(command, false, Default::default(), usize::MAX),
            &|e| Error(e.to_string()),
        )
        .unwrap()
    }

    /// A file in UTF-16, a code page, or UTF-8 with bytes that are not text, read in blocks of
    /// any size, gives the records of the text `decode_text` makes of the whole file.
    #[test]
    fn a_file_in_utf16_or_a_code_page_read_in_blocks_gives_the_records_of_its_text() {
        let dir = std::env::temp_dir().join(format!("get-data-coded-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (parsed, errors) = statscraft_syntax::parse(
            "GET DATA /TYPE=TXT /FILE='x.csv' /DELIMITERS=\",\" /QUALIFIER='\"' /ARRANGEMENT=DELIMITED /VARIABLES=a AUTO b AUTO c AUTO.",
        );
        assert!(errors.is_empty(), "{errors:?}");
        let statscraft_syntax::Command::GetData(command) = &parsed[0].command else {
            panic!("not GET DATA");
        };
        // letters of every width in UTF-16 (a pair for the last), and a value over two lines
        let mut body = String::new();
        for i in 0..200 {
            body.push_str(&format!(
                "{i},\"\u{f5}ie {i}, \"\"\u{20ac}\"\"\n{i}\",\u{1f600}{i}\r\n"
            ));
        }
        let narrow: String = body.replace('\u{1f600}', "x");
        let utf16 = |text: &str, big: bool, mark: bool| {
            let mut bytes = Vec::new();
            if mark {
                bytes.extend(if big { [0xFE, 0xFF] } else { [0xFF, 0xFE] });
            }
            for unit in text.encode_utf16() {
                bytes.extend(if big {
                    unit.to_be_bytes()
                } else {
                    unit.to_le_bytes()
                });
            }
            bytes
        };
        let code_page = |text: &str| encoding_rs::WINDOWS_1252.encode(text).0.into_owned();
        let mut with_bad_bytes = vec![0xEF, 0xBB, 0xBF];
        with_bad_bytes.extend(b"a,b,c\n\xe4,2,3\n");
        let files: Vec<(&str, Vec<u8>, Option<&str>)> = vec![
            ("le-mark", utf16(&body, false, true), None),
            ("be-mark", utf16(&body, true, true), None),
            (
                "le-mark-named-utf8",
                utf16(&body, false, true),
                Some("UTF-8"),
            ),
            ("le-named", utf16(&body, false, false), Some("UTF-16LE")),
            ("be-named", utf16(&body, true, false), Some("UTF-16BE")),
            (
                "le-no-final-newline",
                utf16(body.trim_end(), false, true),
                None,
            ),
            ("le-mark-only", utf16("", false, true), None),
            (
                "windows-1252-named",
                code_page(&narrow),
                Some("windows-1252"),
            ),
            ("latin-no-name", code_page(&narrow), None),
            ("latin-short", b"a,b,c\n\xe4,2,3\n".to_vec(), None),
            ("utf8-mark-bad-bytes", with_bad_bytes, None),
        ];
        for (name, bytes, encoding) in files {
            let path = dir.join(name);
            std::fs::write(&path, &bytes).unwrap();
            let text = statscraft_syntax::decode_text(&bytes, encoding).unwrap().0;
            let want = {
                let mut collect = Collect::new(command, false, Default::default(), usize::MAX);
                delimited_each(&text, &[','], Some('"'), false, &mut |line, values| {
                    collect.record(line, values)
                });
                (raw(&collect), collect.lines)
            };
            assert!(!want.1.is_empty() || name == "le-mark-only", "{name}");
            for block in [1, 2, 3, 4, 5, 7, 8, 13, 100, 4096, 1 << 20] {
                let collect = streamed(&path, command, encoding, block);
                assert_eq!(
                    (raw(&collect), collect.lines),
                    want,
                    "{name}, block {block}"
                );
            }
        }
        // a name that is none is the error `decode_text` gives
        let path = dir.join("le-mark");
        let error = read_streamed(
            &path,
            command,
            Some("nonsense"),
            100,
            &|| Collect::new(command, false, Default::default(), usize::MAX),
            &|e| Error(e.to_string()),
        )
        .err()
        .unwrap();
        assert_eq!(error.0, "unknown encoding nonsense");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The text of every value, by variable.
    fn raw(collect: &Collect) -> Vec<Vec<Option<String>>> {
        collect
            .columns
            .iter()
            .map(|column| match column {
                Column::Raw(values) => values.clone(),
                _ => panic!("a column of text values was expected"),
            })
            .collect()
    }
}
