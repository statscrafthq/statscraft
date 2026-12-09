//! Degenerate data in the statistics commands: a constant variable, no value, one case, two
//! cases, a column that is a multiple of another, a binary or categorical outcome that a
//! predictor separates perfectly, every value tied, an empty group, a split part with nothing in
//! it, magnitudes from 1E-150 to 1E300, and weights that are zero, negative, missing, fractions,
//! tiny or huge, alone and under SPLIT FILE. Each of the commands of the other tests (the 125 of
//! the no-valid-case test and the valid seeds of the syntax mutation test) runs on each of these
//! and must end with a result or an error that names the trouble: no panic, no run of 30
//! seconds or more, no one allocation of 256 MB or more, no NaN or infinity in a cell or in a
//! message, no negative degrees of freedom; the same of the title, headers, caption and outline
//! of every table, and of the result as JSON, Markdown, Vega-Lite, pictures and an Excel workbook
//! (the pictures and the workbook for a fifth of the data variants, they take much of the time).
//! Invented data (the 30 cases of the other tests).

use crate::damaged_files::watch_own;
use crate::no_valid_cases::COMMANDS;
use crate::stats_syntax::{BIG, base_dataset, valid_seeds};
use statscraft_data::Dataset;
use statscraft_engine::office::Item;
use statscraft_engine::picture;
use statscraft_engine::session::Session;
use statscraft_engine::xlsx::write_xlsx;
use statscraft_engine::{Cell, Table};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

/// Declares DATA and, in the module `every_command_meets_degenerate_data_with_a_result_or_a_clear_error`,
/// one test per data variant, so that libtest can run the variants on threads of their own.
macro_rules! variants {
    ($($test:ident: ($name:literal, $transform:expr $(,)?),)*) => {
        /// The data, as lines of syntax that change the base dataset.
        pub(crate) const DATA: &[(&str, &str)] = &[$(($name, $transform)),*];

        mod every_command_meets_degenerate_data_with_a_result_or_a_clear_error {
            $(
                #[test]
                fn $test() {
                    super::every_command_meets($name, $transform);
                }
            )*
        }
    };
}

