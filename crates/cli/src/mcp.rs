//! `statscraft mcp`: the command line's describe, help, check and run as MCP tools over standard
//! input and output, and the syntax windows of the open window. Standard output carries the
//! protocol only; messages go to standard error.

use crate::{ChartArgs, ChartFormat, RunArgs, XlsxArgs};
use rmcp::handler::server::router::prompt::PromptRouter;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    CallToolResult, ContentBlock, Implementation, PromptMessage, Role, ServerCapabilities,
    ServerConfig,
};
use rmcp::schemars::{self, JsonSchema};
use rmcp::{ErrorData, ServerHandler, ServiceExt, prompt, prompt_handler, prompt_router};
use rmcp::{tool, tool_handler, tool_router};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use statscraft_connect::{WSL_DISTRO_ENV, linux_to_windows, windows_to_linux};
use statscraft_engine::live::{self, Action, Edit, Request};
use statscraft_engine::session::{Failure, RunResult};
use statscraft_openstatspec::db::PASSWORD_VARIABLE;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;

/// One tool call at a time: a call moves the process to its folder and may write a session.
static BUSY: Mutex<()> = Mutex::new(());

const INSTRUCTIONS: &str = "\
Statscraft runs statistics command syntax (GET FILE, COMPUTE, RECODE, FREQUENCIES, CROSSTABS, \
CTABLES and so on) on the user's data files. Work in this loop:
1. Call describe on the data file to learn variable names, labels, value codes and missing values.
2. Call list_commands, then command_help for each command you plan to use; use only what the help shows.
3. Call check_syntax; it runs on a copy and writes nothing.
4. Call run_syntax in small steps; the session keeps the data, settings and macros between calls.
5. Read ok, errors (with line, column, expected and hint) and the warnings of each command. Fix the \
line an error points to and run the same syntax again; a failed run leaves the session's data as \
it was, but files that commands before the failing one wrote or erased stay changed. A run \
that stopped after some commands still gives their tables in commands, and in \
saved_data_files the data files SAVE and its kin wrote (other files they wrote are not listed).
6. Report numbers exactly as the result tables give them. Never compute statistics yourself.
Nothing is written to disk unless the syntax or the xlsx argument says so; many commands write \
files (SAVE, XSAVE, WRITE, OUTPUT SAVE, OUTPUT EXPORT, OMS, the OUTFILE of procedures) and ERASE \
deletes one. \
GET DATA from an OpenStatSpec database on SQLite, PostgreSQL, MySQL or MariaDB records the read \
as an operation row in that database. \
When the Statscraft window is open, calls go to it by default and the person sees every result.
Every successful run leaves its syntax for the person: in the open window it is added to the \
syntax window Agent, in a file session to the file the result names under trail. Say where it is.
Syntax windows (only with the window open): when the person asks you to fix, explain or extend \
their syntax, call list_syntax_windows and read_syntax, say what you would change, make the \
change with edit_syntax and run it with run_syntax and window (and lines), as their own Run \
does. When the person works in a syntax window, prefer putting the syntax there and running it \
from there. save_syntax is the only one of these tools that writes a file; close_syntax closes \
a window the person no longer needs, and loses unsaved text only with discard.
Export (only with the window open): when the person wants the window's output as an Excel \
workbook, web page or PDF, call export_output; it writes what File > Export would.
Output (only with the window open): to see what the person sees in an output window, every \
table and chart of the session with which are hidden and selected, call read_output.
Undo and redo (only with the window open): when the person asks to take back the last change to \
the data, call undo; it does what Edit > Undo does, once per call (up to 10 changes go back), and \
the output stays. To do again what undo took back, call redo; a new change after an undo ends \
the redo.
Charts: procedures draw their own. For a chart no procedure makes, call add_chart with chart JSON \
as run_syntax returns it, or a simple Vega-Lite specification; it lands in the output like any \
other chart. Draw only numbers the result tables gave.
Paths: window_status gives the platform the server runs on and, when the agent was started inside \
WSL, wsl_distro. Tool arguments then take Linux paths too; the server translates them. File names \
inside the syntax (GET FILE, SAVE and so on) are read as written: on a Windows server write them \
as Windows paths, such as C:\\data\\survey.sav, or \\\\wsl$\\DISTRO\\home\\... for a file inside WSL.
Code mode: run_code runs a JavaScript async arrow function in which every other tool is a \
function of the object statscraft, with the same arguments. Use it for several steps in one \
call, when the next step depends on a result, or to return only the numbers you need from \
large output; for one command, run_syntax is simpler and shows the person the tables.
OpenStatSpec databases: apply_plan edits a dataset stored in one in place, with only the \
commands its syntax argument lists. Preview first (apply false), then apply with actor naming who \
makes the change. After applying, read the dataset back from the database instead of \
assuming what the edit did. On Dolt, put all edits into one plan: an apply needs a clean working \
set, and it never commits.";

/// What `describe` takes.
#[derive(Deserialize, JsonSchema)]
struct DescribeInput {
    /// Path of a .sav or .zsav file to describe; give an absolute path. Leave it out to describe a session.
    file: Option<String>,
    /// Session to describe instead of a file: its active dataset and what it keeps. "gui" is the
    /// open Statscraft window. Default: "gui" when a window is open, else "work".
    session: Option<String>,
}

/// What `command_help` takes.
#[derive(Deserialize, JsonSchema)]
struct HelpInput {
    /// A command name as list_commands shows it, for example FREQUENCIES or "VALUE LABELS".
    command: String,
}

/// What `check_syntax` takes.
#[derive(Deserialize, JsonSchema)]
struct SyntaxInput {
    /// Syntax text: one or more commands, each ending with a period. Give this or file.
    syntax: Option<String>,
    /// Absolute path of a .sps syntax file. Give this or syntax.
    file: Option<String>,
    /// Only the commands within these lines, inclusive, for example "40-55". Line numbers stay
    /// those of the whole text or file.
    lines: Option<String>,
    /// Session that keeps the data, settings and macros between calls. "gui" is the open
    /// Statscraft window. Default: "gui" when a window is open, else "work".
    session: Option<String>,
    /// Absolute folder that relative file names in the syntax start from. Default: the user's
    /// home folder.
    folder: Option<String>,
    /// Also give every chart as a Vega-Lite specification (member vega_lite of the chart), with
    /// the numbers inline. Default: false; the chart's own description is always there.
    vega_lite: Option<bool>,
    /// Encoding of the syntax file, such as windows-1257 or 1252. Default: UTF-8 when the file
    /// is valid UTF-8 (with or without a byte order mark), else the system's legacy code page.
    encoding: Option<String>,
}

/// What `run_syntax` takes.
#[derive(Deserialize, JsonSchema)]
struct RunInput {
    #[serde(flatten)]
    syntax: SyntaxInput,
    /// Run the text of this syntax window of the open window instead of syntax or file: its id
    /// or name from list_syntax_windows. With lines, only the commands those lines touch, as the
    /// window's own Run does. The window's text is the record of the run.
    window: Option<String>,
    #[serde(flatten)]
    out: Outputs,
}

