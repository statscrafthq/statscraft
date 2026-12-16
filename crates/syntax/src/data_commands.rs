//! Parsers of the data management commands: COUNT, SORT CASES, RENAME VARIABLES, DELETE
//! VARIABLES, WEIGHT and AGGREGATE.

use crate::ast::{
    Aggregate, AggregateFunction, Aggregation, Autorecode, Command, Count, MissingValue,
    RecodeInput, SortKey, VarItem,
};
use crate::error::SyntaxError;
use crate::lexer::{Punct, TokenKind};
use crate::parser::{PResult, Parser};
use crate::table::matches_keyword;

const AGGREGATE_FUNCTIONS: [(&str, AggregateFunction); 24] = [
    ("SUM", AggregateFunction::Sum),
    ("MEAN", AggregateFunction::Mean),
    ("SD", AggregateFunction::Sd),
    ("MEDIAN", AggregateFunction::Median),
    ("MIN", AggregateFunction::Min),
    ("MAX", AggregateFunction::Max),
    ("FIRST", AggregateFunction::First),
    ("LAST", AggregateFunction::Last),
    ("N", AggregateFunction::N),
    ("NU", AggregateFunction::Nu),
    ("NMISS", AggregateFunction::Nmiss),
    ("NUMISS", AggregateFunction::Numiss),
    ("PGT", AggregateFunction::Pgt),
    ("PLT", AggregateFunction::Plt),
    ("PIN", AggregateFunction::Pin),
    ("POUT", AggregateFunction::Pout),
    ("FGT", AggregateFunction::Fgt),
    ("FLT", AggregateFunction::Flt),
    ("FIN", AggregateFunction::Fin),
    ("FOUT", AggregateFunction::Fout),
    ("CGT", AggregateFunction::Cgt),
    ("CLT", AggregateFunction::Clt),
    ("CIN", AggregateFunction::Cin),
    ("COUT", AggregateFunction::Cout),
];

/// How many values follow the variables of an aggregate function.
fn value_count(function: AggregateFunction) -> usize {
    use AggregateFunction as F;
    match function {
        F::Pgt | F::Plt | F::Fgt | F::Flt | F::Cgt | F::Clt => 1,
        F::Pin | F::Pout | F::Fin | F::Fout | F::Cin | F::Cout => 2,
        _ => 0,
    }
}

fn at_word(p: &Parser) -> bool {
    matches!(p.peek(), Some(TokenKind::Word(_)))
}

/// `(values)` of COUNT: values, ranges, MISSING and SYSMIS, with optional commas.
fn count_values(p: &mut Parser) -> PResult<Vec<RecodeInput>> {
    const EXPECTED: [&str; 4] = ["a value", "a range", "MISSING", "SYSMIS"];
    p.expect(Punct::LParen)?;
    let mut values = Vec::new();
    while !p.at(Punct::RParen) {
        values.push(if p.eat_keyword("MISSING") {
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
                None if values.is_empty() => return Err(p.unexpected(&EXPECTED)),
                None => return Err(p.unexpected(&["a value", "')'"])),
            }
        });
        p.eat(Punct::Comma);
    }
    if values.is_empty() {
        return Err(p.unexpected(&EXPECTED));
    }
    p.pos += 1;
    Ok(values)
}

pub(crate) fn count(p: &mut Parser) -> PResult<Command> {
    let mut counts = Vec::new();
    loop {
        let target = p.name("a target variable")?;
        p.expect(Punct::Eq)?;
        let mut criteria = Vec::new();
        loop {
            let vars = p.var_list()?;
            criteria.push((vars, count_values(p)?));
            if !at_word(p) {
                break;
            }
        }
        counts.push(Count { target, criteria });
        if !p.eat(Punct::Slash) {
            break;
        }
    }
    p.finish(&["a variable name", "'/'"])?;
    Ok(Command::Count(counts))
}

/// `varlist [(A|D)] [varlist [(A|D)] ...]`. A direction covers the variables listed before
/// it, back to the previous direction.
fn sort_keys(p: &mut Parser) -> PResult<Vec<SortKey>> {
    let mut keys = Vec::new();
    loop {
        let vars = p.var_list()?;
        let mut descending = false;
        if p.eat(Punct::LParen) {
            if p.eat_word("D") || p.eat_keyword("DOWN") {
                descending = true;
            } else if !(p.eat_word("A") || p.eat_keyword("UP")) {
                return Err(p.unexpected(&["A", "D"]));
            }
            p.expect(Punct::RParen)?;
        }
        keys.push(SortKey { vars, descending });
        if !at_word(p) {
            return Ok(keys);
        }
    }
}

