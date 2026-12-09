use clap::{Args, Parser, Subcommand};
use statscraft_data::Dataset;
use statscraft_engine::live::{self, Action, Request};
use statscraft_engine::session::{Failure, RunResult, Session, describe_output};
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

mod code;
mod connect;
mod db;
mod mcp;
mod plan;
mod update;

#[derive(Parser)]
#[command(
    name = "statscraft",
    version,
    about = "Statistics workbench",
    disable_help_subcommand = true
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show the dictionary and basic counts of a data file or of a session
    Describe {
        /// A .sav or .zsav file
        file: Option<String>,
        /// Describe this session (dataset, settings, macros) instead of a file; gui is the window
        #[arg(short, long)]
        session: Option<String>,
        /// Print the result as JSON
        #[arg(long)]
        json: bool,
    },
    /// Run syntax. With --session the dataset, settings and macros are kept between runs
    Run {
        #[command(flatten)]
        args: RunArgs,
        #[command(flatten)]
        xlsx: XlsxArgs,
        #[command(flatten)]
        charts: ChartArgs,
    },
    /// Add a chart given as JSON to the output: the chart --json writes, or a Vega-Lite
    /// specification of a simple view. Runs it as the syntax BEGIN CHART, a Statscraft extension
    Chart {
        #[command(flatten)]
        args: ChartFileArgs,
        #[command(flatten)]
        xlsx: XlsxArgs,
        #[command(flatten)]
        charts: ChartArgs,
    },
    /// Validate syntax without saving or writing anything; with --session, against its dataset
    Check(RunArgs),
    /// Export the output of the running statscraft-gui window to a file, as its File > Export
    /// does: the tables and charts of its designated output window
    Export(ExportArgs),
    /// Show what an output window of the running statscraft-gui holds: every command and its
    /// tables and charts, which are hidden and which are selected
    Output {
        /// The output document; default: the designated output window
        #[arg(long)]
        document: Option<String>,
        /// Print the window's answer as JSON
        #[arg(long)]
        json: bool,
    },
    /// Take back the last run that changed the data in the running statscraft-gui window, as
    /// its Edit > Undo does; the output stays. Up to 10 runs go back, one per call
    Undo,
    /// Do again the run that the last undo took back, as Edit > Redo does in the running
    /// statscraft-gui window; a new change after the undo ends the redo
    Redo,
    /// Show the syntax of a command, or list all commands
    Help { command: Vec<String> },
    /// Lower bounded syntax to an OpenStatSpec transformation plan (JSON), or apply it in a database
    Plan(plan::PlanArgs),
    /// Store datasets in an OpenStatSpec database (SQLite, PostgreSQL, MySQL, MariaDB or Dolt) and read them back
    Db(db::DbArgs),
    /// Update this installation to the latest published release; --check only checks for one
    Update {
        /// Only check: exit code 0 when up to date, 10 when a newer release exists
        #[arg(long)]
        check: bool,
        /// With --check, print the result as JSON
        #[arg(long, requires = "check")]
        json: bool,
        /// With --check, check this plugin program for a newer version instead; it never
        /// installs one (the window's Edit > Settings > Plugins does that)
        #[arg(long, requires = "check")]
        plugin: Option<PathBuf>,
    },
    /// Serve the tools of this program to an AI agent over MCP (standard input and output)
    Mcp,
    /// Run a JavaScript async arrow function in code mode, as the MCP tool run_code does: every
    /// MCP tool is a function of the object statscraft, with the same arguments, the same
    /// default session and the same file sessions as `statscraft mcp`. Prints what the
    /// function returns as JSON; console.log lines go to standard error
    Code {
        /// The script file, or - for standard input
        file: String,
        /// Print ok, value, logs and error as JSON instead of the value alone
        #[arg(long)]
        json: bool,
    },
    /// Connect Statscraft's MCP server to the AI agents on this computer (Claude, ChatGPT and
    /// Codex, Cursor, Copilot, Gemini); --list only shows them, --remove takes it out again
    Connect(connect::ConnectArgs),
}

#[derive(Args)]
struct RunArgs {
    /// Syntax file, or - for standard input
    file: Option<String>,
    /// Syntax text given directly
    #[arg(short = 'e', long = "execute", conflicts_with = "file")]
    text: Option<String>,
    /// Session name: the dataset, settings and macros are loaded from and saved to .statscraft/sessions/<name>.
    /// The name gui sends the syntax to the running statscraft-gui window instead
    #[arg(short, long)]
    session: Option<String>,
    /// Run only the commands inside this inclusive line range, for example 40-55
    #[arg(long, value_name = "FIRST-LAST")]
    lines: Option<String>,
    /// Print tables, charts, changes, warnings and errors as JSON
    #[arg(long)]
    json: bool,
    /// Also give every chart as a Vega-Lite specification: with --json as its member vega_lite,
    /// in Markdown as a code block after the chart's data table
    #[arg(long)]
    vega_lite: bool,
    /// Encoding of the syntax file, such as windows-1257 or 1252. Default: UTF-8 when the file
    /// is valid UTF-8 (with or without a byte order mark), else the system's legacy code page
    #[arg(long, value_name = "NAME")]
    encoding: Option<String>,
}

