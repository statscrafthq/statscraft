//! One parser per supported command. Each receives the tokens after the command name.

use crate::ast::{
    Command, Compression, FileOption, Format, FormatType, Level, MissingValue, Recode, RecodeInput,
    RecodeMapping, RecodeOutput, ValueLabels, VarItem,
};
use crate::error::SyntaxError;
use crate::lexer::{Punct, TokenKind};
use crate::parser::{PResult, Parser};

const FILE_SUBCOMMANDS: [&str; 6] = [
    "KEEP",
    "DROP",
    "RENAME",
    "NAMES",
    "PERMISSIONS",
    "UNSELECTED",
];

const SAVE_SUBCOMMANDS: &[&str] = &[
    "KEEP",
    "DROP",
    "RENAME",
    "MAP",
    "UNSELECTED",
    "PERMISSIONS",
    "VERSION",
    "PASSPROTECT",
    "COMPRESSED",
    "UNCOMPRESSED",
    "ZCOMPRESSED",
];

/// `[/]KEYWORD[=]'path'`
fn file_path(p: &mut Parser, keyword: &str) -> PResult<String> {
    p.eat(Punct::Slash);
    if !p.eat_keyword(keyword) {
        return Err(p.unexpected(&[keyword]));
    }
    p.eat(Punct::Eq);
    p.file("a quoted file path or a file handle")
}

/// `/KEEP=varlist`, `/DROP=varlist` or `/RENAME=(old = new)`, with the parser after the slash.
pub(crate) fn file_option(p: &mut Parser) -> PResult<Option<FileOption>> {
    Ok(Some(if p.eat_keyword("KEEP") {
        p.eat(Punct::Eq);
        FileOption::Keep(p.var_list()?)
    } else if p.eat_keyword("DROP") {
        p.eat(Punct::Eq);
        FileOption::Drop(p.var_list()?)
    } else if p.eat_keyword("RENAME") {
        p.eat(Punct::Eq);
        FileOption::Rename(crate::files::renames(p)?)
    } else if p.eat_keyword("MAP") {
        FileOption::Map
    } else {
        return Ok(None);
    }))
}

pub(crate) fn get(p: &mut Parser) -> PResult<Command> {
    let file = file_path(p, "FILE")?;
    let (mut lock, mut password) = (false, false);
    loop {
        if p.eat_keyword("LOCK") {
            p.eat(Punct::Eq);
            if !p.eat_keyword("YES") && !p.eat_keyword("NO") {
                return Err(p.unexpected(&["YES", "NO"]));
            }
            lock = true;
        } else if read_file_password(p)? {
            password = true;
        } else {
            break;
        }
    }
    let mut options = Vec::new();
    while p.eat(Punct::Slash) {
        match file_option(p)? {
            Some(option) => options.push(option),
            None => return Err(p.subcommand_error("GET", &FILE_SUBCOMMANDS)),
        }
    }
    p.finish(&["'/'"])?;
    Ok(Command::Get {
        file,
        options,
        lock,
        password,
    })
}

pub(crate) fn read_file_password(p: &mut Parser) -> PResult<bool> {
    if !p.eat_keyword("PASSWORD") {
        return Ok(false);
    }
    p.eat(Punct::Eq);
    p.string("a quoted password")?;
    Ok(true)
}

/// Reads UNSELECTED's optional value and returns whether to delete excluded cases.
pub(crate) fn unselected(p: &mut Parser) -> PResult<bool> {
    let has_equals = p.eat(Punct::Eq);
    if p.eat_keyword("DELETE") {
        Ok(true)
    } else if p.eat_keyword("RETAIN") || !has_equals {
        Ok(false)
    } else {
        Err(p.unexpected(&["RETAIN", "DELETE"]))
    }
}

