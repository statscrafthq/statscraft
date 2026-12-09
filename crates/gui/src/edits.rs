//! What the Data View and Variable View show, and the syntax an edit in them becomes.

use crate::i18n::{t, t_args};
use crate::syntax_text::{number, quote, value};
use statscraft_data::{Measure, MissingValues, Value, Values, Variable};
use statscraft_engine::{Currencies, format_value, format_value_decimal};

/// The leading letters of a format, upper case: "DATE11" as "DATE".
fn format_keyword(format: &str) -> String {
    format
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect::<String>()
        .to_ascii_uppercase()
}

/// Whether a format takes a typed date (true) or date and time (false) as yyyy-mm-dd and
/// hh:mm:ss; None for other formats. The formats that show a part of a date (month and year,
/// quarter) take a whole date too.
fn date_kind(format: &str) -> Option<bool> {
    match format_keyword(format).as_str() {
        "DATE" | "ADATE" | "EDATE" | "SDATE" | "JDATE" | "QYR" | "MOYR" | "WKYR" => Some(true),
        "DATETIME" | "YMDHMS" => Some(false),
        _ => None,
    }
}

/// A format that shows a length of time and is typed as one.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Duration {
    /// TIME: hh:mm:ss, the hours as many as there are.
    Clock,
    /// MTIME: mm:ss, the minutes as many as there are.
    Minutes,
    /// DTIME: d hh:mm:ss.
    Days,
}

fn duration_kind(format: &str) -> Option<Duration> {
    match format_keyword(format).as_str() {
        "TIME" => Some(Duration::Clock),
        "MTIME" => Some(Duration::Minutes),
        "DTIME" => Some(Duration::Days),
        _ => None,
    }
}

/// A length of time in seconds as the editor shows it: `01:02:03`, `-00:10`, `1 02:03:04`,
/// with the seconds' fraction as the number gives it. None for a value too large to split.
fn duration_text(v: f64, kind: Duration, comma: bool) -> Option<String> {
    if !v.is_finite() || v.abs() >= 1e15 {
        return None;
    }
    let text = number(v.abs());
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let whole: u64 = whole.parse().ok()?;
    let seconds = whole % 60;
    let seconds = match fraction.is_empty() {
        true => format!("{seconds:02}"),
        false => format!("{seconds:02}{}{fraction}", if comma { ',' } else { '.' }),
    };
    let sign = if v < 0.0 { "-" } else { "" };
    Some(match kind {
        Duration::Clock => format!("{sign}{:02}:{:02}:{seconds}", whole / 3600, whole / 60 % 60),
        Duration::Minutes => format!("{sign}{:02}:{seconds}", whole / 60),
        Duration::Days => format!(
            "{sign}{} {:02}:{:02}:{seconds}",
            whole / 86_400,
            whole / 3600 % 24,
            whole / 60 % 60
        ),
    })
}

/// The seconds a typed length of time stands for, as a number literal; None when the text is
/// not one (so it may be seconds). Two parts are hours and minutes, except for MTIME where
/// they are minutes and seconds; DTIME may start with the days and a blank. The fraction of
/// the seconds is kept as typed, so the number is the one the digits name.
fn duration_literal(text: &str, kind: Duration, comma: bool) -> Result<Option<String>, String> {
    let bad = || {
        let form = match kind {
            Duration::Clock => "hh:mm:ss",
            Duration::Minutes => "mm:ss",
            Duration::Days => "d hh:mm:ss",
        };
        t_args(
            "core-not-a-time",
            &[("text", format!("{text:?}").into()), ("form", form.into())],
        )
    };
    let text = text.trim();
    if !text.contains(':') {
        return Ok(None);
    }
    let (negative, text) = match text.strip_prefix('-') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, text),
    };
    let (days, clock) = match (kind, text.split_once(' ')) {
        (Duration::Days, Some((days, rest))) => (days, rest.trim_start()),
        _ => ("0", text),
    };
    let whole = |part: &str| -> Result<u64, String> {
        match !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) {
            true => part.parse().map_err(|_| bad()),
            false => Err(bad()),
        }
    };
    let parts: Vec<&str> = clock.split(':').collect();
    let (hours, minutes, seconds) = match (parts.len(), kind) {
        (3, _) => (parts[0], parts[1], parts[2]),
        (2, Duration::Minutes) => ("0", parts[0], parts[1]),
        (2, _) => (parts[0], parts[1], "0"),
        _ => return Err(bad()),
    };
    let mark = if comma { ',' } else { '.' };
    let other = if comma { '.' } else { ',' };
    if seconds.contains(other) {
        return Err(bad());
    }
    let (second, fraction) = seconds.split_once(mark).unwrap_or((seconds, ""));
    if seconds.contains(mark) && fraction.is_empty() {
        return Err(bad());
    }
    if !fraction.is_empty() && !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad());
    }
    let (days, hours, minutes, second) =
        (whole(days)?, whole(hours)?, whole(minutes)?, whole(second)?);
    let minutes_free = kind == Duration::Minutes && parts.len() == 2;
    if second >= 60 || (minutes >= 60 && !minutes_free) || (kind == Duration::Days && hours >= 24) {
        return Err(bad());
    }
    let total = u128::from(days) * 86_400
        + u128::from(hours) * 3600
        + u128::from(minutes) * 60
        + u128::from(second);
    if total >= 1_000_000_000_000_000 {
        return Err(bad());
    }
    let sign = if negative { "-" } else { "" };
    Ok(Some(match fraction.is_empty() {
        true => format!("{sign}{total}"),
        false => format!("{sign}{total}.{fraction}"),
    }))
}

/// A number shown in its variable's format; a custom currency with the session's SET CCA to
/// CCE specification, and with `comma` (SET DECIMAL=COMMA) a comma where the formats that take
/// the setting's mark show a period.
pub fn number_text(v: f64, format: &str, currencies: &Currencies, comma: bool) -> String {
    format_value_decimal(v, &currencies.resolve(format), true, comma)
}

fn label_of<'a>(variable: &Variable<'a>, value: &Value) -> Option<&'a str> {
    variable
        .value_labels()
        .iter()
        .find(|(v, _)| v == value)
        .map(|(_, label)| label.as_str())
}

/// A cell of the Data View; `case` counts from 0. System-missing shows as an empty cell.
pub fn cell_text(
    variable: &Variable,
    case: usize,
    labels: bool,
    currencies: &Currencies,
    comma: bool,
) -> String {
    match variable.values() {
        Values::Numeric(values) => match values.get(case) {
            None => String::new(),
            Some(v) => match labels
                .then(|| label_of(variable, &Value::Number(v)))
                .flatten()
            {
                Some(label) => label.to_string(),
                None => number_text(v, variable.format(), currencies, comma),
            },
        },
        Values::String(values) => {
            let text = values.get(case);
            match labels
                .then(|| label_of(variable, &Value::String(text.to_string())))
                .flatten()
            {
                Some(label) => label.to_string(),
                None => text.to_string(),
            }
        }
    }
}

/// What the cell editor starts with: the full value, not rounded to the display format, with a
/// comma for the decimal mark under SET DECIMAL=COMMA.
pub fn edit_text(variable: &Variable, case: usize, comma: bool) -> String {
    match variable.values() {
        Values::Numeric(values) => match values.get(case) {
            None => String::new(),
            Some(v) => edit_number_text(variable, v, comma),
        },
        Values::String(values) => values.get(case).to_string(),
    }
}

/// A number as the cell editor of `variable` takes it: a date or a length of time in its own
/// form, otherwise the number with a comma for the decimal mark under SET DECIMAL=COMMA.
pub fn edit_number_text(variable: &Variable, v: f64, comma: bool) -> String {
    match date_kind(variable.format()) {
        // the form the editor reads back: yyyy-mm-dd, with hh:mm:ss for a date and time
        Some(date_only) => {
            let text = format_value(v, "YMDHMS19", true);
            let cut = if date_only { 10 } else { text.len() };
            text.get(..cut).unwrap_or(&text).to_string()
        }
        None => {
            match duration_kind(variable.format()).and_then(|kind| duration_text(v, kind, comma)) {
                Some(text) => text,
                None if comma => number(v).replace('.', ","),
                None => number(v),
            }
        }
    }
}

/// yyyy-mm-dd, optionally followed by hh:mm or hh:mm:ss, as an expression.
fn date_expression(text: &str) -> Result<String, String> {
    let bad = || t_args("core-not-a-date", &[("text", format!("{text:?}").into())]);
    let (date, time) = text.split_once(' ').unwrap_or((text, ""));
    let parts: Vec<i64> = date
        .split('-')
        .map(|p| p.parse().map_err(|_| bad()))
        .collect::<Result<_, _>>()?;
    let [year, month, day] = parts[..] else {
        return Err(bad());
    };
    // a day the month does not have would roll over into the next month without a word
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=12).contains(&month) || !(1..=last).contains(&day) || year < 1583 {
        return Err(bad());
    }
    let mut expression = format!("DATE.DMY({day}, {month}, {year})");
    let time = time.trim();
    if !time.is_empty() {
        let parts: Vec<u32> = time
            .split(':')
            .map(|p| p.parse().map_err(|_| bad()))
            .collect::<Result<_, _>>()?;
        let seconds = match parts[..] {
            [h, m] if h < 24 && m < 60 => h * 3600 + m * 60,
            [h, m, s] if h < 24 && m < 60 && s < 60 => h * 3600 + m * 60 + s,
            _ => return Err(bad()),
        };
        expression.push_str(&format!(" + {seconds}"));
    }
    Ok(expression)
}

/// A number written with thousands marks (1,234,567 or 1.234.567,5 under a decimal comma): the
/// same number as a plain literal, and whether the marks are ambiguous. The marks must stand
/// in groups of three after one to three leading digits. A single mark with no decimal mark
/// after it ("1,234") reads as a thousands mark or as a decimal comma, so it is flagged and
/// the caller refuses it rather than guess. None when the text has no such marks.
fn group_marks(text: &str, comma: bool) -> Option<(String, bool)> {
    let (group, decimal) = if comma { ('.', ',') } else { (',', '.') };
    let (sign, unsigned) = match text.strip_prefix(['-', '+']) {
        Some(rest) => (&text[..1], rest),
        None => ("", text),
    };
    let (whole, fraction) = match unsigned.split_once(decimal) {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (unsigned, None),
    };
    let mut parts = whole.split(group);
    let first = parts.next()?;
    let rest: Vec<&str> = parts.collect();
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if rest.is_empty()
        || !(1..=3).contains(&first.len())
        || !digits(first)
        || !rest.iter().all(|g| g.len() == 3 && digits(g))
    {
        return None;
    }
    let fraction = fraction.map(|f| format!(".{f}")).unwrap_or_default();
    let ambiguous = rest.len() == 1 && fraction.is_empty();
    Some((
        format!("{sign}{first}{}{fraction}", rest.concat()),
        ambiguous,
    ))
}

/// A number typed into a cell, as the literal the syntax takes. Under SET DECIMAL=COMMA the
/// mark is the comma and a period is refused, as the F format reads it.
fn typed_number(text: &str, comma: bool) -> Result<String, String> {
    let text = text.trim();
    match group_marks(text, comma) {
        Some((plain, false)) => {
            return value(&plain, false)
                .map_err(|_| t_args("core-not-number", &[("text", format!("{text:?}").into())]));
        }
        Some((_, true)) if !comma => {
            return Err(t_args(
                "core-not-number-group",
                &[("text", format!("{text:?}").into())],
            ));
        }
        _ => {}
    }
    if !comma {
        return value(text, false);
    }
    if text.contains('.') {
        return Err(t_args(
            "core-not-number-comma",
            &[("text", format!("{text:?}").into())],
        ));
    }
    value(&text.replace(',', "."), false)
        .map_err(|_| t_args("core-not-number", &[("text", format!("{text:?}").into())]))
}

/// A number typed into a numeric cell, or else the text of a value label of the variable (any
/// case, spaces at the ends left out) as the code it labels: a number is a number even when a
/// label reads the same, and a text that is the label of two values, or of none, is refused.
fn typed_or_labelled(variable: &Variable, text: &str, comma: bool) -> Result<String, String> {
    let error = match typed_number(text, comma) {
        Ok(number) => return Ok(number),
        Err(error) => error,
    };
    let labels = variable.value_labels();
    if labels.is_empty() {
        return Err(error);
    }
    let wanted = text.trim().to_lowercase();
    let mut codes = labels
        .iter()
        .filter(|(_, label)| label.trim().to_lowercase() == wanted)
        .filter_map(|(code, _)| match code {
            Value::Number(code) => Some(*code),
            Value::String(_) => None,
        });
    match (codes.next(), codes.next()) {
        (Some(code), None) => Ok(number(code)),
        (Some(_), Some(_)) => Err(t_args(
            "core-label-of-many",
            &[
                ("text", format!("{text:?}").into()),
                ("variable", variable.name().into()),
            ],
        )),
        _ => Err(t_args(
            "core-not-number-or-label",
            &[
                ("text", format!("{text:?}").into()),
                ("variable", variable.name().into()),
            ],
        )),
    }
}

