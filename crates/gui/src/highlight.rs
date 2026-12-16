//! Syntax colours: the spans of every line by kind, carried from line to line, and the layout
//! job the editor draws, kept for as long as the text and the theme stay the same.

use crate::themes::{THEMES, Theme};
use eframe::egui::{
    self, FontId, TextFormat,
    text::{ByteIndex, LayoutJob, LayoutSection},
};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Command,
    Subcommand,
    Keyword,
    String,
    Number,
    Comment,
    Macro,
    /// The period that ends a command.
    Period,
    Plain,
}

/// Where a line starts: inside a command or not, and which command.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub in_command: bool,
    /// The command's name, when its first words name one.
    pub command: Option<&'static str>,
    comment: bool,
    /// The lines between BEGIN DATA and END DATA, BEGIN CHART and END CHART, BEGIN GPL and END
    /// GPL, or BEGIN EXPR and END EXPR: the block's second word.
    data: Option<&'static str>,
}

/// Words of every command that are no keywords of a single one.
const GENERAL: &[&str] = &[
    "ALL", "AND", "BY", "ELSE", "EQ", "GE", "GT", "HI", "HIGHEST", "INTO", "LE", "LO", "LOWEST",
    "LT", "MISSING", "NE", "NOT", "OR", "SYSMIS", "THRU", "TO", "WITH", "COPY",
];

/// Subcommands and keywords.
type Words = (Vec<String>, Vec<String>);

/// The subcommands and keywords of a command, read from its syntax diagram in the command
/// table: upper-case words, a word after `/` being a subcommand.
pub fn words_of(command: &str) -> &'static Words {
    static TABLE: OnceLock<HashMap<&'static str, Words>> = OnceLock::new();
    static NONE: Words = (Vec::new(), Vec::new());
    let table = TABLE.get_or_init(|| {
        statscraft_syntax::command_specs()
            .iter()
            .map(|spec| (spec.name, diagram_words(spec.name, spec.syntax)))
            .collect()
    });
    table.get(command).unwrap_or(&NONE)
}

fn diagram_words(name: &str, syntax: &str) -> Words {
    let (mut subcommands, mut keywords): Words = Default::default();
    let bytes = syntax.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        let word = &syntax[start..i];
        let upper = word.len() >= 2 && word.bytes().all(|b| b.is_ascii_uppercase() || b == b'_');
        if !upper || name.split([' ', '-']).any(|w| w == word) {
            continue;
        }
        let before = syntax[..start].trim_end_matches([' ', ']', '[']);
        let list = if before.ends_with('/') {
            &mut subcommands
        } else {
            &mut keywords
        };
        if !list.iter().any(|w| w == word) {
            list.push(word.to_string());
        }
    }
    subcommands.sort();
    keywords.retain(|k| !subcommands.contains(k));
    keywords.sort();
    (subcommands, keywords)
}

fn is_keyword(command: Option<&str>, word: &str) -> bool {
    let upper = word.to_ascii_uppercase();
    GENERAL.contains(&upper.as_str())
        || command.is_some_and(|c| {
            let (subcommands, keywords) = words_of(c);
            keywords.contains(&upper) || subcommands.contains(&upper)
        })
}

/// The period at the end of a line that ends a command, as a byte index: the last character
/// that is not blank, outside quotes, after `/* */` comments are taken out.
fn terminator(line: &str) -> Option<usize> {
    let mut last = None;
    let mut quote = None;
    let mut chars = line.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if c == '/' && chars.peek().is_some_and(|&(_, n)| n == '*') {
            chars.next();
            let rest = &line[i + 2..];
            match rest.find("*/") {
                Some(end) => {
                    while chars.peek().is_some_and(|&(j, _)| j < i + 2 + end + 2) {
                        chars.next();
                    }
                }
                None => break,
            }
            continue;
        } else if c == '\'' || c == '"' {
            quote = Some(c);
        }
        if !c.is_whitespace() {
            last = Some((i, c));
        }
    }
    last.filter(|&(_, c)| c == '.').map(|(i, _)| i)
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '.' | '$' | '#' | '@' | '!')
}

