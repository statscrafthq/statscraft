//! The same tables in three outputs: the JSON `run --json` prints, the Markdown of `run`, and
//! the workbook of `--xlsx`. About 100 commands on invented data, with and without
//! SET DECIMAL=COMMA, and every table is read back from each form and compared with the table
//! itself: JSON cells are the cells (numbers raw, texts, empty), Markdown cells are what
//! `cell_text` shows (and a pipe in a text is escaped), workbook cells are numbers where the
//! cell is a number and the shown text where the format cannot be a number, blanks where it is
//! empty, with the title, the header labels, the row labels of each block and the caption in
//! their places. A table with labels that sheet names do not allow (brackets, slashes, a colon,
//! a star, a question mark, more than 31 characters, a title used twice) still gets one valid
//! sheet of its own.

use calamine::{Data, Reader, Xlsx, open_workbook};
use statscraft_engine::office::Item;
use statscraft_engine::session::Session;
use statscraft_engine::xlsx::write_xlsx;
use statscraft_engine::{Cell, Table, cell_text, header_rows};

const DATA: &str = "\
DATA LIST FREE /g h x z y b o s w.
BEGIN DATA
1 1 8.65 4.74 14.77 0 1 1 1
2 1 7.68 3.68 14.04 1 2 2 2
3 1 6.36 1.54 11.42 0 3 3 3
1 2 5.65 0.79 9.31 1 4 4 1
2 2 4.45 1.97 9.12 0 1 1 2
3 2 8.6 2.72 10.92 1 2 2 3
1 1 4.56 1.34 9.62 0 3 3 1
2 1 4.72 1.59 10.34 1 4 4 2
3 1 4.04 4.46 8.35 0 1 1 3
1 2 2.89 0.12 6.96 1 2 2 1
2 2 3.6 0.68 3.47 0 3 3 2
3 2 6.4 0.91 12.73 1 4 4 3
1 1 8.15 3.98 13.26 0 1 1 1
2 1 7.1 3.95 9.87 1 2 2 2
3 1 3.83 4.9 10.86 0 3 3 3
1 2 7.03 3.58 12.03 1 4 4 1
2 2 4.69 2.65 6.82 0 1 1 2
3 2 5.01 4.16 11.63 1 2 2 3
1 1 3.83 4.41 9.74 0 3 3 1
2 1 5.54 4.6 10.27 1 4 4 2
3 1 6.79 2.43 13.78 0 1 1 3
1 2 6.6 0.83 13.03 1 2 2 1
2 2 8.26 1.34 15.61 0 3 3 2
3 2 8.66 3.53 15.11 1 4 4 3
1 1 5.03 2.59 8.68 0 1 1 1
2 1 3.49 1.04 7.16 1 2 2 2
3 1 5.1 4.67 11.1 0 3 3 3
1 2 7.56 3.63 12.46 1 4 4 1
2 2 8.26 0.96 14.49 0 1 1 2
3 2 6.22 1.37 12.34 1 2 2 3
END DATA.
VALUE LABELS g 1 'a' 2 'b' 3 'c'.
";