/// The files a run writes besides its reply, as the command line's --xlsx and --charts.
#[derive(Deserialize, JsonSchema, Default)]
struct Outputs {
    /// Also write every table and chart of this run to this Excel workbook (.xlsx), one sheet per
    /// table, a chart as its data table with an editable chart beside it;
    /// an existing file is replaced. A relative path starts from folder.
    xlsx: Option<String>,
    /// With xlsx: all tables on one sheet, one below the other, instead of one sheet per table.
    xlsx_one_sheet: Option<bool>,
    /// With xlsx: leave out the title row above each table and chart; labels, captions and
    /// what plugins add stay, and each sheet keeps its table's name.
    xlsx_no_titles: Option<bool>,
    /// With xlsx: absolute paths of plugin programs that colour, comment and lay out the
    /// custom tables (CTABLES) in the workbook, in this order. Their settings come from the
    /// active data's attributes, also in the open window: describe_plugin lists them and how
    /// to set them.
    plugins: Option<Vec<String>>,
    /// With plugins: absolute paths of design template files (made by Export in the window's
    /// Plugin Settings), one per plugin, each holding one template. Its settings win over the
    /// data's attributes, as an active template does in the window.
    plugin_templates: Option<Vec<String>>,
    /// Also write every chart of this run as a picture into this folder, made if missing:
    /// 01-<title>.svg, 02-<title>.svg and so on. A relative path starts from folder.
    charts: Option<String>,
    /// With charts: the picture format. Default: svg.
    chart_format: Option<PictureFormat>,
}

/// A chart picture's format.
#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum PictureFormat {
    Svg,
    Png,
}

impl Outputs {
    /// The --charts of the command line, when charts is given.
    fn charts(&self) -> Option<ChartArgs> {
        let charts = self.charts.clone().map(local).map(PathBuf::from)?;
        let chart_format = match self.chart_format {
            Some(PictureFormat::Png) => ChartFormat::Png,
            _ => ChartFormat::Svg,
        };
        Some(ChartArgs {
            charts: Some(charts),
            chart_format,
        })
    }
}

/// What `describe_plugin` takes.
#[derive(Deserialize, JsonSchema)]
struct PluginInput {
    /// Absolute path of the plugin program.
    program: String,
}

/// What `add_chart` takes.
#[derive(Deserialize, JsonSchema)]
struct ChartInput {
    /// The chart: an object as run_syntax gives it in charts (the same JSON reads back), or a
    /// Vega-Lite specification of one view with inline data.values, mark bar, line, area, point
    /// or arc and encodings x, y, color, theta and xOffset; no aggregate, bin or transform.
    chart: serde_json::Map<String, Value>,
    /// Session whose output gets the chart. "gui" is the open Statscraft window. Default: "gui"
    /// when a window is open, else "work". A file session keeps its output between calls: to
    /// write it to a file, run OUTPUT EXPORT or OUTPUT SAVE in run_syntax.
    session: Option<String>,
    /// Also give the chart as Statscraft drew it as a Vega-Lite specification. Default: false.
    vega_lite: Option<bool>,
}

/// Names a syntax window.
#[derive(Deserialize, JsonSchema)]
struct WindowInput {
    /// The syntax window: its id or its name, as list_syntax_windows shows them.
    window: String,
}

/// What `edit_syntax` takes.
#[derive(Deserialize, JsonSchema)]
struct EditInput {
    /// The syntax window: its id or its name, as list_syntax_windows shows them.
    window: String,
    /// "replace": the lines in lines get text (an empty text deletes them); "insert": text goes
    /// before line before; "append": text goes after the last line; "replace_all": text becomes
    /// the whole content.
    mode: EditMode,
    /// The new text, one or more lines.
    text: String,
    /// For replace: the lines to replace, for example "12-14", as read_syntax numbers them.
    lines: Option<String>,
    /// For insert: the line the text goes before; one more than the last line adds it at the end.
    before: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum EditMode {
    Replace,
    Insert,
    Append,
    ReplaceAll,
}

/// What `new_syntax_window` takes.
#[derive(Deserialize, JsonSchema)]
struct NewInput {
    /// The window's name. Default: the next free Syntax1, Syntax2 and so on.
    name: Option<String>,
    /// The text to start with. Default: empty.
    text: Option<String>,
}

/// What `open_syntax_file` takes.
#[derive(Deserialize, JsonSchema)]
struct OpenInput {
    /// Absolute path of a .sps syntax file.
    path: String,
}

/// What `save_syntax` takes.
#[derive(Deserialize, JsonSchema)]
struct SaveInput {
    /// The syntax window: its id or its name, as list_syntax_windows shows them.
    window: String,
    /// Absolute path to save to. Default: the window's own file; a window without one needs it.
    path: Option<String>,
    /// Replace path even though it is a file other than the window's own. Default: false; ask
    /// the person first.
    overwrite: Option<bool>,
}

/// What `close_syntax` takes.
#[derive(Deserialize, JsonSchema)]
struct CloseInput {
    /// The syntax window: its id or its name, as list_syntax_windows shows them.
    window: String,
    /// Close even though the window has unsaved changes, which are lost. Default: false; ask
    /// the person first.
    discard: Option<bool>,
}

/// What `export_output` takes.
#[derive(Deserialize, JsonSchema)]
struct ExportInput {
    /// The file to write: absolute, or relative to folder. Its extension gives the format
    /// when format is left out.
    path: String,
    /// Absolute folder a relative path starts from.
    folder: Option<String>,
    /// xlsx, html or pdf. Default: from the extension of path.
    format: Option<String>,
    /// Excel: all tables on one sheet, one below the other. Default: false, one sheet per table.
    one_sheet: Option<bool>,
    /// Only the tables the person selected in the output window. Default: false, all of them.
    selected: Option<bool>,
    /// Hidden items too. Default: false, only what the output window shows.
    hidden: Option<bool>,
}

/// What `read_output` takes.
#[derive(Deserialize, JsonSchema)]
struct ReadOutputInput {
    /// The output document, as window_status names it. Default: the designated output window.
    document: Option<String>,
}

/// What `apply_plan` takes.
#[derive(Deserialize, JsonSchema)]
struct PlanInput {
    /// The edits, in OpenStatSpec's bounded subset of the syntax: RECODE, VARIABLE LABELS,
    /// VALUE LABELS, ADD VALUE LABELS, FORMATS, VARIABLE LEVEL, COMPUTE and IF with a single
    /// value or variable, and EXECUTE. Any other command is refused.
    syntax: String,
    /// The kind of database.
    database: Database,
    /// For sqlite the absolute path of the database file; for the others its URL, such as
    /// postgres://user@host/db. Never put a password in it: the server takes it from the
    /// STATSCRAFT_DB_PASSWORD environment variable.
    location: String,
    /// The name of the dataset in the database.
    dataset: String,
    /// Apply the plan to the dataset in place, in one transaction with one audit row.
    /// Default: false, a preview that writes nothing.
    apply: Option<bool>,
    /// Who applies the plan, named in the audit row. Required when apply is true.
    actor: Option<String>,
    /// Dolt only, needed to apply: the branch the database must be on.
    expected_branch: Option<String>,
    /// Dolt only, needed to apply: the commit HEAD must be at.
    expected_head: Option<String>,
    /// The frontend profile: "0.1", "0.2" or "0.3". Default: "0.3".
    profile: Option<String>,
}

/// The kinds of OpenStatSpec database.
#[derive(Deserialize, JsonSchema, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Database {
    Sqlite,
    Postgres,
    Mysql,
    Dolt,
}