/// The end of the word at `start`: word characters, without a period that ends it.
fn word_end(line: &str, start: usize, stop: usize) -> usize {
    let end = line[start..stop]
        .find(|c: char| !word_char(c))
        .map_or(stop, |n| start + n);
    start + line[start..end].trim_end_matches('.').len().max(1)
}

/// The words of a command name at `start` of the line, as byte ranges: words separated by
/// blanks, `T-TEST` being one.
fn name_words(line: &str, start: usize, stop: usize) -> Vec<Range<usize>> {
    let mut words = Vec::new();
    let mut at = start;
    while words.len() < 4 && at < stop && line[at..].starts_with(char::is_alphabetic) {
        let end = line[at..stop]
            .find(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
            .map_or(stop, |n| at + n);
        words.push(at..end);
        let blank = line[end..stop].len() - line[end..stop].trim_start().len();
        if blank == 0 {
            break;
        }
        at = end + blank;
    }
    words
}

/// The names of the macros the text defines with DEFINE, as written.
pub fn macro_names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        if words
            .next()
            .is_some_and(|w| w.eq_ignore_ascii_case("DEFINE"))
            && let Some(word) = words.next()
        {
            let name = word.split('(').next().unwrap_or_default();
            if !name.is_empty() && !names.iter().any(|n: &String| n.eq_ignore_ascii_case(name)) {
                names.push(name.to_string());
            }
        }
    }
    names
}

fn is_macro(macros: &[String], word: &str) -> bool {
    macros.iter().any(|m| m.eq_ignore_ascii_case(word))
}

/// The spans of one line that are not plain, in order, and the state of the next line.
pub fn line(text: &str, state: &mut State) -> Vec<(Range<usize>, Kind)> {
    line_with(text, state, &[])
}

