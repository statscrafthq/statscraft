//! Syntax text run against a dataset that is kept between runs: the one path shared by
//! `statscraft run`, the window's Run button and the window's live session. Splits, selects,
//! parses and executes; for the session a run is all or nothing, while the output of the
//! commands before an error stays (`Session::take_stopped`).

use crate::{Cell, Changes, Engine, Table, cell_text, header_text};
use serde::{Deserialize, Serialize};
use statscraft_data::Dataset;
use statscraft_syntax::{Command, RawCommand, SyntaxError};
use std::collections::VecDeque;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

/// One error, at a line and column of the syntax when known. `kind` is "syntax", "run",
/// "usage", "session", "file" or "window" (a syntax window of the open window).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Failure {
    pub kind: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expected: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Only on the first error of the window's reply to a run that stopped after some
    /// commands: the run's result as JSON, with their output. A command line that does not
    /// know this field reads the errors alone and fails, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped_run: Option<String>,
}

impl Failure {
    pub fn plain(kind: &str, message: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            message: message.into(),
            command: None,
            line: None,
            column: None,
            expected: vec![],
            hint: None,
            stopped_run: None,
        }
    }

    pub fn syntax(e: SyntaxError) -> Self {
        Self {
            line: Some(e.span.line),
            column: Some(e.span.column),
            expected: e.expected,
            hint: e.hint,
            ..Self::plain("syntax", e.message)
        }
    }

    pub fn text(&self) -> String {
        let mut s = String::new();
        if let (Some(line), Some(column)) = (self.line, self.column) {
            s.push_str(&format!("line {line}, column {column}: "));
        } else if let Some(line) = self.line {
            s.push_str(&format!("line {line}: "));
        }
        match &self.command {
            Some(command) => s.push_str(&with_command(command, &self.message)),
            None => s.push_str(&self.message),
        }
        if !self.expected.is_empty() {
            s.push_str(&format!("; expected: {}", self.expected.join(", ")));
        }
        if let Some(hint) = &self.hint {
            s.push_str(&format!("; hint: {hint}"));
        }
        s
    }
}

/// The message after the name of its command, once: many commands name themselves in their
/// messages already ("FACTOR: ...", "SET LOCALE: ..."), also after the name of a split group
/// ("g = 1: FACTOR: ...", shown as "FACTOR: g = 1: ...").
fn with_command(command: &str, message: &str) -> String {
    if command.is_empty() || own_name(command, message).is_some() || subject(command, message) {
        return message.to_string();
    }
    for (at, _) in message.match_indices(": ") {
        if let Some((name, rest)) = own_name(command, &message[at + 2..]) {
            return format!("{name}: {}: {rest}", &message[..at]);
        }
        if subject(command, &message[at + 2..]) {
            return message.to_string();
        }
    }
    format!("{command}: {message}")
}

/// Whether the message opens with the command as its subject, perhaps with a subcommand or
/// keyword after it ("TWOSTEP CLUSTER has ...", "DETECTANOMALY /SAVE names ...").
fn subject(command: &str, message: &str) -> bool {
    let Some(rest) = message
        .strip_prefix(command)
        .and_then(|r| r.strip_prefix(' '))
    else {
        return false;
    };
    rest.split(' ')
        .find(|w| {
            !w.chars()
                .all(|c| c.is_ascii_uppercase() || "/=_-".contains(c))
        })
        .is_some_and(|w| w.starts_with(|c: char| c.is_ascii_lowercase()))
}

/// The command's name and the rest when the message starts with it, alone or with keywords
/// or a subcommand after it ("SET LOCALE: ...", "FACTOR /SAVE: ...").
fn own_name<'a>(command: &str, message: &'a str) -> Option<(&'a str, &'a str)> {
    let (name, rest) = message.split_once(": ")?;
    // "RANK = 1: ..." is the split group of a variable named like the command, not the command
    if name.contains(" = ") {
        return None;
    }
    let longer = name
        .strip_prefix(command)?
        .strip_prefix(' ')
        .is_some_and(|more| {
            !more.is_empty()
                && more
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || " /=_-".contains(c))
        });
    (name == command || longer).then_some((name, rest))
}

/// What a run that stopped at an error did before it: the output of the commands that ran, in
/// order, and the files they wrote. The run's data changes are dropped, but its output stays,
/// as the output of the commands before an error does when a syntax file stops there.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Stopped {
    pub commands: Vec<CommandResult>,
    /// The data files SAVE, SAVE TRANSLATE, SAVE CODEPAGE and EXPORT wrote, as the commands
    /// named them; they stay written. Other files the commands wrote stay too, but are not
    /// listed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saved_data_files: Vec<String>,
}

/// A run's failures, with what it did before them.
struct Halt {
    failures: Vec<Failure>,
    stopped: Stopped,
}

impl From<Vec<Failure>> for Halt {
    fn from(failures: Vec<Failure>) -> Self {
        Self {
            failures,
            stopped: Stopped::default(),
        }
    }
}

/// The tables of one command, with the lines it came from.
#[derive(Debug, Serialize, Deserialize)]
pub struct CommandResult {
    pub name: String,
    pub first_line: u32,
    pub last_line: u32,
    pub tables: Vec<Table>,
    /// The charts it made, each with its numbers and labels.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub charts: Vec<crate::Chart>,
    /// What the command did differently from what was asked, without failing.
    pub warnings: Vec<String>,
    /// The output document its tables went to: the designated one when it ran. None when it
    /// made no tables.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    /// OUTPUT OPEN: the file as written and the items it read into `document`, for the window
    /// to show. Agents read the file itself, so it is not in the JSON.
    #[serde(skip)]
    pub opened: Option<(String, Vec<crate::output_file::Item>)>,
    /// OUTPUT MODIFY: per document the items that changed or went, for the window and for
    /// agents that follow the document.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modified: Vec<crate::output_modify::Modified>,
}

/// Lines `first` to `last` (from 1, inclusive) of a source: the syntax of one command. For many
/// commands of one source use `SourceLines`, which reads the text once.
pub fn source_lines(source: &str, first: u32, last: u32) -> String {
    let count = last.saturating_sub(first) as usize + 1;
    let lines: Vec<&str> = source
        .lines()
        .skip(first.saturating_sub(1) as usize)
        .take(count)
        .collect();
    lines.join("\n")
}

/// The lines of a source, so that a run of thousands of commands does not read the text from
/// its top for each one.
pub struct SourceLines<'a>(Vec<&'a str>);

impl<'a> SourceLines<'a> {
    pub fn new(text: &'a str) -> Self {
        Self(text.lines().collect())
    }

    /// The number of characters of line `number`, counted from 1.
    pub fn width(&self, number: u32) -> Option<usize> {
        self.0
            .get((number as usize).checked_sub(1)?)
            .map(|line| line.chars().count())
    }

    /// Lines `first` to `last`, counted from 1, joined by line breaks: `source_lines`.
    pub fn get(&self, first: u32, last: u32) -> String {
        let from = (first.saturating_sub(1) as usize).min(self.0.len());
        let count = last.saturating_sub(first) as usize + 1;
        let to = from.saturating_add(count).min(self.0.len());
        self.0[from..to].join("\n")
    }
}

/// What a run did. Serialized, it is the JSON that `statscraft run --json` prints; the command
/// line reads it back from the window to write a workbook.
#[derive(Debug, Serialize, Deserialize)]
pub struct RunResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Where the syntax of the run was kept: the syntax.sps file of a file session, or the
    /// syntax window of the open window. None for a check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trail: Option<String>,
    pub commands: Vec<CommandResult>,
    pub changes: Changes,
    /// Cases and variables of the active dataset after the run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dataset: Option<[usize; 2]>,
    /// Set by `Session` when the run changed the dataset it keeps; the command line sets it
    /// when it wrote the session file.
    pub saved: bool,
    /// A run that stopped at an error (`ok` false): the error. `commands` then holds the
    /// commands before it, and nothing of the session changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<Failure>,
    /// A run that stopped: the data files SAVE and its kin wrote before the error, which stay
    /// (see `Stopped::saved_data_files`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saved_data_files: Vec<String>,
}

impl RunResult {
    /// A run that stopped at `errors` after the commands of `stopped`, as `ok` false.
    pub fn stopped(errors: Vec<Failure>, stopped: Stopped) -> Self {
        Self {
            ok: false,
            session: None,
            trail: None,
            commands: stopped.commands,
            changes: Changes::default(),
            dataset: None,
            saved: false,
            errors,
            saved_data_files: stopped.saved_data_files,
        }
    }

    /// A run that stopped: a table that says where and why, to follow the tables of the
    /// commands before the error in a workbook or an output window. None for a run that did not.
    pub fn stop_note(&self) -> Option<Table> {
        if self.ok {
            return None;
        }
        let errors = self.errors.iter().map(|f| vec![Cell::Text(f.text())]);
        let end = "The run stopped at this error. The tables before this note come from the \
                   commands that ran before it; the run's changes to the data were not kept.";
        Some(Table {
            title: "Run stopped".into(),
            columns: vec!["Note".into()],
            rows: errors.chain([vec![Cell::Text(end.into())]]).collect(),
            ..Table::default()
        })
    }

    /// What `statscraft run` prints: pretty JSON, or Markdown tables and a summary.
    pub fn output(&self, json: bool, check_only: bool) -> String {
        self.output_with(json, check_only, false)
    }