const COMMANDS: &[&str] = &[
    "FREQUENCIES g h /STATISTICS=MEAN MEDIAN STDDEV SKEWNESS KURTOSIS /PERCENTILES=25 75.",
    "DESCRIPTIVES x z y /STATISTICS=MEAN STDDEV VARIANCE MIN MAX SKEWNESS KURTOSIS.",
    "MEANS y BY g h /CELLS=MEAN COUNT STDDEV MEDIAN.",
    "EXAMINE y BY g /PLOT=NONE /STATISTICS=DESCRIPTIVES.",
    "CROSSTABS g BY h /STATISTICS=CHISQ PHI LAMBDA /CELLS=COUNT EXPECTED.",
    "CORRELATIONS x z y /STATISTICS=DESCRIPTIVES.",
    "NONPAR CORR x z y.",
    "REGRESSION /DEPENDENT y /METHOD=ENTER x z.",
    "T-TEST GROUPS=h(1,2) /VARIABLES=y x.",
    "T-TEST PAIRS=x WITH z.",
    "T-TEST /TESTVAL=5 /VARIABLES=y.",
    "ONEWAY y BY g /STATISTICS=DESCRIPTIVES HOMOGENEITY /POSTHOC=TUKEY.",
    "GLM y BY g h WITH x.",
    "UNIANOVA y BY g WITH x /EMMEANS=TABLES(g).",
    "MANOVA y x BY g(1,3).",
    "LOGISTIC REGRESSION b WITH x z.",
    "NPAR TESTS /M-W=y BY h(1,2).",
    "NPAR TESTS /K-W=y BY g(1,3).",
    "NPAR TESTS /WILCOXON=x WITH z.",
    "NPAR TESTS /CHISQUARE=o.",
    "NPAR TESTS /RUNS(MEDIAN)=y.",
    "NPAR TESTS /K-S(NORMAL)=y.",
    "NPAR TESTS /BINOMIAL=b.",
    "FACTOR /VARIABLES x z y /PRINT=INITIAL EXTRACTION.",
    "RELIABILITY /VARIABLES=x z y /SUMMARY=TOTAL.",
    "DISCRIMINANT /GROUPS=g(1,3) /VARIABLES=x z y.",
    "QUICK CLUSTER x z y /CRITERIA=CLUSTER(2).",
    "NOMREG o BY g WITH x.",
    "PLUM o BY g WITH x.",
    "GENLIN y BY g WITH x.",
    "GENLIN b (REFERENCE=FIRST) BY g WITH x /MODEL g x DISTRIBUTION=BINOMIAL LINK=LOGIT.",
    "CURVEFIT y WITH x.",
    "PARTIAL CORR x WITH y BY z.",
    "COXREG y /STATUS=b(1) /METHOD=ENTER x.",
    "SORT CASES BY x.",
    "TWOSTEP CLUSTER /CONTINUOUS VARIABLES=x z y.",
    "SUMMARIZE /TABLES=x y /CELLS=COUNT MEAN.",
    "CTABLES /TABLE y BY g.",
    "OLAP CUBES y BY g /CELLS=MEAN COUNT.",
    "MODEL PROGRAM a=1 b=1.\nCOMPUTE PRED = a + b*x.\nNLR y WITH x /PRED PRED.",
    "SURVIVAL TABLE=y /INTERVALS=THRU 100 BY 10 /STATUS=b(1).",
    "CATREG VARIABLES=o x /ANALYSIS=o(LEVEL=NOMINAL) x(LEVEL=NUMERIC) /DISCRETIZATION=x(NONE).",
    "VARCOMP y BY g h /RANDOM=g.",
    "MIXED y BY g h WITH x /FIXED=g x /RANDOM=h.",
    "CORRESPONDENCE TABLE=g(1,3) BY o(1,4).",
    "ANOVA y BY g(1,3) h(1,2).",
    "HILOGLINEAR g(1,3) h(1,2) o(1,4) /MAXORDER=2.",
    "LOGLINEAR g(1,3) h(1,2) /DESIGN=g h.",
    "GENLOG g h /MODEL=POISSON /DESIGN=g h.",
    "MULT RESPONSE GROUPS=$m 'm' (g h (1,3)) /FREQUENCIES=$m.",
    "2SLS y WITH x z /INSTRUMENTS=x g.",
    "QUANTILE REGRESSION y WITH x z.",
    "PROBIT b OF o WITH x /LOG=NONE.",
    "ROC y BY b(1).",
    "KNN b BY g WITH x z.",
    "NAIVEBAYES b BY g WITH x z.",
    "TREE b [n] BY g [n] x [s] z [s].",
    "MVA VARIABLES=x z y.",
    "PLS y WITH x z.",
    "HOMALS VARIABLES=g(3) h(2) o(4).",
    "CATPCA VARIABLES=x z y /ANALYSIS=x z y.",
    "REPORT /VARIABLES=y x /BREAK=g /SUMMARY=MEAN.",
    "RATIO STATISTICS x WITH z /PRINT=COD MEAN.",
    "NPTESTS /INDEPENDENT TEST (y) GROUP (h).",
    "WEIGHTED KAPPA g h.",
    "CODEBOOK x y /STATISTICS=ALL.",
    "FREQUENCIES x /FORMAT=NOTABLE /NTILES=4 /STATISTICS=MODE.",
    "DESCRIPTIVES x /SAVE.\nLIST zx.",
    "REGRESSION /STATISTICS=COEFF R ANOVA CHANGE /DEPENDENT y /METHOD=STEPWISE x z /RESIDUALS=DURBIN /SAVE=PRED RESID.\nLIST pre_1 res_1.",
    "GRAPH /SCATTERPLOT=x WITH y.",
    "PPLOT /VARIABLES=y /DISTRIBUTION=NORMAL.",
    "FACTOR /VARIABLES x z y /EXTRACTION=PC /ROTATION=VARIMAX /PRINT=ROTATION.",
    "ALSCAL x z y.",
    "PRINCALS VARIABLES=g(3) h(2) o(4) /ANALYSIS=g h o.",
    "OVERALS VARIABLES=g(3) h(2) o(4) /ANALYSIS=g h o /SETS=3(1,1,1).",
    "ANACOR TABLE=g(1,3) BY o(1,4).",
    "PROPORTIONS b.",
    "BOOTSTRAP.\nDESCRIPTIVES y.",
    "GENLIN y BY g h WITH x /MODEL g h x /REPEATED SUBJECT=g.",
    "GLM y BY g /LMATRIX=g 1 -1 0.",
    "MANOVA y x WITH z BY g(1,3).",
    "SPCHART.",
    "DETECTANOMALY /VARIABLES CATEGORICAL=g CONTINUOUS=x z y.",
    "OPTIMAL BINNING /VARIABLES GUIDE=b BIN=x.",
    "KM y BY g /STATUS=b(1) /PRINT=MEAN.",
    "PARTIAL CORR x y BY z.",
    "GLM y BY g /POSTHOC=g(TUKEY BONFERRONI SCHEFFE LSD SNK DUNCAN GH T2 T3 C DUNNETT GT2 GABRIEL WALLER QREGW FREGW TUKEYB).",
    "UNIANOVA y BY g h /POSTHOC=g h(TUKEY GH) /EMMEANS=TABLES(g*h) COMPARE(g).",
    "ONEWAY y BY g /POSTHOC=SNK DUNCAN GH T2 T3 C DUNNETT GT2 GABRIEL WALLER QREGW FREGW TUKEYB BONFERRONI SIDAK SCHEFFE LSD /STATISTICS=BROWNFORSYTHE WELCH.",
    "ONEWAY y BY g /CONTRAST=1 -1 0 /CONTRAST=1 0 -1 /POLYNOMIAL=2.",
    "EXAMINE y BY g h /PLOT=BOXPLOT HISTOGRAM NPPLOT SPREADLEVEL /STATISTICS=DESCRIPTIVES EXTREME /PERCENTILES.",
    "MEANS y BY g BY h /STATISTICS=ANOVA LINEARITY.",
    "CROSSTABS g BY h BY o /STATISTICS=ALL /CELLS=ALL.",
    "CROSSTABS g BY h /STATISTICS=CMH(1) RISK KAPPA MCNEMAR ETA.",
    "NPAR TESTS /FRIEDMAN=x z y.",
    "NPAR TESTS /COCHRAN=b o.",
    "NPAR TESTS /MCNEMAR=b WITH b.",
    "NPAR TESTS /MEDIAN=y BY g(1,3).",
    "NPAR TESTS /JONCKHEERE=y BY g(1,3).",
    "T-TEST GROUPS=g(1,3) /VARIABLES=y.",
    "REGRESSION /DEPENDENT y /METHOD=STEPWISE x z /STATISTICS=ALL /RESIDUALS=ALL.",
    "LOGISTIC REGRESSION b WITH x z /METHOD=FSTEP(LR) /PRINT=ALL.",
    "NOMREG o BY g h WITH x z /PRINT=ALL.",
    "COXREG y /STATUS=b(1) /METHOD=FSTEP(LR) x z /PRINT=ALL.",
    "KM y BY g /STATUS=b(1) /TEST=LOGRANK BRESLOW TARONE /PLOT=SURVIVAL HAZARD.",
    "FACTOR /VARIABLES x z y /PRINT=ALL /PLOT=EIGEN ROTATION(1 2) /EXTRACTION=ML /ROTATION=PROMAX.",
    "DISCRIMINANT /GROUPS=g(1,3) /VARIABLES=x z y /METHOD=WILKS /STATISTICS=ALL /CLASSIFY=SEPARATE.",
    "CLUSTER x z y /METHOD=AVERAGE /PRINT=DISTANCE CLUSTER(2,3) /PLOT=DENDROGRAM.",
    "QUICK CLUSTER x z y /CRITERIA=CLUSTER(3) /PRINT=ALL.",
    "RELIABILITY /VARIABLES=x z y /MODEL=ALPHA /STATISTICS=ALL /ICC=MODEL(MIXED).",
    "CORRELATIONS x z y /STATISTICS=ALL.",
    "PARTIAL CORR x WITH y BY z /STATISTICS=ALL.",
    "GENLIN b BY g /MODEL g DISTRIBUTION=BINOMIAL LINK=LOGIT /PRINT=ALL.",
    "PLUM o BY g h WITH x /PRINT=ALL.",
    "MIXED y BY g h WITH x /FIXED=g h x /RANDOM=g | SUBJECT(h) /PRINT=SOLUTION TESTCOV.",
    "MANOVA y x z BY g(1,3) /PRINT=ALL.",
    "CORRESPONDENCE TABLE=g(1,3) BY o(1,3) /PRINT=ALL.",
    "PROBIT b OF s WITH x.",
    "CURVEFIT y WITH x /MODEL=ALL.",
    "SURVIVAL TABLE=y BY g(1,3) /INTERVALS=THRU 20 BY 2 /STATUS=b(1).",
    "DESCRIPTIVES x z y /SAVE.",
    "FREQUENCIES g h y /HISTOGRAM /BARCHART /PIECHART /PERCENTILES=10 90 /GROUPED=y.",
    "RANK VARIABLES=y BY g /NTILES(4) /RANK /NORMAL /PROPORTION.",
    "ROC y BY b(1) /PLOT=CURVE /PRINT=SE COORDINATES.",
    "RATIO STATISTICS x WITH z /PRINT=ALL.",
    "UNIANOVA y BY g h WITH x /EMMEANS=TABLES(g) COMPARE ADJ(SIDAK) /PRINT=ALL.",
];