pub(crate) fn sort_cases(p: &mut Parser) -> PResult<Command> {
    p.eat_word("BY");
    let keys = sort_keys(p)?;
    let mut outfile = None;
    let mut unused_index_options = Vec::new();
    while p.eat(Punct::Slash) {
        let start = p.pos;
        if p.eat_keyword("OUTFILE") {
            p.eat(Punct::Eq);
            outfile = Some(p.file("a quoted file path or a file handle")?);
            unused_index_options.clear();
            loop {
                let option = if p.eat_keyword("INDEX") {
                    p.eat(Punct::Eq);
                    if !p.eat_keyword("NO") && !p.eat_keyword("YES") {
                        return Err(p.unexpected(&["NO", "YES"]));
                    }
                    "INDEX"
                } else if p.eat_keyword("SIZE") {
                    p.eat(Punct::Eq);
                    if !p.eat_keyword("DEFAULT") && p.number().is_none() {
                        return Err(p.unexpected(&["DEFAULT", "a number"]));
                    }
                    "SIZE"
                } else {
                    break;
                };
                if !unused_index_options.contains(&option) {
                    unused_index_options.push(option);
                }
            }
        } else if p.eat_keyword("PASSPROTECT") {
            crate::commands::passprotect_none(p, start, "SORT CASES")?;
        } else {
            return Err(p.subcommand_error("SORT CASES", &["OUTFILE", "PASSPROTECT"]));
        }
    }
    p.finish(&["a variable name", "'('", "'/'"])?;
    Ok(Command::SortCases {
        keys,
        outfile,
        unused_index_options,
    })
}

pub(crate) fn rename_variables(p: &mut Parser) -> PResult<Command> {
    let mut groups = Vec::new();
    loop {
        if p.eat(Punct::LParen) {
            let old = p.var_list()?;
            p.expect(Punct::Eq)?;
            let new = p.var_list()?;
            p.expect(Punct::RParen)?;
            groups.push((old, new));
        } else {
            let old = p.name("a variable name")?;
            p.expect(Punct::Eq).map_err(|e| {
                e.hint("to rename several variables at once write (old1 old2 = new1 new2)")
            })?;
            let new = p.name("a new variable name")?;
            groups.push((vec![VarItem::Name(old)], vec![VarItem::Name(new)]));
        }
        p.eat(Punct::Slash);
        if p.peek().is_none() {
            return Ok(Command::RenameVariables(groups));
        }
    }
}

pub(crate) fn delete_variables(p: &mut Parser) -> PResult<Command> {
    let vars = p.var_list()?;
    p.finish(&["a variable name"])?;
    Ok(Command::DeleteVariables(vars))
}

pub(crate) fn weight(p: &mut Parser) -> PResult<Command> {
    // after BY the word OFF is a variable name
    let variable = if !p.eat_word("BY") && p.eat_word("OFF") {
        None
    } else {
        Some(p.name("a variable name")?)
    };
    p.finish(&[])?;
    Ok(Command::Weight(variable))
}

/// `target ['label'] [target ['label'] ...] = FUNCTION[(varlist)]`
fn aggregation(p: &mut Parser) -> PResult<Aggregation> {
    let mut targets = Vec::new();
    while !p.at(Punct::Eq) {
        let first = p.name("a target variable")?;
        let item = if p.eat_word("TO") {
            VarItem::Range(first, p.name("a target variable")?)
        } else {
            VarItem::Name(first)
        };
        let label = match p.peek() {
            Some(TokenKind::Str(_)) => Some(p.string("a quoted label")?),
            _ => None,
        };
        targets.push((item, label));
        p.eat(Punct::Comma);
    }
    if targets.is_empty() {
        return Err(p.unexpected(&["a target variable"]));
    }
    p.pos += 1;
    let start = p.pos;
    let written = p.name("an aggregate function")?;
    // a period after the name asks for the user-missing values to count as valid
    let include_missing = written.ends_with('.');
    let name = written.strip_suffix('.').unwrap_or(&written).to_string();
    let known = AGGREGATE_FUNCTIONS
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(&name));
    let Some((_, function)) = known else {
        let message = format!(
            "aggregate function {} is not supported",
            name.to_uppercase()
        );
        let mut error = SyntaxError::new(p.span_from(start), message);
        error.expected = AGGREGATE_FUNCTIONS.map(|(name, _)| name.to_string()).into();
        return Err(error);
    };
    let mut values = Vec::new();
    let sources = if p.eat(Punct::LParen) {
        let sources = p.var_list()?;
        // the values of a range function, after a comma or a blank
        for _ in 0..value_count(*function) {
            p.eat(Punct::Comma);
            match p.value() {
                Some(value) => values.push(value),
                None => return Err(p.unexpected(&["a value"])),
            }
        }
        p.expect(Punct::RParen)?;
        sources
    } else if matches!(function, AggregateFunction::N | AggregateFunction::Nu) {
        Vec::new()
    } else {
        return Err(p.unexpected(&["'('"]));
    };
    Ok(Aggregation {
        targets,
        function: *function,
        sources,
        values,
        include_missing,
    })
}

/// Whether `name` is a function of AGGREGATE: only after one does a period belong to the name.
pub(crate) fn is_aggregate_function(name: &str) -> bool {
    AGGREGATE_FUNCTIONS
        .iter()
        .any(|(known, _)| known.eq_ignore_ascii_case(name))
}