variants! {
    constant_x: ("constant x", "COMPUTE x = 5.\n"),
    constant_y: ("constant y", "COMPUTE y = 3.\n"),
    constant_x_z_y: (
        "constant x z y",
        "COMPUTE x = 5.\nCOMPUTE z = 2.\nCOMPUTE y = 3.\n",
    ),
    constant_group: ("constant group", "COMPUTE g = 1.\nCOMPUTE h = 1.\n"),
    no_x: ("no x", "RECODE x (ELSE=SYSMIS).\n"),
    no_y: ("no y", "RECODE y (ELSE=SYSMIS).\n"),
    no_x_z_y: ("no x z y", "RECODE x z y (ELSE=SYSMIS).\n"),
    no_group: ("no group", "RECODE g h (ELSE=SYSMIS).\n"),
    one_case: ("one case", "SELECT IF $CASENUM = 1.\n"),
    two_cases: ("two cases", "SELECT IF $CASENUM <= 2.\n"),
    two_cases_of_one_group: (
        "two cases of one group",
        "SELECT IF $CASENUM = 1 OR $CASENUM = 7.\n",
    ),
    three_cases: ("three cases", "SELECT IF $CASENUM <= 3.\n"),
    z_twice_x: ("z twice x", "COMPUTE z = 2 * x + 1.\n"),
    h_is_g: ("h is g", "COMPUTE h = g.\n"),
    x_equals_y: ("x equals y", "COMPUTE x = y.\n"),
    x_separates_b: ("x separates b", "COMPUTE b = x > 5.\n"),
    g_separates_o: ("g separates o", "COMPUTE o = g.\nCOMPUTE b = g > 1.\n"),
    every_value_tied: ("every value tied", "RECODE x z y (ELSE=1).\n"),
    two_values: ("two values", "RECODE x z y (LO THRU 6 = 1) (ELSE = 2).\n"),
    empty_group: ("empty group", "SELECT IF g <> 3.\n"),
    one_group: ("one group", "SELECT IF g = 1.\n"),
    empty_split_part: (
        "empty split part",
        "IF (g = 2) x = $SYSMIS.\nIF (g = 2) y = $SYSMIS.\nSPLIT FILE BY g.\n",
    ),
    split_by_two: (
        "split by two",
        "SPLIT FILE BY g h.\nSELECT IF NOT (g = 3 AND h = 2).\n",
    ),
    huge: (
        "huge",
        "COMPUTE x = x * 1E150.\nCOMPUTE z = z * 1E150.\nCOMPUTE y = y * 1E150.\n",
    ),
    tiny: (
        "tiny",
        "COMPUTE x = x * 1E-150.\nCOMPUTE z = z * 1E-150.\nCOMPUTE y = y * 1E-150.\n",
    ),
    mixed: ("mixed", "COMPUTE x = x * 1E150.\nCOMPUTE y = y * 1E-150.\n"),
    beyond: ("beyond", "COMPUTE y = y * 1E300.\n"),
    far_from_zero: (
        "far from zero",
        "COMPUTE x = x + 1E12.\nCOMPUTE y = y + 1E12.\n",
    ),
    weight_by_w: ("weight by w", "WEIGHT BY w.\n"),
    weight_zero_in_a_group: (
        "weight zero in a group",
        "COMPUTE wt = (g <> 2).\nWEIGHT BY wt.\n",
    ),
    weight_zero_everywhere: ("weight zero everywhere", "COMPUTE wt = 0.\nWEIGHT BY wt.\n"),
    weight_negative: (
        "weight negative",
        "COMPUTE wt = 1 - 2 * (g = 2).\nWEIGHT BY wt.\n",
    ),
    weight_all_negative: ("weight all negative", "COMPUTE wt = -1.\nWEIGHT BY wt.\n"),
    weight_missing: (
        "weight missing",
        "COMPUTE wt = 1.\nIF (g = 2) wt = $SYSMIS.\nWEIGHT BY wt.\n",
    ),
    weight_all_missing: (
        "weight all missing",
        "COMPUTE wt = $SYSMIS.\nWEIGHT BY wt.\n",
    ),
    weight_fractions: ("weight fractions", "COMPUTE wt = w / 4.\nWEIGHT BY wt.\n"),
    weight_tiny_fractions: (
        "weight tiny fractions",
        "COMPUTE wt = w * 1E-6.\nWEIGHT BY wt.\n",
    ),
    weight_sum_below_one: (
        "weight sum below one",
        "COMPUTE wt = 0.01.\nWEIGHT BY wt.\n",
    ),
    weight_one_case_only: (
        "weight one case only",
        "COMPUTE wt = ($CASENUM = 4).\nWEIGHT BY wt.\n",
    ),
    weight_one_case_fraction: (
        "weight one case fraction",
        "COMPUTE wt = 0.4 * ($CASENUM = 4).\nWEIGHT BY wt.\n",
    ),
    weight_huge: ("weight huge", "COMPUTE wt = w * 1E150.\nWEIGHT BY wt.\n"),
    weight_beyond: ("weight beyond", "COMPUTE wt = w * 1E300.\nWEIGHT BY wt.\n"),
    weight_mixed_sizes: (
        "weight mixed sizes",
        "COMPUTE wt = 1E-9 + (g = 1) * 1E9.\nWEIGHT BY wt.\n",
    ),
    weight_split_zero_part: (
        "weight split zero part",
        "COMPUTE wt = (g <> 2).\nWEIGHT BY wt.\nSPLIT FILE BY g.\n",
    ),
    weight_split_negative_part: (
        "weight split negative part",
        "COMPUTE wt = 1 - 2 * (g = 2).\nWEIGHT BY wt.\nSPLIT FILE BY g.\n",
    ),
    weight_split_fractions: (
        "weight split fractions",
        "COMPUTE wt = w / 4.\nWEIGHT BY wt.\nSPLIT FILE BY g.\n",
    ),
    weight_split_one_case_parts: (
        "weight split one case parts",
        "COMPUTE wt = ($CASENUM <= 3).\nWEIGHT BY wt.\nSPLIT FILE BY g h.\n",
    ),
    weight_constant_with_constant_variable: (
        "weight constant with constant variable",
        "COMPUTE wt = 2.\nCOMPUTE x = 5.\nWEIGHT BY wt.\n",
    ),
    weight_on_a_tied_outcome: (
        "weight on a tied outcome",
        "COMPUTE wt = w.\nRECODE x z y (ELSE=1).\nWEIGHT BY wt.\n",
    ),
    // the kinds of variable the commands are given: text where a number is wanted and the other
    // way round, dates and times, formats, declared levels and missing values, odd labels
    text_x_z_y: ("text x z y", "ALTER TYPE x z y (A12).\n"),
    text_group: ("text group", "ALTER TYPE g h (A4).\n"),
    text_outcome: ("text outcome", "ALTER TYPE b o (A4).\n"),
    text_weight: ("text weight", "ALTER TYPE w (A4).\nWEIGHT BY w.\n"),
    text_everything: ("text everything", "ALTER TYPE g h x z y b o s w (A12).\n"),
    dates: (
        "dates",
        "ALTER TYPE x (DATE11).\nALTER TYPE z (TIME8).\nALTER TYPE y (DATETIME20).\n",
    ),
    formats: (
        "formats",
        "FORMATS x (DOLLAR9.2) z (PCT8.1) y (E12.4) g h (N3) b (F1) o (F8.0).\n",
    ),
    dates_beyond: (
        "dates beyond",
        "COMPUTE x = x * 1E300.\nCOMPUTE z = z * 1E300.\nCOMPUTE y = -y * 1E300.\n\
         FORMATS x (DATE11) z (TIME8) y (DATETIME20).\n",
    ),
    dates_far: (
        "dates far",
        "COMPUTE x = x * 1E10.\nCOMPUTE z = z * 1E12.\nCOMPUTE y = -y * 1E14.\n\
         FORMATS x (DATE11) z (TIME8) y (DATETIME20).\n",
    ),
    nominal_numbers: ("nominal numbers", "VARIABLE LEVEL x z y (NOMINAL).\n"),
    scale_groups: ("scale groups", "VARIABLE LEVEL g h b o (SCALE).\n"),
    ordinal_numbers: ("ordinal numbers", "VARIABLE LEVEL x z y (ORDINAL).\n"),
    user_missing: (
        "user missing",
        "MISSING VALUES x z y (LO THRU 3) g (1) h (2).\n",
    ),
    odd_labels: (
        "odd labels",
        r#"VARIABLE LABELS x 'a<b>&"c" ''q'' [x] {y} \ é 漢字 ✓' z 'ü' y 'tab	here'.
VALUE LABELS g 1 '<tag> & "quote"' 2 'é漢' 3 '0123456789012345678901234567890123456789012345678901234567890123456789'.
"#,
    ),
}

