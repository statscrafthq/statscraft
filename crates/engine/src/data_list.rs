//! DATA LIST and BEGIN DATA: reading text data into a new active dataset.
//!
//! Rules, from the command's description:
//! - FIXED reads each variable from its columns of its record (line); `records` lines make a
//!   case. Columns count bytes. A completely blank numeric field gets the SET BLANKS value
//!   (system-missing by default); a lone period is system-missing. Without a decimal
//!   point or an exponent in the data, the last `d` digits of a field with `d` decimals are
//!   decimals. A string keeps every character of its columns, leading blanks too.
//! - FREE and LIST read values one after the other. Without delimiters blanks and commas
//!   separate values, extra blanks are ignored, two commas in a row leave a value empty, and a
//!   value may be quoted to hold blanks or commas. With delimiters each one ends a value, two
//!   in a row leave a value empty and quotes are ordinary characters; an empty numeric value
//!   gets the SET BLANKS value like a blank field. A string keeps the
//!   blanks before it. Decimals are never
//!   implied; the width of a numeric format only sets how the value is shown.
//! - FREE fills cases across lines; a last case without all its values is dropped. LIST reads
//!   one case per line: missing values at the end of a line are system-missing (or blank),
//!   values after the last variable are ignored.
//! - A value that cannot be read is system-missing, a string longer than its width is cut;
//!   both with a warning that names the line.
//! - A two-digit year in a date falls in the 100 years from SET EPOCH; AUTOMATIC starts them 69
//!   years before the current year.

use crate::{Engine, Error, Table};
use statscraft_data::Dataset;
use statscraft_syntax::{DataField, DataLayout, DataList, Format, FormatType};

/// Warnings beyond this many are counted, not listed.
pub(crate) const SHOWN_WARNINGS: usize = 20;

/// A value as read: a number (None: system-missing) or a string.
pub(crate) enum Read {
    Number(Option<f64>),
    Text(String),
}

/// What SET gives the reading of text data: BLANKS, the value of a completely blank numeric
/// field (None: system-missing), and EPOCH, the first year of the window for two-digit years
/// (None: AUTOMATIC), and DECIMAL, the decimal indicator.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Reading {
    pub blanks: Option<f64>,
    pub epoch: Option<f64>,
    /// SET DECIMAL=COMMA: the F and E formats take a comma as their decimal indicator.
    pub comma: bool,
}

/// One record of the data with how a warning names it, such as "line 12".
#[derive(Clone)]
pub(crate) struct Record {
    pub place: String,
    pub text: String,
    /// The text came from a code page or UTF-16 file: its columns count letters, not the bytes
    /// of the UTF-8 it was turned into (in a UTF-8 file they count bytes).
    pub by_chars: bool,
}

/// What waits for BEGIN DATA: a DATA LIST, or an input program that reads inline data.
#[derive(Clone)]
pub(crate) enum Pending {
    List(DataList),
    Program(crate::input::Program),
    Matrix(Box<statscraft_syntax::MatrixData>),
}

impl Engine {
    pub(crate) fn data_list(&mut self, list: &DataList) -> Result<(), Error> {
        if list.end.is_some() {
            return Err(Error(
                "END on DATA LIST is for a DATA LIST inside INPUT PROGRAM".into(),
            ));
        }
        if list.fields.iter().all(|f| crate::rows::is_scratch(&f.name)) {
            return Err(Error(
                "DATA LIST defines no variables to keep; one without variables, or with scratch \
                 variables only, belongs inside INPUT PROGRAM"
                    .into(),
            ));
        }
        let Some(file) = &list.file else {
            self.pending_data = Some(Pending::List(list.clone()));
            return Ok(());
        };
        let records = self.file_records(file, list.encoding.as_deref())?;
        self.read_data(list, records)
    }

