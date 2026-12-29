//! MANOVA on synthetic data. The expected numbers come from a general statistics package used
//! as a black box: multivariate tests of each effect entered last into its multivariate linear
//! model (all four statistics with their F approximations; Roy's root there is the largest
//! eigenvalue l, shown here as l / (1 + l)), F tests by comparing nested linear models,
//! sequential analysis of variance tables, and coefficients of linear models coded with
//! sum-to-zero, simple and difference contrasts.

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

fn run(source: &str) -> Vec<Table> {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error}", command.first_line),
        }
    }
    tables
}

fn run_error(source: &str) -> String {
    let (commands, errors) = parse(source);
    if let Some(e) = errors.first() {
        return e.to_string();
    }
    let mut engine = Engine::default();
    for command in &commands {
        if let Err(error) = engine.execute(&command.command) {
            return error.0;
        }
    }
    panic!("no error");
}

/// The row headers of every row joined with " / ", an empty header taking the one above it.
fn row_keys(table: &Table) -> Vec<String> {
    let mut carried = vec![String::new(); table.row_headers];
    table
        .rows
        .iter()
        .map(|row| {
            for (level, cell) in row.iter().take(table.row_headers).enumerate() {
                let text = match cell {
                    Cell::Text(t) => t.clone(),
                    Cell::Number(n) => n.to_string(),
                    Cell::Empty => continue,
                };
                if text.is_empty() {
                    continue;
                }
                carried[level] = text;
                for deeper in carried.iter_mut().skip(level + 1) {
                    deeper.clear();
                }
            }
            let parts: Vec<&str> = carried
                .iter()
                .map(String::as_str)
                .filter(|s| !s.is_empty())
                .collect();
            parts.join(" / ")
        })
        .collect()
}

fn value(tables: &[Table], title: &str, row: &str, column: &str) -> f64 {
    for table in tables.iter().filter(|t| t.title == title) {
        let Some(r) = row_keys(table).iter().position(|k| k == row) else {
            continue;
        };
        let c = table
            .column_titles()
            .iter()
            .position(|t| t == column)
            .unwrap_or_else(|| {
                panic!("{title}: no column {column} in {:?}", table.column_titles())
            });
        return match &table.rows[r][c] {
            Cell::Number(n) => *n,
            other => panic!("{title} / {row} / {column}: not a number: {other:?}"),
        };
    }
    let keys: Vec<Vec<String>> = tables
        .iter()
        .filter(|t| t.title == title)
        .map(row_keys)
        .collect();
    panic!("no table {title} with row {row}: {keys:?}");
}