pub(crate) fn save(p: &mut Parser) -> PResult<Command> {
    let outfile = file_path(p, "OUTFILE")?;
    let mut compression = None;
    let mut options = Vec::new();
    let mut delete_unselected = None;
    let mut read_only = None;
    while p.eat(Punct::Slash) {
        let start = p.pos;
        if let Some(option) = file_option(p)? {
            options.push(option);
            continue;
        }
        if p.eat_keyword("PERMISSIONS") {
            p.eat(Punct::Eq);
            read_only = Some(crate::output::read_only(p)?);
            continue;
        }
        if p.eat_keyword("VERSION") {
            let has_equals = p.eat(Punct::Eq);
            let version = p.number();
            if has_equals && version.is_none() {
                return Err(p.unexpected(&["3"]));
            }
            if version.is_some_and(|version| version != 3.0) {
                return Err(SyntaxError::new(
                    p.span_from(start),
                    "SAVE supports VERSION=3 only",
                ));
            }
            continue;
        }
        if p.eat_keyword("PASSPROTECT") {
            passprotect_none(p, start, "SAVE")?;
            continue;
        }
        if p.at_keyword("NAMES") {
            return Err(SyntaxError::new(
                p.span(),
                "SAVE does not list short names with NAMES",
            ));
        }
        if p.eat_keyword("UNSELECTED") {
            if delete_unselected.is_some() {
                return Err(SyntaxError::new(
                    p.span_from(p.pos - 1),
                    "UNSELECTED of SAVE is given only once",
                ));
            }
            delete_unselected = Some(unselected(p)?);
            continue;
        }
        compression = Some(if p.eat_keyword("COMPRESSED") {
            Compression::Compressed
        } else if p.eat_keyword("UNCOMPRESSED") {
            Compression::Uncompressed
        } else if p.eat_keyword("ZCOMPRESSED") {
            Compression::ZCompressed
        } else {
            return Err(p.subcommand_error("SAVE", SAVE_SUBCOMMANDS));
        });
    }
    p.finish(&["'/'"])?;
    Ok(Command::Save {
        outfile,
        compression,
        options,
        delete_unselected: delete_unselected.unwrap_or(false),
        read_only,
    })
}

pub(crate) fn passprotect_none(p: &mut Parser, start: usize, command: &str) -> PResult<()> {
    if !p.eat_keyword("PASSWORD") {
        return Err(p.unexpected(&["PASSWORD"]));
    }
    p.eat(Punct::Eq);
    if !p.eat_keyword("NONE") {
        return Err(SyntaxError::new(
            p.span_from(start),
            format!("{command} cannot encrypt data files. Use PASSPROTECT PASSWORD=NONE"),
        ));
    }
    if p.eat_keyword("ENCRYPTEDPW") {
        p.eat(Punct::Eq);
        if !p.eat_keyword("NO") && !p.eat_keyword("YES") {
            return Err(p.unexpected(&["NO", "YES"]));
        }
    }
    Ok(())
}

pub(crate) fn variable_labels(p: &mut Parser) -> PResult<Command> {
    let mut labels = Vec::new();
    loop {
        let var = p.name("a variable name")?;
        labels.push((var, p.string("a quoted label")?));
        p.eat(Punct::Slash);
        if p.peek().is_none() {
            return Ok(Command::VariableLabels(labels));
        }
    }
}

pub(crate) fn value_labels(p: &mut Parser) -> PResult<Command> {
    let mut groups = Vec::new();
    p.eat(Punct::Eq);
    p.eat(Punct::Slash);
    loop {
        let vars = p.var_list()?;
        let mut labels = Vec::new();
        while let Some(value) = p.value() {
            labels.push((value, p.string("a quoted label")?));
        }
        groups.push(ValueLabels { vars, labels });
        if !p.eat(Punct::Slash) {
            break;
        }
    }
    p.finish(&["a value", "'/'"]).map_err(|e| {
        e.hint("each value needs a quoted label; start another variable group with '/'")
    })?;
    Ok(Command::ValueLabels(groups))
}