#[derive(Args)]
struct ExportArgs {
    /// The file to write: .xlsx, .html or .pdf; a relative path starts in the current folder
    file: PathBuf,
    /// xlsx, html or pdf. Default: from the extension of the file
    #[arg(long)]
    format: Option<String>,
    /// Excel: all tables on one sheet, one below the other, instead of one sheet per table
    #[arg(long)]
    one_sheet: bool,
    /// Only the tables selected in the output window
    #[arg(long)]
    selected: bool,
    /// Hidden items too
    #[arg(long)]
    hidden: bool,
}

#[derive(Args)]
struct ChartFileArgs {
    /// The chart as a JSON file, or - for standard input
    file: String,
    /// Session name, as for run; gui adds the chart to the output of the running window
    #[arg(short, long)]
    session: Option<String>,
    /// Print the result as JSON
    #[arg(long)]
    json: bool,
    /// Also give the chart as a Vega-Lite specification, as for run
    #[arg(long)]
    vega_lite: bool,
}

#[derive(Args, Default)]
struct XlsxArgs {
    /// Also write every table and chart of the run to this Excel workbook, one sheet per table;
    /// a chart as its data table with an editable chart beside it
    #[arg(long, value_name = "FILE")]
    xlsx: Option<PathBuf>,
    /// With --xlsx, put all tables on one sheet, one below the other
    #[arg(long, requires = "xlsx")]
    xlsx_one_sheet: bool,
    /// With --xlsx, leave out the title above each table and chart; labels, captions and what a
    /// plugin adds stay, and a sheet is still named after its table
    #[arg(long, requires = "xlsx")]
    xlsx_no_titles: bool,
    /// With --xlsx, let this plugin program colour, comment and lay out the custom tables, with
    /// its settings from the active data's attributes (see docs/plugins.md). Give it more than
    /// once for several plugins: they run in that order, and where two style the same thing
    /// the later one wins
    #[arg(long, value_name = "PROGRAM", requires = "xlsx")]
    plugin: Vec<PathBuf>,
    /// With --plugin, a design template file (made by Export in the window's Plugin Settings,
    /// see docs/plugins.md): its settings win over the data's attributes, as an active template
    /// does in the window. One file per plugin, holding exactly one template of it
    #[arg(long, value_name = "FILE", requires = "plugin")]
    plugin_template: Vec<PathBuf>,
}

#[derive(Args)]
struct ChartArgs {
    /// Also write every chart of the run as a picture into this folder, made if missing:
    /// 01-<title>.svg, 02-<title>.svg and so on
    #[arg(long, value_name = "DIR")]
    charts: Option<PathBuf>,
    /// With --charts, the picture format
    #[arg(long, value_enum, default_value = "svg", requires = "charts")]
    chart_format: ChartFormat,
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum ChartFormat {
    Svg,
    Png,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let (json, outcome) = match cli.command {
        Cmd::Describe {
            file,
            session,
            json,
        } => (
            json,
            describe(file, session, json).map(|text| print!("{text}")),
        ),
        Cmd::Run { args, xlsx, charts } => {
            let json = args.json;
            match run(args, false, &xlsx, Some(&charts)) {
                Ok(code) => return code,
                Err(failures) => (json, Err(failures)),
            }
        }
        Cmd::Chart { args, xlsx, charts } => {
            let json = args.json;
            match add_chart(args, &xlsx, &charts) {
                Ok(code) => return code,
                Err(failures) => (json, Err(failures)),
            }
        }
        Cmd::Check(args) => {
            let json = args.json;
            match run(args, true, &XlsxArgs::default(), None) {
                Ok(code) => return code,
                Err(failures) => (json, Err(failures)),
            }
        }
        Cmd::Export(args) => (
            false,
            export(args, std::env::current_dir().ok())
                .map(|path| println!("output exported to {path}")),
        ),
        Cmd::Output { document, json } => (
            json,
            read_output(document).map(|(value, contents)| match json {
                true => println!(
                    "{}",
                    serde_json::to_string_pretty(&value).expect("plain data")
                ),
                false => print!("{}", contents.text()),
            }),
        ),
        Cmd::Undo => (
            false,
            undo().map(|syntax| {
                let first = syntax.lines().next().unwrap_or_default();
                println!("undone: {first}");
            }),
        ),
        Cmd::Redo => (
            false,
            redo().map(|syntax| {
                let first = syntax.lines().next().unwrap_or_default();
                println!("redone: {first}");
            }),
        ),
        Cmd::Help { command } => (
            false,
            help(&command.join(" ")).map(|text| println!("{text}")),
        ),
        Cmd::Plan(args) => return plan::run(args),
        Cmd::Db(args) => return db::run(args),
        Cmd::Mcp => return mcp::serve(),
        Cmd::Code { file, json } => return code(&file, json),
        Cmd::Connect(args) => return connect::run(args),
        Cmd::Update {
            json,
            plugin: Some(program),
            ..
        } => match update::plugin(&program, json) {
            Ok(code) => return code,
            Err(failures) => (json, Err(failures)),
        },
        Cmd::Update { check, json, .. } => match update::run(check, json) {
            Ok(code) => return code,
            Err(failures) => (json, Err(failures)),
        },
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(failures) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({ "ok": false, "errors": failures, "saved": false })
                );
            } else {
                for f in &failures {
                    eprintln!("error: {}", f.text());
                }
            }
            ExitCode::FAILURE
        }
    }
}

