//! The window as a live session: `statscraft run --session gui` sends syntax to a running
//! statscraft-gui, which runs it like its own Run button and replies with what the command line
//! prints. One JSON line each way over TCP on 127.0.0.1: the standard library has it on every
//! platform, where Unix sockets and named pipes would need a separate path for Windows.
//!
//! Discovery and security: the window listens on a random local port and writes the address and
//! a random token to `endpoint_file()`, readable only by the user. A request without the token
//! is refused, and the client sends the token only to a loopback address.
//!
//! Besides runs, a client can list, read, edit, open, save and run the window's syntax windows.
//! Every run sent to the window leaves its syntax in the syntax window Agent, so the person can
//! read, change and run again what was done. A window older than the client refuses a request
//! it does not know, and `send` turns that refusal into the advice to update.

use crate::session::{Failure, RunResult, Session};
use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The session name that means the running window.
pub const SESSION: &str = "gui";

/// Syntax larger than this is refused, so a stray client cannot fill the memory.
const MAX_REQUEST: u64 = 64 << 20;

/// The syntax window that keeps the syntax of the runs sent to the window.
pub const AGENT: &str = "Agent";

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    #[default]
    Run,
    Check,
    Describe,
    /// Lists the syntax windows.
    Windows,
    /// The text of `window` with line numbers.
    Read,
    /// Changes the text of `window` as `edit` says; runs nothing.
    Edit,
    /// Opens a syntax window named `name` (or the next free name) holding `source`.
    New,
    /// Opens the syntax file `path` in a syntax window.
    Open,
    /// Writes `window` to its file, or to `path`.
    Save,
    /// Closes `window`; one with unsaved changes only with `discard`.
    Close,
    /// Runs the text of `window`, or its `lines`, as the window's own Run does.
    RunWindow,
    /// Opens `files` as the window opens the files it starts with: a second start of the
    /// program hands its files to the running window this way.
    OpenFiles,
    /// Writes the output of the designated output window to `path` in `format`, as File >
    /// Export does.
    Export,
    /// The tables and charts of an output window, as the person sees them there: `document`,
    /// else the designated one. Changes nothing.
    ReadOutput,
    /// Takes back the last run that changed the data, as Edit > Undo does.
    Undo,
    /// Does again the run that the last Undo took back, as Edit > Redo does.
    Redo,
}

/// The reply to ReadOutput: an output document's commands in order, each with its tables and
/// charts in the JSON form of a run's result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputContents {
    pub document: String,
    /// The kinds of element the output window shows; the others are hidden all together.
    pub shows: OutputShows,
    pub commands: Vec<OutputCommand>,
}

/// The output visibility settings of the window.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OutputShows {
    pub headings: bool,
    pub titles: bool,
    pub tables: bool,
    pub notes: bool,
    pub charts: bool,
}

/// One command in an output document: its heading and what it made.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputCommand {
    pub id: u64,
    pub heading: String,
    /// The heading is hidden in the output.
    pub hidden: bool,
    pub items: Vec<OutputItem>,
}

/// A table or a chart in an output document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputItem {
    pub id: u64,
    /// Hidden in the output.
    pub hidden: bool,
    /// Selected in the output window.
    pub selected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<crate::Table>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chart: Option<crate::Chart>,
}

impl OutputContents {
    /// The window's reply to a ReadOutput.
    pub fn reply(&self) -> Response {
        Ok(serde_json::to_string(self).expect("plain data"))
    }

    /// A one-line summary, then every heading and table as a run's text output prints them,
    /// each hidden or selected one marked so.
    pub fn text(&self) -> String {
        use std::fmt::Write;
        let items = self.commands.iter().flat_map(|c| &c.items);
        let count = |f: fn(&OutputItem) -> bool| items.clone().filter(|i| f(i)).count();
        let s = self.shows;
        let kinds = [
            (s.headings, "headings"),
            (s.titles, "titles"),
            (s.tables, "tables"),
            (s.notes, "notes"),
            (s.charts, "charts"),
        ];
        let shown: Vec<&str> = kinds.iter().filter(|k| k.0).map(|k| k.1).collect();
        let mut out = format!(
            "output document {}: {} commands, {} tables, {} charts, {} hidden, {} selected; \
             the window shows {}\n\n",
            self.document,
            self.commands.len(),
            count(|i| i.chart.is_none()),
            count(|i| i.chart.is_some()),
            count(|i| i.hidden),
            count(|i| i.selected),
            if shown.is_empty() {
                "nothing".to_string()
            } else {
                shown.join(", ")
            },
        );
        let marks = |hidden: bool, selected: bool| match (hidden, selected) {
            (false, false) => "",
            (true, false) => " (hidden)",
            (false, true) => " (selected)",
            (true, true) => " (hidden, selected)",
        };
        for command in &self.commands {
            let _ = writeln!(
                out,
                "## {}{}\n",
                command.heading,
                marks(command.hidden, false)
            );
            for item in &command.items {
                let mut table = String::new();
                match (&item.chart, &item.table) {
                    (Some(chart), _) => crate::session::markdown(&mut table, &chart.data_table()),
                    (None, Some(t)) => crate::session::markdown(&mut table, t),
                    (None, None) => continue,
                }
                // the marks go on the title line
                let mark = format!("{}\n", marks(item.hidden, item.selected));
                out.push_str(&table.replacen('\n', &mark, 1));
            }
        }
        out
    }
}

/// The file formats of File > Export.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Xlsx,
    Html,
    Pdf,
}

impl ExportFormat {
    /// The format `name` gives (xlsx, html or pdf), else the one the extension of `path` says.
    pub fn choose(name: Option<&str>, path: &Path) -> Result<Self, Vec<Failure>> {
        let given = name.is_some();
        let name = name.map(str::to_string).or_else(|| {
            let extension = path.extension()?.to_str()?;
            Some(extension.to_string())
        });
        let name = name.map(|n| n.to_ascii_lowercase());
        match name.as_deref() {
            Some("xlsx") => Ok(Self::Xlsx),
            Some("html" | "htm") => Ok(Self::Html),
            Some("pdf") => Ok(Self::Pdf),
            Some(other) if given => Err(usage_failure(format!(
                "unknown format {other}: give xlsx, html or pdf"
            ))),
            _ => Err(usage_failure(format!(
                "{} does not end in .xlsx, .html or .pdf: give the format",
                path.display()
            ))),
        }
    }
}

/// A change to the text of a syntax window. Lines count from 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Edit {
    /// Puts `text` in place of the lines from FIRST to LAST; an empty text deletes them.
    Replace { lines: (u32, u32), text: String },
    /// Puts `text` before line `before`; one past the last line adds it at the end.
    Insert { before: u32, text: String },
    /// Adds `text` after the last line.
    Append { text: String },
    /// Puts `text` in place of everything.
    ReplaceAll { text: String },
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Request {
    /// Filled in by `send` from the endpoint file.
    #[serde(default)]
    pub token: String,
    pub action: Action,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub lines: Option<(u32, u32)>,
    /// Reply with JSON instead of text, like `--json`.
    #[serde(default)]
    pub json: bool,
    /// The caller's working folder, so relative paths in the syntax mean what they mean in a
    /// file session.
    #[serde(default)]
    pub cwd: Option<PathBuf>,
    /// The folder of the syntax file the caller runs: INSERT and INCLUDE in it start there, as
    /// in a file session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub syntax_dir: Option<PathBuf>,
    /// The syntax window a request names: its id or its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit: Option<Edit>,
    /// The file to open, or to save to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
    /// The name of a new syntax window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Save may replace a file that is not the window's own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub overwrite: bool,
    /// Close may lose the unsaved changes of the window.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub discard: bool,
    /// The files of an OpenFiles request, as absolute paths.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<PathBuf>,
    /// The format of an Export.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<ExportFormat>,
    /// Export to Excel with all tables on one sheet, one below the other.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one_sheet: bool,
    /// Export only the tables selected in the output window.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub selected: bool,
    /// Export hidden items too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// The output document of a ReadOutput.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
}

impl Request {
    /// The caller's folder of a run or check, where its relative file names start while no CD
    /// is in force. A request without one is refused, so that an older or broken client cannot
    /// work in another caller's folder, and so is a relative one.
    pub fn folder(&self) -> Result<&Path, Vec<Failure>> {
        let dir = self.cwd.as_deref().ok_or_else(|| {
            let message = "the request names no caller's folder: update Statscraft";
            vec![Failure::plain("usage", message)]
        })?;
        crate::session::absolute(dir)?;
        Ok(dir)
    }