fn check(tables: &[Table], expected: &[(&str, &str, &str, f64)]) {
    let failures: Vec<String> = expected
        .iter()
        .filter_map(|&(title, row, column, want)| {
            let got = value(tables, title, row, column);
            let ok = (got - want).abs() <= 1e-8 * want.abs().max(1.0);
            (!ok).then(|| format!("{title} / {row} / {column}: {got} vs {want}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// 33 made-up cases: factors a (1 to 3) and b (1, 2) in unbalanced cells, a covariate x and
/// three scores y1 to y3.
const DATA: &str = "DATA LIST FREE /a b x y1 y2 y3.
BEGIN DATA
1 1 5.5 19.5 42.3 14  1 2 4.9 17 41.9 10.6  1 2 5.8 20.6 38.9 11.4  1 2 4.2 13.9 37.9 11.5  1 1 3.1 15.9 36.4 14.6  1 2 2.6 15.9 38.4 7.5
1 1 6.1 17.9 36.8 13.6  1 2 3.2 15.5 37.8 8.8  1 1 4.2 16.1 31.3 14.9  1 2 8.3 23.9 45.7 12.8  1 1 8.5 16.3 38.8 14.5  2 1 5.5 21.8 41.5 15.3
2 2 8.5 23.4 43.1 14.1  2 1 7.8 19.2 41.2 13.8  2 2 2.1 18.8 35.6 11.8  2 1 6.6 20.1 39.9 14.1  2 2 3.3 17.7 40 13.1  2 1 6.2 23.1 36.8 13.8
2 2 7.6 24.6 38.5 11.6  2 1 5.4 17.6 36.2 14.3  2 2 5.7 19.4 43.1 15  3 1 4.4 20.7 40 10.2  3 2 3.8 22.9 37.1 11.4  3 1 3.3 22 37.2 12.9
3 2 4.5 22.4 37 10.5  3 1 4.5 22.7 37 11.9  3 2 4.3 24.2 38.4 12.1  3 1 7.6 26.3 39.8 14.2  3 2 8.3 26.1 43.9 13.2  3 1 2.1 16.7 34.9 12.2
3 2 6.6 28.8 38.4 11.5  3 1 4.9 21.8 33.6 13.2  3 2 3.6 21.9 36.9 8.8
END DATA.";

const MV: &str = "Multivariate Tests of Significance";
const SIG: &str = "Tests of Significance";
const UNI: &str = "Univariate F-tests";

fn four(effect: &str, rows: [(f64, f64, f64, f64, f64); 4]) -> Vec<(String, String, f64)> {
    let mut out = Vec::new();
    for (name, (v, f, d1, d2, p)) in ["Pillais", "Wilks", "Hotellings", "Roys"].iter().zip(rows) {
        let row = format!("{effect} / {name}");
        out.push((row.clone(), "Value".to_string(), v));
        if *name != "Roys" {
            out.push((row.clone(), "Approx. F".to_string(), f));
            out.push((row.clone(), "Hypoth. DF".to_string(), d1));
            out.push((row.clone(), "Error DF".to_string(), d2));
            out.push((row, "Sig. of F".to_string(), p));
        }
    }
    out
}

fn check_mv(tables: &[Table], rows: &[(String, String, f64)]) {
    let expected: Vec<(&str, &str, &str, f64)> = rows
        .iter()
        .map(|(r, c, v)| (MV, r.as_str(), c.as_str(), *v))
        .collect();
    check(tables, &expected);
}

fn roy(l: f64) -> f64 {
    l / (1.0 + l)
}

#[test]
fn multivariate_unique_tests_with_a_covariate() {
    let t = run(&format!(
        "{DATA}\nMANOVA y1 y2 y3 BY a(1,3) b(1,2) WITH x\n /PRINT=SIGNIF(EIGEN DIMENR HYPOTH STEPDOWN)."
    ));
    let mut rows = four(
        "A (S = 2, M = 0, N = 11)",
        [
            (
                0.873511929228999,
                6.46191137374956,
                6.0,
                50.0,
                4.3265808663428e-05,
            ),
            (
                0.260815772570874,
                7.664735323738,
                6.0,
                48.0,
                8.37930313474465e-06,
            ),
            (
                2.319094890877,
                8.88986374836184,
                6.0,
                46.0,
                1.89571841718356e-06,
            ),
            (roy(2.07032800061178), 0.0, 0.0, 0.0, 0.0),
        ],
    );
    rows.extend(four(
        "B (S = 1, M = 0.5, N = 11)",
        [
            (
                0.586242730927434,
                11.3350077400016,
                3.0,
                24.0,
                7.97258529350298e-05,
            ),
            (
                0.413757269072566,
                11.3350077400016,
                3.0,
                24.0,
                7.97258529350298e-05,
            ),
            (
                1.4168759675002,
                11.3350077400016,
                3.0,
                24.0,
                7.97258529350296e-05,
            ),
            (roy(1.4168759675002), 0.0, 0.0, 0.0, 0.0),
        ],
    ));
    rows.extend(four(
        "A BY B (S = 2, M = 0, N = 11)",
        [
            (
                0.311627319637832,
                1.53810492228423,
                6.0,
                50.0,
                0.185217105507328,
            ),
            (
                0.69412703494298,
                1.6021946868464,
                6.0,
                48.0,
                0.16709952393264,
            ),
            (
                0.432368421582747,
                1.65741228273386,
                6.0,
                46.0,
                0.153173696238455,
            ),
            (roy(0.412259587277444), 0.0, 0.0, 0.0, 0.0),
        ],
    ));
    rows.extend(four(
        "WITHIN CELLS Regression (S = 1, M = 0.5, N = 11)",
        [
            (
                0.64800659172306,
                14.7276983371967,
                3.0,
                24.0,
                1.19749020552201e-05,
            ),
            (
                0.35199340827694,
                14.7276983371967,
                3.0,
                24.0,
                1.19749020552201e-05,
            ),
            (
                1.84096229214959,
                14.7276983371967,
                3.0,
                24.0,
                1.197490205522e-05,
            ),
            (roy(1.84096229214959), 0.0, 0.0, 0.0, 0.0),
        ],
    ));
    check_mv(&t, &rows);
    check(
        &t,
        &[
            (UNI, "A / y1", "Hypoth. SS", 201.627223214843),
            (UNI, "A / y1", "Error SS", 103.27426280038),
            (UNI, "A / y1", "F", 25.3805142803044),
            (UNI, "A / y1", "Sig. of F", 7.72366293961371e-07),
            (UNI, "A / y2", "F", 0.251267450901445),
            (UNI, "A / y3", "Sig. of F", 0.0295912363098141),
            (
                "Eigenvalues and Canonical Correlations",
                "A / 1",
                "Eigenvalue",
                2.07032800061178,
            ),
            (
                "Eigenvalues and Canonical Correlations",
                "A / 2",
                "Eigenvalue",
                0.248766890265219,
            ),
            ("Hypothesis SSCP Matrix", "y1", "y2", -17.0625561452521),
            ("Hypothesis SSCP Matrix", "y3", "y3", 12.0496625635841),
            ("Regression Coefficients", "y1 / x", "B", 1.03989352486257),
            (
                "Regression Coefficients",
                "y1 / x",
                "Std. Err.",
                0.193747344887694,
            ),
            (
                "Regression Coefficients",
                "y2 / x",
                "t-Value",
                4.1187545144522,
            ),
            (
                "Regression Coefficients",
                "y3 / x",
                "Sig. t",
                0.00918656468187196,
            ),
        ],
    );
}

#[test]
fn the_same_model_through_glm_agrees() {
    let m = run(&format!("{DATA}\nMANOVA y1 y2 y3 BY a(1,3) b(1,2) WITH x."));
    let g = run(&format!("{DATA}\nGLM y1 y2 y3 BY a b WITH x."));
    for (mrow, grow) in [
        ("A (S = 2, M = 0, N = 11) / Pillais", "a / Pillai's Trace"),
        ("A (S = 2, M = 0, N = 11) / Wilks", "a / Wilks' Lambda"),
        (
            "A BY B (S = 2, M = 0, N = 11) / Hotellings",
            "a * b / Hotelling's Trace",
        ),
    ] {
        let mine = value(&m, MV, mrow, "Approx. F");
        let theirs = value(&g, "Multivariate Tests", grow, "F");
        assert!(
            (mine - theirs).abs() < 1e-9 * theirs,
            "{mrow}: {mine} vs {theirs}"
        );
    }
}

#[test]
fn univariate_full_factorial_and_parameters() {
    let t = run(&format!(
        "{DATA}\nMANOVA y1 BY a(1,3) b(1,2) /PRINT=PARAMETERS(ESTIM)."
    ));
    check(
        &t,
        &[
            (SIG, "WITHIN CELLS", "SS", 217.700333333334),
            (SIG, "WITHIN CELLS", "DF", 27.0),
            (SIG, "A", "SS", 177.620595764272),
            (SIG, "A", "F", 11.0145814023452),
            (SIG, "A", "Sig of F", 0.000317888904320373),
            (SIG, "B", "SS", 12.8751616161616),
            (SIG, "A BY B", "F", 0.5450121401696),
            (SIG, "A BY B", "Sig of F", 0.586080496329512),
            (SIG, "(Total)", "SS", 417.401818181818),
            ("Parameter Estimates", "A / 2", "Coeff.", -2.890555555555553),
            (
                "Parameter Estimates",
                "A / 2",
                "Std. Err.",
                0.701952548234256,
            ),
            ("Parameter Estimates", "A / 3", "t-Value", 0.291815605157788),
            ("Parameter Estimates", "B / 4", "Sig. t", 0.217155888461171),
            (
                "Parameter Estimates",
                "A BY B / 6",
                "Coeff.",
                0.417222222222222,
            ),
        ],
    );
}

#[test]
fn error_terms_of_a_main_effects_design() {
    let t = run(&format!(
        "{DATA}\nMANOVA y1 BY a(1,3) b(1,2) /DESIGN a b /ERROR=RESIDUAL /DESIGN a b /ERROR=WR /DESIGN a, b."
    ));
    let designs: Vec<&Table> = t.iter().filter(|t| t.title == SIG).collect();
    assert_eq!(designs.len(), 3);
    let one = |i: usize, row: &str, col: &str| value(&[designs[i].clone()], SIG, row, col);
    let close = |a: f64, b: f64| assert!((a - b).abs() <= 1e-8 * b.abs().max(1.0), "{a} vs {b}");
    close(one(0, "A", "SS"), 180.130202808471);
    close(one(0, "A", "F"), 11.1702067731378);
    close(one(0, "A", "Sig of F"), 0.000291859084524807);
    close(one(0, "B", "F"), 1.79102551134692);
    close(one(1, "RESIDUAL", "SS"), 8.78883885819522);
    close(one(1, "A", "F"), 20.4953356996081);
    close(one(1, "A", "Sig of F"), 0.0465217205246175);
    close(one(2, "A", "F"), 11.5320653762384);
    close(one(2, "A", "Sig of F"), 0.000206519446065472);
}

#[test]
fn sequential_sums_of_squares() {
    let t = run(&format!(
        "{DATA}\nMANOVA y1 BY a(1,3) b(1,2) /METHOD=SEQUENTIAL /DESIGN.\nMANOVA y1 y2 y3 BY a(1,3) b(1,2) /METHOD=SEQ /PRINT SIGNIF(BRIEF)."
    ));
    check(
        &t,
        &[
            (SIG, "A", "SS", 176.47165151515),
            (SIG, "A", "F", 10.94333324610378),
            (SIG, "B", "Sig of F", 0.191963156559563),
            (MV, "A", "Wilks Lambda", 0.305937535952868),
            (MV, "A", "Approx. F", 6.73281960492083),
            (MV, "B", "Approx. F", 11.38655195351035),
            (MV, "A BY B", "Sig. of F", 0.120949197227208),
        ],
    );
}

#[test]
fn nested_design_and_numbered_error_terms() {
    let t = run(&format!(
        "{DATA}\nMANOVA y1 y2 y3 BY a(1,3) b(1,2) /DESIGN a, b WITHIN a.\nMANOVA y1 BY a(1,3) b(1,2) /DESIGN = a VS 1, b W a = 1 VS WITHIN."
    ));
    let mut rows = four(
        "A (S = 2, M = 0, N = 11.5)",
        [
            (
                0.817817091317256,
                5.995475042561,
                6.0,
                52.0,
                8.13030281421067e-05,
            ),
            (
                0.312793819140061,
                6.56678345917993,
                6.0,
                50.0,
                3.68656874287498e-05,
            ),
            (
                1.77943180569496,
                7.11772722277985,
                6.0,
                48.0,
                1.8323812820174e-05,
            ),
            (roy(1.50129752068353), 0.0, 0.0, 0.0, 0.0),
        ],
    );
    rows.extend(four(
        "B WITHIN A (S = 3, M = -0.5, N = 11.5)",
        [
            (
                0.709354661890696,
                2.78707133348097,
                9.0,
                81.0,
                0.00674660897572751,
            ),
            (
                0.33743799830615,
                3.81311917976595,
                9.0,
                60.9940366951145,
                0.000725555437374359,
            ),
            (
                1.82483708066623,
                4.79864565656677,
                9.0,
                71.0,
                5.24512185954839e-05,
            ),
            (roy(1.74538758492131), 0.0, 0.0, 0.0, 0.0),
        ],
    ));
    check_mv(&t, &rows);
    check(
        &t,
        &[
            (SIG, "A", "SS", 177.620595764272),
            (SIG, "A", "F", 11.4693415929118),
            (SIG, "A", "Sig of F", 0.0393332647186248),
            (SIG, "ERROR 1", "SS", 23.2298333333333),
        ],
    );
}

#[test]
fn partition_sizes_must_fit_the_factor_before_expansion() {
    for sizes in ["99999999999999999999*2,4", "4294967295*1", "1,2*1"] {
        let message = run_error(&format!(
            "{DATA}\nMANOVA y3 BY a(1,3) /PARTITION(a)=({sizes}) /DESIGN a(2)."
        ));
        assert!(message.contains("2 degrees of freedom"), "{message}");
    }
}

#[test]
fn contrasts_partitions_and_the_constant() {
    let t = run(&format!(
        "{DATA}\nMANOVA y2 BY a(1,3) /CONTRAST(a)=SIMPLE(1) /PRINT=PARAM.\n\
         MANOVA y3 BY a(1,3) b(1,2) /CONTRAST(a)=DIFFERENCE /DESIGN a(1) a(2) b.\n\
         MANOVA y1 BY a(1,3) /DESIGN CONSTANT a."
    ));
    check(
        &t,
        &[
            ("Parameter Estimates", "A / 2", "Coeff.", 0.844545454545451),
            (
                "Parameter Estimates",
                "A / 2",
                "Std. Err.",
                1.336482462249629,
            ),
            ("Parameter Estimates", "A / 3", "Coeff.", -0.895454545454550),
            (
                "Parameter Estimates",
                "A / 3",
                "Std. Err.",
                1.276811870918739,
            ),
            (SIG, "A(1)", "SS", 10.1958030370772),
            (SIG, "A(1)", "F", 5.44586542610406),
            (SIG, "A(1)", "Sig of F", 0.0273072560003533),
            (SIG, "A(2)", "F", 5.38993478868602),
            (SIG, "CONSTANT", "SS", 13618.0090046041),
            (SIG, "CONSTANT", "F", 1695.67919115479),
        ],
    );
    // the same partitions written with PARTITION
    let p = run(&format!(
        "{DATA}\nMANOVA y3 BY a(1,3) b(1,2) /CONTRAST(a)=DIFFERENCE /PARTITION(a)=(1,1) /DESIGN a(2) a(1) b."
    ));
    check(&p, &[(SIG, "A(2)", "SS", 10.0910891453018)]);
}

/// The numbers of a table, row by row from the second column on; None for an empty cell.
fn grid(table: &Table) -> Vec<Vec<Option<f64>>> {
    let cell = |c: &Cell| match c {
        Cell::Number(v) => Some(*v),
        _ => None,
    };
    table
        .rows
        .iter()
        .map(|r| r[1..].iter().map(cell).collect())
        .collect()
}

// Groups of 2, 3 and 4 cases with deviation contrasts: the design rows are (1, 1, 0),
// (1, 0, 1) and (1, -1, -1), so X'X = [[9, -2, -1], [-2, 6, 4], [-1, 4, 7]] by hand.
#[test]
fn design_decomposition_and_collinearity() {
    let xtx = [[9.0, -2.0, -1.0], [-2.0, 6.0, 4.0], [-1.0, 4.0, 7.0]];
    let print = "/PRINT=DESIGN(DECOMP COLLINEARITY) /DESIGN.";
    let cases = run(&format!(
        "DATA LIST FREE /g y.\nBEGIN DATA\n1 3 1 5 2 4 2 8 2 6 3 1 3 2 3 7 3 5\nEND DATA.\n\
         MANOVA y BY g(1,3) {print}"
    ));
    // one weighted case per group is the same design
    let weighted = run(&format!(
        "DATA LIST FREE /g y w.\nBEGIN DATA\n1 4 2 2 6 3 3 4 4\nEND DATA.\nWEIGHT BY w.\n\
         MANOVA y BY g(1,3) {print}"
    ));
    let find = |tables: &[Table], title: &str| {
        let t = tables.iter().find(|t| t.title == title);
        grid(t.unwrap_or_else(|| panic!("no {title}")))
    };
    let near = |a: &[Vec<Option<f64>>], b: &[Vec<Option<f64>>]| {
        let flat = |m: &[Vec<Option<f64>>]| m.iter().flatten().copied().collect::<Vec<_>>();
        let (a, b) = (flat(a), flat(b));
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            match (x, y) {
                (Some(x), Some(y)) => assert!((x - y).abs() < 1e-12, "{x} vs {y}"),
                _ => assert_eq!(x, y),
            }
        }
    };
    let r = find(&cases, "Decomposition of the Design");
    near(&r, &find(&weighted, "Decomposition of the Design"));
    let at = |a: usize, b: usize| r[a][b].unwrap_or(0.0);
    for a in 0..3 {
        assert!(at(a, a) > 0.0);
        assert!(r[a][..a].iter().all(Option::is_none), "below the diagonal");
        for (b, expected) in xtx[a].iter().enumerate() {
            let rtr: f64 = (0..3).map(|i| at(i, a) * at(i, b)).sum();
            assert!((rtr - expected).abs() < 1e-12, "{a} {b}: {rtr}");
        }
    }
    // by hand: r11 = 3, r22 = sqrt(50) / 3, r23 = 34 / (3 sqrt(50)), r33 = sqrt(4.32)
    let hand = [
        (0, 0, 3.0),
        (1, 1, 50f64.sqrt() / 3.0),
        (1, 2, 34.0 / (3.0 * 50f64.sqrt())),
    ];
    for (a, b, v) in hand.into_iter().chain([(2, 2, 4.32f64.sqrt())]) {
        assert!((at(a, b) - v).abs() < 1e-12, "{a} {b}");
    }
    let c = find(&cases, "Collinearity Diagnostics");
    near(&c, &find(&weighted, "Collinearity Diagnostics"));
    // the squared singular values are the eigenvalues of the scaled X'X: their sum is its
    // trace 3 and their product its determinant
    let scaled = |a: usize, b: usize| xtx[a][b] / (xtx[a][a] * xtx[b][b]).sqrt();
    let det = 1.0 - scaled(0, 1).powi(2) - scaled(0, 2).powi(2) - scaled(1, 2).powi(2)
        + 2.0 * scaled(0, 1) * scaled(0, 2) * scaled(1, 2);
    let squares: Vec<f64> = c.iter().map(|row| row[0].unwrap().powi(2)).collect();
    assert!((squares.iter().sum::<f64>() - 3.0).abs() < 1e-12);
    assert!((squares.iter().product::<f64>() - det).abs() < 1e-12);
    let largest = c[0][0].unwrap();
    for row in &c {
        let index = row[1].unwrap();
        assert!((index - largest / row[0].unwrap()).abs() < 1e-12);
    }
    for t in 0..3 {
        let total: f64 = c.iter().map(|row| row[2 + t].unwrap()).sum();
        assert!((total - 1.0).abs() < 1e-12, "parameter {t}: {total}");
    }
}

// x2 is twice x1, so the second covariate column is redundant
#[test]
fn a_redundant_design_column_gets_a_zero_row_and_root() {
    let tables = run(
        "DATA LIST FREE /y x1 x2.\nBEGIN DATA\n1 1 2 3 2 4 2 4 8 6 5 10\nEND DATA.\n\
         MANOVA y x1 x2 /ANALYSIS=y /PRINT=DESIGN(DECOMP COLLINEARITY) /DESIGN=x1 x2.",
    );
    let find = |title: &str| grid(tables.iter().find(|t| t.title == title).unwrap());
    let r = find("Decomposition of the Design");
    let last = r.len() - 1;
    assert!(r[last].iter().flatten().all(|v| *v == 0.0), "{r:?}");
    let c = find("Collinearity Diagnostics");
    assert_eq!(c[last][0], Some(0.0));
    assert!(c[last][1..].iter().all(Option::is_none));
    for t in 0..c[0].len() - 2 {
        let total: f64 = c.iter().filter_map(|row| row[2 + t]).sum();
        assert!((total - 1.0).abs() < 1e-9, "parameter {t}: {total}");
    }
}

#[test]
fn unsupported_parts_say_so() {
    for (source, words) in [
        ("MANOVA y1 y2 y3 /WSFACTORS=t(2).", "do not divide"),
        (
            "MANOVA y1 y2 y3 /WSFACTORS=t(3) /TRANSFORM=POLYNOMIAL.",
            "cannot be used with WSFACTORS",
        ),
        ("MANOVA y1 y2 /TRANSFORM=SPECIAL(1 1 1).", "square matrix"),
        ("MANOVA y1 y2 /RENAME=a.", "RENAME gives 1 names"),
    ] {
        let message = run_error(&format!("{DATA}\n{source}"));
        assert!(message.contains(words), "{source}: {message}");
    }
    let message = run_error(&format!("{DATA}\nMANOVA y1 BY a(1,3) WITH x /DESIGN a x."));
    assert!(message.contains("ANALYSIS"), "{message}");
}

#[test]
fn cell_information_means_and_homogeneity() {
    // cell statistics and observed means from the same package; the predicted means from the
    // within-cell slope of y1 on x (1.03989352486257, checked above); Box's M against GLM
    let t = run(&format!(
        "{DATA}\nMANOVA y1 y2 BY a(1,3) b(1,2) WITH x /PRINT=CELLINFO(MEANS COV) HOMOGENEITY \
         ERROR(SSCP) /OMEANS=TABLES(a) /PMEANS /ANALYSIS=y1 WITH x."
    ));
    let g = run(&format!("{DATA}\nGLM y1 y2 BY a b /PRINT=HOMOGENEITY."));
    let cells = "Cell Means and Standard Deviations";
    let pm = "Observed and Predicted Means";
    check(
        &t,
        &[
            (cells, "y1 / 1 / 1", "Mean", 17.14),
            (cells, "y1 / 1 / 1", "Std. Dev.", 1.53883072493371),
            (cells, "y1 / 1 / 1", "Upper 95% CI", 19.05071071048),
            (cells, "x / 1 / 1", "Mean", 5.48),
            ("Combined Observed Means", "y1 / 1", "Weighted Mean", 17.5),
            (
                "Combined Observed Means",
                "y1 / 1",
                "Unweighted Mean",
                17.47,
            ),
            (pm, "y1 / 1 / 1", "Est. Mean", 17.14),
            (pm, "y1 / 1 / 1", "Adj. Mean", 11.4413834837531),
            (pm, "y1 / 1 / 1", "Std. Resid.", 0.0),
            ("Error SSCP Matrix", "y1", "y1", 103.27426280038),
            (
                "Box's M Test of Homogeneity of Dispersion Matrices",
                "Box's M",
                "Value",
                value(
                    &g,
                    "Box's Test of Equality of Covariance Matrices",
                    "Box's M",
                    "Value",
                ),
            ),
        ],
    );
    assert!(
        t.iter()
            .any(|t| t.title == "Within-Cell Variance-Covariance Matrix")
    );
    let homogeneity = t
        .iter()
        .find(|t| t.title == "Univariate Homogeneity of Variance Tests")
        .expect("homogeneity");
    assert_eq!(row_keys(homogeneity).len(), 4);
}

// Repeated measures. The expected numbers come from R run as a separate program: `lm` fits
// of the transformed variables (orthonormal polynomial contrasts, `contr.poly`) compared with
// `anova` (the four multivariate statistics and the univariate F tests), `mauchly.test`, and the
// Greenhouse-Geisser and Huynh-Feldt epsilons and averaged F tests computed from their formulas
// on the residual matrices of those fits.

/// 12 made-up subjects: group g (1, 2), a score at three times y1 to y3, a covariate x.
const TIMES: &str = "DATA LIST FREE /g y1 y2 y3 x.
BEGIN DATA
1 12.1 14.3 15.0 3.2  1 10.4 13.8 13.1 2.7  1 11.7 12.9 16.2 4.1  1 9.8 11.5 12.7 2.2
1 13.2 15.9 17.4 3.8  1 10.9 12.2 14.8 3.0  2 14.5 15.1 19.3 4.4  2 12.8 16.7 18.2 3.9
2 15.3 15.8 21.0 5.1  2 13.1 14.2 17.6 3.3  2 16.0 18.4 20.5 4.8  2 12.2 15.5 16.9 2.9
END DATA.";

/// 15 made-up subjects in three unequal groups, six scores crossing a (2) and b (3).
const CROSSED: &str = "DATA LIST FREE /g v1 v2 v3 v4 v5 v6.
BEGIN DATA
1 5.2 6.1 7.3 4.8 6.6 8.0  1 4.7 5.9 6.8 5.1 5.7 7.2  1 6.0 6.4 8.1 5.5 7.0 8.9
1 5.5 7.0 7.7 4.9 6.2 8.4  2 6.3 6.8 7.0 6.9 8.1 9.6  2 5.8 7.3 7.9 6.1 7.4 9.1
2 6.6 6.5 8.4 7.2 8.8 10.2  2 5.1 6.9 7.2 6.4 7.7 9.3  2 6.9 7.7 8.8 7.5 8.3 10.9
3 4.4 5.0 5.9 4.2 5.1 6.0  3 4.9 5.6 6.3 4.0 5.8 6.7  3 3.8 4.7 5.2 3.9 4.6 5.5
3 5.3 5.9 6.9 4.7 5.5 6.4  3 4.1 5.2 6.1 4.4 5.0 6.2  3 4.6 4.9 5.8 4.1 5.3 5.9
END DATA.";

const AVG: &str = "Averaged Tests of Significance";
const MAUCHLY: &str = "Mauchly Sphericity Test";

#[test]
fn one_within_factor_with_a_between_factor() {
    let t = run(&format!(
        "{TIMES}\nMANOVA y1 y2 y3 BY g(1,2) /WSFACTORS=time(3) /PRINT=SIGNIF(UNIV GG HF EFSIZE)."
    ));
    let mut rows = four(
        "TIME (S = 1, M = 0, N = 3.5)",
        [
            (
                0.984482490812462,
                285.494995048171,
                2.0,
                9.0,
                7.22269124988921e-09,
            ),
            (
                0.0155175091875381,
                285.494995048166,
                2.0,
                9.0,
                7.22269124988972e-09,
            ),
            (
                63.4433322329259,
                285.494995048166,
                2.0,
                9.0,
                7.22269124988972e-09,
            ),
            (roy(63.4433322329259), 0.0, 0.0, 0.0, 0.0),
        ],
    );
    rows.extend(four(
        "G BY TIME (S = 1, M = 0, N = 3.5)",
        [
            (
                0.594558622248564,
                6.5990151645519,
                2.0,
                9.0,
                0.0172058570560864,
            ),
            (
                0.405441377751436,
                6.5990151645519,
                2.0,
                9.0,
                0.0172058570560864,
            ),
            (
                1.46644781434487,
                6.59901516455189,
                2.0,
                9.0,
                0.0172058570560865,
            ),
            (roy(1.46644781434486), 0.0, 0.0, 0.0, 0.0),
        ],
    ));
    check_mv(&t, &rows);
    check(
        &t,
        &[
            (SIG, "G", "SS", 84.64),
            (SIG, "G", "F", 14.5956199344714),
            (SIG, "G", "Sig of F", 0.00337123664626504),
            (AVG, "WITHIN CELLS", "SS", 13.4833333333333),
            (AVG, "WITHIN CELLS", "DF", 20.0),
            (AVG, "TIME", "SS", 107.165),
            (AVG, "TIME", "F", 79.479604449938),
            (AVG, "TIME", "Sig of F", 3.03920114360258e-10),
            (
                AVG,
                "TIME",
                "Sig. (Greenhouse-Geisser)",
                3.52060950279684e-07,
            ),
            (AVG, "TIME", "Sig. (Huynh-Feldt)", 3.39387545661415e-08),
            (
                AVG,
                "TIME",
                "Partial Eta Sq.",
                107.165 / (107.165 + 13.4833333333333),
            ),
            (AVG, "G BY TIME", "F", 3.24227441285538),
            (
                AVG,
                "G BY TIME",
                "Sig. (Greenhouse-Geisser)",
                0.0889731607725137,
            ),
            (AVG, "G BY TIME", "Sig. (Huynh-Feldt)", 0.0782778338634328),
            (MAUCHLY, "TIME", "Mauchly's W", 0.417664194986847),
            (MAUCHLY, "TIME", "Sig.", 0.0196662976456299),
            (
                MAUCHLY,
                "TIME",
                "Greenhouse-Geisser Epsilon",
                0.631977104248407,
            ),
            (MAUCHLY, "TIME", "Huynh-Feldt Epsilon", 0.75362760316393),
            (MAUCHLY, "TIME", "Lower-bound Epsilon", 0.5),
            (UNI, "TIME / T2", "F", 502.637856863512),
            (UNI, "TIME / T3", "F", 0.0539528738163426),
        ],
    );
    // AVONLY leaves only the averaged tests of the within-subjects effects
    let t = run(&format!(
        "{TIMES}\nMANOVA y1 y2 y3 BY g(1,2) /WSFACTORS=time(3) /PRINT=SIGNIF(AVONLY)."
    ));
    assert!(t.iter().all(|t| t.title != MV));
    check(&t, &[(AVG, "TIME", "F", 79.479604449938)]);
}

#[test]
fn a_covariate_constant_over_the_times() {
    let t = run(&format!(
        "{TIMES}\nMANOVA y1 y2 y3 BY g(1,2) WITH (x) /WSFACTORS=time(3)."
    ));
    let mut rows = four(
        "TIME (S = 1, M = 0, N = 3)",
        [
            (
                0.610621832583159,
                6.27278962900322,
                2.0,
                8.0,
                0.0229872165573495,
            ),
            (
                0.389378167416841,
                6.27278962900321,
                2.0,
                8.0,
                0.0229872165573495,
            ),
            (
                1.5681974072508,
                6.27278962900321,
                2.0,
                8.0,
                0.0229872165573495,
            ),
            (roy(1.5681974072508), 0.0, 0.0, 0.0, 0.0),
        ],
    );
    rows.extend(four(
        "G BY TIME (S = 1, M = 0, N = 3)",
        [
            (
                0.435857944226233,
                3.09041270556168,
                2.0,
                8.0,
                0.101287046451649,
            ),
            (
                0.564142055773767,
                3.09041270556168,
                2.0,
                8.0,
                0.101287046451649,
            ),
            (
                0.77260317639042,
                3.09041270556168,
                2.0,
                8.0,
                0.101287046451649,
            ),
            (roy(0.77260317639042), 0.0, 0.0, 0.0, 0.0),
        ],
    ));
    check_mv(&t, &rows);
    check(
        &t,
        &[
            (SIG, "G", "F", 11.3448191761442),
            (SIG, "G", "Sig of F", 0.00828051993682364),
            (AVG, "TIME", "SS", 3.70687239287257),
            (AVG, "WITHIN CELLS", "SS", 9.92800795372379),
            (AVG, "TIME", "F", 3.36037719664999),
            (AVG, "TIME", "Sig of F", 0.0575303568195991),
        ],
    );
}

#[test]
fn two_within_factors_with_unequal_groups() {
    let source = "MANOVA v1 TO v6 BY g(1,3) /WSFACTORS=a(2) b(3) /PRINT=SIGNIF(GG HF).";
    let t = run(&format!("{CROSSED}\n{source}"));
    let mut rows = four(
        "B (S = 1, M = 0, N = 4.5)",
        [
            (
                0.984096281611936,
                340.331073324821,
                2.0,
                11.0,
                1.28304746563965e-10,
            ),
            (
                0.0159037183880648,
                340.331073324812,
                2.0,
                11.0,
                1.28304746563984e-10,
            ),
            (
                61.8783769681477,
                340.331073324812,
                2.0,
                11.0,
                1.28304746563984e-10,
            ),
            (roy(61.8783769681477), 0.0, 0.0, 0.0, 0.0),
        ],
    );
    rows.extend(four(
        "G BY B (S = 2, M = -0.5, N = 4.5)",
        [
            (
                0.655052018192864,
                2.92227815671817,
                4.0,
                24.0,
                0.0421677390542968,
            ),
            (
                0.344962165904924,
                3.86433531786293,
                4.0,
                22.0,
                0.0158927590422137,
            ),
            (
                1.89882750845732,
                4.7470687711433,
                4.0,
                20.0,
                0.00740655983027505,
            ),
            (roy(1.89880585388111), 0.0, 0.0, 0.0, 0.0),
        ],
    ));
    rows.extend(four(
        "G BY A BY B (S = 2, M = -0.5, N = 4.5)",
        [
            (
                0.516884858973503,
                2.09107780512208,
                4.0,
                24.0,
                0.113412515351866,
            ),
            (
                0.483242149946882,
                2.4118908197091,
                4.0,
                22.0,
                0.079748627657885,
            ),
            (
                1.0690930855049,
                2.67273271376224,
                4.0,
                20.0,
                0.0619167963986243,
            ),
            (roy(1.06884718818374), 0.0, 0.0, 0.0, 0.0),
        ],
    ));
    check_mv(&t, &rows);
    check(
        &t,
        &[
            (SIG, "G", "F", 37.7354689357442),
            (SIG, "G", "Sig of F", 6.66660582904968e-06),
            (SIG, "A", "F", 27.9058720219849),
            (SIG, "A", "Sig of F", 0.000193773103872251),
            (SIG, "G BY A", "F", 26.1170188667034),
            (SIG, "G BY A", "Sig of F", 4.25104929721713e-05),
            (AVG, "B", "F", 404.908492127117),
            (AVG, "B", "Sig. (Greenhouse-Geisser)", 4.84663000939867e-19),
            (AVG, "G BY B", "F", 6.26781947446548),
            (AVG, "G BY B", "Sig of F", 0.00133584506646876),
            (
                AVG,
                "G BY B",
                "Sig. (Greenhouse-Geisser)",
                0.00139974912282477,
            ),
            (AVG, "G BY B", "Sig. (Huynh-Feldt)", 0.00133584506646876),
            (AVG, "A BY B", "F", 13.6687393674505),
            (
                AVG,
                "A BY B",
                "Sig. (Greenhouse-Geisser)",
                0.000331773803609623,
            ),
            (AVG, "G BY A BY B", "F", 1.76777068036644),
            (
                AVG,
                "G BY A BY B",
                "Sig. (Greenhouse-Geisser)",
                0.182180481343512,
            ),
            (MAUCHLY, "B", "Mauchly's W", 0.989648955653761),
            (MAUCHLY, "B", "Sig.", 0.944379255875143),
            (
                MAUCHLY,
                "B",
                "Greenhouse-Geisser Epsilon",
                0.989755002082429,
            ),
            (MAUCHLY, "B", "Huynh-Feldt Epsilon", 1.0),
            (MAUCHLY, "A BY B", "Mauchly's W", 0.797445223152294),
            (MAUCHLY, "A BY B", "Sig.", 0.287974965458691),
            (
                MAUCHLY,
                "A BY B",
                "Greenhouse-Geisser Epsilon",
                0.831562951852962,
            ),
        ],
    );
    // the same design through GLM: the same sphericity test and averaged tests
    let g = run(&format!(
        "{CROSSED}\nGLM v1 TO v6 BY g /WSFACTOR=a 2 Polynomial b 3 Polynomial."
    ));
    for (mine, theirs) in [
        (
            value(&t, MAUCHLY, "A BY B", "Mauchly's W"),
            value(&g, "Mauchly's Test of Sphericity", "a * b", "Mauchly's W"),
        ),
        (
            value(&t, MAUCHLY, "B", "Huynh-Feldt Epsilon"),
            value(
                &g,
                "Mauchly's Test of Sphericity",
                "b",
                "Epsilon / Huynh-Feldt",
            ),
        ),
        (
            value(&t, AVG, "G BY A BY B", "F"),
            value(
                &g,
                "Tests of Within-Subjects Effects",
                "a * b * g / Sphericity Assumed",
                "F",
            ),
        ),
    ] {
        assert!(
            (mine - theirs).abs() < 1e-9 * theirs.abs().max(1.0),
            "{mine} vs {theirs}"
        );
    }
}

#[test]
fn several_measures_average_over_the_contrasts_of_each() {
    let t = run(&format!(
        "{CROSSED}\nMANOVA v1 TO v6 BY g(1,3) /WSFACTORS=t(3) /MEASURE=p r."
    ));
    let amv = "Averaged Multivariate Tests of Significance";
    check(
        &t,
        &[
            (
                amv,
                "T (S = 2, M = -0.5, N = 10.5) / Wilks",
                "Value",
                0.0257934056807608,
            ),
            (
                amv,
                "T (S = 2, M = -0.5, N = 10.5) / Pillais",
                "Value",
                0.986826488247559,
            ),
            (
                amv,
                "G BY T (S = 2, M = 0.5, N = 10.5) / Wilks",
                "Value",
                0.383934366615585,
            ),
            (
                amv,
                "G BY T (S = 2, M = 0.5, N = 10.5) / Pillais",
                "Value",
                0.660655646259957,
            ),
            (AVG, "T", "F", 107.50582183601),
            (AVG, "G BY T", "F", 1.08124493019681),
        ],
    );
    assert!(t.iter().any(|t| t.title == MAUCHLY && t.rows.len() == 2));
}

#[test]
fn within_designs_simple_effects_and_names() {
    // MWITHIN b(2) is the mean of the second level of b; WSDESIGN without B BY A leaves it out
    let t = run(&format!(
        "{CROSSED}\nMANOVA v1 TO v6 BY g(1,3) /WSFACTORS=a(2) b(3) /WSDESIGN=a, MWITHIN b(2) \
         /RENAME=mean ab1 ab2 adiff ab3 ab4 /PRINT=TRANSFORM."
    ));
    check(
        &t,
        &[
            ("Transformation Matrix", "v1", "mean", 1.0 / 6f64.sqrt()),
            ("Transformation Matrix", "v1", "adiff", -1.0 / 6f64.sqrt()),
            ("Transformation Matrix", "v3", "ab1", 0.5),
            (SIG, "A", "F", 27.9058720219849),
        ],
    );
    // v2 and v5 over the root of 2: the group test is the one-way test of their mean
    let simple = value(&t, SIG, "G BY MWITHIN B(2)", "F");
    let s = run(&format!(
        "{CROSSED}\nCOMPUTE m = (v2 + v5) / 2.\nMANOVA m BY g(1,3)."
    ));
    let direct = value(&s, SIG, "G", "F");
    assert!(
        (simple - direct).abs() < 1e-9 * direct,
        "{simple} vs {direct}"
    );
}

#[test]
fn transformations_of_the_dependents() {
    // the F test of group a on one transformed variable, from R's anova of lm on that variable
    for (spec, var, f, sig) in [
        ("REPEATED", "T2", 14.1460896455227, 4.70613564531853e-05),
        ("HELMERT", "T2", 18.580234174412, 5.62487764418208e-06),
        ("DIFFERENCE", "T3", 2.65835232370065, 0.0865199420869344),
        ("SIMPLE", "T2", 10.9457789920231, 0.000269381749792855),
        ("DEVIATION", "T3", 4.39281075979312, 0.0212205918848656),
        ("POLYNOMIAL", "T3", 4.39281075979313, 0.0212205918848655),
        (
            "BASIS DEVIATION",
            "T2",
            10.9457789920231,
            0.000269381749792857,
        ),
        (
            "ORTHONORM SPECIAL(1 1 1 1 0 -1 2 -1 -1)",
            "T3",
            4.39281075979312,
            0.0212205918848657,
        ),
    ] {
        let t = run(&format!(
            "{DATA}\nMANOVA y1 y2 y3 BY a(1,3) /TRANSFORM={spec} /PRINT=TRANSFORM /ANALYSIS={var}."
        ));
        let got = (value(&t, SIG, "A", "F"), value(&t, SIG, "A", "Sig of F"));
        assert!(
            (got.0 - f).abs() < 1e-8 * f && (got.1 - sig).abs() < 1e-8,
            "{spec}: {got:?} vs {f} {sig}"
        );
    }
    let t = run(&format!(
        "{DATA}\nMANOVA y1 y2 y3 BY a(1,3) /TRANSFORM(y1 y2 y3)=BASIS DEVIATION \
         /RENAME=m d1 d2 /PRINT=TRANSFORM /ANALYSIS=d1."
    ));
    check(
        &t,
        &[
            ("Transformation Matrix", "y1", "d1", 1.0),
            ("Transformation Matrix", "y3", "d1", -1.0),
            ("Transformation Matrix", "y2", "d2", 1.0),
            ("Transformation Matrix", "y1", "d2", 0.0),
        ],
    );
    let t = run(&format!(
        "{DATA}\nMANOVA y1 y2 y3 BY a(1,3) /TRANSFORM=ORTHONORM SPECIAL(1 1 1 1 0 -1 2 -1 -1) \
         /PRINT=TRANSFORM."
    ));
    check(
        &t,
        &[
            (
                "Transformation Matrix",
                "y1",
                "T2",
                std::f64::consts::FRAC_1_SQRT_2,
            ),
            ("Transformation Matrix", "y2", "T3", -0.816496580927726),
        ],
    );
}

#[test]
fn single_df_effect_sizes_and_intervals() {
    // R: sequential anova of y1 on the polynomial scores of a; coefficients and the inverse
    // cross products of lm with sum-to-zero coding; Bonferroni and Scheffe multipliers from qt
    // and qf; the QR decomposition of the design for the orthogonal estimates
    let t = run(&format!(
        "{DATA}\nMANOVA y1 BY a(1,3) /CONTRAST(a)=POLYNOMIAL /PRINT=SIGNIF(SINGLEDF EFSIZE)."
    ));
    check(
        &t,
        &[
            (SIG, "A (1)", "SS", 175.848216598704),
            (SIG, "A (1)", "F", 21.8961642327665),
            (SIG, "A (1)", "Sig of F", 5.75326139188984e-05),
            (SIG, "A (2)", "F", 0.0776285002088577),
            (SIG, "A", "Partial Eta Sq.", 0.42278601536489),
        ],
    );
    let lower = |extra: &str, column: &str| {
        let t = run(&format!(
            "{DATA}\nMANOVA y1 BY a(1,3) /PRINT=PARAMETERS(ESTIM COR ORTHO) {extra}."
        ));
        value(&t, "Parameter Estimates", "A / 2", column)
    };
    let pe = "Parameter Estimates";
    let t = run(&format!(
        "{DATA}\nMANOVA y1 BY a(1,3) /PRINT=PARAMETERS(ESTIM COR ORTHO)."
    ));
    check(
        &t,
        &[
            (pe, "A / 2", "Coeff.", -2.87055555555555),
            (pe, "A / 2", "Std. Err.", 0.698626960949053),
            (
                "Covariance Factors of Parameter Estimates",
                "2",
                "2",
                0.0607744107744108,
            ),
            (
                "Covariance Factors of Parameter Estimates",
                "2",
                "3",
                -0.0331649831649832,
            ),
            (
                "Correlations of Parameter Estimates",
                "2",
                "3",
                -0.532590015245738,
            ),
        ],
    );
    let ortho = |p: &str| value(&t, "Orthogonal Estimates", &format!("A / {p}"), "Estimate").abs();
    assert!((ortho("2") - 13.2607773753541).abs() < 1e-8);
    assert!((ortho("3") - 0.789578948837154).abs() < 1e-8);
    for (extra, column, want) in [
        (
            "/CINTERVAL=JOINT(.9) UNIVARIATE(BONFER)",
            "Lower -90%",
            -4.29734215513124,
        ),
        (
            "/CINTERVAL=JOINT UNIVARIATE(SCHEFFE)",
            "Lower -95%",
            -4.66966024282137,
        ),
        ("/CINTERVAL=INDIVIDUAL(.9)", "Lower -90%", -4.05630777069438),
    ] {
        let got = lower(extra, column);
        assert!((got - want).abs() < 1e-8, "{extra}: {got} vs {want}");
    }
}

#[test]
fn predicted_means_tables_and_casewise_residuals() {
    // R: cell means collapsed over b, and the fitted values of lm(y1 ~ a * b + x)
    let t = run(&format!(
        "{DATA}\nMANOVA y1 BY a(1,3) b(1,2) WITH x /PMEANS=TABLES(a) /RESIDUALS=CASEWISE."
    ));
    let cw = "Observed and Predicted Values for Each Case";
    check(
        &t,
        &[
            (cw, "1", "Predicted", 17.1607978704972),
            (cw, "1", "Std. Resid.", 1.17370342755635),
            (cw, "5", "Predicted", 14.6650534108271),
        ],
    );
    assert!(t.iter().any(|t| t.title == "Combined Adjusted Means"));
    let t = run(&format!(
        "{DATA}\nMANOVA y1 y2 BY a(1,3) b(1,2) /PMEANS=VARIABLES(y1) TABLES(a) /PRINT=DESIGN(OVERALL ONEWAY)."
    ));
    check(
        &t,
        &[
            ("Combined Adjusted Means", "y1 / 1", "Weighted Mean", 17.5),
            (
                "Combined Adjusted Means",
                "y1 / 1",
                "Unweighted Mean",
                17.47,
            ),
            ("Design Matrix", "1", "2", 1.0),
            ("One-Way Basis Matrix", "3", "2", -1.0),
        ],
    );
    let pm = t
        .iter()
        .find(|t| t.title == "Observed and Predicted Means")
        .expect("predicted means");
    assert_eq!(pm.rows.len(), 6);
}

#[test]
fn muplus_suppresses_pmeans_only_for_its_design() {
    let (mut engine, tables) = crate::common::engine_run(&format!(
        "{DATA}\nMANOVA y1 BY a(1,3) /PMEANS=TABLES(a) PLOT /RESIDUALS=CASEWISE \
         /DESIGN MUPLUS a /DESIGN a."
    ));
    for title in ["Observed and Predicted Means", "Combined Adjusted Means"] {
        let mut found = tables.iter().filter(|t| t.title == title);
        let table = found.next().expect(title);
        assert!(found.next().is_none(), "{title}");
        assert!(table.caption.as_ref().unwrap().ends_with("Design 2"));
    }
    let cases = "Observed and Predicted Values for Each Case";
    assert_eq!(tables.iter().filter(|t| t.title == cases).count(), 2);
    check(&tables, &[(cases, "1", "Predicted", 17.5)]);
    let charts = engine.take_charts();
    assert_eq!(charts.len(), 1);
    assert!(charts[0].title.ends_with("Design 2"));
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("MUPLUS") && w.contains("Design 1"))
    );
    let error = run_error(&format!(
        "{DATA}\nMANOVA y1 BY a(1,3) /PMEANS=TABLES(b) /DESIGN MUPLUS a."
    ));
    assert!(error.contains("which is not a factor"), "{error}");
}

#[test]
fn continuous_pmeans_uses_weighted_fits_for_cells_tables_and_plot() {
    // The oracle fits each dependent with R's lm using the case weights.
    let (charts, tables) = charts_of(&format!(
        "{DATA}\nCOMPUTE w = 0.5 + (y3 > 12).\nWEIGHT BY w.\n\
         MANOVA y1 y2 BY a(1,3) b(1,2) WITH x y3 /ANALYSIS=y1 y2 WITH y3 \
         /PME=TABLES(a) PLO /RES=CAS /DES a b x."
    ));
    let pm = "Observed and Predicted Means";
    let combined = "Combined Adjusted Means";
    let cases = "Observed and Predicted Values for Each Case";
    check(
        &tables,
        &[
            (pm, "y1 / 1 / 2", "Obs. Mean", 19.325),
            (pm, "y1 / 1 / 2", "Adj. Mean", 17.6594509503711),
            (pm, "y1 / 1 / 2", "Est. Mean", 19.0021849648933),
            (pm, "y1 / 1 / 2", "Raw Resid.", 0.322815035106704),
            (pm, "y1 / 1 / 2", "Std. Resid.", 0.162340911771831),
            (pm, "y2 / 2 / 2", "Adj. Mean", 39.4024939903229),
            (pm, "y2 / 2 / 2", "Est. Mean", 41.2623562853971),
            (pm, "y2 / 2 / 2", "Std. Resid.", -0.0438174642027978),
            (combined, "y1 / 1", "Weighted Mean", 16.4451285928399),
            (combined, "y1 / 1", "Unweighted Mean", 16.7284704762639),
            (combined, "y2 / 1", "Weighted Mean", 36.7543728324309),
            (combined, "y2 / 1", "Unweighted Mean", 37.2519218680808),
            (cases, "1 / y1", "Predicted", 17.3627216220994),
            (cases, "1 / y1", "Std. Resid.", 1.07481896084523),
            (cases, "1 / y2", "Predicted", 37.6430107074223),
        ],
    );
    let means = points(chart(&charts, "MANOVA: predicted means of the cells"));
    assert_eq!(means.len(), 12);
    for (point, cell) in [(1, "y1 / 1 / 2"), (9, "y2 / 2 / 2")] {
        let expected = value(&tables, pm, cell, "Adj. Mean");
        assert!((means[point].1 - expected).abs() < 1e-9, "{means:?}");
    }
}

#[test]
fn within_cell_error_keeps_a_light_observation_in_either_order() {
    // The first cell contributes w / (1 + w) for w = 1e17. The other is constant.
    for pair in ["1 1 1\n1 0 1E17", "1 0 1E17\n1 1 1"] {
        let tables = run(&format!(
            "DATA LIST FREE /g y w.\nBEGIN DATA\n{pair}\n2 1 1E17\n2 1 1\nEND DATA.\n\
             WEIGHT BY w.\nMANOVA y BY g(1,2)."
        ));
        check(&tables, &[(SIG, "WITHIN CELLS", "SS", 1.0)]);
    }
}

#[test]
fn a_distant_light_case_does_not_hide_the_spread_of_the_heavy_cases() {
    // The light case contributes 1e34 and the two heavy cases contribute 0.5e34.
    for cell in [
        "1 1E17 1\n1 0 1E34\n1 1 1E34",
        "1 1 1E34\n1 0 1E34\n1 1E17 1",
    ] {
        let tables = run(&format!(
            "DATA LIST FREE /g y w.\nBEGIN DATA\n{cell}\n2 1 1E34\nEND DATA.\n\
             WEIGHT BY w.\nMANOVA y BY g(1,2)."
        ));
        let ss = value(&tables, SIG, "WITHIN CELLS", "SS");
        assert!((ss / 1.5e34 - 1.0).abs() < 1e-14, "{ss}");
    }
}

#[test]
fn shifted_covariate_keeps_manova_tests_and_estimates_in_their_original_units() {
    let tables = run(&format!(
        "{DATA}\nCOMPUTE v=x+1000000.\nMANOVA y1 y2 BY a(1,3) WITH v
         /PRINT=SIGNIF(MULTIV UNIV) PARAMETERS(ESTIM COR)
         /PMEANS /RESIDUALS=CASEWISE /DESIGN."
    ));
    let regression = "Regression Coefficients";
    let parameters = "Parameter Estimates";
    let means = "Observed and Predicted Means";
    let univ = "Univariate F-tests";
    let multiv = "Multivariate Tests of Significance";
    let cases = "Observed and Predicted Values for Each Case";
    let effect = "WITHIN CELLS Regression (S = 1, M = 0, N = 13) / Pillais";
    // R's QR fit on the offsets from the stored shifted values, with the estimates
    // and their covariance transformed to the original covariate scale.
    check(
        &tables,
        &[
            (regression, "y1 / v", "B", 1.0307505735059),
            (regression, "y1 / v", "Std. Err.", 0.1966068353148),
            (regression, "y2 / v", "B", 0.8849343610211),
            (regression, "y2 / v", "Std. Err.", 0.2463946381716),
            (parameters, "y1 / CONSTANT / 1", "Coeff.", -1030735.639223),
            (parameters, "y1 / CONSTANT / 1", "Std. Err.", 196607.8722375),
            (parameters, "y1 / A / 2", "Coeff.", -2.719222630437),
            (parameters, "y1 / A / 2", "Std. Err.", 0.5099561122387),
            (
                "Covariance Factors of Parameter Estimates",
                "1",
                "2",
                -1330.541042913,
            ),
            (means, "y1 / 1", "Adj. Mean", -1030738.358445),
            (means, "y1 / 1", "Est. Mean", 17.5),
            (
                univ,
                "WITHIN CELLS Regression / y1",
                "Hypoth. SS",
                117.2360241052,
            ),
            (
                univ,
                "WITHIN CELLS Regression / y1",
                "Error SS",
                123.6941425615,
            ),
            (univ, "A / y1", "Hypoth. SS", 198.6446869067),
            (univ, "WITHIN CELLS Regression / y1", "F", 27.4858989169),
            (multiv, effect, "Value", 0.543267789494),
            (multiv, effect, "Hypoth. DF", 2.0),
            (multiv, effect, "Error DF", 28.0),
            (cases, "1 / y1", "Predicted", 17.8841888501),
        ],
    );
}

#[test]
fn continuous_design_tests_compare_the_original_submodels_in_both_orders() {
    // R weighted QR on the stored offsets. Keep the raw product when the model
    // lacks its factor. In particular the UNIQUE test of A depends on the origin.
    for (x, unique_a, first_product, next_a) in [
        ("x", 0.097613594891, 0.652725845447, 0.139276789643),
        ("v", 0.073291540205, 0.683121758492, 0.072902554436),
    ] {
        let upper = x.to_uppercase();
        let forward = format!("{x} a a BY {x}");
        let reverse = format!("a BY {x} a {x}");
        let unique = [0.560051649733, unique_a, 0.073292424783];
        for (method, design, [slope, factor, product]) in [
            ("UNIQUE", &forward, unique),
            ("UNIQUE", &reverse, unique),
            (
                "SEQUENTIAL",
                &forward,
                [0.535060830464, 0.654522805248, 0.073292424783],
            ),
            (
                "SEQUENTIAL",
                &reverse,
                [0.560051649733, next_a, first_product],
            ),
        ] {
            let tables = run(&format!(
                "{DATA}\nCOMPUTE v=x+1000000.\nMANOVA y1 y2 BY a(1,3) WITH {x}
                 /ANALYSIS=y1 y2 /METHOD={method} /PRINT=SIGNIF(MULTIV UNIV)
                 /DESIGN={design}."
            ));
            check(
                &tables,
                &[
                    (
                        MV,
                        &format!("{upper} (S = 1, M = 0, N = 12) / Pillais"),
                        "Value",
                        slope,
                    ),
                    (MV, "A (S = 2, M = -0.5, N = 12) / Pillais", "Value", factor),
                    (
                        MV,
                        &format!("A BY {upper} (S = 2, M = -0.5, N = 12) / Pillais"),
                        "Value",
                        product,
                    ),
                    (UNI, "A / y1", "Error SS", 115.3705124484),
                    (UNI, "A / y2", "Error SS", 191.7859795009),
                ],
            );
        }
    }
}

#[test]
fn weighted_continuous_design_reports_original_parameters_and_fitted_values() {
    // R lm.wfit on v - 1E6. Subtract 1E6 times each slope from its intercept
    // and apply the same transformation on both sides of the covariance matrix.
    for (design, a, slope, interaction) in
        [("v a a BY v", "3", "2", "5"), ("a BY v a v", "4", "6", "2")]
    {
        let tables = run(&format!(
            "{DATA}\nCOMPUTE v=x+1000000.\nCOMPUTE w=0.5+MOD($CASENUM,5)/2.\nWEIGHT BY w.
             MANOVA y1 y2 BY a(1,3) WITH v /ANALYSIS=y1 y2
             /PRINT=PARAMETERS(ESTIM COR) /PMEANS /RESIDUALS=CASEWISE /DESIGN={design}."
        ));
        let pe = "Parameter Estimates";
        let pm = "Observed and Predicted Means";
        let cases = "Observed and Predicted Values for Each Case";
        check(
            &tables,
            &[
                (UNI, "A / y1", "Hypoth. SS", 2.32081623783),
                (UNI, "A / y1", "Error SS", 155.680810142),
                (UNI, "V / y2", "Hypoth. SS", 89.850611044),
                (pe, "y1 / CONSTANT / 1", "Coeff.", -938757.518468),
                (pe, "y1 / CONSTANT / 1", "Std. Err.", 161145.586929),
                (pe, &format!("y1 / A / {a}"), "Coeff.", 33496.6901982),
                (pe, &format!("y1 / A / {a}"), "Std. Err.", 239507.537408),
                (pe, &format!("y1 / V / {slope}"), "Coeff.", 0.938773000857),
                (
                    pe,
                    &format!("y1 / A BY V / {interaction}"),
                    "Coeff.",
                    -0.0334996276044,
                ),
                (
                    "Covariance Factors of Parameter Estimates",
                    "1",
                    a,
                    1516696978.88419,
                ),
                (pm, "y1 / 1", "Adj. Mean", 16.946875),
                (pm, "y1 / 1", "Est. Mean", 16.946875),
                (cases, "1 / y1", "Predicted", 17.5239867755),
            ],
        );
    }
}

#[test]
fn continuous_design_only_uses_retained_matching_columns() {
    // The omitted factor or intercept must not become an extra fitted direction.
    for (method, design, error) in [
        ("CONSTANT", "v a BY v", 123.694021752),
        ("NOCONSTANT", "v a a BY v", 232.964279804),
        // h duplicates A's first contrast. A's rejected column cannot center
        // the first product, which is redundant at the raw sweep tolerance.
        ("CONSTANT", "h a a BY v", 233.215826206),
    ] {
        let tables = run(&format!(
            "{DATA}\nCOMPUTE v=x+1000000.\nCOMPUTE h=(a=1)-(a=3).
             MANOVA y1 y2 BY a(1,3) WITH v h /ANALYSIS=y1 y2
             /METHOD={method} /DESIGN={design}."
        ));
        check(&tables, &[(UNI, "A BY V / y1", "Error SS", error)]);
    }
}

#[test]
fn omitting_an_alias_can_restore_a_pair_only_in_the_reduced_design() {
    // H duplicates the first contrast of A. Without H, both products can
    // use their factors. That raises the reduced rank above the full rank.
    for default in ["WR", "1"] {
        let (engine, tables) = crate::common::engine_run(&format!(
            "{DATA}\nCOMPUTE v=x+1000000.\nCOMPUTE h=(a=1)-(a=3).
             MANOVA y1 y2 BY a(1,3) WITH v h /ANALYSIS=y1 y2 /ERROR={default}
             /PRINT=SIGNIF(HYPOTH SINGLEDF) PARAMETERS /PMEANS /RESIDUALS=CASEWISE
             /DESIGN=h=1 VS WR a VS 1 a BY v VS WR."
        ));
        let warnings = engine.warnings();
        assert!(
            warnings.iter().any(|w| w.contains("UNIQUE test of H")
                && w.contains("reduced model has rank 5")
                && w.contains("full model has rank 4")),
            "{warnings:?}"
        );
        for (title, names) in [
            (MV, ["H / Pillais", "A / Pillais"]),
            (UNI, ["H / y1", "A / y1"]),
        ] {
            let t = tables.iter().find(|t| t.title == title).unwrap();
            let keys = row_keys(t);
            for name in names {
                let i = keys
                    .iter()
                    .position(|k| k == name)
                    .unwrap_or_else(|| panic!("{keys:?}"));
                assert!(
                    t.rows[i][2..]
                        .iter()
                        .all(|cell| matches!(cell, Cell::Empty))
                );
            }
            assert!(
                !keys
                    .iter()
                    .any(|k| k.starts_with("A (1)") || k.starts_with("H (1)"))
            );
        }
        assert_eq!(
            tables
                .iter()
                .filter(|t| t.title == "Hypothesis SSCP Matrix")
                .count(),
            1
        );
        let suffix = if default == "WR" {
            ""
        } else {
            " (vs WITHIN+RESIDUAL)"
        };
        check(
            &tables,
            &[
                (
                    UNI,
                    &format!("A BY V{suffix} / y1"),
                    "Error SS",
                    233.215826206,
                ),
                (
                    "Parameter Estimates",
                    "y1 / H / 2",
                    "Coeff.",
                    -2.98506611005,
                ),
                (
                    "Parameter Estimates",
                    "y1 / H / 2",
                    "Std. Err.",
                    0.70881079569,
                ),
                ("Observed and Predicted Means", "y1 / 1", "Est. Mean", 17.5),
                (
                    "Observed and Predicted Values for Each Case",
                    "1 / y1",
                    "Predicted",
                    17.5,
                ),
            ],
        );
    }
}

#[test]
fn shifted_design_and_analysis_covariate_keep_distinct_origins() {
    let t = run(&format!(
        "{DATA}\nCOMPUTE v=x+1000000.\nCOMPUTE z=y3+1000000.
         MANOVA y1 y2 BY a(1,3) WITH v z /ANALYSIS=y1 y2 WITH z
         /PMEANS /RESIDUALS=CASEWISE /DESIGN=v a a BY v."
    ));
    check(
        &t,
        &[
            (UNI, "V / y1", "Error SS", 109.3813383734),
            (
                "Observed and Predicted Means",
                "y1 / 1",
                "Adj. Mean",
                274436.533221,
            ),
            ("Observed and Predicted Means", "y1 / 1", "Est. Mean", 17.5),
            (
                "Observed and Predicted Values for Each Case",
                "1 / y1",
                "Predicted",
                17.4054011833,
            ),
        ],
    );
}

#[test]
fn continuous_design_keeps_the_earlier_alias_and_respects_the_raw_norm_floor() {
    for v in ["1000000", "x+1000000000"] {
        for (design, kept, omitted) in [
            ("a a BY v", "y1 / A / 2", "y1 / A BY V / 4"),
            ("a BY v a", "y1 / A BY V / 2", "y1 / A / 4"),
        ] {
            let tables = run(&format!(
                "{DATA}\nCOMPUTE v={v}.\nMANOVA y1 y2 BY a(1,3) WITH v
                 /ANALYSIS=y1 y2 /PRINT=PARAMETERS /DESIGN={design}."
            ));
            let pe = tables
                .iter()
                .find(|t| t.title == "Parameter Estimates")
                .unwrap();
            let coefficient = |name| {
                let i = row_keys(pe).iter().position(|k| k == name).unwrap();
                pe.rows[i].get(3)
            };
            assert!(matches!(coefficient(kept), Some(Cell::Number(_))));
            assert!(matches!(coefficient(omitted), None | Some(Cell::Empty)));
            check(&tables, &[(UNI, "A / y1", "Error SS", 240.930166667)]);
        }
    }
}

#[test]
fn shifted_covariate_below_the_raw_norm_tolerance_is_redundant() {
    let tables = run(&format!(
        "{DATA}\nCOMPUTE v=x+1000000000.\nMANOVA y1 y2 BY a(1,3) WITH v
         /PRINT=SIGNIF(MULTIV UNIV) PARAMETERS(ESTIM)
         /RESIDUALS=CASEWISE /DESIGN."
    ));
    let regression = tables
        .iter()
        .find(|t| t.title == "Regression Coefficients")
        .unwrap();
    assert_eq!(row_keys(regression), ["y1 / v", "y2 / v"]);
    assert!(
        regression
            .rows
            .iter()
            .all(|row| matches!(row.get(2), None | Some(Cell::Empty)))
    );
    // At this shift R's default QR keeps three columns. The fit is the factor-only fit.
    check(
        &tables,
        &[
            (
                "Parameter Estimates",
                "y1 / CONSTANT / 1",
                "Coeff.",
                20.37055555555555,
            ),
            (
                "Observed and Predicted Values for Each Case",
                "1 / y1",
                "Predicted",
                17.5,
            ),
        ],
    );
}

#[test]
fn continuous_pmeans_fits_each_split_with_its_own_nonempty_cells() {
    let tables = run(&format!(
        "{DATA}\nCOMPUTE g = (y3 > 12).\nSORT CASES BY g.\nSPLIT FILE BY g.\n\
         MANOVA y1 BY a(1,3) b(1,2) WITH x /ANALYSIS=y1 /PMEANS /DESIGN a b x."
    ));
    let pm = "Observed and Predicted Means";
    check(
        &tables,
        &[
            (pm, "0 / y1 / 1 / 2", "Adj. Mean", 16.58),
            (pm, "0 / y1 / 3 / 2", "Std. Resid.", 0.0),
            (pm, "1 / y1 / 1 / 2", "Obs. Mean", 23.9),
            (pm, "1 / y1 / 1 / 2", "Adj. Mean", 21.7144012824317),
            (pm, "1 / y1 / 1 / 2", "Std. Resid.", 1.0319955346642),
            (pm, "1 / y1 / 2 / 2", "Est. Mean", 20.9942617831815),
        ],
    );
}

#[test]
fn continuous_designs_respect_muplus_suppression_and_validation() {
    let head = format!("{DATA}\nMANOVA y1 BY a(1,3) b(1,2) WITH x /ANALYSIS=y1");
    let (mut engine, tables) = crate::common::engine_run(&format!(
        "{head} /PMEANS=TABLES(a) PLOT /RESIDUALS=CASEWISE PLOT \
         /DESIGN MUPLUS a b x /DESIGN a b x."
    ));
    let pm = "Observed and Predicted Means";
    for title in [pm, "Combined Adjusted Means"] {
        let found: Vec<_> = tables.iter().filter(|t| t.title == title).collect();
        assert_eq!(found.len(), 1, "{title}");
        assert!(found[0].caption.as_ref().unwrap().ends_with("Design 2"));
    }
    check(
        &tables,
        &[(pm, "y1 / 1 / 1", "Adj. Mean", 17.0262460711874)],
    );
    let cases = "Observed and Predicted Values for Each Case";
    for design in ["Design 1", "Design 2"] {
        let casewise = tables
            .iter()
            .find(|t| t.title == cases && t.caption.as_ref().unwrap().ends_with(design))
            .expect(design);
        check(
            std::slice::from_ref(casewise),
            &[
                (cases, "1", "Predicted", 17.0473569141512),
                (cases, "1", "Std. Resid.", 1.27281572479715),
            ],
        );
    }
    let charts = engine.take_charts();
    assert_eq!(charts.len(), 11);
    chart(&charts, "MANOVA: predicted means of the cells; Design 2");
    for design in ["Design 1", "Design 2"] {
        let residuals = points(chart(
            &charts,
            &format!("MANOVA: standardized residuals of y1 against predicted values; {design}"),
        ));
        assert_eq!(residuals.len(), 33);
        assert!((residuals[0].0 - 17.0473569141512).abs() < 1e-9);
        assert!((residuals[0].1 - 1.27281572479715).abs() < 1e-9);
    }
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("MUPLUS") && w.contains("Design 1"))
    );
    for (request, expected) in [
        ("TABLES(x)", "not a factor"),
        ("VARIABLES(x)", "not a dependent variable"),
    ] {
        let error = run_error(&format!("{head} /PMEANS={request} /DESIGN MUPLUS a b x."));
        assert!(error.to_lowercase().contains(expected), "{error}");
    }
}

