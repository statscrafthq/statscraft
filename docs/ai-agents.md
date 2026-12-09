# Statscraft for AI agents

Statscraft is built so that an AI agent with a shell can do the analysis work: everything is syntax, every result is JSON, every error has a line and a column, and a session keeps the data between steps. This page says how an agent should work, and gives a block of instructions you can paste into your agent.

An agent app that runs MCP servers can use the same loop through tools instead of the shell: see [the MCP server](mcp.md). Run `statscraft connect` once to add it to the agents on your computer; [Connect your AI agent](connect.md) says what it changes and how to undo it.

## The loop

1. **Look at the data.** `statscraft describe FILE --json` gives the dictionary: variable names, types, labels, value labels, missing values, valid counts, the weight variable and multiple response sets. Read it before writing syntax, so names and codes are right.
2. **Look up the syntax.** `statscraft help` lists the supported commands; `statscraft help COMMAND` gives the syntax, the rules and an example. Use only what the help shows. A command the help does not list fails with a clear error.
3. **Write syntax to a file** (`job.sps`), one command per line or block, each ending with a period.
4. **Check it.** `statscraft check -s NAME --json job.sps` parses every command and runs it on a copy of the session's data, so it finds unknown variables and type errors too, and writes nothing.
5. **Run it in pieces.** `statscraft run -s NAME --json --lines FIRST-LAST job.sps` runs the commands in those lines and keeps the result in the session. The next range builds on it. Line numbers stay those of the file. The session keeps the data, settings, macros and named datasets between runs, as a window would ([sessions](command-line.md#sessions-and-line-ranges)). `statscraft describe -s NAME --json` shows the kept state under `session`.
6. **Read the JSON.** `ok` says whether the run worked. `changes` names the variables added, changed and removed and the case counts before and after; `dataset` gives the size; `commands[].tables` holds the results with raw numbers; `commands[].charts` holds the charts a command made, each as its kind, labels and numbers; `commands[].warnings` says where a command did something other than asked.
7. **Fix errors where they point.** On failure `errors[]` gives `kind`, `message`, `line` and, for syntax errors, `column`, `expected` and often a `hint`. Fix that line and run the same range again. A failed run saves nothing, settings included, so a retry starts from the same state.

A short session:

```
statscraft describe survey.sav --json
statscraft help RECODE
statscraft check -s work --json job.sps
statscraft run -s work --json --lines 1-1 job.sps
statscraft run -s work --json --lines 4-6 job.sps
statscraft run -s work --json -e "FREQUENCIES VARIABLES=age_group."
statscraft describe -s work --json
```

A syntax error tells the agent where and what:

```json
{"ok":false,"errors":[{"kind":"syntax","message":"unexpected end of command","line":1,"column":18,"expected":["a value","a variable","a function","'('"]}],"saved":false}
```

A misspelled command comes with a suggestion:

```json
{"ok":false,"errors":[{"kind":"syntax","message":"unknown command FREQUENCIS","line":1,"column":1,"hint":"did you mean FREQUENCIES?"}],"saved":false}
```

See [the command line](command-line.md#json-output) for every field.

Good habits:

- Use `--json` for every step and read the `ok` field first; the exit code is 0 on success and 1 on failure.
- Keep the whole analysis in one `.sps` file and run it by line ranges, so the file is the record of what was done and runs again from the top with `statscraft run job.sps`.
- Use a new session name for a fresh start, or delete `.statscraft/sessions/NAME/`.
- Numbers in the JSON are raw. Round them only when you report them.
- Add `--xlsx tables.xlsx` to a run when the person wants the tables in Excel.
- To hand over the output itself, end the run with `OUTPUT SAVE OUTFILE='results.scout'.`: the person opens it in the window with File > Open output. A `.scout` file the person gives you is plain JSON: read it directly, each command with its syntax and tables ([output files](command-line.md#output-files)). To turn one into a workbook or web page, run `OUTPUT OPEN FILE='results.scout'.` and OUTPUT EXPORT.
- Add `--vega-lite` when you want to show a chart: every chart then carries a Vega-Lite specification with its numbers inline, ready for any Vega-Lite viewer. Do not draw charts from numbers you computed yourself.

A dataset stored in an OpenStatSpec database is edited in place with `statscraft plan` and a database, or the MCP tool `apply_plan`: preview the plan first, then apply it with `actor` naming who makes the change, then read the dataset back with `statscraft db import` instead of assuming the result. On Dolt, put the edits of one step into one plan, since an apply needs a clean working set and never commits. See [plan](databases.md#transformation-plans-plan) and [Editing a dataset in a database](mcp.md#editing-a-dataset-in-a-database).

When one step depends on the numbers of another, or a run returns far more than you need, write the steps as one JavaScript function and run it with `statscraft code` (or the MCP tool `run_code`): it calls the same tools, keeps only what you return, and still leaves every run's syntax in the session's trail. See [Code mode](mcp.md#code-mode).

## Working in the open window

When the person has the Statscraft window open, the agent can work in it instead of a file session: the session name `gui` sends the syntax to the window, which runs it like its own Run button. The person sees each table appear in the output window and each command in the log, and can keep working in the window between the agent's runs. [The live window session](command-line.md#the-live-window-session) says how it behaves.

Because the person may also change the data in the window, the agent should run `statscraft describe -s gui --json` again before it relies on names or counts it saw earlier.

Every run that works leaves its syntax in the window: it is added to a syntax window named Agent, under a comment line with the time (`* Agent 14:32.`). The window opens with the first run, and again after the person closes it. The person can read what was done, change it, run it with Ctrl+Enter and save it. A failed run adds nothing. `trail` in the JSON names the window. A file session does the same in `syntax.sps` in its folder, with the date in each comment line, and `trail` gives that file's path.

Through the MCP server an agent can also read, edit, run and save the person's syntax windows; see [the MCP server](mcp.md#syntax-windows). When the person asks to fix or explain their syntax, read the window, say what you would change, edit it there and run it from there, so the fix stays in their file.

The window can hold several datasets and output documents at once. Under `session`, `describe` lists them as the person sees them: `active_dataset` is the dataset every command works on, `datasets` lists each open one with its size (a file opened from the window gets the name `DataSet1`, `DataSet2` and so on), `output_documents` lists the output documents, and `designated_output` is the one the next tables go to. Each command in a run's JSON names its document in `commands[].document`. To work on another dataset, run `DATASET ACTIVATE name.`; to send tables elsewhere, `OUTPUT NEW NAME=name.` or `OUTPUT ACTIVATE name.` A run from the agent waits while the window is busy, and runs after it.

## Instructions to paste into your agent

```text
You can analyze data with Statscraft, a statistics program driven by the established
statistics command syntax (COMPUTE, RECODE, FREQUENCIES, CTABLES and so on). Use the `statscraft` command line in the shell.

- Start with `statscraft describe <file> --json` to learn the variables, labels and missing values.
- Look up syntax with `statscraft help` and `statscraft help <COMMAND>`. Use only commands and
  options that the help lists.
- Write the syntax to a .sps file. Before running, check it:
  `statscraft check -s work --json <file>.sps`.
- Run it in steps that keep the data between them:
  `statscraft run -s work --json --lines FIRST-LAST <file>.sps`, or
  `statscraft run -s work --json -e "<syntax>"` for a single command. The session keeps data,
  settings, macros and named datasets between runs; `statscraft describe -s work --json` shows them.
- Read the JSON. If "ok" is false, fix the line and column given in "errors" (use "expected" and
  "hint") and run the same lines again; a failed run leaves the data as it was, but files that
  commands before the error wrote or erased stay changed ("saved_data_files" lists the data files
  SAVE and its kin wrote, not the other files), and "commands" holds the tables of the commands before it. Read "warnings" of every
  command and "changes" to confirm what happened to the data.
- If I have the Statscraft window open, use `-s gui` instead of `-s work`, so I see every result.
  Each run that works is added to the syntax window Agent there; with `-s work` it goes to
  `.statscraft/sessions/work/syntax.sps`. Tell me where ("trail" in the JSON).
- Do not write or delete files unless I ask. SAVE, XSAVE, WRITE, OUTPUT SAVE, OUTPUT EXPORT,
  OMS and the OUTFILE subcommands of procedures write files; ERASE deletes one.
- Report numbers from the "tables" in the JSON; do not compute them yourself.
```

## Safety of the live session

The window accepts syntax only from programs of the same user on the same computer:

- It listens on a random TCP port of `127.0.0.1` only, so other computers cannot reach it.
- At start it creates a random token and writes the address and the token to `statscraft/gui.json` in `$XDG_RUNTIME_DIR` on Linux, `%LOCALAPPDATA%` on Windows, or `~/.config` otherwise. The file is readable only by the user.
- Every request must carry that token; a request without it is refused. The command line reads the token from the file and sends it only to a loopback address.
- Requests larger than 64 MB are refused.
- When the window closes, it removes its file. With two windows open the later one holds the file, so the command line and MCP talk to it; when it closes, the file goes back to the earlier window if that one is still open.

What this means in practice: any program running as you can drive the window, just as it could run `statscraft` itself. Syntax sent to the window can do what syntax can do: read files, write them (for example with `SAVE`, `WRITE`, `OUTPUT EXPORT` or the `OUTFILE` of a procedure) and delete them with `ERASE`. `HOST`, which would run a program of the operating system, is refused. The same connection lets a program read and change the text of your syntax windows, open .sps files in new ones, and save a syntax window to a file; saving does not replace another existing file unless the request says so. Treat an agent that can use `-s gui` like an agent that can run commands in your shell.

Syntax can also read a dataset from an OpenStatSpec database with `GET DATA /TYPE=OPENSTATSPEC`, a server included. An agent can then read any dataset the database account can read. The password never appears in the syntax, so it never lands in the Agent syntax window or a trail: a URL with one is refused, and Statscraft takes it from the `STATSCRAFT_DB_PASSWORD` environment variable of the window or the server. Give the agent an account that may only read when reading is all it needs.