/// What `run_code` takes.
#[derive(Deserialize, JsonSchema)]
struct CodeInput {
    /// A JavaScript async arrow function, such as async () => { ... }. What it returns comes
    /// back as JSON under value.
    code: String,
}

/// The arguments of a tool that takes none, for code mode's calls.
#[derive(Deserialize)]
struct NoInput {}

#[derive(Clone)]
struct Server {
    tool_router: ToolRouter<Self>,
    prompt_router: PromptRouter<Self>,
}

/// Starts the server and answers until the client closes standard input.
pub fn serve() -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let _ = crate::SESSIONS.set(sessions_folder());
    let served = runtime.block_on(async {
        let server = Server {
            tool_router: Server::tool_router(),
            prompt_router: Server::prompt_router(),
        };
        server
            .serve(rmcp::transport::stdio())
            .await?
            .waiting()
            .await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    });
    match served {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The per-user data folder for file sessions: clients start servers in any folder, so the
/// command line's `.statscraft/sessions` would scatter them.
pub fn sessions_folder() -> PathBuf {
    let env = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let home = std::env::home_dir().unwrap_or_else(std::env::temp_dir);
    let base = if cfg!(windows) {
        env("LOCALAPPDATA")
            .unwrap_or_else(|| home.join("AppData/Local"))
            .join("Statscraft")
    } else if cfg!(target_os = "macos") {
        home.join("Library/Application Support/Statscraft")
    } else {
        env("XDG_DATA_HOME")
            .unwrap_or_else(|| home.join(".local/share"))
            .join("statscraft")
    };
    base.join("sessions")
}

/// The WSL distribution of the agent that started this server, which `statscraft connect` names
/// in the entry of an agent inside WSL. Only a Windows server has a use for it.
fn wsl_distro() -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    std::env::var(WSL_DISTRO_ENV).ok().filter(|d| !d.is_empty())
}

/// A path argument as this server reads it: from an agent inside WSL, a Linux path becomes the
/// Windows path of the same file. The syntax text itself is never changed.
fn local(path: String) -> String {
    match wsl_distro() {
        Some(distro) => linux_to_windows(&path, &distro),
        None => path,
    }
}

/// A path of a result as written, and for an agent inside WSL also as it reaches it there.
fn both(path: &str) -> (String, Option<String>) {
    let linux = wsl_distro()
        .map(|_| windows_to_linux(path))
        .filter(|linux| linux != path);
    let shown = match &linux {
        Some(linux) => format!("{path} (in WSL: {linux})"),
        None => path.to_string(),
    };
    (shown, linux)
}

/// The session a call names, else the window when one is open, else `work`.
fn session_or_default(session: Option<String>) -> String {
    session.unwrap_or_else(|| {
        let window = live::running(&live::endpoint_file());
        if window { live::SESSION } else { "work" }.to_string()
    })
}

/// Runs `job` on a blocking thread, one call at a time.
async fn blocking<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(move || {
        let _busy = BUSY.lock().unwrap_or_else(|e| e.into_inner());
        job()
    })
    .await
    .expect("tool call panicked")
}

/// Errors in the syntax or while running it are a normal result for the agent to fix; the
/// others (arguments, files, the window, the session) mean the tool itself could not work.
fn failed(errors: Vec<Failure>) -> CallToolResult {
    let mut text = String::from("ok: false\n");
    for e in &errors {
        text.push_str(&format!("error: {}\n", e.text()));
    }
    let tool_level = errors
        .iter()
        .any(|e| !matches!(e.kind.as_str(), "syntax" | "run"));
    let value = json!({ "ok": false, "errors": errors, "saved": false });
    let mut result = if tool_level {
        CallToolResult::structured_error(value)
    } else {
        CallToolResult::structured(value)
    };
    result.content = vec![ContentBlock::text(text)];
    result
}

fn usage(message: &str) -> CallToolResult {
    failed(vec![Failure::plain("usage", message)])
}

/// A JSON reply as the command line prints it with `--json`.
fn json_reply(text: &str) -> CallToolResult {
    match serde_json::from_str::<Value>(text) {
        Ok(value) => CallToolResult::structured(value),
        Err(e) => usage(&format!("reply is not JSON: {e}")),
    }
}

/// A plugin's description, each setting with the attribute that holds it, as JSON and as text.
fn plugin_reply(description: &statscraft_engine::plugin::Description) -> CallToolResult {
    let mut text = format!("{} {}\n", description.name, description.version);
    let mut value = json!(description);
    for (setting, json) in description
        .settings
        .iter()
        .zip(value["settings"].as_array_mut().into_iter().flatten())
    {
        let attribute = description.attribute(&setting.key);
        text.push_str(&format!(
            "{attribute} ({}, default {}): {}\n",
            json["kind"].as_str().unwrap_or(""),
            setting.default,
            setting.label
        ));
        json["attribute"] = attribute.into();
    }
    let mut reply = CallToolResult::structured(value);
    reply.content = vec![ContentBlock::text(text)];
    reply
}

fn text_reply(text: String) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(text)])
}

/// The plugins of a run: absolute, and only with a workbook.
fn plugin_paths(plugins: Option<Vec<String>>, xlsx: bool) -> Result<Vec<PathBuf>, &'static str> {
    let plugins: Vec<PathBuf> = plugins
        .unwrap_or_default()
        .into_iter()
        .map(|p| PathBuf::from(local(p)))
        .collect();
    if plugins.is_empty() {
        return Ok(plugins);
    }
    if !xlsx {
        return Err("plugins decorate the Excel workbook: give xlsx too");
    }
    if plugins.iter().any(|p| !p.is_absolute()) {
        return Err("plugins must be absolute paths");
    }
    Ok(plugins)
}

/// The design template files of a run: absolute, and only with plugins.
fn template_paths(
    templates: Option<Vec<String>>,
    plugins: &[PathBuf],
) -> Result<Vec<PathBuf>, &'static str> {
    let templates: Vec<PathBuf> = templates
        .unwrap_or_default()
        .into_iter()
        .map(|p| PathBuf::from(local(p)))
        .collect();
    if !templates.is_empty() && plugins.is_empty() {
        return Err("plugin_templates belong to plugins: give plugins too");
    }
    if templates.iter().any(|p| !p.is_absolute()) {
        return Err("plugin_templates must be absolute paths");
    }
    Ok(templates)
}