#[test]
fn covariates_that_vary_over_the_times() {
    // R: lm of the transformed scores on the groups and the same transformation of v4 to v6
    let t = run(&format!(
        "{CROSSED}\nMANOVA v1 v2 v3 BY g(1,3) WITH v4 v5 v6 /WSFACTORS=t(3)."
    ));
    check(
        &t,
        &[
            (
                MV,
                "T (S = 1, M = 0, N = 3.5) / Wilks",
                "Value",
                0.75851989118946,
            ),
            (
                MV,
                "T (S = 1, M = 0, N = 3.5) / Wilks",
                "Approx. F",
                1.4326064514187,
            ),
            (MV, "T (S = 1, M = 0, N = 3.5) / Wilks", "Error DF", 9.0),
            (SIG, "G", "F", 2.9945399902483),
            (SIG, "G", "Sig of F", 0.0915641637539739),
        ],
    );
}

#[test]
fn observed_power_of_f_and_t_tests() {
    // R: the noncentrality is F times its hypothesis df (|t| for a t test) and the power is
    // the upper tail of the noncentral F (two tails of the noncentral t) beyond the critical
    // value, from qf, pf, qt and pt with ncp
    let t = run(&format!(
        "{DATA}\nMANOVA y1 BY a(1,3) b(1,2) /PRINT=PARAMETERS /POWER=F(.1) T(.01)."
    ));
    let pe = "Parameter Estimates";
    check(
        &t,
        &[
            (SIG, "A", "Noncent. Parameter", 22.0291628046903),
            (SIG, "A", "Observed Power", 0.993881938010872),
            (pe, "A / 2", "t-Value", -4.1178788549549),
            (pe, "A / 2", "Noncent. Parameter", 4.1178788549549),
            (pe, "A / 2", "Observed Power", 0.900526361942133),
        ],
    );
    // multivariate (approximate): each criterion's eta squared over one less it, times the
    // error df of its F; Roy's root has no F and so no power
    let source = "MANOVA y1 y2 y3 BY a(1,3) b(1,2) WITH x";
    let t = run(&format!("{DATA}\n{source} /POWER."));
    let a = "A (S = 2, M = 0, N = 11)";
    let b = "B (S = 1, M = 0.5, N = 11)";
    let mut expected = Vec::new();
    for (row, lambda, power) in [
        (
            format!("{a} / Pillais"),
            38.7714682424973,
            0.997785078884834,
        ),
        (format!("{a} / Wilks"), 45.9884119424279, 0.999555121062253),
        (
            format!("{a} / Hotellings"),
            53.339182490171,
            0.999918092410058,
        ),
        (format!("{b} / Wilks"), 34.0050232200048, 0.997582910535303),
        ("A / y2".to_string(), 0.5025349018029, 0.0853371324502979),
        ("B / y3".to_string(), 21.4542719833618, 0.99370167216524),
    ] {
        let title = if row.contains('(') { MV } else { UNI };
        expected.push((title, row.clone(), "Noncent. Parameter", lambda));
        expected.push((title, row, "Observed Power", power));
    }
    let expected: Vec<(&str, &str, &str, f64)> = expected
        .iter()
        .map(|(t, r, c, v)| (*t, r.as_str(), *c, *v))
        .collect();
    check(&t, &expected);
    let mv = t.iter().find(|t| t.title == MV).unwrap();
    let roys = row_keys(mv)
        .iter()
        .position(|k| *k == format!("{a} / Roys"))
        .unwrap();
    assert!(matches!(mv.rows[roys].last(), Some(Cell::Empty)));
    // EXACT with one hypothesis df: Hotelling's trace times the error df, for every criterion;
    // an effect of more hypothesis df gets none
    let t = run(&format!("{DATA}\n{source} /POWER=EXACT F(.05)."));
    for name in ["Pillais", "Roys"] {
        let row = format!("{b} / {name}");
        check(
            &t,
            &[
                (MV, &row, "Noncent. Parameter", 36.8387751550052),
                (MV, &row, "Observed Power", 0.998773481027223),
            ],
        );
    }
    let mv = t.iter().find(|t| t.title == MV).unwrap();
    let pillais = row_keys(mv)
        .iter()
        .position(|k| *k == format!("{a} / Pillais"))
        .unwrap();
    assert!(matches!(mv.rows[pillais].last(), Some(Cell::Empty)));
}