/// `varlist (item) [/] varlist (item) ...`
fn groups<T>(
    p: &mut Parser,
    item: impl Fn(&mut Parser) -> PResult<T>,
) -> PResult<Vec<(Vec<VarItem>, T)>> {
    let mut out = Vec::new();
    loop {
        let vars = p.var_list()?;
        p.expect(Punct::LParen)?;
        let value = item(p)?;
        p.expect(Punct::RParen)?;
        out.push((vars, value));
        p.eat(Punct::Slash);
        if p.peek().is_none() {
            return Ok(out);
        }
    }
}

pub(crate) fn missing_values(p: &mut Parser) -> PResult<Command> {
    groups(p, |p| {
        let start = p.pos;
        let mut values = Vec::new();
        while let Some(value) = missing_value(p)? {
            values.push(value);
            p.eat(Punct::Comma);
        }
        if !p.at(Punct::RParen) {
            return Err(p.unexpected(&["a value", "a range", "')'"]));
        }
        let ranges = values
            .iter()
            .filter(|v| matches!(v, MissingValue::Range(..) | MissingValue::QuotedRange(..)))
            .count();
        let limit = if ranges == 0 { 3 } else { 2 };
        if ranges > 1 || values.len() > limit {
            return Err(SyntaxError::new(
                p.span_from(start),
                "too many missing values: at most three values, or one range and one value",
            ));
        }
        Ok(values)
    })
    .map(Command::MissingValues)
}

fn missing_value(p: &mut Parser) -> PResult<Option<MissingValue>> {
    let start = p.pos;
    let low = if p.eat_word("LO") || p.eat_keyword("LOWEST") {
        None
    } else if let Some(TokenKind::Str(text)) = p.peek() {
        let text = text.clone();
        p.pos += 1;
        Some(text)
    } else {
        return p.value_or_range();
    };
    if !p.eat_keyword("THRU") || (low.is_none() && !matches!(p.peek(), Some(TokenKind::Str(_)))) {
        p.pos = start;
        return p.value_or_range();
    }
    let high = if p.eat_word("HI") || p.eat_keyword("HIGHEST") {
        None
    } else {
        Some(p.string("a quoted value or HIGHEST")?)
    };
    Ok(Some(MissingValue::QuotedRange(low, high)))
}

pub(crate) fn variable_level(p: &mut Parser) -> PResult<Command> {
    groups(p, |p| {
        if p.eat_keyword("SCALE") {
            Ok(Level::Scale)
        } else if p.eat_keyword("ORDINAL") {
            Ok(Level::Ordinal)
        } else if p.eat_keyword("NOMINAL") {
            Ok(Level::Nominal)
        } else {
            Err(p.unexpected(&["SCALE", "ORDINAL", "NOMINAL"]))
        }
    })
    .map(Command::VariableLevel)
}

pub(crate) fn variable_width(p: &mut Parser) -> PResult<Command> {
    groups(p, |p| match p.peek() {
        Some(TokenKind::Number(n)) if n.fract() == 0.0 && *n >= 1.0 && *n <= 1e6 => {
            let n = *n as u32;
            p.pos += 1;
            Ok(n)
        }
        _ => Err(p.unexpected(&["a column width of at least 1"])),
    })
    .map(Command::VariableWidth)
}

/// `F8.2`, `A20`, `DATE11`: type letters, a width and optional decimals.
pub(crate) fn format(text: &str) -> Result<Format, String> {
    let digits = text.find(|c: char| !c.is_ascii_alphabetic());
    let (name, size) = text.split_at(digits.unwrap_or(text.len()));
    let kind = FormatType::from_name(name)
        .ok_or_else(|| format!("unknown format type in {}", text.to_uppercase()))?;
    let (width, decimals) = size.split_once('.').unwrap_or((size, "0"));
    match (width.parse(), decimals.parse()) {
        (Ok(width), Ok(decimals)) => Ok(Format {
            kind,
            width,
            decimals,
        }),
        _ => Err(format!(
            "invalid format {}: write the type, a width and optional decimals",
            text.to_uppercase()
        )),
    }
}