/// `statscraft code`: the script's result, as the MCP tool run_code gives it.
fn code(file: &str, json: bool) -> ExitCode {
    let text = match file {
        "-" => std::io::read_to_string(std::io::stdin()),
        _ => std::fs::read_to_string(file),
    };
    let code = match text {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {file}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let _ = SESSIONS.set(mcp::sessions_folder());
    let result = mcp::code_result(&code);
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&result).expect("plain data")
        );
    } else {
        for line in result["logs"].as_array().into_iter().flatten() {
            eprintln!("{}", line.as_str().unwrap_or_default());
        }
        if result["ok"] == true {
            println!(
                "{}",
                serde_json::to_string_pretty(&result["value"]).expect("plain data")
            );
        } else {
            let error = &result["error"];
            let message = error["message"].as_str().unwrap_or_default();
            match (error["line"].as_u64(), error["column"].as_u64()) {
                (Some(line), Some(column)) => {
                    eprintln!("error: line {line}, column {column}: {message}");
                }
                _ => eprintln!("error: {message}"),
            }
        }
    }
    if result["ok"] == true {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Where file sessions live when not in `.statscraft/sessions` of the working folder: set by
/// `statscraft mcp`, whose working folder is whatever the client chose.
static SESSIONS: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

fn session_file(name: &str) -> Result<PathBuf, Vec<Failure>> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(vec![Failure::plain(
            "usage",
            "a session name may contain only letters, digits, - and _",
        )]);
    }
    // the name is a folder name, and file systems stop at 255 bytes
    if name.len() > 64 {
        return Err(vec![Failure::plain(
            "usage",
            "a session name may be at most 64 characters long",
        )]);
    }
    let root = SESSIONS.get().map(PathBuf::as_path);
    Ok(root
        .unwrap_or(std::path::Path::new(".statscraft/sessions"))
        .join(name)
        .join("data.zsav"))
}

fn load_session(name: &str) -> Result<Option<Dataset>, Vec<Failure>> {
    let path = session_file(name)?;
    if !path.exists() {
        return Ok(None);
    }
    let mut dataset = Dataset::read_sav(&path).map_err(|e| session_failure(e.to_string()))?;
    if let Some(state) = read_state(&path)? {
        state.data.apply(&mut dataset)?;
    }
    Ok(Some(dataset))
}

fn session_failure(message: String) -> Vec<Failure> {
    vec![Failure::plain("session", message)]
}

/// The session with everything it keeps: its datasets, macros, settings and random numbers.
/// A session that does not exist yet is empty.
fn open_session(name: &str) -> Result<Session, Vec<Failure>> {
    let path = session_file(name)?;
    let mut session = Session::with_dataset(load_session(name)?);
    load_named(&path, &mut session)?;
    if let Ok(text) = std::fs::read_to_string(macros_file(&path)) {
        session.set_macros(statscraft_syntax::MacroState::from_syntax(&text));
    }
    if let Ok(text) = std::fs::read_to_string(settings_file(&path)) {
        session.restore_settings(&text)?;
    }
    if let Some(random) = read_state(&path)?.and_then(|state| state.random) {
        session.set_random_state(random);
    }
    load_output(&path, &mut session)?;
    Ok(session)
}

/// What a data file cannot hold of a dataset, kept beside it.
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct DataState {
    split_file: Option<statscraft_data::SplitFile>,
    filter_variable: Option<String>,
}

impl DataState {
    fn of(dataset: &Dataset) -> Self {
        Self {
            split_file: dataset.split_file().cloned(),
            filter_variable: dataset.filter_variable().map(str::to_string),
        }
    }

    fn apply(self, dataset: &mut Dataset) -> Result<(), Vec<Failure>> {
        dataset
            .set_split_file(self.split_file)
            .and_then(|()| dataset.set_filter_variable(self.filter_variable.as_deref()))
            .map_err(|e| session_failure(e.to_string()))
    }
}

/// What a session keeps in `state.json` beside its data file.
#[derive(serde::Serialize, serde::Deserialize)]
struct SessionState {
    #[serde(flatten)]
    data: DataState,
    /// Where the random numbers stand, so SAMPLE and the random functions go on where the
    /// last run stopped.
    #[serde(default)]
    random: Option<statscraft_engine::RandomState>,
}

fn read_state(data: &std::path::Path) -> Result<Option<SessionState>, Vec<Failure>> {
    let Ok(text) = std::fs::read_to_string(state_file(data)) else {
        return Ok(None);
    };
    serde_json::from_str(&text).map_err(|e| session_failure(e.to_string()))
}

/// The macros of a session (DEFINE) and the SET values that steer them, kept as syntax.
fn macros_file(data: &std::path::Path) -> PathBuf {
    data.with_file_name("macros.sps")
}

/// The SET values, PRESERVE levels and CD folder of a session, kept as syntax.
fn settings_file(data: &std::path::Path) -> PathBuf {
    data.with_file_name("settings.sps")
}

fn state_file(data: &std::path::Path) -> PathBuf {
    data.with_file_name("state.json")
}