#[test]
fn multivariate_intervals_of_the_estimates() {
    // R: the multipliers from the F approximation of each criterion (qf) at level .9 for the
    // three dependents, the error df 26 and a family of 2 (the term A) or 1; one df makes
    // every criterion Hotelling's T^2: sqrt(3 * 26 / 24 * qf(.9, 3, 24))
    let k = |cint: &str, row: &str| {
        let t = run(&format!(
            "{DATA}\nMANOVA y1 y2 y3 BY a(1,3) b(1,2) WITH x /PRINT=PARAMETERS /CINTERVAL={cint}."
        ));
        let (title, coeff) = if row.ends_with("/ x") {
            ("Regression Coefficients", "B")
        } else {
            ("Parameter Estimates", "Coeff.")
        };
        let b = value(&t, title, row, coeff);
        (b - value(&t, title, row, "Lower -90%")) / value(&t, title, row, "Std. Err.")
    };
    for (cint, row, want) in [
        (
            "JOINT(.9) MULTIVARIATE(PILLAI)",
            "y1 / A / 2",
            3.91276237209361,
        ),
        (
            "JOINT(.9) MULTIVARIATE(WILKS)",
            "y2 / A / 3",
            3.71775646520788,
        ),
        ("JOINT(.9) MULT(HOTELLING)", "y3 / A / 2", 3.59580342940298),
        (
            "JOINT(.9) MULTIVARIATE(BONFER)",
            "y1 / A / 2",
            2.55894238571891,
        ),
        ("JOINT(.9) MULTIVARIATE(PILLAI)", "y1 / x", 2.75027571871239),
        (
            "INDIVIDUAL(.9) MULTIVARIATE(ROY)",
            "y2 / A / 2",
            2.75027571871239,
        ),
        (
            "INDIVIDUAL(.9) MULTIVARIATE(WILKS)",
            "y2 / B / 4",
            2.75027571871239,
        ),
        // For term A solve 25 G (1-G)^12 + (1-G)^25 = .1, then take sqrt(26 G/(1-G)).
        ("JOINT(.9) MULT(ROY)", "y1 / A / 2", 3.3602448117194967),
        (
            "JOINT(.9) MULTIVARIATE(ROY)",
            "y3 / A / 3",
            3.3602448117194967,
        ),
        ("JOINT(.9) MULT(ROY)", "y1 / x", 2.75027571871239),
    ] {
        let got = k(cint, row);
        assert!((got - want).abs() < 1e-8, "{cint} {row}: {got} vs {want}");
    }
}