fn check_or_run(input: SyntaxInput, check_only: bool, out: Outputs) -> CallToolResult {
    let input = SyntaxInput {
        file: input.file.map(local),
        folder: input.folder.map(local),
        ..input
    };
    let charts = out.charts();
    let xlsx = out.xlsx.map(local);
    if input.syntax.is_some() == input.file.is_some() {
        return usage("give either syntax or file");
    }
    let session = session_or_default(input.session.clone());
    let plugins = match plugin_paths(out.plugins, xlsx.is_some()) {
        Ok(plugins) => plugins,
        Err(message) => return usage(message),
    };
    let templates = match template_paths(out.plugin_templates, &plugins) {
        Ok(templates) => templates,
        Err(message) => return usage(message),
    };
    // also keeps out "-", which would read standard input: it carries the protocol
    if input
        .file
        .as_deref()
        .is_some_and(|f| !std::path::Path::new(f).is_absolute())
    {
        return usage("file must be an absolute path");
    }
    let folder = match input.folder.map(PathBuf::from) {
        Some(folder) if !folder.is_absolute() => return usage("folder must be an absolute path"),
        Some(folder) => folder,
        None => std::env::home_dir().unwrap_or_else(std::env::temp_dir),
    };
    if let Err(e) = std::env::set_current_dir(&folder) {
        return usage(&format!("folder {}: {e}", folder.display()));
    }
    let args = RunArgs {
        file: input.file,
        text: input.syntax,
        session: Some(session),
        lines: input.lines,
        json: true,
        vega_lite: input.vega_lite.unwrap_or(false),
        encoding: input.encoding,
    };
    let xlsx = XlsxArgs {
        xlsx: xlsx.map(PathBuf::from),
        xlsx_one_sheet: out.xlsx_one_sheet.unwrap_or(false),
        xlsx_no_titles: out.xlsx_no_titles.unwrap_or(false),
        plugin: plugins,
        plugin_template: templates,
    };
    let result = crate::run_result(&args, check_only, &xlsx).and_then(|result| {
        match charts.filter(|_| !check_only) {
            Some(charts) => crate::write_charts(&result, &charts).map(|()| result),
            None => Ok(result),
        }
    });
    match result {
        Ok(result) => run_reply(&result, check_only, args.vega_lite, xlsx.xlsx.as_deref()),
        Err(errors) => failed(errors),
    }
}

/// The JSON of a run as structured content, and as text its tables, a summary and where its
/// syntax was kept. For an agent inside WSL, the trail file and the workbook come in both forms.
fn run_reply(
    result: &RunResult,
    check_only: bool,
    vega_lite: bool,
    xlsx: Option<&Path>,
) -> CallToolResult {
    let mut value = result.to_json(vega_lite);
    let output = result.output_with(false, check_only, vega_lite);
    let mut text = format!("ok: {}\n", result.ok);
    // a run that stopped at an error: the output below is that of the commands before it
    for e in &result.errors {
        text.push_str(&format!("error: {}\n", e.text()));
    }
    if let Some(trail) = &result.trail {
        let (shown, linux) = both(trail);
        text.push_str(&format!("syntax kept in: {shown}\n"));
        if let Some(linux) = linux {
            value["trail_wsl"] = linux.into();
        }
    }
    // a run that stopped writes its workbook too, with the output before the error
    let workbook = xlsx.filter(|_| !check_only);
    if let Some(path) = workbook.and_then(|p| std::path::absolute(p).ok()) {
        let path = path.to_string_lossy();
        if let (shown, Some(linux)) = both(&path) {
            text.push_str(&format!("workbook: {shown}\n"));
            value["xlsx"] = path.as_ref().into();
            value["xlsx_wsl"] = linux.into();
        }
    }
    let mut reply = CallToolResult::structured(value);
    text.push_str(&output);
    reply.content = vec![ContentBlock::text(text)];
    reply
}

/// Runs the text of a syntax window of the open window, or its lines.
fn run_window(input: RunInput, window: String) -> CallToolResult {
    let syntax = input.syntax;
    if syntax.syntax.is_some() || syntax.file.is_some() {
        return usage("give window, or syntax or file, not both");
    }
    if syntax
        .session
        .as_deref()
        .is_some_and(|s| s != live::SESSION)
    {
        return usage("a syntax window runs in the open window: leave out session");
    }
    let lines = match syntax.lines.as_deref().map(crate::parse_lines).transpose() {
        Ok(lines) => lines,
        Err(errors) => return failed(errors),
    };
    let out = input.out;
    let plugins = match plugin_paths(out.plugins.clone(), out.xlsx.is_some()) {
        Ok(plugins) => plugins,
        Err(message) => return usage(message),
    };
    let templates = match template_paths(out.plugin_templates.clone(), &plugins) {
        Ok(templates) => templates,
        Err(message) => return usage(message),
    };
    let charts = out.charts();
    let xlsx = XlsxArgs {
        xlsx: out.xlsx.map(local).map(PathBuf::from),
        xlsx_one_sheet: out.xlsx_one_sheet.unwrap_or(false),
        xlsx_no_titles: out.xlsx_no_titles.unwrap_or(false),
        plugin: plugins,
        plugin_template: templates,
    };
    // for a relative xlsx, and for the relative names of a window without a file: one with a
    // file starts from its own folder, as its Run does
    let folder = syntax.folder.map(local).map(PathBuf::from);
    let folder = folder.unwrap_or_else(|| std::env::home_dir().unwrap_or_else(std::env::temp_dir));
    if !folder.is_absolute() || std::env::set_current_dir(&folder).is_err() {
        return usage("folder must be an absolute folder that exists");
    }
    let request = Request {
        action: Action::RunWindow,
        window: Some(window),
        lines,
        json: true,
        cwd: Some(folder),
        ..Request::default()
    };
    let result = crate::run_in_window(request, &xlsx).and_then(|result| match &charts {
        Some(charts) => crate::write_charts(&result, charts).map(|()| result),
        None => Ok(result),
    });
    match result {
        Ok(result) => run_reply(
            &result,
            false,
            syntax.vega_lite.unwrap_or(false),
            xlsx.xlsx.as_deref(),
        ),
        Err(errors) => failed(errors),
    }
}

/// Sends a request about syntax windows to the open window.
fn window_call(request: Request) -> CallToolResult {
    let read = request.action == Action::Read;
    match live::send(&live::endpoint_file(), request) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(value) => {
                let shown = if read {
                    let window = &value["window"];
                    format!(
                        "{} (id {}, {} lines{})\n{}",
                        window["name"].as_str().unwrap_or_default(),
                        window["id"],
                        window["lines"],
                        if window["unsaved"] == true {
                            ", unsaved changes"
                        } else {
                            ""
                        },
                        value["text"].as_str().unwrap_or_default()
                    )
                } else {
                    serde_json::to_string_pretty(&value).expect("plain data")
                };
                let mut reply = CallToolResult::structured(value);
                reply.content = vec![ContentBlock::text(shown)];
                reply
            }
            Err(e) => usage(&format!("reply is not JSON: {e}")),
        },
        Err(errors) => failed(errors),
    }
}