    /// The caller's folder when the request gives one (a syntax window's run may not); a
    /// relative one is refused.
    pub fn folder_if_given(&self) -> Result<Option<&Path>, Vec<Failure>> {
        self.cwd.as_ref().map(|_| self.folder()).transpose()
    }

    /// The folder of the syntax file the caller runs, if any; a relative one is refused.
    pub fn syntax_folder(&self) -> Result<Option<&Path>, Vec<Failure>> {
        let dir = self.syntax_dir.as_deref();
        dir.map(|d| crate::session::absolute(d).map(|()| d))
            .transpose()
    }

    /// Hands a run's folder to the session for this run and later ones, or checks in it alone;
    /// INSERT and INCLUDE start from the syntax file's folder when the caller runs one. A run
    /// that stopped after some commands is a result with `ok` false that holds their output.
    pub fn run_or_check(&self, session: &mut Session) -> Result<RunResult, Vec<Failure>> {
        let dir = self.folder()?;
        session.set_base_dir(self.syntax_folder()?.map(Path::to_path_buf));
        let ran = if self.action == Action::Check {
            session.check_in(dir, &self.source, self.lines)
        } else {
            session.set_work_dir(dir.to_path_buf())?;
            session.run(&self.source, self.lines)
        };
        ran.or_else(|errors| session.stopped_result(errors))
    }

    /// The file of an Export: `path` as given when absolute, else in the caller's folder.
    pub fn export_path(&self) -> Result<PathBuf, Vec<Failure>> {
        let Some(path) = self.path.as_deref() else {
            return Err(window_failure("give the path of the file to export to"));
        };
        match self.folder_if_given()? {
            _ if path.is_absolute() => Ok(path.to_path_buf()),
            Some(dir) => Ok(dir.join(path)),
            None => Err(window_failure(format!(
                "{} is not an absolute path, and the request names no folder for it",
                path.display()
            ))),
        }
    }

    /// The files of an OpenFiles request. Each must be an absolute path to an existing file,
    /// else the whole request is refused and the caller opens its files itself.
    pub fn files_to_open(&self) -> Result<&[PathBuf], Vec<Failure>> {
        if self.files.is_empty() {
            return Err(window_failure("give the files to open"));
        }
        match self.files.iter().find(|f| !f.is_absolute() || !f.is_file()) {
            Some(bad) => Err(window_failure(format!(
                "{} is not an existing file given by its absolute path",
                bad.display()
            ))),
            None => Ok(&self.files),
        }
    }
}

/// What the command line prints on standard output, or the errors it reports.
pub type Response = Result<String, Vec<Failure>>;

#[derive(Serialize, Deserialize)]
struct Endpoint {
    address: SocketAddr,
    token: String,
}

/// Where the window writes its endpoint: the user's runtime folder on Linux, the local
/// application data folder on Windows, else ~/.config.
pub fn endpoint_file() -> PathBuf {
    let base = ["XDG_RUNTIME_DIR", "LOCALAPPDATA"]
        .iter()
        .find_map(|name| std::env::var_os(name).filter(|v| !v.is_empty()))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("statscraft").join("gui.json")
}

/// The reply to a run or a check: exactly what `statscraft run --session gui` prints. A run
/// that stopped after some commands is a failure, so that every command line fails on it; its
/// result goes with the first error as `stopped_run`, for one that shows it (`stopped_reply`).
pub fn reply(result: &mut Result<RunResult, Vec<Failure>>, request: &Request) -> Response {
    match result {
        Ok(result) if !result.ok => {
            result.session = Some(SESSION.into());
            let mut errors = result.errors.clone();
            let json = result.output(true, request.action == Action::Check);
            if let Some(first) = errors.first_mut() {
                first.stopped_run = Some(json);
            }
            Err(errors)
        }
        Ok(result) => {
            result.session = Some(SESSION.into());
            Ok(result.output(request.json, request.action == Action::Check))
        }
        Err(errors) => Err(errors.clone()),
    }
}

/// The JSON result of a run that stopped after some commands, from the window's failure
/// reply (see `reply`); the errors as they are for any other failure.
pub fn stopped_reply(errors: Vec<Failure>) -> Result<String, Vec<Failure>> {
    match errors.first().and_then(|e| e.stopped_run.clone()) {
        Some(json) => Ok(json),
        None => Err(errors),
    }
}

/// The reply to `describe --session gui`.
pub fn describe(session: &Session, json: bool) -> Response {
    session.describe(json).ok_or_else(|| {
        let message = format!("session {SESSION} has no dataset yet");
        vec![Failure::plain("session", message)]
    })
}

/// The reply to an Undo: the syntax of the run taken back, or that there was none.
pub fn undone(syntax: Option<String>) -> Response {
    match syntax {
        Some(syntax) => json_reply(serde_json::json!({ "undone": syntax })),
        None => Err(window_failure(
            "there is nothing to undo: no change to the data is left to take back",
        )),
    }
}

/// The reply to a Redo: the syntax of the run done again, or that there was none.
pub fn redone(syntax: Option<String>) -> Response {
    match syntax {
        Some(syntax) => json_reply(serde_json::json!({ "redone": syntax })),
        None => Err(window_failure(
            "there is nothing to redo: no undo is left to do again, or a change came after it",
        )),
    }
}

/// Answers a request on the calling thread. The window runs on a worker thread instead, with
/// the same `Session` calls and `reply`.
pub fn answer(session: &mut Session, request: &Request) -> Response {
    match request.action {
        Action::Describe => describe(session, request.json),
        Action::Run | Action::Check => reply(&mut request.run_or_check(session), request),
        _ => Err(window_failure("this session has no syntax windows")),
    }
}

/// A syntax window as the requests about them see it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SyntaxInfo {
    pub id: u64,
    /// The file name, or Syntax1 and the like before the syntax has a file.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    /// The text differs from what its file holds, or new syntax is not empty.
    pub unsaved: bool,
    pub lines: usize,
    /// The window that keeps the syntax of the runs sent to the window.
    pub agent: bool,
    /// Syntax pasted from a dialog goes here.
    pub designated: bool,
    /// The window the person had the keyboard in last.
    pub focused: bool,
}

/// The syntax windows of a window. The real window implements it over its editors, `Desk` over
/// plain text; `answer_windows` and `keep_trail` work the same on both.
pub trait SyntaxWindows {
    /// Every syntax window, in the order of the Window menu.
    fn list(&self) -> Vec<SyntaxInfo>;
    fn text_mut(&mut self, id: u64) -> Option<&mut String>;
    /// A new syntax window: named `name`, else the next Syntax1, Syntax2, or after its file.
    /// With `designate` false, pasted syntax keeps going where it went before.
    fn create(
        &mut self,
        name: Option<String>,
        text: String,
        file: Option<PathBuf>,
        designate: bool,
    ) -> u64;
    /// The text of the window was written to `file`, which the window holds from now on.
    fn saved(&mut self, id: u64, file: PathBuf);
    /// The window that keeps the trail, once there is one.
    fn agent(&mut self) -> &mut Option<u64>;
    /// Takes the window away. False, and nothing changes, when it is the last window of the
    /// program, whose close would end it.
    fn remove(&mut self, id: u64) -> bool;
}

fn window_failure(message: impl Into<String>) -> Vec<Failure> {
    vec![Failure::plain("window", message)]
}

fn usage_failure(message: impl Into<String>) -> Vec<Failure> {
    vec![Failure::plain("usage", message)]
}

/// The lines of a text as the line numbers of a run count them: a final line break ends the
/// last line and does not start another.
fn split_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    text.strip_suffix('\n')
        .unwrap_or(text)
        .split('\n')
        .collect()
}

/// The number of lines of a text, as a run numbers them.
pub fn line_count(text: &str) -> usize {
    split_lines(text).len()
}

/// The text with its line number before each line.
pub fn numbered(text: &str) -> String {
    let lines = split_lines(text);
    let width = lines.len().to_string().len();
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| format!("{:>width$}  {}\n", i + 1, line.trim_end_matches('\r')))
        .collect()
}