#[test]
fn joint_roy_uses_the_covariate_family_without_print_parameters() {
    // Two covariates leave 25 error df. Integrating the two-root density
    // with m = -1/2 and n = 11 gives G = 0.2488147108148107.
    let t = run(&format!(
        "{DATA}\nMANOVA y1 y2 BY a(1,3) b(1,2) WITH x y3 /CINTERVAL=JOINT(.9) MULT(ROY)."
    ));
    for row in ["y1 / x", "y2 / y3"] {
        let cell = |col| value(&t, "Regression Coefficients", row, col);
        let k = (cell("B") - cell("Lower -90%")) / cell("Std. Err.");
        assert!((k - 2.877626962720948).abs() < 1e-10, "{row} {k}");
    }
}

#[test]
fn joint_roy_intervals_at_the_lower_error_df_boundary() {
    let data = "DATA LIST FREE /g u v.
BEGIN DATA
1 2 4
1 4 3
2 6 8
2 7 9
3 5 1
4 2 7
END DATA.";
    for (level, pct, g) in [
        ("", 95, 0.999374226850742),
        ("(.99)", 99, 0.999974998753016),
    ] {
        let t = run(&format!(
            "{data}\nMANOVA u v BY g(1,4) /PRINT=PARAMETERS /CINTERVAL=JOINT{level} MULT(ROY)."
        ));
        let cell = |col: &str| value(&t, "Parameter Estimates", "u / G / 2", col);
        let width = cell("CL- Upper") - cell(&format!("Lower -{pct}%"));
        let odds = (width / (2.0 * cell("Std. Err."))).powi(2) / 2.0;
        assert!((odds / (1.0 + odds) - g).abs() < 1e-14);
    }
    let (commands, errors) = parse(&format!(
        "{}\nMANOVA u v BY g(1,4) /PRINT=PARAMETERS /CINTERVAL=JOINT MULT(ROY).",
        data.replace("2 7 9\n", "")
    ));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in commands {
        engine.execute(&command.command).unwrap();
    }
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("joint Roy interval") && w.contains("1 error df"))
    );
}

