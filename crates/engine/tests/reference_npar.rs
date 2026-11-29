//! NPAR TESTS compared with GNU PSPP, run as a black box on the same file and the same syntax.
//! Ignored by default because they need PSPP:
//!
//! ```text
//! STATSCRAFT_PSPP=/path/to/pspp cargo test -p statscraft-engine --test reference -- --ignored reference_npar::
//! ```
//!
//! PSPP starts with `SET FORMAT=F20.10`, so most statistics come with ten decimals. Tables are
//! paired in order (PSPP writes the Descriptive Statistics table last, we first, so that one is
//! paired by title). The numbers of each PSPP row, and of each PSPP column, must all be found
//! in one row or column of our paired table (the one that carries the same label when there is
//! one), within half a unit of the last decimal PSPP shows. The layouts differ (several of
//! ours follow the variables in columns where PSPP has them in rows), and the unit tests in
//! npar.rs check where each number stands. Labels, "." and NaN cells are skipped.
//!
//! Only what both programs do by the manual is compared. PSPP differs where Statscraft follows
//! the manual: the exact sign and McNemar tests above 25 changes (the manual uses the normal
//! and chi-square approximations), the continuity correction of the two-sample median test, the
//! median itself (the middle case or the mean of the two middle cases), the Lilliefors
//! significance of K-S with estimated normal parameters, the Poisson and exponential K-S, the
//! Jonckheere-Terpstra statistic (checked against a direct count in npar.rs), the exact Wilcoxon
//! test with ties, the K-S significance for Z of 1 and more, weights that are not whole numbers
//! (rounded, as documented), and the ranks of the Mann-Whitney and Wilcoxon tests with weights
//! and of Cochran's Q with weights (npar.rs checks those against the cases written out as often
//! as their weight). PSPP has no
//! two-sample K-S, W-W, MOSES or MH test and no PARTIAL CORR; those are checked against
//! independent computations in npar.rs.

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn csv_records(text: &str) -> Vec<Vec<String>> {
    let (mut records, mut record, mut field) = (Vec::new(), Vec::new(), String::new());
    let mut chars = text.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, c) => field.push(c),
            (false, '"') => quoted = true,
            (false, ',') => record.push(std::mem::take(&mut field)),
            (false, '\n') => {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            (false, '\r') => {}
            (false, c) => field.push(c),
        }
    }
    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }
    records
}

/// PSPP's tables: title and rows.
fn pspp_tables(output: &str) -> Vec<(String, Vec<Vec<String>>)> {
    let mut tables = Vec::new();
    let mut current: Option<(String, Vec<Vec<String>>)> = None;
    for record in csv_records(output) {
        match (record[0].strip_prefix("Table: "), &mut current) {
            (Some(title), _) => {
                tables.extend(current.take());
                current = Some((title.to_string(), Vec::new()));
            }
            (None, Some(_)) if record.len() == 1 && record[0].is_empty() => {
                tables.extend(current.take())
            }
            (None, Some(_)) if record[0].starts_with("Footnote:") => {}
            (None, Some((_, rows))) => rows.push(record),
            (None, None) => {}
        }
    }
    tables.extend(current);
    tables
}

/// The value of a numeric cell and its number of decimals.
fn pspp_number(text: &str) -> Option<(f64, i32)> {
    let text = text.trim();
    let value: f64 = text.parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    let (mantissa, exponent) = match text.split_once(['E', 'e']) {
        Some((m, e)) => (m, e.parse::<i32>().ok()?),
        None => (text, 0),
    };
    let decimals = mantissa.split_once('.').map_or(0, |(_, d)| d.len() as i32) - exponent;
    Some((value, decimals))
}

fn ours(dir: &Path, syntax: &str) -> Vec<Table> {
    let syntax = syntax.replace("{dir}", &format!("{}/", dir.display()));
    let (parsed, errors) = parse(&syntax);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &parsed {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error}", command.first_line),
        }
    }
    tables
}

/// A row or a column of our table: the labels in it and its numbers.
struct Line {
    labels: Vec<String>,
    numbers: Vec<f64>,
}

/// Every row and every column of the table. A column carries its title among its labels.
fn lines(table: &Table) -> Vec<Line> {
    let split = |cells: Vec<&Cell>, mut labels: Vec<String>| {
        let mut numbers = Vec::new();
        for cell in cells {
            match cell {
                Cell::Number(n) => numbers.push(*n),
                Cell::Text(t) => labels.push(t.trim().to_string()),
                Cell::Empty => {}
            }
        }
        Line { labels, numbers }
    };
    let width = table.rows.iter().map(Vec::len).max().unwrap_or(0);
    let titles = table.column_titles();
    let mut out: Vec<Line> = table
        .rows
        .iter()
        .map(|row| split(row.iter().collect(), Vec::new()))
        .collect();
    for c in 0..width {
        let title = titles.get(c).cloned().into_iter().collect();
        out.push(split(
            table.rows.iter().filter_map(|r| r.get(c)).collect(),
            title,
        ));
    }
    out
}