    /// `output`, and with `vega_lite` the Vega-Lite specification of every chart: in JSON as
    /// its member `vega_lite`, in Markdown as a code block after its data table.
    pub fn output_with(&self, json: bool, check_only: bool, vega_lite: bool) -> String {
        if json {
            let value = self.to_json(vega_lite);
            return serde_json::to_string_pretty(&value).expect("plain data") + "\n";
        }
        let mut out = String::new();
        commands_markdown(&mut out, &self.commands, vega_lite);
        if !self.ok {
            // the errors go to standard error, after this
            for file in &self.saved_data_files {
                let _ = writeln!(out, "data file saved before the error: {file}");
            }
            let count = self.commands.len();
            let end = "nothing of the session changed";
            let _ = writeln!(out, "stopped after {count} command(s); {end}");
            return out;
        }
        let c = &self.changes;
        let list = |out: &mut String, title: &str, names: &[String]| {
            if !names.is_empty() {
                let _ = writeln!(out, "{title}: {}", names.join(", "));
            }
        };
        if let (None, Some([cases, variables])) = (c.cases_before, self.dataset) {
            let _ = writeln!(out, "dataset loaded: {cases} cases, {variables} variables");
        } else {
            list(&mut out, "variables added", &c.variables_added);
        }
        list(&mut out, "variables changed", &c.variables_changed);
        list(&mut out, "variables removed", &c.variables_removed);
        if c.cases_before.is_some() && c.cases_before != c.cases_after {
            let count = |n: Option<usize>| n.map_or("none".into(), |n| n.to_string());
            let _ = writeln!(
                out,
                "cases: {} -> {}",
                count(c.cases_before),
                count(c.cases_after)
            );
        }
        let verb = if check_only { "checked" } else { "ran" };
        let _ = writeln!(
            out,
            "{verb} {} command(s){}",
            self.commands.len(),
            if self.saved { ", session saved" } else { "" }
        );
        out
    }
}

impl RunResult {
    /// The result as JSON; with `vega_lite` every chart also holds its Vega-Lite specification.
    pub fn to_json(&self, vega_lite: bool) -> serde_json::Value {
        let mut value = serde_json::to_value(self).expect("plain data");
        if !vega_lite {
            return value;
        }
        for (i, command) in self.commands.iter().enumerate() {
            for (j, chart) in command.charts.iter().enumerate() {
                value["commands"][i]["charts"][j]["vega_lite"] = chart.vega_lite();
            }
        }
        value
    }
}

/// The tables, charts, changed output items and warnings of `commands`, in Markdown.
fn commands_markdown(out: &mut String, commands: &[CommandResult], vega_lite: bool) {
    for command in commands {
        for table in &command.tables {
            markdown(out, table);
        }
        for chart in &command.charts {
            markdown(out, &chart.data_table());
            if vega_lite {
                let spec = serde_json::to_string_pretty(&chart.vega_lite());
                let _ = writeln!(out, "```json\n{}\n```\n", spec.expect("plain data"));
            }
        }
        // OUTPUT MODIFY: the items as they are now, by their place in the document
        for document in &command.modified {
            for item in &document.items {
                let place = format!("{}, item {}", document.document, item.position + 1);
                match item.table.as_ref().filter(|_| !item.deleted) {
                    Some(table) => {
                        let hidden = if table.hidden { " (hidden)" } else { "" };
                        let _ = writeln!(out, "changed in {place}{hidden}:\n");
                        markdown(out, table);
                    }
                    None => {
                        let _ = writeln!(out, "deleted from {place}\n");
                    }
                }
            }
        }
        for warning in &command.warnings {
            let _ = writeln!(
                out,
                "warning: line {}: {}",
                command.first_line,
                with_command(&command.name, warning)
            );
        }
    }
}

pub(crate) fn markdown(out: &mut String, table: &Table) {
    let _ = writeln!(out, "### {}\n", table.title);
    // a pipe in a header is escaped as in a cell: a variable label with one split the header;
    // a line break of a label is <br>, as a table row is one line
    let titles: Vec<String> = (0..table.columns.len())
        .map(|i| {
            let mut path = table.column_groups.get(i).cloned().unwrap_or_default();
            path.push(table.columns[i].clone());
            path.retain(|level| !level.is_empty());
            let shown: Vec<String> = path.iter().map(|l| header_text(table, l)).collect();
            shown.join(" / ").replace('|', "\\|").replace('\n', "<br>")
        })
        .collect();
    let _ = writeln!(out, "| {} |", titles.join(" | "));
    let _ = writeln!(out, "|{}", " --- |".repeat(table.columns.len()));
    for (r, row) in table.rows.iter().enumerate() {
        let cells: Vec<String> = (0..row.len())
            .map(|c| {
                cell_text(table, r, c)
                    .replace('|', "\\|")
                    .replace('\n', "<br>")
            })
            .collect();
        let _ = writeln!(out, "| {} |", cells.join(" | "));
    }
    if let Some(caption) = &table.caption {
        let _ = writeln!(out, "\n{caption}");
    }
    out.push('\n');
}

/// What `statscraft describe` prints for a dataset.
pub fn describe_output(dataset: &Dataset, json: bool) -> String {
    let d = dataset.describe();
    if json {
        return serde_json::to_string_pretty(&d).expect("plain data") + "\n";
    }
    describe_text(&d)
}

fn describe_text(d: &statscraft_data::Description) -> String {
    let mut out = format!("{} cases, {} variables\n", d.case_count, d.variable_count);
    for v in &d.variables {
        let _ = write!(
            out,
            "{}\t{}\t{}\tvalid {}\t{}",
            v.name,
            v.format,
            v.measure,
            v.n_valid,
            v.label.as_deref().unwrap_or("")
        );
        if let Some(format) = &v.numbers_as_text {
            let _ = write!(out, "\tnumbers as text: ALTER TYPE {} ({format}).", v.name);
        }
        out.push('\n');
    }
    out
}

/// What a session keeps besides its datasets, as `describe` shows it.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct SessionState {
    /// The SET values given, by subcommand name; the others have their defaults.
    pub settings: std::collections::BTreeMap<String, String>,
    /// How many PRESERVE levels wait for a RESTORE.
    pub preserved: usize,
    /// Where relative file names start: the folder of the last CD, else the window caller's
    /// folder; None for the folder the program runs in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
    /// The name of the active dataset; None when it has none, or when there is no data.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_dataset: Option<String>,
    /// Every named dataset, the active one first, then the others open or only declared.
    pub datasets: Vec<NamedDataset>,
    pub macros: Vec<String>,
    /// The open output documents, in the order they were opened.
    pub output_documents: Vec<crate::OutputDocument>,
    /// The document new tables go to; None when none is open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub designated_output: Option<String>,
}

/// A named dataset as `describe` lists it; a name only declared has no counts.
#[derive(Debug, PartialEq, Serialize)]
pub struct NamedDataset {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cases: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variables: Option<usize>,
}

/// One entry of the log: the syntax as it was run and a one-line summary or the errors.
pub struct LogEntry {
    pub syntax: String,
    pub result: Result<String, Vec<Failure>>,
    /// The warnings of the run's commands, each as "line N: COMMAND: message", where a message
    /// that names its command (also with keywords or a subcommand, as in "SET LOCALE: " or
    /// "FACTOR /SAVE: ") keeps its own name.
    pub warnings: Vec<String>,
    /// Taken back by `Session::undo`, so a script made from the log leaves it out.
    pub undone: bool,
}

/// How many changes to the data undo goes back, at most.
const UNDO_STEPS: usize = 10;
/// How much memory the saved states may hold besides the current one, counting a column that
/// several of them share once. The newest step is kept even when it alone is over this.
const UNDO_BYTES: usize = 1 << 30;

/// A state the dataset can go back to, or forward to, with the log entry of the run between
/// it and the next state.
struct Step {
    engine: Engine,
    entry: usize,
    /// The data file of the window in that state; the caller gives it, the session only keeps it.
    file: Option<PathBuf>,
}

/// The active dataset kept between runs, and the log of every run.
#[derive(Default)]
pub struct Session {
    engine: Engine,
    pub log: Vec<LogEntry>,
    /// The states before the runs that changed the dataset, the oldest first.
    undo: Vec<Step>,
    /// The states undo left, the next to redo last. A new change empties it.
    redo: Vec<Step>,
    /// What the last run that failed did before its error; see `take_stopped`.
    stopped: Stopped,
}

/// A run taken from a session's current state. `execute` it on any thread, then hand the
/// result to `Session::apply` of the same session, before any other run is applied.
pub struct Job {
    engine: Engine,
    source: String,
    lines: Option<(u32, u32)>,
}

/// A finished `Job`.
pub struct Done {
    check: bool,
    syntax: String,
    result: Result<(Engine, RunResult, String), Vec<Failure>>,
    /// On a failure, what the run did before it.
    stopped: Stopped,
}

impl Session {
    pub fn with_dataset(dataset: Option<Dataset>) -> Self {
        Self {
            engine: Engine::with_dataset(dataset),
            ..Self::default()
        }
    }

    /// The folder of the syntax file, where INSERT, INCLUDE and CD start from; None for the
    /// current folder.
    pub fn set_base_dir(&mut self, dir: Option<std::path::PathBuf>) {
        self.engine.base_dir = dir;
    }

    /// The folder of the window's caller of a run: relative file names start from it while no
    /// CD is in force, and it stays for later runs until another caller gives its own; undo
    /// keeps it. The process's folder is never changed, so windows in one process do not
    /// disturb each other. A relative folder is refused: it would mean the process's folder.
    pub fn set_work_dir(&mut self, dir: PathBuf) -> Result<(), Vec<Failure>> {
        absolute(&dir)?;
        self.engine.work_dir = Some(dir);
        Ok(())
    }

    /// `check` with relative file names from the caller's folder `dir`, which the session does
    /// not keep. A relative `dir` is refused, as by `set_work_dir`.
    pub fn check_in(
        &mut self,
        dir: &Path,
        source: &str,
        lines: Option<(u32, u32)>,
    ) -> Result<RunResult, Vec<Failure>> {
        // a refused folder runs nothing: no earlier run's output may pass for this one's
        self.stopped = Stopped::default();
        absolute(dir)?;
        let mut job = self.job(source, lines, true);
        job.engine.work_dir = Some(dir.to_path_buf());
        self.apply(job.execute())
    }

    /// The named datasets other than the active one, and the active one's name.
    pub fn named_datasets(&self) -> (&[(String, Option<Dataset>)], Option<&str>) {
        self.engine.named_datasets()
    }

    /// The next free DataSetn name, as the window gives data it opens or keeps open.
    pub fn next_dataset_name(&self) -> String {
        self.engine.next_dataset_name()
    }

    /// The syntax that opens a data file from the window: `open` (such as `GET FILE='a.sav'.`)
    /// and a DATASET NAME with the next DataSetn name, so the dataset open before stays open.
    pub fn open_syntax(&self, open: &str) -> String {
        let name = self.engine.next_dataset_name();
        format!("{}\nDATASET NAME {name}.", open.trim_end())
    }