#[test]
fn principal_components_of_the_error_matrices() {
    // R: eigen of the within-cell covariance after x (and of its correlations), loadings as
    // vectors times root values with positive column sums; varimax of the first two with
    // Kaiser normalization, columns by their sums of squares (R's varimax stops a little early,
    // so the reference turns the pair by the exact angle until it no longer moves)
    let pc = |extra: &str| {
        run(&format!(
            "{DATA}\nMANOVA y1 y2 y3 BY a(1,3) b(1,2) WITH x /PCOMPS {extra} /DESIGN."
        ))
    };
    let t = pc("COR ROTATE(VARIMAX) NCOMP(1)");
    let (cl, rl) = ("Component Loadings", "Rotated Component Loadings");
    check(
        &t,
        &[
            ("Principal Components", "1", "Eigenvalue", 1.17204642061415),
            ("Principal Components", "2", "Pct of Var", 32.390149102827),
            (cl, "y1", "Component 2", 0.911373857439108),
            (cl, "y3", "Component 3", -0.661462270041933),
            (rl, "y2", "Component 1", 0.763767173077893),
            (rl, "y1", "Component 2", 0.998375184931312),
            (rl, "y3", "Component 2", 0.0602758749460019),
        ],
    );
    let rotated = t.iter().find(|t| t.title == rl).unwrap();
    assert_eq!(rotated.column_titles().len(), 3);
    let t = pc("COV MINEIGEN(1.5)");
    check(
        &t,
        &[
            ("Principal Components", "3", "Eigenvalue", 1.4443934345362),
            ("Principal Components", "1", "Cum Pct", 51.9140760702648),
            (cl, "y2", "Component 1", 2.38291759138411),
            (cl, "y1", "Component 2", 1.97040804877439),
        ],
    );
    let loadings = t.iter().find(|t| t.title == cl).unwrap();
    assert_eq!(loadings.column_titles().len(), 3);
    assert!(!t.iter().any(|t| t.title == rl));
}

#[test]
fn discriminant_functions_of_each_effect() {
    // R: the eigenvectors of E^-1 H scaled to unit variance within the error (the scaling of
    // MASS::lda for one factor), signed so their correlations with the dependents add up to
    // more than 0; the estimates are the sum-to-zero coefficients times them; dimension
    // reduction Sig. 6.2e-05 for both roots and 0.066 for the second; the rotation as for
    // PCOMPS
    let t = run(&format!(
        "{DATA}\nMANOVA y1 y2 y3 BY a(1,3) /DISCRIM=ALL ALPHA(.25) /DESIGN."
    ));
    let raw = "Raw Discriminant Function Coefficients";
    let rc = "Rotated Correlations between Dependent and Canonical Variables";
    check(
        &t,
        &[
            (raw, "A / y1", "Function 1", 0.401975529748379),
            (raw, "A / y3", "Function 2", 0.478627565660424),
            (
                "Standardized Discriminant Function Coefficients",
                "A / y2",
                "Function 1",
                -0.712408044959842,
            ),
            (
                "Correlations between Dependent and Canonical Variables",
                "A / y3",
                "Function 2",
                0.91253639365901,
            ),
            (
                "Estimates of Effects for Canonical Variables",
                "A / 2",
                "Function 1",
                -1.09421700242209,
            ),
            (
                "Estimates of Effects for Canonical Variables",
                "A / 3",
                "Function 2",
                0.615471445385073,
            ),
            (rc, "A / y3", "Function 1", 0.896070453770352),
            (rc, "A / y1", "Function 2", 0.87391198572509),
        ],
    );
    // at ALPHA .05 only the first function is kept, so nothing is rotated
    let t = run(&format!(
        "{DATA}\nMANOVA y1 y2 y3 BY a(1,3) /DISCRIM RAW ROTATE ALPHA(.05) /DESIGN."
    ));
    let table = t.iter().find(|t| t.title == raw).unwrap();
    assert_eq!(table.column_titles().len(), 3);
    assert!(!t.iter().any(|t| t.title == rc));
    // the covariate: a canonical correlation analysis against the within-cell error
    let t = run(&format!(
        "{DATA}\nMANOVA y1 y2 y3 BY a(1,3) b(1,2) WITH x /DISCRIM RAW ESTIM /DESIGN."
    ));
    let r = "WITHIN CELLS Regression";
    check(
        &t,
        &[
            (raw, &format!("{r} / y2"), "Function 1", 0.216860369097278),
            (
                "Estimates of Effects for Canonical Variables",
                &format!("{r} / x"),
                "Function 1",
                0.672566919263979,
            ),
        ],
    );
}

/// The rows of the tables a run produced after its Cases table, as text, to compare runs.
fn signature(tables: &[Table]) -> Vec<String> {
    tables
        .iter()
        .skip(1)
        .map(|t| format!("{} {:?} {:?}", t.title, t.columns, t.rows))
        .collect()
}

/// A group of ANALYSIS is an analysis of its own: the grouped run gives the tables of the single
/// runs one after the other. A CONDITIONAL group takes the variables of the earlier groups as
/// covariates, and the covariates after the parentheses go to every group.
#[test]
fn groups_of_analyses_are_separate_analyses() {
    let one = |analysis: &str| {
        signature(&run(&format!(
            "{DATA}\nMANOVA y1 y2 y3 BY a(1,3) b(1,2) WITH x /ANALYSIS={analysis} /DESIGN."
        )))
    };
    let grouped = |analysis: &str| {
        signature(&run(&format!(
            "{DATA}\nMANOVA y1 y2 y3 BY a(1,3) b(1,2) WITH x /ANALYSIS{analysis} /DESIGN."
        )))
    };
    let both = |first: &str, second: &str| [one(first), one(second)].concat();
    assert_eq!(grouped("=(y1 y2 / y3)"), both("y1 y2", "y3"));
    assert_eq!(grouped("(UNCONDITIONAL)=(y1 y2 / y3)"), both("y1 y2", "y3"));
    assert_eq!(grouped("=(y1 / y3) WITH x"), both("y1 WITH x", "y3 WITH x"));
    assert_eq!(
        grouped("=(y1 WITH y2 / y3) WITH x"),
        both("y1 WITH y2 x", "y3 WITH x")
    );
    assert_eq!(
        grouped("(CONDITIONAL)=(y1 / y3 / y2)"),
        [one("y1"), one("y3 WITH y1"), one("y2 WITH y1 y3")].concat()
    );
    assert_eq!(
        grouped("(CONDITIONAL)=(y1 WITH x / y3) WITH y2"),
        both("y1 WITH x y2", "y3 WITH y2 y1 x")
    );
}

/// The second analysis of ANALYSIS(CONDITIONAL)=(y1 / y3) is y3 with y1 as a covariate. Base R:
/// `drop1` of lm(y3 ~ y1 + a * b), whose error sum of squares is 43.135665042109 on 26 df.
#[test]
fn a_conditional_group_adjusts_for_the_earlier_ones() {
    let t = run(&format!(
        "{DATA}\nMANOVA y1 y3 BY a(1,3) b(1,2) /ANALYSIS(CONDITIONAL)=(y1 / y3) /DESIGN."
    ));
    let tables: Vec<&Table> = t.iter().filter(|t| t.title == SIG).collect();
    assert_eq!(tables.len(), 2);
    let second = std::slice::from_ref(tables[1]);
    let second: Vec<Table> = second.iter().map(|t| (*t).clone()).collect();
    check(
        &second,
        &[
            (SIG, "WITHIN CELLS", "SS", 43.135665042109),
            (SIG, "WITHIN CELLS", "DF", 26.0),
            (SIG, "REGRESSION", "SS", 7.4140016245573),
            (SIG, "REGRESSION", "F", 4.4687856800240),
            (SIG, "REGRESSION", "Sig of F", 0.044268747793055),
            (SIG, "A BY B", "SS", 12.0030199068347),
            (SIG, "A BY B", "F", 3.6174070490515),
            (SIG, "A BY B", "Sig of F", 0.041109408077473),
        ],
    );
    // the first analysis is y1 alone: the error of y1 without covariates
    let first: Vec<Table> = vec![tables[0].clone()];
    check(&first, &[(SIG, "WITHIN CELLS", "SS", 217.70033333333345)]);
}

#[test]
fn groups_of_analyses_must_not_overlap() {
    for (analysis, words) in [
        ("(y1 y2 / y2)", "y2 more than once"),
        ("(y1 / y2 WITH y1)", "y1 more than once"),
        ("(y1 / y2) WITH y1", "y1 more than once"),
        ("(y1 / y2) WITH x x", "x more than once"),
        ("(y1 / y9)", "y9"),
    ] {
        let message = run_error(&format!(
            "{DATA}\nMANOVA y1 y2 y3 BY a(1,3) WITH x /ANALYSIS={analysis} /DESIGN."
        ));
        assert!(message.contains(words), "{analysis}: {message}");
    }
}

/// ANALYSIS names the variables of a repeated measures analysis: its dependents are the cells
/// in the order named, its covariates the constant ones named after WITH.
#[test]
fn analysis_with_wsfactors_names_the_cells_and_the_covariates() {
    let kept = |t: Vec<Table>| -> Vec<String> {
        t.iter()
            .filter(|t| t.title.contains("Significance") || t.title.contains("Sphericity"))
            .map(|t| format!("{} {:?} {:?}", t.title, t.columns, t.rows))
            .collect()
    };
    let main = |list: &str, extra: &str| {
        kept(run(&format!(
            "{TIMES}\nMANOVA {list} /WSFACTORS=t(3) {extra} /DESIGN."
        )))
    };
    // leaving the covariate out of ANALYSIS is the analysis without it
    assert_eq!(
        main("y1 y2 y3 BY g(1,2) WITH (x)", "/ANALYSIS=y1 y2 y3"),
        main("y1 y2 y3 BY g(1,2)", "")
    );
    // naming it after WITH is the analysis with it
    assert_eq!(
        main("y1 y2 y3 BY g(1,2) WITH (x)", "/ANALYSIS=y1 y2 y3 WITH x"),
        main("y1 y2 y3 BY g(1,2) WITH (x)", "")
    );
    // the order named is the order of the cells
    assert_eq!(
        main("y1 y2 y3 BY g(1,2)", "/ANALYSIS=y3 y2 y1"),
        main("y3 y2 y1 BY g(1,2)", "")
    );
    // a group of six dependents is two analyses of three cells
    let t = run(&format!(
        "{TIMES}\nCOMPUTE z1=y1*2+x.\nCOMPUTE z2=y2+x*x.\nCOMPUTE z3=y3-x.\n\
         MANOVA y1 y2 y3 z1 z2 z3 BY g(1,2) /WSFACTORS=t(3) /ANALYSIS=(y1 y2 y3 / z1 z2 z3) /DESIGN."
    ));
    let two = kept(t);
    let single: Vec<String> = [
        main("y1 y2 y3 BY g(1,2)", ""),
        kept(run(&format!(
            "{TIMES}\nCOMPUTE z1=y1*2+x.\nCOMPUTE z2=y2+x*x.\nCOMPUTE z3=y3-x.\n\
             MANOVA z1 z2 z3 BY g(1,2) /WSFACTORS=t(3) /DESIGN."
        ))),
    ]
    .concat();
    assert_eq!(two, single);
    // CONDITIONAL: the first group's cells are a varying covariate set (one covariate for each
    // cell, each analysis taking its transformation) of the second group
    let setup = "COMPUTE z1=y1*2+x.\nCOMPUTE z2=y2+x*x.\nCOMPUTE z3=y3-x.\n";
    let conditional = kept(run(&format!(
        "{TIMES}\n{setup}MANOVA y1 y2 y3 z1 z2 z3 BY g(1,2) /WSFACTORS=t(3) \
         /ANALYSIS(CONDITIONAL)=(y1 y2 y3 / z1 z2 z3) /DESIGN."
    )));
    let second = kept(run(&format!(
        "{TIMES}\n{setup}MANOVA z1 z2 z3 BY g(1,2) WITH y1 y2 y3 /WSFACTORS=t(3) /DESIGN."
    )));
    let expected = [main("y1 y2 y3 BY g(1,2)", ""), second].concat();
    assert_eq!(conditional, expected);
}

