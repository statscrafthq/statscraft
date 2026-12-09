//! SAVE TRANSLATE: the active dataset as a CSV or tab-delimited text file, an Excel 2007
//! workbook, a Stata data file, a SAS transport file or a dBASE III or IV file.

use crate::ast::{Command, FileOption, SaveTranslate, TranslateType};
use crate::error::SyntaxError;
use crate::lexer::{Punct, TokenKind};
use crate::parser::{PResult, Parser};

/// Subcommands of the manual for files Statscraft does not write, each with what it says
/// instead of the generic "unknown subcommand".
const REFUSED: [(&str, &str); 12] = [
    (
        "APPEND",
        "SAVE TRANSLATE writes a new file with one sheet and does not add a sheet to a workbook \
         or rows to a database table, so APPEND is refused; write each sheet to a file of its own",
    ),
    ("CONNECT", ODBC),
    ("ENCRYPTED", ODBC),
    ("UNENCRYPTED", ODBC),
    ("TABLE", ODBC),
    ("SQL", ODBC),
    ("BULKLOADING", ODBC),
    ("ODBCOPTIONS", ODBC),
    (
        "PLATFORM",
        "PLATFORM is for native SAS data files, which SAVE TRANSLATE does not write; the SAS \
         transport file (/TYPE=SAS /VERSION=X) takes no PLATFORM",
    ),
    (
        "VALFILE",
        "VALFILE is refused: SAVE TRANSLATE writes no file of SAS value label statements",
    ),
    ("COMPRESSED", PC),
    ("UNCOMPRESSED", PC),
];

const ODBC: &str = "this subcommand belongs to TYPE=ODBC, a database connection, which SAVE \
                    TRANSLATE does not write";
const PC: &str = "COMPRESSED and UNCOMPRESSED belong to TYPE=PC files, which SAVE TRANSLATE does \
                  not write";

/// One of `choices` as its index, or an error that lists them.
fn choice(p: &mut Parser, choices: &[&str]) -> PResult<usize> {
    p.eat(Punct::Eq);
    match choices.iter().position(|c| p.at_keyword(c)) {
        Some(i) => {
            p.pos += 1;
            Ok(i)
        }
        None => Err(p.unexpected(choices)),
    }
}

/// A quoted single character of TEXTOPTIONS.
fn character(p: &mut Parser, what: &str) -> PResult<char> {
    p.eat(Punct::Eq);
    let start = p.pos;
    let text = p.string(what)?;
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Ok(c),
        _ => Err(SyntaxError::new(
            p.span_from(start),
            format!("the {what} must be one character"),
        )),
    }
}