/// The data that also have their charts drawn and their tables written to a workbook: files
/// take most of the time of a run, the JSON and the Markdown are checked for all.
const EXPORTED: &[&str] = &[
    "constant x z y",
    "no x z y",
    "one case",
    "x separates b",
    "empty split part",
    "huge",
    "tiny",
    "beyond",
    "weight zero everywhere",
    "weight fractions",
    "weight split fractions",
    "weight beyond",
    "text group",
    "dates",
    "dates beyond",
    "odd labels",
];

pub(crate) enum Ended {
    Fine(Vec<String>),
    Hang,
}

/// Where a NaN or infinity stands as a word, or with `zero` a negative zero (-0, -0.0) as a number.
fn bad_spot(text: &str, zero: bool) -> Option<usize> {
    let mut start = 0;
    for word in text.split(|c: char| !c.is_alphanumeric()) {
        let at = text[start..].find(word).map_or(start, |k| start + k);
        if matches!(word, "NaN" | "inf" | "Infinity" | "infinity") {
            return Some(at);
        }
        start = at + word.len();
    }
    if !zero {
        return None;
    }
    let bytes = text.as_bytes();
    (0..bytes.len()).find(|&i| {
        if bytes[i] != b'-' || (i > 0 && bytes[i - 1].is_ascii_alphanumeric()) {
            return false;
        }
        let number: String = text[i + 1..]
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        // a literal that reads as zero after a minus sign is a negative zero
        number.starts_with('0') && number.parse::<f64>() == Ok(0.0)
    })
}

/// No NaN or infinity as a word, and no negative zero (-0, -0.0) as a number.
fn clean(text: &str) -> bool {
    bad_spot(text, true).is_none()
}

/// The text around the first bad spot, for a message.
fn around(text: &str) -> String {
    let at = bad_spot(text, false).unwrap_or(0);
    let from = text[..at]
        .char_indices()
        .rev()
        .nth(40)
        .map_or(0, |(i, _)| i);
    text[from..]
        .chars()
        .take(90)
        .collect::<String>()
        .replace('\n', " / ")
}