    /// The lines of a text file as records.
    /// `encoding` is the ENCODING of the command; without it FILE HANDLE /ENCODING, else UTF-8.
    pub(crate) fn file_records(
        &self,
        file: &str,
        encoding: Option<&str>,
    ) -> Result<Vec<Record>, Error> {
        let bytes = std::fs::read(self.path(file))
            .map_err(|e| Error(format!("cannot read {file}: {e}")))?;
        let encoding = encoding
            .map(str::to_string)
            .or_else(|| self.handle_encoding(file));
        let (text, by_chars) = match encoding {
            Some(encoding) => {
                statscraft_syntax::decode_text(&bytes, Some(&encoding)).map_err(Error)?
            }
            None => (
                String::from_utf8(bytes)
                    .map_err(|_| Error(format!("{file} is not UTF-8 text; save it as UTF-8")))?,
                false,
            ),
        };
        let records = text.lines().enumerate().map(|(i, line)| Record {
            place: format!("record {} of {file}", i + 1),
            text: line.to_string(),
            by_chars,
        });
        Ok(records.collect())
    }

    /// The data of the DATA LIST or input program before it, then the commands that waited.
    pub(crate) fn begin_data(&mut self, lines: &[(u32, String)]) -> Result<Vec<Table>, Error> {
        let Some(pending) = self.pending_data.take() else {
            return Err(Error(
                "BEGIN DATA needs a DATA LIST or MATRIX DATA without FILE, or an input program \
                 that reads inline data, before it"
                    .into(),
            ));
        };
        let records = lines.iter().map(|(line, text)| Record {
            place: format!("line {line}"),
            text: text.clone(),
            by_chars: false,
        });
        let mut tables = match pending {
            Pending::List(list) => {
                self.read_data(&list, records.collect())?;
                Vec::new()
            }
            Pending::Program(program) => self.run_program(program, Some(records.collect()))?,
            Pending::Matrix(matrix) => {
                self.read_matrix(&matrix, records.collect())?;
                Vec::new()
            }
        };
        let mut warnings = std::mem::take(&mut self.warnings);
        for command in std::mem::take(&mut self.queued) {
            tables.extend(self.execute(&command)?);
            warnings.append(&mut self.warnings);
        }
        self.warnings = warnings;
        Ok(tables)
    }

    fn read_data(&mut self, list: &DataList, records: Vec<Record>) -> Result<(), Error> {
        let records = &records[(list.skip as usize).min(records.len())..];
        let mut warnings = Vec::new();
        let reading = self.reading();
        let cases = match list.layout {
            DataLayout::Fixed { records: per_case } => {
                fixed(list, records, per_case, reading, &mut warnings)
            }
            DataLayout::Free | DataLayout::List => free(list, records, reading, &mut warnings),
        };
        let mut data = Dataset::new(cases.len());
        for (index, field) in list.fields.iter().enumerate() {
            // a scratch variable only passes the value on inside an input program
            if crate::rows::is_scratch(&field.name) {
                continue;
            }
            let values = cases.iter().map(|case| &case[index]);
            if field.format.kind == FormatType::A {
                let text = |read: &Read| match read {
                    Read::Text(text) => text.clone(),
                    Read::Number(_) => String::new(),
                };
                let width = usize::from(field.format.width);
                data.set_string_values(&field.name, width, values.map(text).collect())?;
            } else {
                let number = |read: &Read| match read {
                    Read::Number(n) => *n,
                    Read::Text(_) => None,
                };
                data.set_numeric_values(&field.name, values.map(number).collect())?;
                let shown = field.display;
                let text = format!("{}{}.{}", shown.kind.name(), shown.width, shown.decimals);
                data.set_format(&field.name, &text)?;
            }
        }
        let hidden = warnings.len().saturating_sub(SHOWN_WARNINGS);
        warnings.truncate(SHOWN_WARNINGS);
        warnings.into_iter().for_each(|w| self.warn(w));
        if hidden > 0 {
            self.warn(format!("{hidden} more values could not be read"));
        }
        self.dataset = Some(data);
        self.default_measures();
        Ok(())
    }
}