/// Changes `text` as `edit` says. Returns the lines the new text now takes, if any.
pub fn apply_edit(text: &mut String, edit: &Edit) -> Result<Option<(u32, u32)>, Vec<Failure>> {
    let mut lines = split_lines(text);
    let count = lines.len();
    let (range, new) = match edit {
        Edit::ReplaceAll { text: new } => {
            *text = new.clone();
            let count = split_lines(text).len() as u32;
            return Ok((count > 0).then_some((1, count)));
        }
        Edit::Replace {
            lines: (first, last),
            text: new,
        } => {
            if *first < 1 || first > last || *last as usize > count {
                return Err(window_failure(format!(
                    "lines {first}-{last} are not in the text, which has {count} lines"
                )));
            }
            (*first as usize - 1..*last as usize, new)
        }
        Edit::Insert { before, text: new } => {
            if *before < 1 || *before as usize > count + 1 {
                return Err(window_failure(format!(
                    "cannot insert before line {before}: the text has {count} lines"
                )));
            }
            (*before as usize - 1..*before as usize - 1, new)
        }
        Edit::Append { text: new } => (count..count, new),
    };
    let start = range.start as u32;
    let added = split_lines(new);
    let taken = added.len() as u32;
    let ends_with_break = text.is_empty() || text.ends_with('\n');
    lines.splice(range, added);
    let mut joined = lines.join("\n");
    if ends_with_break && !joined.is_empty() {
        joined.push('\n');
    }
    *text = joined;
    Ok((taken > 0).then_some((start + 1, start + taken)))
}

