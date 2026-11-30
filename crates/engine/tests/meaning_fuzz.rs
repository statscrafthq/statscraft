//! Valid syntax with a wrong meaning. The syntax fuzzer breaks the text and the combined test
//! changes the data; this one keeps every command well formed and changes what it asks for:
//! a variable that does not exist (also in the place of a BY variable), the same variable in two
//! roles, the two ends of a range or a pair of levels the wrong way round, levels the data does
//! not have, and subcommands that contradict each other or are given twice. The commands are
//! those of the other tests, run on the base data.
//!
//! Each run must end with a result or an error that names the trouble: no panic, no run of 30
//! seconds or more, no one allocation of 256 MB or more, no NaN or infinity (the checks of the
//! degenerate-data test), and these checks of its own:
//! - a variable that does not exist is an error that names it, never a result;
//! - a command that made a table does not turn into a run with no table, no warning and no error
//!   (an option silently left out);
//! - the same of a repeated subcommand: it is an error or a result, never lost output.
//!
//! The default test takes every third command. The ignored test takes every MEANING_EVERY-th
//! (default 1: all), and MEANING_REPORT=1 prints every mutant that was accepted without a
//! warning, to read: `MEANING_REPORT=1 cargo test -p statscraft-engine --test engine --
//! --ignored --nocapture meaning`.

use crate::degenerate_data::{Seen, run_seen, shown};
use crate::no_valid_cases::COMMANDS;
use crate::robustness::Rng;
use crate::stats_syntax::valid_seeds;
use std::time::Duration;

/// The variables of the base data.
const VARIABLES: &[&str] = &["g", "h", "x", "z", "y", "b", "o", "s", "w"];

/// A name no variable has.
const MISSING: &str = "nosuch";

/// A text variable the mutants make for themselves.
const TEXT: &str = "label";

/// Commands that make the variables they name, so that a missing one in them is no mistake.
const MAKERS: &[&str] = &[
    "COMPUTE",
    "RECODE",
    "IF",
    "COUNT",
    "AUTORECODE",
    "STRING",
    "NUMERIC",
    "MATRIX",
    "DEFINE",
    "DO",
    "LOOP",
];

fn number(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// The words and symbols of a command as (start, end, text) in bytes: a run of letters, digits,
/// dots and underscores is one word, every other character but a blank is one by itself.
fn pieces(text: &str) -> Vec<(usize, usize, &str)> {
    let mut out = Vec::new();
    let mut start = None;
    // a dot ends a word unless a digit or a letter follows it (1.5, a.b): the end of a command
    let word_char = |c: char, next: Option<char>| {
        c.is_alphanumeric() || c == '_' || (c == '.' && next.is_some_and(|n| n.is_alphanumeric()))
    };
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let word = word_char(c, chars.peek().map(|&(_, n)| n));
        match (start, word) {
            (None, true) => start = Some(i),
            (Some(s), false) => {
                out.push((s, i, &text[s..i]));
                start = None;
            }
            _ => {}
        }
        if !word && !c.is_whitespace() {
            out.push((i, i + c.len_utf8(), &text[i..i + c.len_utf8()]));
        }
    }
    if let Some(s) = start {
        out.push((s, text.len(), &text[s..]));
    }
    out
}

fn is_number(text: &str) -> bool {
    text.parse::<f64>().is_ok()
}

/// Whether `text` can end a range: a number or LO, HI and their long forms.
fn is_end(text: &str) -> bool {
    is_number(text)
        || ["LO", "LOWEST", "HI", "HIGHEST"]
            .iter()
            .any(|w| text.eq_ignore_ascii_case(w))
}

fn replace(text: &str, spans: &[(usize, usize, String)]) -> String {
    let mut out = String::new();
    let mut at = 0;
    for (from, to, with) in spans {
        out.push_str(&text[at..*from]);
        out.push_str(with);
        at = *to;
    }
    out.push_str(&text[at..]);
    out
}