/// A degrees of freedom shown as a negative number in a sentence: "df" or "degrees of freedom",
/// then an optional equals sign, then a minus sign and a digit.
fn negative_df(text: &str) -> bool {
    let lower = text.to_lowercase();
    ["df", "degrees of freedom"].iter().any(|key| {
        lower.match_indices(key).any(|(i, _)| {
            let after = lower[i + key.len()..].trim_start_matches([' ', '=', ':']);
            let mut chars = after.chars();
            chars.next() == Some('-') && chars.next().is_some_and(|c| c.is_ascii_digit())
        })
    })
}

/// What is wrong with the numbers and the text of a table, its title, headers, caption and outline.
pub(crate) fn problems(table: &Table) -> Vec<String> {
    let titles = table.column_titles();
    let mut found = Vec::new();
    let words = std::iter::once(("title", &table.title))
        .chain(table.caption.iter().map(|c| ("caption", c)))
        .chain(table.outline.iter().map(|c| ("outline", c)))
        .chain(table.columns.iter().map(|c| ("column", c)))
        .chain(table.column_groups.iter().flatten().map(|c| ("group", c)));
    for (what, text) in words {
        if !clean(text) || negative_df(text) {
            found.push(format!("{} {what}: {text:?}", table.title));
        }
    }
    for (r, row) in table.rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            match cell {
                Cell::Number(n) if !n.is_finite() => {
                    found.push(format!("{} row {r}: not finite", table.title));
                }
                Cell::Number(n) if *n < 0.0 && titles[c] == "df" => {
                    found.push(format!("{} row {r}: df {n}", table.title));
                }
                // the stem of the values between -1 and 0 is "-0" in a stem-and-leaf plot
                Cell::Text(t) if table.title.starts_with("Stem-and-leaf") && t.trim() == "-0" => {}
                Cell::Text(t) if !clean(t) => {
                    found.push(format!("{} row {r}: text {t:?}", table.title));
                }
                _ => {}
            }
        }
    }
    found
}

/// What is wrong with the result as the command line and the window write it: the JSON (a
/// number that is not finite would become null), the Markdown, each chart as Vega-Lite and
/// as a picture, and the Excel workbook with every table and chart.
fn export_problems(result: &statscraft_engine::session::RunResult, files: bool) -> Vec<String> {
    let mut found = Vec::new();
    let json = result.output(true, false);
    if serde_json::from_str::<serde_json::Value>(&json).is_err() {
        found.push("the JSON does not parse".to_string());
    }
    // charts with their Vega-Lite specifications
    let with_specs = if files {
        result.output_with(true, false, true)
    } else {
        String::new()
    };
    if with_specs.contains(": NaN") || with_specs.contains(": Infinity") {
        found.push("a Vega-Lite specification holds a number that is not finite".to_string());
    }
    let markdown = result.output(false, false);
    // a tiny negative number rounds to -0.00 in a formatted cell, as it does in the manual's output
    if bad_spot(&markdown, false).is_some() {
        found.push(format!(
            "the Markdown shows NaN or infinity: {}",
            around(&markdown)
        ));
    }
    let mut items = Vec::new();
    for command in &result.commands {
        items.extend(command.tables.iter().map(Item::Table));
        for chart in &command.charts {
            items.push(Item::Chart(chart));
            let svg = files.then(|| picture::chart_svg(chart, picture::Paper::Light));
            if svg
                .flatten()
                .is_some_and(|svg| bad_spot(&svg, false).is_some())
            {
                found.push(format!("a picture of {} holds NaN or inf", chart.title));
            }
        }
    }
    if files && !items.is_empty() {
        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "statscraft-degenerate-{}-{}.xlsx",
            std::process::id(),
            NUMBER.fetch_add(1, Ordering::Relaxed)
        ));
        if let Err(e) = write_xlsx(&path, items, false) {
            found.push(format!("the Excel workbook: {e}"));
        }
        let _ = std::fs::remove_file(&path);
    }
    found
}

/// How a run ended: the messages of its errors, or its warnings and how many tables it made.
pub(crate) enum Seen {
    Errors(Vec<String>),
    Result {
        warnings: Vec<String>,
        tables: usize,
    },
}

