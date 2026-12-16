//! `statscraft mcp` end to end: the real binary, spoken to in JSON-RPC over its standard input
//! and output, as an agent's client does.

use crate::common::{Workdir, fixture};
use serde_json::{Value, json};
use statscraft_engine::live;
use statscraft_engine::session::Session;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Client {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Client {
    /// Starts the server in `cwd`, with the home, data and runtime folders inside `dir`, and
    /// initializes the connection.
    fn start(dir: &Workdir, cwd: &Path) -> (Self, Value) {
        Self::start_with(dir, cwd, &[])
    }

    /// `start`, with more environment variables for the server.
    fn start_with(dir: &Workdir, cwd: &Path, env: &[(&str, &str)]) -> (Self, Value) {
        std::fs::create_dir_all(dir.0.join("home")).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_statscraft"))
            .arg("mcp")
            .envs(env.iter().copied())
            .current_dir(cwd)
            .env("HOME", dir.0.join("home"))
            .env("USERPROFILE", dir.0.join("home"))
            .env("XDG_DATA_HOME", dir.0.join("data"))
            .env("LOCALAPPDATA", dir.0.join("data"))
            .env("XDG_RUNTIME_DIR", dir.0.join("runtime"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut client = Self {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
            id: 0,
        };
        let init = client.request(
            "initialize",
            json!({
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1" }
            }),
        );
        client.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        (client, init)
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.input, "{message}").unwrap();
        self.input.flush().unwrap();
    }

    /// Sends a request and returns its result, skipping notifications. Every line on standard
    /// output must be a protocol message.
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let id = self.id;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let mut line = String::new();
            assert!(
                self.output.read_line(&mut line).unwrap() > 0,
                "server closed"
            );
            let message: Value = serde_json::from_str(&line)
                .unwrap_or_else(|e| panic!("not JSON-RPC on standard output ({e}): {line}"));
            assert_eq!(message["jsonrpc"], "2.0");
            if message["id"] == id {
                assert!(message["error"].is_null(), "{method}: {message}");
                return message["result"].clone();
            }
        }
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.request(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        )
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn text(result: &Value) -> &str {
    result["content"][0]["text"].as_str().unwrap()
}

#[test]
fn initialize_lists_the_tools_with_their_hints_and_the_prompt() {
    let dir = Workdir::new("list");
    let (mut client, init) = Client::start(&dir, &dir.0);
    assert_eq!(init["serverInfo"]["name"], "statscraft");
    assert!(init["instructions"].as_str().unwrap().contains("describe"));
    let tools = client.request("tools/list", json!({}))["tools"].clone();
    let tool = |name: &str| {
        tools
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == name)
            .unwrap_or_else(|| panic!("no tool {name}"))
            .clone()
    };
    for name in [
        "describe",
        "list_commands",
        "command_help",
        "check_syntax",
        "window_status",
        "list_syntax_windows",
        "read_syntax",
        "describe_plugin",
        "read_output",
        "check_plugin_update",
    ] {
        let t = tool(name);
        assert_eq!(t["annotations"]["readOnlyHint"], true, "{name}");
        assert!(
            t["title"].is_string() && t["description"].is_string(),
            "{name}"
        );
    }
    for (name, destructive) in [
        ("run_syntax", true),
        ("save_syntax", true),
        ("close_syntax", true),
        ("undo", true),
        ("redo", true),
        ("export_output", true),
        ("apply_plan", true),
        ("edit_syntax", false),
        ("new_syntax_window", false),
        ("open_syntax_file", false),
        ("add_chart", false),
    ] {
        let t = tool(name);
        assert_eq!(t["annotations"]["readOnlyHint"], false, "{name}");
        assert_eq!(t["annotations"]["destructiveHint"], destructive, "{name}");
    }
    let run = tool("run_syntax");
    let fields = run["inputSchema"]["properties"].as_object().unwrap();
    for field in [
        "syntax",
        "file",
        "lines",
        "session",
        "folder",
        "xlsx",
        "window",
        "xlsx_one_sheet",
        "plugins",
    ] {
        assert!(fields.contains_key(field), "run_syntax lacks {field}");
    }
    assert_eq!(
        tool("command_help")["inputSchema"]["required"],
        json!(["command"])
    );

    let prompts = client.request("prompts/list", json!({}));
    assert_eq!(prompts["prompts"][0]["name"], "analysis");
    let prompt = client.request("prompts/get", json!({ "name": "analysis" }));
    assert!(
        prompt["messages"][0]["content"]["text"]
            .as_str()
            .unwrap()
            .contains("check_syntax")
    );
}

#[test]
fn a_stopped_mcp_run_delivers_partial_output_and_keeps_export_errors_secondary() {
    let dir = Workdir::new("stopped-mcp");
    let (mut client, _) = Client::start(&dir, &dir.0);
    let result = client.call(
        "run_syntax",
        json!({
            "syntax": "ECHO 'before failure'.\nFREQUENCIES unknown.",
            "session": "stopped",
            "folder": dir.0,
            "xlsx": dir.0.join("missing/stopped.xlsx"),
        }),
    );
    assert_eq!(result["isError"], false, "{result}");
    let report = &result["structuredContent"];
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(report["commands"][0]["name"], "ECHO");
    assert_eq!(report["errors"][0]["command"], "FREQUENCIES");
    assert_eq!(report["errors"][1]["kind"], "file");
    assert!(text(&result).contains("before failure"));
}

#[test]
fn describe_help_check_and_runs_that_build_on_each_other() {
    let dir = Workdir::new("loop");
    let elsewhere = dir.0.join("client-folder");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let (mut client, _) = Client::start(&dir, &elsewhere);

    let described = client.call("describe", json!({ "file": fixture("survey_basic.sav") }));
    assert_eq!(described["isError"], false);
    assert_eq!(described["structuredContent"]["case_count"], 200);
    assert_eq!(described["structuredContent"]["variable_count"], 19);

    // the server's folder is not the client's, so a relative file would name another file
    let relative = client.call("describe", json!({ "file": "survey_basic.sav" }));
    assert_eq!(relative["isError"], true);
    assert!(
        text(&relative).contains("file must be an absolute path"),
        "{}",
        text(&relative)
    );

    let help = client.call("command_help", json!({ "command": "frequencies" }));
    assert!(text(&help).starts_with("FREQUENCIES: "), "{}", text(&help));
    let list = client.call("list_commands", json!({}));
    assert!(text(&list).contains("RECODE"));
    let unknown = client.call("command_help", json!({ "command": "NO SUCH" }));
    assert_eq!(unknown["isError"], true);

    // a check runs on a copy: nothing is written, not even the session
    let check = client.call(
        "check_syntax",
        json!({
            "syntax": format!("GET FILE='{}'.\nSAVE OUTFILE='copy.sav'.", fixture("survey_basic.sav")),
            "session": "t1",
            "folder": dir.0.to_str().unwrap(),
        }),
    );
    assert_eq!(check["structuredContent"]["ok"], true, "{check}");
    assert!(!dir.0.join("copy.sav").exists());
    // the server's per-user folder: Statscraft under LOCALAPPDATA, statscraft under XDG_DATA_HOME
    let name = if cfg!(windows) {
        "Statscraft"
    } else {
        "statscraft"
    };
    let sessions = dir.0.join("data").join(name).join("sessions");
    assert!(!sessions.join("t1").exists());

    let syntax = format!(
        "GET FILE='{}'.\nRECODE age (LO THRU 34=1) (ELSE=2) INTO young.\nFREQUENCIES young.",
        fixture("survey_basic.sav")
    );
    let first = client.call("run_syntax", json!({ "syntax": syntax, "session": "t1" }));
    assert_eq!(first["isError"], false);
    let result = &first["structuredContent"];
    assert_eq!(result["ok"], true, "{first}");
    assert_eq!(result["session"], "t1");
    assert_eq!(result["saved"], true);
    assert_eq!(result["dataset"], json!([200, 20]));
    assert!(text(&first).starts_with("ok: true\n"));
    // the session's folder keeps the syntax of every run that worked
    let trail = sessions.join("t1").join("syntax.sps");
    assert_eq!(result["trail"], trail.to_str().unwrap());
    assert!(text(&first).contains(&format!("syntax kept in: {}\n", trail.display())));
    assert!(text(&first).contains("### "), "tables as Markdown");

    let data = statscraft_data::Dataset::read_sav(fixture("survey_basic.sav")).unwrap();
    let ages = data.variable("age").unwrap().numeric().unwrap();
    let young = ages.iter().filter(|a| a.is_some_and(|a| a <= 34.0)).count();

    // the second call builds on the session the first one kept
    let second = client.call(
        "run_syntax",
        json!({ "syntax": "FREQUENCIES VARIABLES=young.", "session": "t1" }),
    );
    let result = &second["structuredContent"];
    assert_eq!(result["ok"], true, "{second}");
    assert_eq!(result["saved"], false);
    let table = result["commands"][0]["tables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["title"] == "young")
        .unwrap();
    let frequency = table["columns"]
        .as_array()
        .unwrap()
        .iter()
        .position(|c| c == "Frequency")
        .unwrap();
    let counts: Vec<&Value> = table["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| &row[frequency])
        .collect();
    assert_eq!(
        counts,
        [
            &json!(young as f64),
            &json!((200 - young) as f64),
            &json!(200.0)
        ]
    );

    // sessions live in the user's data folder, not in the folder the client started us in
    assert!(sessions.join("t1/data.zsav").exists());
    assert!(!elsewhere.join(".statscraft").exists());

    // a syntax error is a normal result the agent reads and fixes
    let error = client.call(
        "run_syntax",
        json!({ "syntax": "FREQUENCIS young.", "session": "t1" }),
    );
    assert_eq!(error["isError"], false);
    let result = &error["structuredContent"];
    assert_eq!(result["ok"], false);
    assert_eq!(result["errors"][0]["kind"], "syntax");
    assert_eq!(result["errors"][0]["line"], 1);
    assert_eq!(result["errors"][0]["column"], 1);
    assert!(text(&error).contains("line 1, column 1"));
    let kept = std::fs::read_to_string(&trail).unwrap();
    assert!(
        kept.starts_with("* Agent 20") && kept.contains(&syntax),
        "{kept}"
    );
    assert!(
        kept.ends_with(".\nFREQUENCIES VARIABLES=young.\n"),
        "{kept}"
    );
    assert!(
        !kept.contains("FREQUENCIS"),
        "a failed run leaves no syntax"
    );

    // bad arguments are a failure of the tool
    let relative = client.call("run_syntax", json!({ "file": "job.sps" }));
    assert_eq!(relative["isError"], true);
    let both = client.call(
        "check_syntax",
        json!({ "syntax": "SHOW.", "file": "/job.sps" }),
    );
    assert_eq!(both["isError"], true);
}

#[test]
fn a_syntax_file_by_lines_and_a_workbook() {
    let dir = Workdir::new("file");
    let job = dir.0.join("job.sps");
    let syntax = format!(
        "GET FILE='{}'.\nCOMPUTE older = age + 10.\nDESCRIPTIVES older.\n",
        fixture("survey_basic.sav")
    );
    std::fs::write(&job, syntax).unwrap();
    let (mut client, _) = Client::start(&dir, &dir.0);
    let file = job.to_str().unwrap();
    let first = client.call(
        "run_syntax",
        json!({ "file": file, "lines": "1-2", "session": "f" }),
    );
    assert_eq!(first["structuredContent"]["dataset"], json!([200, 20]));
    let second = client.call(
        "run_syntax",
        json!({ "file": file, "lines": "3-3", "session": "f", "xlsx": "tables.xlsx", "folder": dir.0.to_str().unwrap() }),
    );
    assert_eq!(
        second["structuredContent"]["commands"][0]["name"],
        "DESCRIPTIVES"
    );
    assert!(dir.0.join("tables.xlsx").exists());
    let plain = client.call(
        "run_syntax",
        json!({ "file": file, "lines": "3-3", "session": "f", "xlsx": "plain.xlsx",
            "xlsx_no_titles": true, "folder": dir.0.to_str().unwrap() }),
    );
    assert_eq!(plain["structuredContent"]["ok"], true, "{plain}");
    // the title is in the cells of the first workbook only
    let cells = |name: &str| {
        let file = std::fs::File::open(dir.0.join(name)).unwrap();
        let mut zip = zip::ZipArchive::new(file).unwrap();
        let mut text = String::new();
        for part in ["xl/worksheets/sheet1.xml", "xl/sharedStrings.xml"] {
            if let Ok(mut part) = zip.by_name(part) {
                std::io::Read::read_to_string(&mut part, &mut text).unwrap();
            }
        }
        text
    };
    assert!(cells("tables.xlsx").contains("Descriptive Statistics"));
    assert!(!cells("plain.xlsx").contains("Descriptive Statistics"));
    let described = client.call("describe", json!({ "session": "f" }));
    assert_eq!(described["structuredContent"]["variable_count"], 20);
}

/// run_syntax reads a file in a named encoding and writes the run's charts as pictures, as
/// the command line's --encoding and --charts do.
#[test]
fn a_run_reads_a_legacy_file_and_writes_chart_pictures() {
    let dir = Workdir::new("encoding-charts");
    // "\u{160}oti" in Windows-1257, where 0xD0 is S with caron; not valid UTF-8
    let mut bytes = format!("GET FILE='{}'.\n", fixture("survey_basic.sav")).into_bytes();
    bytes.extend_from_slice(b"VARIABLE LABELS age '\xD0oti'.\nGRAPH /BAR=COUNT BY gender.\n");
    std::fs::write(dir.0.join("legacy.sps"), &bytes).unwrap();
    let (mut client, _) = Client::start(&dir, &dir.0);
    let run = client.call(
        "run_syntax",
        json!({ "file": dir.0.join("legacy.sps").to_str().unwrap(), "encoding": "windows-1257",
            "session": "e", "folder": dir.0.to_str().unwrap(), "charts": "pictures",
            "chart_format": "png" }),
    );
    assert_eq!(run["structuredContent"]["ok"], true, "{run}");
    let described = client.call("describe", json!({ "session": "e" }));
    let variables = described["structuredContent"]["variables"]
        .as_array()
        .unwrap();
    let age = variables.iter().find(|v| v["name"] == "age").unwrap();
    assert_eq!(age["label"], "\u{160}oti", "{described}");
    let pictures: Vec<_> = std::fs::read_dir(dir.0.join("pictures"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert!(
        pictures.len() == 1 && pictures[0].starts_with("01-") && pictures[0].ends_with(".png"),
        "{pictures:?}"
    );
}

/// The comments of a workbook's first sheet, or empty when it has none.
#[cfg(unix)]
fn workbook_comments(path: &Path) -> String {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut text = String::new();
    if let Ok(mut file) = zip.by_name("xl/comments1.xml") {
        std::io::Read::read_to_string(&mut file, &mut text).unwrap();
    }
    text
}

/// An agent decorates the workbook of a file session with a plugin, and turns its comments off
/// with the attribute describe_plugin names.
#[cfg(unix)]
#[test]
fn a_plugin_decorates_the_workbook_of_a_run() {
    use std::os::unix::fs::PermissionsExt;
    let dir = Workdir::new("plugin");
    // a made-up plugin: one comment on the first table's first cell, while its setting is on
    let plugin = dir.0.join("note-plugin");
    std::fs::write(
        &plugin,
        r#"#!/bin/sh
if [ "$1" = --describe ]; then
  echo '{"name": "Note", "version": "1.0.0", "protocol": 1, "settings": [{"key": "comments", "label": "Comments", "kind": "bool", "default": true}]}'
  exit 0
fi
case "$(cat)" in
  *'"comments":true'*) echo '{"tables": [{"id": 0, "cells": [{"row": 0, "col": 1, "comment": "made by the plugin"}]}]}';;
  *) echo '{"tables": []}';;
esac
"#,
    )
    .unwrap();
    std::fs::set_permissions(&plugin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let plugin = plugin.to_str().unwrap();
    let (mut client, _) = Client::start(&dir, &dir.0);
    let described = client.call("describe_plugin", json!({ "program": plugin }));
    let attribute = &described["structuredContent"]["settings"][0]["attribute"];
    assert_eq!(attribute, "plugin_note_comments", "{described}");
    let folder = dir.0.to_str().unwrap();
    let data = "DATA LIST LIST /answer group (2F1).\nBEGIN DATA\n1 1\n2 1\n1 2\n2 2\nEND DATA.\n";
    let tables = "CTABLES /TABLE answer [C] [COUNT] BY group [C].";
    let run = |client: &mut Client, syntax: String, file: &str| {
        let arguments = json!({ "syntax": syntax, "session": "p", "folder": folder,
            "xlsx": file, "xlsx_one_sheet": true, "plugins": [plugin] });
        client.call("run_syntax", arguments)
    };
    let on = run(&mut client, format!("{data}{tables}"), "on.xlsx");
    assert_eq!(on["structuredContent"]["ok"], true, "{on}");
    assert!(workbook_comments(&dir.0.join("on.xlsx")).contains("made by the plugin"));
    let off = format!("DATAFILE ATTRIBUTE ATTRIBUTE=plugin_note_comments('No').\n{tables}");
    let off = run(&mut client, off, "off.xlsx");
    assert_eq!(off["structuredContent"]["ok"], true, "{off}");
    assert!(workbook_comments(&dir.0.join("off.xlsx")).is_empty());
    // a design template file lies over the data: its setting turns the comments off with no
    // attribute on the data, and the CLI flag does the same
    let template = dir.0.join("quiet.txt");
    std::fs::write(
        &template,
        "* made in the window\nplugin-template Note\tQuiet\tplugin_note_comments\tNo\n",
    )
    .unwrap();
    let template = template.to_str().unwrap();
    let quiet = client.call(
        "run_syntax",
        json!({ "syntax": tables, "session": "p", "folder": folder, "xlsx": "quiet.xlsx",
            "plugins": [plugin], "plugin_templates": [template] }),
    );
    assert_eq!(quiet["structuredContent"]["ok"], true, "{quiet}");
    assert!(workbook_comments(&dir.0.join("quiet.xlsx")).is_empty());
    let both = format!("{data}{tables}");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_statscraft"))
        .current_dir(&dir.0)
        .args([
            "run",
            "--xlsx",
            "quiet-cli.xlsx",
            "--plugin",
            plugin,
            "--plugin-template",
            template,
            "-e",
            &both,
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(workbook_comments(&dir.0.join("quiet-cli.xlsx")).is_empty());
    // a template for another plugin, and one without plugins, are refused
    let other = dir.0.join("other.txt");
    std::fs::write(&other, "plugin-template Heat\tQuiet\tplugin_heat_low\t1\n").unwrap();
    let wrong = client.call(
        "run_syntax",
        json!({ "syntax": tables, "session": "p", "folder": folder, "xlsx": "w.xlsx",
            "plugins": [plugin], "plugin_templates": [other.to_str().unwrap()] }),
    );
    assert!(text(&wrong).contains("is for the plugin Heat"), "{wrong}");
    let bare = client.call(
        "run_syntax",
        json!({ "syntax": tables, "session": "p", "plugin_templates": [template] }),
    );
    assert!(text(&bare).contains("give plugins too"), "{bare}");
    // plugins are for the workbook
    let alone = client.call(
        "run_syntax",
        json!({ "syntax": tables, "session": "p", "plugins": [plugin] }),
    );
    assert!(text(&alone).contains("give xlsx too"), "{alone}");
    // this plugin offers no updates
    let check = client.call("check_plugin_update", json!({ "program": plugin }));
    assert_eq!(check["isError"], true, "{check}");
    assert!(text(&check).contains("does not offer updates"), "{check}");

    // the open window: the same plugin, with the setting its active data holds after the run
    let mut desk = live::Desk::default();
    let _window = live::serve(dir.endpoint(), move |request| desk.answer(&request)).unwrap();
    let windowed = |client: &mut Client, syntax: String, file: &str| {
        let arguments =
            json!({ "syntax": syntax, "folder": folder, "xlsx": file, "plugins": [plugin] });
        client.call("run_syntax", arguments)
    };
    let on = windowed(&mut client, format!("{data}{tables}"), "window-on.xlsx");
    assert_eq!(
        on["structuredContent"]["trail"], "syntax window Agent",
        "{on}"
    );
    assert!(workbook_comments(&dir.0.join("window-on.xlsx")).contains("made by the plugin"));
    let off = format!("DATAFILE ATTRIBUTE ATTRIBUTE=plugin_note_comments('No').\n{tables}");
    let off = windowed(&mut client, off, "window-off.xlsx");
    assert_eq!(off["structuredContent"]["ok"], true, "{off}");
    assert!(workbook_comments(&dir.0.join("window-off.xlsx")).is_empty());
    let quiet = client.call(
        "run_syntax",
        json!({ "syntax": tables, "folder": folder, "xlsx": "window-quiet.xlsx",
            "plugins": [plugin], "plugin_templates": [template] }),
    );
    assert_eq!(quiet["structuredContent"]["ok"], true, "{quiet}");
    assert!(workbook_comments(&dir.0.join("window-quiet.xlsx")).is_empty());
}

#[test]
fn without_a_session_calls_go_to_the_window_when_one_is_open() {
    let dir = Workdir::new("window");
    let (mut client, _) = Client::start(&dir, &dir.0);
    let status = client.call("window_status", json!({}));
    assert_eq!(status["structuredContent"]["running"], false);
    let run = client.call("run_syntax", json!({ "syntax": "SET SEED=7." }));
    assert_eq!(run["structuredContent"]["session"], "work");

    let mut session = Session::default();
    let _window = live::serve(dir.endpoint(), move |request| {
        live::answer(&mut session, &request)
    })
    .unwrap();
    let syntax = format!("GET FILE='{}'.", fixture("survey_basic.sav"));
    let run = client.call("run_syntax", json!({ "syntax": syntax }));
    assert_eq!(run["structuredContent"]["session"], "gui", "{run}");
    let status = client.call("window_status", json!({}));
    assert_eq!(status["structuredContent"]["running"], true);
    assert_eq!(status["structuredContent"]["window"]["case_count"], 200);
    let described = client.call("describe", json!({}));
    assert_eq!(described["structuredContent"]["case_count"], 200);
}

/// What the window was asked to export: action, file, format, one sheet, selected, hidden.
type Asked = (
    live::Action,
    PathBuf,
    Option<live::ExportFormat>,
    bool,
    bool,
    bool,
);

/// The window's half of an export: records what it was asked and writes nothing; a file named
/// refused.pdf gets the window's error.
fn export_window(endpoint: PathBuf) -> (live::Server, std::sync::mpsc::Receiver<Asked>) {
    let (sender, asked) = std::sync::mpsc::channel();
    let server = live::serve(endpoint, move |request| {
        let path = request.export_path()?;
        let r = &request;
        let seen = (
            r.action,
            path.clone(),
            r.format,
            r.one_sheet,
            r.selected,
            r.hidden,
        );
        sender.send(seen).unwrap();
        if path.ends_with("refused.pdf") {
            let message = "the output window has no output to export";
            return Err(vec![statscraft_engine::session::Failure::plain(
                "window", message,
            )]);
        }
        live::exported(&path)
    })
    .unwrap();
    (server, asked)
}

#[test]
fn export_output_asks_the_window_for_its_file_export() {
    let dir = Workdir::new("export");
    let (mut client, _) = Client::start(&dir, &dir.0);
    let none = client.call("export_output", json!({ "path": dir.0.join("t.xlsx") }));
    assert_eq!(none["isError"], true);
    assert!(
        text(&none).contains("no Statscraft window is running"),
        "{none}"
    );

    let (_window, asked) = export_window(dir.endpoint());
    let folder = dir.0.to_string_lossy();
    let done = client.call(
        "export_output",
        json!({ "path": "tables.htm", "folder": folder, "selected": true, "hidden": true }),
    );
    let path = dir.0.join("tables.htm");
    let shown = path.to_string_lossy();
    assert_eq!(
        done["structuredContent"]["exported"],
        shown.as_ref(),
        "{done}"
    );
    assert_eq!(text(&done), format!("output exported to {shown}"));
    let html = Some(live::ExportFormat::Html);
    let want = (live::Action::Export, path, html, false, true, true);
    assert_eq!(asked.recv().unwrap(), want);
    let pdf = dir.0.join("out.bin");
    let named = json!({ "path": pdf, "format": "pdf", "one_sheet": true });
    assert_eq!(client.call("export_output", named)["isError"], false);
    let want = (
        live::Action::Export,
        pdf,
        Some(live::ExportFormat::Pdf),
        true,
        false,
        false,
    );
    assert_eq!(asked.recv().unwrap(), want);
    // no format to be had, or a relative path without a folder: the window refuses or nothing is sent
    let bad = client.call("export_output", json!({ "path": dir.0.join("notes.txt") }));
    assert!(text(&bad).contains("give the format"), "{bad}");
    let relative = client.call("export_output", json!({ "path": "t.xlsx" }));
    assert!(
        text(&relative).contains("not an absolute path"),
        "{relative}"
    );
    // the window's refusal reaches the agent
    let refused = client.call(
        "export_output",
        json!({ "path": dir.0.join("refused.pdf") }),
    );
    assert_eq!(refused["isError"], true);
    assert!(text(&refused).contains("no output to export"), "{refused}");
    assert_eq!(asked.recv().unwrap().1, dir.0.join("refused.pdf"));
    assert!(asked.try_recv().is_err());
}

#[test]
fn read_output_gives_the_window_output_as_json_and_text() {
    let dir = Workdir::new("read-output");
    let (mut client, _) = Client::start(&dir, &dir.0);
    let none = client.call("read_output", json!({}));
    assert_eq!(none["isError"], true);
    assert!(
        text(&none).contains("no Statscraft window is running"),
        "{none}"
    );

    let syntax = "DATA LIST FREE /x.\nBEGIN DATA\n1 2 2\nEND DATA.\nFREQUENCIES x.";
    let run = Session::default().run(syntax, None).unwrap();
    let contents = live::OutputContents {
        document: "Results".into(),
        shows: live::OutputShows {
            headings: false,
            titles: true,
            tables: true,
            notes: true,
            charts: true,
        },
        commands: vec![live::OutputCommand {
            id: 1,
            heading: "FREQUENCIES".into(),
            hidden: false,
            items: vec![live::OutputItem {
                id: 2,
                hidden: true,
                selected: true,
                table: Some(run.commands.last().unwrap().tables[0].clone()),
                chart: None,
            }],
        }],
    };
    let sent = contents.clone();
    let (sender, asked) = std::sync::mpsc::channel();
    let _window = live::serve(dir.endpoint(), move |request| {
        let document = request.document.clone();
        sender.send((request.action, document.clone())).unwrap();
        match document {
            Some(name) if name != "Results" => {
                Err(vec![statscraft_engine::session::Failure::plain(
                    "window",
                    format!("no output document {name}; open: Results"),
                )])
            }
            _ => sent.reply(),
        }
    })
    .unwrap();
    let read = client.call("read_output", json!({}));
    assert_eq!(read["isError"], false, "{read}");
    assert_eq!(
        read["structuredContent"],
        serde_json::to_value(&contents).unwrap()
    );
    assert_eq!(text(&read), contents.text());
    assert!(
        text(&read).starts_with("output document Results: 1 commands, 1 tables, 0 charts"),
        "{read}"
    );
    assert!(text(&read).contains(" (hidden, selected)\n"), "{read}");
    assert_eq!(asked.recv().unwrap(), (live::Action::ReadOutput, None));
    let named = client.call("read_output", json!({ "document": "Results" }));
    assert_eq!(named["isError"], false, "{named}");
    let want = (live::Action::ReadOutput, Some("Results".to_string()));
    assert_eq!(asked.recv().unwrap(), want);
    // the window's refusal reaches the agent
    let refused = client.call("read_output", json!({ "document": "Draft" }));
    assert_eq!(refused["isError"], true);
    assert!(
        text(&refused).contains("no output document Draft; open: Results"),
        "{refused}"
    );
    assert_eq!(asked.recv().unwrap().1.as_deref(), Some("Draft"));
    assert!(asked.try_recv().is_err());
}

#[test]
fn syntax_windows_are_read_edited_run_and_saved_and_runs_leave_their_syntax() {
    let dir = Workdir::new("syntax");
    let (mut client, _) = Client::start(&dir, &dir.0);
    // without a window the syntax window tools say so
    let none = client.call("list_syntax_windows", json!({}));
    assert_eq!(none["isError"], true);
    assert!(
        text(&none).contains("no Statscraft window is running"),
        "{none}"
    );

    let mut desk = live::Desk::default();
    let _window = live::serve(dir.endpoint(), move |request| desk.answer(&request)).unwrap();
    let get = format!("GET FILE='{}'.", fixture("survey_basic.sav"));
    let run = client.call("run_syntax", json!({ "syntax": get }));
    assert_eq!(
        run["structuredContent"]["trail"], "syntax window Agent",
        "{run}"
    );
    assert!(text(&run).contains("syntax kept in: syntax window Agent\n"));
    let failed = client.call("run_syntax", json!({ "syntax": "FREQUENCIS age." }));
    assert_eq!(failed["structuredContent"]["ok"], false);
    let agent = client.call("read_syntax", json!({ "window": "Agent" }));
    let shown = text(&agent);
    assert!(
        shown.starts_with("Agent (id 1, 2 lines, unsaved changes)\n1  * Agent "),
        "{shown}"
    );
    assert!(shown.ends_with(&format!("\n2  {get}\n")), "{shown}");

    // the person's syntax: a window with a mistake in line 2
    let mine = "COMPUTE older = age + 10.\nFREQUENCIES olderr.\nDESCRIPTIVES age.\n";
    let new = client.call("new_syntax_window", json!({ "name": "Ages", "text": mine }));
    assert_eq!(new["structuredContent"]["window"]["id"], 2, "{new}");
    let list = client.call("list_syntax_windows", json!({}));
    let windows = &list["structuredContent"]["windows"];
    assert_eq!(windows[0]["agent"], true);
    assert_eq!(windows[1]["name"], "Ages");
    assert_eq!(windows[1]["lines"], 3);
    assert_eq!(windows[1]["unsaved"], true);
    let fixed = client.call(
        "edit_syntax",
        json!({ "window": "ages", "mode": "replace", "lines": "2-2", "text": "FREQUENCIES older." }),
    );
    assert_eq!(
        fixed["structuredContent"]["lines"],
        json!([2, 2]),
        "{fixed}"
    );
    let added = client.call(
        "edit_syntax",
        json!({ "window": "2", "mode": "append", "text": "MEANS age." }),
    );
    assert_eq!(added["structuredContent"]["lines"], json!([4, 4]));
    let bad = client.call(
        "edit_syntax",
        json!({ "window": "2", "mode": "replace", "lines": "9-9", "text": "x" }),
    );
    assert_eq!(bad["isError"], true);

    // run lines 1-2 from the window: its text is the record, so the Agent window stays as it was
    let ran = client.call("run_syntax", json!({ "window": "Ages", "lines": "1-2" }));
    let result = &ran["structuredContent"];
    assert_eq!(result["ok"], true, "{ran}");
    assert_eq!(result["trail"], "syntax window Ages");
    let names: Vec<&Value> = result["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| &c["name"])
        .collect();
    assert_eq!(names, [&json!("COMPUTE"), &json!("FREQUENCIES")]);
    let agent = client.call("read_syntax", json!({ "window": "1" }));
    assert_eq!(agent["structuredContent"]["window"]["lines"], 2);
    let both = client.call("run_syntax", json!({ "window": "Ages", "syntax": "SHOW." }));
    assert_eq!(both["isError"], true);

    // save: a new path, then never over another file unless told
    let own = dir.0.join("ages.sps");
    let other = dir.0.join("other.sps");
    std::fs::write(&other, "* not mine.\n").unwrap();
    let refused = client.call("save_syntax", json!({ "window": "Ages", "path": other }));
    assert_eq!(refused["isError"], true);
    assert!(text(&refused).contains("overwrite"), "{refused}");
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "* not mine.\n");
    let saved = client.call("save_syntax", json!({ "window": "Ages", "path": own }));
    assert_eq!(
        saved["structuredContent"]["window"]["name"], "ages.sps",
        "{saved}"
    );
    assert_eq!(
        std::fs::read_to_string(&own).unwrap(),
        "COMPUTE older = age + 10.\nFREQUENCIES older.\nDESCRIPTIVES age.\nMEANS age.\n"
    );
    let relative = client.call("save_syntax", json!({ "window": "Ages", "path": "a.sps" }));
    assert_eq!(relative["isError"], true);

    // open a file: a new window, and the same window when it is open already
    let opened = client.call("open_syntax_file", json!({ "path": other }));
    assert_eq!(opened["structuredContent"]["window"]["name"], "other.sps");
    assert_eq!(opened["structuredContent"]["window"]["unsaved"], false);
    let again = client.call("open_syntax_file", json!({ "path": own }));
    assert_eq!(again["structuredContent"]["window"]["id"], 2);
    let replaced = client.call(
        "save_syntax",
        json!({ "window": "Ages", "path": other, "overwrite": true }),
    );
    assert_eq!(replaced["isError"], true, "another window holds that file");

    // close: unsaved text only with discard; the closed window is gone from the list
    client.call(
        "edit_syntax",
        json!({ "window": "2", "mode": "append", "text": "SHOW." }),
    );
    let kept = client.call("close_syntax", json!({ "window": "2" }));
    assert_eq!(kept["isError"], true);
    assert!(text(&kept).contains("discard"), "{kept}");
    let closed = client.call("close_syntax", json!({ "window": "2", "discard": true }));
    assert_eq!(
        closed["structuredContent"]["closed"]["name"], "ages.sps",
        "{closed}"
    );
    let saved_one = client.call("close_syntax", json!({ "window": "other.sps" }));
    assert_eq!(saved_one["isError"], false, "{saved_one}");
    let list = client.call("list_syntax_windows", json!({}));
    let names: Vec<&Value> = list["structuredContent"]["windows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| &w["name"])
        .collect();
    assert_eq!(names, [&json!("Agent")]);
    assert_eq!(
        client.call("close_syntax", json!({ "window": "2" }))["isError"],
        true
    );

    // undo takes back the window's run of lines 1-2, the last that changed the data
    let undone = client.call("undo", json!({}));
    let syntax = undone["structuredContent"]["undone"]
        .as_str()
        .unwrap_or_default();
    assert!(syntax.starts_with("COMPUTE older = age + 10."), "{undone}");
    assert!(
        text(&undone).starts_with("undone:\nCOMPUTE older"),
        "{undone}"
    );
    // redo does it again, once; a second redo has nothing left
    let redone = client.call("redo", json!({}));
    let syntax = redone["structuredContent"]["redone"]
        .as_str()
        .unwrap_or_default();
    assert!(syntax.starts_with("COMPUTE older = age + 10."), "{redone}");
    assert!(
        text(&redone).starts_with("redone:\nCOMPUTE older"),
        "{redone}"
    );
    let none = client.call("redo", json!({}));
    assert_eq!(none["isError"], true, "{none}");
    assert!(text(&none).contains("nothing to redo"), "{none}");
    // each undo goes one change further back, until none is left
    let mut undone = 0;
    let again = loop {
        let reply = client.call("undo", json!({}));
        if reply["isError"] == true {
            break reply;
        }
        undone += 1;
        assert!(undone < 12, "undo never ran out");
    };
    assert!(undone >= 2, "{undone}");
    assert!(text(&again).contains("nothing to undo"), "{again}");
}

#[test]
fn add_chart_puts_an_agents_chart_in_the_window_output_and_refuses_a_bad_one() {
    let dir = Workdir::new("chart");
    let (mut client, _) = Client::start(&dir, &dir.0);
    let tools = client.request("tools/list", json!({}))["tools"].clone();
    let add = tools
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "add_chart")
        .unwrap()
        .clone();
    assert_eq!(add["inputSchema"]["required"], json!(["chart"]));

    // a file session: the chart comes back checked, and its syntax is kept
    let spec = json!({
        "mark": "bar",
        "title": "Tickets by line",
        "data": {"values": [{"line": "Blue", "tickets": 120}, {"line": "Red", "tickets": 95}]},
        "encoding": {
            "x": {"field": "line", "type": "nominal"},
            "y": {"field": "tickets", "type": "quantitative"}
        }
    });
    let filed = client.call("add_chart", json!({ "chart": spec, "session": "c" }));
    let result = &filed["structuredContent"];
    assert_eq!(result["ok"], true, "{filed}");
    assert_eq!(
        result["commands"][0]["charts"][0]["title"],
        "Tickets by line"
    );
    assert!(result["trail"].as_str().unwrap().ends_with("syntax.sps"));
    assert!(
        text(&filed).starts_with("chart added to output document Document1\nok: true\n"),
        "{}",
        text(&filed)
    );

    // the open window: the chart joins its designated output document
    let mut desk = live::Desk::default();
    let _window = live::serve(dir.endpoint(), move |request| desk.answer(&request)).unwrap();
    let chart = result["commands"][0]["charts"][0].clone();
    let added = client.call("add_chart", json!({ "chart": chart }));
    let result = &added["structuredContent"];
    assert_eq!(result["session"], "gui", "{added}");
    assert_eq!(result["commands"][0]["document"], "Document1");
    assert_eq!(result["trail"], "syntax window Agent");
    assert_eq!(result["commands"][0]["charts"][0], chart);
    let described = client.call("describe", json!({}));
    let state = &described["structuredContent"];
    assert_eq!(
        state["session"]["output_documents"][0]["tables"], 1,
        "{described}"
    );
    let agent = client.call("read_syntax", json!({ "window": "Agent" }));
    assert!(text(&agent).contains("BEGIN CHART"), "{}", text(&agent));

    // a chart that cannot be drawn is an error to fix, and changes nothing
    let bad = client.call(
        "add_chart",
        json!({ "chart": { "mark": "bar", "data": {"values": [{"a": "x", "b": 1}]},
            "encoding": {"x": {"field": "a", "type": "nominal"},
                         "y": {"field": "b", "type": "quantitative", "aggregate": "sum"}}} }),
    );
    assert_eq!(bad["isError"], false);
    let errors = &bad["structuredContent"]["errors"];
    assert_eq!(errors[0]["kind"], "run", "{bad}");
    assert!(
        errors[0]["message"]
            .as_str()
            .unwrap()
            .contains("aggregate in encoding y is not supported"),
        "{bad}"
    );
    let described = client.call("describe", json!({}));
    let documents = &described["structuredContent"]["session"]["output_documents"];
    assert_eq!(documents[0]["tables"], 1);
}

/// The Claude Code plugin keeps users on its version until it changes, so it moves with every
/// release.
#[test]
fn the_plugin_version_is_the_release_version() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../plugins/statscraft/.claude-plugin/plugin.json"
    );
    let plugin: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(
        plugin["version"],
        env!("CARGO_PKG_VERSION"),
        "set the same version in {path}"
    );
}

#[test]
fn an_agent_inside_wsl_gives_linux_paths_to_a_windows_server() {
    use statscraft_connect::windows_to_linux;
    let dir = Workdir::new("wsl");
    let (mut client, _) = Client::start_with(&dir, &dir.0, &[("STATSCRAFT_WSL_DISTRO", "Ubuntu")]);
    let status = client.call("window_status", json!({}));
    let windows = cfg!(windows);
    assert_eq!(
        status["structuredContent"]["platform"],
        std::env::consts::OS
    );
    assert_eq!(
        status["structuredContent"]["wsl_distro"],
        if windows {
            json!("Ubuntu")
        } else {
            Value::Null
        }
    );
    if !windows {
        // only a Windows server translates paths
        return;
    }
    let linux = |p: &str| windows_to_linux(p);
    let data = fixture("survey_basic.sav");
    let described = client.call("describe", json!({ "file": linux(&data) }));
    assert_eq!(
        described["structuredContent"]["case_count"], 200,
        "{described}"
    );
    // inside the syntax the Windows path, as the server reads it
    let run = client.call(
        "run_syntax",
        json!({
            "syntax": format!("GET FILE='{data}'.\nDESCRIPTIVES age.\n"),
            "session": "w",
            "folder": linux(dir.0.to_str().unwrap()),
            "xlsx": "tables.xlsx",
        }),
    );
    let result = &run["structuredContent"];
    assert_eq!(result["ok"], true, "{run}");
    assert!(dir.0.join("tables.xlsx").exists());
    let xlsx = result["xlsx_wsl"].as_str().unwrap();
    assert!(
        xlsx.starts_with("/mnt/") && xlsx.ends_with("/tables.xlsx"),
        "{xlsx}"
    );
    assert!(
        result["trail_wsl"].as_str().unwrap().starts_with("/mnt/"),
        "{run}"
    );
    assert!(text(&run).contains("(in WSL: /mnt/"), "{}", text(&run));
}

/// apply_plan previews a plan without writing, applies it in place with one audit row, and
/// gives a frontend error its stable code and position.
#[test]
fn apply_plan_previews_then_applies_in_place_to_a_sqlite_dataset() {
    use statscraft_openstatspec::db::Db;
    use statscraft_openstatspec::{catalog, sqlite, wire};
    let dir = Workdir::new("plan");
    let db = dir.0.join("study.db");
    let exported = Command::new(env!("CARGO_BIN_EXE_statscraft"))
        .args(["db", "export", &fixture("survey_basic.sav"), "--sqlite"])
        .arg(&db)
        .args(["--name", "survey"])
        .output()
        .unwrap();
    assert!(exported.status.success(), "{exported:?}");
    let actors = || {
        let mut db = sqlite::open(&db, false).unwrap();
        let rows = db.query("SELECT actor FROM transformation_apply", &[]);
        rows.unwrap()
            .iter()
            .map(|r| r[0].text().unwrap())
            .collect::<Vec<_>>()
    };
    let (mut client, _) = Client::start(&dir, &dir.0);
    let call = |client: &mut Client, syntax: &str, apply: bool| {
        client.call(
            "apply_plan",
            json!({ "syntax": syntax, "database": "sqlite", "location": db.to_str().unwrap(),
                "dataset": "survey", "apply": apply, "actor": "tester" }),
        )
    };
    let syntax = "RECODE age (LOWEST THRU 29 = 1) (ELSE = 0) INTO young.";

    let preview = call(&mut client, syntax, false);
    let result = &preview["structuredContent"];
    assert_eq!(result["ok"], true, "{preview}");
    assert_eq!(result["plan"]["operations"][0]["source"], "age");
    assert_eq!(result["plan_hash"].as_str().unwrap().len(), 64);
    assert!(result["applied"].is_null());
    assert!(text(&preview).starts_with("preview only"));
    assert!(actors().is_empty(), "a preview writes nothing");

    // an apply names who made the change: without an actor it is refused before anything runs
    for actor in [json!(null), json!(" ")] {
        let refused = client.call(
            "apply_plan",
            json!({ "syntax": syntax, "database": "sqlite", "location": db.to_str().unwrap(),
                "dataset": "survey", "apply": true, "actor": actor }),
        );
        assert_eq!(refused["isError"], true, "{refused}");
        let error = &refused["structuredContent"]["error"];
        assert_eq!(error["code"], "usage", "{refused}");
        assert!(
            error["message"].as_str().unwrap().contains("actor"),
            "{refused}"
        );
    }
    assert!(actors().is_empty());

    let applied = call(&mut client, syntax, true);
    let result = &applied["structuredContent"];
    assert_eq!(result["ok"], true, "{applied}");
    assert_eq!(result["applied"]["operation_count"], 1);
    assert_eq!(
        result["plan_hash"],
        preview["structuredContent"]["plan_hash"]
    );
    assert_eq!(actors(), ["tester"]);
    let (data, _) =
        catalog::read_dataset(&mut sqlite::open(&db, false).unwrap(), "survey", false).unwrap();
    let ages = data.variable("age").unwrap().numeric().unwrap();
    let young = data.variable("young").unwrap().numeric().unwrap();
    for (age, young) in ages.iter().zip(young.iter()) {
        let want = if age.is_some_and(|a| a <= 29.0) {
            1.0
        } else {
            0.0
        };
        assert_eq!(young, Some(want), "age {age:?}");
    }

    // a command outside the subset is a normal result with the profile's code and position
    let refused = call(&mut client, "EXECUTE.\nFREQUENCIES age.", true);
    assert_eq!(refused["isError"], false);
    let error = &refused["structuredContent"]["error"];
    assert_eq!(error["code"], wire::UNSUPPORTED_COMMAND, "{refused}");
    assert_eq!((&error["line"], &error["column"]), (&2.into(), &1.into()));
    let unknown = call(&mut client, "VARIABLE LABELS nosuch 'X'.", false);
    assert_eq!(
        unknown["structuredContent"]["error"]["code"],
        "unknown_variable"
    );
    assert_eq!(actors(), ["tester"]);

    // a password in a URL, in the user part or as a parameter, is refused before anything connects
    for location in [
        "postgres://ana:secret@localhost/study",
        "postgres://ana@localhost/study?Password=secret",
    ] {
        let password = client.call(
            "apply_plan",
            json!({ "syntax": syntax, "database": "postgres", "dataset": "survey",
                "location": location }),
        );
        assert_eq!(password["isError"], true);
        assert_eq!(password["structuredContent"]["error"]["code"], "usage");
        assert!(!password.to_string().contains("secret"), "{password}");
    }
}

#[test]
fn run_code_calls_the_tools_and_returns_only_what_the_script_picks() {
    let dir = Workdir::new("code");
    let (mut client, _) = Client::start(&dir, &dir.0);
    let tools = client.request("tools/list", json!({}))["tools"].clone();
    let run_code = tools
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "run_code")
        .unwrap()
        .clone();
    assert_eq!(run_code["annotations"]["destructiveHint"], true);
    assert_eq!(run_code["inputSchema"]["required"], json!(["code"]));

    let syntax = format!(
        "GET FILE='{}'.\nFREQUENCIES age.\n",
        fixture("survey_basic.sav")
    );
    let code = format!(
        "async () => {{
  const d = statscraft.describe({{ file: {file} }});
  const r = statscraft.run_syntax({{ session: 'c1', syntax: {syntax} }});
  console.log('ran', r.commands.length, 'commands');
  const bad = statscraft.run_syntax({{ session: 'c1', syntax: 'FREQUENCIES nosuchvariable.' }});
  let thrown = null;
  try {{ statscraft.describe({{ file: 'relative.sav' }}); }} catch (e) {{ thrown = e.message; }}
  return {{ cases: d.case_count, first: r.commands[1].tables[0], bad: bad.ok, thrown,
           nested: typeof statscraft.run_code }};
}}",
        file = json!(fixture("survey_basic.sav")),
        syntax = json!(syntax),
    );
    let reply = client.call("run_code", json!({ "code": code }));
    assert_eq!(reply["isError"], false, "{reply}");
    let result = &reply["structuredContent"];
    assert_eq!(result["ok"], true, "{result}");
    assert_eq!(result["logs"], json!(["ran 2 commands"]));
    let value = &result["value"];
    assert_eq!(value["cases"], 200);
    assert_eq!(value["bad"], false, "a failed run is returned, not thrown");
    assert!(
        value["thrown"]
            .as_str()
            .unwrap()
            .contains("file must be an absolute path"),
        "{value}"
    );
    assert_eq!(value["nested"], "undefined");

    // the numbers are those of the same syntax run directly (JavaScript writes 18.0 as 18)
    fn floats(value: &Value) -> Value {
        match value {
            Value::Number(n) => json!(n.as_f64().unwrap()),
            Value::Array(items) => items.iter().map(floats).collect(),
            Value::Object(map) => map.iter().map(|(k, v)| (k.clone(), floats(v))).collect(),
            other => other.clone(),
        }
    }
    let direct = client.call("run_syntax", json!({ "session": "c2", "syntax": syntax }));
    assert_eq!(
        floats(&value["first"]),
        floats(&direct["structuredContent"]["commands"][1]["tables"][0])
    );

    // the script's run kept its syntax in the session's trail, as a direct run does; the
    // failed one did not
    let trail = dir
        .0
        .join("data")
        .join(if cfg!(windows) {
            "Statscraft"
        } else {
            "statscraft"
        })
        .join("sessions/c1/syntax.sps");
    let kept = std::fs::read_to_string(&trail).unwrap();
    assert!(kept.contains("FREQUENCIES age."), "{kept}");
    assert!(!kept.contains("nosuchvariable"), "{kept}");
}

#[test]
fn run_code_reports_a_script_error_with_its_line() {
    let dir = Workdir::new("code-error");
    let (mut client, _) = Client::start(&dir, &dir.0);
    let reply = client.call(
        "run_code",
        json!({ "code": "async () => {\n  const t = statscraft.window_status({});\n  return t.no.such;\n}" }),
    );
    let result = &reply["structuredContent"];
    assert_eq!(result["ok"], false, "{result}");
    assert_eq!(result["error"]["line"], 3, "{result}");
    assert!(result["error"]["message"].is_string());

    let reply = client.call(
        "run_code",
        json!({ "code": "statscraft.window_status({})" }),
    );
    let message = reply["structuredContent"]["error"]["message"]
        .as_str()
        .unwrap();
    assert!(message.contains("async arrow function"), "{message}");
}