/// The named datasets of a session (DATASET NAME, COPY, DECLARE), kept in `datasets/` beside
/// its data: `names.json` holds the active dataset's name and the other names, in order, each
/// with its split and filter and the file `<position>.zsav`, except the names only declared.
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct NamedDatasets {
    active: Option<String>,
    names: Vec<String>,
    #[serde(default)]
    states: Vec<DataState>,
    #[serde(default)]
    declared: Vec<String>,
}

fn datasets_folder(data: &std::path::Path) -> PathBuf {
    data.with_file_name("datasets")
}

fn load_named(data: &std::path::Path, session: &mut Session) -> Result<(), Vec<Failure>> {
    let folder = datasets_folder(data);
    let Ok(text) = std::fs::read_to_string(folder.join("names.json")) else {
        return Ok(());
    };
    let mut named: NamedDatasets =
        serde_json::from_str(&text).map_err(|e| session_failure(e.to_string()))?;
    let mut states = std::mem::take(&mut named.states).into_iter();
    let mut datasets = Vec::new();
    for (i, name) in named.names.into_iter().enumerate() {
        let state = states.next().unwrap_or_default();
        if named.declared.contains(&name) {
            datasets.push((name, None));
            continue;
        }
        let file = folder.join(format!("{i}.zsav"));
        let mut data = Dataset::read_sav(&file).map_err(|e| session_failure(e.to_string()))?;
        state.apply(&mut data)?;
        datasets.push((name, Some(data)));
    }
    session.set_named_datasets(datasets, named.active);
    Ok(())
}

fn save_named(data: &std::path::Path, session: &Session) -> Result<(), String> {
    let folder = datasets_folder(data);
    let _ = std::fs::remove_dir_all(&folder);
    let (all, active) = session.named_datasets();
    if all.is_empty() && active.is_none() {
        return Ok(());
    }
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let mut named = NamedDatasets {
        active: active.map(str::to_string),
        ..NamedDatasets::default()
    };
    for (i, (name, data)) in all.iter().enumerate() {
        named.names.push(name.clone());
        match data {
            Some(data) => {
                write_kept(data, &folder.join(format!("{i}.zsav")))?;
                named.states.push(DataState::of(data));
            }
            None => {
                named.declared.push(name.clone());
                named.states.push(DataState::default());
            }
        }
    }
    let text = serde_json::to_string_pretty(&named).expect("plain data");
    std::fs::write(folder.join("names.json"), text).map_err(|e| e.to_string())
}

/// Writes a dataset the session keeps. Text the file's code page cannot hold, such as a label
/// typed in another language, is kept in UTF-8 instead of leaving the session unsaved.
fn write_kept(dataset: &Dataset, path: &std::path::Path) -> Result<(), String> {
    match dataset.write_sav_quick(path) {
        Err(e) if dataset.encoding() != "UTF-8" => {
            let mut unicode = dataset.clone();
            unicode.set_encoding("UTF-8").map_err(|e| e.to_string())?;
            unicode.write_sav_quick(path).map_err(|_| e.to_string())
        }
        written => written.map_err(|e| e.to_string()),
    }
}

/// Writes the active dataset of a session and what its data file cannot hold.
fn save_dataset(
    path: &std::path::Path,
    dataset: &Dataset,
    random: Option<statscraft_engine::RandomState>,
) -> Result<(), String> {
    write_kept(dataset, path)?;
    let state = SessionState {
        data: DataState::of(dataset),
        random,
    };
    let text = serde_json::to_string_pretty(&state).expect("plain data");
    std::fs::write(state_file(path), text).map_err(|e| e.to_string())
}

/// Replaces the active dataset of a session and keeps the rest of it.
fn replace_dataset(path: &std::path::Path, dataset: &Dataset) -> Result<(), String> {
    let random = read_state(path).ok().flatten().and_then(|s| s.random);
    save_dataset(path, dataset, random)
}

/// The output documents of a session, kept in `outputs/` beside its data: `names.json` holds
/// each document's name, file and unsaved flag, the designated one and the name counter, and
/// the document at position `i` is the output file `<i>.scout`.
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct KeptNames {
    designated: Option<usize>,
    numbered: usize,
    documents: Vec<KeptName>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct KeptName {
    name: String,
    file: Option<PathBuf>,
    changed: bool,
}

fn outputs_folder(data: &std::path::Path) -> PathBuf {
    data.with_file_name("outputs")
}

fn load_output(data: &std::path::Path, session: &mut Session) -> Result<(), Vec<Failure>> {
    let folder = outputs_folder(data);
    // a save that stopped between its two renames left the output in outputs.old: take it back
    let old = folder.with_file_name("outputs.old");
    if !folder.exists() && old.is_dir() {
        let _ = std::fs::rename(&old, &folder);
    }
    let text = match std::fs::read_to_string(folder.join("names.json")) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(session_failure(e.to_string())),
    };
    let names: KeptNames =
        serde_json::from_str(&text).map_err(|e| session_failure(e.to_string()))?;
    let mut kept = statscraft_engine::KeptOutput {
        designated: names.designated,
        numbered: names.numbered,
        ..Default::default()
    };
    for (i, name) in names.documents.into_iter().enumerate() {
        let text = std::fs::read_to_string(folder.join(format!("{i}.scout")))
            .map_err(|e| session_failure(e.to_string()))?;
        let items = statscraft_engine::output_file::read(&text)
            .map_err(|e| session_failure(e.to_string()))?;
        kept.documents.push(statscraft_engine::KeptDocument {
            name: name.name,
            file: name.file,
            changed: name.changed,
            items,
        });
    }
    session.keep_output(kept);
    Ok(())
}

