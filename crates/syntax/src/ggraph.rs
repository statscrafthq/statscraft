//! Parser of GGRAPH and of the chart program between BEGIN GPL and END GPL.
//!
//! Rules taken from the manual:
//! - Subcommands and keywords are written in full and come in any order; GRAPHDATASET and
//!   GRAPHSPEC repeat. The equals signs, brackets and parentheses are required.
//! - GRAPHDATASET: NAME (required), DATASET, VARIABLES, DATAFILTER, TRANSFORM, MISSING,
//!   REPORTMISSING and CASELIMIT. The same NAME given twice: the last one counts.
//! - VARIABLES: variables (ALL and TO allowed) and functions in any order. A variable may carry
//!   [NAME="new" LEVEL=SCALE|NOMINAL|ORDINAL]; a function [NAME="new"]. A function's default
//!   name is its name in capitals followed by its arguments, joined by underscores.
//! - The error interval functions MEANCI, MEDIANCI (level), MEANSD, MEANSE (multiplier) and
//!   COUNTCI (level) have three values: the summary and its high and low end, named after the
//!   function's default name with _HIGH and _LOW unless [HIGH= LOW=] say otherwise (NAME renames
//!   the summary only). A level runs from 50 to below 100; a multiplier is a whole number above 0.
//! - A function among the variables makes the data a summary by the other variables;
//!   CASEVALUE keeps one row per case and does not mix with the summary functions.
//! - GRAPHSPEC SOURCE=INLINE takes its chart program from the BEGIN GPL block that follows;
//!   SOURCE=GPLFILE("file") reads it from a file. DATASET=name takes the graph dataset from an
//!   open dataset other than the active one; DATASET=* is the active one.
//! - A multiple response set ($name, with an optional [NAME="new"]) may stand among the
//!   variables; it needs a function other than CASEVALUE. RESPONSES() counts the responses of a
//!   dichotomy set, RESPONSES(DUP) or RESPONSES(NODUP) those of a category set (NODUP when no
//!   argument is given); RESPONSES needs a set in the list.
//! - DATAFILTER=var(VALUES=list | ALL [UNLABELED=INCLUDE | EXCLUDE]) ...: one entry per
//!   variable, a single name each (no ALL or TO). Values are numbers, words or quoted text; a
//!   value ALL is written in quotes.
//!
//! The chart program is read into statements of a kind (SOURCE, DATA, ELEMENT and so on) with
//! one expression each; what the statements mean is up to the engine. A statement that cannot
//! be read is kept without its expression, so the engine can name it in a warning.

use crate::ast::{Command, VarItem};
use crate::error::{Span, SyntaxError};
use crate::graph::GraphFunction as F;
use crate::lexer::{Punct, TokenKind};
use crate::parser::{PResult, Parser};