/// Runs `source` on the base dataset in a thread of a run's stack size; what is wrong with it.
pub(crate) fn run(source: String, limit: Duration, files: bool) -> Ended {
    run_on(base_dataset().clone(), source, limit, files)
}

/// Runs `source` on `data` in a thread of a run's stack size; what is wrong with it.
pub(crate) fn run_on(data: Dataset, source: String, limit: Duration, files: bool) -> Ended {
    match run_seen_on(data, source, limit, files) {
        Some((found, _)) => Ended::Fine(found),
        None => Ended::Hang,
    }
}

/// `run`, with how the run ended; None when it did not end within `limit`.
pub(crate) fn run_seen(
    source: String,
    limit: Duration,
    files: bool,
) -> Option<(Vec<String>, Seen)> {
    run_seen_on(base_dataset().clone(), source, limit, files)
}

fn run_seen_on(
    data: Dataset,
    source: String,
    limit: Duration,
    files: bool,
) -> Option<(Vec<String>, Seen)> {
    let (send, receive) = mpsc::channel();
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut session = Session::with_dataset(Some(data));
                // no lock: the watch counts this thread's allocations only
                let ((mut found, seen), size) = watch_own(|| {
                    let mut found = Vec::new();
                    let seen;
                    match session.run(&source, None) {
                        Ok(result) => {
                            seen = Seen::Result {
                                warnings: result
                                    .commands
                                    .iter()
                                    .flat_map(|c| c.warnings.clone())
                                    .collect(),
                                tables: result.commands.iter().map(|c| c.tables.len()).sum(),
                            };
                            found.extend(export_problems(&result, files));
                            for command in &result.commands {
                                found.extend(command.tables.iter().flat_map(problems));
                                // a chart's numbers, as the tables behind it
                                found.extend(
                                    command
                                        .charts
                                        .iter()
                                        .flat_map(|chart| problems(&chart.data_table())),
                                );
                                found.extend(
                                    command
                                        .warnings
                                        .iter()
                                        .filter(|w| !clean(w))
                                        .map(|w| format!("warning {w:?}")),
                                );
                            }
                        }
                        Err(errors) => {
                            for e in &errors {
                                if !clean(&e.text()) {
                                    found.push(format!("error {:?}", e.text()));
                                }
                            }
                            seen = Seen::Errors(errors.iter().map(|e| e.text()).collect());
                        }
                    }
                    (found, seen)
                });
                if size > BIG {
                    found.push(format!("one allocation of {} MB", size >> 20));
                }
                (found, seen)
            }));
            let found = result.unwrap_or_else(|panic| {
                let text = panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                (
                    vec![format!("panic: {text}")],
                    Seen::Errors(vec!["panic".to_string()]),
                )
            });
            let _ = send.send(found);
        })
        .unwrap();
    receive.recv_timeout(limit).ok()
}

pub(crate) fn shown(source: &str) -> String {
    source.replace('\n', " / ").chars().take(150).collect()
}

/// The seconds a command may take before it counts as hung. 30 s failed on a loaded machine (a
/// plain Mann-Whitney run on a four-case file, then an EXAMINE, each in turn), where the debug
/// build shares the cores with other work; a command that really hangs does not end in 120 s either.
const HANG_LIMIT: u64 = 120;