pub(crate) fn save_translate(p: &mut Parser) -> PResult<Command> {
    let mut command = SaveTranslate {
        outfile: String::new(),
        kind: TranslateType::Csv,
        field_names: None,
        labels: false,
        delimiter: None,
        qualifier: '"',
        decimal_comma: None,
        print_formats: false,
        sheet: None,
        replace: false,
        options: Vec::new(),
        recode_missing: false,
        delete_unselected: false,
        encoding: None,
        bom: true,
        stata_version: 14,
        stata_se: false,
    };
    let mut kind = None;
    let mut version = None;
    let start = p.pos;
    loop {
        p.eat(Punct::Slash);
        if p.peek().is_none() {
            break;
        }
        if let Some(option) = crate::commands::file_option(p)? {
            command.options.push(option);
        } else if p.eat_keyword("OUTFILE") {
            p.eat(Punct::Eq);
            command.outfile = p.file("a quoted file name or a file handle")?;
        } else if p.eat_keyword("TYPE") {
            p.eat(Punct::Eq);
            let Some(TokenKind::Word(w)) = p.peek() else {
                return Err(p.unexpected(&["CSV", "TAB", "XLS", "STATA", "SAS", "DB3", "DB4"]));
            };
            kind = Some((w.to_uppercase(), p.span()));
            p.pos += 1;
        } else if p.eat_keyword("VERSION") {
            p.eat(Punct::Eq);
            version = match p.peek() {
                Some(TokenKind::Number(n)) => Some(n.to_string()),
                Some(TokenKind::Word(w)) if w.eq_ignore_ascii_case("X") => Some("X".into()),
                _ => return Err(p.unexpected(&["a version number such as 12"])),
            };
            p.pos += 1;
        } else if p.eat_keyword("FIELDNAMES") {
            command.field_names = Some(false);
            if p.eat_keyword("VALUE") {
                command.field_names = Some(choice(p, &["NAMES", "LABELS"])? == 1);
            }
        } else if p.eat_keyword("CELLS") {
            command.labels = choice(p, &["VALUES", "LABELS"])? == 1;
        } else if p.eat_keyword("TEXTOPTIONS") {
            loop {
                if p.eat_keyword("DELIMITER") {
                    command.delimiter = Some(character(p, "delimiter")?);
                } else if p.eat_keyword("QUALIFIER") {
                    command.qualifier = character(p, "qualifier")?;
                } else if p.eat_keyword("DECIMAL") {
                    command.decimal_comma = Some(choice(p, &["DOT", "COMMA"])? == 1);
                } else if p.eat_keyword("FORMAT") {
                    command.print_formats = choice(p, &["PLAIN", "VARIABLE"])? == 1;
                } else {
                    break;
                }
            }
        } else if p.eat_keyword("EXCELOPTIONS") {
            if !p.eat_keyword("SHEET") {
                return Err(p.unexpected(&["SHEET"]));
            }
            p.eat(Punct::Eq);
            let at = p.pos;
            let name = p.string("a quoted sheet name")?;
            let bad = name.chars().count() > 31
                || name.trim().is_empty()
                || name.contains(['/', '\\', '?', '[', ']', '*', ':']);
            if bad {
                return Err(SyntaxError::new(
                    p.span_from(at),
                    "a sheet name has 1 to 31 characters and none of / \\ ? [ ] * :",
                ));
            }
            command.sheet = Some(name);
        } else if p.eat_keyword("REPLACE") {
            command.replace = true;
        } else if p.eat_keyword("MAP") {
            command.options.push(FileOption::Map);
        } else if p.eat_keyword("EDITION") {
            command.stata_se = choice(p, &["INTERCOOLED", "SE"])? == 1;
        } else if p.eat_keyword("UNSELECTED") {
            p.eat(Punct::Eq);
            if p.eat_keyword("DELETE") {
                command.delete_unselected = true;
            } else {
                p.eat_keyword("RETAIN");
            }
        } else if p.eat_keyword("MISSING") {
            command.recode_missing = choice(p, &["IGNORE", "RECODE"])? == 1;
        } else if p.eat_keyword("ENCODING") {
            p.eat(Punct::Eq);
            command.encoding = Some(p.string("a quoted encoding")?);
            if p.eat_keyword("BOM") {
                command.bom = choice(p, &["YES", "NO"])? == 0;
            }
        } else {
            if let Some((_, message)) = REFUSED.iter().find(|(name, _)| p.at_keyword(name)) {
                return Err(SyntaxError::new(p.span(), *message));
            }
            return Err(p.subcommand_error("SAVE TRANSLATE", &[]));
        }
    }
    let span = p.span_from(start);
    if command.outfile.is_empty() {
        return Err(SyntaxError::new(
            span,
            "SAVE TRANSLATE needs OUTFILE='name'",
        ));
    }
    let extension = std::path::Path::new(&command.outfile)
        .extension()
        .map(|e| e.to_string_lossy().to_uppercase());
    let (name, span) = match kind {
        Some(kind) => kind,
        None => match extension.as_deref() {
            Some(e @ ("CSV" | "XLSX" | "XLS")) => (e.to_string(), span),
            Some("DTA") => ("STATA".to_string(), span),
            _ => {
                return Err(SyntaxError::new(
                    span,
                    "SAVE TRANSLATE needs /TYPE=CSV, TAB, STATA, SAS /VERSION=X, DB3, DB4 or XLS /VERSION=12",
                ));
            }
        },
    };
    command.kind = match name.as_str() {
        "CSV" => TranslateType::Csv,
        "TAB" => TranslateType::Tab,
        // XLSX is not a type of the manual; it stands for XLS /VERSION=12
        "XLSX" => TranslateType::Xlsx,
        "XLS" if version.as_deref() == Some("12") => TranslateType::Xlsx,
        "XLS" if version.is_none() && extension.as_deref() == Some("XLSX") => TranslateType::Xlsx,
        "XLS" => {
            return Err(SyntaxError::new(
                span,
                "Statscraft writes Excel 2007 and later workbooks: use /VERSION=12 and a .xlsx file",
            ));
        }
        "STATA" => {
            command.stata_version = match version.as_deref().map(str::parse::<u32>) {
                None => 14,
                Some(Ok(v @ 8..)) => v,
                Some(Ok(4..=7)) => {
                    return Err(SyntaxError::new(
                        span,
                        "files for Stata 4 to 7 are not supported; use /VERSION=8 or later",
                    ));
                }
                _ => {
                    return Err(SyntaxError::new(
                        span,
                        "TYPE=STATA takes /VERSION=8 to 14 (default 14)",
                    ));
                }
            };
            TranslateType::Stata
        }
        "DB3" => TranslateType::Dbase3,
        "DB4" => TranslateType::Dbase4,
        "SAS" if version.as_deref() == Some("X") => TranslateType::SasTransport,
        "SAS" => {
            return Err(SyntaxError::new(
                span,
                "Statscraft writes SAS transport files: use /TYPE=SAS /VERSION=X",
            ));
        }
        "DB2" | "ODBC" | "PC" | "SYM" | "SLK" | "WKS" | "WK1" | "WK3" => {
            return Err(SyntaxError::new(
                span,
                format!(
                    "SAVE TRANSLATE /TYPE={name} is not supported; write CSV, TAB, STATA, SAS /VERSION=X, DB3, DB4 or XLS \
                     /VERSION=12"
                ),
            ));
        }
        other => {
            return Err(SyntaxError::new(
                span,
                format!("unknown SAVE TRANSLATE type {other}"),
            ));
        }
    };
    if command.kind == TranslateType::Xlsx && command.encoding.is_some() {
        return Err(SyntaxError::new(
            span,
            "ENCODING applies to TYPE=CSV and TAB; a workbook is always Unicode",
        ));
    }
    if matches!(command.kind, TranslateType::Dbase3 | TranslateType::Dbase4)
        && command.encoding.is_some()
    {
        return Err(SyntaxError::new(
            span,
            "ENCODING applies to TYPE=CSV, TAB and STATA; a dBASE file holds Windows Latin-1 text",
        ));
    }
    if command.kind == TranslateType::SasTransport && command.encoding.is_some() {
        return Err(SyntaxError::new(
            span,
            "ENCODING applies to TYPE=CSV, TAB and STATA; a SAS transport file holds Windows Latin-1 text",
        ));
    }
    let decimal = command
        .decimal_comma
        .map(|comma| if comma { ',' } else { '.' });
    let clash = Some(command.qualifier) == command.delimiter
        || (decimal.is_some() && [command.delimiter, Some(command.qualifier)].contains(&decimal));
    if clash {
        return Err(SyntaxError::new(
            span,
            "the delimiter, qualifier and decimal mark must all differ",
        ));
    }
    Ok(Command::SaveTranslate(command))
}