/// The syntax window `key` names: its id, its name or its file.
pub fn find(windows: &impl SyntaxWindows, key: Option<&str>) -> Result<SyntaxInfo, Vec<Failure>> {
    let all = windows.list();
    let names = || {
        let names: Vec<String> = all.iter().map(|w| format!("{} {}", w.id, w.name)).collect();
        if names.is_empty() {
            "there is none".to_string()
        } else {
            format!("open: {}", names.join(", "))
        }
    };
    let Some(key) = key.map(str::trim).filter(|k| !k.is_empty()) else {
        return Err(window_failure(format!(
            "name the syntax window by its id or name; {}",
            names()
        )));
    };
    let found: Vec<&SyntaxInfo> = all
        .iter()
        .filter(|w| {
            w.id.to_string() == key
                || w.name.eq_ignore_ascii_case(key)
                || w.file.as_deref() == Some(Path::new(key))
        })
        .collect();
    match found[..] {
        [one] => Ok(one.clone()),
        [] => Err(window_failure(format!(
            "no syntax window {key}; {}",
            names()
        ))),
        _ => Err(window_failure(format!(
            "{} syntax windows are named {key}; give the id: {}",
            found.len(),
            found
                .iter()
                .map(|w| w.id.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

fn json_reply(value: serde_json::Value) -> Response {
    Ok(serde_json::to_string(&value).expect("plain data"))
}

/// The reply to an Export that wrote `path`.
pub fn exported(path: &Path) -> Response {
    json_reply(serde_json::json!({ "exported": path }))
}

fn info(windows: &impl SyntaxWindows, id: u64) -> Option<SyntaxInfo> {
    windows.list().into_iter().find(|w| w.id == id)
}

/// Answers the requests about syntax windows, as JSON. None of them runs anything; only Save
/// writes a file, and it does not replace another file without `overwrite`.
pub fn answer_windows(windows: &mut impl SyntaxWindows, request: &Request) -> Response {
    let absolute = |what: &str| -> Result<PathBuf, Vec<Failure>> {
        match &request.path {
            Some(path) if path.is_absolute() => Ok(path.clone()),
            Some(path) => Err(window_failure(format!(
                "{} is not an absolute path",
                path.display()
            ))),
            None => Err(window_failure(format!("give the path of the file {what}"))),
        }
    };
    match request.action {
        Action::Windows => json_reply(serde_json::json!({ "windows": windows.list() })),
        Action::Read => {
            let window = find(windows, request.window.as_deref())?;
            let text = windows.text_mut(window.id).map(|t| numbered(t));
            json_reply(serde_json::json!({ "window": window, "text": text }))
        }
        Action::Edit => {
            let window = find(windows, request.window.as_deref())?;
            let edit = request
                .edit
                .as_ref()
                .ok_or_else(|| window_failure("say what to change"))?;
            let text = windows.text_mut(window.id).expect("listed");
            let lines = apply_edit(text, edit)?;
            json_reply(serde_json::json!({ "window": info(windows, window.id), "lines": lines }))
        }
        Action::New => {
            let name = request.name.as_deref().map(str::trim);
            if let Some(name) = name {
                if name.is_empty() || name.chars().all(|c| c.is_ascii_digit()) {
                    return Err(window_failure(
                        "a syntax window name needs a letter; leave it out for the next free name",
                    ));
                }
                if windows
                    .list()
                    .iter()
                    .any(|w| w.name.eq_ignore_ascii_case(name))
                {
                    return Err(window_failure(format!(
                        "a syntax window named {name} is open already"
                    )));
                }
            }
            let id = windows.create(name.map(str::to_string), request.source.clone(), None, true);
            json_reply(serde_json::json!({ "window": info(windows, id) }))
        }
        Action::Open => {
            let path = absolute("to open")?;
            let open = windows
                .list()
                .into_iter()
                .find(|w| w.file.as_ref() == Some(&path));
            let id = match open {
                Some(window) => window.id,
                None => {
                    let bytes = std::fs::read(&path)
                        .map_err(|e| window_failure(format!("{}: {e}", path.display())))?;
                    let text = statscraft_syntax::decode_syntax(&bytes, None)
                        .map_err(|e| window_failure(format!("{}: {e}", path.display())))?;
                    windows.create(None, text, Some(path), true)
                }
            };
            json_reply(serde_json::json!({ "window": info(windows, id) }))
        }
        Action::Save => {
            let window = find(windows, request.window.as_deref())?;
            let path = match (&request.path, &window.file) {
                (None, Some(file)) => file.clone(),
                (None, None) => {
                    return Err(window_failure(format!(
                        "{} has no file yet; give the path to save it to",
                        window.name
                    )));
                }
                (Some(_), _) => absolute("to save to")?,
            };
            if window.file.as_ref() != Some(&path) {
                let holder = windows
                    .list()
                    .into_iter()
                    .find(|w| w.id != window.id && w.file.as_ref() == Some(&path));
                if let Some(holder) = holder {
                    return Err(window_failure(format!(
                        "syntax window {} holds {}; save that window or close it first",
                        holder.name,
                        path.display()
                    )));
                }
                if path.exists() && !request.overwrite {
                    return Err(window_failure(format!(
                        "{} exists and is not the file of {}; say overwrite to replace it",
                        path.display(),
                        window.name
                    )));
                }
            }
            let text = windows.text_mut(window.id).expect("listed").clone();
            std::fs::write(&path, text)
                .map_err(|e| window_failure(format!("{}: {e}", path.display())))?;
            windows.saved(window.id, path.clone());
            json_reply(serde_json::json!({ "window": info(windows, window.id), "saved": path }))
        }
        Action::Close => {
            let window = find(windows, request.window.as_deref())?;
            if window.unsaved && !request.discard {
                return Err(window_failure(format!(
                    "{} has unsaved changes; save it first, or say discard to lose them",
                    window.name
                )));
            }
            if !windows.remove(window.id) {
                return Err(window_failure(format!(
                    "{} is the last window; closing it would end Statscraft",
                    window.name
                )));
            }
            json_reply(serde_json::json!({ "closed": window }))
        }
        _ => Err(window_failure("not a request about syntax windows")),
    }
}

/// The window a RunWindow request names, and its text.
pub fn window_source(
    windows: &mut impl SyntaxWindows,
    request: &Request,
) -> Result<(SyntaxInfo, String), Vec<Failure>> {
    let window = find(windows, request.window.as_deref())?;
    let text = windows.text_mut(window.id).expect("listed").clone();
    Ok((window, text))
}

/// The local time for a trail, as 14:32, or with `date` as 2026-11-12 14:32.
pub fn stamp(date: bool) -> String {
    let format = if date { "%Y-%m-%d %H:%M" } else { "%H:%M" };
    chrono::Local::now().format(format).to_string()
}

/// The comment and syntax of one run in a trail.
pub fn trail_block(stamp: &str, syntax: &str) -> String {
    format!("* {AGENT} {stamp}.\n{}\n", syntax.trim_end())
}

/// The syntax of the last run of `session`, as it ran: only its lines, for a line range.
pub fn last_syntax(session: &Session) -> String {
    session
        .log
        .last()
        .map(|e| e.syntax.clone())
        .unwrap_or_default()
}

/// Adds the syntax of a run to the Agent window, which opens when there is none (the person may
/// have closed it). Returns where it went, for the reply.
pub fn keep_trail(windows: &mut impl SyntaxWindows, syntax: &str) -> String {
    let stamp = stamp(false);
    let agent = *windows.agent();
    let id = match agent {
        Some(id) if windows.text_mut(id).is_some() => id,
        _ => {
            let id = windows.create(Some(AGENT.into()), String::new(), None, false);
            *windows.agent() = Some(id);
            id
        }
    };
    let text = windows.text_mut(id).expect("just made");
    let kept = text.trim_end().len();
    text.truncate(kept);
    if !text.is_empty() {
        text.push_str("\n\n");
    }
    text.push_str(&trail_block(&stamp, syntax));
    let name = info(windows, id).map_or_else(|| AGENT.to_string(), |w| w.name);
    format!("syntax window {name}")
}

/// A window without a display: a session and syntax windows held as text. The tests drive the
/// command line and the MCP server against it. The real window answers the same requests with
/// the same functions; it also widens a line range to whole commands, which this one does not.
#[derive(Default)]
pub struct Desk {
    pub session: Session,
    scripts: Vec<Script>,
    agent: Option<u64>,
    untitled: usize,
}

struct Script {
    id: u64,
    name: String,
    text: String,
    saved: String,
    file: Option<PathBuf>,
}

impl SyntaxWindows for Desk {
    fn list(&self) -> Vec<SyntaxInfo> {
        let last = self.scripts.iter().rev().find(|s| Some(s.id) != self.agent);
        self.scripts
            .iter()
            .map(|s| SyntaxInfo {
                id: s.id,
                name: s
                    .file
                    .as_deref()
                    .and_then(Path::file_name)
                    .map_or_else(|| s.name.clone(), |n| n.to_string_lossy().into_owned()),
                file: s.file.clone(),
                unsaved: s.text != s.saved,
                lines: line_count(&s.text),
                agent: self.agent == Some(s.id),
                designated: last.is_some_and(|l| l.id == s.id),
                focused: false,
            })
            .collect()
    }

    fn text_mut(&mut self, id: u64) -> Option<&mut String> {
        self.scripts
            .iter_mut()
            .find(|s| s.id == id)
            .map(|s| &mut s.text)
    }

    fn create(
        &mut self,
        name: Option<String>,
        text: String,
        file: Option<PathBuf>,
        _: bool,
    ) -> u64 {
        let id = self.scripts.last().map_or(1, |s| s.id + 1);
        let name = name.unwrap_or_else(|| {
            self.untitled += 1;
            format!("Syntax{}", self.untitled)
        });
        let saved = if file.is_some() {
            text.clone()
        } else {
            String::new()
        };
        self.scripts.push(Script {
            id,
            name,
            text,
            saved,
            file,
        });
        id
    }

    fn saved(&mut self, id: u64, file: PathBuf) {
        if let Some(s) = self.scripts.iter_mut().find(|s| s.id == id) {
            s.saved = s.text.clone();
            s.file = Some(file);
        }
    }

    fn agent(&mut self) -> &mut Option<u64> {
        &mut self.agent
    }

    fn remove(&mut self, id: u64) -> bool {
        self.scripts.retain(|s| s.id != id);
        // ids here can come back, so a new window must not inherit the trail
        if self.agent == Some(id) {
            self.agent = None;
        }
        true
    }
}

impl Desk {
    /// Answers a request as the window does.
    pub fn answer(&mut self, request: &Request) -> Response {
        match request.action {
            Action::Run => {
                let mut result = request.run_or_check(&mut self.session);
                if let Ok(result) = &mut result
                    && result.ok
                {
                    let syntax = last_syntax(&self.session);
                    result.trail = Some(keep_trail(self, &syntax));
                }
                reply(&mut result, request)
            }
            Action::RunWindow => {
                let (window, text) = window_source(self, request)?;
                let caller = request.folder_if_given()?;
                // a window with a file runs as its own Run does; an untitled one in the caller's
                // folder, so it cannot write into an earlier caller's
                let own = window.file.as_deref().and_then(Path::parent);
                self.session.set_base_dir(own.map(Path::to_path_buf));
                if let (None, Some(dir)) = (own, caller) {
                    self.session.set_work_dir(dir.to_path_buf())?;
                }
                let ran = self.session.run(&text, request.lines);
                let mut result = ran.or_else(|errors| self.session.stopped_result(errors));
                if let Ok(result) = &mut result
                    && result.ok
                {
                    // the window's own text is the trail of this run
                    result.trail = Some(format!("syntax window {}", window.name));
                }
                reply(&mut result, request)
            }
            Action::Check | Action::Describe => answer(&mut self.session, request),
            Action::Undo => {
                let syntax = self.session.undoable().map(str::to_string);
                undone(syntax.filter(|_| self.session.undo()))
            }
            Action::Redo => {
                let syntax = self.session.redoable().map(str::to_string);
                redone(syntax.filter(|_| self.session.redo()))
            }
            _ => answer_windows(self, request),
        }
    }
}

/// A listening window. Dropping it removes the endpoint file, if it is still this one's, and
/// gives the file back to the window that had it before, if that one still answers: a second
/// window takes over the command line and MCP, and closing it must not leave the first,
/// still open, unreachable.
pub struct Server {
    file: PathBuf,
    token: String,
    /// The endpoint file's text when this window started, if a window answered at it.
    /// shortcut: one window back; a third window closing after the second one has already
    /// gone finds the first gone from the file, so a chain of three can lose the oldest.
    before: Option<String>,
}

impl Drop for Server {
    fn drop(&mut self) {
        if std::fs::read_to_string(&self.file).is_ok_and(|text| text.contains(&self.token)) {
            match self.before.take().filter(|text| answers(text)) {
                Some(text) => {
                    let _ = write_private(&self.file, &text);
                }
                None => {
                    let _ = std::fs::remove_file(&self.file);
                }
            }
        }
    }
}

/// Whether the endpoint in `text` is a window that accepts a connection now.
fn answers(text: &str) -> bool {
    let Ok(endpoint) = serde_json::from_str::<Endpoint>(text) else {
        return false;
    };
    // the loopback address is only ever this machine, so a short wait is enough
    TcpStream::connect_timeout(&endpoint.address, Duration::from_millis(300)).is_ok()
}

/// Listens on a random port of 127.0.0.1, writes the endpoint to `file` and answers each
/// request with `handler`, one connection at a time, on a thread of its own.
pub fn serve(
    file: PathBuf,
    mut handler: impl FnMut(Request) -> Response + Send + 'static,
) -> io::Result<Server> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let token = new_token();
    let endpoint = Endpoint {
        address: listener.local_addr()?,
        token: token.clone(),
    };
    let before = std::fs::read_to_string(&file)
        .ok()
        .filter(|text| answers(text));
    write_private(&file, &serde_json::to_string(&endpoint)?)?;
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = connection(stream, &endpoint.token, &mut handler);
        }
    });
    Ok(Server {
        file,
        token,
        before,
    })
}

fn connection(
    stream: TcpStream,
    token: &str,
    handler: &mut impl FnMut(Request) -> Response,
) -> io::Result<()> {
    // a client that connects and sends nothing must not hold up the next one for long
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut line = String::new();
    BufReader::new((&stream).take(MAX_REQUEST)).read_line(&mut line)?;
    let response = match serde_json::from_str::<Request>(&line) {
        Ok(request) if same(&request.token, token) => handler(request),
        Ok(_) => Err(vec![Failure::plain("session", "refused: wrong token")]),
        Err(e) => Err(vec![Failure::plain("session", format!("bad request: {e}"))]),
    };
    let mut text = serde_json::to_string(&response)?;
    text.push('\n');
    (&stream).write_all(text.as_bytes())
}

/// Sends a request to the window named in `file` and waits for the reply, however long the run.
pub fn send(file: &Path, request: Request) -> Response {
    exchange(file, request, None)
}

/// Asks the window named in `file` to open `files` (absolute paths), waiting at most `wait` to
/// connect and again for the reply. The window replies before it opens them.
pub fn open_in_window(file: &Path, files: Vec<PathBuf>, wait: Duration) -> Response {
    let request = Request {
        action: Action::OpenFiles,
        files,
        ..Request::default()
    };
    exchange(file, request, Some(wait))
}

/// Sends a request and reads the reply; without `wait`, the reply may take as long as the run.
fn exchange(file: &Path, mut request: Request, wait: Option<Duration>) -> Response {
    let not_running = |why: String| {
        let message = format!("no Statscraft window is running ({why}); start statscraft-gui");
        vec![Failure::plain("session", message)]
    };
    let text = std::fs::read_to_string(file)
        .map_err(|_| not_running(format!("{} not found", file.display())))?;
    let endpoint: Endpoint =
        serde_json::from_str(&text).map_err(|e| not_running(format!("{}: {e}", file.display())))?;
    if !endpoint.address.ip().is_loopback() {
        return Err(not_running(format!(
            "{} names {}, not this computer",
            file.display(),
            endpoint.address
        )));
    }
    request.token = endpoint.token;
    let connect = wait.unwrap_or(Duration::from_secs(5));
    let stream = TcpStream::connect_timeout(&endpoint.address, connect)
        .map_err(|e| not_running(format!("{}: {e}", endpoint.address)))?;
    let failed = |e: String| vec![Failure::plain("session", e)];
    stream
        .set_read_timeout(wait)
        .and_then(|()| stream.set_write_timeout(wait))
        .map_err(|e| failed(e.to_string()))?;
    let mut line = serde_json::to_string(&request).map_err(|e| failed(e.to_string()))?;
    line.push('\n');
    (&stream)
        .write_all(line.as_bytes())
        .map_err(|e| failed(e.to_string()))?;
    let mut reply = String::new();
    BufReader::new(&stream)
        .read_line(&mut reply)
        .map_err(|e| failed(e.to_string()))?;
    let response: Response = serde_json::from_str(&reply)
        .map_err(|_| failed("the window closed the connection without a reply".into()))?;
    response.map_err(|errors| {
        // a window from before this request was added cannot read it
        let unknown = |e: &Failure| e.message.starts_with("bad request: unknown variant");
        if errors.iter().any(unknown) {
            let message = "the Statscraft window is older than this command line and does not \
                 know this request; update Statscraft and start the window again";
            failed(message.into())
        } else {
            errors
        }
    })
}

/// Whether a window listens at the endpoint `file` names. It only connects, so it does not wait
/// behind a run the window is busy with.
pub fn running(file: &Path) -> bool {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str::<Endpoint>(&text).ok())
        .is_some_and(|endpoint| {
            endpoint.address.ip().is_loopback()
                && TcpStream::connect_timeout(&endpoint.address, Duration::from_secs(1)).is_ok()
        })
}

/// Compares in time independent of where the strings differ.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// 256 random bits as hex. The standard library seeds `RandomState` from the operating
/// system's random source; SipHash under that secret key gives unpredictable output.
fn new_token() -> String {
    use std::hash::{BuildHasher, Hasher, RandomState};
    (0..4)
        .map(|i: u64| {
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u64(i);
            hasher.write_u128(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_nanos()),
            );
            format!("{:016x}", hasher.finish())
        })
        .collect()
}