    /// The open output documents, in the order they were opened.
    pub fn output_documents(&self) -> Vec<crate::OutputDocument> {
        self.engine.output_documents()
    }

    /// The output document the next tables go to; None when none is open.
    pub fn designated_output(&self) -> Option<&str> {
        self.engine.designated_output()
    }

    /// The output documents, to keep between the runs of a file session.
    pub fn kept_output(&self) -> crate::KeptOutput {
        self.engine.kept_output()
    }

    /// Puts back the output documents a file session kept.
    pub fn keep_output(&mut self, kept: crate::KeptOutput) {
        self.engine.keep_output(kept);
    }

    /// The items of an open output document, as OUTPUT SAVE writes them.
    pub fn output_items(&self, document: &str) -> Option<&[crate::output_file::Item]> {
        self.engine.output_items(document)
    }

    /// Deletes items from an output document, as the output window does: `positions` count its
    /// tables, charts and other items in order (`output_file::leaves`). The log shows it as a
    /// comment, so a script made from the log still runs. Call it only while no run goes on: a
    /// run works on a copy of the session and would bring the items back.
    pub fn delete_output(&mut self, document: &str, positions: &[usize]) -> Result<(), String> {
        let titles = self
            .engine
            .delete_output(document, positions)
            .map_err(|e| e.0)?;
        let what = match titles.len() {
            1 => "1 item".to_string(),
            n => format!("{n} items"),
        };
        let titles: Vec<String> = titles
            .iter()
            .map(|t| t.replace(['\n', '\r'], " "))
            .collect();
        self.log.push(LogEntry {
            syntax: format!(
                "* The output window deleted {what} from {document}: {}.",
                titles.join("; ")
            ),
            result: Ok(format!("deleted {what} from {document}")),
            warnings: Vec::new(),
            undone: false,
        });
        Ok(())
    }

    /// Puts a plugin's decorations on tables of an output document, each by its place as
    /// `delete_output` counts it. Call it only while no run goes on, for the same reason.
    pub fn decorate_output(
        &mut self,
        document: &str,
        decorations: Vec<(usize, crate::plugin::Answer)>,
    ) -> Result<(), String> {
        self.engine
            .decorate_output(document, decorations)
            .map_err(|e| e.0)
    }

    /// The macros and macro settings the runs so far defined.
    pub fn macros(&self) -> &statscraft_syntax::MacroState {
        self.engine.macros()
    }

    /// Puts back the macros a session kept.
    pub fn set_macros(&mut self, macros: statscraft_syntax::MacroState) {
        self.engine.set_macros(macros);
    }

    /// Puts back the named datasets a session kept.
    pub fn set_named_datasets(
        &mut self,
        datasets: Vec<(String, Option<Dataset>)>,
        active: Option<String>,
    ) {
        self.engine.set_named_datasets(datasets, active);
    }

    pub fn dataset(&self) -> Option<&Dataset> {
        self.engine.dataset()
    }

    /// The SET CCA to CCE specifications, to show custom currency values as the output does.
    pub fn currencies(&self) -> crate::Currencies {
        self.engine.currencies()
    }

    /// The value of a SET subcommand, such as TVARS: as SET gave it, else its default.
    pub fn setting(&self, name: &str) -> String {
        self.engine.setting(name)
    }

    /// The SET values, PRESERVE levels and CD folder, as SET, PRESERVE and CD commands.
    pub fn settings_syntax(&self) -> String {
        self.engine.settings_syntax()
    }

    /// Puts back the settings that `settings_syntax` wrote.
    pub fn restore_settings(&mut self, text: &str) -> Result<(), Vec<Failure>> {
        self.engine
            .restore_settings(text)
            .map_err(|e| vec![Failure::plain("session", format!("settings: {e}"))])
    }

    /// Where the random numbers stand after the runs so far: the next run goes on from there.
    pub fn random_state(&self) -> crate::RandomState {
        self.engine.random_state()
    }

    /// Goes on from `state`; call it after `restore_settings`, which puts back the seeds.
    pub fn set_random_state(&mut self, state: crate::RandomState) {
        self.engine.set_random_state(state);
    }

    /// What `statscraft describe --session` prints: the active dataset and what the session
    /// keeps besides it. None when it holds neither.
    pub fn describe(&self, json: bool) -> Option<String> {
        let state = self.engine.session_state();
        let dataset = self.dataset();
        if dataset.is_none() && state == SessionState::default() {
            return None;
        }
        let comma = self.setting("DECIMAL").eq_ignore_ascii_case("COMMA");
        if json {
            #[derive(Serialize)]
            struct Described<'a> {
                #[serde(flatten)]
                dataset: Option<statscraft_data::Description>,
                session: &'a SessionState,
            }
            let described = Described {
                dataset: dataset.map(|d| d.describe_with(comma)),
                session: &state,
            };
            return Some(serde_json::to_string_pretty(&described).expect("plain data") + "\n");
        }
        let mut out = dataset.map_or_else(
            || "no active dataset\n".into(),
            |d| describe_text(&d.describe_with(comma)),
        );
        let settings: Vec<String> = state
            .settings
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        let mut line = |title: &str, text: String| {
            if !text.is_empty() {
                let _ = writeln!(out, "{title}: {text}");
            }
        };
        line("settings", settings.join(" "));
        if state.preserved > 0 {
            line("PRESERVE levels", state.preserved.to_string());
        }
        line("directory", state.directory.unwrap_or_default());
        line("active dataset", state.active_dataset.unwrap_or_default());
        let datasets = state.datasets.iter().map(|d| match (d.cases, d.variables) {
            (Some(cases), Some(variables)) => {
                format!("{} ({cases} cases, {variables} variables)", d.name)
            }
            _ => format!("{} (declared)", d.name),
        });
        line("datasets", datasets.collect::<Vec<_>>().join(", "));
        line("macros", state.macros.join(", "));
        let documents = state.output_documents.iter();
        let documents = documents.map(|d| format!("{} ({} tables)", d.name, d.tables));
        line("output documents", documents.collect::<Vec<_>>().join(", "));
        line(
            "designated output",
            state.designated_output.unwrap_or_default(),
        );
        Some(out)
    }

    /// Runs `source`, or with `lines` only the commands inside that inclusive line range. All or
    /// nothing: when one command fails, the dataset stays as it was. Every call is logged with
    /// the syntax that ran, which for a line range is just those lines.
    pub fn run(
        &mut self,
        source: &str,
        lines: Option<(u32, u32)>,
    ) -> Result<RunResult, Vec<Failure>> {
        let done = self.job(source, lines, false).execute();
        self.apply(done)
    }

    /// Runs on a copy with file writes skipped; keeps and logs nothing.
    pub fn check(
        &mut self,
        source: &str,
        lines: Option<(u32, u32)>,
    ) -> Result<RunResult, Vec<Failure>> {
        let done = self.job(source, lines, true).execute();
        self.apply(done)
    }

    /// A run of `source` on the current dataset, to `execute` elsewhere. The engine and its
    /// dataset are reference counted, so the copy is cheap and a failed run just drops it.
    pub fn job(&self, source: &str, lines: Option<(u32, u32)>, check: bool) -> Job {
        let mut engine = self.engine.clone();
        engine.dry_run = check;
        Job {
            engine,
            source: source.to_string(),
            lines,
        }
    }

    /// Keeps the dataset of a successful run and logs it; a check changes nothing.
    pub fn apply(&mut self, done: Done) -> Result<RunResult, Vec<Failure>> {
        self.stopped = done.stopped;
        match done.result {
            Ok((mut engine, result, summary)) => {
                if !done.check {
                    engine.dry_run = false;
                    let mut before = std::mem::replace(&mut self.engine, engine);
                    if result.saved {
                        // undo leaves the output as it is, so a copy of it is not kept
                        before.documents = Default::default();
                        let entry = self.log.len();
                        self.undo.push(Step {
                            engine: before,
                            entry,
                            file: None,
                        });
                        self.redo.clear();
                        self.trim_history();
                    }
                    let warnings = result.commands.iter().flat_map(|c| {
                        c.warnings.iter().map(move |w| {
                            format!("line {}: {}", c.first_line, with_command(&c.name, w))
                        })
                    });
                    self.log.push(LogEntry {
                        syntax: done.syntax,
                        result: Ok(summary),
                        warnings: warnings.collect(),
                        undone: false,
                    });
                }
                Ok(result)
            }
            Err(errors) => {
                if !done.check {
                    self.log.push(LogEntry {
                        syntax: done.syntax,
                        result: Err(errors.clone()),
                        warnings: Vec::new(),
                        undone: false,
                    });
                }
                Err(errors)
            }
        }
    }

    /// What the last run or check did before the error it stopped at: the output of the
    /// commands that ran and the files they wrote. Empty after a run that did not fail, or
    /// that failed before any command ran; taking it empties it.
    pub fn take_stopped(&mut self) -> Stopped {
        std::mem::take(&mut self.stopped)
    }

    /// `errors` of the last run, as a result that holds what the run did before them when it
    /// stopped after some commands (see `RunResult::stopped`); else the errors as they are.
    pub fn stopped_result(&mut self, errors: Vec<Failure>) -> Result<RunResult, Vec<Failure>> {
        let stopped = self.take_stopped();
        match stopped.commands.is_empty() {
            true => Err(errors),
            // no command ran before the error: the errors alone tell what happened
            false => Ok(RunResult::stopped(errors, stopped)),
        }
    }

    /// The syntax of the run that `undo` would take back.
    pub fn undoable(&self) -> Option<&str> {
        self.undo.last().map(|s| self.log[s.entry].syntax.as_str())
    }

    /// The syntax of the run that `redo` would do again.
    pub fn redoable(&self) -> Option<&str> {
        self.redo.last().map(|s| self.log[s.entry].syntax.as_str())
    }

    /// Puts back the dataset from before the last run that changed it and is not taken back
    /// yet, up to `UNDO_STEPS` runs back. `redo` does the run again.
    pub fn undo(&mut self) -> bool {
        self.go(true, None).is_some()
    }

    /// Does again the run that the last `undo` took back, unless a change came after it.
    pub fn redo(&mut self) -> bool {
        self.go(false, None).is_some()
    }

    /// `undo` for a caller that keeps the data file of each state: `file` is the current one,
    /// and the file of the state put back is returned (see `keep_file`).
    pub fn undo_with_file(&mut self, file: Option<PathBuf>) -> Option<Option<PathBuf>> {
        self.go(true, file)
    }

    /// `redo` for a caller that keeps the data file of each state, as `undo_with_file`.
    pub fn redo_with_file(&mut self, file: Option<PathBuf>) -> Option<Option<PathBuf>> {
        self.go(false, file)
    }

    /// Notes `file` as the data file before the run just applied, if it changed the dataset.
    pub fn keep_file(&mut self, file: Option<PathBuf>) {
        let last = self.log.len().checked_sub(1);
        if let Some(step) = self.undo.last_mut().filter(|s| Some(s.entry) == last) {
            step.file = file;
        }
    }

    /// Moves one state back (`undo`) or forward: the current state goes on the other stack.
    fn go(&mut self, undo: bool, file: Option<PathBuf>) -> Option<Option<PathBuf>> {
        let step = if undo {
            self.undo.pop()
        } else {
            self.redo.pop()
        }?;
        // the output and the caller's folder stay: the window keeps showing the output, and
        // undo is about the data
        let documents = std::mem::take(&mut self.engine.documents);
        let work_dir = self.engine.work_dir.take();
        let mut engine = step.engine;
        engine.documents = documents;
        engine.work_dir = work_dir;
        let left = std::mem::replace(&mut self.engine, engine);
        self.log[step.entry].undone = undo;
        let other = Step {
            engine: left,
            entry: step.entry,
            file,
        };
        if undo {
            self.redo.push(other);
        } else {
            self.undo.push(other);
        }
        Some(step.file)
    }

    /// Drops the oldest states while there are more than `UNDO_STEPS` or they hold more than
    /// `UNDO_BYTES`; the newest stays.
    fn trim_history(&mut self) {
        self.trim_to(UNDO_STEPS, UNDO_BYTES);
    }

    fn trim_to(&mut self, steps: usize, bytes: usize) {
        while self.undo.len() > steps || (self.undo.len() > 1 && self.history_bytes() > bytes) {
            self.undo.remove(0);
        }
    }

    /// The memory the saved states hold that the current state does not.
    fn history_bytes(&self) -> usize {
        let mut now = std::collections::HashMap::new();
        self.engine.column_memory(&mut now);
        let mut saved = std::collections::HashMap::new();
        for step in self.undo.iter().chain(&self.redo) {
            step.engine.column_memory(&mut saved);
        }
        saved
            .iter()
            .filter(|(id, _)| !now.contains_key(*id))
            .map(|(_, bytes)| bytes)
            .sum()
    }
}