/// The tables of a Markdown text as (title, header cells, rows of cells), pipes unescaped.
fn markdown_tables(text: &str) -> Vec<(String, Vec<String>, Vec<Vec<String>>)> {
    let split = |line: &str| -> Vec<String> {
        let inner = line
            .strip_prefix("| ")
            .and_then(|l| l.strip_suffix(" |"))
            .unwrap_or(line);
        let chars: Vec<char> = inner.chars().collect();
        let (mut cells, mut cell, mut k) = (Vec::new(), String::new(), 0);
        while k < chars.len() {
            if chars[k] == '\\' && chars.get(k + 1) == Some(&'|') {
                cell.push('|');
                k += 2;
            } else if chars[k] == ' '
                && chars.get(k + 1) == Some(&'|')
                && chars.get(k + 2) == Some(&' ')
            {
                cells.push(std::mem::take(&mut cell));
                k += 3;
            } else {
                cell.push(chars[k]);
                k += 1;
            }
        }
        cells.push(cell);
        cells
    };
    let lines: Vec<&str> = text.lines().collect();
    let mut tables = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        match lines[i].strip_prefix("### ") {
            Some(title) if i + 3 < lines.len() && lines[i + 2].starts_with("| ") => {
                let header = split(lines[i + 2]);
                let mut rows = Vec::new();
                let mut k = i + 4;
                while k < lines.len() && lines[k].starts_with("| ") {
                    rows.push(split(lines[k]));
                    k += 1;
                }
                tables.push((title.to_string(), header, rows));
                i = k;
            }
            _ => i += 1,
        }
    }
    tables
}