/// The syntax that sets one cell: `case` counts from 0, `$CASENUM` from 1. An empty numeric
/// cell becomes system-missing. With `comma` a number is typed with a decimal comma.
pub fn cell_edit(
    variable: &Variable,
    case: usize,
    text: &str,
    comma: bool,
) -> Result<String, String> {
    let trimmed = text.trim();
    let new = if variable.is_string() {
        quote(text)
    } else if trimmed.is_empty() {
        "$SYSMIS".to_string()
    } else if date_kind(variable.format()).is_some() {
        // seconds typed as a number, or a date
        typed_number(trimmed, comma).or_else(|_| date_expression(trimmed))?
    } else if let Some(kind) = duration_kind(variable.format()) {
        // seconds typed as a number, or a length of time
        match duration_literal(trimmed, kind, comma)? {
            Some(literal) => literal,
            None => typed_number(trimmed, comma)?,
        }
    } else {
        typed_or_labelled(variable, trimmed, comma)?
    };
    Ok(format!(
        "IF ($CASENUM = {}) {} = {new}.",
        case + 1,
        variable.name()
    ))
}

/// Tab-separated text as rows of fields, the way a spreadsheet copies cells: a field in double
/// quotes may hold tabs, line breaks and doubled quotes, a carriage return before a line break is
/// no part of the field, and the line break that ends the last line makes no empty row.
pub fn parse_pasted(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    // a quote opened in the field, so that an empty one in quotes is a field too
    let mut opened = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                '"' => quoted = false,
                c => field.push(c),
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => {
                quoted = true;
                opened = true;
            }
            '\t' => {
                row.push(std::mem::take(&mut field));
                opened = false;
            }
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                opened = false;
            }
            c => field.push(c),
        }
    }
    if opened || !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// The most cells one paste takes, and the time they may take, in nanoseconds: 12 seconds. A cell
/// is one command, some 20 microseconds as measured (40 here); the first change of a column in a
/// run copies it, as Undo keeps the data from before (about 1.5 nanoseconds a case for a number,
/// 16 for a string), and the cells after it change it in place. A case that the paste adds
/// copies each column's bitmap of missing values, about 0.015 nanoseconds a case and variable.
pub const PASTE_CAP: usize = 200_000;
pub(crate) const PASTE_BUDGET_NS: u64 = 12_000_000_000;
const CELL_NS: u64 = 40_000;
const NUMBER_CASE_NS: u64 = 2;
const STRING_CASE_NS: u64 = 20;
/// Per added case, a case count times the variables over this, in nanoseconds.
const ADDED_CASE_DIVISOR: u64 = 40;

/// The time in nanoseconds the engine takes for a paste of `rows` rows of `width` columns whose
/// first cell is at (`row`, `column`).
fn paste_cost(
    data: &statscraft_data::Dataset,
    column: usize,
    row: usize,
    rows: usize,
    width: usize,
) -> u64 {
    let (cases, variables) = (data.case_count() as u64, data.variable_count());
    let cases_after = cases.max((row + rows) as u64);
    let added = cases_after - cases;
    let copy = |variable: usize| match data.variable_at(variable).is_string() {
        true => STRING_CASE_NS,
        false => NUMBER_CASE_NS,
    };
    // each cell is a command, and so is each added case, which also grows each column
    let cells = (rows * width) as u64;
    let grown = CELL_NS + cases_after / ADDED_CASE_DIVISOR * variables as u64;
    let mut cost = CELL_NS
        .saturating_mul(cells)
        .saturating_add(added.saturating_mul(grown));
    // the first change of a column in a run copies it: every column when a case is added, and
    // the columns that get a cell
    if added > 0 {
        let copies: u64 = (0..variables).map(copy).sum();
        cost = cost.saturating_add(copies.saturating_mul(cases_after));
    }
    let copies: u64 = (column..column + width).map(copy).sum();
    cost.saturating_add(copies.saturating_mul(cases_after))
}

/// Why a paste of `cells` cells that takes `cost` nanoseconds is refused, or None, when a paste
/// may take `budget` nanoseconds (the program's is `PASTE_BUDGET_NS`; a test may use a small
/// one). `floor` is the cost of pasting one cell at the same place: what the file costs before
/// any cell. The cost grows with the cells by a constant and parts that do not fall, so the line
/// from one cell to all of them lies above it, and the number of cells on that line at the
/// budget fits.
pub(crate) fn refusal(cells: usize, cost: u64, floor: u64, budget: u64) -> Option<String> {
    if cells <= PASTE_CAP && cost <= budget {
        return None;
    }
    if floor > budget {
        return Some(t_args(
            "core-paste-file-too-large",
            &[("seconds", (budget / 1_000_000_000).into())],
        ));
    }
    let by_time = match cost > budget {
        true => {
            let more = cells.max(1) as u128 - 1;
            1 + more * u128::from(budget - floor) / u128::from(cost - floor)
        }
        false => cells as u128,
    };
    let most = by_time.min(PASTE_CAP as u128);
    Some(t_args(
        "core-paste-too-many",
        &[("most", most.to_string().into()), ("cells", cells.into())],
    ))
}

/// What a paste does: the syntax, and the block of cells it fills (rows from the first one,
/// columns from the first one).
pub struct Pasted {
    pub syntax: String,
    pub rows: usize,
    pub columns: usize,
}

/// The syntax that pastes tab-separated `text` with its first cell at (`row`, `column`), both from
/// 0; a `row` after the last case starts new cases. Each cell is typed as the cell editor takes
/// it (`cell_edit`), and one cell that does not fit its variable refuses the whole paste, so
/// that it is one step to undo or nothing. A row with fewer fields than the others leaves the
/// cells after its last field as they are. The names of the variables on a first line, as the
/// window's Copy puts them, are no data.
pub fn paste_cells(
    data: &statscraft_data::Dataset,
    at: (usize, usize),
    text: &str,
    comma: bool,
) -> Result<Pasted, String> {
    paste_cells_within(data, at, text, comma, PASTE_BUDGET_NS)
}

/// As `paste_cells`, with `strip_header` telling that the first line is a copied header row
/// (for example from this window's own Copy over a wide selection).
pub fn paste_cells_with_header(
    data: &statscraft_data::Dataset,
    at: (usize, usize),
    text: &str,
    comma: bool,
    strip_header: bool,
) -> Result<Pasted, String> {
    paste_cells_inner(data, at, text, comma, PASTE_BUDGET_NS, strip_header)
}

/// `paste_cells` with the time a paste may take given in nanoseconds (for a test with a small
/// one); the program's own pastes use `PASTE_BUDGET_NS`.
pub(crate) fn paste_cells_within(
    data: &statscraft_data::Dataset,
    at: (usize, usize),
    text: &str,
    comma: bool,
    budget: u64,
) -> Result<Pasted, String> {
    paste_cells_inner(data, at, text, comma, budget, false)
}

fn paste_cells_inner(
    data: &statscraft_data::Dataset,
    (row, column): (usize, usize),
    text: &str,
    comma: bool,
    budget: u64,
    strip_header: bool,
) -> Result<Pasted, String> {
    let mut rows = parse_pasted(text);
    let variables = data.variable_count();
    if rows.is_empty() || column >= variables {
        return Err(t("core-paste-nothing").into());
    }
    let named = |c: usize| data.variable_at(column + c).name().to_string();
    let fits_columns = rows[0].len() <= variables - column;
    let matches_target = fits_columns && rows[0].iter().enumerate().all(|(c, f)| *f == named(c));
    let copied_other_variables = fits_columns
        && rows[0]
            .iter()
            .all(|f| !f.is_empty() && data.variable_index(f).is_some())
        && rows[0].iter().enumerate().any(|(c, f)| {
            let v = data.variable_at(column + c);
            !v.is_string() && cell_edit(&v, row, f, comma).is_err()
        });
    if rows.len() > 1 && (strip_header || matches_target || copied_other_variables) {
        rows.remove(0);
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    if column + width > variables {
        return Err(t_args(
            "core-paste-columns",
            &[
                ("width", width.into()),
                ("left", (variables - column).into()),
                ("first", named(0).into()),
            ],
        ));
    }
    let cases = data.case_count();
    if row > cases {
        return Err(t("core-paste-where").into());
    }
    let cells = rows.len().saturating_mul(width);
    let cost = paste_cost(data, column, row, rows.len(), width);
    let floor = paste_cost(data, column, row, 1, 1);
    if let Some(message) = refusal(cells, cost, floor, budget) {
        return Err(message);
    }
    let mut lines = vec!["ADD CASE.".to_string(); (row + rows.len()).saturating_sub(cases)];
    for (r, fields) in rows.iter().enumerate() {
        for (c, field) in fields.iter().enumerate() {
            let variable = data.variable_at(column + c);
            let line = cell_edit(&variable, row + r, field, comma).map_err(|message| {
                t_args(
                    "core-paste-row-variable",
                    &[
                        ("row", (r + 1).into()),
                        ("variable", variable.name().into()),
                        ("message", message.into()),
                    ],
                )
            })?;
            lines.push(line);
        }
    }
    Ok(Pasted {
        syntax: lines.join("\n"),
        rows: rows.len(),
        columns: width,
    })
}

/// The syntax that clears the cells of the cases `first` to `last` (from 0) of `variables`:
/// a number becomes system-missing, a string blank. One line per variable.
pub fn clear_cells(variables: &[Variable], first: usize, last: usize) -> String {
    let condition = match first == last {
        true => format!("$CASENUM = {}", first + 1),
        false => format!("RANGE($CASENUM, {}, {})", first + 1, last + 1),
    };
    let line = |v: &Variable| {
        let empty = if v.is_string() { "''" } else { "$SYSMIS" };
        format!("IF ({condition}) {} = {empty}.", v.name())
    };
    variables.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// The columns of the Variable View.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Name,
    Type,
    Format,
    Width,
    Decimals,
    Label,
    Values,
    Missing,
    /// The display width: how many characters wide the Data View shows the variable.
    Columns,
    Align,
    Measure,
    Role,
}

impl Field {
    pub const ALL: [Field; 12] = [
        Field::Name,
        Field::Type,
        Field::Format,
        Field::Width,
        Field::Decimals,
        Field::Label,
        Field::Values,
        Field::Missing,
        Field::Columns,
        Field::Align,
        Field::Measure,
        Field::Role,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Field::Name => t("data-field-name"),
            Field::Type => t("data-field-type"),
            Field::Format => t("data-format"),
            Field::Width => t("data-width"),
            Field::Decimals => t("data-decimals"),
            Field::Label => t("data-label"),
            Field::Values => t("data-field-values"),
            Field::Missing => t("data-field-missing"),
            Field::Columns => t("data-field-columns"),
            Field::Align => t("data-field-align"),
            Field::Measure => t("data-field-measure"),
            Field::Role => t("data-field-role"),
        }
    }

    /// The values a field chosen from a list can take, as shown.
    pub fn choices(self) -> Option<&'static [&'static str]> {
        match self {
            Field::Align => Some(&ALIGNMENTS),
            Field::Measure => Some(&["Nominal", "Ordinal", "Scale"]),
            Field::Role => Some(&ROLES),
            _ => None,
        }
    }

    /// The type cannot change yet, and neither can the width of a string variable.
    pub fn editable(self, string: bool) -> bool {
        match self {
            Field::Type => false,
            Field::Width | Field::Decimals => !string,
            _ => true,
        }
    }
}

/// "F8.2" as ("F", 8, 2).
fn split_format(format: &str) -> (String, usize, usize) {
    let letters = format
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(format.len());
    let (kind, size) = format.split_at(letters);
    let (width, decimals) = size.split_once('.').unwrap_or((size, "0"));
    (
        kind.to_ascii_uppercase(),
        width.parse().unwrap_or(0),
        decimals.parse().unwrap_or(0),
    )
}

/// A number as the Variables tab shows it: a comma for the decimal mark under SET DECIMAL=COMMA.
fn shown(v: f64, comma: bool) -> String {
    match comma {
        true => number(v).replace('.', ","),
        false => number(v),
    }
}

/// What separates the items of a list of missing values: a comma, or a semicolon under a
/// decimal comma, where the comma is part of the numbers.
fn list_mark(comma: bool) -> &'static str {
    match comma {
        true => "; ",
        false => ", ",
    }
}

fn bound_text(v: f64, comma: bool) -> String {
    if v == f64::MIN {
        "LO".into()
    } else if v == f64::MAX {
        "HI".into()
    } else {
        shown(v, comma)
    }
}

const ALIGNMENTS: [&str; 3] = ["Left", "Right", "Center"];
const ROLES: [&str; 6] = ["Input", "Target", "Both", "None", "Partition", "Split"];