/// Previews or applies a plan as `statscraft plan` with a database and --name does, and replies
/// with its JSON. A diagnostic with a position is a normal result for the agent to fix.
fn apply_plan(input: PlanInput) -> CallToolResult {
    let dolt = input.database == Database::Dolt;
    let apply = input.apply.unwrap_or(false);
    let mut value = match plan_args(input, apply) {
        Ok(args) => crate::plan::output(&args),
        // the shape of the plan's own errors, so that the agent reads one error.code
        Err(message) => json!({"ok": false, "error": {"code": "usage", "message": message}}),
    };
    let ok = value["ok"] == true;
    let note = match (ok, apply) {
        (true, false) => "preview only: nothing was written; give apply true to apply this plan",
        (true, true) if dolt => {
            value["committed"] = false.into();
            "applied in place; nothing was committed: the commit on Dolt is yours to make"
        }
        (true, true) => "applied in place; read the dataset back to see the result",
        (false, _) => "ok: false; nothing was written",
    };
    let text = format!("{note}\n{value}");
    let mut reply = if ok || value["error"]["line"].is_number() {
        CallToolResult::structured(value)
    } else {
        CallToolResult::structured_error(value)
    };
    reply.content = vec![ContentBlock::text(text)];
    reply
}

/// The `statscraft plan` arguments of an apply_plan call, or why it is refused before anything
/// connects.
fn plan_args(input: PlanInput, apply: bool) -> Result<crate::plan::PlanArgs, String> {
    if input.database != Database::Dolt
        && (input.expected_branch.is_some() || input.expected_head.is_some())
    {
        return Err("expected_branch and expected_head are for dolt only".into());
    }
    let profile = input.profile.unwrap_or_else(|| "0.3".into());
    if !["0.1", "0.2", "0.3"].contains(&profile.as_str()) {
        return Err("profile must be 0.1, 0.2 or 0.3".into());
    }
    if apply && input.actor.as_deref().is_none_or(|a| a.trim().is_empty()) {
        return Err(
            "actor is required when apply is true: it names who made the change in the audit row"
                .into(),
        );
    }
    // Target::open is the driver's db::open, as for `statscraft plan`
    let mut target = crate::db::Target::default();
    match input.database {
        Database::Sqlite => {
            let path = PathBuf::from(local(input.location));
            if !path.is_absolute() {
                return Err("location of a sqlite database must be an absolute path".into());
            }
            target.sqlite = Some(path);
        }
        _ if statscraft_syntax::holds_password(&input.location) => {
            return Err(format!(
                "location must not carry a password: set {PASSWORD_VARIABLE} for the server instead"
            ));
        }
        Database::Postgres => target.postgres = Some(input.location),
        Database::Mysql => target.mysql = Some(input.location),
        Database::Dolt => target.dolt = Some(input.location),
    }
    Ok(crate::plan::PlanArgs {
        file: None,
        text: Some(input.syntax),
        input_schema: None,
        session: None,
        target,
        name: Some(input.dataset),
        apply,
        expected_branch: input.expected_branch,
        expected_head: input.expected_head,
        actor: input.actor,
        profile,
        alias: "input".into(),
    })
}

// The tools themselves, one plain function each; the router below runs them one at a time.

fn describe(input: DescribeInput) -> CallToolResult {
    let file = input.file.map(local);
    let session = match file {
        Some(_) if input.session.is_some() => {
            return usage("give either file or session");
        }
        // the server's folder is not the agent's: a relative path would name another file
        Some(ref file) if !std::path::Path::new(file).is_absolute() => {
            return usage("file must be an absolute path");
        }
        Some(_) => None,
        None => Some(session_or_default(input.session)),
    };
    match crate::describe(file, session, true) {
        Ok(text) => json_reply(&text),
        Err(errors) => failed(errors),
    }
}

fn list_commands() -> CallToolResult {
    match crate::help("") {
        Ok(text) => text_reply(text),
        Err(errors) => failed(errors),
    }
}

fn command_help(input: HelpInput) -> CallToolResult {
    match crate::help(input.command.trim()) {
        Ok(text) => text_reply(text),
        Err(errors) => failed(errors),
    }
}

fn check_syntax(input: SyntaxInput) -> CallToolResult {
    check_or_run(input, true, Outputs::default())
}

fn run_syntax(mut input: RunInput) -> CallToolResult {
    match input.window.take() {
        Some(window) => run_window(input, window),
        None => check_or_run(input.syntax, false, input.out),
    }
}

fn describe_plugin(input: PluginInput) -> CallToolResult {
    let program = PathBuf::from(local(input.program));
    if !program.is_absolute() {
        return usage("program must be an absolute path");
    }
    match statscraft_engine::plugin::describe(&program) {
        Ok(description) => plugin_reply(&description),
        Err(e) => failed(vec![Failure::plain("plugin", e)]),
    }
}

fn check_plugin_update(input: PluginInput) -> CallToolResult {
    let program = PathBuf::from(local(input.program));
    if !program.is_absolute() {
        return usage("program must be an absolute path");
    }
    match crate::update::PluginCheck::of(&program) {
        Ok(check) => {
            let mut reply = CallToolResult::structured(check.json());
            reply.content = vec![ContentBlock::text(check.text())];
            reply
        }
        Err(e) => failed(vec![Failure::plain("plugin", e)]),
    }
}

fn add_chart(input: ChartInput) -> CallToolResult {
    let json = serde_json::to_string_pretty(&input.chart).expect("plain data");
    let syntax = SyntaxInput {
        syntax: Some(crate::chart_syntax(&json)),
        file: None,
        lines: None,
        session: input.session,
        folder: None,
        vega_lite: input.vega_lite,
        encoding: None,
    };
    let mut reply = check_or_run(syntax, false, Outputs::default());
    let document = reply
        .structured_content
        .as_ref()
        .and_then(|v| v["commands"][0]["document"].as_str())
        .map(str::to_string);
    if let (Some(document), Some(ContentBlock::Text(t))) = (document, reply.content.first_mut()) {
        t.text = format!("chart added to output document {document}\n{}", t.text);
    }
    reply
}

fn list_syntax_windows() -> CallToolResult {
    window_call(Request {
        action: Action::Windows,
        ..Request::default()
    })
}

fn read_syntax(input: WindowInput) -> CallToolResult {
    window_call(Request {
        action: Action::Read,
        window: Some(input.window),
        ..Request::default()
    })
}

fn edit_syntax(input: EditInput) -> CallToolResult {
    let text = input.text;
    let edit = match input.mode {
        EditMode::Replace => {
            let Some(lines) = input.lines else {
                return usage("replace needs lines, for example \"12-14\"");
            };
            match crate::parse_lines(&lines) {
                Ok(lines) => Edit::Replace { lines, text },
                Err(errors) => return failed(errors),
            }
        }
        EditMode::Insert => match input.before {
            Some(before) => Edit::Insert { before, text },
            None => return usage("insert needs before, the line the text goes before"),
        },
        EditMode::Append => Edit::Append { text },
        EditMode::ReplaceAll => Edit::ReplaceAll { text },
    };
    window_call(Request {
        action: Action::Edit,
        window: Some(input.window),
        edit: Some(edit),
        ..Request::default()
    })
}

fn new_syntax_window(input: NewInput) -> CallToolResult {
    window_call(Request {
        action: Action::New,
        name: input.name,
        source: input.text.unwrap_or_default(),
        ..Request::default()
    })
}