/// `line`, with the names of the macros defined, whose calls are coloured as macros: a call
/// at the start of a command stands for the command it expands to.
pub fn line_with(text: &str, state: &mut State, macros: &[String]) -> Vec<(Range<usize>, Kind)> {
    let mut spans = Vec::new();
    let code = text.trim();
    if let Some(block) = state.data {
        if is_end_data(code, block) {
            spans.push((0..text.len(), Kind::Command));
            *state = State::default();
        }
        return spans;
    }
    if code.is_empty() {
        *state = State::default();
        return spans;
    }
    let indent = text.len() - text.trim_start().len();
    if !state.in_command {
        let first = name_words(text, indent, text.len());
        let comment_word = first.first().is_some_and(|w| {
            let w = &text[w.clone()];
            w.len() >= 4 && "COMMENT".starts_with(&w.to_ascii_uppercase())
        });
        if code.starts_with('*') || comment_word {
            state.comment = true;
        }
    }
    if state.comment {
        spans.push((indent..text.len(), Kind::Comment));
        state.in_command = !code.ends_with('.');
        state.comment = state.in_command;
        return spans;
    }
    let period = terminator(text);
    let stop = period.unwrap_or(text.len());
    let mut i = indent;
    if !state.in_command {
        state.in_command = true;
        state.command = None;
        let words = name_words(text, indent, stop);
        let strs: Vec<&str> = words.iter().map(|w| &text[w.clone()]).collect();
        // macros expand before the commands are read, so a macro name wins over a command
        if let Some(first) = words.first().filter(|_| is_macro(macros, strs[0])) {
            spans.push((first.clone(), Kind::Macro));
            i = first.end;
        } else if let Some((name, used)) = statscraft_syntax::command_name(&strs) {
            state.command = Some(name);
            spans.push((words[0].start..words[used - 1].end, Kind::Command));
            i = words[used - 1].end;
            state.data = match name {
                "BEGIN DATA" => Some("DATA"),
                "BEGIN CHART" => Some("CHART"),
                "BEGIN GPL" => Some("GPL"),
                "BEGIN EXPR" => Some("EXPR"),
                _ => None,
            };
        }
    }
    let mut after_slash = false;
    while i < stop {
        let rest = &text[i..stop];
        let c = rest.chars().next().expect("not at the end");
        if c.is_whitespace() {
            i += c.len_utf8();
            continue;
        }
        if rest.starts_with("/*") {
            let end = rest.find("*/").map_or(stop, |n| i + n + 2);
            spans.push((i..end, Kind::Comment));
            i = end;
            continue;
        }
        if c == '\'' || c == '"' {
            let mut end = stop;
            let mut chars = rest.char_indices().skip(1).peekable();
            while let Some((n, d)) = chars.next() {
                if d == c {
                    // a doubled quote stays inside the string
                    if chars.peek().is_some_and(|&(_, e)| e == c) {
                        chars.next();
                        continue;
                    }
                    end = i + n + 1;
                    break;
                }
            }
            spans.push((i..end, Kind::String));
            i = end;
            after_slash = false;
            continue;
        }
        let number_start =
            c.is_ascii_digit() || (c == '.' && rest[1..].starts_with(|d: char| d.is_ascii_digit()));
        if number_start {
            let mut end = i;
            let mut exponent = false;
            for (n, d) in rest.char_indices() {
                let sign = matches!(d, '+' | '-') && exponent;
                if d.is_ascii_digit() || d == '.' || sign {
                    exponent = false;
                } else if matches!(d, 'e' | 'E') {
                    exponent = true;
                } else {
                    break;
                }
                end = i + n + 1;
            }
            spans.push((i..end, Kind::Number));
            i = end;
            after_slash = false;
            continue;
        }
        if word_char(c) && c != '.' {
            let end = word_end(text, i, stop);
            let word = &text[i..end];
            let kind = if c == '!' || is_macro(macros, word) {
                Kind::Macro
            } else if after_slash {
                Kind::Subcommand
            } else if is_keyword(state.command, word) {
                Kind::Keyword
            } else {
                Kind::Plain
            };
            if kind != Kind::Plain {
                spans.push((i..end, kind));
            }
            i = end;
            after_slash = false;
            continue;
        }
        after_slash = c == '/';
        i += c.len_utf8();
    }
    if let Some(p) = period {
        spans.push((p..p + 1, Kind::Period));
        let data = state.data;
        *state = State {
            data,
            ..State::default()
        };
    }
    spans
}

fn is_end_data(code: &str, block: &str) -> bool {
    let code = code.strip_suffix('.').unwrap_or(code);
    let mut words = code.split_whitespace();
    words.next().is_some_and(|w| w.eq_ignore_ascii_case("END"))
        && words.next().is_some_and(|w| w.eq_ignore_ascii_case(block))
        && words.next().is_none()
}

/// The state at the start of the line that holds byte `at`, and that line's start.
pub fn state_at(text: &str, at: usize) -> (State, usize) {
    let mut state = State::default();
    let mut start = 0;
    for l in text.split_inclusive('\n') {
        if start + l.len() > at || !l.ends_with('\n') {
            break;
        }
        line(l.trim_end_matches(['\n', '\r']), &mut state);
        start += l.len();
    }
    (state, start)
}

