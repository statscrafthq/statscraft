# The MCP server

`statscraft mcp` lets an AI agent work with Statscraft through tools instead of shell commands. It speaks the Model Context Protocol (MCP) over standard input and output, so any agent app that runs local MCP servers can use it: Claude Desktop, Claude Code, Codex (also in the ChatGPT app), Cursor, VS Code with Copilot and others. It ships with the `statscraft` command line, so there is nothing more to install, and the data never leave your computer.

The easy way to connect an agent is `statscraft connect`, which finds the agent apps you have installed and adds Statscraft to each one. Claude Desktop also installs it from a bundle with a double click, and Claude Code from a plugin; see [Connect your AI agent](connect.md). To set one up by hand, give it the command `statscraft mcp`, with the full path to `statscraft` if it is not on your PATH.

## The tools

| Tool | Input | What it gives back |
|---|---|---|
| `describe` | `file` (a .sav or .zsav file), or `session` | the dictionary and counts, and for a session what it keeps; the same JSON as `statscraft describe --json` |
| `list_commands` | none | every supported command with a one-line summary, as `statscraft help` |
| `command_help` | `command` | the syntax, rules and an example of one command, as `statscraft help COMMAND` |
| `check_syntax` | `syntax` or `file`, and optional `lines`, `session`, `folder`, `vega_lite`, `encoding` | the result of a check, as `statscraft check --json`; nothing is kept or written |
| `run_syntax` | the same as `check_syntax`, and optional `xlsx`, `xlsx_one_sheet`, `xlsx_no_titles`, `plugins`, `plugin_templates`, `charts` and `chart_format`; or `window` (with optional `lines`) instead of `syntax` and `file` | the result of a run, as `statscraft run --json`; the session keeps the new state, and `trail` says where its syntax was kept |
| `describe_plugin` | `program` (the absolute path of a plugin) | the plugin's name, version and settings, each with its kind, default and the data file attribute that holds it |
| `check_plugin_update` | `program` (the absolute path of a plugin) | whether the plugin offers a newer version, as `statscraft update --check --plugin`: `plugin`, `current`, `latest`, `update`, `notes`; it installs nothing |
| `window_status` | none | whether a Statscraft window is open, and if so its datasets and output documents; also `platform` (`windows`, `macos`, `linux`) and `wsl_distro` when the agent runs inside WSL |
| `list_syntax_windows` | none | the syntax windows of the open window: `id`, `name`, `file`, `unsaved`, `lines`, and whether it is the Agent window, the designated one or the one the person used last |
| `read_syntax` | `window` | the text of a syntax window, each line with its number |
| `edit_syntax` | `window`, `mode`, `text`, and `lines` or `before` | changes the text: `replace` the lines `lines` (an empty text deletes them), `insert` before line `before`, `append`, or `replace_all`; gives the lines the new text takes |
| `new_syntax_window` | optional `name` and `text` | a new syntax window, empty or with the text |
| `open_syntax_file` | `path` | the .sps file in a syntax window, or the window that has it open already |
| `save_syntax` | `window`, optional `path` and `overwrite` | the window written to its own file or to `path` |
| `close_syntax` | `window`, optional `discard` | the syntax window closed, as File > Close in it |
| `export_output` | `path`, optional `folder`, `format`, `one_sheet`, `selected`, `hidden` | the output of the open window written to an Excel workbook, web page or PDF, as its File > Export and `statscraft export` |
| `read_output` | optional `document` | what an output window of the open window holds, as `statscraft output --json`: every heading, table and chart with whether it is hidden or selected, and which kinds the window shows |
| `undo` | none | the last run that changed the data in the open window taken back, as its Edit > Undo and `statscraft undo`; gives that run's syntax under `undone`; each call goes one change further back |
| `redo` | none | the run the last undo took back done again in the open window, as its Edit > Redo and `statscraft redo`; gives that run's syntax under `redone` |
| `add_chart` | `chart`, optional `session` and `vega_lite` | the chart checked and added to the designated output document, as the result of a run; the text starts with `chart added to output document NAME` |
| `run_code` | `code`, a JavaScript async arrow function | what the function returned, as JSON under `value`, with `ok`, `logs` and `error`; see [Code mode](#code-mode) |
| `apply_plan` | `syntax`, `database` (`sqlite`, `postgres`, `mysql` or `dolt`), `location`, `dataset`, optional `apply`, `actor` (required to apply), `expected_branch`, `expected_head`, `profile` | the JSON of `statscraft plan` with a database and `--name`: the plan, `plan_hash` and `source_hash`, and after an apply `applied`; see [Editing a dataset in a database](#editing-a-dataset-in-a-database) |

- `syntax` is the text of one or more commands; `file` is the absolute path of a .sps file. Give one of them.
- `lines` limits the run to the commands within a line range, such as `"12-20"`. Line numbers stay those of the whole text.
- `folder` is the absolute folder that relative file names in the syntax start from. Default: your home folder. Give absolute paths in the syntax to be sure.
- `xlsx`, `xlsx_one_sheet`, `xlsx_no_titles`, `plugins`, `plugin_templates`, `vega_lite`, `encoding`, `charts` and `chart_format` do what the [run](command-line.md#run) flags of the same names do on the command line. Give paths as absolute paths; a relative `charts` folder starts from `folder`. [Exporting all output](window.md#exporting-all-output) describes the workbook, and [Tables with a plugin](#tables-with-a-plugin) the plugins.
- An agent inside WSL that uses Statscraft on Windows may give Linux paths in the arguments; the server translates them. Inside the syntax, file names must be Windows paths. See [Agents inside WSL](connect.md#agents-inside-wsl).
- `window` names a syntax window of the open window by its id or its name, as `list_syntax_windows` shows them. The syntax window tools work only while the window is open; without it they fail with "no Statscraft window is running".

A run or check returns structured JSON and Markdown tables and charts. A syntax or run error is a normal result with `ok` false. After an execution error, `commands` includes the completed output and `saved_data_files` lists committed data exports if there were any. Any workbook export error follows the original diagnostic in `errors`. A call the server cannot carry out at all, such as a missing file or a bad argument, is marked as a tool error. [Command-line JSON](command-line.md#json-output)

The server also sends the working loop to the agent when it connects, and offers it as the prompt `analysis`: describe the data first, look up each command, check, run in small steps, read `ok`, `errors` and the warnings, and report the numbers from the result tables instead of computing them.

## Every step leaves syntax

Whatever an agent does through `run_syntax` stays readable as syntax, so the person can check it, change it and run it again without the agent:

- In the open window, each successful run is added to a syntax window named Agent. It opens with the first run; if the person closes it, the next run opens a new one. Each run comes under a comment line with the time, such as `* Agent 14:32.`, followed by exactly the syntax that ran. The person can edit it, run lines from it with Ctrl+Enter and save it like any syntax window. Runs sent with `statscraft run -s gui` from the command line go there too.
- A run from a syntax window (`run_syntax` with `window`) is not copied: that window's text already is its record.
- In a file session, each successful run is added to `syntax.sps` in the session's folder, under a comment line with the date and time.
- A failed run (`ok` false) changed nothing and leaves nothing; neither does a check.
- `trail` in the result, and a line `syntax kept in:` in the text, say where the syntax went: `syntax window Agent`, or the path of the file.

## Charts of your own

Procedures draw their own charts. When the person wants a chart that no procedure makes, such as last year's figures beside this year's from two runs, `add_chart` puts it in the output, drawn the Statscraft way:

- `chart` is either the chart JSON that `run_syntax` returns under `charts` (so an agent can take a procedure's chart and change its title, labels, kind or numbers), or a simple Vega-Lite specification: one view, the rows inline in `data.values`, mark `bar`, `line`, `area`, `point` or `arc`. Both are described in [Charts as input](command-line.md#charts-as-input).
- The values are drawn as given: nothing is counted, summed or binned. The numbers should come from the result tables.
- In the open window the chart goes to the designated output window, where the person sees it, copies it, opens it in Excel, Word or PowerPoint, and saves or exports it with the other output. `commands[0].document` in the result names the document.
- The tool runs the syntax BEGIN CHART, a Statscraft extension, with the chart's JSON inside. That syntax is kept like any run: in the Agent syntax window, or in `syntax.sps` of a file session, so running it again shows the chart again.
- A file session keeps its output between calls, in its folder. Add the chart, then write the document with OUTPUT EXPORT or OUTPUT SAVE through `run_syntax` whenever it is ready.
- A chart that cannot be drawn, a misspelt field, or a Vega-Lite feature that Statscraft does not read is an error to fix, like a syntax error: `ok` is false and the message names what is wrong. Nothing is added then.

## Code mode

`run_code` takes `code`, a JavaScript async arrow function, and runs it in a sandbox inside the server. There every other tool is a function of the object `statscraft`, with the tool's name and its arguments as one object, and returns what the tool returns: `statscraft.describe({ file })`, `statscraft.run_syntax({ session, syntax })`, `statscraft.read_output({})` and so on. An agent uses it when one step depends on the result of another, or when a run gives far more than the agent needs: the script runs the syntax, keeps the numbers it wants and returns only those, all in one call.

- Each function returns the tool's structured result, the same JSON the tool gives, or its text for `list_commands` and `command_help`. A run with `ok` false comes back as it is; a tool error (a bad argument, a missing file) is thrown as an `Error` with the tool's message, which the script can catch.
- A table in `run_syntax`'s result has `title`, `columns` (names, the first `row_headers` of them for the row labels) and `rows`, each an array in the order of `columns`: text for a label, a raw number, `null` for an empty cell. The chi-square table of a CROSSTABS, for one, has the columns `["Statistic", "Value", "df", "Asymptotic Sig. (2-tailed)"]` and a first row like `["Pearson Chi-Square", 39.48, 16, 0.00093]`, so `rows[0][3]` is the Pearson significance.
- The reply has `ok`, `value` (what the function returned, as JSON), `logs` (the lines `console.log` wrote) and `error` (its `message`, and `line` and `column` in `code` where they are known). When the script throws or reaches a limit, `ok` is false.
- Data still change only through syntax: every `run_syntax` the script makes is kept in the trail as a direct call is ([Every step leaves syntax](#every-step-leaves-syntax)). The script itself is not kept.
- The sandbox has no files, network, modules, timers, environment or processes. The script reaches only the `statscraft` object, so it can do what the tools can do and nothing more. `run_code` is not in the object: a script cannot start another script.
- Limits, each ending the script with an error that names it: 60 seconds of the script's own time (time inside tool calls does not count, so a long analysis is not cut short), 512 MB of memory and a 1 MB stack.
- [statscraft code](command-line.md#code) runs the same scripts from the command line.

An example. A staff survey has questions q1 to q12 and a department variable `dept`. Which questions did more than 5% of the staff skip, and does skipping depend on the department?

```js
async () => {
  const session = 'staff';
  statscraft.run_syntax({ session, syntax: "GET FILE='/home/anna/data/staff_survey.sav'.\n" });
  const data = statscraft.describe({ session });
  const skipped = data.variables
    .filter(v => /^q\d+$/.test(v.name))
    .filter(v => 1 - v.n_valid / data.case_count > 0.05)
    .map(v => v.name);
  const sig = {};
  for (const name of skipped) {
    const syntax = `COMPUTE skip = MISSING(${name}).\nCROSSTABS /TABLES=skip BY dept /STATISTICS=CHISQ.\n`;
    const run = statscraft.run_syntax({ session, syntax });
    if (!run.ok) return run.errors;
    const table = run.commands[1].tables.find(t => t.title.startsWith('Chi-Square Tests'));
    sig[name] = table.rows[0][3];
  }
  return { skipped, pearson_sig: sig };
}
```

The reply carries a few names and numbers instead of every table, and the session's trail holds each COMPUTE and CROSSTABS the script ran.

## Tables with a plugin

A plugin decorates the CTABLES tables of a run in the workbook: colors, comments, column widths and the rest of its look. The agent asks `describe_plugin` for the plugin's settings. Each is kept in a data file attribute, such as `plugin_acme_tables_confidence`, and a run takes each setting from that attribute of the active data, else the plugin's default. To change one, the agent runs `DATAFILE ATTRIBUTE ATTRIBUTE=plugin_acme_tables_confidence('90').` before the tables (yes/no as `Yes` or `No`, a color as `#rrggbb`, a style as JSON); SAVE keeps it with the data. Then:

```json
{ "file": "/home/anna/jobs/tables.sps", "session": "work", "xlsx": "/home/anna/jobs/tables.xlsx",
  "xlsx_one_sheet": true, "plugins": ["/home/anna/plugins/acme-tables"] }
```

A plugin that fails fails the run, with its message. In the open window `plugins` works the same way: the settings come from the attributes of the window's active data after the run, and only this run's workbook gets the plugins' look. The window's own output keeps the plugins of Edit > Settings > Plugins, which `export_output` writes.

## Syntax windows

With the window open, an agent can work in the person's syntax windows as the person would:

- `list_syntax_windows` and `read_syntax` show what is there, unsaved changes included. Line numbers are those a run counts.
- `edit_syntax` changes the text in the editor; the person sees it at once and can take it back with Ctrl+Z in that editor. It never runs anything and writes no file.
- `run_syntax` with `window` runs the window's text, or with `lines` the commands those lines touch, exactly as Run and Ctrl+Enter in that window do: relative file names start from the window's file, and errors are marked in its margin.
- `new_syntax_window` and `open_syntax_file` open a window; a window an agent opens takes pasted syntax from the dialogs, as a window the person opens does. The Agent window never does.
- `save_syntax` writes the window to its own file, or to `path`. It does not replace any other existing file unless `overwrite` is true, and never a file that another syntax window holds.
- `close_syntax` closes the window. A window with unsaved changes stays open unless `discard` is true, and the last window of the program always stays, since closing it would end Statscraft.

When the person asks to fix or explain their syntax, the agent reads the window, says what it would change, makes the change with `edit_syntax` and runs it from the window.

`export_output` writes the designated output window to `path` as File > Export does: `format` `xlsx`, `html` or `pdf` (default: from the extension), `one_sheet` for Excel, `selected` for only the selected tables, `hidden` for hidden items too. A relative `path` starts in `folder`. It replaces an existing file.

`undo` takes back the last run that changed the data in the open window, as Edit > Undo does there; the output stays. Each call goes one change further back, up to 10. `redo` does again the run the last undo took back, as Edit > Redo does; a change to the data after an undo ends the redo. Each fails when there is nothing to take back or do again. File sessions have neither.

`read_output` shows the agent what the person sees in an output window: the designated one, or the output document `document`. Its structured content is the JSON of `statscraft output --json`; its text a summary line and the tables as `run_syntax` gives them, each hidden or selected one marked so.

## Editing a dataset in a database

`apply_plan` edits a dataset stored in an [OpenStatSpec database](databases.md) in place, as `statscraft plan --apply` does: the same dataset and the same table, with no copy.

- `syntax` takes only the bounded subset of [`plan`](databases.md#transformation-plans-plan): RECODE, VARIABLE LABELS, VALUE LABELS, ADD VALUE LABELS, FORMATS, VARIABLE LEVEL, simple COMPUTE and IF, and EXECUTE. `profile` picks `0.1`, `0.2` or `0.3` (the default).
- `location` is the absolute path of a SQLite file, or the URL of a PostgreSQL, MySQL or Dolt database. A URL with a password is refused; the server takes the password from `STATSCRAFT_DB_PASSWORD` in its own environment.
- Without `apply`, or with `apply` false, the tool only previews: it reads the dataset's dictionary, lowers the syntax to a plan and writes nothing. With `apply` true it applies the plan in one transaction with one audit row naming `actor`, which an apply requires so that every audit row names who made the change.
- On Dolt, an apply needs `expected_branch` and `expected_head`: the database must be on that branch at that commit, with a clean working set. The tool never commits, branches or resets; the reply has `"committed": false` and the commit is yours. Put all edits of one step into one plan.
- Errors carry a stable `code` under `error`. A call the tool refuses before connecting, such as an apply without `actor` or a URL with a password, has the code `usage`. When the syntax is at fault they also carry `line` and `column`, and come as a normal result for the agent to fix; others, such as an unknown dataset or a database that cannot be reached, are tool errors.

Preview first, then apply. After an apply, read the dataset back from the database, for example with `GET DATA /TYPE=OPENSTATSPEC` in `run_syntax`, instead of assuming what the edit did.

## Sessions and the window

A session keeps the data, settings, macros and named datasets between calls, as with `statscraft run -s NAME` (see [sessions](command-line.md#sessions-and-line-ranges)).

- When the Statscraft window is open, calls without a `session` go to the window (the session `gui`). You see every table appear in the designated output window and every command in the log, and you can keep working in the window between the agent's steps.
- When no window is open, calls without a `session` use a session named `work`.
- File sessions of the MCP server live in your user data folder, not in the folder the agent app started the server in: `~/.local/share/statscraft/sessions` on Linux (or `$XDG_DATA_HOME/statscraft/sessions`), `~/Library/Application Support/Statscraft/sessions` on macOS, and `%LOCALAPPDATA%\Statscraft\sessions` on Windows. Delete a session's folder for a fresh start, or ask the agent to use a new session name.

## Safety

- The server can do what the command line can do, and nothing more. Syntax can read, write and delete files. Many commands write one: `SAVE`, `XSAVE`, `SAVE TRANSLATE`, `EXPORT`, `WRITE` and `PRINT` with `OUTFILE`, `AGGREGATE OUTFILE`, `OUTPUT SAVE`, `OUTPUT EXPORT`, `OMS`, and the `OUTFILE` and `MATRIX=OUT` subcommands of many procedures; so does the `xlsx` argument. `ERASE` deletes a file and `PERMISSIONS` makes one read-only or writable. `HOST`, which would run a program of the operating system, is refused. `check_syntax` writes and deletes nothing. Apart from what the syntax and the `xlsx` argument name, the server writes only its session folders (above), the read that `GET DATA` records in an OpenStatSpec database and the edits `apply_plan` applies there.
- The tools tell the agent app which of them only read (`describe`, `list_commands`, `command_help`, `check_syntax`, `window_status`, `list_syntax_windows`, `read_syntax`, `read_output`), which change only the window's syntax windows (`edit_syntax`, `new_syntax_window`, `open_syntax_file`) or add to its output (`add_chart`, which writes no file), that `close_syntax` can lose unsaved syntax and `undo` and `redo` change the data, that `run_syntax`, `save_syntax` and `export_output` can change files, that `apply_plan` can change a dataset in a database, and that `run_code` can do whatever the other tools can. Agent apps ask you before a tool runs, unless you allowed it; allow `run_syntax` only for agents you trust with your files.
- `GET DATA /TYPE=OPENSTATSPEC` reads a dataset from an OpenStatSpec database, which may be a server on the network. The syntax never holds the password: a URL with one is refused, and the server or the window takes it from `STATSCRAFT_DB_PASSWORD` in its own environment. The read is logged in the database's catalog, except on Dolt and in `check_syntax`, which write nothing there. `apply_plan` reaches a database in the same way, with the password from the same variable.
- The server talks only to the app that started it, over standard input and output. It opens no network port. Calls to the window use the window's local connection, described in [AI agents](ai-agents.md#safety-of-the-live-session).