fn open_syntax_file(input: OpenInput) -> CallToolResult {
    // the window refuses a relative path
    window_call(Request {
        action: Action::Open,
        path: Some(local(input.path).into()),
        ..Request::default()
    })
}

fn save_syntax(input: SaveInput) -> CallToolResult {
    window_call(Request {
        action: Action::Save,
        window: Some(input.window),
        path: input.path.map(local).map(PathBuf::from),
        overwrite: input.overwrite.unwrap_or(false),
        ..Request::default()
    })
}

fn close_syntax(input: CloseInput) -> CallToolResult {
    window_call(Request {
        action: Action::Close,
        window: Some(input.window),
        discard: input.discard.unwrap_or(false),
        ..Request::default()
    })
}

fn export_output(input: ExportInput) -> CallToolResult {
    let args = crate::ExportArgs {
        file: local(input.path).into(),
        format: input.format,
        one_sheet: input.one_sheet.unwrap_or(false),
        selected: input.selected.unwrap_or(false),
        hidden: input.hidden.unwrap_or(false),
    };
    let folder = input.folder.map(local).map(PathBuf::from);
    match crate::export(args, folder) {
        Ok(path) => {
            let (shown, linux) = both(&path);
            let mut value = json!({ "ok": true, "exported": path });
            if let Some(linux) = linux {
                value["exported_wsl"] = linux.into();
            }
            let mut reply = CallToolResult::structured(value);
            reply.content = vec![ContentBlock::text(format!("output exported to {shown}"))];
            reply
        }
        Err(errors) => failed(errors),
    }
}

fn read_output(input: ReadOutputInput) -> CallToolResult {
    match crate::read_output(input.document) {
        Ok((value, contents)) => {
            let mut reply = CallToolResult::structured(value);
            reply.content = vec![ContentBlock::text(contents.text())];
            reply
        }
        Err(errors) => failed(errors),
    }
}

fn undo() -> CallToolResult {
    match crate::undo() {
        Ok(syntax) => {
            let mut reply = CallToolResult::structured(json!({ "undone": syntax }));
            reply.content = vec![ContentBlock::text(format!("undone:\n{syntax}\n"))];
            reply
        }
        Err(errors) => failed(errors),
    }
}

fn redo() -> CallToolResult {
    match crate::redo() {
        Ok(syntax) => {
            let mut reply = CallToolResult::structured(json!({ "redone": syntax }));
            reply.content = vec![ContentBlock::text(format!("redone:\n{syntax}\n"))];
            reply
        }
        Err(errors) => failed(errors),
    }
}

fn window_status() -> CallToolResult {
    let platform = std::env::consts::OS;
    let wsl_distro = wsl_distro();
    let file = live::endpoint_file();
    if !live::running(&file) {
        return CallToolResult::structured(json!({
            "running": false,
            "platform": platform,
            "wsl_distro": wsl_distro,
        }));
    }
    let window = crate::describe(None, Some(live::SESSION.into()), true);
    let state = window.map_or(Value::Null, |text| {
        serde_json::from_str(&text).unwrap_or(Value::Null)
    });
    // a window without data or output yet has nothing to describe
    CallToolResult::structured(json!({
        "running": true,
        "window": state,
        "platform": platform,
        "wsl_distro": wsl_distro,
    }))
}

/// A tool by name with its arguments as JSON, on the caller's thread: what the `statscraft`
/// object of code mode calls. In the server the caller holds `BUSY` already; `statscraft code`
/// is one call in its own process and needs no lock. None for a name that is no tool
/// here; `run_code` is not one, so a script cannot start another.
fn call_tool(name: &str, args: Value) -> Option<CallToolResult> {
    fn with<T: DeserializeOwned>(
        name: &str,
        args: Value,
        tool: impl FnOnce(T) -> CallToolResult,
    ) -> CallToolResult {
        let args = if args.is_null() { json!({}) } else { args };
        match serde_json::from_value(args) {
            Ok(input) => tool(input),
            Err(e) => usage(&format!("arguments of {name}: {e}")),
        }
    }
    let none = |tool: fn() -> CallToolResult| move |_: NoInput| tool();
    Some(match name {
        "describe" => with(name, args, describe),
        "list_commands" => with(name, args, none(list_commands)),
        "command_help" => with(name, args, command_help),
        "check_syntax" => with(name, args, check_syntax),
        "run_syntax" => with(name, args, run_syntax),
        "describe_plugin" => with(name, args, describe_plugin),
        "check_plugin_update" => with(name, args, check_plugin_update),
        "add_chart" => with(name, args, add_chart),
        "list_syntax_windows" => with(name, args, none(list_syntax_windows)),
        "read_syntax" => with(name, args, read_syntax),
        "edit_syntax" => with(name, args, edit_syntax),
        "new_syntax_window" => with(name, args, new_syntax_window),
        "open_syntax_file" => with(name, args, open_syntax_file),
        "save_syntax" => with(name, args, save_syntax),
        "close_syntax" => with(name, args, close_syntax),
        "export_output" => with(name, args, export_output),
        "read_output" => with(name, args, read_output),
        "undo" => with(name, args, none(undo)),
        "redo" => with(name, args, none(redo)),
        "apply_plan" => with(name, args, apply_plan),
        "window_status" => with(name, args, none(window_status)),
        _ => return None,
    })
}