pub(crate) fn formats(p: &mut Parser) -> PResult<Command> {
    groups(p, |p| {
        let example = "a format such as F8.2";
        let Some(TokenKind::Word(word)) = p.peek() else {
            return Err(p.unexpected(&[example]));
        };
        let parsed = format(word).map_err(|message| {
            let mut error = SyntaxError::new(p.span(), message);
            error.expected = vec![example.to_string()];
            error
        })?;
        p.pos += 1;
        Ok(parsed)
    })
    .map(Command::Formats)
}

pub(crate) fn execute(p: &mut Parser) -> PResult<Command> {
    p.finish(&[])?;
    Ok(Command::Execute)
}

/// `target = expression` or `vector(index) = expression` to the end of the command.
fn assignment(p: &mut Parser) -> PResult<(String, Option<crate::ast::Expr>, crate::ast::Expr)> {
    let target = p.name("a target variable")?;
    let index = if p.eat(Punct::LParen) {
        let index = p.expr()?;
        p.expect(Punct::RParen)?;
        Some(index)
    } else {
        None
    };
    p.expect(Punct::Eq)?;
    let expr = p.expr()?;
    p.finish(&["an operator"])?;
    Ok((target, index, expr))
}

pub(crate) fn compute(p: &mut Parser) -> PResult<Command> {
    Ok(match assignment(p)? {
        (target, None, expr) => Command::Compute { target, expr },
        (vector, Some(index), expr) => Command::VectorAssign {
            condition: None,
            vector,
            index,
            expr,
        },
    })
}

pub(crate) fn if_command(p: &mut Parser) -> PResult<Command> {
    let condition = p.expr()?;
    Ok(match assignment(p)? {
        (target, None, expr) => Command::If {
            condition,
            target,
            expr,
        },
        (vector, Some(index), expr) => Command::VectorAssign {
            condition: Some(condition),
            vector,
            index,
            expr,
        },
    })
}

pub(crate) fn select_if(p: &mut Parser) -> PResult<Command> {
    let condition = p.expr()?;
    p.finish(&["an operator"])?;
    Ok(Command::SelectIf(condition))
}

fn recode_mapping(p: &mut Parser) -> PResult<RecodeMapping> {
    if p.eat_keyword("CONVERT") {
        return Ok(RecodeMapping {
            inputs: vec![RecodeInput::Convert],
            output: RecodeOutput::Sysmis,
        });
    }
    let mut inputs = Vec::new();
    while !p.at(Punct::Eq) {
        inputs.push(if p.eat_keyword("ELSE") {
            RecodeInput::Else
        } else if p.eat_keyword("MISSING") {
            RecodeInput::Missing
        } else if p.eat_keyword("SYSMIS") {
            RecodeInput::Sysmis
        } else {
            match p.value_or_range()? {
                Some(MissingValue::Value(value)) => RecodeInput::Value(value),
                Some(MissingValue::Range(low, high)) => RecodeInput::Range(low, high),
                Some(MissingValue::QuotedRange(..)) => {
                    unreachable!("only MISSING VALUES reads quoted ranges")
                }
                None if inputs.is_empty() => {
                    return Err(p.unexpected(&["a value", "a range", "MISSING", "SYSMIS", "ELSE"]));
                }
                None => return Err(p.unexpected(&["a value", "'='"])),
            }
        });
        p.eat(Punct::Comma);
    }
    if inputs.is_empty() {
        return Err(p.unexpected(&["a value", "a range", "MISSING", "SYSMIS", "ELSE"]));
    }
    p.pos += 1;
    let output = if p.eat_keyword("COPY") {
        RecodeOutput::Copy
    } else if p.eat_keyword("SYSMIS") {
        RecodeOutput::Sysmis
    } else if let Some(value) = p.value() {
        RecodeOutput::Value(value)
    } else {
        return Err(p.unexpected(&["a value", "SYSMIS", "COPY"]));
    };
    Ok(RecodeMapping { inputs, output })
}