/// "left" as "Left".
fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// A Variable View value as the window shows it: the words of Type, Align, Measure and Role in
/// the window's language. The cell editor and the syntax keep the English words.
pub fn shown_field(field: Field, text: String) -> String {
    let shown = match (field, text.as_str()) {
        (Field::Type, "String") => t("core-type-string"),
        (Field::Type, "Date") => t("core-type-date"),
        (Field::Type, "Numeric") => t("core-type-numeric"),
        (Field::Align, "Left") => t("core-align-left"),
        (Field::Align, "Right") => t("core-align-right"),
        (Field::Align, "Center") => t("core-align-center"),
        (Field::Measure, "Nominal") => t("core-measure-nominal"),
        (Field::Measure, "Ordinal") => t("core-measure-ordinal"),
        (Field::Measure, "Scale") => t("core-measure-scale"),
        (Field::Role, "Input") => t("core-role-input"),
        (Field::Role, "Target") => t("core-role-target"),
        (Field::Role, "Both") => t("core-role-both"),
        (Field::Role, "None") => t("core-role-none"),
        (Field::Role, "Partition") => t("core-role-partition"),
        (Field::Role, "Split") => t("core-role-split"),
        _ => return text,
    };
    shown.to_string()
}

fn measure_name(measure: Measure) -> &'static str {
    match measure {
        Measure::Unknown => "",
        Measure::Nominal => "Nominal",
        Measure::Ordinal => "Ordinal",
        Measure::Scale => "Scale",
    }
}

/// The text of one Variable View cell. Value labels and missing values are written the way the
/// editor reads them back: `1 = Yes; 2 = No` and `98, 99` or `LO THRU -1, 999`.
pub fn field_text(variable: &Variable, field: Field, comma: bool) -> String {
    let (_, width, decimals) = split_format(variable.format());
    match field {
        Field::Name => variable.name().to_string(),
        Field::Type => match variable.is_string() {
            true => "String",
            false if shows_date(variable.format()) => "Date",
            false => "Numeric",
        }
        .into(),
        Field::Format => variable.format().to_string(),
        Field::Width => variable.string_width().unwrap_or(width).to_string(),
        Field::Decimals => decimals.to_string(),
        Field::Label => variable.label().unwrap_or("").to_string(),
        Field::Values => variable
            .value_labels()
            .iter()
            .map(|(v, label)| match v {
                Value::Number(n) => format!("{} = {label}", shown(*n, comma)),
                Value::String(s) => format!("{s} = {label}"),
            })
            .collect::<Vec<_>>()
            .join("; "),
        Field::Missing => match variable.missing_values() {
            MissingValues::None => String::new(),
            MissingValues::Numbers(values) => values
                .iter()
                .map(|v| shown(*v, comma))
                .collect::<Vec<_>>()
                .join(list_mark(comma)),
            MissingValues::Range { low, high, extra } => {
                let mut text = format!(
                    "{} THRU {}",
                    bound_text(*low, comma),
                    bound_text(*high, comma)
                );
                if let Some(extra) = extra {
                    text.push_str(&format!("{}{}", list_mark(comma), shown(*extra, comma)));
                }
                text
            }
            MissingValues::Strings(values) => values.join(list_mark(comma)),
        },
        Field::Columns => variable
            .display_width()
            .map_or_else(String::new, |w| w.to_string()),
        // without a setting in the file: numbers to the right, strings to the left, all input
        Field::Align => capitalized(variable.alignment().unwrap_or(if variable.is_string() {
            "left"
        } else {
            "right"
        })),
        Field::Measure => measure_name(variable.measure()).into(),
        Field::Role => capitalized(variable.role().unwrap_or("input")),
    }
}

fn missing_item(item: &str, comma: bool) -> Result<String, String> {
    let bound = |text: &str| match text.trim().to_ascii_uppercase().as_str() {
        "LO" | "LOWEST" => Ok("LOWEST".to_string()),
        "HI" | "HIGHEST" => Ok("HIGHEST".to_string()),
        _ => typed_number(text, comma),
    };
    let upper = item.to_ascii_uppercase();
    match upper.find(" THRU ") {
        Some(at) => Ok(format!(
            "{} THRU {}",
            bound(&item[..at])?,
            bound(&item[at + 6..])?
        )),
        None => typed_number(item, comma),
    }
}

/// A display format the Type and Format dialog offers: keyword, label, the narrowest and
/// widest width, and whether it takes decimals.
pub struct FormatKind {
    pub keyword: &'static str,
    pub label: &'static str,
    pub min: usize,
    pub max: usize,
    pub decimals: bool,
}

const fn kind(
    keyword: &'static str,
    label: &'static str,
    min: usize,
    decimals: bool,
) -> FormatKind {
    FormatKind {
        keyword,
        label,
        min,
        max: 40,
        decimals,
    }
}

/// The formats of the dialog: numbers, dates and times, and strings (last). The narrowest
/// widths are those a format needs to show its values.
pub const FORMAT_KINDS: [FormatKind; 23] = [
    kind("F", "core-format-numeric", 1, true),
    kind("COMMA", "core-format-comma", 1, true),
    kind("DOT", "core-format-dot", 1, true),
    kind("DOLLAR", "core-format-dollar", 2, true),
    kind("PCT", "core-format-percent", 1, true),
    kind("E", "core-format-scientific", 6, true),
    kind("N", "core-format-leading-zeros", 1, false),
    kind("DATE", "core-format-date", 9, false),
    kind("ADATE", "core-format-adate", 8, false),
    kind("EDATE", "core-format-edate", 8, false),
    kind("SDATE", "core-format-sdate", 8, false),
    kind("JDATE", "core-format-jdate", 5, false),
    kind("QYR", "core-format-qyr", 6, false),
    kind("MOYR", "core-format-moyr", 6, false),
    kind("WKYR", "core-format-wkyr", 8, false),
    kind("WKDAY", "core-format-wkday", 2, false),
    kind("MONTH", "core-format-month", 3, false),
    kind("DATETIME", "core-format-datetime", 17, true),
    kind("YMDHMS", "core-format-ymdhms", 16, false),
    kind("TIME", "core-format-time", 5, true),
    kind("MTIME", "core-format-mtime", 5, true),
    kind("DTIME", "core-format-dtime", 8, false),
    FormatKind {
        keyword: "A",
        label: "core-format-string",
        min: 1,
        max: 32_767,
        decimals: false,
    },
];

/// The index of the string format in `FORMAT_KINDS`.
const STRING_KIND: usize = FORMAT_KINDS.len() - 1;

/// Whether a format shows a date or a time, so its values are typed in quotes.
pub(crate) fn shows_date(format: &str) -> bool {
    date_kind(format).is_some() || is_time(format)
}

/// Whether a format shows a date, a time or a part of one: the formats from DATE to DTIME.
fn is_time(format: &str) -> bool {
    let (keyword, ..) = split_format(format);
    FORMAT_KINDS[7..STRING_KIND]
        .iter()
        .any(|k| k.keyword == keyword)
}

/// Why `width` and `decimals` do not make a format of this kind, if they do not.
fn check_format(kind: &FormatKind, width: usize, decimals: usize) -> Result<(), String> {
    if width < kind.min || width > kind.max {
        return Err(t_args(
            "core-width-range",
            &[
                ("format", t(kind.label).into()),
                ("min", kind.min.into()),
                ("max", kind.max.into()),
            ],
        ));
    }
    if decimals > 0 && !kind.decimals {
        return Err(t_args(
            "core-no-decimals",
            &[("format", t(kind.label).into())],
        ));
    }
    if decimals > 16 || (decimals > 0 && decimals >= width) {
        return Err(t("core-decimals-range").into());
    }
    Ok(())
}

/// Checks a format written as text, such as F8.2, when the dialog offers its kind; the others
/// are left to the command.
fn check_text_format(format: &str) -> Result<(), String> {
    let (keyword, width, decimals) = split_format(format);
    match FORMAT_KINDS.iter().find(|k| k.keyword == keyword) {
        Some(kind) => check_format(kind, width, decimals),
        None => Ok(()),
    }
}

/// The Type and Format dialog of one variable.
#[derive(Clone, Debug, PartialEq)]
pub struct FormatChoice {
    pub name: String,
    /// The variable is a string now.
    pub string: bool,
    /// Its format now, such as F8.2.
    pub current: String,
    /// Index into `FORMAT_KINDS`.
    pub kind: usize,
    pub width: String,
    pub decimals: String,
}

impl FormatChoice {
    /// The dialog as it opens, showing the variable's format. A format the dialog does not
    /// offer shows as Numeric.
    pub fn of(variable: &Variable) -> Self {
        let (keyword, width, decimals) = split_format(variable.format());
        let kind = FORMAT_KINDS
            .iter()
            .position(|k| k.keyword == keyword)
            .unwrap_or(if variable.is_string() { STRING_KIND } else { 0 });
        let width = variable.string_width().unwrap_or(width);
        Self {
            name: variable.name().to_string(),
            string: variable.is_string(),
            current: variable.format().to_string(),
            kind,
            width: width.to_string(),
            decimals: decimals.to_string(),
        }
    }

    /// After another format is chosen: the width within its limits, no decimals where it takes
    /// none.
    pub fn fit(&mut self) {
        let kind = &FORMAT_KINDS[self.kind];
        let width = self.width.trim().parse().unwrap_or(kind.min);
        self.width = width.clamp(kind.min, kind.max).to_string();
        if !kind.decimals {
            self.decimals = "0".into();
        }
    }

    /// Whether the choice changes the variable's type, which drops its value labels and
    /// missing values.
    pub fn changes_type(&self) -> bool {
        self.string != (self.kind == STRING_KIND)
    }

    /// FORMATS for another numeric format, ALTER TYPE for a new type or string width.
    pub fn syntax(&self) -> Result<String, String> {
        let kind = &FORMAT_KINDS[self.kind];
        let width: usize = self
            .width
            .trim()
            .parse()
            .map_err(|_| t("core-width-whole").to_string())?;
        let decimals: usize = match self.decimals.trim() {
            "" => 0,
            text => text
                .parse()
                .map_err(|_| t("core-decimals-whole").to_string())?,
        };
        check_format(kind, width, decimals)?;
        let format = match decimals {
            0 => format!("{}{width}", kind.keyword),
            d => format!("{}{width}.{d}", kind.keyword),
        };
        let name = &self.name;
        // F8 and F8.0 are the same format
        if split_format(&format) == split_format(&self.current) {
            return Err(t("core-format-unchanged").into());
        }
        if self.string && self.kind != STRING_KIND && !["F", "COMMA", "DOT"].contains(&kind.keyword)
        {
            return Err(t("core-string-to-number").into());
        }
        Ok(if self.string || self.kind == STRING_KIND {
            format!("ALTER TYPE {name} ({format}) /PRINT=NONE.")
        } else {
            format!("FORMATS {name} ({format}).")
        })
    }
}

/// Lines of `code<separator>label` pasted at once. The separator is the first of tab,
/// semicolon, equals sign and comma that the text holds; a line splits at its first separator.
/// Empty lines are left out.
/// Under a decimal comma the comma is no separator, as it is part of the codes.
pub fn parse_labels(text: &str, comma: bool) -> Result<Vec<(String, String)>, String> {
    let separators: &[char] = match comma {
        true => &['\t', ';', '='],
        false => &['\t', ';', '=', ','],
    };
    let separator = separators
        .iter()
        .copied()
        .find(|s| text.contains(*s))
        .ok_or(match comma {
            true => t("core-no-separator-comma"),
            false => t("core-no-separator"),
        })?;
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            line.split_once(separator)
                .map(|(code, label)| (code.trim().to_string(), label.trim().to_string()))
                .ok_or_else(|| {
                    t_args(
                        "core-line-no-separator",
                        &[
                            ("line", format!("{line:?}").into()),
                            ("separator", separator_name(separator).into()),
                        ],
                    )
                })
        })
        .collect()
}

fn separator_name(separator: char) -> &'static str {
    match separator {
        '\t' => t("core-tab-lower"),
        ';' => t("core-semicolon-lower"),
        '=' => t("core-equals-sign"),
        _ => t("core-comma-lower"),
    }
}

/// The value labels dialog: codes and labels one by one, or many pasted at once.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelsEditor {
    /// The variable the dialog opened on.
    pub name: String,
    pub string: bool,
    /// The other selected variables of the same type, which can get the same labels.
    pub others: Vec<String>,
    pub apply_to_others: bool,
    /// Code and label as typed.
    pub pairs: Vec<(String, String)>,
    original: Vec<(String, String)>,
    /// Pasting many at once instead of the list.
    pub quick: bool,
    pub pasted: String,
    /// SET DECIMAL=COMMA: the codes are typed with a decimal comma.
    comma: bool,
    /// With pasting: the pasted list becomes the whole set (VALUE LABELS) instead of adding
    /// and changing codes (ADD VALUE LABELS).
    pub replace: bool,
}

impl LabelsEditor {
    pub fn of(variable: &Variable, others: Vec<String>, comma: bool) -> Self {
        let pairs: Vec<(String, String)> = variable
            .value_labels()
            .iter()
            .map(|(v, label)| {
                let code = match v {
                    Value::Number(n) => shown(*n, comma),
                    Value::String(s) => s.trim_end().to_string(),
                };
                (code, label.clone())
            })
            .collect();
        Self {
            name: variable.name().to_string(),
            string: variable.is_string(),
            others,
            apply_to_others: false,
            original: pairs.clone(),
            pairs,
            quick: false,
            pasted: String::new(),
            comma,
            replace: false,
        }
    }