/// A tool call from a script: the structured result, or the text of a tool that gives only
/// text; a tool error becomes the message the script gets thrown.
fn code_call(name: &str, args: Value) -> Result<Value, String> {
    let reply = call_tool(name, args).ok_or_else(|| format!("no tool {name}"))?;
    let text = reply
        .content
        .iter()
        .filter_map(|c| match c {
            ContentBlock::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n");
    if reply.is_error == Some(true) {
        let text = text.strip_prefix("ok: false\n").unwrap_or(&text);
        return Err(format!("{name}: {}", text.trim_end()));
    }
    Ok(reply.structured_content.unwrap_or(Value::String(text)))
}

/// The names `statscraft` gets: every tool but `run_code`.
fn code_tools() -> Vec<String> {
    Server::tool_router()
        .list_all()
        .into_iter()
        .map(|tool| tool.name.to_string())
        .filter(|name| name != "run_code")
        .collect()
}

/// Runs a script in the sandbox: the same for `run_code` and `statscraft code`.
pub fn code_result(code: &str) -> Value {
    crate::code::run(code, &code_tools(), code_call, crate::code::LIMITS)
}

fn run_code(input: CodeInput) -> CallToolResult {
    let value = code_result(&input.code);
    let mut reply = CallToolResult::structured(value.clone());
    reply.content = vec![ContentBlock::text(value.to_string())];
    reply
}

#[tool_router]
impl Server {
    /// Shows the dictionary of a data file or of a session: every variable with its type,
    /// label, value labels, missing values and valid count, the case count, the weight variable
    /// and multiple response sets. For a session it also shows what the session keeps: settings,
    /// macros, named datasets, output documents. Call it before writing syntax so that names and
    /// codes are right, and again after the data change. A text variable whose values are all
    /// numbers has numbers_as_text, the format for ALTER TYPE to make it numeric.
    #[tool(
        title = "Describe data",
        annotations(
            title = "Describe data",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn describe(
        &self,
        Parameters(input): Parameters<DescribeInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || describe(input)).await)
    }

    /// Lists every command Statscraft supports, each with a one-line summary, and the general
    /// rules of the syntax. Look here before writing syntax; a command that is not listed fails.
    #[tool(
        title = "List commands",
        annotations(
            title = "List commands",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn list_commands(&self) -> Result<CallToolResult, ErrorData> {
        Ok(list_commands())
    }

    /// Shows the syntax of one command: its subcommands and keywords, defaults, rules and an
    /// example. Use only what it shows.
    #[tool(
        title = "Command help",
        annotations(title = "Command help", read_only_hint = true, open_world_hint = false)
    )]
    async fn command_help(
        &self,
        Parameters(input): Parameters<HelpInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(command_help(input))
    }

    /// Checks syntax without keeping or writing anything: every command is parsed and run on a
    /// copy of the session's data, so unknown variables and type errors are found too. The
    /// result has ok, errors (kind, message, line, column, expected, hint) and the warnings and
    /// tables of each command.
    #[tool(
        title = "Check syntax",
        annotations(title = "Check syntax", read_only_hint = true, open_world_hint = false)
    )]
    async fn check_syntax(
        &self,
        Parameters(input): Parameters<SyntaxInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || check_syntax(input)).await)
    }

    /// Runs syntax in a session and keeps the result there, so the next call builds on it. The
    /// result has ok, the tables of each command with raw numbers, the warnings, the variables
    /// added, changed and removed, and the case counts. For the session a run is all or
    /// nothing: when ok is false the session's data stays as it was, though files that commands
    /// before the failing one wrote or erased stay changed; fix the line the error names and run
    /// again. Syntax can write files (SAVE, WRITE, OUTPUT EXPORT, a procedure's OUTFILE) and
    /// delete them (ERASE), so run only what the person wants.
    /// A successful run keeps its syntax where trail says: the Agent syntax window of the open
    /// window, or syntax.sps of a file session. With window, it runs the text of that syntax
    /// window (or its lines) instead, which is then the record itself.
    #[tool(
        title = "Run syntax",
        annotations(
            title = "Run syntax",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn run_syntax(
        &self,
        Parameters(input): Parameters<RunInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || run_syntax(input)).await)
    }

    /// Describes a plugin program: its name, version and settings, each with its kind, default
    /// and the data file attribute that holds its value. A run with plugins takes each setting
    /// from that attribute of the active data, else the default; set one with
    /// DATAFILE ATTRIBUTE ATTRIBUTE=<attribute>('<value>'). in run_syntax before the tables
    /// (yes/no as Yes or No, a colour as #rrggbb, a style as JSON).
    #[tool(
        title = "Describe plugin",
        annotations(
            title = "Describe plugin",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn describe_plugin(
        &self,
        Parameters(input): Parameters<PluginInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || describe_plugin(input)).await)
    }

    /// Asks a plugin program whether a newer version of it exists, as statscraft update --check
    /// --plugin does: its version, the newer one and its notes. Installs nothing: the person
    /// installs an update in the window, Edit > Settings > Plugins. The plugin may ask its
    /// own server.
    #[tool(
        title = "Check plugin update",
        annotations(
            title = "Check plugin update",
            read_only_hint = true,
            open_world_hint = true
        )
    )]
    async fn check_plugin_update(
        &self,
        Parameters(input): Parameters<PluginInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || check_plugin_update(input)).await)
    }

    /// Adds a chart of your own to the output, drawn the Statscraft way: in the open window it
    /// appears in the designated output window, is saved with it and exported by OUTPUT
    /// EXPORT, Copy and Open in the office programs, like a procedure's chart. Give the chart
    /// JSON that run_syntax returns (change labels, numbers or kind) or a simple Vega-Lite
    /// specification. Values are drawn as given: nothing is aggregated. The chart is checked
    /// first; an error says what to fix. It runs as the syntax BEGIN CHART (a Statscraft
    /// extension), kept in the trail like any run; the result names the output document.
    /// For statistics, run the procedure instead: compute nothing yourself.
    #[tool(
        title = "Add chart",
        annotations(
            title = "Add chart",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn add_chart(
        &self,
        Parameters(input): Parameters<ChartInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || add_chart(input)).await)
    }

    /// Lists the syntax windows of the open Statscraft window: id, name, file, whether it has
    /// unsaved changes, its line count, whether it is the Agent window that keeps the syntax of
    /// your runs, the designated one (where pasted syntax goes) and the one the person used
    /// last. Fails when no window is open.
    #[tool(
        title = "List syntax windows",
        annotations(
            title = "List syntax windows",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn list_syntax_windows(&self) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(list_syntax_windows).await)
    }

    /// Reads the text of a syntax window in the open window, each line with its number, as
    /// the person sees it now, saved or not. Use the numbers for edit_syntax and for the
    /// lines of run_syntax.
    #[tool(
        title = "Read syntax window",
        annotations(
            title = "Read syntax window",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn read_syntax(
        &self,
        Parameters(input): Parameters<WindowInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || read_syntax(input)).await)
    }

    /// Changes the text of a syntax window in the open window: replaces lines, inserts or
    /// appends text, or replaces all of it. The person sees the change at once and can undo it
    /// in the editor. Runs nothing and writes no file. The reply gives the lines the new text
    /// now takes, ready for run_syntax with window and lines. Read the window first: the
    /// person may have changed it.
    #[tool(
        title = "Edit syntax window",
        annotations(
            title = "Edit syntax window",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn edit_syntax(
        &self,
        Parameters(input): Parameters<EditInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || edit_syntax(input)).await)
    }

    /// Opens a new syntax window in the open Statscraft window, empty or with a text, where
    /// the person can read, change and run it. Writes no file.
    #[tool(
        title = "New syntax window",
        annotations(
            title = "New syntax window",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn new_syntax_window(
        &self,
        Parameters(input): Parameters<NewInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || new_syntax_window(input)).await)
    }

    /// Opens a .sps syntax file in a syntax window of the open Statscraft window, or gives the
    /// window that has it open already. Runs nothing.
    #[tool(
        title = "Open syntax file",
        annotations(
            title = "Open syntax file",
            read_only_hint = false,
            destructive_hint = false,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn open_syntax_file(
        &self,
        Parameters(input): Parameters<OpenInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || open_syntax_file(input)).await)
    }

    /// Saves a syntax window of the open Statscraft window to its own file, or to path. It
    /// refuses to replace any other existing file unless overwrite is true, and a file another
    /// syntax window holds. Save only when the person asks.
    #[tool(
        title = "Save syntax window",
        annotations(
            title = "Save syntax window",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn save_syntax(
        &self,
        Parameters(input): Parameters<SaveInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || save_syntax(input)).await)
    }

    /// Closes a syntax window of the open Statscraft window, as its File > Close does. It
    /// refuses a window with unsaved changes unless discard is true, and the last window of the
    /// program. Close only when the person asks.
    #[tool(
        title = "Close syntax window",
        annotations(
            title = "Close syntax window",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn close_syntax(
        &self,
        Parameters(input): Parameters<CloseInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || close_syntax(input)).await)
    }

    /// Exports the output of the open Statscraft window to an Excel workbook, a web page or a
    /// PDF document, exactly as its File > Export does: the designated output window, with
    /// the colours and comments of its plugins. It replaces an existing file. Fails when no
    /// window is open or its output window is empty.
    #[tool(
        title = "Export window output",
        annotations(
            title = "Export window output",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = true,
            open_world_hint = false
        )
    )]
    async fn export_output(
        &self,
        Parameters(input): Parameters<ExportInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || export_output(input)).await)
    }

    /// Reads an output window of the open Statscraft window: every command heading and every
    /// table and chart in order, each with its id and whether it is hidden or selected there,
    /// and which kinds of element the window shows. The tables and charts have the form
    /// run_syntax gives them. Changes nothing. Fails when no window is open.
    #[tool(
        title = "Read window output",
        annotations(
            title = "Read window output",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn read_output(
        &self,
        Parameters(input): Parameters<ReadOutputInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || read_output(input)).await)
    }

    /// Takes back the last run that changed the data in the open Statscraft window, as its
    /// Edit > Undo does: the dataset as it was before that run. Each call goes one change
    /// further back, up to 10; the output stays, and `redo` does the change again. Gives the
    /// syntax of the run undone; fails when there is nothing to undo or no window is open.
    /// Undo only when the person asks.
    #[tool(
        title = "Undo in the window",
        annotations(
            title = "Undo in the window",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn undo(&self) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(undo).await)
    }

    /// Does again the run that the last `undo` took back in the open Statscraft window, as its
    /// Edit > Redo does. A change to the data after an undo ends the redo. Gives the syntax of
    /// the run done again; fails when there is nothing to redo or no window is open. Redo only
    /// when the person asks.
    #[tool(
        title = "Redo in the window",
        annotations(
            title = "Redo in the window",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn redo(&self) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(redo).await)
    }

    /// Previews or applies edits to a dataset stored in an OpenStatSpec database (SQLite,
    /// PostgreSQL, MySQL or Dolt), in place: the same dataset and table, no copy. The syntax is
    /// lowered to a transformation plan; the reply has the plan, plan_hash and source_hash, and
    /// after an apply also applied (apply_id, dataset_id, operation_count). Preview first, then
    /// apply; an apply needs actor, who is named in the audit row. After applying, read the
    /// dataset back instead of assuming the result. It never commits, branches or resets on
    /// Dolt, and an apply there needs a clean working set, so put all edits into one plan.
    /// Errors have a stable code, and line and column when the syntax is at fault.
    #[tool(
        title = "Apply OpenStatSpec plan",
        annotations(
            title = "Apply OpenStatSpec plan",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = true
        )
    )]
    async fn apply_plan(
        &self,
        Parameters(input): Parameters<PlanInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || apply_plan(input)).await)
    }

    /// Says whether a Statscraft window is open on this computer. When one is, calls without a
    /// session go to it and the person sees each result appear; the reply then lists its
    /// active dataset, open datasets and output documents. It also gives the platform the
    /// server runs on (windows, macos, linux) and wsl_distro when the agent runs inside WSL:
    /// file names inside syntax must then be Windows paths.
    #[tool(
        title = "Window status",
        annotations(
            title = "Window status",
            read_only_hint = true,
            open_world_hint = false
        )
    )]
    async fn window_status(&self) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(window_status).await)
    }
    /// Code mode: runs a JavaScript async arrow function, such as async () => { ... }, in a
    /// sandbox where every other tool of this server is a function of the object statscraft,
    /// with the tool's name and its arguments as one object: statscraft.describe({file}),
    /// statscraft.run_syntax({syntax, session}), statscraft.read_output({}) and so on for
    /// describe, list_commands, command_help, check_syntax, run_syntax, describe_plugin,
    /// check_plugin_update, add_chart, list_syntax_windows, read_syntax, edit_syntax,
    /// new_syntax_window, open_syntax_file, save_syntax, close_syntax, export_output,
    /// read_output, undo, redo, apply_plan and window_status. Each returns the tool's
    /// structured result (run_syntax: ok, errors, and commands[].tables[] with title, columns
    /// and rows of raw numbers), or its text when it gives only text. A table's columns are
    /// names, the first row_headers of them for the row labels, and each row is an array in
    /// that order: text for a label, a raw number, null for an empty cell. For example the
    /// table "Chi-Square Tests: q6 by Department" of CROSSTABS has the columns ["Statistic",
    /// "Value", "df", "Asymptotic Sig. (2-tailed)"] and the row ["Pearson Chi-Square",
    /// 39.48, 16, 0.00093]. A result with ok false
    /// is returned, a tool error is thrown. Use it to run several steps in one call, to decide
    /// the next step from a result, and to return only the numbers you need from large output.
    /// For one command, run_syntax is simpler and shows the person the tables. The reply has
    /// ok, value (what the function returned, as JSON), logs (console.log lines) and error
    /// (message, line and column in code). The sandbox has no files, network, modules or
    /// timers; the script may run 60 s of its own time (tool calls do not count) and use 512
    /// MB of memory and a 1 MB stack. Every run_syntax it makes keeps its syntax in the trail,
    /// as a direct call does.
    #[tool(
        title = "Run code",
        annotations(
            title = "Run code",
            read_only_hint = false,
            destructive_hint = true,
            idempotent_hint = false,
            open_world_hint = false
        )
    )]
    async fn run_code(
        &self,
        Parameters(input): Parameters<CodeInput>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(blocking(move || run_code(input)).await)
    }
}