fn save_output(data: &std::path::Path, session: &Session) -> Result<(), String> {
    let folder = outputs_folder(data);
    let kept = session.kept_output();
    // the counter outlives the documents: after OUTPUT CLOSE ALL the next is still Document2
    if kept.documents.is_empty() && kept.numbered == 0 {
        let _ = std::fs::remove_dir_all(&folder);
        return Ok(());
    }
    // written beside and swapped in, so a write that fails leaves the kept output as it was
    let fresh = folder.with_file_name("outputs.new");
    let _ = std::fs::remove_dir_all(&fresh);
    std::fs::create_dir_all(&fresh).map_err(|e| e.to_string())?;
    let mut names = KeptNames {
        designated: kept.designated,
        numbered: kept.numbered,
        documents: Vec::new(),
    };
    for (i, document) in kept.documents.iter().enumerate() {
        let text = statscraft_engine::output_file::write(&document.items);
        std::fs::write(fresh.join(format!("{i}.scout")), text).map_err(|e| e.to_string())?;
        names.documents.push(KeptName {
            name: document.name.clone(),
            file: document.file.clone(),
            changed: document.changed,
        });
    }
    let text = serde_json::to_string_pretty(&names).expect("plain data");
    std::fs::write(fresh.join("names.json"), text).map_err(|e| e.to_string())?;
    let old = folder.with_file_name("outputs.old");
    let _ = std::fs::remove_dir_all(&old);
    let had = std::fs::rename(&folder, &old).is_ok();
    if let Err(e) = std::fs::rename(&fresh, &folder) {
        if had {
            let _ = std::fs::rename(&old, &folder);
        }
        return Err(e.to_string());
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Writes everything a session keeps. A session left without an active dataset keeps its
/// last data file, as before.
fn save_session(path: &std::path::Path, session: &Session) -> Result<(), String> {
    std::fs::create_dir_all(path.parent().expect("session path has a parent"))
        .map_err(|e| e.to_string())?;
    if let Some(dataset) = session.dataset() {
        save_dataset(path, dataset, Some(session.random_state()))?;
    }
    save_named(path, session)?;
    save_output(path, session)?;
    std::fs::write(macros_file(path), session.macros().to_syntax()).map_err(|e| e.to_string())?;
    let settings = format!(
        "* The SET values, PRESERVE levels and CD folder of this session.\n{}",
        session.settings_syntax()
    );
    std::fs::write(settings_file(path), settings).map_err(|e| e.to_string())
}

/// What `statscraft describe` prints.
fn describe(
    file: Option<String>,
    session: Option<String>,
    json: bool,
) -> Result<String, Vec<Failure>> {
    Ok(match (file, session) {
        (None, Some(name)) if name == live::SESSION => live::send(
            &live::endpoint_file(),
            Request {
                action: Action::Describe,
                json,
                ..Request::default()
            },
        )?,
        (Some(file), None) => {
            let dataset = Dataset::read_sav(&file)
                .map_err(|e| vec![Failure::plain("file", e.to_string())])?;
            describe_output(&dataset, json)
        }
        (None, Some(name)) => open_session(&name)?.describe(json).ok_or_else(|| {
            session_failure(format!("session {name} has no dataset or settings yet"))
        })?,
        _ => {
            return Err(vec![Failure::plain(
                "usage",
                "give either a file or --session",
            )]);
        }
    })
}

/// What `statscraft help` prints, without the final line break.
fn help(command: &str) -> Result<String, Vec<Failure>> {
    let topic = (!command.is_empty()).then_some(command);
    match statscraft_syntax::help(topic) {
        Some(text) => Ok(text),
        None => Err(vec![Failure::plain(
            "usage",
            format!("unknown command {command}; run `statscraft help` for the list"),
        )]),
    }
}

fn read_source(args: &RunArgs) -> Result<String, Vec<Failure>> {
    let fail = |m: String| vec![Failure::plain("usage", m)];
    match (&args.text, args.file.as_deref()) {
        (Some(text), _) => Ok(text.clone()),
        (None, Some("-")) => {
            let mut bytes = Vec::new();
            std::io::stdin()
                .read_to_end(&mut bytes)
                .map_err(|e| fail(e.to_string()))?;
            statscraft_syntax::decode_syntax(&bytes, args.encoding.as_deref()).map_err(fail)
        }
        (None, Some(file)) => {
            let bytes = std::fs::read(file).map_err(|e| fail(format!("{file}: {e}")))?;
            statscraft_syntax::decode_syntax(&bytes, args.encoding.as_deref()).map_err(fail)
        }
        (None, None) => Err(fail(
            "give a syntax file, - for standard input, or -e 'SYNTAX.'".into(),
        )),
    }
}

fn parse_lines(spec: &str) -> Result<(u32, u32), Vec<Failure>> {
    let parsed = spec
        .split_once('-')
        .and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)));
    match parsed {
        Some((first, last)) if first >= 1 && first <= last => Ok((first, last)),
        _ => Err(vec![Failure::plain(
            "usage",
            format!("--lines expects FIRST-LAST, for example 40-55, got {spec}"),
        )]),
    }
}