/// The cases of fixed-format data.
pub(crate) fn fixed(
    list: &DataList,
    records: &[Record],
    per_case: u32,
    reading: Reading,
    warnings: &mut Vec<String>,
) -> Vec<Vec<Read>> {
    let chunks = records.chunks(per_case as usize);
    let mut cases = Vec::new();
    for chunk in chunks {
        if chunk.len() < per_case as usize {
            warnings.push(format!(
                "{}: the last case has {} of its {per_case} records and is left out",
                chunk[0].place,
                chunk.len()
            ));
            break;
        }
        let case = list.fields.iter().map(|field| {
            let record = &chunk[field.record as usize - 1];
            let text = columns(record, field);
            read(&text, field, true, reading, &record.place, warnings)
        });
        cases.push(case.collect());
    }
    cases
}

/// The text of a field's columns; columns past the end of the line are blank.
pub(crate) fn columns(record: &Record, field: &DataField) -> String {
    if record.by_chars {
        let start = field.column as usize - 1;
        let letters = record.text.chars().skip(start);
        return letters.take(usize::from(field.format.width)).collect();
    }
    let bytes = record.text.as_bytes();
    let start = (field.column as usize - 1).min(bytes.len());
    let end = (start + usize::from(field.format.width)).min(bytes.len());
    String::from_utf8_lossy(&bytes[start..end]).into_owned()
}

/// The values of one line of freefield data; None is an empty value.
pub(crate) fn values(line: &str, delimiters: &[char]) -> Vec<Option<String>> {
    if !delimiters.is_empty() {
        let mut pieces: Vec<&str> = line.split(|c| delimiters.contains(&c)).collect();
        // a delimiter that ends the line ends the value before it, it starts no empty one
        if pieces.len() > 1 && pieces.last().is_some_and(|p| p.trim().is_empty()) {
            pieces.pop();
        }
        if line.trim().is_empty() {
            return Vec::new();
        }
        return pieces
            .into_iter()
            .map(|p| (!p.trim().is_empty()).then(|| p.to_string()))
            .collect();
    }
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut out = Vec::new();
    let skip_blanks = |i: &mut usize| {
        while chars.get(*i).is_some_and(|c| c.is_whitespace()) {
            *i += 1;
        }
    };
    loop {
        skip_blanks(&mut i);
        let Some(&c) = chars.get(i) else { break };
        if c == ',' {
            out.push(None);
            i += 1;
            continue;
        }
        let value: String = if c == '\'' || c == '"' {
            let close = (i + 1..chars.len()).find(|&k| chars[k] == c);
            let end = close.unwrap_or(chars.len());
            let value = chars[i + 1..end].iter().collect();
            i = (end + 1).min(chars.len());
            value
        } else {
            let start = i;
            while chars
                .get(i)
                .is_some_and(|c| !c.is_whitespace() && *c != ',')
            {
                i += 1;
            }
            chars[start..i].iter().collect()
        };
        out.push(Some(value));
        skip_blanks(&mut i);
        if chars.get(i) == Some(&',') {
            i += 1;
        }
    }
    out
}