/// The whole text as a layout job with its colours; the wrap width is set by the caller.
/// `macros` names macros defined outside the text, separated by blanks.
fn job(text: &str, macros: &str, theme: &Theme, size: f32) -> LayoutJob {
    let mut names = macro_names(text);
    names.extend(macros.split_whitespace().map(str::to_string));
    let font = FontId::monospace(size);
    let format = |kind: Kind| TextFormat {
        font_id: font.clone(),
        color: theme.color(kind),
        italics: kind == Kind::Comment,
        ..Default::default()
    };
    let mut job = LayoutJob {
        text: text.to_string(),
        ..Default::default()
    };
    let mut push = |range: Range<usize>, kind: Kind| {
        if range.is_empty() {
            return;
        }
        if let Some(last) = job.sections.last_mut()
            && last.byte_range.end.0 == range.start
            && last.format == format(kind)
        {
            last.byte_range.end = ByteIndex(range.end);
            return;
        }
        job.sections.push(LayoutSection {
            leading_space: 0.0,
            byte_range: ByteIndex(range.start)..ByteIndex(range.end),
            format: format(kind),
        });
    };
    let mut state = State::default();
    let mut start = 0;
    for l in text.split_inclusive('\n') {
        let mut at = start;
        for (range, kind) in line_with(l.trim_end_matches(['\n', '\r']), &mut state, &names) {
            push(at..start + range.start, Kind::Plain);
            push(start + range.start..start + range.end, kind);
            at = start + range.end;
        }
        push(at..start + l.len(), Kind::Plain);
        start += l.len();
    }
    job
}

#[derive(Default)]
struct Highlighter;

/// The text, the macros defined elsewhere, the index of the theme and the font size.
type JobKey<'a> = (&'a str, &'a str, usize, u32);

impl egui::cache::ComputerMut<JobKey<'_>, LayoutJob> for Highlighter {
    fn compute(&mut self, (text, macros, theme, size): JobKey) -> LayoutJob {
        job(text, macros, &THEMES[theme], size as f32)
    }
}

/// The coloured layout job of `text`, computed again only when the text, the macros defined
/// elsewhere (`macros`, separated by blanks) or the theme change.
pub fn cached_job(
    ctx: &egui::Context,
    text: &str,
    macros: &str,
    theme: usize,
    size: f32,
) -> LayoutJob {
    type Cache = egui::cache::FrameCache<LayoutJob, Highlighter>;
    ctx.memory_mut(|m| {
        m.caches
            .cache::<Cache>()
            .get((text, macros, theme, size as u32))
            .clone()
    })
}