impl Job {
    /// The first command's name, for a busy indicator.
    pub fn label(&self) -> String {
        statscraft_syntax::split_commands(&self.source)
            .ok()
            .and_then(|all| all.into_iter().next().map(|c| c.name))
            .unwrap_or_default()
    }

    pub fn execute(self) -> Done {
        let syntax = match self.lines {
            Some((first, last)) => self
                .source
                .lines()
                // a range from 0 or reversed (from a client of the window) fails in `run`
                .skip(first.saturating_sub(1) as usize)
                .take(last.saturating_sub(first) as usize + 1)
                .collect::<Vec<_>>()
                .join("\n"),
            None => self.source.trim_end().to_string(),
        };
        let check = self.engine.dry_run;
        let (result, stopped) = match run(self.engine, &self.source, self.lines) {
            Ok(done) => (Ok(done), Stopped::default()),
            Err(halt) => (Err(halt.failures), halt.stopped),
        };
        Done {
            check,
            syntax,
            result,
            stopped,
        }
    }
}

/// Refuses a relative caller's folder: it would mean the process's folder.
pub(crate) fn absolute(dir: &Path) -> Result<(), Vec<Failure>> {
    if dir.is_absolute() {
        return Ok(());
    }
    let message = format!(
        "the caller's folder {} is not an absolute path",
        dir.display()
    );
    Err(vec![Failure::plain("usage", message)])
}

/// A run waiting in a `RunQueue`.
pub struct Queued<T> {
    pub source: String,
    pub lines: Option<(u32, u32)>,
    pub check: bool,
    /// The folder of the syntax file the run came from (see `Session::set_base_dir`).
    pub base_dir: Option<PathBuf>,
    /// The caller's folder, absolute (the caller checks it): a run keeps it for the runs after
    /// it, as `Session::set_work_dir`; a check uses it alone, as `Session::check_in`. None: the
    /// session's.
    pub work_dir: Option<PathBuf>,
    /// What the caller wants back with the result, such as the window that asked.
    pub tag: T,
}

struct Running<T> {
    tag: T,
    label: String,
    done: mpsc::Receiver<Done>,
}

/// The runs of every window, one at a time in the order they came: a run asked for while
/// another runs waits its turn, and a failed run does not stop the ones after it. Each run
/// starts from the session as the runs before it left it.
pub struct RunQueue<T> {
    waiting: VecDeque<Queued<T>>,
    running: Option<Running<T>>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl<T> RunQueue<T> {
    /// `wake` is called on the worker thread when a run ends, for example to repaint the window.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            waiting: VecDeque::new(),
            running: None,
            wake: Arc::new(wake),
        }
    }

    /// Puts a run at the end of the queue; it starts at once when nothing runs.
    pub fn push(&mut self, session: &mut Session, run: Queued<T>) {
        self.waiting.push_back(run);
        if self.running.is_none() {
            self.start(session);
        }
    }

    /// The tag and the first command's name of the run on the worker thread.
    pub fn running(&self) -> Option<(&T, &str)> {
        self.running.as_ref().map(|r| (&r.tag, r.label.as_str()))
    }

    /// How many runs wait behind the running one.
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    pub fn is_idle(&self) -> bool {
        self.running.is_none()
    }

    /// A finished run, applied to the session, with its tag; the next run has started by then.
    /// None while the run goes on or when nothing runs. Call it from the window's update loop.
    pub fn poll(&mut self, session: &mut Session) -> Option<(T, Result<RunResult, Vec<Failure>>)> {
        self.finish(session, false)
    }

    /// Like `poll`, but waits for the running run to end. None when nothing runs.
    pub fn wait(&mut self, session: &mut Session) -> Option<(T, Result<RunResult, Vec<Failure>>)> {
        self.finish(session, true)
    }

    fn finish(
        &mut self,
        session: &mut Session,
        block: bool,
    ) -> Option<(T, Result<RunResult, Vec<Failure>>)> {
        let running = self.running.as_ref()?;
        let done = match block {
            true => running.done.recv().ok(),
            false => match running.done.try_recv() {
                Ok(done) => Some(done),
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => None,
            },
        };
        let running = self.running.take().expect("checked above");
        let result = match done {
            Some(done) => session.apply(done),
            None => Err(vec![Failure::plain("run", "the run stopped unexpectedly")]),
        };
        self.start(session);
        Some((running.tag, result))
    }

    /// Starts the next waiting run, from the session as it is now.
    fn start(&mut self, session: &mut Session) {
        let Some(run) = self.waiting.pop_front() else {
            return;
        };
        session.set_base_dir(run.base_dir);
        // a run keeps its caller's folder, as `set_work_dir`; a check uses it alone
        if let Some(dir) = run.work_dir.clone().filter(|_| !run.check) {
            debug_assert!(dir.is_absolute(), "the caller checks the folder");
            session.engine.work_dir = Some(dir);
        }
        let mut job = session.job(&run.source, run.lines, run.check);
        if run.check && run.work_dir.is_some() {
            job.engine.work_dir = run.work_dir;
        }
        let label = job.label();
        let (sender, done) = mpsc::channel();
        let wake = Arc::clone(&self.wake);
        std::thread::spawn(move || {
            let _ = sender.send(job.execute());
            wake();
        });
        self.running = Some(Running {
            tag: run.tag,
            label,
            done,
        });
    }
}

/// A syntax error as a failure. A column beyond the end of its line is the column of the text a
/// macro made of that line (a MATRIX program, which keeps no origin of its lines, reports so):
/// the hint says it, as that of an error in an expansion that has one does.
fn syntax_failure(e: SyntaxError, lines: &SourceLines) -> Failure {
    let mut failure = Failure::syntax(e);
    let beyond = match (failure.line, failure.column) {
        (Some(line), Some(column)) => lines
            .width(line)
            .is_some_and(|width| column as usize > width + 1),
        _ => false,
    };
    let known = failure
        .hint
        .as_deref()
        .is_some_and(|h| h.starts_with("in "));
    if beyond && !known {
        failure.hint = Some(match failure.hint.take() {
            Some(own) => format!("in the expansion of a macro; {own}"),
            None => "in the expansion of a macro".into(),
        });
    }
    failure
}