fn shown(cell: Option<&Data>) -> String {
    match cell {
        Some(Data::String(s)) => s.clone(),
        Some(Data::Float(f)) => format!("{f}"),
        Some(Data::Int(i)) => format!("{i}"),
        _ => String::new(),
    }
}

/// Everything the three forms disagree about for the tables of one run.
fn disagreements(what: &str, source: &str, dir: &std::path::Path) -> Vec<String> {
    let Ok(result) = Session::default().run(source, None) else {
        return Vec::new();
    };
    let tables: Vec<&Table> = result
        .commands
        .iter()
        .flat_map(|c| &c.tables)
        .filter(|t| !t.hidden)
        .collect();
    let mut bad: Vec<String> = Vec::new();
    let charts: usize = result.commands.iter().map(|c| c.charts.len()).sum();

    // Markdown
    let parsed = markdown_tables(&result.output_with(false, false, false));
    if charts == 0 {
        if parsed.len() != tables.len() {
            bad.push(format!(
                "{what}: {} Markdown tables for {}",
                parsed.len(),
                tables.len()
            ));
        } else {
            for (t, (title, header, rows)) in tables.iter().zip(&parsed) {
                if &t.title != title
                    || header.len() != t.columns.len()
                    || rows.len() != t.rows.len()
                {
                    bad.push(format!("{what}: Markdown shape of {}", t.title));
                    continue;
                }
                for (r, row) in rows.iter().enumerate() {
                    for (c, got) in row.iter().enumerate() {
                        let want = cell_text(t, r, c);
                        if got != &want {
                            bad.push(format!(
                                "{what}: Markdown {} r{r}c{c}: {want:?} is {got:?}",
                                t.title
                            ));
                        }
                    }
                }
            }
        }
    }

    // JSON
    let json: serde_json::Value =
        serde_json::from_str(&result.output_with(true, false, false)).expect("JSON");
    let in_json: Vec<&serde_json::Value> = json["commands"]
        .as_array()
        .expect("commands")
        .iter()
        .flat_map(|c| c["tables"].as_array().expect("tables"))
        .filter(|t| !t["hidden"].as_bool().unwrap_or(false))
        .collect();
    if in_json.len() != tables.len() {
        bad.push(format!(
            "{what}: {} JSON tables for {}",
            in_json.len(),
            tables.len()
        ));
    } else {
        for (t, j) in tables.iter().zip(&in_json) {
            let rows = j["rows"].as_array().expect("rows");
            if j["title"].as_str() != Some(&t.title) || rows.len() != t.rows.len() {
                bad.push(format!("{what}: JSON shape of {}", t.title));
                continue;
            }
            for (r, row) in rows.iter().enumerate() {
                for (c, cell) in row.as_array().expect("row").iter().enumerate() {
                    let same = match &t.rows[r][c] {
                        Cell::Number(n) => cell.as_f64() == Some(*n),
                        Cell::Text(s) => cell.as_str() == Some(s),
                        Cell::Empty => cell.is_null(),
                    };
                    if !same {
                        bad.push(format!(
                            "{what}: JSON {} r{r}c{c}: {:?} is {cell}",
                            t.title, t.rows[r][c]
                        ));
                    }
                }
            }
        }
    }

    // the workbook (a run that makes no table has none to read back)
    if tables.is_empty() {
        return bad;
    }
    let path = dir.join("tables.xlsx");
    if let Err(error) = write_xlsx(&path, tables.iter().map(|t| Item::Table(t)), false) {
        bad.push(format!("{what}: the workbook was not written: {error}"));
        return bad;
    }
    let mut book: Xlsx<_> = open_workbook(&path).expect("workbook");
    let names = book.sheet_names();
    let mut seen: Vec<String> = Vec::new();
    for name in &names {
        let valid = !name.is_empty()
            && name.chars().count() <= 31
            && !name.contains(['[', ']', ':', '*', '?', '/', '\\']);
        if !valid || seen.iter().any(|s| s.eq_ignore_ascii_case(name)) {
            bad.push(format!("{what}: sheet name {name:?}"));
        }
        seen.push(name.clone());
    }
    if names.len() != tables.len() {
        bad.push(format!(
            "{what}: {} sheets for {} tables",
            names.len(),
            tables.len()
        ));
        return bad;
    }
    for (t, name) in tables.iter().zip(&names) {
        let range = book.worksheet_range(name).expect("sheet");
        let at = |r: usize, c: usize| range.get_value((r as u32, c as u32));
        let title_rows = usize::from(!t.title.is_empty());
        if title_rows == 1 && shown(at(0, 0)) != t.title {
            bad.push(format!("{what}: workbook title of {}", t.title));
        }
        let headers = header_rows(t);
        for (line, cells) in headers.iter().enumerate() {
            for cell in cells
                .iter()
                .filter(|c| c.first >= t.row_headers && !c.label.is_empty())
            {
                if shown(at(title_rows + line, cell.first)) != cell.label {
                    bad.push(format!(
                        "{what}: workbook header {:?} of {}",
                        cell.label, t.title
                    ));
                }
            }
        }
        let body = title_rows + headers.len();
        for (r, row) in t.rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let got = at(body + r, c);
                let text = cell_text(t, r, c);
                let ok = match cell {
                    Cell::Number(n) if c >= t.row_headers && n.is_finite() => match got {
                        Some(Data::Float(f)) => (f - n).abs() <= 1e-6 * n.abs().max(1.0),
                        Some(Data::Int(i)) => (*i as f64 - n).abs() <= 1e-6 * n.abs().max(1.0),
                        Some(Data::String(s)) => s == &text,
                        _ => false,
                    },
                    Cell::Text(s) if c >= t.row_headers => shown(got) == *s || shown(got) == text,
                    Cell::Text(s) if c < t.row_headers => {
                        // a label repeated down a column is one merged cell, shown on its first row
                        let first = r == 0 || t.rows[r - 1][c] != t.rows[r][c];
                        s.is_empty() || !first || shown(got) == *s
                    }
                    Cell::Empty if c >= t.row_headers => matches!(got, None | Some(Data::Empty)),
                    _ => true,
                };
                if !ok {
                    bad.push(format!(
                        "{what}: workbook {} r{r}c{c}: {:?} is {got:?}",
                        t.title, cell
                    ));
                }
            }
        }
        if let Some(caption) = &t.caption {
            let from = body + t.rows.len();
            if !(from..from + 3).any(|r| shown(at(r, 0)) == *caption) {
                bad.push(format!("{what}: workbook caption of {}", t.title));
            }
        }
    }
    bad
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("statscraft-output-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn json_markdown_and_workbook_show_the_same_tables() {
    let dir = scratch("tables");
    let mut bad = Vec::new();
    for setting in ["", "SET DECIMAL=COMMA.\n"] {
        for command in COMMANDS {
            // a file written or read by the command is not what is compared here
            if ["OUTFILE", "SAVE ", "GET ", "EXPORT", "IMPORT"]
                .iter()
                .any(|w| command.contains(w))
            {
                continue;
            }
            let source = format!("{DATA}{setting}{command}\n");
            bad.extend(disagreements(command, &source, &dir));
        }
    }
    bad.sort();
    bad.dedup();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn labels_the_workbook_and_markdown_must_cope_with_do_not_break_them() {
    let source = "DATA LIST LIST(',') /g (F1) income (F6.2) tax (F6.2).
BEGIN DATA
1,10.5,2.1
2,11.5,2.3
1,12.5,2.9
2,13.5,3.1
1,14.5,3.3
2,15.5,3.9
END DATA.
VARIABLE LABELS income 'Income [USD]: 2020/21 *x? | pipe' tax 'A very long variable label that goes on and on and on and on and on and on and on'.
VALUE LABELS g 1 'pipe | one' 2 'two ''quoted'' <b>bold</b> & more'.
MEANS income BY g.
DESCRIPTIVES income tax.
FREQUENCIES g.
REGRESSION /DEPENDENT tax /METHOD=ENTER income.
GLM tax BY g WITH income.
ONEWAY income BY g /STATISTICS=DESCRIPTIVES.
T-TEST GROUPS=g(1,2) /VARIABLES=income tax.
CORRELATIONS income tax.
";
    let dir = scratch("labels");
    let bad = disagreements("labels", source, &dir);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // and with every table on one sheet
    let result = Session::default().run(source, None).unwrap();
    let tables: Vec<&Table> = result.commands.iter().flat_map(|c| &c.tables).collect();
    write_xlsx(
        &dir.join("one.xlsx"),
        tables.iter().map(|t| Item::Table(t)),
        true,
    )
    .expect("one sheet");
}