/// A run that stopped at an error prints the output of the commands before it, then the
/// errors, and fails.
fn run(
    args: RunArgs,
    check_only: bool,
    xlsx: &XlsxArgs,
    charts: Option<&ChartArgs>,
) -> Result<ExitCode, Vec<Failure>> {
    let result = run_result(&args, check_only, xlsx)?;
    if let Some(charts) = charts {
        write_charts(&result, charts)?;
    }
    print!(
        "{}",
        result.output_with(args.json, check_only, args.vega_lite)
    );
    if result.ok {
        return Ok(ExitCode::SUCCESS);
    }
    if !args.json {
        for f in &result.errors {
            eprintln!("error: {}", f.text());
        }
    }
    Ok(ExitCode::FAILURE)
}

/// The syntax that adds the chart `json` to the output: BEGIN CHART, a Statscraft extension.
fn chart_syntax(json: &str) -> String {
    format!("BEGIN CHART\n{}\nEND CHART.\n", json.trim())
}

/// `statscraft chart`: reads the JSON and runs it as BEGIN CHART, as `statscraft run` would.
fn add_chart(
    input: ChartFileArgs,
    xlsx: &XlsxArgs,
    charts: &ChartArgs,
) -> Result<ExitCode, Vec<Failure>> {
    let mut args = RunArgs {
        file: Some(input.file),
        text: None,
        session: input.session,
        lines: None,
        json: input.json,
        vega_lite: input.vega_lite,
        encoding: None,
    };
    args.text = Some(chart_syntax(&read_source(&args)?));
    args.file = None;
    run(args, false, xlsx, Some(charts))
}

/// Runs or checks the syntax `args` name in its session, or in a fresh one, and keeps the
/// session. `args.json` is not looked at: the caller chooses how to show the result.
fn run_result(
    args: &RunArgs,
    check_only: bool,
    xlsx: &XlsxArgs,
) -> Result<RunResult, Vec<Failure>> {
    let source = read_source(args)?;
    let lines = args.lines.as_deref().map(parse_lines).transpose()?;
    if args.session.as_deref() == Some(live::SESSION) {
        // the window reads relative file names from here: without it, nothing is sent
        let cwd = std::env::current_dir().map_err(|e| {
            let message = format!("cannot read the current folder: {e}");
            vec![Failure::plain("usage", message)]
        })?;
        // INSERT and INCLUDE in a syntax file start from its folder, as in a file session
        let file = args.file.as_deref().filter(|f| *f != "-");
        let syntax_dir = file.and_then(|f| cwd.join(f).parent().map(std::path::Path::to_path_buf));
        let request = Request {
            action: if check_only {
                Action::Check
            } else {
                Action::Run
            },
            source,
            lines,
            // the result comes back in the JSON form and is shown here
            json: true,
            cwd: Some(cwd),
            syntax_dir,
            ..Request::default()
        };
        return run_in_window(request, xlsx);
    }
    let mut session = match &args.session {
        Some(name) => open_session(name)?,
        None => Session::default(),
    };
    // INSERT and INCLUDE in a syntax file start from its folder
    let folder = args.file.as_deref().filter(|f| *f != "-");
    session.set_base_dir(
        folder.and_then(|f| std::path::Path::new(f).parent().map(|p| p.to_path_buf())),
    );
    // shortcut: check runs the commands on a copy (file writes skipped) instead of a separate
    // validation pass, so it costs as much as a run; add a validation pass if that gets slow.
    let ran = if check_only {
        session.check(&source, lines)
    } else {
        session.run(&source, lines)
    };
    // a run that stopped after some commands keeps their output; the session stays as it was
    let mut result = ran.or_else(|errors| session.stopped_result(errors))?;
    result.session = args.session.clone();
    // for the session a run is all or nothing: a failure above returned, and a run that
    // stopped (`ok` false) returns below, before anything of the session was saved
    let changed = std::mem::take(&mut result.saved);
    // only when a workbook is written: the plugins' look is for the workbook
    if !check_only && !xlsx.plugin.is_empty() && xlsx.xlsx.is_some() {
        let attributes = session.dataset().map(|d| d.attributes().to_vec());
        decorate(
            &mut result,
            &xlsx.plugin,
            &xlsx.plugin_template,
            &attributes.unwrap_or_default(),
        )?;
    }
    // before the session is saved, so a workbook that cannot be written leaves the session as it was
    write_workbook(&result, xlsx)?;
    if let (false, true, Some(name)) = (check_only, result.ok, &args.session) {
        let path = session_file(name)?;
        // also before: a run whose syntax cannot be kept changes nothing
        let trail = keep_trail(&path, &statscraft_engine::live::last_syntax(&session))
            .map_err(session_failure)?;
        result.trail = Some(trail.display().to_string());
        // output is not part of the engine's `saved` (that sets the undo point): a command that
        // made tables or ran an OUTPUT command may have changed the documents
        let output = result
            .commands
            .iter()
            .any(|c| c.document.is_some() || c.name.starts_with("OUTPUT"));
        if changed || (session.dataset().is_some() && !path.exists()) {
            save_session(&path, &session).map_err(session_failure)?;
            result.saved = true;
        } else if output {
            // only the output: the data file stays as it is, and `saved` stays false so a file
            // session reports what the window does (its output is never "saved" either)
            save_output(&path, &session).map_err(session_failure)?;
        }
    }
    Ok(result)
}