fn matrix_path(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("statscraft-manova-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("m.sav").display().to_string()
}

/// Two runs' tables agree: the same titles and shapes, texts equal, numbers to 1e-8 relative.
fn same_tables(got: &[Table], want: &[Table]) {
    assert_eq!(got.len(), want.len(), "number of tables");
    for (g, w) in got.iter().zip(want) {
        assert_eq!((&g.title, &g.columns), (&w.title, &w.columns));
        assert_eq!(g.rows.len(), w.rows.len(), "{}", g.title);
        for (rg, rw) in g.rows.iter().zip(&w.rows) {
            for (cg, cw) in rg.iter().zip(rw) {
                match (cg, cw) {
                    (Cell::Number(a), Cell::Number(b)) => assert!(
                        (a - b).abs() <= 1e-8 * b.abs().max(1.0),
                        "{} {rg:?} against {rw:?}",
                        g.title
                    ),
                    (a, b) => assert_eq!(format!("{a:?}"), format!("{b:?}"), "{}", g.title),
                }
            }
        }
    }
}

fn after_cases(t: Vec<Table>) -> Vec<Table> {
    t.into_iter().skip(1).collect()
}

fn engine_after(source: &str) -> Engine {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in &commands {
        engine
            .execute(&command.command)
            .unwrap_or_else(|e| panic!("line {}: {e}", command.first_line));
    }
    engine
}

fn column(engine: &Engine, name: &str) -> Vec<Option<f64>> {
    match engine.dataset().unwrap().variable(name).unwrap().values() {
        statscraft_data::Values::Numeric(v) => v.iter().collect(),
        _ => panic!("{name} is not numeric"),
    }
}

/// MATRIX=OUT: the records N (total), N and MEAN of every cell with its factor values, STDDEV
/// and CORR of the within-cells moments. Base R: the cell means and sizes, and from the
/// residuals of lm(cbind(y1, y2, x) ~ a * b) (27 df) the pooled standard deviations and
/// correlations.
#[test]
fn matrix_out_writes_the_cells_and_the_within_cells_moments() {
    let path = matrix_path("out");
    let engine = engine_after(&format!(
        "{DATA}\nMANOVA y1 y2 BY a(1,3) b(1,2) WITH x /MATRIX=OUT('{path}') /DESIGN.\nGET FILE='{path}'."
    ));
    let names: Vec<&str> = engine.dataset().unwrap().variable_names().collect();
    assert_eq!(names, ["ROWTYPE_", "a", "b", "VARNAME_", "y1", "y2", "x"]);
    assert_eq!(engine.dataset().unwrap().case_count(), 17);
    let (a, b) = (column(&engine, "a"), column(&engine, "b"));
    let (y1, y2, x) = (
        column(&engine, "y1"),
        column(&engine, "y2"),
        column(&engine, "x"),
    );
    let close = |got: Option<f64>, want: f64, what: &str| {
        let got = got.unwrap_or(f64::NAN);
        assert!((got - want).abs() < 1e-9, "{what}: {got} against {want}");
    };
    // the total number, with no factor values
    assert_eq!(
        (a[0], b[0], y1[0], x[0]),
        (None, None, Some(33.0), Some(33.0))
    );
    // cell (1, 1): N then MEAN
    assert_eq!((a[1], b[1], y1[1]), (Some(1.0), Some(1.0), Some(5.0)));
    close(y1[2], 17.14, "mean y1");
    close(y2[2], 37.12, "mean y2");
    close(x[2], 5.48, "mean x");
    // cell (3, 2), the last
    assert_eq!((a[11], b[11], y1[11]), (Some(3.0), Some(2.0), Some(6.0)));
    close(y1[12], 24.3833333333333, "mean y1");
    close(y2[12], 38.6166666666667, "mean y2");
    close(x[12], 5.18333333333333, "mean x");
    // the pooled records have no factor values
    assert!(a[13..].iter().chain(&b[13..]).all(Option::is_none));
    close(y1[13], 2.83953786885, "sd y1");
    close(y2[13], 3.02584341879, "sd y2");
    close(x[13], 1.97966514191, "sd x");
    close(y2[14], 0.479721471633, "r y1 y2");
    close(x[14], 0.724991550578, "r y1 x");
    close(x[15], 0.628366252904, "r y2 x");
    close(y1[16], 0.724991550578, "r x y1");
    std::fs::remove_file(&path).ok();
}

/// An analysis from the matrix equals the analysis of the data: designs with and without a
/// covariate, the univariate and multivariate tests, parameter estimates and adjusted means.
#[test]
fn an_analysis_from_the_matrix_equals_the_analysis_of_the_data() {
    let path = matrix_path("in");
    let body = "MANOVA y1 y2 BY a(1,3) b(1,2) WITH x";
    let options = "/PRINT=SIGNIF(UNIV EIGEN) PARAMETERS(ESTIM) ERROR(COR) /PMEANS /DESIGN /DESIGN a b /DESIGN a BY b";
    let data = after_cases(run(&format!(
        "{DATA}\n{body} /MATRIX=OUT('{path}') {options}."
    )));
    let from = after_cases(run(&format!(
        "{DATA}\n{body} /MATRIX=IN('{path}') {options}."
    )));
    assert!(data.len() > 10);
    same_tables(&from, &data);
    // the active dataset can be the matrix file: IN(*) and IN()
    let star = after_cases(run(&format!(
        "GET FILE='{path}'.\n{body} /MATRIX=IN(*) {options}."
    )));
    same_tables(&star, &data);
    let empty = after_cases(run(&format!(
        "GET FILE='{path}'.\n{body} /MATRIX=IN() {options}."
    )));
    same_tables(&empty, &data);
    std::fs::remove_file(&path).ok();
}

#[test]
fn a_repeated_measures_analysis_from_the_matrix() {
    let path = matrix_path("rm");
    let body = "MANOVA y1 y2 y3 BY g(1,2) /WSFACTORS=t(3)";
    let options = "/PRINT=SIGNIF(UNIV AVERF HF GG) /DESIGN";
    let data = after_cases(run(&format!(
        "{TIMES}\n{body} /MATRIX=OUT('{path}') {options}."
    )));
    let from = after_cases(run(&format!(
        "{TIMES}\n{body} /MATRIX=IN('{path}') {options}."
    )));
    assert!(data.len() > 3);
    same_tables(&from, &data);
    std::fs::remove_file(&path).ok();
}

/// A matrix of correlations (CORRELATIONS writes N, MEAN, STDDEV and CORR) is read as one cell
/// without factors.
#[test]
fn a_correlations_matrix_is_one_cell() {
    let path = matrix_path("corr");
    let data = after_cases(run(&format!(
        "{DATA}\nMANOVA y1 WITH y2 x /PRINT=SIGNIF(UNIV) PARAMETERS(ESTIM) /DESIGN."
    )));
    let from = after_cases(run(&format!(
        "{DATA}\nCORRELATIONS y1 y2 x /MATRIX=OUT('{path}').\n\
         MANOVA y1 WITH y2 x /MATRIX=IN('{path}') /PRINT=SIGNIF(UNIV) PARAMETERS(ESTIM) /DESIGN."
    )));
    // the CORRELATIONS tables that came first are not part of the comparison
    let from: Vec<Table> = from
        .into_iter()
        .filter(|t| {
            [
                "Tests of Significance",
                "Regression Coefficients",
                "Parameter Estimates",
            ]
            .contains(&t.title.as_str())
        })
        .collect();
    same_tables(&from, &data);
    std::fs::remove_file(&path).ok();
}

#[test]
fn matrix_input_refuses_what_needs_the_cases() {
    let path = matrix_path("err");
    run(&format!(
        "{DATA}\nMANOVA y1 y2 BY a(1,3) b(1,2) /MATRIX=OUT('{path}') /DESIGN."
    ));
    for (tail, words) in [
        ("/PRINT=CELLINFO(MEANS) /DESIGN", "CELLINFO"),
        ("/PRINT=HOMOGENEITY /DESIGN", "HOMOGENEITY"),
        ("/RESIDUALS=CASEWISE /DESIGN", "RESIDUALS"),
    ] {
        let message = run_error(&format!(
            "{DATA}\nMANOVA y1 y2 BY a(1,3) b(1,2) /MATRIX=IN('{path}') {tail}."
        ));
        assert!(message.contains(words), "{tail}: {message}");
    }
    // a cell with no count
    let message = run_error(
        "DATA LIST FREE /ROWTYPE_ (A8) a (F2.0) VARNAME_ (A8) y1 (F8.2).\nBEGIN DATA\nN 1 x 0\nMEAN 1 x 5\nEND DATA.\nRECODE y1 (0=SYSMIS).\n\
         MANOVA y1 BY a(1,1) /MATRIX=IN(*) /DESIGN.",
    );
    assert!(message.contains("missing count"), "{message}");
    for (list, words) in [
        ("y1 y2 BY a(1,3) zz(1,2)", "zz"),
        ("y1 y9 BY a(1,3) b(1,2)", "y9"),
        ("y1 y2 BY a(1,3)", "does not name as a factor"),
    ] {
        let message = run_error(&format!(
            "{DATA}\nMANOVA {list} /MATRIX=IN('{path}') /DESIGN."
        ));
        assert!(message.contains(words), "{list}: {message}");
    }
    std::fs::remove_file(&path).ok();
}

fn charts_of(source: &str) -> (Vec<statscraft_engine::Chart>, Vec<Table>) {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables = engine
            .execute(&command.command)
            .unwrap_or_else(|e| panic!("line {}: {e}", command.first_line));
    }
    (engine.take_charts(), tables)
}

fn chart<'a>(charts: &'a [statscraft_engine::Chart], title: &str) -> &'a statscraft_engine::Chart {
    charts.iter().find(|c| c.title == title).unwrap_or_else(|| {
        let titles: Vec<&str> = charts.iter().map(|c| c.title.as_str()).collect();
        panic!("no chart {title}: {titles:?}")
    })
}

fn points(c: &statscraft_engine::Chart) -> Vec<(f64, f64)> {
    match c.plot.as_ref().expect("a plot") {
        statscraft_engine::plot::Plot::Points { groups, .. } => groups
            .iter()
            .flat_map(|g| g.points.iter().map(|p| (p.x, p.y)))
            .collect(),
        other => panic!("not points: {other:?}"),
    }
}

/// PLOT: a box of every cell for each variable (Tukey's hinges, as `fivenum` in R: cell (1, 1)
/// of y1 has the values 15.9 16.1 16.3 17.9 19.5), the cell means against the cell variances and
/// standard deviations (R: `aggregate` with mean and var), the normal plot (the normal quantile
/// of i / (n + 1) against the sorted scores) and ZCORR (Fisher's z of the within-cells
/// correlations from the residuals of lm(Y ~ a * b), absolute values in order).
#[test]
fn the_plots_of_the_cells_and_the_scores() {
    let head = format!("{DATA}\nMANOVA y1 y2 y3 BY a(1,3) b(1,2) WITH x ");
    let (charts, _) = charts_of(&format!(
        "{head}/PLOT=BOXPLOTS CELLPLOTS NORMAL ZCORR /DESIGN."
    ));
    let boxes = chart(&charts, "MANOVA: boxplots of y1 by cell");
    match boxes.plot.as_ref().unwrap() {
        statscraft_engine::plot::Plot::Boxes { boxes } => {
            assert_eq!(boxes.len(), 6);
            let first = &boxes[0];
            assert_eq!((first.label.as_str(), first.n), ("a=1 b=1", 5.0));
            let got = [
                first.lower_whisker,
                first.lower_hinge,
                first.median,
                first.upper_hinge,
                first.upper_whisker,
            ];
            for (g, w) in got.iter().zip([15.9, 16.1, 16.3, 17.9, 19.5]) {
                assert!((g - w).abs() < 1e-12, "{got:?}");
            }
        }
        other => panic!("{other:?}"),
    }
    for variable in ["y1", "y2", "y3", "x"] {
        chart(&charts, &format!("MANOVA: boxplots of {variable} by cell"));
    }
    let variance = points(chart(
        &charts,
        "MANOVA: cell means of y1 against cell variances",
    ));
    let want = [
        (17.14, 2.368),
        (17.8, 13.96),
        (20.36, 4.653),
        (20.78, 9.192),
        (21.7, 9.652),
        (24.38333333333, 6.95766666667),
    ];
    assert_eq!(variance.len(), 6);
    for (got, w) in variance.iter().zip(want) {
        assert!(
            (got.0 - w.0).abs() < 1e-8 && (got.1 - w.1).abs() < 1e-8,
            "{got:?} {w:?}"
        );
    }
    let sd = points(chart(
        &charts,
        "MANOVA: cell means of y1 against cell standard deviations",
    ));
    for (got, w) in sd.iter().zip(want) {
        assert!((got.1 - w.1.sqrt()).abs() < 1e-8);
    }
    chart(&charts, "MANOVA: histogram of the cell means of y1");
    let normal = points(chart(
        &charts,
        "MANOVA: normal Q-Q plot of the scores of y1",
    ));
    assert_eq!(normal.len(), 33);
    for (got, w) in normal.iter().zip([
        (13.9, -1.88950996033),
        (15.5, -1.56472647136),
        (15.9, -1.35170223993),
    ]) {
        assert!(
            (got.0 - w.0).abs() < 1e-12 && (got.1 - w.1).abs() < 1e-8,
            "{got:?} {w:?}"
        );
    }
    // the line is that of a normal with the mean and deviation of the scores
    let x: Vec<f64> = normal.iter().map(|p| p.0).collect();
    let mean = x.iter().sum::<f64>() / 33.0;
    let sd = (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / 32.0).sqrt();
    let line_chart = chart(&charts, "MANOVA: normal Q-Q plot of the scores of y1");
    match line_chart.plot.as_ref().unwrap() {
        statscraft_engine::plot::Plot::Points { lines, .. } => {
            assert!((lines[0].slope - 1.0 / sd).abs() < 1e-12);
            assert!((lines[0].intercept + mean / sd).abs() < 1e-12);
        }
        other => panic!("{other:?}"),
    }
    // the detrended plot is the standardized score less the expected deviate: around 0
    let detrended = points(chart(
        &charts,
        "MANOVA: detrended normal Q-Q plot of the scores of y1",
    ));
    assert!(detrended.iter().all(|p| p.1.abs() < 1.5), "{detrended:?}");
    assert!((detrended[0].1 - ((13.9 - mean) / sd + 1.88950996033)).abs() < 1e-8);
    let z = points(chart(
        &charts,
        "MANOVA: half-normal plot of the within-cells correlations (Fisher's z)",
    ));
    assert_eq!(z.len(), 3);
    for (got, w) in z
        .iter()
        .zip([0.403538014075, 0.425246611185, 0.522622427277])
    {
        assert!((got.1 - w).abs() < 1e-8, "{got:?} {w}");
    }
    // PLOT alone is BOXPLOTS
    let (alone, _) = charts_of(&format!("{head}/PLOT /DESIGN."));
    assert_eq!(alone.len(), 4);
    assert!(alone.iter().all(|c| c.title.contains("boxplots")));
    // ALL is every plot; with one dependent ZCORR does not apply and is left out
    let (all, _) = charts_of(&format!("{head}/PLOT=ALL /DESIGN."));
    assert_eq!(all.len(), charts.len());
    let (commands, _) = parse(&format!(
        "{DATA}\nMANOVA y1 BY a(1,3) b(1,2) WITH x /PLOT=ALL /DESIGN."
    ));
    let mut engine = Engine::default();
    for command in &commands {
        engine.execute(&command.command).expect("runs");
    }
    let warned = engine
        .warnings()
        .iter()
        .any(|w| w.contains("every plot but ZCORR"));
    let one = engine.take_charts();
    assert!(one.iter().any(|c| c.title.contains("boxplots")));
    assert!(!one.iter().any(|c| c.title.contains("half-normal")));
    assert!(warned, "the note names ZCORR and why");
}