    pub fn syntax(&self) -> Result<String, String> {
        let mut names = vec![self.name.as_str()];
        if self.apply_to_others {
            names.extend(self.others.iter().map(String::as_str));
        }
        let names = names.join(" ");
        let (pairs, command) = if self.quick {
            let pairs = parse_labels(&self.pasted, self.comma)?;
            let command = if self.replace {
                "VALUE LABELS"
            } else {
                "ADD VALUE LABELS"
            };
            (pairs, command)
        } else {
            let pairs: Vec<(String, String)> = self
                .pairs
                .iter()
                .filter(|(code, label)| !code.trim().is_empty() || !label.trim().is_empty())
                .cloned()
                .collect();
            if pairs == self.original && !self.apply_to_others {
                return Err(t("core-labels-unchanged").into());
            }
            (pairs, "VALUE LABELS")
        };
        if pairs.is_empty() && command == "ADD VALUE LABELS" {
            return Err(t("core-paste-one").into());
        }
        let mut items = Vec::new();
        for (code, label) in &pairs {
            if code.trim().is_empty() {
                return Err(t_args(
                    "core-give-code",
                    &[("label", format!("{label:?}").into())],
                ));
            }
            let code = match self.string {
                true => quote(code.trim_end()),
                false => typed_number(code, self.comma)?,
            };
            items.push(format!("{code} {}", quote(label)));
        }
        Ok(match items.is_empty() {
            true => format!("{command} {names}."),
            false => format!("{command} {names}\n  {}.", items.join("\n  ")),
        })
    }
}

/// The missing values dialog: up to three values, or a range and one value more.
#[derive(Clone, Debug, PartialEq)]
pub struct MissingEditor {
    pub name: String,
    pub string: bool,
    pub others: Vec<String>,
    pub apply_to_others: bool,
    pub range: bool,
    pub values: [String; 3],
    pub low: String,
    pub high: String,
    pub extra: String,
    original: String,
    /// SET DECIMAL=COMMA: the numbers are typed with a decimal comma.
    comma: bool,
}

impl MissingEditor {
    pub fn of(variable: &Variable, others: Vec<String>, comma: bool) -> Self {
        let mut d = Self {
            name: variable.name().to_string(),
            string: variable.is_string(),
            others,
            apply_to_others: false,
            range: false,
            values: Default::default(),
            low: String::new(),
            high: String::new(),
            extra: String::new(),
            original: String::new(),
            comma,
        };
        match variable.missing_values() {
            MissingValues::None => {}
            MissingValues::Numbers(values) => {
                for (slot, v) in d.values.iter_mut().zip(values) {
                    *slot = shown(*v, comma);
                }
            }
            MissingValues::Strings(values) => {
                for (slot, v) in d.values.iter_mut().zip(values) {
                    *slot = v.trim_end().to_string();
                }
            }
            MissingValues::Range { low, high, extra } => {
                d.range = true;
                d.low = bound_text(*low, comma);
                d.high = bound_text(*high, comma);
                d.extra = extra.map(|v| shown(v, comma)).unwrap_or_default();
            }
        }
        d.original = d.items().unwrap_or_default();
        d
    }

    /// The list in parentheses.
    fn items(&self) -> Result<String, String> {
        let mut items = Vec::new();
        if self.range {
            if self.string {
                return Err(t("core-range-numeric").into());
            }
            match (self.low.trim(), self.high.trim()) {
                ("", "") => {}
                ("", _) | (_, "") => return Err(t("core-both-ends").into()),
                (low, high) => items.push(missing_item(&format!("{low} THRU {high}"), self.comma)?),
            }
            if !self.extra.trim().is_empty() {
                items.push(typed_number(&self.extra, self.comma)?);
            }
        } else {
            for v in self.values.iter().filter(|v| !v.trim().is_empty()) {
                items.push(match self.string {
                    true => quote(v.trim_end()),
                    false => missing_item(v, self.comma)?,
                });
            }
        }
        Ok(items.join(", "))
    }

    pub fn syntax(&self) -> Result<String, String> {
        let items = self.items()?;
        if items == self.original && !self.apply_to_others {
            return Err(t("core-missing-unchanged").into());
        }
        let mut names = vec![self.name.as_str()];
        if self.apply_to_others {
            names.extend(self.others.iter().map(String::as_str));
        }
        Ok(format!("MISSING VALUES {} ({items}).", names.join(" ")))
    }
}

/// Names for a question: `age`, `age and region`, `age, region and q1`, or for many the count
/// and the first few.
pub fn listed(names: &[String]) -> String {
    match names {
        [] => t("core-nothing").into(),
        [one] => one.clone(),
        [first @ .., last] if names.len() <= 6 => t_args(
            "core-listed-and",
            &[
                ("first", first.join(", ").into()),
                ("last", last.as_str().into()),
            ],
        ),
        _ => t_args(
            "core-listed-many",
            &[
                ("count", names.len().into()),
                ("first", names[..4].join(", ").into()),
            ],
        ),
    }
}

/// The syntax for a name typed in the empty row under the last variable of the Variable View:
/// a numeric variable, F8.2 as Insert variable gives, at the end of the dictionary.
pub fn new_variable(name: &str) -> Result<String, String> {
    match name.trim() {
        "" => Err(t("core-name-needed").into()),
        name => Ok(format!("NUMERIC {name} (F8.2).")),
    }
}

/// The syntax for an edit of a Variable View cell, or None when the text did not change.
pub fn field_edit(
    variable: &Variable,
    field: Field,
    text: &str,
    comma: bool,
) -> Result<Option<String>, String> {
    if text == field_text(variable, field, comma) {
        return Ok(None);
    }
    let name = variable.name();
    let string = variable.is_string();
    let (kind, width, decimals) = split_format(variable.format());
    let whole = |message: &str| {
        text.trim()
            .parse::<usize>()
            .map_err(|_| message.to_string())
    };
    let format = |width: usize, decimals: usize| {
        let text = match decimals {
            0 => format!("{kind}{width}"),
            _ => format!("{kind}{width}.{decimals}"),
        };
        check_text_format(&text)?;
        Ok::<_, String>(format!("FORMATS {name} ({text})."))
    };
    let syntax = match field {
        Field::Type => return Err(t("core-type-fixed").into()),
        Field::Name => {
            let new = text.trim();
            if new.is_empty() {
                return Err(t("core-needs-name").into());
            }
            format!("RENAME VARIABLES ({name} = {new}).")
        }
        Field::Format => {
            let format = text.trim().to_ascii_uppercase();
            let (new_kind, new_width, _) = split_format(&format);
            let valid = !new_kind.is_empty()
                && new_width > 0
                && format[new_kind.len()..]
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == '.');
            if !valid {
                return Err(t_args(
                    "core-not-a-format",
                    &[("text", format!("{text:?}").into())],
                ));
            }
            check_text_format(&format)?;
            format!("FORMATS {name} ({format}).")
        }
        Field::Width => format(whole(t("core-width-whole"))?, decimals)?,
        Field::Decimals => format(width, whole(t("core-decimal-count-whole"))?)?,
        Field::Label => format!("VARIABLE LABELS {name} {}.", quote(text.trim())),
        Field::Values => {
            // shortcut: a label cannot hold ";", which separates the pairs here; add a value
            // label dialog when someone needs one
            let mut pairs = Vec::new();
            for pair in text.split(';').map(str::trim).filter(|p| !p.is_empty()) {
                let (v, label) = pair.split_once('=').ok_or_else(|| {
                    t_args("core-pair-form", &[("pair", format!("{pair:?}").into())])
                })?;
                let code = match string {
                    true => value(v.trim(), true)?,
                    false => typed_number(v.trim(), comma)?,
                };
                pairs.push(format!("{code} {}", quote(label.trim())));
            }
            match pairs.is_empty() {
                true => format!("VALUE LABELS {name}."),
                false => format!("VALUE LABELS {name} {}.", pairs.join(" ")),
            }
        }
        Field::Missing => {
            let items = text
                .split(if comma { ';' } else { ',' })
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(|item| match string {
                    true => Ok(quote(item)),
                    false => missing_item(item, comma),
                })
                .collect::<Result<Vec<_>, _>>()?;
            format!("MISSING VALUES {name} ({}).", items.join(", "))
        }
        Field::Columns => match whole(t("core-columns-whole"))? {
            0 => return Err(t("core-columns-at-least-one").into()),
            n => format!("VARIABLE WIDTH {name} ({n})."),
        },
        Field::Align => {
            let align = text.trim().to_ascii_uppercase();
            if !ALIGNMENTS.iter().any(|a| a.eq_ignore_ascii_case(&align)) {
                return Err(t("core-choose-align").into());
            }
            format!("VARIABLE ALIGNMENT {name} ({align}).")
        }
        Field::Role => {
            let role = text.trim().to_ascii_uppercase();
            if !ROLES.iter().any(|r| r.eq_ignore_ascii_case(&role)) {
                return Err(t("core-choose-role").into());
            }
            format!("VARIABLE ROLE /{role} {name}.")
        }
        Field::Measure => {
            let level = match text.trim().to_ascii_lowercase().as_str() {
                "nominal" => "NOMINAL",
                "ordinal" => "ORDINAL",
                "scale" => "SCALE",
                _ => return Err(t("core-choose-measure").into()),
            };
            format!("VARIABLE LEVEL {name} ({level}).")
        }
    };
    Ok(Some(syntax))
}

/// A variable list in `order`, collapsing runs of three or more consecutive original positions
/// into `a TO c`.
fn keep_varlist(data: &statscraft_data::Dataset, order: &[usize]) -> String {
    let mut parts = Vec::new();
    let mut i = 0;
    while i < order.len() {
        let mut j = i;
        while j + 1 < order.len() && order[j + 1] == order[j] + 1 {
            j += 1;
        }
        if j - i >= 2 {
            parts.push(format!(
                "{} TO {}",
                data.variable_at(order[i]).name(),
                data.variable_at(order[j]).name()
            ));
        } else {
            parts.extend(
                order[i..=j]
                    .iter()
                    .map(|&c| data.variable_at(c).name().to_string()),
            );
        }
        i = j + 1;
    }
    parts.join(" ")
}

/// Moves the variables at `moving` (in file order) so they stand immediately before `before`
/// (from `0..=variable_count`). Returns the `MATCH FILES` syntax (re-applying any weight) and
/// the moved variables' new indices, or `None` when the order would not change.
pub fn move_variables(
    data: &statscraft_data::Dataset,
    moving: &[usize],
    before: usize,
) -> Option<(String, Vec<usize>)> {
    let count = data.variable_count();
    if before > count {
        return None;
    }
    let mut picked: Vec<usize> = moving.iter().copied().filter(|&i| i < count).collect();
    picked.sort_unstable();
    picked.dedup();
    if picked.is_empty() {
        return None;
    }
    let remaining: Vec<usize> = (0..count).filter(|i| !picked.contains(i)).collect();
    let insert_at = remaining.iter().filter(|&&i| i < before).count();
    let mut new_order = Vec::with_capacity(count);
    new_order.extend_from_slice(&remaining[..insert_at]);
    new_order.extend_from_slice(&picked);
    new_order.extend_from_slice(&remaining[insert_at..]);
    let last_changed = new_order.iter().enumerate().rposition(|(i, &v)| i != v)?;
    let keep = keep_varlist(data, &new_order[..=last_changed]);
    let mut syntax = if last_changed + 1 < count {
        format!("MATCH FILES /FILE=* /KEEP={keep} ALL.")
    } else {
        format!("MATCH FILES /FILE=* /KEEP={keep}.")
    };
    if let Some(weight) = data.weight_variable() {
        syntax.push_str(&format!("\nWEIGHT BY {weight}."));
    }
    let landed = (insert_at..insert_at + picked.len()).collect();
    Some((syntax, landed))
}

/// A snapshot of one variable's dictionary properties, kept on the in-app clipboard for
/// Variable View and Data View copy/cut/paste within the same dataset.
#[derive(Clone, Debug, PartialEq)]
pub struct VariableSpec {
    pub name: String,
    pub is_string: bool,
    pub format: String,
    pub string_width: Option<usize>,
    pub label: Option<String>,
    pub value_labels: Vec<(Value, String)>,
    pub missing_values: MissingValues,
    pub display_width: Option<u32>,
    pub alignment: Option<String>,
    pub measure: Measure,
    pub role: Option<String>,
}

impl VariableSpec {
    pub fn of(variable: &Variable) -> Self {
        Self {
            name: variable.name().to_string(),
            is_string: variable.is_string(),
            format: variable.format().to_string(),
            string_width: variable.string_width(),
            label: variable.label().map(str::to_string),
            value_labels: variable.value_labels().to_vec(),
            missing_values: variable.missing_values().clone(),
            display_width: variable.display_width(),
            alignment: variable.alignment().map(str::to_string),
            measure: variable.measure(),
            role: variable.role().map(str::to_string),
        }
    }