/// Has the window export its output as `args` say; a relative file starts in `cwd`. Returns
/// the file the window wrote.
fn export(args: ExportArgs, cwd: Option<PathBuf>) -> Result<String, Vec<Failure>> {
    let format = live::ExportFormat::choose(args.format.as_deref(), &args.file)?;
    let request = Request {
        action: Action::Export,
        path: Some(args.file),
        cwd,
        format: Some(format),
        one_sheet: args.one_sheet,
        selected: args.selected,
        hidden: args.hidden,
        ..Request::default()
    };
    let reply = live::send(&live::endpoint_file(), request)?;
    let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|e| {
        vec![Failure::plain(
            "session",
            format!("reply of the window: {e}"),
        )]
    })?;
    match reply["exported"].as_str() {
        Some(path) => Ok(path.to_string()),
        None => Err(vec![Failure::plain(
            "session",
            format!("reply of the window names no exported file: {reply}"),
        )]),
    }
}

/// Has the window take back its last change to the data. Returns the syntax of that run.
fn undo() -> Result<String, Vec<Failure>> {
    step(Action::Undo, "undone")
}

/// Has the window do again the run that the last undo took back. Returns its syntax.
fn redo() -> Result<String, Vec<Failure>> {
    step(Action::Redo, "redone")
}

/// Sends `action` to the window; its reply gives the syntax of the run under `key`.
fn step(action: Action, key: &str) -> Result<String, Vec<Failure>> {
    let request = Request {
        action,
        ..Request::default()
    };
    let reply = live::send(&live::endpoint_file(), request)?;
    let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|e| {
        vec![Failure::plain(
            "session",
            format!("reply of the window: {e}"),
        )]
    })?;
    match reply[key].as_str() {
        Some(syntax) => Ok(syntax.to_string()),
        None => Err(vec![Failure::plain(
            "session",
            format!("reply of the window names no {key} run: {reply}"),
        )]),
    }
}

/// What an output window of the window holds: its reply as sent, and read.
fn read_output(
    document: Option<String>,
) -> Result<(serde_json::Value, live::OutputContents), Vec<Failure>> {
    let request = Request {
        action: Action::ReadOutput,
        document,
        ..Request::default()
    };
    let reply = live::send(&live::endpoint_file(), request)?;
    let bad = |e: serde_json::Error| {
        vec![Failure::plain(
            "session",
            format!("reply of the window: {e}"),
        )]
    };
    let value: serde_json::Value = serde_json::from_str(&reply).map_err(bad)?;
    let contents = serde_json::from_value(value.clone()).map_err(bad)?;
    Ok((value, contents))
}

/// Sends a run or check to the window and writes the workbook from its reply.
fn run_in_window(request: Request, xlsx: &XlsxArgs) -> Result<RunResult, Vec<Failure>> {
    let check_only = request.action == Action::Check;
    // a run that stopped after some commands comes as a failure that holds their output
    let reply = live::send(&live::endpoint_file(), request).or_else(live::stopped_reply)?;
    let mut result: RunResult = serde_json::from_str(&reply).map_err(|e| {
        vec![Failure::plain(
            "session",
            format!("reply of the window: {e}"),
        )]
    })?;
    // as in a file session, with the settings the window's active data holds after the run;
    // a run without tables has nothing to read them for
    if !check_only && !xlsx.plugin.is_empty() && xlsx.xlsx.is_some() {
        let tables = result.commands.iter().any(|c| !c.tables.is_empty());
        let attributes = if tables {
            window_attributes()?
        } else {
            Vec::new()
        };
        decorate(
            &mut result,
            &xlsx.plugin,
            &xlsx.plugin_template,
            &attributes,
        )?;
    }
    write_workbook(&result, xlsx)?;
    Ok(result)
}

/// The data file attributes of the window's active dataset.
fn window_attributes() -> Result<Vec<(String, Vec<String>)>, Vec<Failure>> {
    let request = Request {
        action: Action::Describe,
        json: true,
        ..Request::default()
    };
    let reply = live::send(&live::endpoint_file(), request)?;
    let described: serde_json::Value = serde_json::from_str(&reply).map_err(|e| {
        vec![Failure::plain(
            "session",
            format!("reply of the window: {e}"),
        )]
    })?;
    let attributes = described["attributes"].as_object().into_iter().flatten();
    Ok(attributes
        .map(|(name, values)| {
            let values = values.as_array().into_iter().flatten();
            let values = values.filter_map(|v| v.as_str().map(str::to_string));
            (name.clone(), values.collect())
        })
        .collect())
}