/// The cases of FREE and LIST data.
pub(crate) fn free(
    list: &DataList,
    records: &[Record],
    reading: Reading,
    warnings: &mut Vec<String>,
) -> Vec<Vec<Read>> {
    let fields = &list.fields;
    let mut cases = Vec::new();
    let empty = |field: &DataField| match field.format.kind {
        FormatType::A => Read::Text(String::new()),
        _ => Read::Number(reading.blanks),
    };
    let mut case: Vec<Read> = Vec::new();
    let mut place = "";
    for record in records {
        let found = values(&record.text, &list.delimiters);
        if list.layout == DataLayout::List {
            if found.len() < fields.len() {
                warnings.push(format!(
                    "{}: {} of {} values; the others are missing",
                    record.place,
                    found.len(),
                    fields.len()
                ));
            } else if found.len() > fields.len() {
                warnings.push(format!(
                    "{}: {} values for {} variables; the rest is ignored",
                    record.place,
                    found.len(),
                    fields.len()
                ));
            }
            let mut found = found.into_iter();
            let case = fields.iter().map(|field| match found.next() {
                Some(Some(text)) => read(&text, field, false, reading, &record.place, warnings),
                Some(None) => empty(field),
                // a value missing at the end of the line is not a blank field
                None if field.format.kind == FormatType::A => Read::Text(String::new()),
                None => Read::Number(None),
            });
            cases.push(case.collect());
            continue;
        }
        for value in found {
            let field = &fields[case.len()];
            case.push(match value {
                Some(text) => read(&text, field, false, reading, &record.place, warnings),
                None => empty(field),
            });
            if case.len() == fields.len() {
                cases.push(std::mem::take(&mut case));
            }
        }
        place = &record.place;
    }
    if !case.is_empty() {
        warnings.push(format!(
            "{place}: the last case has {} of its {} values and is left out",
            case.len(),
            fields.len()
        ));
    }
    cases
}

/// One value by the field's input format. `fixed` data may imply decimals.
pub(crate) fn read(
    text: &str,
    field: &DataField,
    fixed: bool,
    reading: Reading,
    place: &str,
    warnings: &mut Vec<String>,
) -> Read {
    let format = field.format;
    if format.kind == FormatType::A {
        let width = usize::from(format.width);
        let mut end = width.min(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        if end < text.trim_end().len() {
            warnings.push(format!(
                "{place}: {} is cut to {width} bytes: {text}",
                field.name
            ));
        }
        return Read::Text(text[..end].to_string());
    }
    if text.trim().is_empty() {
        return Read::Number(reading.blanks);
    }
    let result = match format.kind {
        FormatType::Date
        | FormatType::Adate
        | FormatType::Edate
        | FormatType::Sdate
        | FormatType::Jdate
        | FormatType::Qyr
        | FormatType::Moyr
        | FormatType::Wkyr => date(text, format.kind, reading.epoch),
        // a date with a time of day, or a time, read as GET DATA reads them
        FormatType::Datetime | FormatType::Ymdhms | FormatType::Time | FormatType::Mtime => {
            crate::get_data::number(text, format, false, reading.epoch)
        }
        FormatType::Dtime => dtime(text, format),
        FormatType::Wkday | FormatType::Month => named(text, format.kind),
        FormatType::Pibhex => pibhex(text, usize::from(format.width)),
        _ => crate::get_data::number_in(text, format, reading.comma, reading.epoch, fixed),
    };
    match result {
        Ok(value) => Read::Number(value),
        Err(why) => {
            warnings.push(format!(
                "{place}: {} is system-missing: '{}' {why}",
                field.name,
                text.trim()
            ));
            Read::Number(None)
        }
    }
}

/// A DTIME value: days, a blank, then a time of day, as seconds.
pub(crate) fn dtime(text: &str, format: Format) -> Result<Option<f64>, &'static str> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let (sign, text) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest.trim()),
        None => (1.0, text),
    };
    let (days, time) = text.split_once(' ').unwrap_or(("0", text));
    let time_format = Format {
        kind: FormatType::Time,
        ..format
    };
    // the sign goes before the days only
    let parts = (!text.contains(['-', '+'])).then(|| {
        (
            days.trim().parse::<f64>(),
            crate::get_data::number(time, time_format, false, None),
        )
    });
    match parts {
        Some((Ok(d), Ok(Some(t)))) => Ok(Some(sign * (d * 86_400.0 + t))),
        _ => Err("is not a duration in days and hours"),
    }
}

const DAYS: [&str; 7] = [
    "SUNDAY",
    "MONDAY",
    "TUESDAY",
    "WEDNESDAY",
    "THURSDAY",
    "FRIDAY",
    "SATURDAY",
];