    fn declare_format(&self) -> String {
        match self.is_string {
            true => format!("A{}", self.string_width.unwrap_or(8)),
            false => self.format.clone(),
        }
    }

    fn declare_syntax(&self, name: &str) -> String {
        match self.is_string {
            true => format!("STRING {name} ({}).", self.declare_format()),
            false => format!("NUMERIC {name} ({}).", self.format),
        }
    }
}

fn free_name(data: &statscraft_data::Dataset, base: &str, used: &[String]) -> String {
    let taken = |cand: &str| {
        data.variable_index(cand).is_some() || used.iter().any(|u| u.eq_ignore_ascii_case(cand))
    };
    let trim_base = |suffix_len: usize| -> String {
        let max_base = 64usize.saturating_sub(suffix_len);
        let mut out = String::new();
        for ch in base.chars() {
            if out.len() + ch.len_utf8() > max_base {
                break;
            }
            out.push(ch);
        }
        if out.is_empty() { "v".into() } else { out }
    };
    let first_suffix = "_copy";
    let first = format!("{}{first_suffix}", trim_base(first_suffix.len()));
    if !taken(&first) {
        return first;
    }
    for i in 2.. {
        let suffix = format!("_copy_{i}");
        let cand = format!("{}{suffix}", trim_base(suffix.len()));
        if !taken(&cand) {
            return cand;
        }
    }
    unreachable!()
}

fn free_new_name(data: &statscraft_data::Dataset, used: &[String]) -> String {
    (1..)
        .map(|i| format!("new_{i}"))
        .find(|n| {
            data.variable_index(n).is_none() && !used.iter().any(|u| u.eq_ignore_ascii_case(n))
        })
        .expect("one of the names is free")
}

fn value_labels_syntax(names: &str, labels: &[(Value, String)]) -> String {
    if labels.is_empty() {
        return format!("VALUE LABELS {names}.");
    }
    let items: Vec<String> = labels
        .iter()
        .map(|(v, label)| match v {
            Value::Number(n) => format!("{} {}", number(*n), quote(label)),
            Value::String(s) => format!("{} {}", quote(s.trim_end()), quote(label)),
        })
        .collect();
    format!("VALUE LABELS {names}\n  {}.", items.join("\n  "))
}

fn missing_values_syntax(names: &str, missing: &MissingValues) -> String {
    let bound = |v: f64| {
        if v == f64::MIN {
            "LOWEST".to_string()
        } else if v == f64::MAX {
            "HIGHEST".to_string()
        } else {
            number(v)
        }
    };
    let items: Vec<String> = match missing {
        MissingValues::None => Vec::new(),
        MissingValues::Numbers(values) => values.iter().map(|v| number(*v)).collect(),
        MissingValues::Range { low, high, extra } => {
            let mut list = vec![format!("{} THRU {}", bound(*low), bound(*high))];
            if let Some(extra) = extra {
                list.push(number(*extra));
            }
            list
        }
        MissingValues::Strings(values) => values.iter().map(|s| quote(s.trim_end())).collect(),
    };
    format!("MISSING VALUES {names} ({}).", items.join(", "))
}

fn format_change_syntax(
    target_name: &str,
    target_is_string: bool,
    target_format: &str,
    source: &VariableSpec,
) -> Vec<String> {
    let mut lines = Vec::new();
    if target_is_string == source.is_string {
        let wanted = source.declare_format();
        if split_format(&wanted) != split_format(target_format) {
            if source.is_string {
                lines.push(format!("ALTER TYPE {target_name} ({wanted}) /PRINT=NONE."));
            } else {
                lines.push(format!("FORMATS {target_name} ({wanted})."));
            }
        }
    } else if target_is_string && !source.is_string {
        let (kw, ..) = split_format(&source.format);
        if ["F", "COMMA", "DOT"].contains(&kw.as_str()) {
            lines.push(format!(
                "ALTER TYPE {target_name} ({}) /PRINT=NONE.",
                source.format
            ));
        } else {
            lines.push(format!("ALTER TYPE {target_name} (F8.2) /PRINT=NONE."));
            lines.push(format!("FORMATS {target_name} ({}).", source.format));
        }
    } else {
        lines.push(format!(
            "ALTER TYPE {target_name} ({}) /PRINT=NONE.",
            source.declare_format()
        ));
    }
    lines
}

fn apply_spec_properties(
    lines: &mut Vec<String>,
    target_name: &str,
    target_is_string: bool,
    target_format: &str,
    target_has_missing: bool,
    spec: &VariableSpec,
    is_new: bool,
) {
    if !is_new {
        lines.extend(format_change_syntax(
            target_name,
            target_is_string,
            target_format,
            spec,
        ));
    }
    if let Some(label) = &spec.label {
        lines.push(format!("VARIABLE LABELS {target_name} {}.", quote(label)));
    } else if !is_new {
        lines.push(format!("VARIABLE LABELS {target_name} ''."));
    }
    if !spec.value_labels.is_empty() || !is_new {
        lines.push(value_labels_syntax(target_name, &spec.value_labels));
    }
    let long_string = spec.is_string && spec.string_width.unwrap_or(0) > 8;
    if !matches!(spec.missing_values, MissingValues::None) {
        lines.push(missing_values_syntax(target_name, &spec.missing_values));
    } else if !is_new && target_has_missing && !long_string {
        lines.push(missing_values_syntax(target_name, &MissingValues::None));
    }
    if let Some(w) = spec.display_width {
        lines.push(format!("VARIABLE WIDTH {target_name} ({w})."));
    }
    if let Some(align) = &spec.alignment {
        lines.push(format!(
            "VARIABLE ALIGNMENT {target_name} ({}).",
            align.to_ascii_uppercase()
        ));
    }
    let measure = match spec.measure {
        Measure::Nominal => Some("NOMINAL"),
        Measure::Ordinal => Some("ORDINAL"),
        Measure::Scale => Some("SCALE"),
        Measure::Unknown => None,
    };
    if let Some(level) = measure {
        lines.push(format!("VARIABLE LEVEL {target_name} ({level})."));
    }
    if let Some(role) = &spec.role {
        lines.push(format!(
            "VARIABLE ROLE /{} {target_name}.",
            role.to_ascii_uppercase()
        ));
    }
}

/// Target variable metadata for applying copied dictionary properties.
struct TargetVar<'a> {
    name: &'a str,
    is_string: bool,
    format: &'a str,
    has_missing: bool,
    is_new: bool,
}

/// Applies one copied `field` from `spec` to an existing or newly created target variable.
fn apply_one_field(
    lines: &mut Vec<String>,
    target: &TargetVar<'_>,
    field: Field,
    spec: &VariableSpec,
) -> Result<(), String> {
    let (target_name, target_is_string, target_format, target_has_missing, is_new) = (
        target.name,
        target.is_string,
        target.format,
        target.has_missing,
        target.is_new,
    );
    match field {
        Field::Name => {
            if !is_new && !spec.name.eq_ignore_ascii_case(target_name) {
                lines.push(format!("RENAME VARIABLES ({target_name} = {}).", spec.name));
            }
        }
        Field::Type | Field::Format => {
            if !is_new {
                lines.extend(format_change_syntax(
                    target_name,
                    target_is_string,
                    target_format,
                    spec,
                ));
            }
        }
        Field::Width => {
            let (_, src_w, _) = split_format(&spec.format);
            let w = spec.string_width.unwrap_or(src_w);
            if target_is_string {
                let wanted = format!("A{w}");
                if split_format(&wanted) != split_format(target_format) {
                    lines.push(format!("ALTER TYPE {target_name} ({wanted}) /PRINT=NONE."));
                }
            } else {
                let (kw, _, dec) = split_format(target_format);
                let fmt = match dec {
                    0 => format!("{kw}{w}"),
                    d => format!("{kw}{w}.{d}"),
                };
                check_text_format(&fmt)?;
                if split_format(&fmt) != split_format(target_format) {
                    lines.push(format!("FORMATS {target_name} ({fmt})."));
                }
            }
        }
        Field::Decimals => {
            if target_is_string {
                return Err(t_args(
                    "data-paste-type-mismatch",
                    &[("field", field.title().into())],
                ));
            }
            let (kw, w, _) = split_format(target_format);
            let (_, _, dec) = split_format(&spec.format);
            let fmt = match dec {
                0 => format!("{kw}{w}"),
                d => format!("{kw}{w}.{d}"),
            };
            check_text_format(&fmt)?;
            if split_format(&fmt) != split_format(target_format) {
                lines.push(format!("FORMATS {target_name} ({fmt})."));
            }
        }
        Field::Label => {
            let text = spec.label.as_deref().unwrap_or("");
            lines.push(format!("VARIABLE LABELS {target_name} {}.", quote(text)));
        }
        Field::Values => {
            if !spec.value_labels.is_empty() && spec.is_string != target_is_string {
                return Err(t_args(
                    "data-paste-type-mismatch",
                    &[("field", field.title().into())],
                ));
            }
            lines.push(value_labels_syntax(target_name, &spec.value_labels));
        }
        Field::Missing => {
            let has_src = !matches!(spec.missing_values, MissingValues::None);
            if has_src && spec.is_string != target_is_string {
                return Err(t_args(
                    "data-paste-type-mismatch",
                    &[("field", field.title().into())],
                ));
            }
            if has_src || target_has_missing {
                lines.push(missing_values_syntax(target_name, &spec.missing_values));
            }
        }
        Field::Columns => {
            if let Some(w) = spec.display_width {
                lines.push(format!("VARIABLE WIDTH {target_name} ({w})."));
            }
        }
        Field::Align => {
            let align =
                spec.alignment
                    .as_deref()
                    .unwrap_or(if spec.is_string { "left" } else { "right" });
            lines.push(format!(
                "VARIABLE ALIGNMENT {target_name} ({}).",
                align.to_ascii_uppercase()
            ));
        }
        Field::Measure => {
            let level = match spec.measure {
                Measure::Nominal => Some("NOMINAL"),
                Measure::Ordinal => Some("ORDINAL"),
                Measure::Scale => Some("SCALE"),
                Measure::Unknown => None,
            };
            if let Some(level) = level {
                lines.push(format!("VARIABLE LEVEL {target_name} ({level})."));
            }
        }
        Field::Role => {
            let role = spec.role.as_deref().unwrap_or("input");
            lines.push(format!(
                "VARIABLE ROLE /{} {target_name}.",
                role.to_ascii_uppercase()
            ));
        }
    }
    Ok(())
}

/// Pastes copied Variable View attribute cell(s) onto target cell(s) or selected row(s).
/// Returns `(syntax, affected_rows, affected_columns)`.
pub fn paste_variable_fields(
    data: &statscraft_data::Dataset,
    source_fields: &[Field],
    source_rows: &[VariableSpec],
    target_rows: &[usize],
    target_cols: &[usize],
    whole_rows: bool,
) -> Result<(String, Vec<usize>, Vec<usize>), String> {
    if source_fields.is_empty() || source_rows.is_empty() || target_rows.is_empty() {
        return Err(t("core-paste-nothing").into());
    }
    let fields: Vec<Field> = if source_fields.len() == 1 {
        let f = source_fields[0];
        if !whole_rows && target_cols.len() == 1 && target_cols[0] != f as usize {
            return Err(t_args(
                "data-paste-field-mismatch",
                &[
                    ("from", f.title().into()),
                    ("to", Field::ALL[target_cols[0]].title().into()),
                ],
            ));
        }
        if !whole_rows && !target_cols.contains(&(f as usize)) {
            return Err(t_args(
                "data-paste-field-mismatch",
                &[
                    ("from", f.title().into()),
                    ("to", Field::ALL[target_cols[0]].title().into()),
                ],
            ));
        }
        vec![f]
    } else {
        let start = if whole_rows {
            source_fields[0] as usize
        } else {
            target_cols[0]
        };
        if start + source_fields.len() > Field::ALL.len() {
            return Err(t("core-paste-nothing").into());
        }
        for (i, &f) in source_fields.iter().enumerate() {
            if Field::ALL[start + i] != f {
                return Err(t_args(
                    "data-paste-field-mismatch",
                    &[
                        ("from", f.title().into()),
                        ("to", Field::ALL[start + i].title().into()),
                    ],
                ));
            }
        }
        source_fields.to_vec()
    };

    let rows: Vec<usize> = if source_rows.len() == 1 {
        target_rows.to_vec()
    } else {
        let start = target_rows[0];
        (start..start + source_rows.len()).collect()
    };
    if fields.contains(&Field::Name) && rows.len() > 1 && source_rows.len() == 1 {
        return Err(t("data-paste-duplicate-name").into());
    }

    let count = data.variable_count();
    let mut lines = Vec::new();
    let mut created = Vec::new();
    for (idx, &row) in rows.iter().enumerate() {
        let spec = if source_rows.len() == 1 {
            &source_rows[0]
        } else {
            &source_rows[idx]
        };
        if row >= count {
            let name = if fields.contains(&Field::Name)
                && data.variable_index(&spec.name).is_none()
                && !created
                    .iter()
                    .any(|u: &String| u.eq_ignore_ascii_case(&spec.name))
            {
                spec.name.clone()
            } else {
                free_new_name(data, &created)
            };
            let is_str = (fields.contains(&Field::Type) || fields.contains(&Field::Format))
                && spec.is_string;
            let fmt = if fields.contains(&Field::Format) || is_str {
                spec.declare_format()
            } else {
                "F8.2".to_string()
            };
            lines.push(if is_str {
                format!("STRING {name} ({fmt}).")
            } else {
                format!("NUMERIC {name} ({fmt}).")
            });
            created.push(name.clone());
            let target = TargetVar {
                name: &name,
                is_string: is_str,
                format: &fmt,
                has_missing: false,
                is_new: true,
            };
            for &field in &fields {
                apply_one_field(&mut lines, &target, field, spec)?;
            }
        } else {
            let var = data.variable_at(row);
            let target_name = var.name().to_string();
            let target_format = var.format().to_string();
            let target = TargetVar {
                name: &target_name,
                is_string: var.is_string(),
                format: &target_format,
                has_missing: !matches!(var.missing_values(), MissingValues::None),
                is_new: false,
            };
            for &field in &fields {
                apply_one_field(&mut lines, &target, field, spec)?;
            }
        }
    }
    let cols: Vec<usize> = fields.iter().map(|&f| f as usize).collect();
    Ok((lines.join("\n"), rows, cols))
}