pub(crate) fn recode(p: &mut Parser) -> PResult<Command> {
    let mut groups = Vec::new();
    loop {
        let vars = p.var_list()?;
        let mut mappings = Vec::new();
        while p.eat(Punct::LParen) {
            mappings.push(recode_mapping(p)?);
            p.expect(Punct::RParen)?;
        }
        if mappings.is_empty() {
            return Err(p.unexpected(&["'('"]));
        }
        let into = if p.eat_keyword("INTO") {
            p.var_list()?
        } else {
            Vec::new()
        };
        groups.push(Recode {
            vars,
            mappings,
            into,
        });
        if !p.eat(Punct::Slash) {
            break;
        }
    }
    p.finish(&["'('", "INTO", "'/'"])?;
    Ok(Command::Recode(groups))
}

/// `(F8.2)`
fn format_in_parens(p: &mut Parser) -> PResult<Format> {
    let example = "a format such as F8.2 or A20";
    p.expect(Punct::LParen)?;
    let Some(TokenKind::Word(word)) = p.peek() else {
        return Err(p.unexpected(&[example]));
    };
    let parsed = format(word).map_err(|message| {
        let mut error = SyntaxError::new(p.span(), message);
        error.expected = vec![example.to_string()];
        error
    })?;
    p.pos += 1;
    p.expect(Punct::RParen)?;
    Ok(parsed)
}

/// `names [(format)] [/ names [(format)] ...]` for the commands that declare new variables.
/// `string` says which kind of format the command takes; only a numeric one may be left out.
fn declarations(p: &mut Parser, string: bool) -> PResult<Vec<(Vec<String>, Option<Format>)>> {
    let mut groups = Vec::new();
    loop {
        let mut names = vec![p.name("a new variable name")?];
        loop {
            if p.eat_word("TO") {
                let start = p.pos;
                let last = p.name("a new variable name")?;
                let first = names.pop().expect("one name at least");
                let numbered = crate::data_list::numbered_names(&first, &last)
                    .map_err(|message| SyntaxError::new(p.span_from(start - 2), message))?;
                names.extend(numbered);
            } else if p.eat(Punct::Comma) || matches!(p.peek(), Some(TokenKind::Word(_))) {
                names.push(p.name("a new variable name")?);
            } else {
                break;
            }
        }
        let start = p.pos;
        let format = if string || p.at(Punct::LParen) {
            Some(format_in_parens(p)?)
        } else {
            None
        };
        let fits = |f: &Format| match string {
            true => f.kind == FormatType::A,
            false => !matches!(f.kind, FormatType::A | FormatType::Ahex),
        };
        if !format.as_ref().is_none_or(fits) {
            let message = if string {
                "STRING needs an A format such as A20"
            } else {
                "NUMERIC needs a numeric format such as F8.2"
            };
            return Err(SyntaxError::new(p.span_from(start), message));
        }
        groups.push((names, format));
        if !p.eat(Punct::Slash) {
            break;
        }
    }
    p.finish(&["'/'"])?;
    Ok(groups)
}

pub(crate) fn string(p: &mut Parser) -> PResult<Command> {
    let groups = declarations(p, true)?;
    let with_format = |(names, format): (_, Option<Format>)| format.map(|f| (names, f));
    Ok(Command::String(
        groups.into_iter().filter_map(with_format).collect(),
    ))
}

pub(crate) fn numeric(p: &mut Parser) -> PResult<Command> {
    declarations(p, false).map(Command::Numeric)
}

pub(crate) fn do_if(p: &mut Parser) -> PResult<Command> {
    let condition = p.expr()?;
    p.finish(&["an operator"])?;
    Ok(Command::DoIf(condition))
}

pub(crate) fn else_if(p: &mut Parser) -> PResult<Command> {
    let condition = p.expr()?;
    p.finish(&["an operator"])?;
    Ok(Command::ElseIf(condition))
}

pub(crate) fn else_command(p: &mut Parser) -> PResult<Command> {
    p.finish(&[])?;
    Ok(Command::Else)
}

pub(crate) fn end_if(p: &mut Parser) -> PResult<Command> {
    p.finish(&[])?;
    Ok(Command::EndIf)
}