#[prompt_router]
impl Server {
    /// The working loop for analysing data with Statscraft.
    #[prompt(name = "analysis")]
    async fn analysis(&self) -> Vec<PromptMessage> {
        vec![PromptMessage::new_text(Role::User, INSTRUCTIONS)]
    }
}

#[tool_handler(router = self.tool_router)]
#[prompt_handler(router = self.prompt_router)]
impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        let capabilities = ServerCapabilities::builder()
            .enable_tools()
            .enable_prompts()
            .build();
        ServerConfig::new(capabilities)
            .with_server_info(
                Implementation::new("statscraft", env!("CARGO_PKG_VERSION"))
                    .with_title("Statscraft"),
            )
            .with_instructions(INSTRUCTIONS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Code mode reaches every tool but itself, and run_code's description names each one.
    #[test]
    fn every_tool_is_a_function_of_code_mode() {
        let router = Server::tool_router();
        let description = router.get("run_code").unwrap().description.clone().unwrap();
        let names = code_tools();
        assert_eq!(names.len() + 1, router.list_all().len());
        for name in &names {
            // arguments no tool takes: the call is answered without running anything
            let reply = call_tool(name, json!(42)).unwrap_or_else(|| panic!("no call for {name}"));
            assert_eq!(reply.is_error, Some(true), "{name}");
            assert!(
                description.contains(name.as_str()),
                "run_code does not name {name}"
            );
        }
        assert!(call_tool("run_code", json!({})).is_none());
    }
}