/// Adds the syntax of a run to `syntax.sps` beside the session's data, so the session's folder
/// holds every step that built it. Returns the file.
fn keep_trail(data: &std::path::Path, syntax: &str) -> Result<PathBuf, String> {
    let file = std::path::absolute(data.with_file_name("syntax.sps")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(file.parent().expect("session path has a parent"))
        .map_err(|e| e.to_string())?;
    // a file grows over days, so its stamps carry the date
    let mut block = live::trail_block(&live::stamp(true), syntax);
    if std::fs::metadata(&file).is_ok_and(|m| m.len() > 0) {
        block.insert(0, '\n');
    }
    use std::io::Write;
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        .and_then(|mut f| f.write_all(block.as_bytes()))
        .map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(file)
}

/// Runs the plugins in their order on the run's custom tables, each with its settings from the
/// active data's attributes, and puts their merged answers on them; a plugin that fails fails
/// the run.
fn decorate(
    result: &mut RunResult,
    programs: &[PathBuf],
    template_files: &[PathBuf],
    attributes: &[(String, Vec<String>)],
) -> Result<(), Vec<Failure>> {
    use statscraft_engine::{plugin, plugin_template};
    let failed = |e: String| vec![Failure::plain("plugin", e)];
    let tables: Vec<(u64, &statscraft_engine::Table)> = result
        .commands
        .iter()
        .flat_map(|c| &c.tables)
        .enumerate()
        .map(|(i, t)| (i as u64, t))
        .collect();
    let mut answers = Vec::new();
    let descriptions = programs
        .iter()
        .map(|program| plugin::describe(program).map_err(failed))
        .collect::<Result<Vec<_>, _>>()?;
    let templates = plugin_template::load(template_files, &descriptions).map_err(failed)?;
    for (program, description) in programs.iter().zip(&descriptions) {
        // the template's values win over the data's, as an active template does in the window
        let template = templates.iter().find(|t| t.belongs_to(description));
        let attributes = plugin_template::with_template(description, attributes.to_vec(), template);
        let values = description.values(|name| {
            let mut found = attributes
                .iter()
                .filter(|(n, _)| n.eq_ignore_ascii_case(name));
            found.next()?.1.first().cloned()
        });
        let answer = plugin::decorate(program, &values, &tables).map_err(failed)?;
        plugin::merge(&mut answers, answer);
    }
    let mut all: Vec<&mut statscraft_engine::Table> = result
        .commands
        .iter_mut()
        .flat_map(|c| &mut c.tables)
        .collect();
    for (id, (decorations, style)) in answers {
        if let Some(table) = all.get_mut(id as usize) {
            table.set_decorations(decorations, style);
        }
    }
    Ok(())
}

/// Writes every table and chart of the run to the workbook `--xlsx` names, if any.
fn write_workbook(result: &RunResult, xlsx: &XlsxArgs) -> Result<(), Vec<Failure>> {
    let Some(path) = &xlsx.xlsx else {
        return Ok(());
    };
    use statscraft_export::Item;
    let mut commands: Vec<_> = (result.commands.iter())
        .map(|c| (c.tables.clone(), c.charts.clone()))
        .collect();
    if xlsx.xlsx_no_titles {
        for (tables, charts) in &mut commands {
            // the title still names the sheet, as the outline label
            for table in tables {
                let title = std::mem::take(&mut table.title);
                table.outline.get_or_insert(title);
            }
            for chart in charts {
                let title = std::mem::take(&mut chart.title);
                chart.outline.get_or_insert(title);
            }
        }
    }
    // a run that stopped: the tables of the commands before the error, then where it stopped
    let note = result.stop_note();
    let items = commands.iter().flat_map(|(tables, charts)| {
        let tables = tables.iter().map(Item::Table);
        tables.chain(charts.iter().map(Item::Chart))
    });
    let items = items.chain(note.as_ref().map(Item::Table));
    statscraft_export::write_xlsx(path, items, xlsx.xlsx_one_sheet)
        .map_err(|e| vec![Failure::plain("file", format!("{}: {e}", path.display()))])
}

/// Writes every chart of the run as a picture into the folder `--charts` names, if any, on light
/// paper. A kind that has no drawing yet is left out; its data table is in the output.
fn write_charts(result: &RunResult, args: &ChartArgs) -> Result<(), Vec<Failure>> {
    use statscraft_export::picture::{self, Paper};
    let Some(dir) = &args.charts else {
        return Ok(());
    };
    let failed = |path: &std::path::Path, e: &dyn std::fmt::Display| {
        vec![Failure::plain("file", format!("{}: {e}", path.display()))]
    };
    std::fs::create_dir_all(dir).map_err(|e| failed(dir, &e))?;
    let charts = result.commands.iter().flat_map(|c| &c.charts);
    for (n, chart) in charts.enumerate() {
        let name: String = chart
            .title
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join("-")
            .chars()
            .take(60)
            .collect();
        let bytes = match args.chart_format {
            ChartFormat::Svg => picture::chart_svg(chart, Paper::Light).map(|s| Ok(s.into_bytes())),
            ChartFormat::Png => picture::chart_png(chart, Paper::Light),
        };
        let extension = match args.chart_format {
            ChartFormat::Svg => "svg",
            ChartFormat::Png => "png",
        };
        let path = dir.join(format!("{:02}-{name}.{extension}", n + 1));
        if let Some(bytes) = bytes {
            let bytes = bytes.map_err(|e| failed(&path, &e))?;
            std::fs::write(&path, bytes).map_err(|e| failed(&path, &e))?;
        }
    }
    Ok(())
}