fn run(
    mut engine: Engine,
    source: &str,
    lines: Option<(u32, u32)>,
) -> Result<(Engine, RunResult, String), Halt> {
    // macros of earlier runs serve this one; those of the lines that run are kept after it
    let start = engine.macros().clone();
    let mut macros = start.clone();
    let source_lines = SourceLines::new(source);
    let all = statscraft_syntax::split_commands_with(
        source,
        // INSERT and INCLUDE read their files here, from where the run's commands would look
        Some(&engine.syntax_folder()),
        &mut macros,
        lines,
    )
    .map_err(|e| vec![syntax_failure(e, &source_lines)])?;
    let selected: &[RawCommand] = match lines {
        Some((first, last)) => statscraft_syntax::select_lines(&all, first, last)
            .map_err(|e| vec![syntax_failure(e, &source_lines)])?,
        None => &all,
    };
    let mut commands: Vec<(RawCommand, Command)> = Vec::new();
    let mut errors = Vec::new();
    for (range, parsed) in statscraft_syntax::parse_raws(selected) {
        match parsed {
            Ok(command) => {
                // a DO REPEAT runs to the line of its END REPEAT
                let raw = RawCommand {
                    last_line: selected[range.end - 1].last_line,
                    ..selected[range.start].clone()
                };
                commands.push((raw, command));
            }
            Err(e) => errors.push(syntax_failure(e, &source_lines)),
        }
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }
    if commands.is_empty() {
        return Err(vec![Failure {
            line: lines.map(|(first, _)| first),
            ..Failure::plain("usage", "no command to run")
        }]
        .into());
    }

    let before = engine.dataset().cloned();
    let named = |engine: &Engine| {
        let (datasets, active) = engine.named_datasets();
        (datasets.to_vec(), active.map(str::to_string))
    };
    let named_before = named(&engine);
    let kept = |engine: &Engine| (engine.settings_syntax(), engine.random_state());
    let kept_before = kept(&engine);
    let mut outputs = Vec::new();
    let mut saved = Vec::new();
    let lines_of = SourceLines::new(source);
    for (raw, command) in &commands {
        let fail = |e: crate::Error| {
            vec![Failure {
                command: Some(raw.name.clone()),
                line: Some(raw.first_line),
                hint: raw.origin.as_ref().map(|origin| format!("in {origin}")),
                ..Failure::plain("run", e.to_string())
            }]
        };
        // SET FORMAT gives the numeric variables a command creates its format
        let names: Vec<String> = match engine.new_variable_format() {
            Some(_) => engine.dataset().map_or_else(Vec::new, |d| {
                d.variable_names().map(str::to_string).collect()
            }),
            None => Vec::new(),
        };
        engine.set_command_place(&raw.name, raw.first_line);
        // the output of the commands before an error stays with the failure
        let halt = |failures: Vec<Failure>, outputs: Vec<CommandResult>, saved: Vec<String>| Halt {
            failures,
            stopped: Stopped {
                commands: outputs,
                saved_data_files: saved,
            },
        };
        let mut tables = match engine.execute(command) {
            Ok(tables) => tables,
            Err(e) => {
                let mut failure = fail(e);
                // a command inside a LOOP fails when the loop runs, at END LOOP: name it
                if let Some((name, line)) = engine.error_command() {
                    failure[0].command = Some(name);
                    failure[0].line = Some(line);
                }
                // a statement of a MATRIX program knows its own place
                if let Some((line, column)) = engine.error_position() {
                    failure[0].line = Some(line);
                    failure[0].column = Some(column);
                }
                // and its tables before the error show, as those of the commands before it
                let tables = engine.failed_tables();
                if !tables.is_empty() {
                    outputs.push(CommandResult {
                        name: raw.name.clone(),
                        first_line: raw.first_line,
                        last_line: raw.last_line,
                        tables,
                        charts: Vec::new(),
                        warnings: engine.warnings().to_vec(),
                        document: None,
                        opened: None,
                        modified: Vec::new(),
                    });
                }
                return Err(halt(failure, outputs, saved));
            }
        };
        if let Some(file) = saved_data_file(command).filter(|_| !engine.dry_run) {
            saved.push(file);
        }
        if let Err(e) = engine.format_new_variables(command, &names) {
            return Err(halt(fail(e), outputs, saved));
        }
        // under SET DECIMAL=COMMA the tables show the comma where the setting's mark goes
        // and so do the numbers in the texts a procedure writes, but not those of the user's data
        let protected = engine
            .setting("DECIMAL")
            .eq_ignore_ascii_case("COMMA")
            .then(|| crate::decimal_text::user_texts(engine.dataset()));
        if let Some(protected) = &protected {
            for table in tables.iter_mut() {
                table.decimal_comma = true;
                crate::decimal_text::comma_table(table, protected);
            }
        }
        // an OMS file that cannot be written is a warning: the command's own output stays
        if let Err(e) = engine.route_output(&raw.name, &mut tables, true) {
            engine.warn(format!("OMS: {e}"));
        }
        // SET MPRINT=YES: the command as macro expansion made it, before its results
        if let Some(echo) = &raw.echo {
            let rows = echo.lines().map(|l| vec![Cell::Text(l.to_string())]);
            let table = Table {
                title: "Macro expansion".into(),
                columns: vec!["Syntax".into()],
                rows: rows.collect(),
                ..Table::default()
            };
            tables.insert(0, table);
        }
        // a command with no tables and no charts records nothing, so its text is not read
        let syntax = match tables.is_empty() && engine.charts.is_empty() {
            true => String::new(),
            false => lines_of.get(raw.first_line, raw.last_line),
        };
        let mut document = engine.record_output(&raw.name, &syntax, &tables, false);
        let opened = engine.take_opened().map(|(name, file, items)| {
            document = Some(name);
            (file, items)
        });
        outputs.push(CommandResult {
            name: raw.name.clone(),
            first_line: raw.first_line,
            last_line: raw.last_line,
            tables,
            charts: engine.take_charts(),
            warnings: engine
                .warnings()
                .iter()
                .map(|w| match &protected {
                    Some(protected) => crate::decimal_text::comma_text(w, protected),
                    None => w.clone(),
                })
                .collect(),
            document,
            opened,
            modified: engine.take_modified(),
        });
    }
    // the end of the run has no command of its own: the last command that ran is the place
    if let Err(e) = engine.finish() {
        let mut failure = Failure {
            line: outputs.last().map(|last| last.last_line),
            ..Failure::plain("run", e.to_string())
        };
        // a waiting transformation that failed in the pass names itself
        if let Some((name, line)) = engine.error_command() {
            failure.command = Some(name);
            failure.line = Some(line);
        }
        let stopped = Stopped {
            commands: outputs,
            saved_data_files: saved,
        };
        return Err(Halt {
            failures: vec![failure],
            stopped,
        });
    }
    // what the pass at the end of the run printed shows with the last command
    let mut printed = std::mem::take(&mut engine.flushed);
    if let Some(last) = outputs.last_mut() {
        if let Err(e) = engine.route_output(&last.name, &mut printed, false) {
            engine.warn(format!("OMS: {e}"));
        }
        let syntax = match printed.is_empty() && engine.charts.is_empty() {
            true => String::new(),
            false => lines_of.get(last.first_line, last.last_line),
        };
        let append = last.document.is_some() && last.opened.is_none();
        if let Some(document) = engine.record_output(&last.name, &syntax, &printed, append) {
            last.document = Some(document);
        }
        last.tables.extend(printed);
    }
    // the handles are those the FILE HANDLE commands that ran defined
    macros.set_handles(engine.macros().handles().clone());
    let macros_changed = macros != start;
    engine.set_macros(macros);
    let after = engine.dataset();
    let changes = Changes::between(before.as_ref(), after);
    let summary = summary(&changes, after, &outputs);
    let result = RunResult {
        ok: true,
        session: None,
        trail: None,
        changes,
        dataset: after.map(|d| [d.case_count(), d.variable_count()]),
        // compare whole datasets: a weight change shows in no variable
        saved: !engine.dry_run
            && (before.as_ref() != after
                || named_before != named(&engine)
                || macros_changed
                || kept_before != kept(&engine)),
        commands: outputs,
        errors: Vec::new(),
        saved_data_files: Vec::new(),
    };
    Ok((engine, result, summary))
}

/// The file a command that ran wrote at once, as it names it: SAVE, SAVE TRANSLATE to a file,
/// SAVE CODEPAGE and EXPORT. (PRINT, WRITE and XSAVE write at the next data pass.)
fn saved_data_file(command: &Command) -> Option<String> {
    let file = match command {
        Command::Save { outfile, .. } => outfile,
        Command::SaveTranslate(save) => &save.outfile,
        Command::SaveCodepage(save) => &save.outfile,
        Command::Export(export) => &export.outfile,
        Command::SortCases(_, Some(outfile), _) => outfile,
        _ => return None,
    };
    (!file.is_empty()).then(|| file.clone())
}