/// Pastes whole copied variable row(s) in Variable View (dictionary only, no data).
/// Pasting onto the empty row creates new variable(s); pasting onto existing row(s) applies all
/// dictionary attributes while keeping target names.
pub fn paste_variable_rows(
    data: &statscraft_data::Dataset,
    sources: &[VariableSpec],
    target_rows: &[usize],
) -> Result<(String, Vec<usize>), String> {
    if sources.is_empty() || target_rows.is_empty() {
        return Err(t("core-paste-nothing").into());
    }
    let count = data.variable_count();
    let rows: Vec<usize> = if sources.len() == 1 {
        target_rows.to_vec()
    } else {
        let start = target_rows[0];
        (start..start + sources.len()).collect()
    };
    let mut lines = Vec::new();
    let mut created = Vec::new();
    let mut affected = Vec::new();
    for (idx, &row) in rows.iter().enumerate() {
        let spec = if sources.len() == 1 {
            &sources[0]
        } else {
            &sources[idx]
        };
        if row >= count {
            let name = free_name(data, &spec.name, &created);
            lines.push(spec.declare_syntax(&name));
            created.push(name.clone());
            apply_spec_properties(
                &mut lines,
                &name,
                spec.is_string,
                &spec.declare_format(),
                false,
                spec,
                true,
            );
            affected.push(count + created.len() - 1);
        } else {
            let var = data.variable_at(row);
            let target_name = var.name().to_string();
            let target_is_string = var.is_string();
            let target_format = var.format().to_string();
            let target_has_missing = !matches!(var.missing_values(), MissingValues::None);
            apply_spec_properties(
                &mut lines,
                &target_name,
                target_is_string,
                &target_format,
                target_has_missing,
                spec,
                false,
            );
            affected.push(row);
        }
    }
    Ok((lines.join("\n"), affected))
}

/// Pastes whole copied variable column(s) in Data View (data + dictionary properties) within the
/// same dataset. Returns `(syntax, affected_columns)`.
pub fn paste_data_columns(
    data: &statscraft_data::Dataset,
    sources: &[VariableSpec],
    target_cols: &[usize],
) -> Result<(String, Vec<usize>), String> {
    if sources.is_empty() || target_cols.is_empty() {
        return Err(t("core-paste-nothing").into());
    }
    for spec in sources {
        if data.variable_index(&spec.name).is_none() {
            return Err(t_args(
                "data-paste-source-gone",
                &[("variable", spec.name.as_str().into())],
            ));
        }
    }
    let count = data.variable_count();
    let targets: Vec<usize> = if sources.len() == 1 {
        target_cols.to_vec()
    } else {
        let start = target_cols[0];
        (start..start + sources.len()).collect()
    };
    let pairs: Vec<(&VariableSpec, usize)> = targets
        .iter()
        .enumerate()
        .map(|(i, &col)| {
            let spec = if sources.len() == 1 {
                &sources[0]
            } else {
                &sources[i]
            };
            (spec, col)
        })
        .collect();

    // Check if every target is identical to its own source (a pure no-op).
    if pairs.iter().all(|(spec, col)| {
        *col < count
            && data
                .variable_at(*col)
                .name()
                .eq_ignore_ascii_case(&spec.name)
    }) {
        return Err(t("data-paste-same-column").into());
    }

    // If any source column is overwritten by an earlier step, stage it into a temporary variable
    // first so overlapping multi-column copies stay exact.
    let mut temp_used = Vec::new();
    let mut staged: Vec<Option<String>> = vec![None; pairs.len()];
    let mut lines = Vec::new();
    for (i, (spec, _)) in pairs.iter().enumerate() {
        let overwritten_earlier = pairs[..i].iter().any(|(_, prev_col)| {
            *prev_col < count
                && data
                    .variable_at(*prev_col)
                    .name()
                    .eq_ignore_ascii_case(&spec.name)
        });
        if overwritten_earlier {
            let tmp = free_name(data, "sc_tmp", &temp_used);
            temp_used.push(tmp.clone());
            lines.push(spec.declare_syntax(&tmp));
            let expr = if spec.is_string {
                spec.name.clone()
            } else {
                format!("VALUE({})", spec.name)
            };
            lines.push(format!("COMPUTE {tmp} = {expr}."));
            staged[i] = Some(tmp);
        }
    }

    let mut created = temp_used.clone();
    let mut affected = Vec::new();
    for (i, (spec, col)) in pairs.iter().enumerate() {
        let src_name = staged[i].as_deref().unwrap_or(spec.name.as_str());
        if *col >= count {
            let name = free_name(data, &spec.name, &created);
            created.push(name.clone());
            lines.push(spec.declare_syntax(&name));
            let expr = if spec.is_string {
                src_name.to_string()
            } else {
                format!("VALUE({src_name})")
            };
            lines.push(format!("COMPUTE {name} = {expr}."));
            apply_spec_properties(
                &mut lines,
                &name,
                spec.is_string,
                &spec.declare_format(),
                false,
                spec,
                true,
            );
            affected.push(count + (created.len() - temp_used.len()) - 1);
        } else {
            let var = data.variable_at(*col);
            let target_name = var.name().to_string();
            if target_name.eq_ignore_ascii_case(src_name) {
                affected.push(*col);
                continue;
            }
            let target_is_string = var.is_string();
            let target_format = var.format().to_string();
            let target_has_missing = !matches!(var.missing_values(), MissingValues::None);
            lines.extend(format_change_syntax(
                &target_name,
                target_is_string,
                &target_format,
                spec,
            ));
            let expr = if spec.is_string {
                src_name.to_string()
            } else {
                format!("VALUE({src_name})")
            };
            lines.push(format!("COMPUTE {target_name} = {expr}."));
            apply_spec_properties(
                &mut lines,
                &target_name,
                spec.is_string,
                &spec.declare_format(),
                target_has_missing,
                spec,
                false,
            );
            affected.push(*col);
        }
    }
    if !temp_used.is_empty() {
        lines.push(format!("DELETE VARIABLES {}.", temp_used.join(" ")));
    }
    Ok((lines.join("\n"), affected))
}