/// Writes `text` to `path` readable by the owner only, through a rename so a reader never sees
/// half a file.
fn write_private(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(&temp)?.write_all(text.as_bytes())?;
    std::fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_differ_and_compare_exactly() {
        let (a, b) = (new_token(), new_token());
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
        assert!(same(&a, &a.clone()));
        assert!(!same(&a, &b) && !same(&a, &a[..63]));
    }

    fn edited(text: &str, edit: Edit) -> (String, Option<(u32, u32)>) {
        let mut text = text.to_string();
        let lines = apply_edit(&mut text, &edit).unwrap();
        (text, lines)
    }

    #[test]
    fn edits_replace_insert_and_append_whole_lines() {
        let text = "GET FILE='a.sav'.\nFREQ x.\nDESC y.\n";
        let replace = |lines, text: &str| Edit::Replace {
            lines,
            text: text.into(),
        };
        assert_eq!(
            edited(text, replace((2, 2), "FREQ x z.\nFREQ w.")),
            (
                "GET FILE='a.sav'.\nFREQ x z.\nFREQ w.\nDESC y.\n".into(),
                Some((2, 3))
            )
        );
        // an empty text deletes the lines
        assert_eq!(
            edited(text, replace((1, 2), "")),
            ("DESC y.\n".into(), None)
        );
        let insert = |before, text: &str| Edit::Insert {
            before,
            text: text.into(),
        };
        assert_eq!(
            edited(text, insert(1, "* first.")).0,
            "* first.\nGET FILE='a.sav'.\nFREQ x.\nDESC y.\n"
        );
        assert_eq!(edited(text, insert(4, "SHOW.\n")).1, Some((4, 4)));
        let append = Edit::Append {
            text: "SHOW.".into(),
        };
        assert_eq!(edited("", append.clone()), ("SHOW.\n".into(), Some((1, 1))));
        // a text without a final line break keeps it that way
        assert_eq!(edited("A.", append), ("A.\nSHOW.".into(), Some((2, 2))));
        let all = Edit::ReplaceAll {
            text: "X.\nY.\n".into(),
        };
        assert_eq!(edited(text, all), ("X.\nY.\n".into(), Some((1, 2))));
        for bad in [
            replace((0, 1), "x"),
            replace((3, 4), "x"),
            replace((2, 1), "x"),
            insert(5, "x"),
        ] {
            let mut copy = text.to_string();
            let error = apply_edit(&mut copy, &bad).unwrap_err();
            assert!(error[0].message.contains("3 lines"), "{bad:?}: {error:?}");
            assert_eq!(copy, text, "a refused edit changes nothing");
        }
    }

    #[test]
    fn line_numbers_are_those_of_a_run() {
        assert_eq!(numbered("A.\r\n\nB.\n"), "1  A.\n2  \n3  B.\n");
        assert_eq!(numbered(""), "");
        let long = "X.\n".repeat(10);
        assert!(numbered(&long).starts_with(" 1  X.\n") && numbered(&long).ends_with("10  X.\n"));
    }

    fn request(action: Action) -> Request {
        Request {
            action,
            json: true,
            cwd: Some(std::env::temp_dir()),
            ..Request::default()
        }
    }

    fn reply_json(response: Response) -> serde_json::Value {
        serde_json::from_str(&response.unwrap()).unwrap()
    }

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("statscraft-live-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn run_in(dir: &Path, source: &str) -> Request {
        Request {
            source: source.into(),
            cwd: Some(dir.to_path_buf()),
            ..request(Action::Run)
        }
    }

    /// Two windows of one process, as in the tests: each writes and reads the same relative
    /// name in its own folder at the same time, and each always gets its own file back.
    #[test]
    fn windows_in_one_process_keep_their_relative_files_apart() {
        let windows: Vec<_> = [2, 3]
            .into_iter()
            .map(|cases| {
                std::thread::spawn(move || {
                    let dir = folder(&format!("own-{cases}"));
                    let values = vec!["1"; cases].join(" ");
                    let source = format!(
                        "DATA LIST FREE /x.\nBEGIN DATA\n{values}\nEND DATA.\n\
                         SAVE OUTFILE='mine.sav'.\nGET FILE='mine.sav'."
                    );
                    let mut session = Session::default();
                    for _ in 0..50 {
                        let result = reply_json(answer(&mut session, &run_in(&dir, &source)));
                        assert_eq!(result["dataset"], serde_json::json!([cases, 1]));
                    }
                    std::fs::remove_dir_all(&dir).unwrap();
                })
            })
            .collect();
        for window in windows {
            window.join().unwrap();
        }
        assert!(
            !Path::new("mine.sav").exists(),
            "nothing in the process's folder"
        );
    }

    /// A run that stopped after some commands replies as a failure, so a command line that
    /// does not know `stopped_run` still fails; one that does reads the output before the error.
    #[test]
    fn a_stopped_run_replies_as_a_failure_that_holds_its_output() {
        let dir = folder("stopped");
        let source = "DATA LIST FREE /x.\nBEGIN DATA\n1 2\nEND DATA.\nLIST.\n\
                      SAVE OUTFILE='kept.sav'.\nLIST nothing.";
        let mut session = Session::default();
        let errors = answer(&mut session, &run_in(&dir, source)).unwrap_err();
        assert_eq!(errors[0].line, Some(7));
        assert!(errors[0].stopped_run.is_some());
        let result: RunResult = serde_json::from_str(&stopped_reply(errors).unwrap()).unwrap();
        assert!(!result.ok);
        assert_eq!(result.errors[0].line, Some(7));
        assert!(result.errors[0].stopped_run.is_none(), "not nested");
        assert_eq!(result.commands.last().unwrap().name, "SAVE");
        assert_eq!(result.saved_data_files, ["kept.sav"]);
        // an error before any command ran replies as always
        let errors = answer(&mut session, &run_in(&dir, "LIST nothing.")).unwrap_err();
        assert!(errors[0].stopped_run.is_none());
        assert!(stopped_reply(errors).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_folder_fails_a_relative_save_and_writes_nothing() {
        let missing = std::env::temp_dir().join(format!("statscraft-no-folder-{}", line!()));
        let save = run_in(
            &missing,
            "DATA LIST FREE /x.\nBEGIN DATA\n1 2\nEND DATA.\nSAVE OUTFILE='lost.sav'.",
        );
        let errors = Desk::default().answer(&save).unwrap_err();
        assert!(errors[0].message.contains("lost.sav"), "{errors:?}");
        assert!(!missing.exists());
        assert!(
            !Path::new("lost.sav").exists(),
            "nothing in the process's folder"
        );
        // a relative folder is refused before anything runs
        let relative = Request {
            cwd: Some(PathBuf::from("some/folder")),
            ..save
        };
        let mut session = Session::default();
        let errors = answer(&mut session, &relative).unwrap_err();
        let expected = format!(
            "the caller's folder {} is not an absolute path",
            Path::new("some/folder").display()
        );
        assert_eq!(errors[0].message, expected);
        assert!(session.dataset().is_none());
    }

    /// A CD stays in force, as in a file session: it starts from the caller's folder, and a later
    /// caller's folder does not undo it.
    #[test]
    fn a_cd_starts_from_the_callers_folder_and_stays() {
        let first = folder("cd-first");
        let second = folder("cd-second");
        std::fs::create_dir(first.join("sub")).unwrap();
        let mut session = Session::default();
        let data = "DATA LIST FREE /x.\nBEGIN DATA\n1\nEND DATA.\n";
        let cd = format!("{data}CD 'sub'.\nSAVE OUTFILE='a.sav'.");
        reply_json(answer(&mut session, &run_in(&first, &cd)));
        reply_json(answer(
            &mut session,
            &run_in(&second, "SAVE OUTFILE='b.sav'."),
        ));
        assert!(first.join("sub/a.sav").is_file() && first.join("sub/b.sav").is_file());
        assert_eq!(std::fs::read_dir(&second).unwrap().count(), 0);
        std::fs::remove_dir_all(first).unwrap();
        std::fs::remove_dir_all(second).unwrap();
    }

    fn directory(session: &Session) -> serde_json::Value {
        reply_json(describe(session, true))["session"]["directory"].clone()
    }

    /// A run keeps its caller's folder, which describe shows; a check and describe leave it,
    /// and undo does not take it back. INSERT starts from it too.
    #[test]
    fn a_run_keeps_its_callers_folder_and_nothing_else_moves_it() {
        let first = folder("keep-first");
        let second = folder("keep-second");
        std::fs::write(first.join("more.sps"), "COMPUTE y = x + 1.\n").unwrap();
        let shown = |dir: &Path| serde_json::json!(dir.display().to_string());
        let mut session = Session::default();
        let data = "DATA LIST FREE /x.\nBEGIN DATA\n1 2\nEND DATA.\nINSERT FILE='more.sps'.";
        reply_json(answer(&mut session, &run_in(&first, data)));
        assert_eq!(directory(&session), shown(&first));
        let check = Request {
            action: Action::Check,
            ..run_in(&second, "SAVE OUTFILE='checked.sav'.")
        };
        reply_json(answer(&mut session, &check));
        let look = Request {
            action: Action::Describe,
            ..run_in(&second, "")
        };
        reply_json(answer(&mut session, &look));
        assert_eq!(directory(&session), shown(&first));
        reply_json(answer(&mut session, &run_in(&second, "COMPUTE z = 1.")));
        assert!(session.undo());
        assert_eq!(directory(&session), shown(&second));
        assert!(session.dataset().unwrap().variable_index("y").is_some());
        std::fs::remove_dir_all(first).unwrap();
        std::fs::remove_dir_all(second).unwrap();
    }

    /// The window's own run of a syntax file: INSERT starts from the file's folder, data files
    /// from the caller's. Syntax sent by a caller has no file, so both start from its folder.
    #[test]
    fn a_syntax_files_folder_serves_insert_and_the_callers_serves_data() {
        let file = folder("order-file");
        let caller = folder("order-caller");
        std::fs::write(file.join("more.sps"), "COMPUTE y = 1.\n").unwrap();
        let mut session = Session::default();
        session.set_work_dir(caller.clone()).unwrap();
        session.set_base_dir(Some(file.clone()));
        let syntax = "DATA LIST FREE /x.\nBEGIN DATA\n1\nEND DATA.\nINSERT FILE='more.sps'.\n\
                      SAVE OUTFILE='out.sav'.";
        session.run(syntax, None).unwrap();
        assert!(caller.join("out.sav").is_file() && !file.join("out.sav").exists());
        std::fs::remove_dir_all(file).unwrap();
        std::fs::remove_dir_all(caller).unwrap();
    }

    /// A syntax window run for a caller: an untitled window runs in the caller's folder, one
    /// with a file as its own Run does, INSERT from the file's folder and the rest not in the
    /// caller's folder.
    #[test]
    fn a_window_run_uses_the_callers_folder_only_without_a_file() {
        let earlier = folder("window-earlier");
        let caller = folder("window-caller");
        let filed = folder("window-filed");
        std::fs::write(filed.join("more.sps"), "COMPUTE y = 1.\n").unwrap();
        let mut desk = Desk::default();
        reply_json(desk.answer(&run_in(&earlier, "SET SEED=1.")));
        let data = "DATA LIST FREE /x.\nBEGIN DATA\n1\nEND DATA.\n";
        let save = format!("{data}SAVE OUTFILE='w.sav'.");
        desk.create(None, save.clone(), None, true);
        let file = filed.join("job.sps");
        let text = format!("{data}INSERT FILE='more.sps'.\nSAVE OUTFILE='f.sav'.");
        desk.create(None, text, Some(file), true);
        let run_window = |desk: &mut Desk, window: &str, dir: &Path| {
            reply_json(desk.answer(&Request {
                action: Action::RunWindow,
                window: Some(window.into()),
                ..run_in(dir, "")
            }))
        };
        run_window(&mut desk, "Syntax1", &caller);
        assert!(caller.join("w.sav").is_file() && !earlier.join("w.sav").exists());
        // a window with a file leaves this caller's folder alone: the session's stays
        let other = folder("window-other");
        let result = run_window(&mut desk, "job.sps", &other);
        assert_eq!(result["dataset"], serde_json::json!([1, 2]), "INSERT ran");
        assert!(caller.join("f.sav").is_file());
        assert_eq!(std::fs::read_dir(&other).unwrap().count(), 0);
        for dir in [earlier, caller, filed, other] {
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    /// A run or check from a client that names no folder, or a relative one, does nothing.
    #[test]
    fn a_run_or_check_without_an_absolute_folder_is_refused() {
        let mut session = Session::default();
        let data = "DATA LIST FREE /x.\nBEGIN DATA\n1\nEND DATA.";
        for action in [Action::Run, Action::Check] {
            let bare = Request {
                action,
                source: data.into(),
                ..Request::default()
            };
            let errors = answer(&mut session, &bare).unwrap_err();
            assert!(
                errors[0].message.contains("names no caller's folder"),
                "{errors:?}"
            );
        }
        let errors = Desk::default()
            .answer(&Request {
                cwd: None,
                ..run_in(Path::new("/"), data)
            })
            .unwrap_err();
        assert!(
            errors[0].message.contains("names no caller's folder"),
            "{errors:?}"
        );
        assert!(session.dataset().is_none());
        let relative = session.set_work_dir(PathBuf::from("some/folder"));
        assert!(
            relative.unwrap_err()[0]
                .message
                .ends_with("is not an absolute path")
        );
    }

    #[test]
    fn the_desk_keeps_a_trail_of_runs_and_none_of_failures() {
        let mut desk = Desk::default();
        let run = |desk: &mut Desk, source: &str| {
            desk.answer(&Request {
                source: source.into(),
                ..request(Action::Run)
            })
        };
        let first = reply_json(run(&mut desk, "SET SEED=3."));
        assert_eq!(first["trail"], "syntax window Agent");
        assert!(run(&mut desk, "FREQUENCIS x.").is_err());
        reply_json(run(&mut desk, "SET SEED=4.\nSHOW SEED."));
        let windows = reply_json(desk.answer(&request(Action::Windows)));
        assert_eq!(windows["windows"][0]["name"], "Agent");
        assert_eq!(windows["windows"][0]["agent"], true);
        assert_eq!(windows["windows"][0]["designated"], false);
        let text = desk.text_mut(1).unwrap().clone();
        let blocks: Vec<&str> = text.split("\n\n").collect();
        assert_eq!(blocks.len(), 2, "{text}");
        assert!(blocks[0].starts_with("* Agent ") && blocks[0].ends_with(".\nSET SEED=3."));
        assert!(blocks[1].ends_with(".\nSET SEED=4.\nSHOW SEED.\n"));
        assert!(!text.contains("FREQUENCIS"));
        // a run of lines keeps only those lines
        desk.answer(&Request {
            source: "SET SEED=5.\nSET SEED=6.".into(),
            lines: Some((2, 2)),
            ..request(Action::Run)
        })
        .unwrap();
        assert!(desk.text_mut(1).unwrap().ends_with(".\nSET SEED=6.\n"));
    }

    #[test]
    fn windows_are_found_by_id_or_name_and_names_do_not_repeat() {
        let mut desk = Desk::default();
        let new = |desk: &mut Desk, name: Option<&str>| {
            desk.answer(&Request {
                name: name.map(str::to_string),
                source: "SHOW.".into(),
                ..request(Action::New)
            })
        };
        let made = reply_json(new(&mut desk, None));
        assert_eq!(made["window"]["name"], "Syntax1");
        assert_eq!(made["window"]["unsaved"], true);
        reply_json(new(&mut desk, Some("Recodes")));
        assert!(new(&mut desk, Some("recodes")).is_err());
        assert!(new(&mut desk, Some("12")).is_err());
        assert_eq!(find(&desk, Some("2")).unwrap().name, "Recodes");
        assert_eq!(find(&desk, Some("RECODES")).unwrap().id, 2);
        let missing = find(&desk, Some("nope")).unwrap_err();
        assert_eq!(
            missing[0].message,
            "no syntax window nope; open: 1 Syntax1, 2 Recodes"
        );
        assert!(find(&desk, None).is_err());
    }

    #[test]
    fn undo_and_redo_go_back_and_forth_through_the_changes_to_the_data() {
        let mut desk = Desk::default();
        let run = |desk: &mut Desk, source: &str| {
            desk.answer(&Request {
                source: source.into(),
                ..request(Action::Run)
            })
            .unwrap()
        };
        assert!(desk.answer(&request(Action::Undo)).is_err());
        assert!(desk.answer(&request(Action::Redo)).is_err());
        run(&mut desk, "DATA LIST LIST /x.\nBEGIN DATA\n1\n2\nEND DATA.");
        run(&mut desk, "COMPUTE y = x * 2.");
        run(&mut desk, "COMPUTE z = x * 3.");
        let undone = reply_json(desk.answer(&request(Action::Undo)));
        assert_eq!(undone["undone"], "COMPUTE z = x * 3.");
        let undone = reply_json(desk.answer(&request(Action::Undo)));
        assert_eq!(undone["undone"], "COMPUTE y = x * 2.");
        let data = desk.session.dataset().unwrap();
        assert!(data.variable_index("y").is_none() && data.variable_index("x").is_some());
        let redone = reply_json(desk.answer(&request(Action::Redo)));
        assert_eq!(redone["redone"], "COMPUTE y = x * 2.");
        let data = desk.session.dataset().unwrap();
        assert!(data.variable_index("y").is_some() && data.variable_index("z").is_none());
        // a new change empties the redo
        run(&mut desk, "COMPUTE w = x + 1.");
        let again = desk.answer(&request(Action::Redo)).unwrap_err();
        assert!(again[0].message.contains("nothing to redo"), "{again:?}");
        let undone = reply_json(desk.answer(&request(Action::Undo)));
        assert_eq!(undone["undone"], "COMPUTE w = x + 1.");
    }

    #[test]
    fn close_keeps_unsaved_text_unless_told_to_discard_it() {
        let mut desk = Desk::default();
        desk.create(None, "SHOW.".into(), None, true);
        let close = |desk: &mut Desk, discard| {
            desk.answer(&Request {
                window: Some("Syntax1".into()),
                discard,
                ..request(Action::Close)
            })
        };
        let refused = close(&mut desk, false).unwrap_err();
        assert!(refused[0].message.contains("say discard"), "{refused:?}");
        assert!(desk.text_mut(1).is_some());
        let closed = reply_json(close(&mut desk, true));
        assert_eq!(closed["closed"]["name"], "Syntax1");
        assert!(desk.text_mut(1).is_none());
        assert!(close(&mut desk, true).is_err());
        // a closed Agent window: the next run opens a new one, never a window that took its id
        let run = Request {
            source: "SET SEED=3.".into(),
            ..request(Action::Run)
        };
        desk.answer(&run).unwrap();
        let agent = Request {
            window: Some(AGENT.into()),
            discard: true,
            ..request(Action::Close)
        };
        reply_json(desk.answer(&agent));
        desk.create(None, "SHOW.".into(), None, true);
        desk.answer(&run).unwrap();
        let mine = find(&desk, Some("Syntax2")).unwrap();
        assert_eq!(desk.text_mut(mine.id).unwrap(), "SHOW.");
        assert!(find(&desk, Some(AGENT)).is_ok());
    }

    #[test]
    fn save_writes_its_own_file_and_replaces_another_only_when_told() {
        let dir = std::env::temp_dir().join(format!("statscraft-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let other = dir.join("other.sps");
        std::fs::write(&other, "KEEP.").unwrap();
        let mut desk = Desk::default();
        desk.create(None, "SHOW.".into(), None, true);
        let save = |desk: &mut Desk, path: Option<&Path>, overwrite| {
            desk.answer(&Request {
                window: Some("1".into()),
                path: path.map(Path::to_path_buf),
                overwrite,
                ..request(Action::Save)
            })
        };
        assert!(
            save(&mut desk, None, false).unwrap_err()[0]
                .message
                .contains("no file yet")
        );
        assert!(save(&mut desk, Some(Path::new("rel.sps")), false).is_err());
        let refused = save(&mut desk, Some(&other), false).unwrap_err();
        assert!(refused[0].message.contains("say overwrite"), "{refused:?}");
        assert_eq!(std::fs::read_to_string(&other).unwrap(), "KEEP.");
        let own = dir.join("own.sps");
        let saved = reply_json(save(&mut desk, Some(&own), false));
        assert_eq!(saved["window"]["name"], "own.sps");
        assert_eq!(saved["window"]["unsaved"], false);
        desk.text_mut(1).unwrap().push_str("\nSHOW N.");
        // its own file again, without a path
        reply_json(save(&mut desk, None, false));
        assert_eq!(std::fs::read_to_string(&own).unwrap(), "SHOW.\nSHOW N.");
        // a file another window holds is never replaced
        desk.create(None, String::new(), Some(other.clone()), true);
        let held = save(&mut desk, Some(&other), true).unwrap_err();
        assert!(held[0].message.contains("holds"), "{held:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_open_files_request_survives_the_wire() {
        let files = vec![
            PathBuf::from("/data/survey.sav"),
            PathBuf::from("/data/job.sps"),
        ];
        let request = Request {
            action: Action::OpenFiles,
            files: files.clone(),
            ..Request::default()
        };
        let text = serde_json::to_string(&request).unwrap();
        assert!(text.contains(r#""action":"open_files""#), "{text}");
        let back: Request = serde_json::from_str(&text).unwrap();
        assert_eq!((back.action, back.files), (Action::OpenFiles, files));
        // other requests carry no files and older ones still read
        let run: Request = serde_json::from_str(r#"{"action":"run"}"#).unwrap();
        assert!(run.files.is_empty());
    }

    #[test]
    fn an_export_request_survives_the_wire_and_finds_its_file() {
        let request = Request {
            action: Action::Export,
            path: Some("tables.xlsx".into()),
            cwd: Some(std::env::temp_dir()),
            format: Some(ExportFormat::Xlsx),
            one_sheet: true,
            hidden: true,
            ..Request::default()
        };
        let text = serde_json::to_string(&request).unwrap();
        assert!(
            text.contains(r#""action":"export""#) && text.contains(r#""format":"xlsx""#),
            "{text}"
        );
        assert!(!text.contains("selected"), "{text}");
        let back: Request = serde_json::from_str(&text).unwrap();
        assert_eq!(back.action, Action::Export);
        assert_eq!(back.format, Some(ExportFormat::Xlsx));
        assert_eq!(
            (back.one_sheet, back.selected, back.hidden),
            (true, false, true)
        );
        // a relative path starts in the caller's folder; without one it is refused
        assert_eq!(
            back.export_path().unwrap(),
            std::env::temp_dir().join("tables.xlsx")
        );
        let bare = Request { cwd: None, ..back };
        assert!(
            bare.export_path().unwrap_err()[0]
                .message
                .contains("not an absolute path")
        );
        let absolute = Request {
            path: Some(std::env::temp_dir().join("t.pdf")),
            ..bare
        };
        assert_eq!(
            absolute.export_path().unwrap(),
            std::env::temp_dir().join("t.pdf")
        );
        assert!(Request::default().export_path().is_err());
    }

    #[test]
    fn a_read_output_request_and_its_reply_survive_the_wire() {
        let request = Request {
            action: Action::ReadOutput,
            document: Some("Results".into()),
            ..Request::default()
        };
        let text = serde_json::to_string(&request).unwrap();
        assert!(text.contains(r#""action":"read_output""#), "{text}");
        let back: Request = serde_json::from_str(&text).unwrap();
        assert_eq!(back.action, Action::ReadOutput);
        assert_eq!(back.document.as_deref(), Some("Results"));
        let bare = serde_json::to_string(&Request::default()).unwrap();
        assert!(!bare.contains("document"), "{bare}");

        let mut session = Session::default();
        let syntax = "DATA LIST FREE /x.\nBEGIN DATA\n1 2 2\nEND DATA.\n\
                      FREQUENCIES x /BARCHART.";
        let run = session.run(syntax, None).unwrap();
        let made = run.commands.last().unwrap();
        let item = |id, hidden, selected, table, chart| OutputItem {
            id,
            hidden,
            selected,
            table,
            chart,
        };
        let contents = OutputContents {
            document: "Document1".into(),
            shows: OutputShows {
                headings: false,
                titles: true,
                tables: true,
                notes: true,
                charts: true,
            },
            commands: vec![OutputCommand {
                id: 1,
                heading: "Frequencies".into(),
                hidden: true,
                items: vec![
                    item(2, false, true, Some(made.tables[0].clone()), None),
                    item(3, true, false, None, Some(made.charts[0].clone())),
                ],
            }],
        };
        let wire = serde_json::to_value(&contents).unwrap();
        // tables and charts in the form of a run's result
        let ran = serde_json::to_value(&run).unwrap();
        let last = &ran["commands"][run.commands.len() - 1];
        assert_eq!(wire["commands"][0]["items"][0]["table"], last["tables"][0]);
        assert_eq!(wire["commands"][0]["items"][1]["chart"], last["charts"][0]);
        assert!(wire["commands"][0]["items"][1].get("table").is_none());
        let back: OutputContents = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(&back).unwrap(), wire);

        let text = contents.text();
        let first = text.lines().next().unwrap();
        assert_eq!(
            first,
            "output document Document1: 1 commands, 1 tables, 1 charts, 1 hidden, 1 selected; \
             the window shows titles, tables, notes, charts"
        );
        assert!(text.contains("## Frequencies (hidden)\n"), "{text}");
        let title = &made.tables[0].title;
        assert!(
            text.contains(&format!("### {title} (selected)\n")),
            "{text}"
        );
        let chart = &made.charts[0].data_table().title;
        assert!(text.contains(&format!("### {chart} (hidden)\n")), "{text}");
    }

    #[test]
    fn the_export_format_is_named_or_comes_from_the_extension() {
        let choose = |name, path: &str| ExportFormat::choose(name, Path::new(path));
        assert_eq!(choose(None, "a.XLSX").unwrap(), ExportFormat::Xlsx);
        assert_eq!(choose(None, "a.htm").unwrap(), ExportFormat::Html);
        assert_eq!(choose(None, "a.pdf").unwrap(), ExportFormat::Pdf);
        assert_eq!(choose(Some("pdf"), "a.out").unwrap(), ExportFormat::Pdf);
        assert_eq!(choose(Some("PDF"), "a.out").unwrap(), ExportFormat::Pdf);
        assert!(
            choose(None, "a.txt").unwrap_err()[0]
                .message
                .contains("give the format")
        );
        assert!(choose(None, "tables").is_err());
        assert!(
            choose(Some("docx"), "a.xlsx").unwrap_err()[0]
                .message
                .contains("unknown format docx")
        );
    }

    /// A second window takes the endpoint; when it closes the first, still open, has it again,
    /// and a first window that is gone is not handed back.
    #[test]
    fn closing_the_second_window_hands_the_endpoint_back_to_the_first() {
        let dir = folder("hand-back");
        let endpoint = dir.join("gui.json");
        let who = |name: &'static str| move |_: Request| Ok(name.to_string());
        let ask = || {
            let request = Request {
                action: Action::OpenFiles,
                ..Request::default()
            };
            send(&endpoint, request)
        };
        let first = serve(endpoint.clone(), who("first")).unwrap();
        let second = serve(endpoint.clone(), who("second")).unwrap();
        assert_eq!(ask(), Ok("second".to_string()));
        drop(second);
        // the first is reachable again, by its own token
        assert_eq!(ask(), Ok("first".to_string()));
        let text = std::fs::read_to_string(&endpoint).unwrap();
        assert!(text.contains(&first.token), "{text}");
        drop(first);
        assert!(!endpoint.exists(), "the last window leaves no file");
        // a window that closed before the second does not come back
        let first = serve(endpoint.clone(), who("first")).unwrap();
        let second = serve(endpoint.clone(), who("second")).unwrap();
        let gone = std::fs::read_to_string(&endpoint).unwrap();
        // the first window dies: its port stops answering
        let dead = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = dead.local_addr().unwrap();
        drop(dead);
        let mut second = second;
        second.before = Some(
            serde_json::to_string(&Endpoint {
                address,
                token: "old".into(),
            })
            .unwrap(),
        );
        drop(second);
        assert!(!endpoint.exists(), "{gone}");
        drop(first);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The window answers at once with the files to open; only existing files given by their
    /// absolute path pass, and a window that does not answer in time counts as none.
    #[test]
    fn the_window_takes_files_to_open_and_refuses_anything_else() {
        let dir = folder("open-files");
        let data = dir.join("survey.sav");
        std::fs::write(&data, b"x").unwrap();
        let endpoint = dir.join("gui.json");
        let (sender, opened) = std::sync::mpsc::channel();
        let server = serve(endpoint.clone(), move |request| {
            let files = request.files_to_open()?.to_vec();
            sender.send(files).unwrap();
            Ok(String::new())
        })
        .unwrap();
        let wait = Duration::from_secs(1);
        assert_eq!(
            open_in_window(&endpoint, vec![data.clone()], wait),
            Ok(String::new())
        );
        assert_eq!(opened.try_recv().unwrap(), vec![data.clone()]);
        let refused = |files: Vec<PathBuf>| {
            let errors = open_in_window(&endpoint, files, wait).unwrap_err();
            assert!(
                errors[0].message.contains("not an existing file"),
                "{errors:?}"
            );
        };
        refused(vec![data.clone(), dir.join("missing.sps")]);
        refused(vec![dir.clone()]);
        refused(vec![PathBuf::from("survey.sav")]);
        assert!(
            opened.try_recv().is_err(),
            "nothing refused reaches the window"
        );
        drop(server);
        // no window: the endpoint file is gone with it
        assert!(open_in_window(&endpoint, vec![data.clone()], wait).is_err());
        // a window that takes the connection but does not answer counts as none too
        let silent = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = silent.local_addr().unwrap();
        let token = "t".to_string();
        write_private(
            &endpoint,
            &serde_json::to_string(&Endpoint { address, token }).unwrap(),
        )
        .unwrap();
        let started = std::time::Instant::now();
        assert!(open_in_window(&endpoint, vec![data], Duration::from_millis(200)).is_err());
        assert!(started.elapsed() < Duration::from_secs(2));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
