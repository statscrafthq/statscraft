---
name: statscraft-analysis
description: Analyze survey and statistics data (.sav, .zsav, .sps) with Statscraft, through its MCP tools or the statscraft command line. Use when the person asks for frequencies, crosstabs, custom tables, means, tests, recodes or other work on a data file, or mentions Statscraft or statistics command syntax.
license: LicenseRef-MITNC-1.0
---

# Analysis with Statscraft

Statscraft runs statistics command syntax (GET FILE, COMPUTE, RECODE, FREQUENCIES, CROSSTABS, CTABLES and many more) on data files that stay on the person's computer. You write the syntax; Statscraft computes every number.

## Which way to call it

- **MCP tools** (preferred): `describe`, `list_commands`, `command_help`, `check_syntax`, `run_syntax`, `describe_plugin`, `window_status`, and for the person's syntax windows `list_syntax_windows`, `read_syntax`, `edit_syntax`, `new_syntax_window`, `open_syntax_file`, `save_syntax`, and `add_chart` for a chart of your own; `run_code` runs several of them in one call (below). They appear when the Statscraft MCP server is connected.
- **Command line**, when you have a shell but no tools: `statscraft describe FILE --json`, `statscraft help [COMMAND]`, `statscraft check -s NAME --json FILE.sps`, `statscraft run -s NAME --json FILE.sps` (add `--lines A-B` for a range, or `-e "SYNTAX"` for inline syntax), `statscraft chart -s NAME --json CHART.json`.
- Neither available: tell the person to install Statscraft and run `statscraft connect` once, then start a new conversation. See https://docs.statscraft.org/connect.html.

Give absolute paths for data files, in tool arguments and in the syntax.

When you run inside WSL and Statscraft runs on Windows, `window_status` shows `platform` `windows` and your `wsl_distro`. Tool arguments may then be Linux paths, which the server translates, but file names inside the syntax are read as written: use Windows paths there, such as `GET FILE='C:\data\survey.sav'.` for `/mnt/c/data/survey.sav`, or `\\wsl$\DISTRO\home\...` for a file in the Linux home.

## The loop

1. **Know the data before writing anything.** Call `describe` on the file. Note the exact variable names, which codes carry value labels, the user-missing values, the weight variable and any multiple response sets. Do not guess names or codes.
2. **Look the commands up.** `list_commands` shows what Statscraft supports; `command_help` for each command you plan to use shows its subcommands, keywords and defaults. Write only what the help shows. A command or keyword that is not there will fail.
3. **Check first.** `check_syntax` parses the syntax and tries it on a copy of the data, so it also catches unknown variables and type mismatches. It never keeps or writes anything.
4. **Run in small steps.** `run_syntax` keeps the result in a session, so a later call builds on an earlier one: open the file once, then transform, then analyze. Data, weight, filter, settings, macros and named datasets all carry over. Use the same `session` name throughout, or leave it out to get the default.
5. **Read every reply.** Look at `ok` first. When it is false, `errors` gives the line, the column, what was expected and often a hint; fix exactly that spot and send the same syntax again. A failed run changes nothing, so retrying is safe. When it is true, still read the `warnings` of each command (they say where Statscraft did something other than asked) and `changes` (variables added, changed or removed, cases before and after).
6. **Report from the tables.** Every statistic you give the person comes from the `tables` in the reply. Never calculate a percentage, mean, test or total yourself, not even to fill a gap; run another command instead. The numbers are raw: round only when you write them up, and say what the base is (weighted or not, which cases were excluded).

## Several steps in one call

`run_code` takes a JavaScript async arrow function in which every other tool is a function of `statscraft` with the same arguments, such as `statscraft.run_syntax({ session, syntax })`. Use it when the next step depends on a result (test each variable, then crosstab only those that qualify) or when a run gives much more than you need (FREQUENCIES over many variables): return only the numbers you will report. A failed run comes back with `ok` false; a tool error is thrown. Every run it makes still lands in the syntax trail. For a single command, `run_syntax` is simpler and shows the person the tables. On the command line the same is `statscraft code FILE.js`.

## The open window

If the person has the Statscraft window open (`window_status` tells you), calls without a session go to it: they see every table appear in the Output tab and every command in the log. They can change the data there too, so call `describe` again before relying on names or counts from earlier.

## The syntax trail

Every run that works leaves its syntax where the person can read, edit and rerun it: in the open window it is added to the syntax window Agent, under a comment line with the time; in a file session it goes to `syntax.sps` in the session's folder. `trail` in each reply says where. Mention it when you report, so the person knows where to find the steps. Failed runs leave nothing.

## The person's syntax windows

- When the person asks you to fix, explain or extend their syntax, call `list_syntax_windows`, then `read_syntax` on their window. Explain what you see with its line numbers.
- Say what you would change before changing it. Then change it in place with `edit_syntax` (replace lines, insert, append), so the fix stays in their syntax. They see it at once and can undo it in the editor.
- Run it from the window with `run_syntax` and `window` (and `lines` for part of it), exactly as their Run does. Such a run is not copied to the Agent window; their window is its record.
- When the person works in a syntax window, prefer putting new syntax there (or in a `new_syntax_window`) and running it from there over sending loose syntax.
- `save_syntax` writes a file: use it only when asked, and never set `overwrite` without the person's yes.

## Charts

Procedures draw their charts themselves (FREQUENCIES /BARCHART, GRAPH and others); prefer them. When the person wants a chart no procedure makes, call `add_chart` with the chart JSON a run returned (change what is needed) or a simple Vega-Lite specification with the rows in `data.values` (mark bar, line, area, point or arc; no aggregate, bin or transform). Put in only numbers from the result tables. The chart lands in the output like any other; the reply names the document. In a file session, write it out by sending the BEGIN CHART block with OUTPUT EXPORT through `run_syntax`.

## Tables with a plugin

When the person wants their custom tables (CTABLES) styled by a plugin, give `run_syntax` the `xlsx` path and `plugins` with the plugin's absolute path, in a file session. Call `describe_plugin` first: each setting has an `attribute`; to change one (for example to turn comments off), run `DATAFILE ATTRIBUTE ATTRIBUTE=<attribute>('<value>').` before the tables. A plugin's error fails the run: report its message, do not work around it.

## Files

Nothing is written to disk unless the syntax asks for it: SAVE, XSAVE, AGGREGATE OUTFILE, OUTPUT EXPORT, or the `xlsx` argument of `run_syntax`. GET DATA from an OpenStatSpec database on SQLite, PostgreSQL, MySQL or MariaDB also records the read as an operation row in that database. Write files only when the person asks, and never overwrite their source data file; save to a new name.

## A short example

The person asks for satisfaction by region in `/home/anna/data/clinic_visits.sav`.

1. `describe` with `file` = that path: finds `region` (labels 1 North, 2 South, 3 East) and `satisf` (1 to 5, 9 = no answer as user-missing).
2. `command_help` for CROSSTABS.
3. `check_syntax` with:
   ```
   GET FILE='/home/anna/data/clinic_visits.sav'.
   CROSSTABS TABLES=satisf BY region /CELLS=COUNT COLUMN.
   ```
4. `run_syntax` with the same text, then read `ok`, the warnings and the table.
5. Report the column percentages as the table gives them, and mention that code 9 was left out as missing.