const MONTHS: [&str; 12] = [
    "JANUARY",
    "FEBRUARY",
    "MARCH",
    "APRIL",
    "MAY",
    "JUNE",
    "JULY",
    "AUGUST",
    "SEPTEMBER",
    "OCTOBER",
    "NOVEMBER",
    "DECEMBER",
];

/// WKDAY: the day of the week from its name, 1 for Sunday to 7 for Saturday. MONTH: the month
/// from its name or its number, 1 to 12. A name may be cut to its first letters, at least two
/// for a day and three for a month (the narrowest widths of the formats), in any case.
pub(crate) fn named(text: &str, kind: FormatType) -> Result<Option<f64>, &'static str> {
    let text = text.trim();
    if text.is_empty() || text == "." {
        return Ok(None);
    }
    let (names, shortest, invalid): (&[&str], usize, &'static str) = match kind {
        FormatType::Wkday => (&DAYS, 2, "is not the name of a day of the week"),
        _ => (&MONTHS, 3, "is not the name or number of a month"),
    };
    if kind == FormatType::Month
        && let Ok(n) = text.parse::<f64>()
    {
        return match n.fract() == 0.0 && (1.0..=12.0).contains(&n) {
            true => Ok(Some(n)),
            false => Err(invalid),
        };
    }
    let upper = text.to_uppercase();
    if upper.len() < shortest {
        return Err(invalid);
    }
    match names.iter().position(|name| name.starts_with(&upper)) {
        Some(i) => Ok(Some((i + 1) as f64)),
        None => Err(invalid),
    }
}

/// A number in one of the numeric input formats; None for a blank field.
pub(crate) fn number(
    text: &str,
    kind: FormatType,
    decimals: u8,
) -> Result<Option<f64>, &'static str> {
    let text = text.trim();
    // a lone period is the system-missing value, as values are shown
    if text.is_empty() || text == "." {
        return Ok(None);
    }
    let cleaned: std::borrow::Cow<str> = match kind {
        FormatType::Comma => text.replace(',', "").into(),
        FormatType::Dollar => text.replace([',', '$'], "").into(),
        FormatType::Dot => text.replace('.', "").replace(',', ".").into(),
        FormatType::Pct => text.strip_suffix('%').unwrap_or(text).into(),
        FormatType::N if !text.bytes().all(|b| b.is_ascii_digit()) => {
            return Err("is not a number: N format takes digits only");
        }
        _ => text.into(),
    };
    if kind == FormatType::Z {
        return zoned(text, decimals);
    }
    let invalid = "is not a number";
    let (negative, rest) = match cleaned.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, cleaned.strip_prefix('+').unwrap_or(&cleaned)),
    };
    let rest = rest.trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(rest.len());
    let (mantissa, tail) = rest.split_at(end);
    let digits = mantissa.bytes().filter(u8::is_ascii_digit).count();
    if digits == 0 || mantissa.matches('.').count() > 1 {
        return Err(invalid);
    }
    let exponent = if tail.is_empty() {
        None
    } else {
        // 1.5E2, 1.5E+2, 1.5D2, 1.5+2 and 1.5E 2 all have an exponent
        let tail = tail
            .strip_prefix(['e', 'E', 'd', 'D'])
            .map_or(tail, str::trim_start);
        let unsigned = tail.strip_prefix(['+', '-']).unwrap_or(tail);
        if unsigned.is_empty() || !unsigned.bytes().all(|b| b.is_ascii_digit()) {
            return Err(invalid);
        }
        Some(tail.parse::<i32>().map_err(|_| invalid)?)
    };
    let shift = match exponent {
        Some(exponent) => exponent,
        None if !mantissa.contains('.') => -i32::from(decimals),
        None => 0,
    };
    let value: f64 = match shift {
        0 => mantissa.parse(),
        _ => format!("{mantissa}e{shift}").parse(),
    }
    .map_err(|_| invalid)?;
    if !value.is_finite() {
        return Err(invalid);
    }
    Ok(Some(if negative { -value } else { value }))
}