/// The commands with a name no variable has, one each for some of the places a variable stands.
fn missing_variable(command: &str, rng: &mut Rng) -> Vec<(&'static str, String)> {
    let places: Vec<(usize, usize, &str)> = pieces(command)
        .into_iter()
        .filter(|(_, _, w)| VARIABLES.contains(w))
        .collect();
    let mut out = Vec::new();
    if places.is_empty() {
        return out;
    }
    // every place up to six, then the first, the last and one the generator picks: a
    // dependent, a BY variable, a predictor
    let mut picks: Vec<usize> = (0..places.len()).collect();
    if places.len() > 6 {
        picks = vec![0, places.len() - 1, rng.below(places.len())];
        picks.sort();
        picks.dedup();
    }
    for k in picks {
        let (from, to, _) = places[k];
        out.push((
            "missing variable",
            replace(command, &[(from, to, MISSING.into())]),
        ));
        // a text variable where a number may be expected
        out.push((
            "text variable",
            format!(
                "STRING {TEXT} (A4).\nCOMPUTE {TEXT} = 'abcd'.\n{}",
                replace(command, &[(from, to, TEXT.into())])
            ),
        ));
    }
    // the same variable in two roles: the last place takes the name of the first
    if places.len() > 1 {
        let (from, to, _) = places[places.len() - 1];
        let name = places[0].2;
        out.push((
            "one variable in two roles",
            replace(command, &[(from, to, name.into())]),
        ));
    }
    out
}

/// The commands with the two ends of a range, or two numbers that follow each other (the
/// levels of a group, percentiles), the wrong way round, and with levels the data does not have.
fn levels(command: &str) -> Vec<(&'static str, String)> {
    let pieces = pieces(command);
    let mut swapped = Vec::new();
    let mut moved = Vec::new();
    let mut k = 0;
    while k + 1 < pieces.len() {
        let (f0, t0, a) = pieces[k];
        // a THRU b, a TO b
        if k + 2 < pieces.len() {
            let (f2, t2, b) = pieces[k + 2];
            let word = pieces[k + 1].2;
            if (word.eq_ignore_ascii_case("THRU") || word.eq_ignore_ascii_case("TO"))
                && is_end(a)
                && is_end(b)
                && (is_number(a) || is_number(b))
            {
                swapped.push([(f0, t0, b.to_string()), (f2, t2, a.to_string())]);
                k += 3;
                continue;
            }
            // (a, b)
            if pieces[k].2 == "(" && k + 4 < pieces.len() {
                let (fa, ta, a) = pieces[k + 1];
                let (fb, tb, b) = pieces[k + 3];
                if pieces[k + 2].2 == "," && is_number(a) && is_number(b) && pieces[k + 4].2 == ")"
                {
                    swapped.push([(fa, ta, b.to_string()), (fb, tb, a.to_string())]);
                    // levels the data does not have
                    moved.push([
                        (
                            fa,
                            ta,
                            format!("{}", a.parse::<f64>().unwrap_or(0.0) + 40.0),
                        ),
                        (
                            fb,
                            tb,
                            format!("{}", b.parse::<f64>().unwrap_or(0.0) + 40.0),
                        ),
                    ]);
                    k += 5;
                    continue;
                }
            }
        }
        // two numbers in a row: levels or percentiles
        let (f1, t1, b) = pieces[k + 1];
        if is_number(a) && is_number(b) && a != b && command[..f0].ends_with(['=', ' ']) {
            swapped.push([(f0, t0, b.to_string()), (f1, t1, a.to_string())]);
            k += 2;
            continue;
        }
        k += 1;
    }
    let mut out = Vec::new();
    for spans in swapped {
        out.push(("levels the wrong way round", replace(command, &spans)));
    }
    for spans in moved {
        out.push(("levels the data does not have", replace(command, &spans)));
    }
    out
}

/// Subcommands that take a keyword, with the keywords that contradict one another.
const KEYWORDS: &[(&str, &[&str])] = &[
    ("MISSING", &["LISTWISE", "PAIRWISE", "INCLUDE", "EXCLUDE"]),
    (
        "METHOD",
        &["ENTER", "REMOVE", "STEPWISE", "FORWARD", "BACKWARD"],
    ),
    ("STATISTICS", &["ALL", "NONE", "DEFAULT"]),
    ("PLOT", &["NONE", "ALL", "DEFAULT"]),
    ("PRINT", &["ALL", "NONE", "DEFAULT"]),
    ("CELLS", &["ALL", "NONE", "COUNT"]),
];