#[derive(Debug, Clone, PartialEq)]
pub struct Ggraph {
    pub datasets: Vec<GraphDataset>,
    /// One per GRAPHSPEC, each an inline chart program, in order.
    pub specs: Vec<GraphSpec>,
    /// Keywords and subcommands read but not applied, for a warning.
    pub skipped: Vec<String>,
    /// The programs of the BEGIN GPL blocks after the command, one per spec; the engine adds
    /// them as the blocks arrive.
    pub programs: Vec<GplProgram>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphDataset {
    pub name: String,
    pub items: Vec<GraphItem>,
    /// TRANSFORM=VARSTOCASES: the names of its columns.
    pub to_cases: Option<ToCases>,
    pub listwise: bool,
    pub report_missing: bool,
    pub case_limit: usize,
    /// DATAFILTER, one entry per variable.
    pub filters: Vec<DataFilter>,
    /// DATASET=name; None for the active dataset (no DATASET, or DATASET=*).
    pub dataset: Option<String>,
}

/// One variable of DATAFILTER: the values it keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct DataFilter {
    pub variable: String,
    /// The listed values; None for VALUES=ALL.
    pub values: Option<Vec<FilterValue>>,
    /// UNLABELED=INCLUDE (the default) or EXCLUDE.
    pub unlabeled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FilterValue {
    Number(f64),
    Text(String),
}

/// The columns TRANSFORM=VARSTOCASES makes; the bounds hold the ends of an error interval
/// function and stay empty for the other functions.
#[derive(Debug, Clone, PartialEq)]
pub struct ToCases {
    pub summary: String,
    pub index: String,
    pub high: String,
    pub low: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GraphItem {
    /// Variables; `name` and `scale` (LEVEL=SCALE: Some(true), NOMINAL or ORDINAL: Some(false))
    /// come from the qualifier.
    Variables {
        item: VarItem,
        name: Option<String>,
        scale: Option<bool>,
    },
    /// A multiple response set, its name with the "$"; `name` comes from [NAME="new"].
    Set { set: String, name: Option<String> },
    Function {
        stat: GraphStat,
        variable: Option<String>,
        /// The name the chart program uses for its column.
        name: String,
        /// The names of the high and the low end for an error interval function.
        bounds: Option<Bounds>,
    },
}

/// The names of the two ends an error interval function adds to the summary.
#[derive(Debug, Clone, PartialEq)]
pub struct Bounds {
    pub high: String,
    pub low: String,
}

/// The error interval functions: the value and its interval, by the rules of GRAPH's INTERVAL.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ErrorFn {
    /// A count with a confidence interval at this level.
    CountCi(f64),
    /// A median with a confidence interval at this level.
    MedianCi(f64),
    /// A mean with a confidence interval at this level.
    MeanCi(f64),
    /// A mean with this many standard deviations on each side.
    MeanSd(f64),
    /// A mean with this many standard errors on each side.
    MeanSe(f64),
}

/// A function of VARIABLES.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GraphStat {
    /// One row per case with the variable's value.
    CaseValue,
    /// COUNT and the summary functions that GRAPH shares.
    Graph(F),
    Nle(f64),
    Ple(f64),
    Neq(f64),
    Peq(f64),
    Nge(f64),
    Pge(f64),
    Error(ErrorFn),
    /// RESPONSES: the responses of the multiple response sets of the list; Some(true) for DUP,
    /// Some(false) for NODUP, None without an argument.
    Responses(Option<bool>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphSpec {
    /// LABEL: the name of the chart in the outline.
    pub label: Option<String>,
    /// SOURCE=GPLFILE: the file of the chart program; None for SOURCE=INLINE.
    pub file: Option<String>,
}

/// The statements between BEGIN GPL and END GPL.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GplProgram {
    pub statements: Vec<GplStatement>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GplStatement {
    /// In capitals: SOURCE, DATA, ELEMENT and so on.
    pub kind: String,
    pub line: u32,
    /// None when the statement could not be read.
    pub body: Option<GplExpr>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GplExpr {
    /// A function with its arguments; the name in lower case, as `unit.category`.
    Call(String, Vec<GplExpr>),
    /// A name without parentheses: a variable of the program or a constant like `shape.square`.
    Name(String),
    Str(String),
    Number(f64),
    /// `name = expression`.
    Assign(String, Box<GplExpr>),
    /// The graph algebra: `*` crosses, `+` blends, `/` nests.
    Op(char, Box<GplExpr>, Box<GplExpr>),
}

impl GplExpr {
    /// The name of a call or a plain name.
    pub fn head(&self) -> &str {
        match self {
            GplExpr::Call(name, _) | GplExpr::Name(name) | GplExpr::Assign(name, _) => name,
            GplExpr::Str(text) => text,
            _ => "",
        }
    }
}

/// (name, takes a variable, how many numbers follow)
const FUNCTIONS: [(&str, bool, usize); 31] = [
    ("COUNT", false, 0),
    ("CASEVALUE", true, 0),
    ("MINIMUM", true, 0),
    ("MAXIMUM", true, 0),
    ("VALIDN", true, 0),
    ("SUM", true, 0),
    ("MEAN", true, 0),
    ("STDDEV", true, 0),
    ("VARIANCE", true, 0),
    ("MEDIAN", true, 0),
    ("GMEDIAN", true, 0),
    ("MODE", true, 0),
    ("PTILE", true, 1),
    ("GPTILE", true, 1),
    ("PLT", true, 1),
    ("PGT", true, 1),
    ("NLT", true, 1),
    ("NGT", true, 1),
    ("NLE", true, 1),
    ("PLE", true, 1),
    ("NEQ", true, 1),
    ("PEQ", true, 1),
    ("NGE", true, 1),
    ("PGE", true, 1),
    ("PIN", true, 2),
    ("NIN", true, 2),
    ("COUNTCI", false, 1),
    ("MEDIANCI", true, 1),
    ("MEANCI", true, 1),
    ("MEANSD", true, 1),
    ("MEANSE", true, 1),
];

fn word<'a>(p: &Parser<'a>) -> Option<&'a str> {
    match p.peek() {
        Some(TokenKind::Word(w)) => Some(w),
        _ => None,
    }
}

/// `KEYWORD=` written in full.
fn keyword(p: &mut Parser, name: &str) -> PResult<bool> {
    if !p.eat_word(name) {
        return Ok(false);
    }
    p.expect(Punct::Eq)?;
    Ok(true)
}

fn not_yet(span: Span, what: &str) -> SyntaxError {
    SyntaxError::new(span, format!("{what} of GGRAPH is not supported"))
}

/// Skips one value: a word, string or number with any bracketed or parenthesized groups
/// right after it.
fn skip_value(p: &mut Parser) -> PResult<()> {
    if !p.at(Punct::LBracket) && !p.at(Punct::LParen) {
        if p.peek().is_none() || p.at(Punct::Slash) {
            return Err(p.unexpected(&["a value"]));
        }
        p.pos += 1;
    }
    while p.at(Punct::LBracket) || p.at(Punct::LParen) {
        let mut depth = 0;
        loop {
            match p.peek() {
                None => return Err(p.unexpected(&["')'", "']'"])),
                Some(TokenKind::Punct(Punct::LBracket | Punct::LParen)) => depth += 1,
                Some(TokenKind::Punct(Punct::RBracket | Punct::RParen)) => depth -= 1,
                _ => {}
            }
            p.pos += 1;
            if depth == 0 {
                break;
            }
        }
    }
    Ok(())
}

/// A number as it appears in a default function name: 90, 2.5.
fn plain(x: f64) -> String {
    format!("{x}")
}

/// `[NAME="x" LEVEL=SCALE]` after a variable, or `[NAME="x"]` after a function.
fn qualifier(p: &mut Parser, level: bool, ends: bool) -> PResult<Qualifier> {
    let mut q = Qualifier::default();
    if !p.eat(Punct::LBracket) {
        return Ok(q);
    }
    while !p.eat(Punct::RBracket) {
        if keyword(p, "NAME")? {
            q.name = Some(p.string("a name in quotes")?);
        } else if ends && keyword(p, "HIGH")? {
            q.high = Some(p.string("a name in quotes")?);
        } else if ends && keyword(p, "LOW")? {
            q.low = Some(p.string("a name in quotes")?);
        } else if level && keyword(p, "LEVEL")? {
            let levels = ["SCALE", "NOMINAL", "ORDINAL"];
            let Some(k) = levels.iter().position(|l| p.eat_word(l)) else {
                return Err(p.unexpected(&levels));
            };
            q.scale = Some(k == 0);
        } else {
            let mut expected = vec!["NAME", "']'"];
            if level {
                expected.insert(1, "LEVEL");
            }
            if ends {
                expected.splice(1..1, ["HIGH", "LOW"]);
            }
            return Err(p.unexpected(&expected));
        }
    }
    Ok(q)
}

/// What the brackets after a variable or a function set.
#[derive(Default)]
struct Qualifier {
    name: Option<String>,
    scale: Option<bool>,
    high: Option<String>,
    low: Option<String>,
}

/// The items of VARIABLES, up to the next keyword of GRAPHDATASET or the next subcommand.
fn items(p: &mut Parser) -> PResult<Vec<GraphItem>> {
    const KEYWORDS: [&str; 7] = [
        "NAME",
        "DATASET",
        "DATAFILTER",
        "TRANSFORM",
        "MISSING",
        "REPORTMISSING",
        "CASELIMIT",
    ];
    let mut items = Vec::new();
    while let Some(w) = word(p) {
        if p.peek_at(1) == Some(&TokenKind::Punct(Punct::Eq))
            && KEYWORDS.iter().any(|k| w.eq_ignore_ascii_case(k))
        {
            break;
        }
        let start = p.span();
        if p.peek_at(1) != Some(&TokenKind::Punct(Punct::LParen)) {
            if w.starts_with('$') {
                p.pos += 1;
                let Qualifier { name, .. } = qualifier(p, false, false)?;
                items.push(GraphItem::Set {
                    set: w.to_string(),
                    name,
                });
                continue;
            }
            let item = match p.eat_word("ALL") {
                true => VarItem::All,
                false => {
                    let first = p.name("a variable")?;
                    match p.eat_word("TO") {
                        true => VarItem::Range(first, p.name("a variable")?),
                        false => VarItem::Name(first),
                    }
                }
            };
            let Qualifier { name, scale, .. } = qualifier(p, true, false)?;
            if name.is_some() && !matches!(item, VarItem::Name(_)) {
                let message = "NAME renames a single variable, not a list";
                return Err(SyntaxError::new(start, message));
            }
            items.push(GraphItem::Variables { item, name, scale });
            continue;
        }
        let upper = w.to_uppercase();
        if upper == "RESPONSES" {
            p.pos += 2;
            let dup = match () {
                _ if p.eat_word("DUP") => Some(true),
                _ if p.eat_word("NODUP") => Some(false),
                _ => None,
            };
            if !p.eat(Punct::RParen) {
                return Err(p.unexpected(&["DUP", "NODUP", "')'"]));
            }
            let default = match dup {
                Some(true) => "RESPONSES_DUP",
                Some(false) => "RESPONSES_NODUP",
                None => "RESPONSES",
            };
            let q = qualifier(p, false, false)?;
            items.push(GraphItem::Function {
                stat: GraphStat::Responses(dup),
                variable: None,
                name: q.name.unwrap_or_else(|| default.to_string()),
                bounds: None,
            });
            continue;
        }
        let Some(&(function, takes_variable, numbers)) = FUNCTIONS.iter().find(|f| f.0 == upper)
        else {
            let message = format!("unknown function {upper} in VARIABLES");
            return Err(SyntaxError::new(start, message));
        };
        let first = p.pos;
        p.pos += 2;
        let mut variable = None;
        let mut args = Vec::new();
        if takes_variable {
            variable = Some(p.name("a variable")?);
        }
        for _ in 0..numbers {
            p.eat(Punct::Comma);
            let Some(x) = p.number() else {
                return Err(p.unexpected(&["a number"]));
            };
            args.push(x);
        }
        p.expect(Punct::RParen)?;
        let span = p.span_from(first);
        let x = args.first().copied().unwrap_or(0.0);
        let stat = match function {
            "COUNT" => GraphStat::Graph(F::Count),
            "CASEVALUE" => GraphStat::CaseValue,
            "MINIMUM" => GraphStat::Graph(F::Minimum),
            "MAXIMUM" => GraphStat::Graph(F::Maximum),
            "VALIDN" => GraphStat::Graph(F::N),
            "SUM" => GraphStat::Graph(F::Sum),
            "MEAN" => GraphStat::Graph(F::Mean),
            "STDDEV" => GraphStat::Graph(F::StdDev),
            "VARIANCE" => GraphStat::Graph(F::Variance),
            "MEDIAN" => GraphStat::Graph(F::Median),
            "GMEDIAN" => GraphStat::Graph(F::Gmedian),
            "MODE" => GraphStat::Graph(F::Mode),
            "PTILE" if x <= 0.0 || x >= 100.0 => {
                let message = "the percentile of PTILE lies above 0 and below 100";
                return Err(SyntaxError::new(span, message));
            }
            "PTILE" => GraphStat::Graph(F::Ptile(x)),
            "GPTILE" if x <= 0.0 || x >= 100.0 => {
                let message = "the percentile of GPTILE lies above 0 and below 100";
                return Err(SyntaxError::new(span, message));
            }
            "GPTILE" => GraphStat::Graph(F::Gptile(x)),
            "PLT" => GraphStat::Graph(F::Plt(x)),
            "PGT" => GraphStat::Graph(F::Pgt(x)),
            "NLT" => GraphStat::Graph(F::Nlt(x)),
            "NGT" => GraphStat::Graph(F::Ngt(x)),
            "NLE" => GraphStat::Nle(x),
            "PLE" => GraphStat::Ple(x),
            "NEQ" => GraphStat::Neq(x),
            "PEQ" => GraphStat::Peq(x),
            "NGE" => GraphStat::Nge(x),
            "PGE" => GraphStat::Pge(x),
            "COUNTCI" | "MEDIANCI" | "MEANCI" if !(50.0..100.0).contains(&x) => {
                let message =
                    format!("the confidence level of {function} lies from 50 to below 100");
                return Err(SyntaxError::new(span, message));
            }
            "MEANSD" | "MEANSE" if x < 1.0 || x.fract() != 0.0 => {
                let message = format!("the multiplier of {function} is a whole number above 0");
                return Err(SyntaxError::new(span, message));
            }
            "COUNTCI" => GraphStat::Error(ErrorFn::CountCi(x)),
            "MEDIANCI" => GraphStat::Error(ErrorFn::MedianCi(x)),
            "MEANCI" => GraphStat::Error(ErrorFn::MeanCi(x)),
            "MEANSD" => GraphStat::Error(ErrorFn::MeanSd(x)),
            "MEANSE" => GraphStat::Error(ErrorFn::MeanSe(x)),
            _ if args[0] > args[1] => {
                let message = format!("the low end of {function} cannot exceed its high end");
                return Err(SyntaxError::new(span, message));
            }
            "PIN" => GraphStat::Graph(F::Pin(args[0], args[1])),
            _ => GraphStat::Graph(F::Nin(args[0], args[1])),
        };
        let default = std::iter::once(function.to_string())
            .chain(variable.clone())
            .chain(args.iter().map(|&a| plain(a)))
            .collect::<Vec<_>>()
            .join("_");
        let interval = matches!(stat, GraphStat::Error(_));
        let q = qualifier(p, false, interval)?;
        // the ends are named after the default name, whatever NAME gives the value
        let bounds = interval.then(|| Bounds {
            high: q.high.unwrap_or_else(|| format!("{default}_HIGH")),
            low: q.low.unwrap_or_else(|| format!("{default}_LOW")),
        });
        items.push(GraphItem::Function {
            stat,
            variable,
            name: q.name.unwrap_or(default),
            bounds,
        });
    }
    if items.is_empty() {
        return Err(p.unexpected(&["a variable", "a function"]));
    }
    let casevalue = items.iter().any(|i| {
        matches!(
            i,
            GraphItem::Function {
                stat: GraphStat::CaseValue,
                ..
            }
        )
    });
    let summary = items
        .iter()
        .any(|i| matches!(i, GraphItem::Function { stat, .. } if *stat != GraphStat::CaseValue));
    if casevalue && summary {
        let message = "CASEVALUE does not mix with the summary functions in VARIABLES";
        return Err(SyntaxError::new(p.span(), message));
    }
    // the manual: a set needs an aggregation function, and CASEVALUE takes no set
    let set = items.iter().any(|i| matches!(i, GraphItem::Set { .. }));
    if set && !summary {
        let message = "a multiple response set in VARIABLES needs a function such as COUNT()";
        return Err(SyntaxError::new(p.span(), message));
    }
    let responses = items.iter().any(|i| {
        matches!(
            i,
            GraphItem::Function {
                stat: GraphStat::Responses(_),
                ..
            }
        )
    });
    if responses && !set {
        let message =
            "RESPONSES counts the responses of a multiple response set; give one in VARIABLES";
        return Err(SyntaxError::new(p.span(), message));
    }
    Ok(items)
}

/// The entries of DATAFILTER: `var(VALUES=... [UNLABELED=...])`, up to the next keyword.
fn data_filters(p: &mut Parser) -> PResult<Vec<DataFilter>> {
    let mut filters: Vec<DataFilter> = Vec::new();
    while word(p).is_some() && p.peek_at(1) == Some(&TokenKind::Punct(Punct::LParen)) {
        let start = p.span();
        let variable = p.name("a variable")?;
        if ["ALL", "TO"]
            .iter()
            .any(|k| variable.eq_ignore_ascii_case(k))
        {
            let message = "DATAFILTER takes variables one by one, without ALL or TO";
            return Err(SyntaxError::new(start, message));
        }
        if filters
            .iter()
            .any(|f| f.variable.eq_ignore_ascii_case(&variable))
        {
            let message = format!("DATAFILTER names {variable} twice");
            return Err(SyntaxError::new(start, message));
        }
        p.expect(Punct::LParen)?;
        let mut filter = DataFilter {
            variable,
            values: None,
            unlabeled: true,
        };
        let mut given = false;
        while !p.eat(Punct::RParen) {
            if keyword(p, "VALUES")? {
                given = true;
                if p.eat_word("ALL") {
                    filter.values = None;
                    continue;
                }
                let mut values = Vec::new();
                loop {
                    // a word followed by = is the next keyword
                    if p.peek_at(1) == Some(&TokenKind::Punct(Punct::Eq)) {
                        break;
                    }
                    match p.peek() {
                        Some(TokenKind::Str(text)) => {
                            values.push(FilterValue::Text(text.clone()));
                            p.pos += 1;
                        }
                        Some(TokenKind::Word(w)) => {
                            values.push(FilterValue::Text(w.to_string()));
                            p.pos += 1;
                        }
                        _ => match p.number() {
                            Some(x) => values.push(FilterValue::Number(x)),
                            None => break,
                        },
                    }
                    p.eat(Punct::Comma);
                }
                if values.is_empty() {
                    return Err(p.unexpected(&["a value", "ALL"]));
                }
                filter.values = Some(values);
            } else if keyword(p, "UNLABELED")? {
                let options = ["INCLUDE", "EXCLUDE"];
                let Some(k) = options.iter().position(|o| p.eat_word(o)) else {
                    return Err(p.unexpected(&options));
                };
                filter.unlabeled = k == 0;
            } else {
                return Err(p.unexpected(&["VALUES", "UNLABELED", "')'"]));
            }
        }
        if !given {
            let message = format!("DATAFILTER for {} needs VALUES", filter.variable);
            return Err(SyntaxError::new(start, message));
        }
        filters.push(filter);
    }
    if filters.is_empty() {
        return Err(p.unexpected(&["a variable with (VALUES=...)"]));
    }
    Ok(filters)
}

fn graph_dataset(p: &mut Parser) -> PResult<GraphDataset> {
    let mut set = GraphDataset {
        name: String::new(),
        items: Vec::new(),
        to_cases: None,
        listwise: true,
        report_missing: false,
        case_limit: 1_000_000,
        filters: Vec::new(),
        dataset: None,
    };
    let start = p.span();
    while !crate::procedures::at_end(p) {
        if keyword(p, "NAME")? {
            set.name = p.string("the name of the graph dataset in quotes")?;
        } else if keyword(p, "DATASET")? {
            set.dataset = match p.eat(Punct::Star) {
                true => None,
                false => Some(p.name("a dataset name or *")?),
            };
        } else if keyword(p, "VARIABLES")? {
            set.items = items(p)?;
        } else if keyword(p, "DATAFILTER")? {
            set.filters = data_filters(p)?;
        } else if keyword(p, "TRANSFORM")? {
            if p.eat_word("NO") {
                set.to_cases = None;
                continue;
            }
            if !p.eat_word("VARSTOCASES") {
                return Err(p.unexpected(&["NO", "VARSTOCASES"]));
            }
            let mut to = ToCases {
                summary: "#SUMMARY".into(),
                index: "#INDEX".into(),
                high: "#HIGH".into(),
                low: "#LOW".into(),
            };
            p.expect(Punct::LParen)?;
            while !p.eat(Punct::RParen) {
                if keyword(p, "SUMMARY")? {
                    to.summary = p.string("a name in quotes")?;
                } else if keyword(p, "INDEX")? {
                    to.index = p.string("a name in quotes")?;
                } else if keyword(p, "HIGH")? {
                    to.high = p.string("a name in quotes")?;
                } else if keyword(p, "LOW")? {
                    to.low = p.string("a name in quotes")?;
                } else {
                    return Err(p.unexpected(&["SUMMARY", "INDEX", "HIGH", "LOW", "')'"]));
                }
            }
            set.to_cases = Some(to);
        } else if keyword(p, "MISSING")? {
            let options = ["LISTWISE", "VARIABLEWISE"];
            let Some(k) = options.iter().position(|o| p.eat_word(o)) else {
                return Err(p.unexpected(&options));
            };
            set.listwise = k == 0;
        } else if keyword(p, "REPORTMISSING")? {
            let options = ["NO", "YES"];
            let Some(k) = options.iter().position(|o| p.eat_word(o)) else {
                return Err(p.unexpected(&options));
            };
            set.report_missing = k == 1;
        } else if keyword(p, "CASELIMIT")? {
            match p.number() {
                Some(n) if n >= 1.0 && n.fract() == 0.0 => set.case_limit = n as usize,
                _ => return Err(p.unexpected(&["a whole number of cases, 1 or more"])),
            }
        } else {
            let known = [
                "NAME",
                "DATASET",
                "VARIABLES",
                "DATAFILTER",
                "TRANSFORM",
                "MISSING",
                "REPORTMISSING",
                "CASELIMIT",
            ];
            return Err(p.unexpected(&known));
        }
    }
    if set.name.is_empty() {
        return Err(SyntaxError::new(start, "GRAPHDATASET needs NAME=\"name\""));
    }
    if set.items.is_empty() {
        // without VARIABLES the chart has no data to show
        return Err(SyntaxError::new(start, "GRAPHDATASET needs VARIABLES"));
    }
    if set.to_cases.is_some()
        && !set
            .items
            .iter()
            .any(|i| matches!(i, GraphItem::Function { stat, .. } if *stat != GraphStat::CaseValue))
    {
        let message = "TRANSFORM=VARSTOCASES turns summary functions into rows; give some";
        return Err(SyntaxError::new(start, message));
    }
    Ok(set)
}

fn graph_spec(p: &mut Parser, skipped: &mut Vec<String>) -> PResult<GraphSpec> {
    let mut spec = GraphSpec {
        label: None,
        file: None,
    };
    let mut inline = false;
    let start = p.span();
    while !crate::procedures::at_end(p) {
        if keyword(p, "SOURCE")? {
            let at = p.span();
            if p.eat_word("INLINE") {
                inline = true;
                spec.file = None;
                continue;
            }
            if p.eat_word("GPLFILE") {
                p.expect(Punct::LParen)?;
                spec.file = Some(p.string("a file name in quotes")?);
                p.expect(Punct::RParen)?;
                inline = true;
                continue;
            }
            let Some(w) = word(p) else {
                return Err(p.unexpected(&["INLINE", "GPLFILE"]));
            };
            return Err(not_yet(at, &format!("SOURCE={}", w.to_uppercase())));
        } else if keyword(p, "LABEL")? {
            spec.label = Some(p.string("a label in quotes")?);
        } else if let Some(w) = word(p).map(str::to_uppercase).filter(|w| {
            [
                "EDITABLE",
                "DEFAULTTEMPLATE",
                "TEMPLATE",
                "VIZSTYLESHEET",
                "VIZMAP",
            ]
            .contains(&w.as_str())
        }) {
            p.pos += 1;
            p.expect(Punct::Eq)?;
            skip_value(p)?;
            skipped.push(w);
        } else {
            let known = ["SOURCE", "LABEL", "EDITABLE", "DEFAULTTEMPLATE", "TEMPLATE"];
            return Err(p.unexpected(&known));
        }
    }
    if !inline {
        let message = "GRAPHSPEC needs SOURCE=INLINE or SOURCE=GPLFILE(\"file\")";
        return Err(SyntaxError::new(start, message));
    }
    Ok(spec)
}

pub(crate) fn ggraph(p: &mut Parser) -> PResult<Command> {
    let mut command = Ggraph {
        datasets: Vec::new(),
        specs: Vec::new(),
        skipped: Vec::new(),
        programs: Vec::new(),
    };
    p.eat(Punct::Slash);
    loop {
        let Some(w) = word(p).map(str::to_uppercase) else {
            return Err(p.unexpected(&["GRAPHDATASET", "GRAPHSPEC"]));
        };
        match w.as_str() {
            "GRAPHDATASET" => {
                p.pos += 1;
                let set = graph_dataset(p)?;
                // the same name again: the last one counts
                command
                    .datasets
                    .retain(|d| !d.name.eq_ignore_ascii_case(&set.name));
                command.datasets.push(set);
            }
            "GRAPHSPEC" => {
                p.pos += 1;
                let spec = graph_spec(p, &mut command.skipped)?;
                command.specs.push(spec);
            }
            "COLORCYCLE" | "FRAME" | "GRIDLINES" | "FITLINES" => {
                p.pos += 1;
                while !crate::procedures::at_end(p) {
                    p.pos += 1;
                }
                command.skipped.push(format!("subcommand {w}"));
            }
            _ => return Err(p.subcommand_error("GGRAPH", &[])),
        }
        if !p.eat(Punct::Slash) {
            break;
        }
    }
    p.finish(&["'/'"])?;
    if command.specs.is_empty() {
        let message =
            "GGRAPH needs GRAPHSPEC SOURCE=INLINE with its BEGIN GPL block, or SOURCE=GPLFILE";
        return Err(SyntaxError::new(p.span(), message));
    }
    Ok(Command::Ggraph(Box::new(command)))
}

/// BEGIN GPL: the splitter hands over each line of the block as one string token.
pub(crate) fn begin_gpl(p: &mut Parser) -> PResult<Command> {
    let mut lines = Vec::new();
    while let Some(TokenKind::Str(text)) = p.peek() {
        lines.push((p.span().line, text.clone()));
        p.pos += 1;
    }
    p.finish(&[])?;
    Ok(Command::BeginGpl(Box::new(read_gpl(&lines))))
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Name(String),
    Str(String),
    Number(f64),
    Punct(char),
}

fn tokens(lines: &[(u32, String)]) -> Vec<(u32, Tok)> {
    let mut out = Vec::new();
    for (line, text) in lines {
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0;
        let name_char = |c: char| c.is_alphanumeric() || "_.$#@".contains(c);
        while i < chars.len() {
            let c = chars[i];
            let start = i;
            i += 1;
            let tok = if c.is_whitespace() {
                continue;
            } else if c == '"' {
                let mut s = String::new();
                while i < chars.len() {
                    if chars[i] == '"' {
                        // a doubled quote stands for one
                        if chars.get(i + 1) == Some(&'"') {
                            s.push('"');
                            i += 2;
                            continue;
                        }
                        i += 1;
                        break;
                    }
                    s.push(chars[i]);
                    i += 1;
                }
                Tok::Str(s)
            } else if c.is_ascii_digit()
                || (c == '.' && chars.get(i).is_some_and(char::is_ascii_digit))
            {
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                if i < chars.len() && name_char(chars[i]) {
                    // a size such as 400px
                    while i < chars.len() && name_char(chars[i]) {
                        i += 1;
                    }
                    Tok::Name(chars[start..i].iter().collect())
                } else {
                    let text: String = chars[start..i].iter().collect();
                    match text.parse() {
                        Ok(x) => Tok::Number(x),
                        Err(_) => Tok::Name(text),
                    }
                }
            } else if name_char(c) {
                while i < chars.len() && name_char(chars[i]) {
                    i += 1;
                }
                Tok::Name(chars[start..i].iter().collect())
            } else {
                Tok::Punct(c)
            };
            out.push((*line, tok));
        }
    }
    out
}

struct Gpl {
    toks: Vec<(u32, Tok)>,
    pos: usize,
    depth: u32,
}

impl Gpl {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|t| &t.1)
    }

    fn eat(&mut self, c: char) -> bool {
        let found = self.peek() == Some(&Tok::Punct(c));
        self.pos += usize::from(found);
        found
    }

    /// A name followed by a colon starts a statement.
    fn at_statement(&self) -> bool {
        matches!(self.peek(), Some(Tok::Name(_)))
            && self.toks.get(self.pos + 1).map(|t| &t.1) == Some(&Tok::Punct(':'))
    }

    fn expr(&mut self) -> Option<GplExpr> {
        if let (Some(Tok::Name(name)), Some((_, Tok::Punct('=')))) =
            (self.peek().cloned(), self.toks.get(self.pos + 1))
        {
            self.pos += 2;
            return Some(GplExpr::Assign(name, Box::new(self.binary(0)?)));
        }
        self.binary(0)
    }

    /// Blend (+) binds loosest, then cross (*), then nest (/).
    fn binary(&mut self, level: usize) -> Option<GplExpr> {
        const OPS: [char; 3] = ['+', '*', '/'];
        if level == OPS.len() {
            return self.primary();
        }
        let mut left = self.binary(level + 1)?;
        while self.eat(OPS[level]) {
            let right = self.binary(level + 1)?;
            left = GplExpr::Op(OPS[level], Box::new(left), Box::new(right));
        }
        Some(left)
    }

    fn primary(&mut self) -> Option<GplExpr> {
        // runaway nesting would overflow the stack
        if self.depth > 64 {
            return None;
        }
        let tok = self.peek()?.clone();
        self.pos += 1;
        match tok {
            Tok::Str(s) => Some(GplExpr::Str(s)),
            Tok::Number(x) => Some(GplExpr::Number(x)),
            Tok::Punct('-') => match self.primary()? {
                GplExpr::Number(x) => Some(GplExpr::Number(-x)),
                _ => None,
            },
            Tok::Punct('(') => {
                self.depth += 1;
                let inner = self.expr();
                self.depth -= 1;
                self.eat(')').then_some(inner?)
            }
            Tok::Name(name) if self.eat('(') => {
                let mut args = Vec::new();
                self.depth += 1;
                while !self.eat(')') {
                    args.push(self.expr()?);
                    if !self.eat(',') && self.peek() != Some(&Tok::Punct(')')) {
                        return None;
                    }
                }
                self.depth -= 1;
                Some(GplExpr::Call(name.to_lowercase(), args))
            }
            Tok::Name(name) => Some(GplExpr::Name(name)),
            Tok::Punct(_) => None,
        }
    }
}

/// The statements of a chart program; a statement that cannot be read keeps no body, and
/// anything before the first statement is a statement of kind "?".
pub fn read_gpl(lines: &[(u32, String)]) -> GplProgram {
    let mut gpl = Gpl {
        toks: tokens(lines),
        pos: 0,
        depth: 0,
    };
    let mut statements = Vec::new();
    while gpl.pos < gpl.toks.len() {
        let line = gpl.toks[gpl.pos].0;
        let (kind, body) = match gpl.at_statement() {
            true => {
                let kind = match gpl.peek() {
                    Some(Tok::Name(name)) => name.to_uppercase(),
                    _ => unreachable!("at a statement"),
                };
                gpl.pos += 2;
                let body = gpl.expr();
                (
                    kind,
                    body.filter(|_| gpl.pos >= gpl.toks.len() || gpl.at_statement()),
                )
            }
            false => ("?".to_string(), None),
        };
        // a statement that was not read to its end: skip to the next one
        while gpl.pos < gpl.toks.len() && !gpl.at_statement() {
            gpl.pos += 1;
        }
        statements.push(GplStatement { kind, line, body });
    }
    GplProgram { statements }
}