/// A zoned decimal (Z): digits, the last of them written as the letter that carries the sign:
/// `{` and A to I are +0 to +9, `}` and J to R are -0 to -9, a plain digit is positive. A
/// decimal point in the text sets the decimals, otherwise the last `decimals` digits are decimals.
fn zoned(text: &str, decimals: u8) -> Result<Option<f64>, &'static str> {
    let invalid = "is not a zoned decimal";
    let text = text.trim();
    let Some(last) = text.chars().last() else {
        return Ok(None);
    };
    let (negative, digit) = match last {
        '0'..='9' => (false, last as u8 - b'0'),
        '{' => (false, 0),
        'A'..='I' => (false, last as u8 - b'A' + 1),
        '}' => (true, 0),
        'J'..='R' => (true, last as u8 - b'J' + 1),
        _ => return Err(invalid),
    };
    let body = &text[..text.len() - last.len_utf8()];
    if !body.bytes().all(|b| b.is_ascii_digit() || b == b'.') || body.matches('.').count() > 1 {
        return Err(invalid);
    }
    let mantissa = format!("{body}{digit}");
    let shift = if mantissa.contains('.') {
        0
    } else {
        -i32::from(decimals)
    };
    let value: f64 = match shift {
        0 => mantissa.parse(),
        _ => format!("{mantissa}e{shift}").parse(),
    }
    .map_err(|_| invalid)?;
    Ok(Some(if negative { -value } else { value }))
}

/// A hexadecimal number read as an unsigned integer (PIBHEX): exactly `width` hexadecimal
/// digits, no signs, points or blanks.
pub(crate) fn pibhex(text: &str, width: usize) -> Result<Option<f64>, &'static str> {
    let invalid = "is not a hexadecimal number of the width of its format";
    // a lone period is the system-missing value, as in the other numeric formats
    if text.trim() == "." {
        return Ok(None);
    }
    // whole bytes, two digits each, at most eight of them
    if width == 0
        || !width.is_multiple_of(2)
        || width > 16
        || text.chars().count() != width
        || !text.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(invalid);
    }
    u64::from_str_radix(text, 16)
        .map(|v| Some(v as f64))
        .map_err(|_| invalid)
}

/// The month of a date field: a number, a Roman numeral or at least three letters of its
/// English name.
pub(crate) fn month(text: &str) -> Option<f64> {
    const NAMES: [&str; 12] = [
        "JANUARY",
        "FEBRUARY",
        "MARCH",
        "APRIL",
        "MAY",
        "JUNE",
        "JULY",
        "AUGUST",
        "SEPTEMBER",
        "OCTOBER",
        "NOVEMBER",
        "DECEMBER",
    ];
    const ROMAN: [&str; 12] = [
        "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII",
    ];
    let upper = text.to_uppercase();
    if let Ok(n) = upper.parse::<u8>() {
        return Some(f64::from(n));
    }
    let position = ROMAN.iter().position(|r| *r == upper).or_else(|| {
        (upper.len() >= 3)
            .then(|| NAMES.iter().position(|name| name.starts_with(&upper)))
            .flatten()
    });
    position.map(|i| i as f64 + 1.0)
}

/// A date by one of the date formats (DATE, ADATE, EDATE, SDATE, JDATE, QYR, MOYR, WKYR); see
/// `date_input` for the forms each reads.
pub(crate) fn date(
    text: &str,
    kind: FormatType,
    epoch: Option<f64>,
) -> Result<Option<f64>, &'static str> {
    crate::date_input::date(text, kind, epoch)
}