/// What a run did, in one line for the log, built from the engine's `Changes`.
pub fn summary(changes: &Changes, after: Option<&Dataset>, outputs: &[CommandResult]) -> String {
    let mut parts = Vec::new();
    let tables: usize = outputs.iter().map(|o| o.tables.len()).sum();
    parts.push(format!(
        "{} command{}",
        outputs.len(),
        if outputs.len() == 1 { "" } else { "s" }
    ));
    if tables > 0 {
        parts.push(format!(
            "{tables} table{}",
            if tables == 1 { "" } else { "s" }
        ));
    }
    let list = |title: &str, names: &[String]| {
        const SHOWN: usize = 8;
        let mut text = names[..names.len().min(SHOWN)].join(", ");
        if names.len() > SHOWN {
            text.push_str(&format!(" and {} more", names.len() - SHOWN));
        }
        format!("{title}: {text}")
    };
    if let (None, Some(data)) = (changes.cases_before, after) {
        parts.push(format!(
            "dataset loaded: {} cases, {} variables",
            data.case_count(),
            data.variable_count()
        ));
    } else if !changes.variables_added.is_empty() {
        parts.push(list("added", &changes.variables_added));
    }
    if !changes.variables_changed.is_empty() {
        parts.push(list("changed", &changes.variables_changed));
    }
    if !changes.variables_removed.is_empty() {
        parts.push(list("removed", &changes.variables_removed));
    }
    if changes.cases_before.is_some() && changes.cases_before != changes.cases_after {
        let count = |n: Option<usize>| n.map_or("none".into(), |n| n.to_string());
        parts.push(format!(
            "cases: {} to {}",
            count(changes.cases_before),
            count(changes.cases_after)
        ));
    }
    parts.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn fixture(name: &str) -> String {
        format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
    }

    pub fn survey() -> Session {
        let mut session = Session::default();
        let get = format!("GET FILE='{}'.", fixture("survey_basic.sav"));
        session.run(&get, None).unwrap();
        session
    }

    #[test]
    fn a_run_returns_tables_and_logs_its_syntax_and_changes() {
        let mut session = survey();
        assert_eq!(
            session.log[0].result.as_ref().unwrap(),
            "1 command; dataset loaded: 200 cases, 19 variables"
        );
        let result = session
            .run("FREQUENCIES VARIABLES=gender.\nCOMPUTE x = age * 2.", None)
            .unwrap();
        let outputs = &result.commands;
        assert_eq!(outputs.len(), 2);
        assert_eq!(outputs[0].name, "FREQUENCIES");
        assert_eq!(outputs[0].tables.len(), 1);
        assert_eq!((outputs[1].first_line, outputs[1].last_line), (2, 2));
        assert!(result.saved);
        assert_eq!(result.dataset, Some([200, 20]));
        let entry = &session.log[1];
        assert_eq!(
            entry.syntax,
            "FREQUENCIES VARIABLES=gender.\nCOMPUTE x = age * 2."
        );
        assert_eq!(
            entry.result.as_ref().unwrap(),
            "2 commands; 1 table; added: x"
        );
        assert!(!session.run("FREQUENCIES gender.", None).unwrap().saved);
    }

    #[test]
    fn warnings_reach_the_text_the_json_and_the_log() {
        let mut session = survey();
        let result = session
            .run("COMPUTE x = 1.\nDESCRIPTIVES age plan.", None)
            .unwrap();
        let warning = "no statistics for string variables: plan";
        assert!(result.commands[0].warnings.is_empty());
        assert_eq!(result.commands[1].warnings, [warning]);
        let text = result.output(false, false);
        assert!(
            text.contains(&format!("warning: line 2: DESCRIPTIVES: {warning}\n")),
            "{text}"
        );
        let json: serde_json::Value = serde_json::from_str(&result.output(true, false)).unwrap();
        assert_eq!(json["commands"][0]["warnings"], serde_json::json!([]));
        assert_eq!(json["commands"][1]["warnings"][0], warning);
        assert_eq!(
            session.log[1].warnings,
            [format!("line 2: DESCRIPTIVES: {warning}")]
        );
    }

    #[test]
    fn a_message_names_its_command_once() {
        assert_eq!(
            with_command("PPLOT", "PPLOT: z is empty"),
            "PPLOT: z is empty"
        );
        assert_eq!(with_command("PPLOT", "z is empty"), "PPLOT: z is empty");
        assert_eq!(
            with_command("PPLOT", "PPLOT APPLY: no earlier PPLOT"),
            "PPLOT APPLY: no earlier PPLOT"
        );
        assert_eq!(with_command("SET", "SETTINGS: kept"), "SET: SETTINGS: kept");
        assert_eq!(
            with_command("TWOSTEP CLUSTER", "TWOSTEP CLUSTER has no variable left"),
            "TWOSTEP CLUSTER has no variable left"
        );
        assert_eq!(
            with_command("RANK", "g = 1: RANK leaves out x: constant"),
            "g = 1: RANK leaves out x: constant"
        );
        assert_eq!(
            with_command("RANK", "RANKING x failed"),
            "RANK: RANKING x failed"
        );
        assert_eq!(
            with_command(
                "DETECTANOMALY",
                "DETECTANOMALY /SAVE names a, taken: rename"
            ),
            "DETECTANOMALY /SAVE names a, taken: rename"
        );
        assert_eq!(
            with_command("FACTOR", "FACTOR /SAVE: 5 scores"),
            "FACTOR /SAVE: 5 scores"
        );
        assert_eq!(
            with_command("FACTOR", "g = 1: FACTOR /SAVE: 5 scores"),
            "FACTOR /SAVE: g = 1: 5 scores"
        );
        assert_eq!(with_command("", "no command"), "no command");
        assert_eq!(
            with_command("FACTOR", "FACTOR /MATRIX=IN: no N"),
            "FACTOR /MATRIX=IN: no N"
        );
        assert_eq!(
            with_command("RANK", "RANK = A: ties"),
            "RANK: RANK = A: ties"
        );
        assert_eq!(
            with_command("FACTOR", "FACTOR GROUP = LOW: FACTOR: x"),
            "FACTOR: FACTOR GROUP = LOW: x"
        );
        // a split group of a variable named like the command is not the command's own name
        assert_eq!(
            with_command("RANK", "RANK = 1: ties in x"),
            "RANK: RANK = 1: ties in x"
        );
        // read as the command's own name: many messages open with it ("WEIGHT has ..."); a
        // variable named like the command then loses the prefix, which still reads right
        assert_eq!(
            with_command("WEIGHT", "WEIGHT has negative values"),
            "WEIGHT has negative values"
        );
        assert_eq!(
            with_command("SET", "g = 1: SET LOCALE: no mark"),
            "SET LOCALE: g = 1: no mark"
        );
        assert_eq!(
            with_command("PPLOT", "g = 1: PPLOT: z is empty"),
            "PPLOT: g = 1: z is empty"
        );
        assert_eq!(
            with_command("PPLOT", "g = 1: z is empty"),
            "PPLOT: g = 1: z is empty"
        );
    }

    #[test]
    fn a_warning_names_its_command_once() {
        let mut session = survey();
        let result = session
            .run("COMPUTE z = $SYSMIS.\nPPLOT age z.", None)
            .unwrap();
        let warning = "PPLOT: z has fewer than two values to plot";
        assert_eq!(result.commands[1].warnings, [warning]);
        let text = result.output(false, false);
        assert!(
            text.contains(&format!("warning: line 2: {warning}\n")),
            "{text}"
        );
        let json: serde_json::Value = serde_json::from_str(&result.output(true, false)).unwrap();
        assert_eq!(json["commands"][1]["warnings"][0], warning);
        assert_eq!(session.log[1].warnings, [format!("line 2: {warning}")]);
    }

    #[test]
    fn a_check_keeps_and_logs_nothing() {
        let mut session = survey();
        let result = session.check("COMPUTE y = 1.", None).unwrap();
        assert_eq!(result.changes.variables_added, ["y"]);
        assert!(!result.saved);
        assert!(session.dataset().unwrap().variable("y").is_err());
        assert_eq!(session.log.len(), 1);
        assert!(
            result
                .output(false, true)
                .ends_with("checked 1 command(s)\n")
        );
    }

    #[test]
    fn a_line_range_runs_only_the_commands_inside_it_and_logs_those_lines() {
        let mut session = survey();
        let source = "COMPUTE a = 1.\nCOMPUTE b = 2.\nCOMPUTE c = 3.";
        session.run(source, Some((2, 3))).unwrap();
        let names: Vec<_> = session.dataset().unwrap().variable_names().collect();
        assert!(!names.contains(&"a") && names.contains(&"b") && names.contains(&"c"));
        assert_eq!(session.log[1].syntax, "COMPUTE b = 2.\nCOMPUTE c = 3.");

        let errors = session
            .run("COMPUTE a\n  = 1.\nCOMPUTE b = 2.", Some((2, 3)))
            .unwrap_err();
        assert!(errors[0].message.contains("cuts through command COMPUTE"));
        assert_eq!(errors[0].line, Some(1));
    }

    #[test]
    fn a_failing_run_changes_nothing_and_reports_line_and_column() {
        let mut session = survey();
        let errors = session
            .run("COMPUTE ok = 1.\nCOMPUTE bad = .", None)
            .unwrap_err();
        assert_eq!((errors[0].line, errors[0].column), (Some(2), Some(15)));
        assert!(session.dataset().unwrap().variable("ok").is_err());

        let errors = session
            .run("COMPUTE ok = 1.\nCOMPUTE bad = nowhere + 1.", None)
            .unwrap_err();
        assert_eq!(errors[0].line, Some(2));
        assert_eq!(
            errors[0].text(),
            "line 2: COMPUTE: unknown variable nowhere"
        );
        assert!(session.dataset().unwrap().variable("ok").is_err());
        assert!(session.log[2].result.is_err());
    }

    #[test]
    fn an_empty_selection_is_an_error_not_a_silent_success() {
        let mut session = Session::default();
        let errors = session.run("\n\n* a comment.\n", None).unwrap_err();
        assert_eq!(errors[0].message, "no command to run");
    }

    #[test]
    fn the_summary_names_removed_variables_and_case_counts() {
        let mut session = survey();
        session.run("DELETE VARIABLES q5_1 TO q5_5.", None).unwrap();
        assert_eq!(
            session.log[1].result.as_ref().unwrap(),
            "1 command; removed: q5_1, q5_2, q5_3, q5_4, q5_5"
        );
        session.run("SELECT IF age > 60.", None).unwrap();
        let summary = session.log[2].result.as_ref().unwrap();
        assert!(summary.contains(" and 6 more; cases: 200 to "), "{summary}");
    }

    #[test]
    fn undo_goes_back_one_change_at_a_time() {
        let mut session = survey();
        session.run("COMPUTE x = 1.", None).unwrap();
        session.run("FREQUENCIES gender.", None).unwrap();
        session.run("COMPUTE y = 2.", None).unwrap();
        // a run that changes nothing leaves the change before it to undo
        assert_eq!(session.undoable(), Some("COMPUTE y = 2."));
        assert!(session.undo());
        assert!(session.dataset().unwrap().variable("y").is_err());
        assert!(session.dataset().unwrap().variable("x").is_ok());
        assert_eq!(session.undoable(), Some("COMPUTE x = 1."));
        assert!(session.undo());
        assert!(session.dataset().unwrap().variable("x").is_err());
        assert!(session.log[1].undone && session.log[3].undone && !session.log[2].undone);
        assert_eq!(session.dataset().unwrap().variable_count(), 19);
        // the run that loaded the file is a change too; after it there is nothing left
        assert!(session.undo());
        assert!(session.dataset().is_none());
        assert!(!session.undo());
    }

    #[test]
    fn redo_does_the_runs_again_in_order_and_marks_the_log_both_ways() {
        let mut session = survey();
        session.run("COMPUTE x = 1.", None).unwrap();
        session.run("COMPUTE y = 2.", None).unwrap();
        assert_eq!(session.redoable(), None);
        assert!(!session.redo());
        assert!(session.undo() && session.undo());
        assert_eq!(session.redoable(), Some("COMPUTE x = 1."));
        assert!(session.redo());
        assert!(session.dataset().unwrap().variable("x").is_ok());
        assert!(session.dataset().unwrap().variable("y").is_err());
        assert!(!session.log[1].undone && session.log[2].undone);
        assert!(session.redo());
        assert!(session.dataset().unwrap().variable("y").is_ok());
        assert!(!session.log[2].undone && !session.redo());
        // and back again
        assert!(session.undo());
        assert!(session.log[2].undone);
        assert_eq!(session.undoable(), Some("COMPUTE x = 1."));
    }

    #[test]
    fn a_new_change_empties_redo_but_a_check_or_a_failed_run_does_not() {
        let mut session = survey();
        session.run("COMPUTE x = 1.", None).unwrap();
        session.run("COMPUTE y = 2.", None).unwrap();
        assert!(session.undo());
        session.check("COMPUTE z = 3.", None).unwrap();
        assert!(session.run("COMPUTE w = nonsense(.", None).is_err());
        session.run("FREQUENCIES gender.", None).unwrap();
        assert_eq!(session.redoable(), Some("COMPUTE y = 2."));
        session.run("COMPUTE z = 3.", None).unwrap();
        assert_eq!(session.redoable(), None);
        assert!(!session.redo());
        assert!(session.dataset().unwrap().variable("y").is_err());
        // the run that was undone stays marked, so a script made from the log leaves it out
        assert!(session.log[2].undone);
    }

    #[test]
    fn the_oldest_steps_drop_out_past_the_limit() {
        let mut session = survey();
        for n in 0..UNDO_STEPS + 3 {
            session.run(&format!("COMPUTE v{n} = {n}."), None).unwrap();
        }
        assert_eq!(session.undo.len(), UNDO_STEPS);
        for _ in 0..UNDO_STEPS {
            assert!(session.undo());
        }
        assert!(!session.undo());
        // the three oldest changes could not be taken back
        let data = session.dataset().unwrap();
        assert!(data.variable("v0").is_ok() && data.variable("v2").is_ok());
        assert!(data.variable("v3").is_err());
        assert_eq!(session.redo.len(), UNDO_STEPS);
    }

    #[test]
    fn saved_states_count_the_columns_they_share_once_and_the_newest_stays() {
        let mut session = survey();
        // a new column shares every column of the state before it
        session.run("COMPUTE x = 1.", None).unwrap();
        session.run("COMPUTE y = 2.", None).unwrap();
        assert_eq!(session.history_bytes(), 0);
        // a changed column is held by the state before it
        session.run("COMPUTE x = x + 1.", None).unwrap();
        let one = session.history_bytes();
        assert!(one > 0);
        session.run("COMPUTE y = y + 1.", None).unwrap();
        let two = session.history_bytes();
        assert!(two > one && two < 3 * one, "{one} {two}");
        // a limit under what is held drops the oldest, but never the newest
        session.trim_to(UNDO_STEPS, one);
        assert_eq!(session.undo.len(), 1);
        assert_eq!(session.undoable(), Some("COMPUTE y = y + 1."));
        session.trim_to(UNDO_STEPS, 0);
        assert_eq!(session.undo.len(), 1);
    }

    #[test]
    fn the_data_file_goes_back_and_forward_with_the_data() {
        let mut session = survey();
        session.run("COMPUTE x = 1.", None).unwrap();
        session.keep_file(Some(PathBuf::from("a.sav")));
        session.run("COMPUTE y = 2.", None).unwrap();
        session.keep_file(Some(PathBuf::from("b.sav")));
        let back = session.undo_with_file(Some(PathBuf::from("c.sav")));
        assert_eq!(back, Some(Some(PathBuf::from("b.sav"))));
        let back = session.undo_with_file(Some(PathBuf::from("b.sav")));
        assert_eq!(back, Some(Some(PathBuf::from("a.sav"))));
        let forward = session.redo_with_file(Some(PathBuf::from("a.sav")));
        assert_eq!(forward, Some(Some(PathBuf::from("b.sav"))));
        let forward = session.redo_with_file(Some(PathBuf::from("b.sav")));
        assert_eq!(forward, Some(Some(PathBuf::from("c.sav"))));
    }

    #[test]
    fn a_job_runs_on_another_thread_and_is_applied_after() {
        let mut session = survey();
        let job = session.job("COMPUTE z = 2.", None, false);
        assert_eq!(job.label(), "COMPUTE");
        let done = std::thread::spawn(move || job.execute()).join().unwrap();
        assert!(session.dataset().unwrap().variable("z").is_err());
        session.apply(done).unwrap();
        assert!(session.dataset().unwrap().variable("z").is_ok());
    }

    #[test]
    fn macros_last_from_run_to_run_but_not_from_a_failed_run_or_a_check() {
        let mut session = survey();
        let result = session
            .run("DEFINE !ten () 10 !ENDDEFINE.\nSET MEXPAND=ON.", None)
            .unwrap();
        // a run that only defines a macro changes the session
        assert!(result.saved);
        session.run("COMPUTE t = !ten.", None).unwrap();
        session
            .run("DEFINE !lost () 1 !ENDDEFINE.\nCOMPUTE x = nowhere.", None)
            .unwrap_err();
        session
            .check("DEFINE !checked () 1 !ENDDEFINE.", None)
            .unwrap();
        assert_eq!(session.macros().names(), ["!TEN"]);
        let errors = session.run("COMPUTE l = !lost.", None).unwrap_err();
        assert!(errors[0].message.contains('!'), "{errors:?}");
        // SET MEXPAND=OFF lasts too
        session.run("SET MEXPAND=OFF.", None).unwrap();
        assert!(session.run("COMPUTE u = !ten.", None).is_err());
    }

    #[test]
    fn settings_preserve_levels_and_cd_round_trip_through_their_syntax() {
        let mut session = survey();
        let result = session
            .run(
                "SET FORMAT=F10.3 CCA='-,EUR ,,' LOCALE='et_EE' DECIMAL=DOT.\nPRESERVE.\n\
                 SET DECIMAL=COMMA.",
                None,
            )
            .unwrap();
        // a run that only changes settings changes the session
        assert!(result.saved);
        let text = session.settings_syntax();
        assert_eq!(
            text,
            // LOCALE first: it sets DECIMAL, which the DECIMAL after it overrides
            "SET LOCALE='et_EE' CCA='-,EUR ,,' DECIMAL='DOT' FORMAT='F10.3'.\nPRESERVE.\n\
             SET DECIMAL='COMMA'.\n"
        );
        let mut next = Session::default();
        next.restore_settings(&text).unwrap();
        assert_eq!(next.settings_syntax(), text);
        // the PRESERVE level came back too: RESTORE returns to the outer settings
        next.run("RESTORE.", None).unwrap();
        assert!(next.settings_syntax().contains("DECIMAL='DOT'"));
        assert!(!next.settings_syntax().contains("COMMA"));
        assert!(next.describe(false).unwrap().contains("FORMAT=F10.3"));

        let cd = "PRESERVE.\nCD 'it''s here'.";
        let mut folder = Session::default();
        folder.restore_settings(cd).unwrap();
        assert_eq!(folder.settings_syntax(), "PRESERVE.\nCD 'it''s here'.\n");
        let wrong = folder.restore_settings("COMPUTE x = 1.").unwrap_err();
        assert!(
            wrong[0]
                .message
                .contains("only FILE HANDLE, SET, PRESERVE and CD"),
            "{wrong:?}"
        );
    }

    #[test]
    fn settings_last_from_run_to_run_but_not_from_a_failed_run_or_a_check() {
        let mut session = survey();
        session.run("SET FORMAT=F6.1.", None).unwrap();
        session
            .run("SET FORMAT=F4.0.\nCOMPUTE x = nowhere.", None)
            .unwrap_err();
        session.check("SET FORMAT=F3.0.", None).unwrap();
        assert_eq!(session.settings_syntax(), "SET FORMAT='F6.1'.\n");
        session.run("COMPUTE y = 1.", None).unwrap();
        let y = session.dataset().unwrap().variable("y").unwrap();
        assert_eq!(y.format(), "F6.1");
    }

    #[test]
    fn describe_shows_the_session_state_beside_the_dataset() {
        let mut session = Session::default();
        assert!(session.describe(true).is_none());
        session
            .run("SET MPRINT=YES.\nDEFINE !m () 1 !ENDDEFINE.", None)
            .unwrap();
        let json: serde_json::Value =
            serde_json::from_str(&session.describe(true).unwrap()).unwrap();
        assert_eq!(json["session"]["settings"]["MPRINT"], "YES");
        assert_eq!(json["session"]["macros"][0], "!M");
        assert!(json.get("variables").is_none());
        let mut session = survey();
        session.run("DATASET NAME main.", None).unwrap();
        let json: serde_json::Value =
            serde_json::from_str(&session.describe(true).unwrap()).unwrap();
        assert_eq!(json["case_count"], 200);
        assert_eq!(json["session"]["active_dataset"], "main");
        let text = session.describe(false).unwrap();
        assert!(
            text.ends_with("active dataset: main\ndatasets: main (200 cases, 19 variables)\n"),
            "{text}"
        );
    }

    #[test]
    fn a_run_ends_temporary_n_of_cases_and_an_unfinished_data_list() {
        let mut session = survey();
        session
            .run("TEMPORARY.\nSELECT IF age > 60.", None)
            .unwrap();
        assert_eq!(session.dataset().unwrap().case_count(), 200);
        session.run("N OF CASES 10.", None).unwrap();
        assert_eq!(session.dataset().unwrap().case_count(), 10);
        let errors = session.run("DATA LIST LIST /x.", None).unwrap_err();
        assert!(errors[0].message.contains("BEGIN DATA"), "{errors:?}");
    }

    #[test]
    fn random_numbers_go_on_from_the_last_run() {
        let mut session = survey();
        let result = session
            .run("TEMPORARY.\nSAMPLE .5.\nFREQUENCIES gender.", None)
            .unwrap();
        // the draws changed the session though the dataset did not
        assert!(result.saved);
        let state = session.random_state();
        assert_ne!(state, survey().random_state());
        let mut next = survey();
        next.set_random_state(state);
        session.run("SAMPLE .5.", None).unwrap();
        next.run("SAMPLE .5.", None).unwrap();
        assert!(session.dataset() == next.dataset());
    }

    fn queued(source: &str, tag: u32) -> Queued<u32> {
        Queued {
            source: source.into(),
            lines: None,
            check: false,
            base_dir: None,
            work_dir: None,
            tag,
        }
    }

    #[test]
    fn the_queue_runs_in_the_order_runs_came_each_on_the_state_before_it() {
        let mut session = survey();
        let woken = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = Arc::clone(&woken);
        let mut queue = RunQueue::new(move || {
            count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        });
        assert!(queue.is_idle() && queue.wait(&mut session).is_none());
        queue.push(&mut session, queued("COMPUTE a = 1.", 1));
        queue.push(&mut session, queued("COMPUTE b = a + 1.", 2));
        queue.push(&mut session, queued("COMPUTE c = b + 1.", 3));
        // the first runs, the others wait instead of failing
        assert_eq!(queue.running(), Some((&1, "COMPUTE")));
        assert_eq!(queue.waiting(), 2);
        let mut tags = Vec::new();
        while let Some((tag, result)) = queue.wait(&mut session) {
            assert!(result.unwrap().saved);
            tags.push(tag);
        }
        assert_eq!(tags, [1, 2, 3]);
        assert!(session.dataset().unwrap().variable("c").is_ok());
        // the worker wakes the window just after it sends the result, so the last wake may
        // come a moment after `wait` returned
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while woken.load(std::sync::atomic::Ordering::SeqCst) < 3
            && std::time::Instant::now() < deadline
        {
            std::thread::yield_now();
        }
        assert_eq!(woken.load(std::sync::atomic::Ordering::SeqCst), 3);
        let syntax: Vec<_> = session.log.iter().map(|e| e.syntax.as_str()).collect();
        assert_eq!(
            syntax[1..],
            ["COMPUTE a = 1.", "COMPUTE b = a + 1.", "COMPUTE c = b + 1."]
        );
    }

    #[test]
    fn a_failed_run_in_the_queue_does_not_stop_the_next() {
        let mut session = survey();
        let mut queue = RunQueue::new(|| {});
        queue.push(&mut session, queued("COMPUTE a = 1.", 1));
        queue.push(&mut session, queued("COMPUTE bad = nowhere.", 2));
        queue.push(&mut session, queued("COMPUTE c = a + 1.", 3));
        let mut results = Vec::new();
        while let Some((tag, result)) = queue.wait(&mut session) {
            results.push((tag, result.is_ok()));
        }
        assert_eq!(results, [(1, true), (2, false), (3, true)]);
        let data = session.dataset().unwrap();
        assert!(data.variable("bad").is_err() && data.variable("c").is_ok());
        assert!(session.log[2].result.is_err() && session.log[3].result.is_ok());
        // poll returns nothing once the queue is empty
        assert!(queue.poll(&mut session).is_none());
    }

    #[test]
    fn a_file_opened_from_the_window_gets_the_next_dataset_name_and_keeps_the_one_before() {
        let get = format!("GET FILE='{}'.", fixture("survey_basic.sav"));
        let mut session = Session::default();
        let first = session.open_syntax(&get);
        assert_eq!(first, format!("{get}\nDATASET NAME DataSet1."));
        session.run(&first, None).unwrap();
        session.run("COMPUTE x = 1.", None).unwrap();
        let second = session.open_syntax(&get);
        assert!(second.ends_with("DATASET NAME DataSet2."), "{second}");
        session.run(&second, None).unwrap();
        let (others, active) = session.named_datasets();
        assert_eq!(active, Some("DataSet2"));
        assert_eq!(others[0].0, "DataSet1");
        // DataSet1 kept its state from before
        assert!(others[0].1.as_ref().unwrap().variable("x").is_ok());
        // a closed name is not given again, and a typed DataSetn counts
        session.run("DATASET CLOSE DataSet1.", None).unwrap();
        assert!(session.open_syntax(&get).ends_with("DataSet3."));
        session.run("DATASET COPY dataset7.", None).unwrap();
        assert!(session.open_syntax(&get).ends_with("DataSet8."));
        // a failed run gives no name away
        let missing = session.open_syntax("GET FILE='no such file.sav'.");
        session.run(&missing, None).unwrap_err();
        assert!(session.open_syntax(&get).ends_with("DataSet8."));
    }

    #[test]
    fn an_unnamed_active_dataset_is_gone_when_another_file_is_opened() {
        let get = format!("GET FILE='{}'.", fixture("survey_basic.sav"));
        let mut session = survey();
        let open = session.open_syntax(&get);
        session.run(&open, None).unwrap();
        let (others, active) = session.named_datasets();
        assert_eq!((others.len(), active), (0, Some("DataSet1")));
    }

    #[test]
    fn dataset_close_keeps_the_active_data_without_a_name() {
        let mut session = survey();
        session
            .run("DATASET NAME first.\nDATASET COPY second.", None)
            .unwrap();
        session.run("DATASET CLOSE first.", None).unwrap();
        // the active dataset stays active, unnamed; a closed other one is gone
        assert_eq!(session.dataset().unwrap().case_count(), 200);
        let display = session.run("DATASET DISPLAY.", None).unwrap();
        let rows = &display.commands[0].tables[0].rows;
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0][0], Cell::Text("(unnamed)".into()));
        session.run("DATASET CLOSE second.", None).unwrap();
        assert!(session.named_datasets().0.is_empty());
        let error = session.run("DATASET CLOSE second.", None).unwrap_err();
        assert!(error[0].message.contains("no dataset named second"));
        // DATASET CLOSE * of a named active dataset only takes the name
        session
            .run("DATASET NAME again.\nDATASET CLOSE *.", None)
            .unwrap();
        assert_eq!(session.named_datasets().1, None);
        assert!(session.dataset().is_some());
    }

    #[test]
    fn each_command_names_the_output_document_its_tables_went_to() {
        let mut session = survey();
        assert_eq!(session.designated_output(), None);
        let result = session
            .run(
                "FREQUENCIES gender.\nOUTPUT NEW NAME=second.\nCOMPUTE x = 1.\nFREQUENCIES gender.",
                None,
            )
            .unwrap();
        let documents: Vec<_> = result
            .commands
            .iter()
            .map(|c| c.document.as_deref())
            .collect();
        assert_eq!(documents, [Some("Document1"), None, None, Some("second")]);
        assert_eq!(session.designated_output(), Some("second"));
        let json: serde_json::Value = serde_json::from_str(&result.output(true, false)).unwrap();
        assert_eq!(json["commands"][3]["document"], "second");
        assert!(json["commands"][1].get("document").is_none());
        session.run("OUTPUT ACTIVATE Document1.", None).unwrap();
        assert_eq!(session.designated_output(), Some("Document1"));
        let listed = session.output_documents();
        let names: Vec<_> = listed.iter().map(|d| (d.name.as_str(), d.tables)).collect();
        assert_eq!(names, [("Document1", 1), ("second", 1)]);
        session.run("OUTPUT CLOSE Document1.", None).unwrap();
        assert_eq!(session.designated_output(), None);
    }

    #[test]
    fn describe_lists_the_datasets_and_output_documents() {
        let get = format!("GET FILE='{}'.", fixture("survey_basic.sav"));
        let mut session = Session::default();
        session.run(&session.open_syntax(&get), None).unwrap();
        let second = session.open_syntax(&get);
        session.run(&second, None).unwrap();
        session
            .run(
                "DATASET DECLARE later.\nFREQUENCIES gender.\nOUTPUT NEW NAME=men.",
                None,
            )
            .unwrap();
        let json: serde_json::Value =
            serde_json::from_str(&session.describe(true).unwrap()).unwrap();
        let state = &json["session"];
        assert_eq!(state["active_dataset"], "DataSet2");
        assert_eq!(
            state["datasets"],
            serde_json::json!([
                {"name": "DataSet2", "cases": 200, "variables": 19},
                {"name": "DataSet1", "cases": 200, "variables": 19},
                {"name": "later"}
            ])
        );
        assert_eq!(
            state["output_documents"],
            serde_json::json!([
                {"name": "Document1", "tables": 1, "unsaved": true},
                {"name": "men", "tables": 0}
            ])
        );
        assert_eq!(state["designated_output"], "men");
        let text = session.describe(false).unwrap();
        assert!(
            text.contains(
                "datasets: DataSet2 (200 cases, 19 variables), DataSet1 (200 cases, 19 \
                 variables), later (declared)\n"
            ),
            "{text}"
        );
        assert!(
            text.ends_with(
                "output documents: Document1 (1 tables), men (0 tables)\ndesignated output: men\n"
            ),
            "{text}"
        );
    }

    #[test]
    fn a_line_range_keeps_only_the_macros_its_lines_define() {
        let mut session = survey();
        let source = "DEFINE !a () 1 !ENDDEFINE.\nDEFINE !b () 2 !ENDDEFINE.\nCOMPUTE b = !b + !a.";
        // the macro on line 1 serves the call on line 3, as before, but is not kept
        session.run(source, Some((2, 3))).unwrap();
        assert_eq!(session.macros().names(), ["!B"]);
        let result = session.run(
            "DISPLAY MACROS.\nDEFINE !c () 3 !ENDDEFINE.\nDISPLAY MACROS.",
            None,
        );
        let commands = result.unwrap().commands;
        let names = |c: &CommandResult| c.tables[0].rows.len();
        assert_eq!((names(&commands[0]), names(&commands[2])), (1, 2));
    }
}

#[cfg(test)]
mod source_lines_tests {
    use super::{SourceLines, source_lines};

    #[test]
    fn lines_taken_from_the_index_are_those_taken_from_the_text() {
        for text in [
            "",
            "\n",
            "a",
            "a\n",
            "a\nb",
            "a\r\nb\r\n",
            "a\r\nb\r",
            "\n\nx\n\n",
            "one\ntwo\r\n\r\nfour",
        ] {
            let index = SourceLines::new(text);
            for first in 0..6 {
                for last in 0..7 {
                    assert_eq!(
                        index.get(first, last),
                        source_lines(text, first, last),
                        "{text:?} {first}..{last}"
                    );
                }
            }
        }
        // the lines of a text, by their numbers
        assert_eq!(source_lines("a\r\nb\r\nc", 2, 3), "b\nc");
        assert_eq!(source_lines("a\nb\n", 2, 9), "b");
    }
}