/// PMEANS PLOT draws the adjusted predicted mean of each cell, the values of the table; RESIDUALS
/// PLOT the standardized residuals against the observed and predicted values (the casewise
/// table's) and the case numbers, with the normal plots.
#[test]
fn the_plots_of_a_design() {
    let (charts, tables) = charts_of(&format!(
        "{DATA}\nMANOVA y1 BY a(1,3) b(1,2) WITH x /PMEANS=PLOT /RESIDUALS=CASEWISE PLOT /DESIGN."
    ));
    let means = points(chart(&charts, "MANOVA: predicted means of the cells"));
    let table = tables
        .iter()
        .find(|t| t.title == "Observed and Predicted Means")
        .expect("the table");
    let adjusted: Vec<f64> = table
        .rows
        .iter()
        .map(
            |r| match &r[table.columns.iter().position(|c| c == "Adj. Mean").unwrap()] {
                Cell::Number(n) => *n,
                other => panic!("{other:?}"),
            },
        )
        .collect();
    assert_eq!(means.len(), adjusted.len());
    for (i, (got, want)) in means.iter().zip(&adjusted).enumerate() {
        assert_eq!(got.0, (i + 1) as f64);
        assert!((got.1 - want).abs() < 1e-9, "cell {i}");
    }
    let listing = tables
        .iter()
        .find(|t| t.title == "Observed and Predicted Values for Each Case")
        .expect("the casewise table");
    let column = |name: &str| -> Vec<f64> {
        let at = listing.columns.iter().position(|c| c == name).unwrap();
        listing
            .rows
            .iter()
            .map(|r| match &r[at] {
                Cell::Number(n) => *n,
                other => panic!("{other:?}"),
            })
            .collect()
    };
    let (observed, predicted, std) = (
        column("Observed"),
        column("Predicted"),
        column("Std. Resid."),
    );
    for (title, x) in [
        (
            "MANOVA: standardized residuals of y1 against observed values",
            &observed,
        ),
        (
            "MANOVA: standardized residuals of y1 against predicted values",
            &predicted,
        ),
    ] {
        let p = points(chart(&charts, title));
        assert_eq!(p.len(), 33);
        for (i, got) in p.iter().enumerate() {
            assert!(
                (got.0 - x[i]).abs() < 1e-9 && (got.1 - std[i]).abs() < 1e-9,
                "{title} {i}"
            );
        }
    }
    let by_case = points(chart(
        &charts,
        "MANOVA: standardized residuals of y1 against case numbers",
    ));
    assert_eq!(by_case[4].0, 5.0);
    chart(
        &charts,
        "MANOVA: normal Q-Q plot of the standardized residuals of y1",
    );
    chart(
        &charts,
        "MANOVA: detrended normal Q-Q plot of the standardized residuals of y1",
    );
    // RESIDUALS PLOT alone leaves out the casewise listing
    let (_, tables) = charts_of(&format!(
        "{DATA}\nMANOVA y1 BY a(1,3) /RESIDUALS=PLOT /DESIGN."
    ));
    assert!(
        tables
            .iter()
            .all(|t| t.title != "Observed and Predicted Values for Each Case")
    );
    // several designs: the titles say which
    let (charts, _) = charts_of(&format!(
        "{DATA}\nMANOVA y1 BY a(1,3) b(1,2) /PMEANS=PLOT /DESIGN a b /DESIGN."
    ));
    let titles: Vec<&str> = charts.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles.len(), 2, "{titles:?}");
    assert!(
        titles[0].ends_with("Design 1") && titles[1].ends_with("Design 2"),
        "{titles:?}"
    );
}

// A dependent variable that never changes has no total sum of squares, so R-Squared is a ratio
// of zero to zero: the caption leaves it as a dot rather than writing NaN.
#[test]
fn a_constant_dependent_variable_has_no_r_squared() {
    let tables = run("DATA LIST FREE /y.\nBEGIN DATA\n3 3 3 3 3\nEND DATA.\nMANOVA y.");
    let table = tables.iter().find(|t| t.title == "Tests of Significance");
    let caption = table.and_then(|t| t.caption.as_deref()).unwrap_or("");
    assert!(
        caption.ends_with("R-Squared = ., Adjusted R-Squared = ."),
        "{caption}"
    );
}

#[test]
fn no_degrees_of_freedom_within_cells_switch_to_residual_with_a_warning() {
    // PAT-16. Ten cases of weight 0.08 (W = 0.8) in two cells: no degrees of freedom within
    // cells, so the default error term is RESIDUAL; that term has none either (the design is
    // saturated), so its tests are empty. Both are said in warnings, and the captions of the
    // tests name the error term.
    let source = "DATA LIST FREE /y x g.
BEGIN DATA
3.4 1.2 1  4.0 2.1 1  5.2 2.8 1  6.1 4.3 1  6.6 5.0 2  8.0 5.7 2  9.1 7.2 2  9.9 7.8 2
11.2 9.1 2  12.0 9.8 2
END DATA.
COMPUTE w = 0.08.
WEIGHT BY w.
MANOVA y x BY g(1,2) /PRINT=SIGNIF(MULTIV UNIV).";
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables.extend(engine.execute(&command.command).expect("runs"));
    }
    let warnings = engine.warnings();
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("tested against the RESIDUAL error term")),
        "{warnings:?}"
    );
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("RESIDUAL error term has 0.00 degrees of freedom")),
        "{warnings:?}"
    );
    let univariate = tables
        .iter()
        .find(|t| t.title == "Univariate F-tests")
        .expect("univariate tests");
    assert!(
        univariate
            .caption
            .as_deref()
            .is_some_and(|c| c.contains("tested against RESIDUAL")),
        "{:?}",
        univariate.caption
    );
    // one case per cell without weights: the same switch, and RESIDUAL has 1 df here
    let (commands, _) = parse(
        "DATA LIST FREE /y a b.
BEGIN DATA
2.5 1 1  3.9 1 2  4.4 2 1  6.8 2 2
END DATA.
MANOVA y BY a(1,2) b(1,2) /DESIGN=a b.",
    );
    let mut engine = Engine::default();
    for command in &commands {
        engine.execute(&command.command).expect("runs");
    }
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("the 4 cells leave no degrees of freedom within cells")),
        "{:?}",
        engine.warnings()
    );
    assert!(
        !engine
            .warnings()
            .iter()
            .any(|w| w.contains("degrees of freedom, so the tests")),
        "{:?}",
        engine.warnings()
    );
}

// An unbalanced 2 by 3 design with deviation contrasts. Expected numbers from R
// (lab oracle manova-design): SOLUTION is n_c (K R^-1) for the cells' design rows K and
// R'R = X'X; BIAS is R with each term's diagonal block turned into the identity, and agrees
// with regressing the later design columns on the columns up to the term; OPTIMAL is
// V^-1 b of the term's estimates b with covariance factors V, scaled to length 1, whose
// contrast sum of squares is the term's unique sum of squares; REDUNDANCY is R's alias().
const UNBALANCED: &str = "DATA LIST FREE / a b y1 y2.
BEGIN DATA
1 1 4 7  1 1 6 5  1 1 5 9
1 2 8 6  1 2 7 8
1 3 3 4  1 3 5 2  1 3 4 6  1 3 2 3
2 1 9 4  2 1 7 6
2 2 6 9  2 2 8 7  2 2 5 8  2 2 7 5
2 3 4 2  2 3 6 3  2 3 5 5
END DATA.";

fn near_rows(got: &[Vec<Option<f64>>], expected: &[Vec<Option<f64>>], what: &str) {
    assert_eq!(got.len(), expected.len(), "{what}: {got:?}");
    for (g, e) in got.iter().zip(expected) {
        assert_eq!(g.len(), e.len(), "{what}: {g:?}");
        for (x, y) in g.iter().zip(e) {
            match (x, y) {
                (Some(x), Some(y)) => assert!((x - y).abs() < 1e-9, "{what}: {x} vs {y}"),
                _ => assert_eq!(x, y, "{what}: {g:?}"),
            }
        }
    }
}

#[test]
fn design_solution_bias_and_optimal_contrasts() {
    let tables = run(&format!(
        "{UNBALANCED}\nMANOVA y1 y2 BY a(1,2) b(1,3)\n\
         /PRINT=DESIGN(SOLUTION BIAS) PARAMETERS(OPTIMAL) /DESIGN."
    ));
    let find = |title: &str| {
        tables
            .iter()
            .find(|t| t.title == title)
            .unwrap_or_else(|| panic!("no {title}"))
    };
    let s = 0.5f64.sqrt();
    let (t, f) = (2.0f64.sqrt() / 3.0, 2.0 * 2.0f64.sqrt() / 3.0);
    let solution: Vec<Vec<Option<f64>>> = [
        [
            s,
            s,
            0.9712858624,
            -0.4422863626,
            0.7965999327,
            -0.4758309514,
        ],
        [t, t, 0.0647523908, 0.7978499089, 0.0955919919, 0.9516619029],
        [
            f,
            f,
            -1.0360382532,
            -0.3555635464,
            -0.8921919246,
            -0.4758309514,
        ],
        [
            t,
            -t,
            0.6475239082,
            -0.5246730379,
            -0.7965999327,
            0.4758309514,
        ],
        [
            f,
            -f,
            0.1295047816,
            1.1360688920,
            -0.0955919919,
            -0.9516619029,
        ],
        [
            s,
            -s,
            -0.7770286899,
            -0.6113958541,
            0.8921919246,
            0.4758309514,
        ],
    ]
    .iter()
    .map(|r| r.iter().map(|v| Some(*v)).collect())
    .collect();
    // the columns after the cell number and the two factor levels
    let got: Vec<Vec<Option<f64>>> = grid(find("Cell Mean Coefficients"))
        .iter()
        .map(|r| r[2..].to_vec())
        .collect();
    near_rows(&got, &solution, "solution");
    let (n, o) = (None, Some(0.0));
    let bias = vec![
        vec![
            Some(1.0),
            o,
            Some(-1.0 / 9.0),
            Some(-1.0 / 18.0),
            o,
            Some(-1.0 / 6.0),
        ],
        vec![
            n,
            Some(1.0),
            o,
            Some(-1.0 / 6.0),
            Some(-1.0 / 9.0),
            Some(-1.0 / 18.0),
        ],
        vec![n, n, Some(1.0), o, Some(0.2047832586), Some(0.1763826607)],
        vec![n, n, o, Some(1.0), Some(-0.0597907324), Some(-0.2047832586)],
        vec![n, n, n, n, Some(1.0), o],
        vec![n, n, n, n, o, Some(1.0)],
    ];
    // the columns after the term and the parameter
    let got: Vec<Vec<Option<f64>>> = grid(find("Bias Coefficients"))
        .iter()
        .map(|r| r[1..].to_vec())
        .collect();
    near_rows(&got, &bias, "bias");
    let optimal = [
        1.0,
        -1.0,
        0.6336389271,
        0.7736289227,
        -0.4217307497,
        0.9067211119,
        1.0,
        1.0,
        0.5790552008,
        0.8152883382,
        0.9301737564,
        -0.3671195757,
    ];
    let got: Vec<Option<f64>> = grid(find("Optimal Contrast Coefficients"))
        .iter()
        .map(|r| *r.last().unwrap())
        .collect();
    let expected: Vec<Option<f64>> = optimal.iter().map(|v| Some(*v)).collect();
    near_rows(std::slice::from_ref(&got), &[expected], "optimal");
    // entered last, A BY B is adjusted for everything in either method, so SEQUENTIAL agrees
    let sequential = run(&format!(
        "{UNBALANCED}\nMANOVA y1 y2 BY a(1,2) b(1,3) /METHOD=SEQUENTIAL /PRINT=PARAMETERS(OPTIMAL) /DESIGN."
    ));
    let table = sequential
        .iter()
        .find(|t| t.title == "Optimal Contrast Coefficients")
        .unwrap();
    let last: Vec<Option<f64>> = grid(table).iter().map(|r| *r.last().unwrap()).collect();
    for i in [4, 5, 10, 11] {
        near_rows(&[vec![last[i]]], &[vec![got[i]]], "sequential A BY B");
    }
}

/// REDUNDANCY with an empty cell: the last interaction column is the sum of the earlier ones
/// times -1, 1, 1, 1, -1 (R's alias()); without one, or with CHOLESKY, a note says why there
/// is no table.
#[test]
fn redundancy_of_a_design_with_an_empty_cell() {
    let empty = UNBALANCED.replace("2 3 4 2  2 3 6 3  2 3 5 5\n", "");
    let tables = run(&format!(
        "{empty}\nMANOVA y1 BY a(1,2) b(1,3) /PRINT=DESIGN(REDUNDANCY) /DESIGN."
    ));
    let table = tables
        .iter()
        .find(|t| t.title == "Redundant Parameters")
        .unwrap();
    let expected = [-1.0, 1.0, 1.0, 1.0, -1.0].map(Some).to_vec();
    near_rows(
        &grid(table),
        &[[expected, vec![None]].concat()],
        "redundancy",
    );
    let notes = |source: &str| {
        let (commands, errors) = parse(source);
        assert!(errors.is_empty(), "{errors:?}");
        let mut engine = Engine::default();
        let mut titles = Vec::new();
        for command in &commands {
            let out = engine.execute(&command.command).expect("runs");
            titles.extend(out.into_iter().map(|t| t.title));
        }
        assert!(
            !titles.iter().any(|t| t == "Redundant Parameters"),
            "{titles:?}"
        );
        engine.warnings().to_vec()
    };
    let full = notes(&format!(
        "{UNBALANCED}\nMANOVA y1 BY a(1,2) b(1,3) /PRINT=DESIGN(ALL) PARAMETERS(ALL) /DESIGN."
    ));
    assert!(
        full.iter().any(|w| w.contains("no redundant parameters")),
        "{full:?}"
    );
    let cholesky = notes(&format!(
        "{empty}\nMANOVA y1 BY a(1,2) b(1,3) /METHOD=CHOLESKY /PRINT=DESIGN(REDUNDANCY) /DESIGN."
    ));
    assert!(
        cholesky.iter().any(|w| w.contains("METHOD=QR only")),
        "{cholesky:?}"
    );
}

/// Two cases per cell leave WITHIN CELLS 2 degrees of freedom, and the two covariates, which
/// vary within the cells independently, take both: the tests are empty and a warning says why.
#[test]
fn covariates_that_take_every_error_df_are_named() {
    let (commands, errors) = parse(
        "DATA LIST FREE /y x1 x2 a.
BEGIN DATA
1 1 1 1  2 2 5 1  3 1 3 2  5 4 4 2
END DATA.
MANOVA y BY a(1,2) WITH x1 x2.",
    );
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in &commands {
        engine.execute(&command.command).expect("runs");
    }
    let warnings = engine.warnings();
    assert!(
        warnings.iter().any(|w| w.contains(
            "the covariates take all 2.00 degrees of freedom of the WITHIN CELLS error term"
        )),
        "{warnings:?}"
    );
}