pub(crate) fn aggregate(p: &mut Parser) -> PResult<Command> {
    let start = p.pos;
    p.eat(Punct::Slash);
    if !p.eat_keyword("OUTFILE") {
        // without OUTFILE the results are added to the active dataset (manual, basic specification)
        p.pos = start;
        return aggregate_body(p, None, true, false);
    }
    p.eat(Punct::Eq);
    let outfile = if p.eat(Punct::Star) {
        None
    } else {
        Some(crate::files::dataset_or_file(p)?)
    };
    let (mut add_variables, mut overwrite) = (false, false);
    if p.eat_keyword("MODE") {
        p.eat(Punct::Eq);
        if p.eat_keyword("ADDVARIABLES") {
            add_variables = true;
        } else if !p.eat_keyword("REPLACE") {
            return Err(p.unexpected(&["ADDVARIABLES", "REPLACE"]));
        }
    }
    if p.eat_keyword("OVERWRITE") {
        p.eat(Punct::Eq);
        if p.eat_keyword("YES") {
            overwrite = true;
        } else if !p.eat_keyword("NO") {
            return Err(p.unexpected(&["YES", "NO"]));
        }
    }
    aggregate_body(p, outfile, add_variables, overwrite)
}

fn aggregate_body(
    p: &mut Parser,
    outfile: Option<String>,
    add_variables: bool,
    overwrite: bool,
) -> PResult<Command> {
    let mut breaks = Vec::new();
    let mut aggregations = Vec::new();
    let (mut presorted, mut columnwise, mut document) = (false, false, false);
    // the first subcommand may come without its slash, as in `AGGREGATE BREAK=g /m = MEAN(x)`
    let mut first = true;
    while p.eat(Punct::Slash) || (std::mem::take(&mut first) && p.peek().is_some()) {
        first = false;
        let assigns = p.peek_at(1) == Some(&TokenKind::Punct(Punct::Eq));
        // these words are subcommands only where they cannot start a target list
        let bare = matches!(p.peek_at(1), None | Some(TokenKind::Punct(Punct::Slash)));
        let columnwise_keyword =
            matches!(p.peek_at(2), Some(TokenKind::Word(w)) if matches_keyword(w, "COLUMNWISE"));
        if bare && p.at_keyword("PRESORTED") {
            p.pos += 1;
            presorted = true;
            continue;
        }
        if assigns && columnwise_keyword && p.at_keyword("MISSING") {
            p.pos += 3;
            columnwise = true;
            continue;
        }
        if bare && p.at_keyword("DOCUMENT") {
            p.pos += 1;
            document = true;
            continue;
        }
        if assigns && p.at_keyword("BREAK") {
            p.pos += 2;
            breaks.extend(sort_keys(p)?);
        } else {
            aggregations.push(aggregation(p)?);
        }
    }
    p.finish(&["'/'"])?;
    if aggregations.is_empty() {
        return Err(p.unexpected(&["/target = FUNCTION(variable)"]));
    }
    Ok(Command::Aggregate(Aggregate {
        outfile,
        add_variables,
        overwrite,
        document,
        presorted,
        columnwise,
        breaks,
        aggregations,
    }))
}

pub(crate) fn autorecode(p: &mut Parser) -> PResult<Command> {
    p.eat(Punct::Slash);
    if p.eat_keyword("VARIABLES") {
        p.eat(Punct::Eq);
    }
    let variables = p.var_list()?;
    p.expect(Punct::Slash)?;
    if !p.eat_keyword("INTO") {
        return Err(p.unexpected(&["INTO"]));
    }
    p.eat(Punct::Eq);
    let mut command = Autorecode {
        variables,
        into: p.var_list()?,
        blank_missing: false,
        group: false,
        descending: false,
        print: false,
        apply: None,
        save: None,
    };
    while p.eat(Punct::Slash) {
        if p.at_keyword("APPLY") || p.at_keyword("SAVE") {
            let apply = p.at_keyword("APPLY");
            p.pos += 1;
            if !p.eat_keyword("TEMPLATE") {
                return Err(p.unexpected(&["TEMPLATE"]));
            }
            p.eat(Punct::Eq);
            let file = p.string("a quoted file name")?;
            if apply {
                command.apply = Some(file);
            } else {
                command.save = Some(file);
            }
        } else if p.eat_keyword("BLANK") {
            p.eat(Punct::Eq);
            if p.eat_keyword("MISSING") {
                command.blank_missing = true;
            } else if !p.eat_keyword("VALID") {
                return Err(p.unexpected(&["VALID", "MISSING"]));
            }
        } else if p.eat_keyword("GROUP") {
            command.group = true;
        } else if p.eat_keyword("DESCENDING") {
            command.descending = true;
        } else if p.eat_keyword("PRINT") {
            command.print = true;
        } else {
            return Err(p.subcommand_error("AUTORECODE", &[]));
        }
    }
    p.finish(&["'/'"])?;
    Ok(Command::Autorecode(command))
}
