//! MATRIX ... END MATRIX: synthetic programs with exact expected matrices. The expected values
//! follow from the rules of the language: elementwise operators with scalar expansion, the
//! matrix product and power, the definitions of the functions, and closed forms for the decompositions of small matrices (the symmetric 2 x 2 matrix
//! {a, b; b, a} has the eigenvalues a + b and a - b with the vectors (1, 1) and (-1, 1) over
//! the square root of 2).

use statscraft_data::{Dataset, Values};
use statscraft_engine::session::Session;
use statscraft_engine::{Cell, Table};
use std::path::PathBuf;

fn run(source: &str) -> (Session, Vec<Table>, Vec<String>) {
    let mut session = Session::default();
    let result = session
        .run(source, None)
        .unwrap_or_else(|e| panic!("{source}\n{e:?}"));
    let tables = result.commands.iter().flat_map(|c| c.tables.clone());
    let warnings = result.commands.iter().flat_map(|c| c.warnings.clone());
    (session, tables.collect(), warnings.collect())
}

fn fails(source: &str) -> String {
    let errors = Session::default().run(source, None).unwrap_err();
    errors
        .iter()
        .map(|e| e.text())
        .collect::<Vec<_>>()
        .join(" | ")
}

/// The tables of a matrix program.
fn matrix(body: &str) -> Vec<Table> {
    run(&format!("MATRIX.\n{body}\nEND MATRIX.\n")).1
}

/// The numbers of a PRINT table, by rows.
fn numbers(table: &Table) -> Vec<Vec<f64>> {
    table
        .rows
        .iter()
        .map(|row| {
            row[1..]
                .iter()
                .map(|c| match c {
                    Cell::Number(n) => *n,
                    other => panic!("{}: not a number: {other:?}", table.title),
                })
                .collect()
        })
        .collect()
}

fn texts(table: &Table) -> Vec<Vec<String>> {
    table
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|c| match c {
                    Cell::Text(t) => t.clone(),
                    Cell::Number(n) => n.to_string(),
                    Cell::Empty => String::new(),
                })
                .collect()
        })
        .collect()
}

fn close(actual: &[Vec<f64>], expected: &[&[f64]], what: &str) {
    assert_eq!(actual.len(), expected.len(), "{what}: rows of {actual:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert_eq!(a.len(), e.len(), "{what}: columns of {actual:?}");
        for (x, y) in a.iter().zip(e.iter()) {
            assert!(
                (x - y).abs() <= 1e-10 * y.abs().max(1.0),
                "{what}: {actual:?} != {expected:?}"
            );
        }
    }
}

/// PRINTs each expression and checks the matrices it gives.
fn check(cases: &[(&str, &[&[f64]])]) {
    let body: String = cases
        .iter()
        .map(|(e, _)| format!("PRINT ({e}).\n"))
        .collect();
    let tables = matrix(&body);
    assert_eq!(tables.len(), cases.len());
    for ((expr, expected), table) in cases.iter().zip(&tables) {
        close(&numbers(table), expected, expr);
    }
}

