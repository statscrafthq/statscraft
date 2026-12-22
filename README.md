<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/banner-dark.svg">
    <img alt="Statscraft" src="docs/images/banner-light.svg" width="720">
  </picture>
</p>

English · [Español](README.es.md) · [简体中文](README.zh-CN.md)

Statscraft is a free, source-available statistics package for the social sciences, built AI-native from the first line. It is an alternative to SPSS, PSPP, Stata and SAS: it reads .sav files and runs your existing syntax, on Windows, macOS and Linux. Two programs written in Rust share one engine: the command line `statscraft` and the desktop window `statscraft-gui`.

[Download](https://statscraft.org/download.html) · [Documentation](https://docs.statscraft.org) · [Website](https://statscraft.org)

![The output window of Statscraft: a custom table of satisfaction and channels by region, with significance letters](docs/images/output-window.png)

## Install

Download the package for your system from the [download page](https://statscraft.org/download.html); each one holds the window and the command line.

- **Windows:** run the `setup.exe`. It installs for your user and needs no administrator rights. A `.zip` without an installer is there too.
- **macOS:** unpack the `.tar.gz` and drag `Statscraft.app` to Applications. The first time, allow it under System Settings > Privacy & Security.
- **Debian and Ubuntu:** `sudo apt install ./statscraft_X_amd64.deb`
- **Other Linux:** unpack the `.tar.gz` into `~/.local` ([the steps](docs/install.md#other-linux)).

On Linux the programs need glibc 2.39 or newer: Ubuntu 24.04, Debian 13 or Fedora 40, or any later version. On an older system, [build from source](CONTRIBUTING.md#build-from-source).

Then open **Statscraft** from your applications menu, or check the command line with `statscraft --version`. To try it on invented data, use the sample file in [docs/sample](docs/sample/README.md) and follow [Getting started](docs/getting-started.md). [Install and update](docs/install.md) has every step, uninstalling and updates.

## Why use it with an AI agent

- **Everything is syntax.** An agent writes commands you can read, save, run again and share, not clicks nobody can replay.
- **Results an agent can read.** Every result comes back as JSON with the raw numbers, and an error names its line and column, often with a hint.
- **Small steps.** A session keeps the data between runs, so an agent works in pieces. A check runs on a copy and writes nothing, and a failed run leaves the session's data as it was (files that earlier commands of the run wrote or erased stay changed).
- **You watch and stay in charge.** The agent's work shows in the window as it happens, and Undo takes a step back.

Run `statscraft connect` once to add Statscraft to the AI agents on your computer. [Statscraft for AI agents](docs/ai-agents.md) says how an agent should work, and [Connect your AI agent](docs/connect.md) says what the command changes.

## What it does

- **Data files.** Reads and writes .sav and .zsav files with their labels, missing values and multiple response sets. Opens Excel workbooks and text files, and writes Excel, CSV and Stata files.
- **Data preparation.** Compute, recode, select, weight, aggregate, merge and restructure, with macros and the matrix language.
- **Custom tables.** Counts, percentages and means by groups, with totals, subtotals, multiple response sets and significance tests marked by letters.
- **Statistics.** Frequencies, crosstabs, means, t tests and analysis of variance; linear, logistic and many other regressions; general, generalized and mixed linear models; factor, cluster and tree analysis; survival analysis, forecasting, complex samples, Bayesian tests and power analysis.
- **Output.** Tables and charts to Excel, Word, PowerPoint, PDF and web pages. Charts go into the office programs as charts you can edit.
- **AI agents.** An MCP server, JSON output, sessions that keep the data between runs, and errors with line and column, so an agent can do the analysis while you watch it in the window.

The [command pages](docs/commands/README.md) list every command.

Statscraft is an independent project. It is not affiliated with or endorsed by the makers of other statistics software or the ArtCraft suite. Product names are trademarks of their owners.

Status: early development. The [MITNC-1.0 license](LICENSE) grants MIT-style permissions but excludes Anthropic and the other parties listed in Section 2.

## Documentation

The documentation is online at [docs.statscraft.org](https://docs.statscraft.org); the same pages are in `docs/`.

- [Getting started](docs/getting-started.md): from installing to a custom table in Excel, with a sample file.
- [Install and update](docs/install.md): every package, uninstalling and updates.
- [The window](docs/window.md): the data editor, syntax editor, output, menus and custom tables.
- [The command line](docs/command-line.md): every subcommand and flag, sessions, JSON output, exit codes, Excel export and the live window session.
- [Databases](docs/databases.md): store datasets in SQLite, PostgreSQL, MySQL, MariaDB or Dolt, and recode them there.
- [AI agents](docs/ai-agents.md): how an agent should work with Statscraft, and instructions to paste into yours.
- [Connect your AI agent](docs/connect.md): add Statscraft to the AI agents on your computer.
- [The MCP server](docs/mcp.md): the tools an agent app gets, sessions and safety.
- [Plugins](docs/plugins.md): programs that color and comment the cells of custom tables.
- [Commands](docs/commands/README.md): one page per command.
- [Changelog](CHANGELOG.md): what is in each release.

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to build from source, run the tests and release a version. The [developer notes](docs/developers/README.md) and [Writing a plugin](docs/developers/plugins.md) hold the details behind the user guides.