/// Gives the bytes of every mark (sorted, not overlapping) its background colour, splitting
/// the sections of `job` where a mark starts or ends.
pub fn mark(job: &mut LayoutJob, marks: &[(Range<usize>, egui::Color32)]) {
    if marks.is_empty() {
        return;
    }
    let mut out = Vec::with_capacity(job.sections.len() + 2 * marks.len());
    for section in job.sections.drain(..) {
        let (mut start, end) = (section.byte_range.start.0, section.byte_range.end.0);
        if start == end {
            out.push(section);
            continue;
        }
        let mut i = marks.partition_point(|(m, _)| m.end <= start);
        while start < end {
            let (to, background) = match marks.get(i) {
                Some((m, color)) if m.start <= start => (m.end.min(end), Some(*color)),
                Some((m, _)) => (m.start.min(end), None),
                None => (end, None),
            };
            let mut piece = section.clone();
            if start != section.byte_range.start.0 {
                piece.leading_space = 0.0;
            }
            piece.byte_range = ByteIndex(start)..ByteIndex(to);
            if let Some(color) = background {
                piece.format.background = color;
            }
            out.push(piece);
            if marks.get(i).is_some_and(|(m, _)| m.end <= to) {
                i += 1;
            }
            start = to;
        }
    }
    job.sections = out;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<(&str, Kind)> {
        let mut state = State::default();
        let mut out = Vec::new();
        for l in text.lines() {
            for (range, kind) in line(l, &mut state) {
                out.push((&l[range], kind));
            }
        }
        out
    }

    #[test]
    fn a_line_has_its_command_subcommands_keywords_and_period() {
        assert_eq!(
            kinds("FREQUENCIES /VARIABLES=age TO q5."),
            [
                ("FREQUENCIES", Kind::Command),
                ("VARIABLES", Kind::Subcommand),
                ("TO", Kind::Keyword),
                (".", Kind::Period),
            ]
        );
        assert_eq!(
            kinds("var lab x 'It''s \"x\"' /* note */ y \"two\"."),
            [
                ("var lab", Kind::Command),
                ("'It''s \"x\"'", Kind::String),
                ("/* note */", Kind::Comment),
                ("\"two\"", Kind::String),
                (".", Kind::Period),
            ]
        );
        assert_eq!(
            kinds("compute y = 1.5e3 + .5 * !n."),
            [
                ("compute", Kind::Command),
                ("1.5e3", Kind::Number),
                (".5", Kind::Number),
                ("!n", Kind::Macro),
                (".", Kind::Period),
            ]
        );
        // T-TEST is one name; a period inside a name such as CHAR.LENGTH is no terminator
        assert_eq!(
            kinds("T-TEST GROUPS=g(1 2) /VARIABLES=x.\nCOMPUTE n = CHAR.LENGTH(s)."),
            [
                ("T-TEST", Kind::Command),
                ("GROUPS", Kind::Keyword),
                ("1", Kind::Number),
                ("2", Kind::Number),
                ("VARIABLES", Kind::Subcommand),
                (".", Kind::Period),
                ("COMPUTE", Kind::Command),
                (".", Kind::Period),
            ]
        );
    }

    #[test]
    fn state_carries_over_lines() {
        // a command runs on until its period; the next line starts a new one
        assert_eq!(
            kinds("FREQUENCIES\n  /VARIABLES=x.\nfre y"),
            [
                ("FREQUENCIES", Kind::Command),
                ("VARIABLES", Kind::Subcommand),
                (".", Kind::Period),
                ("fre", Kind::Command),
            ]
        );
        // a blank line ends a command; comments run to their period
        assert_eq!(
            kinds("fre x\n\n* a note\n  on two lines.\nCOMMENT more.\nexecute."),
            [
                ("fre", Kind::Command),
                ("* a note", Kind::Comment),
                ("on two lines.", Kind::Comment),
                ("COMMENT more.", Kind::Comment),
                ("execute", Kind::Command),
                (".", Kind::Period),
            ]
        );
        // inline data is left plain
        assert_eq!(
            kinds("BEGIN DATA\n1 'a'.\nEND DATA.\nEXECUTE."),
            [
                ("BEGIN DATA", Kind::Command),
                ("END DATA.", Kind::Command),
                ("EXECUTE", Kind::Command),
                (".", Kind::Period),
            ]
        );
        // and so is the JSON of a chart
        assert_eq!(
            kinds("BEGIN CHART\n{\"mark\": \"bar\".\nEND DATA.\nEND CHART."),
            [
                ("BEGIN CHART", Kind::Command),
                ("END CHART.", Kind::Command)
            ]
        );
        // and so is a simulation model
        assert_eq!(
            kinds("BEGIN EXPR\nCOMPUTE y = 2 * x.\nEND EXPR.\nEXECUTE."),
            [
                ("BEGIN EXPR", Kind::Command),
                ("END EXPR.", Kind::Command),
                ("EXECUTE", Kind::Command),
                (".", Kind::Period),
            ]
        );
        // and so is a chart program
        assert_eq!(
            kinds("BEGIN GPL\nELEMENT: interval(position(a*b))\nEND GPL.\nEXECUTE."),
            [
                ("BEGIN GPL", Kind::Command),
                ("END GPL.", Kind::Command),
                ("EXECUTE", Kind::Command),
                (".", Kind::Period),
            ]
        );
        let text = "GET FILE='a.sav'.\nFREQUENCIES\n  VARIABLES=x";
        let (state, start) = state_at(text, text.len());
        assert_eq!(start, text.rfind('\n').unwrap() + 1);
        assert_eq!(state.command, Some("FREQUENCIES"));
        assert!(state.in_command);
    }

    #[test]
    fn keywords_come_from_the_syntax_diagram() {
        let (subcommands, keywords) = words_of("SAVE");
        assert_eq!(
            subcommands,
            &[
                "COMPRESSED",
                "DROP",
                "KEEP",
                "MAP",
                "PASSPROTECT",
                "PERMISSIONS",
                "RENAME",
                "UNCOMPRESSED",
                "UNSELECTED",
                "VERSION",
                "ZCOMPRESSED"
            ]
        );
        assert_eq!(
            keywords,
            &[
                "DELETE",
                "ENCRYPTEDPW",
                "NO",
                "NONE",
                "OUTFILE",
                "PASSWORD",
                "READONLY",
                "RETAIN",
                "WRITEABLE",
                "YES"
            ]
        );
        assert!(words_of("FREQUENCIES").0.contains(&"VARIABLES".to_string()));
        assert_eq!(words_of("NO SUCH"), &(Vec::new(), Vec::new()));
    }

    #[test]
    fn macro_calls_and_macro_words_are_coloured_as_macros() {
        let text = "DEFINE !freq (!POSITIONAL !TOKENS(1))\nFREQUENCIES VARIABLES=!1.\n\
                    !ENDDEFINE.\ndefine Tab2 ()\nCROSSTABS a BY b.\n!enddefine.\n";
        assert_eq!(macro_names(text), ["!freq", "Tab2"]);
        let macros = macro_names(text);
        let spans = |line: &str| -> Vec<(String, Kind)> {
            let mut state = State::default();
            line_with(line, &mut state, &macros)
                .into_iter()
                .map(|(r, k)| (line[r].to_string(), k))
                .collect()
        };
        // a call where a command goes is a call, not an unknown command
        assert_eq!(
            spans("tab2."),
            [
                ("tab2".to_string(), Kind::Macro),
                (".".to_string(), Kind::Period)
            ]
        );
        assert_eq!(
            spans("!freq age."),
            [
                ("!freq".to_string(), Kind::Macro),
                (".".to_string(), Kind::Period)
            ]
        );
        // inside a command too, and the words of the macro language
        assert_eq!(
            spans("FREQUENCIES tab2 !TOKENS")[1..],
            [
                ("tab2".to_string(), Kind::Macro),
                ("!TOKENS".to_string(), Kind::Macro)
            ]
        );
        // without the definition the same word is plain
        let mut state = State::default();
        assert!(line("tab2.", &mut state)[0].1 != Kind::Macro);
        // a macro defined elsewhere colours the text too
        let job = job("Other x.", "OTHER", &THEMES[0], 14.0);
        let macro_color = THEMES[0].color(Kind::Macro);
        assert_eq!(job.sections[0].format.color, macro_color);
    }

    #[test]
    fn the_job_covers_the_text_once() {
        let text = "fre x.\n* note.\n\nCOMPUTE y = 'a'.\n";
        let job = job(text, "", &THEMES[1], 14.0);
        let mut at = 0;
        for section in &job.sections {
            assert_eq!(section.byte_range.start.0, at);
            at = section.byte_range.end.0;
        }
        assert_eq!(at, text.len());
    }

    #[test]
    fn marks_split_the_sections_they_cross() {
        let text = "FREQ x.\nDESC x.";
        let mut job = LayoutJob::default();
        for (range, plain) in [(0..4, false), (4..8, true), (8..16, false)] {
            job.sections.push(LayoutSection {
                leading_space: 0.0,
                byte_range: ByteIndex(range.start)..ByteIndex(range.end),
                format: TextFormat {
                    italics: plain,
                    ..Default::default()
                },
            });
        }
        job.text = text.into();
        let (weak, strong) = (egui::Color32::YELLOW, egui::Color32::RED);
        // the second mark crosses from the second section into the third
        mark(&mut job, &[(2..3, weak), (5..10, strong)]);
        let pieces: Vec<_> = job
            .sections
            .iter()
            .map(|s| {
                let r = &s.byte_range;
                (r.start.0..r.end.0, s.format.italics, s.format.background)
            })
            .collect();
        let none = egui::Color32::TRANSPARENT;
        assert_eq!(
            pieces,
            [
                (0..2, false, none),
                (2..3, false, weak),
                (3..4, false, none),
                (4..5, true, none),
                (5..8, true, strong),
                (8..10, false, strong),
                (10..16, false, none),
            ]
        );
    }
}