fn folder(case: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("statscraft-matrix-{}-{case}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn cases(data: &Dataset) -> Vec<String> {
    (0..data.case_count())
        .map(|case| {
            let fields: Vec<String> = data
                .variables()
                .map(|v| match v.values() {
                    Values::Numeric(x) => x.get(case).map_or(".".into(), |x| x.to_string()),
                    Values::String(s) => s.get(case).trim_end().to_string(),
                })
                .collect();
            fields.join(" ")
        })
        .collect()
}

fn names(data: &Dataset) -> Vec<String> {
    data.variable_names().map(str::to_string).collect()
}

const R2: f64 = std::f64::consts::FRAC_1_SQRT_2;

#[test]
fn elementwise_operators_expand_scalars() {
    let tables = matrix(
        "COMPUTE P = {2, 0, 5; 1, 3, 4}.\nCOMPUTE Q = P + 10.\nCOMPUTE R = P &** 3.\n\
         COMPUTE S = 3 &** P.\nCOMPUTE G = P > 2.\nCOMPUTE H = (R &/ 4) >= Q.\n\
         PRINT Q.\nPRINT R.\nPRINT S.\nPRINT G.\nPRINT H.",
    );
    close(
        &numbers(&tables[0]),
        &[&[12.0, 10.0, 15.0], &[11.0, 13.0, 14.0]],
        "Q",
    );
    close(
        &numbers(&tables[1]),
        &[&[8.0, 0.0, 125.0], &[1.0, 27.0, 64.0]],
        "R",
    );
    close(
        &numbers(&tables[2]),
        &[&[9.0, 1.0, 243.0], &[3.0, 27.0, 81.0]],
        "S",
    );
    close(
        &numbers(&tables[3]),
        &[&[0.0, 0.0, 1.0], &[0.0, 1.0, 1.0]],
        "G",
    );
    // R/4 = 2 0 31.25 .25 6.75 16 against Q = 12 10 15 11 13 14
    close(
        &numbers(&tables[4]),
        &[&[0.0, 0.0, 1.0], &[0.0, 0.0, 1.0]],
        "H",
    );
    assert_eq!(tables[0].title, "Q");
    assert_eq!(tables[0].columns, ["", "col1", "col2", "col3"]);
    assert_eq!(texts(&tables[0])[1][0], "row2");
}

#[test]
fn compute_builds_scalars_products_flags_and_joined_columns() {
    let tables = matrix(
        "COMPUTE E1 = 2.71828183.\nCOMPUTE M = {2, 1; 0, 3}.\nCOMPUTE MSQ = M * M.\n\
         COMPUTE VALS = {.4; 3; 1}.\nCOMPUTE BIG = VALS >= 1.\n\
         COMPUTE ACT = {4; 7}.\nCOMPUTE FIT = {5; 6}.\nCOMPUTE DIFF = ACT - FIT.\n\
         COMPUTE ALLC = {ACT, FIT, DIFF}.\n\
         PRINT E1.\nPRINT MSQ.\nPRINT BIG.\nPRINT ALLC.",
    );
    close(
        &numbers(&tables[0]),
        &[&["2.71828183".parse::<f64>().unwrap()]],
        "E1",
    );
    close(&numbers(&tables[1]), &[&[4.0, 5.0], &[0.0, 9.0]], "MSQ");
    close(&numbers(&tables[2]), &[&[0.0], &[1.0], &[1.0]], "BIG");
    close(
        &numbers(&tables[3]),
        &[&[4.0, 5.0, -1.0], &[7.0, 6.0, 1.0]],
        "ALLC",
    );
}

#[test]
fn read_a_file_and_print_the_large_eigenvalues() {
    let dir = folder("eigen");
    // two blocks {4,2;2,1} and {2,1;1,2}: eigenvalues 5 0 and 3 1
    let rows = ["4 2 0 0", "2 1 0 0", "0 0 2 1", "0 0 1 2"];
    std::fs::write(dir.join("symm.txt"), rows.join("\n")).unwrap();
    let (_, tables, _) = run(&format!(
        "FILE HANDLE SYMFILE /NAME='{}'.\n\
         MATRIX.\n\
         READ S /FILE=SYMFILE /FIELD=1 TO 40 /SIZE={{4,4}}.\n\
         CALL EIGEN(S, VECS, VALS).\n\
         LOOP K = 1 TO NROW(VALS).\n\
         DO IF VALS(K) > 1.5.\n\
         PRINT VALS(K) /TITLE='Root' /SPACE=2.\n\
         PRINT T(VECS(:, K)) /TITLE='Vector'.\n\
         END IF.\n\
         END LOOP.\n\
         END MATRIX.",
        dir.join("symm.txt").display()
    ));
    let titles: Vec<&str> = tables.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(titles, ["Root", "Vector", "Root", "Vector"]);
    close(&numbers(&tables[0]), &[&[5.0]], "first eigenvalue");
    let (a, b) = (2.0 / 5f64.sqrt(), 1.0 / 5f64.sqrt());
    close(
        &numbers(&tables[1]),
        &[&[a, b, 0.0, 0.0]],
        "first eigenvector",
    );
    close(&numbers(&tables[2]), &[&[3.0]], "second eigenvalue");
    close(
        &numbers(&tables[3]),
        &[&[0.0, 0.0, R2, R2]],
        "second eigenvector",
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn strings_print_with_a_format_and_labels_name_rows_and_columns() {
    let tables = matrix(
        "COMPUTE HEADS={\"Before\", \"After\", \"Change\"}.\nPRINT HEADS /FORMAT=A6.\n\
         PRINT {1, 2; 3, 4} /RLABELS=first, 'second' /CLABELS='x'.\n\
         COMPUTE NAMES = {'alpha'; 'beta'}.\nPRINT {5, 6} /CNAMES=NAMES /FORMAT=F4.1 /TITLE='Named'.\n\
         PRINT /TITLE='Only a title'.",
    );
    assert_eq!(texts(&tables[0]), [["row1", "Before", "After", "Change"]]);
    assert_eq!(tables[1].columns, ["", "x", ""]);
    assert_eq!(texts(&tables[1])[0][0], "FIRST");
    assert_eq!(texts(&tables[1])[1][0], "second");
    assert_eq!(tables[2].title, "Named");
    assert_eq!(tables[2].columns, ["", "alpha", "beta"]);
    assert_eq!(tables[2].formats[0][1], "F4.1");
    assert_eq!(tables[3].title, "Only a title");
    assert!(tables[3].rows.is_empty());
}

#[test]
fn a_string_over_eight_bytes_is_cut_after_a_whole_character_and_saves() {
    let dir = folder("utf8");
    let (_, tables, _) = run(&format!(
        "CD '{}'.\nMATRIX.\nCOMPUTE S = {{\"Estimated\", \"aõõõõ\", \"Põlva\"}}.\nPRINT S /FORMAT=A8.\n\
         SAVE S /OUTFILE='s.sav' /STRINGS=COL1, COL2, COL3.\nEND MATRIX.",
        dir.display()
    ));
    // õ takes 2 bytes in UTF-8: a and three of them are 7 bytes, a fourth would make 9
    assert_eq!(texts(&tables[0]), [["row1", "Estimate", "aõõõ", "Põlva"]]);
    let saved = Dataset::read_sav(dir.join("s.sav")).unwrap();
    assert_eq!(cases(&saved), ["Estimate aõõõ Põlva"]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_power_of_ten_scales_a_wide_range_of_values() {
    let tables = matrix(
        "COMPUTE W = {.0000000002841, 5.937, 4120000000}.\n\
         PRINT W /TITLE \"Scaled\".\n\
         PRINT W /FORMAT \"E13\" /TITLE \"In E13\".",
    );
    // a power of 10 lets the largest value show; small values become 0
    assert_eq!(
        tables[0].caption.as_deref(),
        Some("The values are shown divided by 10**9")
    );
    close(
        &numbers(&tables[0]),
        &[&[2.841e-19, 5.937e-9, 4.12]],
        "scaled",
    );
    assert_eq!(statscraft_engine::cell_text(&tables[0], 0, 1), ".000000000");
    assert_eq!(statscraft_engine::cell_text(&tables[0], 0, 2), ".000000006");
    assert_eq!(tables[1].caption, None);
    close(
        &numbers(&tables[1]),
        &[&[2.841e-10, 5.937, 4.12e9]],
        "exact",
    );
    // an E format without decimals fills its width with them
    assert_eq!(tables[1].formats[0][1], "E13.5");
}

#[test]
fn control_flow_and_break() {
    let tables = matrix(
        "COMPUTE LIST = {4; 9; 16; 25; 36}.\nCOMPUTE WANT = 25.\n\
         LOOP POS = 1, NROW(LIST).\nDO IF (LIST(POS) = WANT).\nBREAK.\nEND IF.\nEND LOOP.\n\
         PRINT POS.\n\
         COMPUTE S = 0.\nLOOP I = 1 TO 10 BY 3.\nDO IF I = 4.\nCOMPUTE S = S + 100.\n\
         ELSE IF I > 6.\nCOMPUTE S = S + 1000.\nELSE.\nCOMPUTE S = S + 1.\nEND IF.\nEND LOOP.\n\
         PRINT {S, I}.\n\
         COMPUTE K = 0.\nLOOP IF K < 5.\nCOMPUTE K = K + 2.\nEND LOOP.\nPRINT K.\n\
         COMPUTE N = 0.\nLOOP.\nCOMPUTE N = N + 1.\nEND LOOP IF N >= 7.\nPRINT N.\n\
         COMPUTE D = 0.\nLOOP J = 5 TO 1 BY -2.\nCOMPUTE D = D * 10 + J.\nEND LOOP.\nPRINT D.\n\
         COMPUTE Z = 0.\nLOOP J = 1 TO 0.\nCOMPUTE Z = 1.\nEND LOOP.\nPRINT Z.\n\
         LOOP Q = 5 TO 1.\nEND LOOP.\nPRINT Q.\n\
         LOOP F = 2.9 TO 7.9 BY 2.5.\nEND LOOP.\nPRINT F.\n\
         LOOP E = 1 TO 5.\nEND LOOP IF E = 3.\nPRINT E.",
    );
    close(&numbers(&tables[0]), &[&[4.0]], "POS");
    // I = 1, 4, 7, 10: 1 + 100 + 1000 + 1000; a normal end leaves the index one step past the
    // last trip, 10 + 3
    close(&numbers(&tables[1]), &[&[2101.0, 13.0]], "S and I");
    close(&numbers(&tables[2]), &[&[6.0]], "K");
    close(&numbers(&tables[3]), &[&[7.0]], "N");
    close(&numbers(&tables[4]), &[&[531.0]], "D");
    close(&numbers(&tables[5]), &[&[0.0]], "Z");
    // a loop that runs no trip still creates its index with the first value
    close(&numbers(&tables[6]), &[&[5.0]], "Q");
    // 2 TO 7 BY 2 after truncation runs 2, 4 and 6 and ends at 8
    close(&numbers(&tables[7]), &[&[8.0]], "F");
    // END LOOP IF leaves the value of the trip that ended the loop
    close(&numbers(&tables[8]), &[&[3.0]], "E");
}

#[test]
fn every_loop_stops_at_mxloops_with_a_warning() {
    let (_, tables, warnings) = run(
        "MATRIX.\nCOMPUTE N = 0.\nLOOP I = 1 TO 100.\nCOMPUTE N = N + 1.\nEND LOOP.\nPRINT {N, I}.\nEND MATRIX.",
    );
    // the 40th trip moved the index on to 41 before the limit stopped the next one
    close(&numbers(&tables[0]), &[&[40.0, 41.0]], "N and I");
    assert_eq!(
        warnings,
        ["the LOOP on line 3 stopped after 40 iterations, the limit SET MXLOOPS gives"]
    );
    let (_, tables, warnings) = run(
        "SET MXLOOPS=200.\nMATRIX.\nCOMPUTE N = 0.\nLOOP I = 1 TO 100.\nCOMPUTE N = N + 1.\nEND LOOP.\nPRINT N.\nEND MATRIX.",
    );
    close(&numbers(&tables[0]), &[&[100.0]], "N");
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn indexes_take_and_set_parts() {
    let tables = matrix(
        "COMPUTE M = MAKE(3, 3, 0).\nCOMPUTE M(2, :) = {1, 2, 3}.\nCOMPUTE M(:, 3) = 9.\n\
         COMPUTE M({1, 3}, {1, 2}) = {7, 8; 5, 6}.\nPRINT M.\n\
         CALL SETDIAG(M, {-1, -2}).\nPRINT M.\nCALL SETDIAG(M, 0).\nPRINT DIAG(M).\n\
         COMPUTE V = {10, 20, 30, 40}.\nPRINT V(2:3).\nPRINT V({4, 1}).\nCOMPUTE W = T(V).\n\
         PRINT W(2:3).\nCOMPUTE W(4) = -1.\nPRINT T(W).\nPRINT M(2:3, :).",
    );
    close(
        &numbers(&tables[0]),
        &[&[7.0, 8.0, 9.0], &[1.0, 2.0, 9.0], &[5.0, 6.0, 9.0]],
        "M",
    );
    close(
        &numbers(&tables[1]),
        &[&[-1.0, 8.0, 9.0], &[1.0, -2.0, 9.0], &[5.0, 6.0, 9.0]],
        "SETDIAG",
    );
    close(
        &numbers(&tables[2]),
        &[&[0.0], &[0.0], &[0.0]],
        "SETDIAG scalar",
    );
    close(&numbers(&tables[3]), &[&[20.0, 30.0]], "row vector part");
    close(&numbers(&tables[4]), &[&[40.0, 10.0]], "reordered");
    close(
        &numbers(&tables[5]),
        &[&[20.0], &[30.0]],
        "column vector part",
    );
    close(
        &numbers(&tables[6]),
        &[&[10.0, 20.0, 30.0, -1.0]],
        "set one element",
    );
    close(
        &numbers(&tables[7]),
        &[&[1.0, 0.0, 9.0], &[5.0, 6.0, 0.0]],
        "rows",
    );
}

#[test]
fn the_function_library() {
    let s = 2f64.sqrt();
    check(&[
        ("ABS({-1, 2})", &[&[1.0, 2.0]]),
        (
            "{ALL({1, 0}), ANY({1, 0}), ALL({1, -2}), ANY({0, 0})}",
            &[&[0.0, 1.0, 1.0, 0.0]],
        ),
        ("ARSIN(1) * 2 - ARTAN(1) * 4", &[&[0.0]]),
        ("COS(0) + SIN(0)", &[&[1.0]]),
        (
            "BLOCK({1}, {2, 3; 4, 5})",
            &[&[1.0, 0.0, 0.0], &[0.0, 2.0, 3.0], &[0.0, 4.0, 5.0]],
        ),
        ("CHOL({4, 2; 2, 5})", &[&[2.0, 1.0], &[0.0, 2.0]]),
        (
            "{CMAX({1, 5; 3, 2}); CMIN({1, 5; 3, 2}); CSUM({1, 5; 3, 2}); CSSQ({1, 5; 3, 2})}",
            &[&[3.0, 5.0], &[1.0, 2.0], &[4.0, 7.0], &[10.0, 29.0]],
        ),
        (
            "{RMAX({1, 5; 3, 2}), RMIN({1, 5; 3, 2}), RSUM({1, 5; 3, 2}), RSSQ({1, 5; 3, 2})}",
            &[&[5.0, 1.0, 6.0, 26.0], &[3.0, 2.0, 5.0, 13.0]],
        ),
        (
            "{MMAX({1, 5; 3, 2}), MMIN({1, 5; 3, 2}), MSUM({1, 5; 3, 2}), MSSQ({1, 5; 3, 2})}",
            &[&[5.0, 1.0, 11.0, 39.0]],
        ),
        (
            "DESIGN({3, 5; 1, 5; 3, 5; 2, 5})",
            &[
                &[0.0, 0.0, 1.0],
                &[1.0, 0.0, 0.0],
                &[0.0, 0.0, 1.0],
                &[0.0, 1.0, 0.0],
            ],
        ),
        ("{DET({1, 2; 3, 4}), DET({2, 4; 1, 2})}", &[&[-2.0, 0.0]]),
        ("DIAG({1, 2, 3; 4, 5, 6})", &[&[1.0], &[5.0]]),
        ("EVAL({2, 1; 1, 2})", &[&[3.0], &[1.0]]),
        ("EXP(0) + LN(1) + LG10(100)", &[&[3.0]]),
        (
            "GINV({1, 2; 3, 4; 5, 6})",
            &[
                &[-4.0 / 3.0, -1.0 / 3.0, 2.0 / 3.0],
                &[13.0 / 12.0, 1.0 / 3.0, -5.0 / 12.0],
            ],
        ),
        (
            "GRADE({3, 1, 3; 2, 5, 1})",
            &[&[4.0, 1.0, 5.0], &[3.0, 6.0, 2.0]],
        ),
        (
            "RNKORDER({3, 1, 3; 2, 5, 1})",
            &[&[4.5, 1.5, 4.5], &[3.0, 6.0, 1.5]],
        ),
        ("GSCH({3, 4, 1; 4, -3, 1})", &[&[0.6, 0.8], &[0.8, -0.6]]),
        ("IDENT(2, 3)", &[&[1.0, 0.0, 0.0], &[0.0, 1.0, 0.0]]),
        ("IDENT(2)", &[&[1.0, 0.0], &[0.0, 1.0]]),
        ("INV({4, 7; 2, 6})", &[&[0.6, -0.7], &[-0.2, 0.4]]),
        ("KRONEKER({1, 2}, {1; 10})", &[&[1.0, 2.0], &[10.0, 20.0]]),
        (
            "MAGIC(3)",
            &[&[8.0, 1.0, 6.0], &[3.0, 5.0, 7.0], &[4.0, 9.0, 2.0]],
        ),
        ("MAKE(2, 2, 7)", &[&[7.0, 7.0], &[7.0, 7.0]]),
        ("MDIAG({1, 2})", &[&[1.0, 0.0], &[0.0, 2.0]]),
        ("MOD({-7, 7, 7.5}, 3)", &[&[-1.0, 1.0, 1.5]]),
        ("{NCOL({1, 2, 3}), NROW({1, 2, 3})}", &[&[3.0, 1.0]]),
        (
            "{RANK({1, 2; 2, 4}), RANK(IDENT(3)), RANK({1, 2, 3; 4, 5, 6})}",
            &[&[1.0, 3.0, 2.0]],
        ),
        (
            "RESHAPE({1:6}, 3, 2)",
            &[&[1.0, 2.0], &[3.0, 4.0], &[5.0, 6.0]],
        ),
        (
            "RND({-2.5, -1.4, 0.5, 1.5, 2.6})",
            &[&[-3.0, -1.0, 1.0, 2.0, 3.0]],
        ),
        ("TRUNC({-2.7, 2.7})", &[&[-2.0, 2.0]]),
        ("SOLVE({2, 1; 1, 3}, {3; 5})", &[&[0.8], &[1.4]]),
        ("SQRT({4, 2})", &[&[2.0, s]]),
        ("SSCP({1, 2; 3, 4})", &[&[10.0, 14.0], &[14.0, 20.0]]),
        ("SVAL({3, 0; 0, -4; 0, 0})", &[&[4.0], &[3.0]]),
        (
            "SWEEP({4, 2, 1; 2, 5, 3; 1, 3, 6}, 2)",
            &[&[3.2, -0.4, -0.2], &[0.4, 0.2, 0.6], &[-0.2, -0.6, 4.2]],
        ),
        ("SWEEP({0, 2; 3, 4}, 1)", &[&[0.0, 0.0], &[0.0, 4.0]]),
        ("TRACE({1, 2; 3, 4})", &[&[5.0]]),
        ("TRANSPOS({1, 2})", &[&[1.0], &[2.0]]),
        ("{1, 2; 3, 4} ** 2", &[&[7.0, 10.0], &[15.0, 22.0]]),
        ("{1, 2; 3, 4} ** -1", &[&[-2.0, 1.0], &[1.5, -0.5]]),
        ("{1, 2; 3, 4} ** 0", &[&[1.0, 0.0], &[0.0, 1.0]]),
        ("-2 ** 2", &[&[4.0]]),
        ("{1, 2; 3, 4} * {5; 6}", &[&[17.0], &[39.0]]),
        ("{1, 2} / {4, 8}", &[&[0.25, 0.25]]),
        (
            "{1:7:2; 2:11:3}",
            &[&[1.0, 3.0, 5.0, 7.0], &[2.0, 5.0, 8.0, 11.0]],
        ),
        ("{5:1:-2, 1.9:3.2}", &[&[5.0, 3.0, 1.0, 1.0, 2.0, 3.0]]),
        ("NOT {1, 0, -1}", &[&[0.0, 1.0, 1.0]]),
        ("{1, 0, 1} XOR {1, 1, 0}", &[&[0.0, 1.0, 1.0]]),
        ("{1, 2} <> {1, 3} OR 0", &[&[0.0, 1.0]]),
        ("CDFNORM(0) + PROBIT(.5)", &[&[0.5]]),
        ("CDF.UNIFORM({0, 1, 2}, 0, 4)", &[&[0.0, 0.25, 0.5]]),
        (
            "PDF.BINOM({0, 1, 2}, 2, {.5, .5, .5})",
            &[&[0.25, 0.5, 0.25]],
        ),
        ("IDF.EXP(1 - EXP(-2), 1)", &[&[2.0]]),
        (
            "CHICDF(2, 2) - CDF.CHISQ(2, 2) + TCDF(0, 3) + FCDF(0, 1, 1)",
            &[&[0.5]],
        ),
    ]);
}

/// Each element within `tolerance` of the expected one, relative to its own size.
fn relatively_close(actual: &[Vec<f64>], expected: &[&[f64]], tolerance: f64, what: &str) {
    assert_eq!(actual.len(), expected.len(), "{what}: rows of {actual:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert_eq!(a.len(), e.len(), "{what}: columns of {actual:?}");
        for (x, y) in a.iter().zip(e.iter()) {
            assert!(
                (x - y).abs() <= tolerance * y.abs(),
                "{what}: {actual:?} != {expected:?}"
            );
        }
    }
}

#[test]
fn inverses_do_not_depend_on_the_units_of_the_columns() {
    // invented data: a constant, a revenue in euros and a share; the coefficients of the least
    // squares fit are those of R's lm (lab oracle matrix-f1/f1_units.R)
    let tables = matrix(
        "COMPUTE x = {1, 2812000, 0.31; 1, 7230500, 0.47; 1, 4977250, 0.38; 1, 6104800, 0.52; 1, 3659300, 0.24; 1, 8391700, 0.58; 1, 5026400, 0.44; 1, 2888150, 0.29}.\n\
         COMPUTE y = {12.4; 15.1; 13.2; 15.9; 11.0; 17.3; 14.6; 12.1}.\n\
         PRINT (INV(SSCP(x)) * T(x) * y) /FORMAT=E20.12.\n\
         PRINT (SOLVE(SSCP(x), T(x) * y)) /FORMAT=E20.12.\n\
         PRINT ((SSCP(x) ** -1) * T(x) * y) /FORMAT=E20.12.\n\
         PRINT (INV({1E7, 0; 0, 1E-7})) /FORMAT=E20.12.\n\
         PRINT (SOLVE({1E7, 0; 0, 1E-7}, {1; 1})) /FORMAT=E20.12.",
    );
    let coefficients: &[&[f64]] = &[
        &[6.71742576892101],
        &[-2.49164365509199e-08],
        &[18.2304683337935],
    ];
    for (table, what) in tables.iter().zip(["INV", "SOLVE", "** -1"]) {
        relatively_close(&numbers(table), coefficients, 1e-9, what);
    }
    // the inverse of a diagonal matrix is the reciprocals of its diagonal
    relatively_close(
        &numbers(&tables[3]),
        &[&[1e-7, 0.0], &[0.0, 1e7]],
        1e-15,
        "INV diagonal",
    );
    relatively_close(
        &numbers(&tables[4]),
        &[&[1e-7], &[1e7]],
        1e-15,
        "SOLVE diagonal",
    );
    // a singular matrix in mixed units is still singular: its second row is 1E-7 times its first
    for (expression, message) in [
        ("INV({1, 1E7; 1E-7, 1})", "INV needs a nonsingular matrix"),
        (
            "SOLVE({1, 1E7; 1E-7, 1}, {1; 1})",
            "SOLVE needs a nonsingular first argument",
        ),
        (
            "{1, 1E7; 1E-7, 1} ** -1",
            "** with a negative power needs a nonsingular matrix",
        ),
        (
            "INV({2E-9, 4E-9; 1E6, 2E6})",
            "INV needs a nonsingular matrix",
        ),
    ] {
        let error = fails(&format!("MATRIX.\nPRINT ({expression}).\nEND MATRIX."));
        assert!(error.contains(message), "{expression}: {error}");
    }
}

#[test]
fn call_eigen_and_svd() {
    let tables = matrix(
        "CALL EIGEN({3, 1; 1, 3}, V, E).\nPRINT V.\nPRINT E.\n\
         CALL SVD({3, 0; 0, -4; 0, 0}, U, Q, W).\nPRINT U.\nPRINT Q.\nPRINT W.\nPRINT (U * Q * T(W)).",
    );
    close(
        &numbers(&tables[0]),
        &[&[R2, -R2], &[R2, R2]],
        "eigenvectors",
    );
    close(&numbers(&tables[1]), &[&[4.0], &[2.0]], "eigenvalues");
    // U is 3 x 3, Q has the shape of the matrix, V is 2 x 2
    assert_eq!(numbers(&tables[2]).len(), 3);
    close(
        &numbers(&tables[3]),
        &[&[4.0, 0.0], &[0.0, 3.0], &[0.0, 0.0]],
        "Q",
    );
    close(&numbers(&tables[4]), &[&[0.0, 1.0], &[1.0, 0.0]], "V");
    close(
        &numbers(&tables[5]),
        &[&[3.0, 0.0], &[0.0, -4.0], &[0.0, 0.0]],
        "U Q T(V)",
    );
}

/// A missing (0/0) or infinite (1/0) element leaves no decomposition or system to trust, as the
/// recorded GINV rule says: INV, ** with a negative power, CHOL, EVAL, SVAL and the CALL forms are
/// missing throughout, not missing in some cells and a number in others (CHOL({4, NaN; NaN, 9})
/// gave 2 in its corner, and {1, Inf; 0, 1} was called singular). SOLVE is missing throughout
/// for such a first argument and in the columns whose right-hand side holds one; each column is
/// its own system (2 x1 + x2 = 1, x2 = 2 gives -0.5 and 2). ALL and ANY count a missing element
/// as false, as AND does: ALL({1, NaN}) = 0, ANY({0, NaN}) = 0.
#[test]
fn a_missing_or_infinite_element_leaves_no_decomposition() {
    let tables = matrix(
        "COMPUTE z = 0.
COMPUTE n = z/z.
COMPUTE m = {1, n; 0, 1}.
PRINT SOLVE(m, {1; 2}).
PRINT SOLVE({1, 1/z; 0, 1}, {1; 2}).
PRINT SOLVE({2, 1; 0, 1}, {1, 1; n, 2}).
PRINT SOLVE({2, 0; 0, 4}, {2; 1/z}).
PRINT SOLVE({2, 1; 0, 1}, {1; 2}).
PRINT INV(m).
PRINT (m ** (-1)).
PRINT CHOL({4, n; n, 9}).
PRINT CHOL({4, 0; 0, 1/z}).
PRINT SVAL({3, 0, 0; 0, 2, 0; 0, 0, n}).
PRINT SVAL({1, 1/z; 2, 3}).
PRINT EVAL({3, 0, 0; 0, 2, 0; 0, 0, n}).
CALL EIGEN({3, 0; 0, n}, V, E).
PRINT V.
PRINT E.
CALL SVD({3, 0; 0, n}, U, Q, W).
PRINT Q.
PRINT ({ALL({1, n}), ANY({0, n}), ANY({1, n}), ALL({1, -2})}).",
    );
    let got: Vec<String> = tables
        .iter()
        .map(|t| {
            texts(t)
                .iter()
                .map(|row| row[1..].join(" "))
                .collect::<Vec<_>>()
                .join("; ")
        })
        .collect();
    assert_eq!(
        got,
        [
            "NaN; NaN",
            "NaN; NaN",
            "NaN -0.5; NaN 2",
            "NaN; NaN",
            "-0.5; 2",
            "NaN NaN; NaN NaN",
            "NaN NaN; NaN NaN",
            "NaN NaN; NaN NaN",
            "NaN NaN; NaN NaN",
            "NaN; NaN; NaN",
            "NaN; NaN",
            "NaN; NaN; NaN",
            "NaN NaN; NaN NaN",
            "NaN; NaN",
            "NaN NaN; NaN NaN",
            "0 0 1 1"
        ]
    );
}

#[test]
fn singular_values_rank_and_ginv_of_very_large_or_small_matrices() {
    // {2, 1; 1, 2} times s has the singular values 3 s and s and the inverse
    // {2, -1; -1, 2} / (3 s); {1, 1; 1, 1} times s has rank 1 and the Moore-Penrose inverse
    // {1, 1; 1, 1} / (4 s) (R's svd, qr and MASS::ginv, lab oracle matrix-f6/f6_svd.R)
    let tables = matrix(
        "PRINT (SVAL({2, 1; 1, 2} * 1E80)) /FORMAT=E20.12.\n\
         PRINT (RANK({1, 1; 1, 1} * 1E80)).\n\
         PRINT (GINV({1, 1; 1, 1} * 1E80)) /FORMAT=E20.12.\n\
         PRINT (SVAL({2, 1; 1, 2} * 1E-165)) /FORMAT=E20.12.\n\
         PRINT (RANK({1, 1; 1, 1} * 1E-165)).\n\
         PRINT (GINV({2, 1; 1, 2} * 1E-165)) /FORMAT=E20.12.\n\
         CALL SVD({2, 1; 1, 2} * 1E80, U, Q, V).\n\
         PRINT Q /FORMAT=E20.12.",
    );
    relatively_close(
        &numbers(&tables[0]),
        &[&[3e80], &[1e80]],
        1e-12,
        "SVAL large",
    );
    assert_eq!(numbers(&tables[1]), [[1.0]], "RANK large");
    relatively_close(
        &numbers(&tables[2]),
        &[&[2.5e-81, 2.5e-81], &[2.5e-81, 2.5e-81]],
        1e-12,
        "GINV large",
    );
    relatively_close(
        &numbers(&tables[3]),
        &[&[3e-165], &[1e-165]],
        1e-12,
        "SVAL small",
    );
    assert_eq!(numbers(&tables[4]), [[1.0]], "RANK small");
    let (a, b) = (2.0 / 3.0 * 1e165, -1.0 / 3.0 * 1e165);
    relatively_close(
        &numbers(&tables[5]),
        &[&[a, b], &[b, a]],
        1e-12,
        "GINV small",
    );
    let q = numbers(&tables[6]);
    relatively_close(
        &[vec![q[0][0]], vec![q[1][1]]],
        &[&[3e80], &[1e80]],
        1e-12,
        "CALL SVD",
    );
}

#[test]
fn random_matrices_follow_set_seed() {
    let (session, tables, _) = run(
        "SET SEED=12345.\nMATRIX.\nPRINT UNIFORM(1, 3).\nEND MATRIX.\n\
         SET SEED=12345.\nINPUT PROGRAM.\nLOOP #i = 1 TO 3.\nCOMPUTE k = #i.\nEND CASE.\nEND LOOP.\nEND FILE.\nEND INPUT PROGRAM.\n\
         COMPUTE u = UNIFORM(1).\nEXECUTE.",
    );
    let drawn = numbers(&tables[0]);
    let data = session.dataset().unwrap();
    let Values::Numeric(u) = data.variable("u").unwrap().values() else {
        panic!();
    };
    let u: Vec<f64> = u.iter().map(|v| v.unwrap()).collect();
    // the matrix draws in the same order as COMPUTE does case by case
    assert_eq!(drawn[0], u);
    let tables = matrix(
        "COMPUTE N = NORMAL(200, 50).\nPRINT {NROW(N), NCOL(N), ABS(MSUM(N) / 10000) < .05}.\nPRINT (UNIFORM({1, 2}) < {1, 2}).",
    );
    close(&numbers(&tables[0]), &[&[200.0, 50.0, 1.0]], "NORMAL");
    close(&numbers(&tables[1]), &[&[1.0, 1.0]], "UNIFORM(max)");
}

#[test]
fn get_reads_cases_as_rows_with_the_missing_value_rules() {
    let data = "DATA LIST LIST /test1 test2 test3 (F8) name (A4).\nBEGIN DATA\n1 2 3 a\n4 5 6 b\n7 . 9 c\n10 11 12 d\nEND DATA.\n\
                MISSING VALUES test3 (12).\n";
    let (_, tables, warnings) = run(&format!(
        "{data}MATRIX.\nGET RATES /VARIABLES = TEST1,TEST2,TEST3 /NAMES = LABS /MISSING = ACCEPT /SYSMIS = -5.0.\n\
         PRINT RATES /CNAMES=LABS.\nGET B /VARIABLES=test1 TO test3 /MISSING=OMIT.\nPRINT B.\n\
         GET C /FILE=* /MISSING=99.\nPRINT C.\nGET D /MISSING=ACCEPT /SYSMIS=OMIT.\nPRINT D.\n\
         COMPUTE E = MAKE(4, 3, 0).\nGET E(:, 2) /VARIABLES=test2 /MISSING=0.\nPRINT E.\nEND MATRIX."
    ));
    close(
        &numbers(&tables[0]),
        &[
            &[1.0, 2.0, 3.0],
            &[4.0, 5.0, 6.0],
            &[7.0, -5.0, 9.0],
            &[10.0, 11.0, 12.0],
        ],
        "ACCEPT",
    );
    assert_eq!(tables[0].columns, ["", "test1", "test2", "test3"]);
    close(
        &numbers(&tables[1]),
        &[&[1.0, 2.0, 3.0], &[4.0, 5.0, 6.0]],
        "OMIT",
    );
    close(
        &numbers(&tables[2]),
        &[
            &[1.0, 2.0, 3.0],
            &[4.0, 5.0, 6.0],
            &[7.0, 99.0, 9.0],
            &[10.0, 11.0, 99.0],
        ],
        "value",
    );
    close(
        &numbers(&tables[3]),
        &[&[1.0, 2.0, 3.0], &[4.0, 5.0, 6.0], &[10.0, 11.0, 12.0]],
        "SYSMIS=OMIT",
    );
    close(
        &numbers(&tables[4]),
        &[
            &[0.0, 2.0, 0.0],
            &[0.0, 5.0, 0.0],
            &[0.0, 0.0, 0.0],
            &[0.0, 11.0, 0.0],
        ],
        "part",
    );
    assert!(
        warnings
            .iter()
            .all(|w| w == "GET skips the string variable name"),
        "{warnings:?}"
    );
    assert_eq!(warnings.len(), 2);
    let error = fails(&format!(
        "{data}MATRIX.\nCOMPUTE X = 1.\nGET A /VARIABLES=test1 test2.\nEND MATRIX."
    ));
    assert_eq!(
        error,
        "line 11, column 1: MATRIX: test2 is system-missing in case 3; say how to treat it with MISSING=OMIT or a value"
    );
}

#[test]
fn get_of_the_active_dataset_follows_filter_and_refuses_split_file() {
    let data = "DATA LIST LIST /x g.\nBEGIN DATA\n10 1\n20 1\n30 2\n40 2\nEND DATA.\n";
    // the filter keeps the cases where keep is neither 0 nor missing: 10, 30 and 40
    let tables = run(&format!(
        "{data}COMPUTE keep = (x <> 20).\nFILTER BY keep.\nMATRIX.\nGET A /VARIABLES=x.\nPRINT A.\nEND MATRIX."
    ))
    .1;
    close(&numbers(&tables[0]), &[&[10.0], &[30.0], &[40.0]], "FILTER");
    let error = fails(&format!(
        "{data}SPLIT FILE BY g.\nMATRIX.\nGET A /VARIABLES=x.\nEND MATRIX."
    ));
    assert_eq!(
        error,
        "line 10, column 1: MATRIX: GET cannot read the active dataset while SPLIT FILE is in effect; use SPLIT FILE OFF before MATRIX"
    );
}

#[test]
fn save_writes_cases_to_the_active_dataset_and_files() {
    let dir = folder("save");
    let (session, _, warnings) = run(&format!(
        "CD '{}'.\nMATRIX.\nCOMPUTE A = {{1; 2}}.\nCOMPUTE B = {{3; 4}}.\nCOMPUTE X = {{5, 6, 7; 8, 9, 10}}.\n\
         COMPUTE Y = {{11, 12; 13, 14}}.\nSAVE {{A,B,X,Y}} /OUTFILE=* /VARIABLES = A,B,X1 TO X3,Y1,Y2.\n\
         SAVE {{0, 0, 0, 0, 0, 0, 0}}.\n\
         COMPUTE LAB = {{'one'; 'two'}}.\nCOMPUTE N = {{'label', 'v'}}.\n\
         SAVE {{LAB, {{10; 20}}}} /OUTFILE='str.sav' /NAMES=N /STRINGS=label.\n\
         SAVE {{1, 2}} /OUTFILE='both.sav' /VARIABLES=p /NAMES=N.\nEND MATRIX.",
        dir.display()
    ));
    let data = session.dataset().unwrap();
    assert_eq!(names(data), ["A", "B", "X1", "X2", "X3", "Y1", "Y2"]);
    assert_eq!(
        cases(data),
        ["1 3 5 6 7 11 12", "2 4 8 9 10 13 14", "0 0 0 0 0 0 0"]
    );
    let strings = Dataset::read_sav(dir.join("str.sav")).unwrap();
    assert_eq!(cases(&strings), ["one 10", "two 20"]);
    assert!(strings.variable("label").unwrap().is_string());
    // VARIABLES wins over NAMES; names it does not give are COLn
    let both = Dataset::read_sav(dir.join("both.sav")).unwrap();
    assert_eq!(names(&both), ["p", "COL2"]);
    assert_eq!(
        warnings,
        ["SAVE has both VARIABLES and NAMES; VARIABLES gives the names"]
    );
    let error = fails("MATRIX.\nSAVE {1, 2} /OUTFILE=*.\nSAVE {1, 2, 3}.\nEND MATRIX.");
    assert_eq!(
        error,
        "line 3, column 1: MATRIX: SAVE adds 3 columns to a file of 2 variables"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn msave_writes_a_matrix_file_that_mget_and_factor_read() {
    let dir = folder("msave");
    let (session, tables, _) = run(&format!(
        "CD '{}'.\nMATRIX.\n\
         COMPUTE M = {{1, 2, 3}}.\nCOMPUTE S = {{1, 1, 1}}.\nCOMPUTE C = {{1, .5, .5; .5, 1, .5; .5, .5, 1}}.\n\
         MSAVE M /TYPE=MEAN /OUTFILE=CORRMAT /VARIABLES=V1 TO V3.\nMSAVE S /TYPE STDDEV.\n\
         MSAVE MAKE(1,3,24) /TYPE N.\nMSAVE C /TYPE CORR.\nEND MATRIX.\n\
         GET FILE=CORRMAT.\nFACTOR /MATRIX=IN(COR=*) /PRINT=INITIAL EXTRACTION /CRITERIA=FACTORS(1).\n\
         MATRIX.\nMGET /FILE=CORRMAT /TYPE=CORR MEAN.\nPRINT CR.\nPRINT MN.\nEND MATRIX.",
        dir.display()
    ));
    let data = Dataset::read_sav(dir.join("CORRMAT")).unwrap();
    assert_eq!(names(&data), ["ROWTYPE_", "VARNAME_", "V1", "V2", "V3"]);
    assert_eq!(
        cases(&data),
        [
            "MEAN  1 2 3",
            "STDDEV  1 1 1",
            "N  24 24 24",
            "CORR V1 1 0.5 0.5",
            "CORR V2 0.5 1 0.5",
            "CORR V3 0.5 0.5 1"
        ]
    );
    drop(session);
    let created = tables
        .iter()
        .find(|t| t.title == "Matrix variables created by MGET")
        .unwrap();
    assert_eq!(texts(created), [["MN", "1", "3"], ["CR", "3", "3"]]);
    let cr = tables.iter().find(|t| t.title == "CR").unwrap();
    close(
        &numbers(cr),
        &[&[1.0, 0.5, 0.5], &[0.5, 1.0, 0.5], &[0.5, 0.5, 1.0]],
        "CR",
    );
    // a correlation matrix with every r = .5 has the first eigenvalue 1 + 2r = 2
    assert!(
        tables
            .iter()
            .any(|t| t.title.contains("Total Variance") || t.title.contains("Communalities"))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

// A factor value of -0 (RND of a small negative number) and one of 0 are the same cell: MGET
// makes the same matrices as from the file with +0 only.
#[test]
fn mget_takes_minus_zero_and_zero_for_one_factor_cell() {
    let dir = folder("zero");
    let (_, tables, _) = run(&format!(
        "CD '{}'.\n\
         DATA LIST FREE /ROWTYPE_ (A8) s (F8.2) VARNAME_ (A8) a b.\nBEGIN DATA.\n\
         MEAN -0.3 \"\" 1 2\nMEAN 0.2 \"\" 3 4\nEND DATA.\n\
         COMPUTE g = RND(s).\nSAVE OUTFILE='minus.sav' /KEEP=ROWTYPE_ g VARNAME_ a b.\n\
         COMPUTE g = g + 0.\nSAVE OUTFILE='plus.sav' /KEEP=ROWTYPE_ g VARNAME_ a b.\n\
         MATRIX.\nMGET /FILE='minus.sav' /TYPE=MEAN.\nEND MATRIX.\n\
         MATRIX.\nMGET /FILE='plus.sav' /TYPE=MEAN.\nEND MATRIX.",
        dir.display()
    ));
    let created: Vec<&Table> = tables
        .iter()
        .filter(|t| t.title == "Matrix variables created by MGET")
        .collect();
    assert_eq!(created.len(), 2);
    assert_eq!(texts(created[0]), texts(created[1]));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn msave_with_factors_and_mget_names_by_cell_and_split() {
    let dir = folder("factors");
    let (_, tables, warnings) = run(&format!(
        "CD '{}'.\nMATRIX.\n\
         MSAVE {{1, 2}} /TYPE=MEAN /OUTFILE='f.sav' /VARIABLES=V1, V2 /FNAMES=SEX, GROUP /FACTOR={{1,1}}.\n\
         MSAVE {{3, 4}} /TYPE=MEAN /FACTOR={{1,2}}.\nMSAVE {{5, 6}} /TYPE=MEAN /FACTOR={{2,1}}.\n\
         MSAVE {{1, .2; .2, 1}} /TYPE=CORR.\nEND MATRIX.\n\
         GET FILE='f.sav'.\nLIST.\n\
         MATRIX DATA VARIABLES=s ROWTYPE_ a b /SPLIT=s.\nBEGIN DATA\n1 MEAN 1 2\n1 N 5 5\n2 MEAN 3 4\n2 N 6 6\nEND DATA.\n\
         MATRIX.\nCOMPUTE MNS2 = 0.\nMGET.\nPRINT MNS1.\nPRINT NCS2.\nPRINT MNS2.\nEND MATRIX.\n\
         MATRIX.\nMGET /FILE='f.sav'.\nPRINT MNF3.\nPRINT CR.\nEND MATRIX.",
        dir.display()
    ));
    let list = tables.iter().find(|t| t.title == "List").unwrap();
    assert_eq!(
        list.columns,
        ["ROWTYPE_", "SEX", "GROUP", "VARNAME_", "V1", "V2"]
    );
    assert_eq!(list.rows.len(), 5);
    assert_eq!(texts(list)[3][1], ".");
    close(
        &numbers(tables.iter().find(|t| t.title == "MNS1").unwrap()),
        &[&[1.0, 2.0]],
        "MNS1",
    );
    close(
        &numbers(tables.iter().find(|t| t.title == "NCS2").unwrap()),
        &[&[6.0, 6.0]],
        "NCS2",
    );
    // MGET does not replace a variable that exists
    close(
        &numbers(tables.iter().find(|t| t.title == "MNS2").unwrap()),
        &[&[0.0]],
        "MNS2",
    );
    assert_eq!(
        warnings,
        ["MGET does not replace the existing matrix variable MNS2"]
    );
    close(
        &numbers(tables.iter().find(|t| t.title == "MNF3").unwrap()),
        &[&[5.0, 6.0]],
        "MNF3",
    );
    close(
        &numbers(tables.iter().find(|t| t.title == "CR").unwrap()),
        &[&[1.0, 0.2], &[0.2, 1.0]],
        "pooled CR",
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn mget_gives_each_group_of_a_string_split_variable_its_own_matrix() {
    let (_, tables, _) = run(
        "DATA LIST LIST /region (A5) ROWTYPE_ (A8) VARNAME_ (A8) x y.\nBEGIN DATA\n\
         north CORR x 1 .4\nnorth CORR y .4 1\nsouth CORR x 1 -.3\nsouth CORR y -.3 1\nEND DATA.\n\
         MATRIX.\nMGET /TYPE=CORR.\nPRINT CRS1.\nPRINT CRS2.\nEND MATRIX.",
    );
    let created = tables
        .iter()
        .find(|t| t.title == "Matrix variables created by MGET")
        .unwrap();
    assert_eq!(texts(created), [["CRS1", "2", "2"], ["CRS2", "2", "2"]]);
    let table = |name: &str| tables.iter().find(|t| t.title == name).unwrap();
    close(
        &numbers(table("CRS1")),
        &[&[1.0, 0.4], &[0.4, 1.0]],
        "north",
    );
    close(
        &numbers(table("CRS2")),
        &[&[1.0, -0.3], &[-0.3, 1.0]],
        "south",
    );
}

#[test]
fn msave_refuses_a_name_used_twice_and_a_correlation_matrix_that_is_not_square() {
    let error = fails(
        "MATRIX.\nMSAVE {5, 6} /TYPE=MEAN /OUTFILE='m.sav' /VARIABLES=p, q /SNAMES=P /SPLIT=3.\nEND MATRIX.",
    );
    assert_eq!(
        error,
        "line 2, column 1: MATRIX: MSAVE: the variable name p comes twice among SNAMES, FNAMES, VARIABLES, ROWTYPE_ and VARNAME_"
    );
    let error = fails(
        "MATRIX.\nMSAVE {1, .2; .2, 1; 4, 4} /TYPE=CORR /OUTFILE='m.sav' /VARIABLES=p, q.\nEND MATRIX.",
    );
    assert_eq!(
        error,
        "line 2, column 1: MATRIX: MSAVE /TYPE=CORR needs a square matrix, but it is 3x2"
    );
}

#[test]
fn msave_factor_holds_for_its_own_statement_only() {
    let dir = folder("factor-once");
    run(&format!(
        "CD '{}'.\nMATRIX.\n\
         MSAVE {{3, 4}} /TYPE=MEAN /OUTFILE='fac.sav' /VARIABLES=u, v /FNAMES=team /FACTOR=2.\n\
         MSAVE {{1.5, 0.5}} /TYPE=STDDEV.\nEND MATRIX.",
        dir.display()
    ));
    // the other specifications carry over to the next MSAVE, FACTOR does not: the STDDEV
    // record has no factor value
    let data = Dataset::read_sav(dir.join("fac.sav")).unwrap();
    assert_eq!(names(&data), ["ROWTYPE_", "team", "VARNAME_", "u", "v"]);
    assert_eq!(cases(&data), ["MEAN 2  3 4", "STDDEV .  1.5 0.5"]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn read_and_write_text_files() {
    let dir = folder("text");
    let (_, tables, warnings) = run(&format!(
        "CD '{}'.\nMATRIX.\n\
         WRITE {{1.5, 2, 3; 4, 5, 6}} /OUTFILE='w.txt' /FIELD=1 TO 30 BY 10 /FORMAT=F10.2.\n\
         WRITE {{1, 2; 3, 4}} /FIELD=3 TO 20.\n\
         WRITE {{1, 2, 3; 4, 5, 6; 7, 8, 9}} /FIELD=1 TO 9 BY 3 /MODE=TRIANGULAR.\n\
         WRITE {{1, 2, 3, 4, 5}} /FIELD=1 TO 4 /FORMAT='2F'.\n\
         WRITE {{7}} /FIELD=1 TO 3 /HOLD.\nWRITE {{8}} /FIELD=5 TO 7.\n\
         WRITE {{'ab', 'cd'}} /OUTFILE='s.txt' /FIELD=1 TO 6 /FORMAT=A3.\n\
         WRITE {{0.1, -2.5e-7, 1e20}} /FIELD=1 TO 80.\n\
         END MATRIX.\n\
         MATRIX.\n\
         READ R /FILE='w.txt' /FIELD=1 TO 30 BY 10 /SIZE={{2, 3}}.\nPRINT R.\n\
         READ Q /FIELD=3 TO 20 /SIZE=2.\nPRINT Q.\n\
         READ T3 /FIELD=1 TO 9 BY 3 /SIZE={{3, 3}} /MODE=SYMMETRIC.\nPRINT T3.\n\
         READ F /FIELD=1 TO 4 /FORMAT='2F' /SIZE={{1, 5}}.\nPRINT F.\n\
         READ H /FIELD=5 TO 7 /SIZE=1 /REREAD.\nPRINT H.\nPRINT EOF('w.txt').\n\
         READ S /FILE='s.txt' /FIELD=1 TO 6 /FORMAT=A3 /SIZE={{1, 2}}.\nPRINT S /FORMAT=A3.\n\
         READ G /FIELD=1 TO 80 /SIZE={{1, 3}}.\nPRINT G /FORMAT=E10.2.\nPRINT EOF('s.txt').\n\
         READ X /FIELD=1 TO 80 /SIZE={{1, 3}}.\n\
         END MATRIX.",
        dir.display()
    ));
    let written = std::fs::read_to_string(dir.join("w.txt")).unwrap();
    assert_eq!(
        written,
        "      1.50      2.00      3.00\n      4.00      5.00      6.00\n  1 2\n  3 4\n  1\n  4  5\n  7  8  9\n 1 2\n 3 4\n 5\n7   8\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("s.txt")).unwrap(),
        "ab cd \n0.1 -0.00000025 100000000000000000000\n"
    );
    close(
        &numbers(&tables[0]),
        &[&[1.5, 2.0, 3.0], &[4.0, 5.0, 6.0]],
        "R",
    );
    close(&numbers(&tables[1]), &[&[1.0], &[3.0]], "Q");
    close(
        &numbers(&tables[2]),
        &[&[1.0, 4.0, 7.0], &[4.0, 5.0, 8.0], &[7.0, 8.0, 9.0]],
        "symmetric",
    );
    close(
        &numbers(&tables[3]),
        &[&[1.0, 2.0, 3.0, 4.0, 5.0]],
        "repeat factor",
    );
    // REREAD starts with the record of 7 and 8; that record is the last one
    close(&numbers(&tables[4]), &[&[8.0]], "REREAD");
    close(&numbers(&tables[5]), &[&[1.0]], "EOF");
    assert_eq!(texts(&tables[6]), [["row1", "ab", "cd"]]);
    close(
        &numbers(&tables[7]),
        &[&[0.1, -2.5e-7, 1e20]],
        "free numbers",
    );
    close(&numbers(&tables[8]), &[&[1.0]], "EOF of s.txt");
    assert_eq!(
        warnings,
        ["READ reached the end of s.txt before the matrix was full; the rest is missing"]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn read_fixed_fields_take_a_short_record_as_blank_to_its_end() {
    let dir = folder("short");
    // the first record stops after its second field of 10 columns, as an editor that trims
    // trailing blanks leaves it
    std::fs::write(
        dir.join("short.txt"),
        "         7         8\n         4         5         6\n",
    )
    .unwrap();
    let (_, tables, warnings) = run(&format!(
        "CD '{}'.\nMATRIX.\nREAD A /FILE='short.txt' /FIELD=1 TO 30 BY 10 /SIZE={{2, 3}}.\nPRINT A.\nEND MATRIX.",
        dir.display()
    ));
    assert_eq!(
        texts(&tables[0]),
        [["row1", "7", "8", "NaN"], ["row2", "4", "5", "6"]]
    );
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn write_with_a_format_type_and_no_width_keeps_every_digit() {
    let dir = folder("freetype");
    run(&format!(
        "CD '{}'.\nMATRIX.\nCOMPUTE M = {{2.5, -0.125; 12345.678, 4E-6}}.\n\
         WRITE M /OUTFILE='f.txt' /FIELD=1 TO 80 /FORMAT=F.\n\
         WRITE M /OUTFILE='e.txt' /FIELD=1 TO 80 /FORMAT=E.\n\
         WRITE {{12345.678, -2.5}} /OUTFILE='c.txt' /FIELD=1 TO 80 /FORMAT=COMMA.\nEND MATRIX.",
        dir.display()
    ));
    // F is the default type, so the file is the one WRITE gives without FORMAT
    assert_eq!(
        std::fs::read_to_string(dir.join("f.txt")).unwrap(),
        "2.5 -0.125\n12345.678 0.000004\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("e.txt")).unwrap(),
        "2.5E+000 -1.25E-001\n1.2345678E+004 4E-006\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("c.txt")).unwrap(),
        "12,345.678 -2.5\n"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_e_format_without_decimals_fills_its_width_with_digits() {
    let dir = folder("ewidth");
    let (_, tables, _) = run(&format!(
        "CD '{}'.\nMATRIX.\nPRINT {{1.5, 2.25}} /FORMAT=\"E13\".\n\
         WRITE {{1.5, -3}} /OUTFILE='e.txt' /FIELD=1 TO 30 /FORMAT=E15.\n\
         WRITE {{1.5}} /FIELD=1 TO 15 /FORMAT=E15.0.\nEND MATRIX.",
        dir.display()
    ));
    // 13 places: a sign, the first digit, the point, 5 decimals and E+000
    assert_eq!(tables[0].formats[0][1], "E13.5");
    assert_eq!(
        statscraft_engine::format_value(1.5, &tables[0].formats[0][1], false),
        "1.50000E+000"
    );
    // 15 places leave 7 decimals; E15.0 gives none, as written
    assert_eq!(
        std::fs::read_to_string(dir.join("e.txt")).unwrap(),
        " 1.5000000E+000-3.0000000E+000\n         2E+000\n"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn write_cuts_a_string_longer_than_its_a_format() {
    let dir = folder("cut");
    run(&format!(
        "CD '{}'.\nMATRIX.\nWRITE {{'morning', 'ok'}} /OUTFILE='a.txt' /FIELD=1 TO 8 BY 4 /FORMAT=A4.\nEND MATRIX.",
        dir.display()
    ));
    assert_eq!(
        std::fs::read_to_string(dir.join("a.txt")).unwrap(),
        "mornok  \n"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn read_free_field_takes_two_commas_as_a_missing_value() {
    let dir = folder("commas");
    // record 1: an empty value between two commas, a trailing comma that adds nothing;
    // record 2: a leading comma before 9 and a comma with blanks around it
    std::fs::write(dir.join("c.txt"), "5,,7,\n,9 , 8\n2 x 4\n").unwrap();
    let (_, tables, warnings) = run(&format!(
        "CD '{}'.\nMATRIX.\nREAD A /FILE='c.txt' /FIELD=1 TO 20 /SIZE={{2, 3}}.\nPRINT A.\nEND MATRIX.",
        dir.display()
    ));
    assert_eq!(
        texts(&tables[0]),
        [["row1", "5", "NaN", "7"], ["row2", "NaN", "9", "8"]]
    );
    assert!(warnings.is_empty(), "{warnings:?}");
    let error = fails(&format!(
        "CD '{}'.\nMATRIX.\nREAD A /FILE='c.txt' /FIELD=1 TO 20 /SIZE={{3, 3}}.\nEND MATRIX.",
        dir.display()
    ));
    assert_eq!(
        error,
        "line 3, column 1: MATRIX: READ: x in record 3 of c.txt is not a number"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn display_and_release() {
    let (_, tables, warnings) = run(
        "MATRIX.\nCOMPUTE A = {1, 2}.\nCOMPUTE b = IDENT(3).\nDISPLAY.\nRELEASE A, C.\nDISPLAY DICTIONARY.\nEND MATRIX.",
    );
    assert_eq!(texts(&tables[0]), [["A", "1", "2"], ["b", "3", "3"]]);
    assert_eq!(
        texts(&tables[1]),
        [["Variables", "2"], ["Elements", "11"], ["Bytes", "88"]]
    );
    assert_eq!(texts(&tables[2]), [["b", "3", "3"]]);
    assert_eq!(warnings, ["RELEASE: the matrix variable C does not exist"]);
}

#[test]
fn errors_stop_the_program_at_their_statement() {
    let cases = [
        (
            "COMPUTE A = {1, 2} + {1; 2}.",
            "line 2, column 13: MATRIX: + needs matrices of the same size or a scalar, but they are 1x2 and 2x1",
        ),
        (
            "PRINT B.",
            "line 2, column 7: MATRIX: the matrix variable B does not exist",
        ),
        (
            "PRINT LN({1, -1}).",
            "line 2, column 7: MATRIX: the elements of LN must be positive, but one is -1",
        ),
        (
            "COMPUTE A = {1, 2}.\nPRINT A(3).",
            "line 3, column 9: MATRIX: index 3 is out of range: A has 2 elements",
        ),
        (
            "COMPUTE A = {1, 2; 3, 4}.\nPRINT A(1).",
            "line 3, column 7: MATRIX: A is a 2x2 matrix and needs two indexes, rows and columns",
        ),
        (
            "COMPUTE A = {1, 2; 3}.",
            "line 2, column 13: MATRIX: the rows of a matrix need the same number of columns, but they have 2 and 1",
        ),
        (
            "COMPUTE A = {{1; 2}, 3}.",
            "line 2, column 22: MATRIX: the parts of a row of a matrix need the same number of rows, but this one has 1 and the first 2",
        ),
        (
            "COMPUTE A = {1, 2} * {3, 4}.",
            "line 2, column 13: MATRIX: * needs as many columns in the first matrix as rows in the second, but they are 1x2 and 1x2",
        ),
        (
            "PRINT INV({1, 2; 2, 4}).",
            "line 2, column 7: MATRIX: INV needs a nonsingular matrix, but this one is singular",
        ),
        (
            "CALL EIGEN({1, 2; 3, 4}, V, E).",
            "line 2, column 12: MATRIX: EIGEN needs a symmetric matrix, but element (2, 1) differs from (1, 2)",
        ),
        (
            "DO IF {1, 1}.\nEND IF.",
            "line 2, column 7: MATRIX: the condition of DO IF must give a scalar, but it gives 1x2",
        ),
        (
            "COMPUTE X(1) = 2.",
            "line 2, column 9: MATRIX: the matrix variable X must exist before a part of it is set",
        ),
        (
            "PRINT CDF.NORMAL(1, 0, -1).",
            "line 2, column 7: MATRIX: CDF.NORMAL(1, 0, -1) is out of range of its parameters",
        ),
        (
            "PRINT MAGIC(2).",
            "line 2, column 7: MATRIX: the first argument of MAGIC must be a whole number of at least 3, got 2",
        ),
        (
            "LOOP I = 1 TO 3 BY 0.\nEND LOOP.",
            "line 2, column 20: MATRIX: the increment of LOOP must not be 0",
        ),
        (
            "GET A.",
            "line 2, column 1: MATRIX: no active dataset: load one with GET FILE first",
        ),
    ];
    for (body, expected) in cases {
        assert_eq!(
            fails(&format!("MATRIX.\n{body}\nEND MATRIX.")),
            expected,
            "{body}"
        );
    }
    // nothing is saved when the program stops
    let mut session = Session::default();
    let failed = session.run(
        "MATRIX.\nSAVE {1} /OUTFILE=*.\nPRINT NOPE.\nEND MATRIX.",
        None,
    );
    assert!(failed.is_err());
    assert!(session.dataset().is_none());
    // the tables before the error still show, and the files of SAVE and WRITE are not written
    let dir = std::env::temp_dir().join(format!("statscraft-matrix-stop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("never.txt");
    let source = format!(
        "MATRIX.\nPRINT {{7, 8}}.\nWRITE {{1}} /OUTFILE='{}' /FIELD=1 TO 8.\nPRINT NOPE.\n\
         PRINT {{9}}.\nEND MATRIX.",
        out.display()
    );
    let errors = session.run(&source, None).unwrap_err();
    assert_eq!(errors[0].line, Some(4));
    let stopped = session.take_stopped();
    assert_eq!(stopped.commands.len(), 1);
    assert_eq!(stopped.commands[0].name, "MATRIX");
    let tables = &stopped.commands[0].tables;
    assert_eq!(
        tables.len(),
        1,
        "the PRINT before the error, not the one after"
    );
    close(&numbers(&tables[0]), &[&[7.0, 8.0]], "kept");
    assert!(!out.exists());
    // an error writing a file at END MATRIX points to the statement that named it
    let blocked = dir.join("plain-file");
    std::fs::write(&blocked, "a file, not a folder").unwrap();
    let source = format!(
        "MATRIX.\nPRINT {{7}}.\nWRITE {{1}} /OUTFILE='{}' /FIELD=1 TO 8.\nEND MATRIX.",
        blocked.join("x.txt").display()
    );
    let errors = session.run(&source, None).unwrap_err();
    assert_eq!(
        (errors[0].line, errors[0].column),
        (Some(3), Some(1)),
        "{errors:?}"
    );
    assert_eq!(session.take_stopped().commands[0].tables.len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn macros_and_abbreviations_reach_the_program() {
    let tables = matrix("COMP A = {1, 2}.\nPRIN (A * 2).\nDISP DIC.");
    close(&numbers(&tables[0]), &[&[2.0, 4.0]], "abbreviated");
    let (_, tables, _) = run(
        "DEFINE !square (m = !TOKENS(1))\nCOMPUTE !m = !m * !m.\n!ENDDEFINE.\nMATRIX.\nCOMPUTE X = {1, 1; 0, 1}.\n!square m=X.\nPRINT X.\nEND MATRIX.",
    );
    close(&numbers(&tables[0]), &[&[1.0, 2.0], &[0.0, 1.0]], "macro");
}

/// The cells of a PRINT table without the row labels, rows joined with "; ".
fn shown(table: &Table) -> String {
    texts(table)
        .iter()
        .map(|row| row[1..].join(" "))
        .collect::<Vec<_>>()
        .join("; ")
}

/// R (lab/oracles/w4d-matrix-fn-audit/f_product_nan.R): c(0, 1) %*% c(NaN, 2) is NaN in either
/// order, crossprod({0, NaN; 1, 2}) is {1, NaN; NaN, NaN}, and {0, 1; 1, 0} %*% {Inf, 1; 2, 3}
/// is {NaN, 3; Inf, 1}, the same as the transposed product transposed back.
#[test]
fn a_product_takes_zero_times_missing_or_infinite_as_missing() {
    let tables = matrix(
        "COMPUTE z = 0.
COMPUTE a = {0, 1}.
COMPUTE b = {z/z; 2}.
PRINT (a * b).
PRINT (T(b) * T(a)).
PRINT SSCP({0, z/z; 1, 2}).
COMPUTE p = {0, 1; 1, 0}.
COMPUTE m = {1/z, 1; 2, 3}.
PRINT (p * m).
PRINT (T(T(m) * T(p))).
PRINT (p * {1, 2; 3, 4}).",
    );
    let got: Vec<String> = tables.iter().map(shown).collect();
    assert_eq!(
        got,
        [
            "NaN",
            "NaN",
            "1 NaN; NaN NaN",
            "NaN 3; +Inf 1",
            "NaN 3; +Inf 1",
            "3 4; 1 2"
        ]
    );
}

/// A missing element (0/0 here; an empty field of READ gives the same) where the manual says
/// MATRIX does nothing special about missing data: R's max and min of it are NaN, and qr and
/// rankMatrix refuse it (lab/oracles/w4d-matrix-fn-audit/f_nan_rank.out). As GINV, a result
/// that depends on it is missing, never a value computed from the other elements: MMAX and
/// MMIN, the CMAX, CMIN, RMAX and RMIN of its column or row, RANK (also with an infinite
/// element), and every rank of GRADE and RNKORDER, whatever the sign bit of the NaN. The
/// logical operators take it as not positive, as AND and OR do, so NOT gives 1.
#[test]
fn a_missing_element_makes_what_depends_on_it_missing() {
    let tables = matrix(
        "COMPUTE z = 0.
COMPUTE n = z/z.
PRINT MMAX({3, n, 1, 2}).
PRINT MMIN({3, n, 1, 2}).
PRINT CMAX({3, 1; n, 2}).
PRINT CMIN({3, 1; n, 2}).
PRINT RMAX({3, n; 1, 2}).
PRINT RMIN({3, n; 1, 2}).
PRINT RANK({1, n; 2, 3}).
PRINT RANK({1, 1/z; 2, 3}).
PRINT GRADE({3, n, 1, 2}).
PRINT RNKORDER({3, -n, 1, n}).
PRINT GRADE({3, 1/z, 1, 2}).
COMPUTE nt = NOT {n, 1, 0, -1}.
PRINT nt.
PRINT ({n, 1} AND 1).",
    );
    let got: Vec<String> = tables.iter().map(shown).collect();
    assert_eq!(
        got,
        [
            "NaN",
            "NaN",
            "NaN 2",
            "NaN 1",
            "NaN; 2",
            "NaN; 1",
            "NaN",
            "NaN",
            "NaN NaN NaN NaN",
            "NaN NaN NaN NaN",
            "3 4 1 2",
            "1 0 1 1",
            "0 1"
        ]
    );
    assert_eq!(
        fails("MATRIX.\nCOMPUTE z = 0.\nPRINT DESIGN({1; z/z; 2; 1}).\nEND MATRIX."),
        "line 3, column 7: MATRIX: DESIGN needs a value in every element, but element (2, 1) is missing"
    );
}

/// A range counts whole numbers from its start to its end: the count of {-1E19:1E19} overflowed
/// and gave an empty vector, {-5E18:5E18:1E18} (11 numbers) was refused as too many, and a
/// missing start counted from 0. Whole numbers are exact only up to 2**53, so an end or an
/// increment beyond it, or a missing one, is an error, as a missing index is.
#[test]
fn a_range_needs_ends_that_are_exact_whole_numbers() {
    let tables = matrix("PRINT NCOL({9007199254740990:9007199254740992}).");
    close(&numbers(&tables[0]), &[&[3.0]], "range at 2**53");
    for (range, what, value) in [
        ("{-1E19:1E19}", "start", "-10000000000000000000"),
        ("{-5E18:5E18:1E18}", "start", "-5000000000000000000"),
        ("{1:3:1E19}", "increment", "10000000000000000000"),
        ("{(z/z):3}", "start", "NaN"),
        ("{1:(1/z)}", "end", "inf"),
    ] {
        let error = fails(&format!(
            "MATRIX.\nCOMPUTE z = 0.\nCOMPUTE r = {range}.\nEND MATRIX."
        ));
        assert!(
            error.contains(&format!(
                "MATRIX: the {what} of a range must be a number from -2**53 to 2**53, but it is {value}"
            )),
            "{range}: {error}"
        );
    }
}

/// BLOCK builds a matrix as large as the sums of the sizes of its arguments, so it keeps to the
/// limit on elements every other builder has: two small vectors make a 10001 x 10001 matrix.
/// The braces are checked the same way before the joined matrix is made.
#[test]
fn block_keeps_to_the_limit_on_elements() {
    let error =
        fails("MATRIX.\nPRINT NROW(BLOCK(MAKE(10000, 1, 0), MAKE(1, 10000, 0))).\nEND MATRIX.");
    assert!(
        error.contains("MATRIX: a 10001x10001 matrix would hold more than 100000000 elements"),
        "{error}"
    );
    let tables = matrix("PRINT BLOCK({1, 2}, 3).");
    close(
        &numbers(&tables[0]),
        &[&[1.0, 2.0, 0.0], &[0.0, 0.0, 3.0]],
        "BLOCK",
    );
}

/// R (lab/oracles/matrix-f3/endpoints.out): pf, ppois, pnbinom and the other p functions are 1
/// at Inf and 0 at -Inf, the d functions 0 there; qchisq(0, 3) = 0 and qlnorm(0) = 0, while
/// qchisq(1, 3), qt(0, 3) and qtukey(1, 3, 12) are infinite, which the language reports as out
/// of range, as it does for IDF.NORMAL(1, 0, 1).
#[test]
fn distribution_functions_at_the_ends_of_their_ranges() {
    check(&[(
        "{CDF.F(1/0, 2, 3), CDF.POISSON(1/0, 2), CDF.NEGBIN(1/0, 2, 0.4), CDF.IGAUSS(1/0, 1, 2), NCDF.T(-1/0, 3, 1), PDF.CHISQ(1/0, 3), IDF.LNORMAL(0, 1, 1), IDF.CHISQ(0, 3)}",
        &[&[1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0]],
    )]);
    for call in [
        "IDF.CHISQ(1, 3)",
        "IDF.F(1, 2, 3)",
        "IDF.T(0, 3)",
        "IDF.GAMMA(1, 3, 1)",
        "IDF.SRANGE(1, 3, 12)",
        "IDF.NORMAL(1, 0, 1)",
    ] {
        assert_eq!(
            fails(&format!("MATRIX.\nPRINT {call}.\nEND MATRIX.")),
            format!("line 2, column 7: MATRIX: {call} is out of range of its parameters")
        );
    }
}