/// Whether one line of ours holds every wanted number (within its tolerance). The lines
/// that carry the label are tried first; when none carries it (the programs word a label
/// differently) any line may hold the numbers: the layouts differ, so a row of PSPP's can be a
/// column of ours, but its numbers must stand together.
fn held(lines: &[Line], label: &str, wanted: &[(f64, f64)]) -> bool {
    let holds = |line: &Line| {
        wanted
            .iter()
            .all(|(v, allowed)| line.numbers.iter().any(|n| (n - v).abs() <= *allowed))
    };
    let labelled: Vec<&Line> = lines
        .iter()
        .filter(|l| !label.is_empty() && l.labels.iter().any(|x| x == label))
        .collect();
    if labelled.is_empty() {
        lines.iter().any(holds)
    } else {
        labelled.into_iter().any(holds)
    }
}

/// Runs `syntax` after GET of the survey in both programs and checks every number of PSPP's
/// tables against ours, leaving out PSPP rows and columns whose label is in `skip`. Returns
/// the number of numbers compared.
fn compare(case: &str, syntax: &str, skip: &[&str]) -> usize {
    let program =
        env::var_os("STATSCRAFT_PSPP").expect("STATSCRAFT_PSPP names the PSPP executable");
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("statscraft-npar-{}-{run}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    fs::copy(source.join("survey_basic.sav"), dir.join("data.sav")).unwrap();
    let syntax = format!("GET FILE='{{dir}}data.sav'.\n{syntax}\n");
    let job = format!("SET FORMAT=F20.10.\n{}", syntax.replace("{dir}", ""));
    fs::write(dir.join("job.sps"), job).unwrap();
    let status = Command::new(PathBuf::from(program))
        .args(["job.sps", "-o", "pspp.csv", "-O", "format=csv"])
        .current_dir(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("PSPP runs");
    let output = fs::read_to_string(dir.join("pspp.csv")).unwrap_or_default();
    assert!(
        status.success() && !output.contains("error:"),
        "{case}: PSPP failed\n{output}"
    );
    let mut theirs = pspp_tables(&output);
    let mut mine = ours(&dir, &syntax);
    let mut pairs = Vec::new();
    if let Some(i) = theirs.iter().position(|t| t.0 == "Descriptive Statistics") {
        let j = mine
            .iter()
            .position(|t| t.title == "Descriptive Statistics")
            .expect("our descriptives");
        pairs.push((theirs.remove(i), mine.remove(j)));
    }
    assert_eq!(
        theirs.len(),
        mine.len(),
        "{case}: PSPP made {} tables, we {}: {:?}\n{output}",
        theirs.len(),
        mine.len(),
        mine.iter().map(|t| &t.title).collect::<Vec<_>>()
    );
    pairs.extend(theirs.into_iter().zip(mine));
    let mut problems = Vec::new();
    let mut compared = 0;
    for ((title, rows), table) in &pairs {
        let lines = lines(table);
        let header = rows.first().cloned().unwrap_or_default();
        let wanted = |r: usize, c: usize| -> Option<(f64, f64)> {
            let cell = rows.get(r)?.get(c)?;
            if rows[r]
                .first()
                .is_some_and(|label| skip.contains(&label.as_str()))
                || header.get(c).is_some_and(|h| skip.contains(&h.as_str()))
            {
                return None;
            }
            let (value, decimals) = pspp_number(cell)?;
            let allowed = 0.5 * 10f64.powi(-decimals) * (1.0 + 1e-9) + 1e-12 * value.abs();
            Some((value, allowed))
        };
        // the first column holds labels, also when a category shows as its value
        for (r, row) in rows.iter().enumerate() {
            let cells: Vec<(f64, f64)> = (1..row.len()).filter_map(|c| wanted(r, c)).collect();
            compared += cells.len();
            if !cells.is_empty() && !held(&lines, row[0].trim(), &cells) {
                problems.push(format!(
                    "{title} / {}: PSPP row {r} ({:?}) is not a row or column of ours",
                    table.title, row
                ));
            }
        }
        for (c, label) in header.iter().enumerate().skip(1) {
            let cells: Vec<(f64, f64)> = (1..rows.len()).filter_map(|r| wanted(r, c)).collect();
            if !cells.is_empty() && !held(&lines, label.trim(), &cells) {
                problems.push(format!(
                    "{title} / {}: PSPP column {c} ({label:?}) is not a row or column of ours",
                    table.title
                ));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "{case}: {} differences (files kept in {})\n{}",
        problems.len(),
        dir.display(),
        problems.join("\n")
    );
    fs::remove_dir_all(&dir).unwrap();
    compared
}

/// Integer weights, so rounding them changes nothing and both programs weight alike.
const WHOLE_WEIGHTS: &str = "COMPUTE w2 = RND(weight * 2).\nWEIGHT BY w2.";

#[test]
#[ignore = "needs PSPP: set STATSCRAFT_PSPP"]
fn npar_tests_against_pspp() {
    let cases: &[(&str, &str, &[&str])] = &[
        (
            "chi-square",
            "NPAR TESTS /CHISQUARE=region q1_satisfaction q5_1.",
            &[],
        ),
        (
            "chi-square-range-expected",
            "NPAR TESTS /CHISQUARE=q1_satisfaction q2_recommend (1,5) /EXPECTED=1 2 3 2 1.",
            &[],
        ),
        (
            "chi-square-weighted",
            &format!(
                "{WHOLE_WEIGHTS}\nNPAR TESTS /CHISQUARE=region (2,4) /CHISQUARE=q2_recommend."
            ),
            &[],
        ),
        (
            "binomial",
            "NPAR TESTS /BINOMIAL=q5_1 /BINOMIAL(0.3)=q5_2 /BINOMIAL(.6)=q5_3 \
             /BINOMIAL=q1_satisfaction(3) /BINOMIAL(.25)=q1_satisfaction(2,4) /BINOMIAL=q5_4 q5_5.",
            &[],
        ),
        (
            "binomial-weighted",
            &format!("{WHOLE_WEIGHTS}\nNPAR TESTS /BINOMIAL(0.45)=q5_1 q5_3 /BINOMIAL=age(40)."),
            &[],
        ),
        (
            "runs",
            "NPAR TESTS /RUNS(MEAN)=age monthly_spend /RUNS(MEDIAN)=age q2_recommend /RUNS(MODE)=q1_satisfaction /RUNS(30)=age.",
            &[],
        ),
        (
            "runs-small",
            "SELECT IF resp_id < 1040.\nNPAR TESTS /RUNS(MEAN)=age /RUNS(4)=q1_satisfaction.",
            &[],
        ),
        (
            "ks-given-parameters",
            "NPAR TESTS /K-S(NORMAL 40 10)=age /K-S(NORMAL 180 100)=monthly_spend /K-S(UNIFORM)=age \
             /K-S(UNIFORM 0 400)=monthly_spend.",
            // for Z of 1 and more PSPP's significance is not the manual's Smirnov series (which
            // agrees with the limiting Kolmogorov distribution); below 1 the two agree
            &["Asymp. Sig. (2-tailed)"],
        ),
        (
            "mann-whitney",
            "NPAR TESTS /M-W=age monthly_spend q1_satisfaction BY gender(1,2) /M-W=q2_recommend BY region(3,5).",
            &[],
        ),
        (
            "kruskal-wallis",
            "NPAR TESTS /K-W=age monthly_spend q2_recommend BY region(1,5) /K-W=age BY region(2,4).",
            &[],
        ),
        (
            "median-k-sample",
            "NPAR TESTS /MEDIAN=age monthly_spend BY region(1,5) /MEDIAN(45)=age BY region(2,4).",
            &["Median"],
        ),
        (
            "wilcoxon",
            "NPAR TESTS /WILCOXON=q5_1 q5_2 WITH q5_3 q5_4 (PAIRED) /WILCOXON=q1_satisfaction q2_recommend age.",
            &[],
        ),
        (
            "sign-mcnemar-small",
            "SELECT IF resp_id < 1030.\nNPAR TESTS /SIGN=q5_1 q5_2 WITH q5_3 q5_4 /MCNEMAR=q5_1 WITH q5_3 q5_4 /METHOD=EXACT.",
            &[],
        ),
        (
            "related",
            "NPAR TESTS /FRIEDMAN=q5_1 TO q5_5 /KENDALL=q1_satisfaction q2_recommend /COCHRAN=q5_1 TO q5_4 \
             /FRIEDMAN=age q2_recommend monthly_spend.",
            &[],
        ),
        (
            "related-weighted-listwise",
            &format!(
                "{WHOLE_WEIGHTS}\nNPAR TESTS /FRIEDMAN=q1_satisfaction q2_recommend /KENDALL=q5_1 q5_2 q5_3 \
                 /MISSING=LISTWISE."
            ),
            &[],
        ),
        (
            "descriptives-include",
            "NPAR TESTS /M-W=q1_satisfaction BY gender(1,2) /STATISTICS=DESCRIPTIVES /MISSING=INCLUDE.",
            &[],
        ),
    ];
    let mut total = 0;
    for (case, syntax, skip) in cases {
        total += compare(case, syntax, skip);
    }
    eprintln!("compared {total} numbers in {} cases", cases.len());
}