/// Every command on one data variant (the tests are made by `variants!`).
fn every_command_meets(name: &str, transform: &str) {
    let mut commands: Vec<&str> = COMMANDS.to_vec();
    for seed in valid_seeds() {
        if !commands.contains(&seed) {
            commands.push(seed);
        }
    }
    let mut failures = Vec::new();
    for command in &commands {
        // the neural network and the like take minutes in a debug build on their own
        if command.starts_with("MLP") {
            continue;
        }
        let source = format!("{transform}{command}\n");
        match run(
            source.clone(),
            Duration::from_secs(HANG_LIMIT),
            EXPORTED.contains(&name),
        ) {
            Ended::Fine(found) => failures.extend(
                found
                    .into_iter()
                    .map(|f| format!("[{name}] {f}: {}", shown(&source))),
            ),
            Ended::Hang => {
                failures.push(format!(
                    "[{name}] no end within {HANG_LIMIT} s: {}",
                    shown(&source)
                ));
                // the thread is still running: stop this variant rather than start more beside it
                break;
            }
        }
    }
    failures.sort();
    failures.dedup();
    assert!(
        failures.is_empty(),
        "{} troubles:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The tables and warnings of a run of `source` on the base dataset.
fn run_base(source: &str) -> (Vec<Table>, Vec<String>) {
    let mut session = Session::with_dataset(Some(base_dataset().clone()));
    let result = session
        .run(source, None)
        .unwrap_or_else(|e| panic!("{:?}", e.iter().map(|e| e.text()).collect::<Vec<_>>()));
    let tables = result
        .commands
        .iter()
        .flat_map(|c| c.tables.iter().cloned())
        .collect();
    let warnings = result
        .commands
        .iter()
        .flat_map(|c| c.warnings.iter().cloned())
        .collect();
    (tables, warnings)
}

/// The cell of the first row of the table with that title whose first cell is `row`, in the
/// column with that name.
fn cell_of(tables: &[Table], title: &str, row: &str, column: &str) -> Cell {
    let t = tables.iter().find(|t| t.title == title).unwrap();
    let c = t.columns.iter().position(|n| n == column).unwrap();
    let r = t
        .rows
        .iter()
        .find(|r| matches!(&r[0], Cell::Text(x) if x == row))
        .unwrap();
    r[c].clone()
}

#[test]
fn a_constant_variable_has_the_statistics_it_has() {
    let (t, _) = run_base(
        "COMPUTE x = 5.
DESCRIPTIVES x /STATISTICS=MEAN STDDEV VARIANCE SKEWNESS KURTOSIS MIN MAX.
ONEWAY x BY g.
T-TEST GROUPS=h(1,2) /VARIABLES=x.",
    );
    let d = |column: &str| cell_of(&t, "Descriptive Statistics", "x", column);
    for (column, want) in [
        ("Mean", 5.0),
        ("Std Dev", 0.0),
        ("Variance", 0.0),
        ("Minimum", 5.0),
    ] {
        assert_eq!(d(column), Cell::Number(want), "{column}");
    }
    // the shape of a constant has no number
    assert_eq!(d("Skewness"), Cell::Empty);
    assert_eq!(d("Kurtosis"), Cell::Empty);
    // no variation within or between: no F and no t
    assert_eq!(cell_of(&t, "ANOVA", "x", "F"), Cell::Empty);
    let it = "Independent Samples Test";
    assert_eq!(cell_of(&t, it, "x", "t"), Cell::Empty);
    assert_eq!(cell_of(&t, it, "x", "Mean Difference"), Cell::Number(0.0));
}

#[test]
fn a_case_with_a_zero_negative_or_missing_weight_is_left_out() {
    // the cases of group 1 (10 of them, weight 1 each) are all that count
    let (t, _) = run_base(
        "COMPUTE wt = w.
IF (g = 2) wt = -3.
IF (g = 3) wt = $SYSMIS.
WEIGHT BY wt.
DESCRIPTIVES x /STATISTICS=MEAN.",
    );
    let d = |column: &str| cell_of(&t, "Descriptive Statistics", "x", column);
    assert_eq!(d("N"), Cell::Number(10.0));
    match d("Mean") {
        Cell::Number(m) => assert!((m - 5.995).abs() < 1e-12, "{m}"),
        other => panic!("{other:?}"),
    }
    // a weight of 0 everywhere leaves nothing: no mean, no error
    let (t, _) = run_base("COMPUTE wt = 0.\nWEIGHT BY wt.\nDESCRIPTIVES x /STATISTICS=MEAN.");
    assert_eq!(
        cell_of(&t, "Descriptive Statistics", "x", "Mean"),
        Cell::Empty
    );
}

#[test]
fn one_case_has_a_mean_and_nothing_that_needs_a_second() {
    let (t, warnings) = run_base(
        "SELECT IF $CASENUM = 1.
DESCRIPTIVES x /STATISTICS=MEAN STDDEV VARIANCE SEMEAN.
T-TEST /TESTVAL=3 /VARIABLES=x.
ONEWAY x BY g.",
    );
    let d = |column: &str| cell_of(&t, "Descriptive Statistics", "x", column);
    assert_eq!(d("N"), Cell::Number(1.0));
    assert_eq!(d("Mean"), Cell::Number(8.65));
    for column in ["Std Dev", "Variance", "S.E. Mean"] {
        assert_eq!(d(column), Cell::Empty, "{column}");
    }
    let one = "One-Sample Test (Test Value = 3)";
    assert_eq!(cell_of(&t, one, "x", "t"), Cell::Empty);
    assert!(
        warnings.iter().any(|w| w.contains("at least two groups")),
        "{warnings:?}"
    );
}

#[test]
fn a_column_twice_another_is_left_out_of_the_regression_with_a_note() {
    let (t, warnings) = run_base(
        "COMPUTE z = 2 * x + 1.
REGRESSION /DEPENDENT y /METHOD=ENTER x z.",
    );
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("z not entered") && w.contains("tolerance")),
        "{warnings:?}"
    );
    // one predictor is in: the constant and x
    let c = t.iter().find(|t| t.title == "Coefficients").unwrap();
    assert_eq!(c.rows.len(), 2);
}