/// The year a whole year from 0 to 99 stands for: the one in the 100 years from `epoch`, or
/// with None (SET EPOCH=AUTOMATIC) from 69 years before the current year to 30 years after it.
/// Other years stay as they are.
pub(crate) fn full_year(year: f64, epoch: Option<f64>) -> f64 {
    if !(0.0..100.0).contains(&year) || year.fract() != 0.0 {
        return year;
    }
    let first = epoch.unwrap_or_else(|| {
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let (current, _, _) = crate::expr::civil_from_days((seconds / 86_400) as i64);
        current as f64 - 69.0
    });
    let full = (first / 100.0).floor() * 100.0 + year;
    if full < first { full + 100.0 } else { full }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_like_the_input_formats() {
        let f = |text, kind, d| number(text, kind, d).unwrap();
        assert_eq!(f("12345", FormatType::F, 2), Some(123.45));
        assert_eq!(f("  -201", FormatType::F, 2), Some(-2.01));
        assert_eq!(f("1.5", FormatType::F, 2), Some(1.5));
        assert_eq!(f("- 3", FormatType::F, 0), Some(-3.0));
        assert_eq!(f("1+2", FormatType::E, 1), Some(100.0));
        assert_eq!(f("12e1", FormatType::E, 1), Some(120.0));
        assert_eq!(f("1.234E 3", FormatType::F, 0), Some(1234.0));
        assert_eq!(f("1,234", FormatType::Dollar, 2), Some(12.34));
        assert_eq!(f("$-12", FormatType::Dollar, 2), Some(-0.12));
        assert_eq!(f("1.234,5", FormatType::Dot, 1), Some(1234.5));
        assert_eq!(f("5%", FormatType::Pct, 0), Some(5.0));
        assert_eq!(f("   ", FormatType::F, 0), None);
        assert_eq!(f(" . ", FormatType::F, 0), None);
        assert!(number("1 2", FormatType::F, 0).is_err());
        assert!(number("4a", FormatType::F, 0).is_err());
        assert!(number("-1", FormatType::N, 0).is_err());
    }

    #[test]
    fn dates_accept_names_numbers_and_roman_months() {
        let day = |text, kind| date(text, kind, None).unwrap().unwrap() / 86400.0;
        let first = day("1-JAN-2001", FormatType::Date);
        assert_eq!(day("01/01/2001", FormatType::Adate), first);
        assert_eq!(day("1.I.2001", FormatType::Edate), first);
        assert_eq!(day("2001/1/1", FormatType::Sdate), first);
        assert_eq!(day("3 2 2001", FormatType::Date) - first, 33.0);
        assert!(date("13/45/1990", FormatType::Adate, None).is_err());
        // two-digit years fall in the window from 69 years back to 30 years ahead
        assert_eq!(day("1-JAN-01", FormatType::Date), first);
        assert_eq!(full_year(99.0, None), 1999.0);
        // SET EPOCH: the window starts at the year given
        assert_eq!(full_year(5.0, Some(1900.0)), 1905.0);
        assert_eq!(full_year(79.0, Some(1980.0)), 2079.0);
        assert_eq!(full_year(80.0, Some(1980.0)), 1980.0);
        assert_eq!(full_year(1985.0, Some(1900.0)), 1985.0);
        let epoch = |text| {
            date(text, FormatType::Adate, Some(1900.0))
                .unwrap()
                .unwrap()
        };
        assert_eq!((epoch("1/1/05") - epoch("1/1/1905")), 0.0);
    }

    #[test]
    fn freefield_values() {
        let some = |v: &[Option<&str>]| -> Vec<Option<String>> {
            v.iter().map(|v| v.map(str::to_string)).collect()
        };
        assert_eq!(
            values(r#"3,,"x y" 4 , 5"#, &[]),
            some(&[Some("3"), None, Some("x y"), Some("4"), Some("5")])
        );
        assert_eq!(values("6,,", &[',']), some(&[Some("6"), None]));
        assert_eq!(
            values(" 4 , 5 ,\"q", &[',']),
            some(&[Some(" 4 "), Some(" 5 "), Some("\"q")])
        );
        assert_eq!(
            values("3\t\t4", &['\t']),
            some(&[Some("3"), None, Some("4")])
        );
    }
}