/// The commands with a subcommand given twice (the same, and with a keyword that contradicts
/// it), and with a contradicting pair added.
fn contradictions(command: &str, rng: &mut Rng) -> Vec<(&'static str, String)> {
    let Some(body) = command.trim_end().strip_suffix('.') else {
        return Vec::new();
    };
    let marks: Vec<usize> = body
        .match_indices(" /")
        .map(|(i, _)| i)
        .filter(|i| {
            body[i + 2..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic())
        })
        .collect();
    let mut out = Vec::new();
    for (k, &from) in marks.iter().enumerate() {
        let to = marks.get(k + 1).copied().unwrap_or_else(|| {
            // the last subcommand runs to the end of its line
            body[from..].find('\n').map_or(body.len(), |n| from + n)
        });
        let part = body[from..to].trim_end();
        let name: String = part[2..]
            .chars()
            .take_while(|c| c.is_ascii_alphabetic() || *c == '-')
            .collect();
        out.push(("a subcommand twice", format!("{}{part}.", &body[..to])));
        if let Some((_, words)) = KEYWORDS.iter().find(|(n, _)| name.starts_with(n)) {
            let word = rng.pick(words);
            out.push((
                "contradicting subcommands",
                format!("{} /{name}={word}.", &body[..to]),
            ));
        }
    }
    let (name, words) = rng.pick(KEYWORDS);
    out.push((
        "contradicting subcommands",
        format!("{body} /{name}={} /{name}={}.", words[0], words[1]),
    ));
    out
}

fn all_commands() -> Vec<&'static str> {
    let mut commands: Vec<&str> = COMMANDS.to_vec();
    for seed in valid_seeds() {
        if !commands.contains(&seed) {
            commands.push(seed);
        }
    }
    commands
}

fn go(every: usize) {
    let report = std::env::var("MEANING_REPORT").is_ok();
    let mut rng = Rng(0x0005_eed5_1ea5_0001);
    let mut failures = Vec::new();
    let mut runs = 0;
    'all: for (k, command) in all_commands().into_iter().enumerate() {
        // the neural network takes minutes in a debug build on its own, and a name repeated
        // a thousand times is a matrix of a thousand rows
        if command.starts_with("MLP") || command.len() > 1500 {
            continue;
        }
        let maker = MAKERS.iter().any(|m| command.starts_with(m));
        let mut mutants = missing_variable(command, &mut rng);
        mutants.extend(levels(command));
        mutants.extend(contradictions(command, &mut rng));
        // the generator advanced for every command, so a thinner run keeps the same pairs
        if k % every != 0 {
            continue;
        }
        // how the command itself ends: tables made are not to be lost
        let Some((_, base)) = run_seen(command.to_string(), Duration::from_secs(30), false) else {
            failures.push(format!("no end within 30 s: {}", shown(command)));
            break;
        };
        let made_tables = matches!(base, Seen::Result { tables, .. } if tables > 0);
        for (what, mutant) in mutants {
            if mutant == command {
                continue;
            }
            if !statscraft_syntax::parse(&mutant).1.is_empty() {
                // not valid syntax any more: the syntax fuzzer's business
                continue;
            }
            runs += 1;
            let Some((found, seen)) = run_seen(mutant.clone(), Duration::from_secs(30), false)
            else {
                failures.push(format!("{what}: no end within 30 s: {}", shown(&mutant)));
                // the thread still holds the run lock: stop here rather than wait on it
                break 'all;
            };
            failures.extend(
                found
                    .into_iter()
                    .map(|f| format!("{what}: {f}: {}", shown(&mutant))),
            );
            match &seen {
                Seen::Result { warnings, tables } => {
                    if what == "missing variable"
                        && !maker
                        && !warnings.iter().any(|w| w.contains(MISSING))
                    {
                        failures.push(format!(
                            "{what}: ran, and no warning names it: {}",
                            shown(&mutant)
                        ));
                    }
                    // a keyword NONE added at the end is asked for: no table is the answer
                    let none = what == "contradicting subcommands" && mutant.contains("=NONE");
                    if made_tables && *tables == 0 && warnings.is_empty() && !none {
                        failures.push(format!(
                            "{what}: no table, no warning, no error: {}",
                            shown(&mutant)
                        ));
                    }
                    if report && warnings.is_empty() {
                        eprintln!("ACCEPTED {what}: {}", shown(&mutant));
                    }
                }
                Seen::Errors(messages) => {
                    if what == "missing variable"
                        && !maker
                        && !messages.iter().any(|m| m.contains(MISSING))
                    {
                        failures.push(format!(
                            "{what}: the error does not name it ({}): {}",
                            messages.first().cloned().unwrap_or_default(),
                            shown(&mutant)
                        ));
                    }
                }
            }
        }
    }
    failures.sort();
    failures.dedup();
    assert!(
        failures.is_empty(),
        "{} troubles in {runs} runs:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn commands_with_a_wrong_meaning_end_in_a_result_or_a_clear_error() {
    go(3);
}

#[test]
#[ignore = "run by hand: every command"]
fn every_command_with_a_wrong_meaning_ends_in_a_result_or_a_clear_error() {
    go(number("MEANING_EVERY", 1));
}