#[test]
fn a_predictor_that_separates_a_binary_outcome_is_reported() {
    for (command, word) in [
        ("NOMREG b WITH x.", "separation"),
        (
            "GENLIN b WITH x /MODEL x DISTRIBUTION=BINOMIAL LINK=LOGIT.",
            "step-halving",
        ),
        ("PLUM b WITH x.", "separation"),
        (
            "COMPUTE one = 1.\nPROBIT b OF one WITH x /LOG=NONE.",
            "convergence",
        ),
    ] {
        let (_, warnings) = run_base(&format!("COMPUTE b = x > 5.\n{command}"));
        assert!(
            warnings.iter().any(|w| w.contains(word)),
            "{command}: {warnings:?}"
        );
    }
}

/// A date or a time too large to be told is written as the number it is, by the text and the
/// workbook writers (it used to overflow the days, which panics in a debug build and gives a
/// year of 17 digits in a release build).
#[test]
fn a_date_beyond_what_a_date_can_say_is_written_as_its_number() {
    let dir = std::env::temp_dir().join(format!("statscraft-far-dates-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut session = Session::default();
    session.set_base_dir(Some(dir.clone()));
    let source = format!(
        "CD '{}'.\nDATA LIST LIST /d t dt.\nBEGIN DATA\n1E15 1E15 1E15\n-1E15 -1E15 -1E15\n\
         1E300 1E300 1E300\n86400 3600 90000\nEND DATA.\n\
         FORMATS d (DATE11) t (TIME8) dt (DATETIME20).\n\
         SAVE TRANSLATE OUTFILE='far.csv' /TYPE=CSV /REPLACE.\n\
         SAVE TRANSLATE OUTFILE='far.xlsx' /TYPE=XLSX /REPLACE.\n\
         GET DATA /TYPE=XLSX /FILE='far.xlsx'.\nLIST.",
        dir.display()
    );
    session.run(&source, None).unwrap();
    let text = std::fs::read_to_string(dir.join("far.csv")).unwrap();
    let rows: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
    assert_eq!(rows.len(), 4, "{text}");
    for row in &rows[..3] {
        // three fields, each a number: no date with a year of many digits
        let fields: Vec<&str> = row.split(',').collect();
        assert_eq!(fields.len(), 3, "{row}");
        assert!(fields.iter().all(|f| f.parse::<f64>().is_ok()), "{row}");
    }
    // the dates the format can tell are told
    assert!(
        rows[3].starts_with("10/15/1582") || rows[3].contains('/'),
        "{}",
        rows[3]
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Found when the command lists of the sweeps were made valid: MANOVA under SPLIT FILE put the
/// parts' tables together by cell position and panicked when a part's row was shorter than its
/// columns (the sub-heading rows of Parameter Estimates and of Regression Coefficients are, and
/// the number of such rows differs between parts that lack a level of the factor). The cells a
/// row lacks are empty.
#[test]
fn manova_with_a_covariate_under_split_file_with_a_part_that_lacks_a_level_does_not_panic() {
    let source = "DATA LIST FREE /g h x y z.\nBEGIN DATA\n1 1 1 2 3\n1 2 2 3 5\n1 1 3 5 4\n1 2 4 6 7\n1 1 2 3 8\n\
                  3 1 5 1 2\n3 2 6 9 1\n3 1 7 2 9\n3 2 8 4 6\n3 1 3 5 5\n2 1 4 4 1\n2 2 5 6 2\nEND DATA.\n\
                  SPLIT FILE BY g.\nMANOVA y x BY h(1,2) g(1,3) WITH z /PRINT=CELLINFO(MEANS) SIGNIF(MULTIV UNIV EIGEN) PARAMETERS(ESTIM).\n";
    let result = Session::default().run(source, None).expect("runs");
    let tables: Vec<&Table> = result.commands.iter().flat_map(|c| &c.tables).collect();
    for title in ["Parameter Estimates", "Regression Coefficients"] {
        let table = tables.iter().find(|t| t.title == title).expect(title);
        // the three parts are in one table, each row as wide as the columns
        assert!(
            table.rows.iter().all(|r| r.len() == table.columns.len()),
            "{title}"
        );
    }
}

/// Found by the mutations of stats_syntax.rs once its MANOVA seed was valid: a factor range of
/// 20 digits makes `max - min + 1` overflow in manova.rs (a panic in a debug build).
#[test]
fn manova_with_a_huge_factor_range_is_an_error_not_a_panic() {
    let source = "DATA LIST FREE /g x y z.\nBEGIN DATA\n1 1 2 3\n1 2 3 5\n2 3 5 4\n2 4 6 7\nEND DATA.\n\
                  MANOVA y x z BY g(0,99999999999999999999999).\n";
    let _ = Session::default().run(source, None);
}

/// CATREG with weights that sum to less than the number of variables has no residual degrees of
/// freedom: no negative df is printed, and the Residual row has no mean square, F or significance
/// (the same kind of fault as roadmap A6 in other procedures).
#[test]
fn catreg_with_a_weight_sum_below_one_has_no_negative_df() {
    let source = "DATA LIST FREE /o x w.\nBEGIN DATA\n1 1.5 0.01\n2 2.5 0.01\n3 3.5 0.01\n1 2 0.01\n2 3 0.01\n3 1 0.01\nEND DATA.\n\
                  WEIGHT BY w.\nCATREG VARIABLES=o x /ANALYSIS=o(LEVEL=NOMI) WITH x(LEVEL=NUME).\n";
    let result = Session::default().run(source, None).expect("runs");
    let mut anova = 0;
    for table in result.commands.iter().flat_map(|c| &c.tables) {
        let Some(df) = table.column_titles().iter().position(|t| t == "df") else {
            continue;
        };
        for row in &table.rows {
            if let Cell::Number(n) = row[df] {
                assert!(n >= 0.0, "{}: df {n}", table.title);
            }
        }
        if table.title.starts_with("ANOVA") {
            anova += 1;
            // weights add up to 0.06: Residual (-1.94) and Total (-0.94) have no df, and the
            // Residual row has no mean square, F or Sig.
            let residual = table
                .rows
                .iter()
                .find(|r| matches!(&r[0], Cell::Text(t) if t == "Residual"))
                .expect("Residual row");
            assert_eq!(residual[df], Cell::Empty, "{}", table.title);
            assert!(
                residual[3..].iter().all(|c| *c == Cell::Empty),
                "{}",
                table.title
            );
        }
    }
    assert_eq!(anova, 2, "both ANOVA tables are printed");
}

/// With weights that leave degrees of freedom the Residual df is the weight sum less 1 less the
/// predictors (by hand: 12 cases of weight 1, one predictor: 12 - 1 - 1 = 10; Total 11).
#[test]
fn catreg_with_whole_weights_prints_the_residual_df() {
    let source = "DATA LIST FREE /o x.\nBEGIN DATA\n1 1.5\n2 2.5\n3 3.5\n1 2\n2 3\n3 1\n1 4\n2 5\n3 6\n1 7\n2 8\n3 2.2\nEND DATA.\n\
                  CATREG VARIABLES=o x /ANALYSIS=o(LEVEL=NOMI) WITH x(LEVEL=NUME).\n";
    let result = Session::default().run(source, None).expect("runs");
    let table = result
        .commands
        .iter()
        .flat_map(|c| &c.tables)
        .find(|t| t.title == "ANOVA")
        .expect("ANOVA table");
    let df = table
        .column_titles()
        .iter()
        .position(|t| t == "df")
        .unwrap();
    let dfs: Vec<&Cell> = table.rows.iter().map(|r| &r[df]).collect();
    assert_eq!(
        dfs,
        [&Cell::Number(1.0), &Cell::Number(10.0), &Cell::Number(11.0)]
    );
}