/// Pastes external tab-separated text into Variable View starting at `(row, column)`.
pub fn paste_variable_text(
    data: &statscraft_data::Dataset,
    (row, column): (usize, usize),
    text: &str,
    comma: bool,
) -> Result<(String, usize, usize), String> {
    let mut rows = parse_pasted(text);
    if rows.is_empty() || column >= Field::ALL.len() {
        return Err(t("core-paste-nothing").into());
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    if column + width > Field::ALL.len() {
        return Err(t("core-paste-nothing").into());
    }
    if rows.len() > 1
        && rows[0]
            .iter()
            .enumerate()
            .all(|(c, f)| f.eq_ignore_ascii_case(Field::ALL[column + c].title()))
    {
        rows.remove(0);
    }
    let count = data.variable_count();
    let mut lines = Vec::new();
    let mut created = Vec::new();
    for (r, fields) in rows.iter().enumerate() {
        let target_row = row + r;
        if target_row >= count {
            let name = if column == 0 && fields.first().is_some_and(|s| !s.trim().is_empty()) {
                fields[0].trim().to_string()
            } else {
                free_new_name(data, &created)
            };
            lines.push(new_variable(&name)?);
            created.push(name.clone());
            // Apply any additional fields after Name on the new numeric variable via syntax.
            for (c, field_text) in fields.iter().enumerate() {
                let field = Field::ALL[column + c];
                if field == Field::Name || field_text.trim().is_empty() {
                    continue;
                }
                match field {
                    Field::Label => lines.push(format!(
                        "VARIABLE LABELS {name} {}.",
                        quote(field_text.trim())
                    )),
                    Field::Measure => {
                        let level = match field_text.trim().to_ascii_lowercase().as_str() {
                            "nominal" => "NOMINAL",
                            "ordinal" => "ORDINAL",
                            "scale" => "SCALE",
                            _ => return Err(t("core-choose-measure").into()),
                        };
                        lines.push(format!("VARIABLE LEVEL {name} ({level})."));
                    }
                    Field::Align => {
                        let align = field_text.trim().to_ascii_uppercase();
                        if !ALIGNMENTS.iter().any(|a| a.eq_ignore_ascii_case(&align)) {
                            return Err(t("core-choose-align").into());
                        }
                        lines.push(format!("VARIABLE ALIGNMENT {name} ({align})."));
                    }
                    Field::Role => {
                        let role = field_text.trim().to_ascii_uppercase();
                        if !ROLES.iter().any(|r| r.eq_ignore_ascii_case(&role)) {
                            return Err(t("core-choose-role").into());
                        }
                        lines.push(format!("VARIABLE ROLE /{role} {name}."));
                    }
                    _ => {}
                }
            }
        } else {
            let var = data.variable_at(target_row);
            for (c, value_text) in fields.iter().enumerate() {
                let field = Field::ALL[column + c];
                if let Some(cmd) = field_edit(&var, field, value_text, comma)? {
                    lines.push(cmd);
                }
            }
        }
    }
    Ok((lines.join("\n"), rows.len(), width))
}

#[cfg(test)]
mod tests {
    use super::*;
    use statscraft_engine::session::Session;

    /// A cell with the default currency specifications.
    fn cell_text(variable: &Variable, case: usize, labels: bool) -> String {
        super::cell_text(variable, case, labels, &Currencies::default(), false)
    }

    fn field_text(variable: &Variable, field: Field) -> String {
        super::field_text(variable, field, false)
    }

    fn field_edit(variable: &Variable, field: Field, text: &str) -> Result<Option<String>, String> {
        super::field_edit(variable, field, text, false)
    }

    fn parse_labels(text: &str) -> Result<Vec<(String, String)>, String> {
        super::parse_labels(text, false)
    }

    fn edit_text(variable: &Variable, case: usize) -> String {
        super::edit_text(variable, case, false)
    }

    fn cell_edit(variable: &Variable, case: usize, text: &str) -> Result<String, String> {
        super::cell_edit(variable, case, text, false)
    }

    fn number_text(v: f64, format: &str) -> String {
        super::number_text(v, format, &Currencies::default(), false)
    }

    fn survey() -> Session {
        let mut session = Session::default();
        let file = format!(
            "{}/../../tests/fixtures/survey_basic.sav",
            env!("CARGO_MANIFEST_DIR")
        );
        session
            .run(&format!("GET FILE={}.", quote(&file)), None)
            .unwrap();
        session
    }

    fn with<R>(session: &Session, name: &str, f: impl FnOnce(&Variable) -> R) -> R {
        f(&session.dataset().unwrap().variable(name).unwrap())
    }

    #[test]
    fn delete_clears_a_block_of_cells_and_undo_brings_it_back() {
        let mut session = survey();
        let data = session.dataset().unwrap();
        let block: Vec<Variable> = ["age", "plan"]
            .iter()
            .map(|n| data.variable(n).unwrap())
            .collect();
        let syntax = clear_cells(&block, 1, 3);
        assert_eq!(
            syntax,
            "IF (RANGE($CASENUM, 2, 4)) age = $SYSMIS.\nIF (RANGE($CASENUM, 2, 4)) plan = ''."
        );
        // one cell reads like the cell edit that empties it
        let one = clear_cells(&block[..1], 2, 2);
        assert_eq!(one, cell_edit(&block[0], 2, "").unwrap());
        let before: Vec<String> = (0..5)
            .map(|r| with(&session, "plan", |v| cell_text(v, r, false)))
            .collect();
        assert!(before[1..4].iter().all(|t| !t.trim().is_empty()));
        session.run(&syntax, None).unwrap();
        let cells = |session: &Session, name: &str| -> Vec<String> {
            (0..5)
                .map(|r| with(session, name, |v| cell_text(v, r, false)))
                .collect()
        };
        let age = cells(&session, "age");
        assert!(!age[0].is_empty() && age[1..4].iter().all(String::is_empty) && !age[4].is_empty());
        let plan = cells(&session, "plan");
        assert!(plan[1..4].iter().all(|t| t.trim().is_empty()));
        assert_eq!((&plan[0], &plan[4]), (&before[0], &before[4]));
        assert!(session.undo());
        assert_eq!(cells(&session, "plan"), before);
    }

    #[test]
    fn dates_show_in_their_format() {
        // 1970-01-01 is 141 428 days after the start of the date scale
        assert_eq!(number_text(141_428.0 * 86_400.0, "DATE11"), "01-JAN-1970");
        assert_eq!(number_text(13_918_176_000.0, "ADATE10"), "11/01/2023");
        assert_eq!(
            number_text(13_918_176_000.0 + 3_723.0, "DATETIME20"),
            "01-NOV-2023 01:02:03"
        );
        assert_eq!(number_text(3_723.0, "TIME8"), "01:02:03");
        assert_eq!(number_text(2.5, "F8.2"), "2.50");
        assert_eq!(
            date_expression("2026-11-09").unwrap(),
            "DATE.DMY(9, 11, 2026)"
        );
        assert_eq!(
            date_expression("2026-11-09 10:30").unwrap(),
            "DATE.DMY(9, 11, 2026) + 37800"
        );
        assert!(date_expression("09.11.2026").is_err());
        assert!(date_expression("2026-13-01").is_err());
        assert!(date_expression("2023-02-29").is_err());
        assert!(date_expression("2024-04-31").is_err());
        assert!(date_expression("1900-02-29").is_err());
        assert!(date_expression("2000-02-29").is_ok());
    }

    #[test]
    fn cells_show_values_or_labels() {
        let session = survey();
        with(&session, "gender", |v| {
            assert_eq!(cell_text(v, 0, false), "1");
            assert_eq!(cell_text(v, 0, true), "Male");
        });
        with(&session, "monthly_spend", |v| {
            assert_eq!(cell_text(v, 0, false), "78.28");
            assert_eq!(edit_text(v, 0), "78.28");
        });
        with(&session, "q6_mention3", |v| {
            assert_eq!(cell_text(v, 0, false), "");
            assert_eq!(edit_text(v, 0), "");
        });
        with(&session, "plan", |v| {
            assert_eq!(cell_text(v, 1, false), "PREMIUM")
        });
        // a date shows in its format (DATE11) and is edited as yyyy-mm-dd
        with(&session, "signup_date", |v| {
            assert_eq!(cell_text(v, 0, false), "01-NOV-2023");
            assert_eq!(edit_text(v, 0), "2023-11-01");
        });
    }

    #[test]
    fn custom_currencies_follow_the_sessions_set() {
        let mut session = survey();
        let source = "COMPUTE price = -1234.5.\nFORMATS price (CCA10.2).\nSET CCA='-,$,,'.";
        session.run(source, None).unwrap();
        with(&session, "price", |v| {
            assert_eq!(cell_text(v, 0, false), "-1,234.50");
            assert_eq!(
                super::cell_text(v, 0, false, &session.currencies(), false),
                "-$1,234.50"
            );
        });
    }

    #[test]
    fn a_cell_edit_is_an_if_on_casenum_and_changes_only_that_case() {
        let mut session = survey();
        let edits = [
            with(&session, "age", |v| cell_edit(v, 1, " 33 ")).unwrap(),
            with(&session, "plan", |v| cell_edit(v, 2, "GOLD")).unwrap(),
            with(&session, "monthly_spend", |v| cell_edit(v, 0, "")).unwrap(),
            with(&session, "signup_date", |v| cell_edit(v, 0, "2024-02-29")).unwrap(),
        ];
        assert_eq!(
            edits,
            [
                "IF ($CASENUM = 2) age = 33.",
                "IF ($CASENUM = 3) plan = 'GOLD'.",
                "IF ($CASENUM = 1) monthly_spend = $SYSMIS.",
                "IF ($CASENUM = 1) signup_date = DATE.DMY(29, 2, 2024).",
            ]
        );
        for edit in &edits {
            session.run(edit, None).unwrap();
        }
        with(&session, "age", |v| {
            assert_eq!(
                (cell_text(v, 0, false), cell_text(v, 1, false)),
                ("49".into(), "33".into())
            );
        });
        with(&session, "plan", |v| {
            assert_eq!(cell_text(v, 2, false), "GOLD")
        });
        with(&session, "monthly_spend", |v| {
            assert_eq!(cell_text(v, 0, false), "")
        });
        with(&session, "signup_date", |v| {
            assert_eq!(cell_text(v, 0, false), "29-FEB-2024")
        });
        let error = with(&session, "age", |v| cell_edit(v, 0, "old")).unwrap_err();
        assert_eq!(error, "\"old\" is not a number");
    }

    #[test]
    fn a_value_label_typed_into_a_numeric_cell_is_its_code_when_exactly_one_value_has_it() {
        let mut session = survey();
        let source = "COMPUTE rate = 1.\nVALUE LABELS rate 1 'Low' 2 'High' 3 'Mr. X' 4 'Yes, maybe' \
            5 'Same' 6 'same' 7 '10' 8 '\u{d5}ie' 9 ' Padded '.";
        session.run(source, None).unwrap();
        let edit = |text: &str, comma: bool| {
            with(&session, "rate", |v| super::cell_edit(v, 0, text, comma))
        };
        let set = |code: u8| Ok(format!("IF ($CASENUM = 1) rate = {code}."));
        // any case, spaces at the ends, a letter that is not ASCII
        for (text, code) in [
            ("Low", 1),
            (" low ", 1),
            ("HIGH", 2),
            ("\u{f5}ie", 8),
            ("padded", 9),
        ] {
            assert_eq!(edit(text, false), set(code), "{text:?}");
            assert_eq!(edit(text, true), set(code), "{text:?} with a comma");
        }
        // marks of the number syntax in a label do not matter: it is no number
        for comma in [false, true] {
            assert_eq!(edit("Mr. X", comma), set(3));
            assert_eq!(edit("Yes, maybe", comma), set(4));
        }
        // a number is a number, though a label reads the same
        assert_eq!(
            edit("10", false),
            Ok("IF ($CASENUM = 1) rate = 10.".to_string())
        );
        // two values with the label: refused, so is a text that labels none
        let two = edit("same", false).unwrap_err();
        assert_eq!(two, "\"same\" is the label of more than one value of rate");
        assert_eq!(
            edit("Medium", false).unwrap_err(),
            "\"Medium\" is not a number or a value label of rate"
        );
        // a variable without labels keeps its message
        let plain = with(&session, "age", |v| super::cell_edit(v, 0, "Low", false));
        assert_eq!(plain.unwrap_err(), "\"Low\" is not a number");
        // the line sets the case
        session.run(&edit("High", false).unwrap(), None).unwrap();
        with(&session, "rate", |v| {
            assert_eq!(cell_text(v, 0, false), "2.00")
        });
    }

    #[test]
    fn the_type_and_format_dialog_runs_formats_or_alter_type() {
        let mut session = survey();
        let index = |keyword: &str| FORMAT_KINDS.iter().position(|k| k.keyword == keyword);
        let choice = |s: &Session, name: &str| with(s, name, FormatChoice::of);

        let mut d = choice(&session, "monthly_spend");
        assert_eq!(
            (d.kind, d.width.as_str(), d.decimals.as_str()),
            (0, "8", "2")
        );
        assert!(!d.changes_type());
        assert_eq!(
            d.syntax().unwrap_err(),
            "choose another format, width or decimals"
        );
        d.kind = index("COMMA").unwrap();
        d.width = "10".into();
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "FORMATS monthly_spend (COMMA10.2).");
        session.run(&syntax, None).unwrap();
        with(&session, "monthly_spend", |v| {
            assert_eq!(v.format(), "COMMA10.2")
        });

        // a date format: the width grows to what it needs, decimals go
        let mut d = choice(&session, "age");
        d.kind = index("DATE").unwrap();
        d.decimals = "2".into();
        d.fit();
        assert_eq!((d.width.as_str(), d.decimals.as_str()), ("9", "0"));
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "FORMATS age (DATE9).");
        session.run(&syntax, None).unwrap();

        // a string gets another width, a number becomes a string and back
        let mut d = choice(&session, "plan");
        assert_eq!((d.kind, d.width.as_str()), (STRING_KIND, "10"));
        d.width = "20".into();
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "ALTER TYPE plan (A20) /PRINT=NONE.");
        // an edit leaves no table in the output, only the change
        let run = session.run(&syntax, None).unwrap();
        assert!(!run.commands.is_empty());
        assert!(run.commands.iter().all(|c| c.tables.is_empty()));
        with(&session, "plan", |v| assert_eq!(v.string_width(), Some(20)));
        d = choice(&session, "plan");
        d.kind = index("DOLLAR").unwrap();
        assert!(d.changes_type());
        assert!(
            d.syntax()
                .unwrap_err()
                .starts_with("a string becomes a number")
        );
        d.kind = 0;
        d.fit();
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "ALTER TYPE plan (F20) /PRINT=NONE.");
        // an edit leaves no table in the output, only the change
        let run = session.run(&syntax, None).unwrap();
        assert!(!run.commands.is_empty());
        assert!(run.commands.iter().all(|c| c.tables.is_empty()));
        with(&session, "plan", |v| assert!(!v.is_string()));
        let mut d = choice(&session, "q1_satisfaction");
        d.kind = STRING_KIND;
        d.fit();
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "ALTER TYPE q1_satisfaction (A2) /PRINT=NONE.");
        // an edit leaves no table in the output, only the change
        let run = session.run(&syntax, None).unwrap();
        assert!(!run.commands.is_empty());
        assert!(run.commands.iter().all(|c| c.tables.is_empty()));
        with(&session, "q1_satisfaction", |v| assert!(v.is_string()));

        // what cannot be
        let mut d = choice(&session, "weight");
        d.kind = index("E").unwrap();
        d.width = "4".into();
        assert_eq!(
            d.syntax().unwrap_err(),
            "Scientific (1.2E+03) takes a width from 6 to 40"
        );
        d.kind = index("N").unwrap();
        d.width = "8".into();
        d.decimals = "1".into();
        assert_eq!(
            d.syntax().unwrap_err(),
            "Leading zeros (00123) takes no decimals"
        );
        d.kind = 0;
        d.decimals = "8".into();
        assert_eq!(
            d.syntax().unwrap_err(),
            "the decimals must be fewer than the width, at most 16"
        );
        d.width = "wide".into();
        assert_eq!(d.syntax().unwrap_err(), "the width must be a whole number");
    }

    #[test]
    fn pasted_labels_split_at_the_separator_they_use() {
        let pairs = |list: &[(&str, &str)]| {
            list.iter()
                .map(|(c, l)| (c.to_string(), l.to_string()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            parse_labels("1\tVery good\n2\tGood, mostly\n\n").unwrap(),
            pairs(&[("1", "Very good"), ("2", "Good, mostly")])
        );
        assert_eq!(
            parse_labels("1; Yes = sure\r\n 2 ;No").unwrap(),
            pairs(&[("1", "Yes = sure"), ("2", "No")])
        );
        assert_eq!(
            parse_labels("1 = Yes, sure\n2=No").unwrap(),
            pairs(&[("1", "Yes, sure"), ("2", "No")])
        );
        assert_eq!(
            parse_labels("1,Yes\n2,No").unwrap(),
            pairs(&[("1", "Yes"), ("2", "No")])
        );
        assert_eq!(
            parse_labels("1,Yes\n2 No").unwrap_err(),
            "\"2 No\" has no comma"
        );
        assert!(parse_labels("1 Yes").is_err());
    }

    #[test]
    fn the_value_labels_dialog_replaces_or_adds_labels() {
        let mut session = survey();
        let mut d = with(&session, "gender", |v| {
            LabelsEditor::of(v, vec!["region".into()], false)
        });
        assert_eq!(d.pairs[0], ("1".to_string(), "Male".to_string()));
        assert_eq!(d.syntax().unwrap_err(), "change, add or remove a label");
        // the list: change one, remove one, add one
        d.pairs[0].1 = "Man".into();
        d.pairs.remove(1);
        d.pairs.push(("9".into(), "No answer".into()));
        d.pairs.push((" ".into(), String::new()));
        let syntax = d.syntax().unwrap();
        assert!(
            syntax.starts_with("VALUE LABELS gender\n  1 'Man'\n"),
            "{syntax}"
        );
        assert!(syntax.ends_with("\n  9 'No answer'."), "{syntax}");
        session.run(&syntax, None).unwrap();
        with(&session, "gender", |v| {
            let text = field_text(v, Field::Values);
            assert!(
                text.starts_with("1 = Man; ") && !text.contains("Female"),
                "{text}"
            );
        });
        d.pairs.push(("x".into(), "Bad".into()));
        assert_eq!(d.syntax().unwrap_err(), "\"x\" is not a number");
        d.pairs.pop();
        d.pairs.push((String::new(), "No code".into()));
        assert_eq!(
            d.syntax().unwrap_err(),
            "give the code of the label \"No code\""
        );

        // pasting: update adds and changes, replace makes the whole set, for two variables
        let mut d = with(&session, "gender", |v| {
            LabelsEditor::of(v, vec!["region".into()], false)
        });
        d.quick = true;
        d.pasted = "1\tMan\n7\tSeven".into();
        d.apply_to_others = true;
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "ADD VALUE LABELS gender region\n  1 'Man'\n  7 'Seven'."
        );
        session.run(&syntax, None).unwrap();
        with(&session, "region", |v| {
            let text = field_text(v, Field::Values);
            // code 1 changed, 7 added, the others kept
            assert!(
                text.contains("1 = Man")
                    && text.contains("2 = South")
                    && text.contains("7 = Seven"),
                "{text}"
            );
        });
        d.replace = true;
        let syntax = d.syntax().unwrap();
        assert!(syntax.starts_with("VALUE LABELS gender region\n"));
        session.run(&syntax, None).unwrap();
        with(&session, "region", |v| {
            assert_eq!(field_text(v, Field::Values), "1 = Man; 7 = Seven");
        });

        // strings get quotes; an empty list clears the labels
        let mut d = with(&session, "plan", |v| LabelsEditor::of(v, Vec::new(), false));
        d.pairs = vec![("BASIC".into(), "Basic plan".into())];
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "VALUE LABELS plan\n  'BASIC' 'Basic plan'.");
        session.run(&syntax, None).unwrap();
        let mut d = with(&session, "plan", |v| LabelsEditor::of(v, Vec::new(), false));
        d.pairs.clear();
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "VALUE LABELS plan.");
        session.run(&syntax, None).unwrap();
        with(&session, "plan", |v| assert!(v.value_labels().is_empty()));
    }

    #[test]
    fn the_missing_values_dialog_sets_values_or_a_range() {
        let mut session = survey();
        let mut d = with(&session, "q1_satisfaction", |v| {
            MissingEditor::of(v, vec!["q2_recommend".into()], false)
        });
        assert_eq!(d.values[..2], ["98".to_string(), "99".to_string()]);
        assert_eq!(
            d.syntax().unwrap_err(),
            "change, add or remove a missing value"
        );
        d.values[2] = "97".into();
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "MISSING VALUES q1_satisfaction (98, 99, 97).");
        session.run(&syntax, None).unwrap();

        let mut d = with(&session, "q2_recommend", |v| {
            MissingEditor::of(v, Vec::new(), false)
        });
        assert!(d.range);
        assert_eq!((d.low.as_str(), d.high.as_str()), ("97", "99"));
        d.low = "lo".into();
        d.high = "-1".into();
        d.extra = "999".into();
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "MISSING VALUES q2_recommend (LOWEST THRU -1, 999).");
        session.run(&syntax, None).unwrap();
        with(&session, "q2_recommend", |v| {
            assert_eq!(field_text(v, Field::Missing), "LO THRU -1, 999");
        });
        d.high.clear();
        assert_eq!(d.syntax().unwrap_err(), "give both ends of the range");

        // none at all, for two variables at once
        let mut d = with(&session, "q1_satisfaction", |v| {
            MissingEditor::of(v, vec!["q2_recommend".into()], false)
        });
        d.values = Default::default();
        d.apply_to_others = true;
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "MISSING VALUES q1_satisfaction q2_recommend ().");
        session.run(&syntax, None).unwrap();
        with(&session, "q2_recommend", |v| {
            assert_eq!(field_text(v, Field::Missing), "")
        });

        let mut d = with(&session, "plan", |v| {
            MissingEditor::of(v, Vec::new(), false)
        });
        d.values[0] = "NONE".into();
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "MISSING VALUES plan ('NONE').");
        session.run(&syntax, None).unwrap();
        d.range = true;
        assert_eq!(
            d.syntax().unwrap_err(),
            "a range works only with numeric variables"
        );
    }

    #[test]
    fn selected_variables_are_deleted_by_syntax() {
        let names = |list: &[&str]| list.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(listed(&names(&["age"])), "age");
        assert_eq!(listed(&names(&["age", "region"])), "age and region");
        assert_eq!(listed(&names(&["a", "b", "c"])), "a, b and c");
        assert_eq!(
            listed(&names(&["a", "b", "c", "d", "e", "f", "g"])),
            "7 variables (a, b, c, d, ...)"
        );
        let mut session = survey();
        let count = session.dataset().unwrap().variable_count();
        session.run("DELETE VARIABLES q5_1 plan.", None).unwrap();
        let data = session.dataset().unwrap();
        assert_eq!(data.variable_count(), count - 2);
        assert!(data.variable("plan").is_err());
        // undo brings them back
        assert!(session.undo());
        assert!(session.dataset().unwrap().variable("plan").is_ok());
    }

    #[test]
    fn variable_view_shows_the_dictionary() {
        let session = survey();
        let row = |name: &str| {
            with(&session, name, |v| {
                Field::ALL.map(|field| field_text(v, field))
            })
        };
        let gender = row("gender");
        assert_eq!(gender[..5], ["gender", "Numeric", "F1.0", "1", "0"]);
        assert_eq!(gender[5], "Gender");
        assert!(
            gender[6].starts_with("1 = Male; 2 = Female"),
            "{}",
            gender[6]
        );
        // the display width of the file
        assert_eq!(gender[8..], ["8", "Right", "Nominal", "Input"]);
        // without a display width, the cell is empty
        let mut session = survey();
        session.run("COMPUTE new = 1.", None).unwrap();
        with(&session, "new", |v| {
            assert_eq!(field_text(v, Field::Columns), "")
        });
        assert_eq!(row("plan")[9], "Left");
        assert_eq!(row("signup_date")[1], "Date");
        assert_eq!(row("monthly_spend")[4], "2");
        let plan = row("plan");
        assert_eq!(plan[..4], ["plan", "String", "A10", "10"]);
        assert!(!Field::Width.editable(true) && Field::Width.editable(false));
        assert!(!Field::Type.editable(false));
    }

    #[test]
    fn thousands_marks_are_read_only_when_they_cannot_mean_a_decimal_mark() {
        let ok = |text: &str, comma: bool| typed_number(text, comma).unwrap();
        // period mode: commas between groups of three, with or without a decimal part
        assert_eq!(ok("1,234,567", false), "1234567");
        assert_eq!(ok("1,234.5", false), "1234.5");
        assert_eq!(ok("-12,345,678.25", false), "-12345678.25");
        assert_eq!(ok(" +1,000,000 ", false), "1000000");
        // decimal comma: periods between groups, the comma is the decimal mark
        assert_eq!(ok("1.234.567", true), "1234567");
        assert_eq!(ok("1.234,5", true), "1234.5");
        assert_eq!(ok("-12.345.678,25", true), "-12345678.25");
        // plain numbers are as before
        assert_eq!(ok("1234.5", false), "1234.5");
        assert_eq!(ok("1234,5", true), "1234.5");
        // one mark and nothing after it is a thousands mark or a decimal comma: refused
        let lone = typed_number("1,234", false).unwrap_err();
        assert!(lone.contains("\"1,234\""), "{lone}");
        assert!(lone.contains("thousands mark"), "{lone}");
        // under a decimal comma a lone period keeps its own refusal; a lone comma is a decimal
        assert!(
            typed_number("1.234", true)
                .unwrap_err()
                .contains("decimal mark is a comma")
        );
        assert_eq!(ok("1,234", true), "1.234");
        // groups that are not groups of three are no thousands marks
        for bad in [
            "1,23,456",
            "1234,567.8",
            "1,2345",
            ",234,567",
            "1,234,56",
            "1,234.5.6",
            "1,234,567,",
        ] {
            assert!(typed_number(bad, false).is_err(), "{bad}");
        }
        for bad in ["1.23.456", "1234.567,8", "1.234.567."] {
            assert!(typed_number(bad, true).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_cell_takes_a_pasted_number_with_thousands_marks() {
        let session = survey();
        assert_eq!(
            with(&session, "age", |v| cell_edit(v, 1, "1,234,567")).unwrap(),
            "IF ($CASENUM = 2) age = 1234567."
        );
        assert!(with(&session, "age", |v| cell_edit(v, 1, "1,234")).is_err());
    }

    #[test]
    fn variable_view_edits_become_dictionary_commands() {
        let mut session = survey();
        let edit = |s: &Session, name: &str, field: Field, text: &str| {
            with(s, name, |v| field_edit(v, field, text))
        };
        let cases = [
            (
                "age",
                Field::Label,
                " Age in years ",
                "VARIABLE LABELS age 'Age in years'.",
            ),
            (
                "gender",
                Field::Values,
                "1 = Man; 2 = Woman's; ",
                "VALUE LABELS gender 1 'Man' 2 'Woman''s'.",
            ),
            (
                "plan",
                Field::Values,
                "b = Basic",
                "VALUE LABELS plan 'b' 'Basic'.",
            ),
            ("region", Field::Values, " ", "VALUE LABELS region."),
            (
                "age",
                Field::Missing,
                "98, 99",
                "MISSING VALUES age (98, 99).",
            ),
            (
                "q2_recommend",
                Field::Missing,
                "lo thru -1, 999",
                "MISSING VALUES q2_recommend (LOWEST THRU -1, 999).",
            ),
            (
                "plan",
                Field::Missing,
                "none",
                "MISSING VALUES plan ('none').",
            ),
            (
                "q1_satisfaction",
                Field::Missing,
                "",
                "MISSING VALUES q1_satisfaction ().",
            ),
            (
                "age",
                Field::Measure,
                "Ordinal",
                "VARIABLE LEVEL age (ORDINAL).",
            ),
            (
                "monthly_spend",
                Field::Format,
                "comma10.2",
                "FORMATS monthly_spend (COMMA10.2).",
            ),
            (
                "monthly_spend",
                Field::Decimals,
                "1",
                "FORMATS monthly_spend (COMMA10.1).",
            ),
            ("age", Field::Width, "5", "FORMATS age (F5)."),
            ("plan", Field::Columns, " 12 ", "VARIABLE WIDTH plan (12)."),
            (
                "age",
                Field::Align,
                "Center",
                "VARIABLE ALIGNMENT age (CENTER).",
            ),
            (
                "gender",
                Field::Role,
                "Target",
                "VARIABLE ROLE /TARGET gender.",
            ),
            (
                "resp_id",
                Field::Name,
                "id",
                "RENAME VARIABLES (resp_id = id).",
            ),
        ];
        for (name, field, text, expected) in cases {
            let syntax = edit(&session, name, field, text).unwrap().unwrap();
            assert_eq!(syntax, expected);
            session.run(&syntax, None).unwrap();
        }
        with(&session, "age", |v| {
            assert_eq!(field_text(v, Field::Label), "Age in years");
            assert_eq!(field_text(v, Field::Measure), "Ordinal");
            assert_eq!(field_text(v, Field::Format), "F5.0");
            assert_eq!(field_text(v, Field::Align), "Center");
        });
        with(&session, "plan", |v| {
            assert_eq!(field_text(v, Field::Columns), "12");
        });
        assert_eq!(edit(&session, "plan", Field::Columns, "12").unwrap(), None);
        with(&session, "gender", |v| {
            assert_eq!(field_text(v, Field::Values), "1 = Man; 2 = Woman's");
            assert_eq!(field_text(v, Field::Role), "Target");
        });
        with(&session, "q1_satisfaction", |v| {
            assert_eq!(field_text(v, Field::Missing), "");
        });
        with(&session, "q2_recommend", |v| {
            assert_eq!(field_text(v, Field::Missing), "LO THRU -1, 999");
        });
        assert!(session.dataset().unwrap().variable("id").is_ok());

        // unchanged text runs nothing, bad text says why
        assert_eq!(
            edit(&session, "age", Field::Label, "Age in years").unwrap(),
            None
        );
        for (field, text, error) in [
            (Field::Measure, "big", "choose nominal, ordinal or scale"),
            (Field::Align, "top", "choose left, right or center"),
            (
                Field::Role,
                "main",
                "choose input, target, both, none, partition or split",
            ),
            (
                Field::Columns,
                "0",
                "the number of columns must be at least 1",
            ),
            (
                Field::Columns,
                "wide",
                "the number of columns must be a whole number",
            ),
            (
                Field::Format,
                "8.2",
                "\"8.2\" is not a format such as F8.2 or A20",
            ),
            (Field::Width, "wide", "the width must be a whole number"),
            (
                Field::Values,
                "1 Male",
                "\"1 Male\" needs the form value = label",
            ),
            (Field::Missing, "a, b", "\"a\" is not a number"),
            (Field::Type, "String", "the type cannot be changed here"),
            (Field::Name, " ", "a variable needs a name"),
        ] {
            assert_eq!(edit(&session, "age", field, text).unwrap_err(), error);
        }
    }

    #[test]
    fn a_name_in_the_empty_row_makes_a_numeric_variable() {
        assert_eq!(new_variable(" height ").unwrap(), "NUMERIC height (F8.2).");
        assert_eq!(new_variable("  ").unwrap_err(), "a variable needs a name");
    }
}
