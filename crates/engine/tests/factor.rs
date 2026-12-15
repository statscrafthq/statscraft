//! FACTOR and QUICK CLUSTER on synthetic data. The expected numbers come from an independent
//! computation in a general numerical library from the raw values: the correlation matrix,
//! KMO, Bartlett's test and the anti-image matrices by their definitions; principal components
//! from the eigen decomposition; PAF and alpha factoring by their fixed-point iterations; ML,
//! GLS and ULS by minimizing the discrepancy function over loadings and unique variances with a
//! general optimizer; orthogonal rotations by maximizing the orthomax criterion over all
//! rotations; oblimin by gradient projection (Bernaards and Jennrich); promax from the
//! varimax solution; k-means by Lloyd's algorithm. PSPP comparisons are in reference_factor.rs.

use crate::common::find_or_list as find;
use crate::common::run as run_on;
use crate::common::{label, number};
use statscraft_data::Values;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

/// id, group, weight and six items with two factors; case 4 misses x6, case 18 misses x1.
const DATA: &str = "DATA LIST FREE /id g w x1 x2 x3 x4 x5 x6.
BEGIN DATA.
1 1 2 5 5 6 2 2 3
2 1 1 5 4 5 4 4 3
3 1 3 1 2 1 5 4 4
4 1 2 5 5 5 4 3 .
5 1 1 4 4 4 5 5 6
6 1 2 6 4 6 5 5 3
7 1 1 5 5 4 5 4 6
8 1 1 4 5 5 6 6 6
9 1 1 4 3 5 6 6 7
10 1 2 4 4 3 3 3 4
11 1 3 5 5 5 3 2 3
12 1 3 6 7 5 6 6 7
13 1 3 6 6 5 7 6 6
14 1 3 3 2 4 3 4 2
15 1 3 5 3 4 5 4 4
16 1 2 3 1 3 3 2 4
17 1 1 3 3 3 5 5 5
18 1 2 . 4 2 7 6 6
19 1 1 3 5 4 4 4 5
20 1 1 5 5 4 2 5 2
21 2 2 5 4 4 6 5 4
22 2 1 6 6 7 5 6 5
23 2 2 5 6 6 4 6 4
24 2 2 3 4 4 1 3 4
25 2 1 5 7 4 7 6 7
26 2 3 2 2 1 3 2 4
27 2 2 4 4 5 1 4 2
28 2 1 3 5 5 4 4 4
29 2 3 4 5 4 2 4 4
30 2 2 3 4 4 4 5 5
31 2 2 3 3 3 4 5 4
32 2 2 4 3 3 2 4 2
33 2 1 6 6 5 2 3 4
34 2 1 4 6 5 5 4 5
35 2 2 2 2 2 3 2 3
36 2 2 5 5 5 5 3 2
37 2 1 5 4 5 4 3 3
38 2 1 4 5 4 4 3 4
39 2 3 3 4 3 5 4 5
40 2 2 5 4 4 5 5 4
END DATA.
";

fn run(syntax: &str) -> Vec<Table> {
    run_on(&mut Engine::default(), &format!("{DATA}{syntax}"))
}

/// The numbers of the row whose last row header is `row` (the first such row).
fn row(table: &Table, row: &str) -> Vec<f64> {
    let h = table.row_headers;
    let r = table
        .rows
        .iter()
        .find(|r| h > 0 && label(&r[h - 1]) == row)
        .unwrap_or_else(|| panic!("{}: no row {row}", table.title));
    r[h..].iter().map(number).collect()
}

/// The rows of a matrix table by variable, in the order of `names`.
fn rows(table: &Table, names: &[&str]) -> Vec<Vec<f64>> {
    names.iter().map(|n| row(table, n)).collect()
}

const X: [&str; 6] = ["x1", "x2", "x3", "x4", "x5", "x6"];

fn assert_close(actual: &[Vec<f64>], expected: &[[f64; 2]], tolerance: f64, what: &str) {
    for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
        for j in 0..2 {
            assert!(
                (a[j] - e[j]).abs() <= tolerance,
                "{what} [{i}][{j}]: ours {}, expected {}",
                a[j],
                e[j]
            );
        }
    }
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance * b.abs().max(1.0)
}

#[test]
fn principal_components_with_varimax_kmo_and_scores() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        &format!("{DATA}FACTOR VARIABLES=x1 TO x6 /PRINT=ALL /CRITERIA=FACTORS(2) /SAVE=REG(ALL)."),
    );
    let d = find(&tables, "Descriptive Statistics");
    assert!(close(row(d, "x1")[1], 1.2417580343, 1e-9));
    assert_eq!(row(d, "x1")[2], 38.0);
    let kmo = find(&tables, "KMO and Bartlett's Test");
    assert!(close(number(&kmo.rows[0][2]), 0.6966339492534586, 1e-12));
    assert!(close(number(&kmo.rows[1][2]), 111.5280988530234, 1e-10));
    assert_eq!(number(&kmo.rows[2][2]), 15.0);
    assert!(number(&kmo.rows[3][2]) < 1e-15);
    let corr = find(&tables, "Correlation Matrix");
    assert!(close(row(corr, "x1")[1], 0.6774173203, 1e-9));
    assert!(corr.caption.as_deref().unwrap().contains("0.038"));
    let aic = find(&tables, "Anti-image Matrices");
    let anti = rows(aic, &X);
    assert!(close(anti[0][1], -0.1383107626, 1e-9));
    // the second block holds the correlations with the MSA on the diagonal
    let msa = [
        0.6776048968,
        0.7346923484,
        0.7176942425,
        0.6383486097,
        0.8180136225,
        0.607201259,
    ];
    for (i, msa) in msa.iter().enumerate() {
        assert!(close(number(&aic.rows[6 + i][2 + i]), *msa, 1e-9));
    }
    assert!(close(number(&aic.rows[6][3]), -0.3920658630, 1e-9));
    let tve = find(&tables, "Total Variance Explained");
    let eigen = [
        3.0918421344,
        1.6357096428,
        0.4928591878,
        0.3671023541,
        0.2338181013,
        0.1786685796,
    ];
    for (k, e) in eigen.iter().enumerate() {
        assert!(close(number(&tve.rows[k][1]), *e, 1e-9));
    }
    assert!(close(
        number(&tve.rows[1][9]),
        100.0 * (eigen[0] + eigen[1]) / 6.0,
        1e-9
    ));
    assert!(close(number(&tve.rows[0][7]), 2.449914983, 1e-8));
    let pc = rows(find(&tables, "Component Matrix"), &X);
    let expected_pc = [
        [0.7488474771, -0.5278188462],
        [0.8040056375, -0.3133812829],
        [0.7106625552, -0.58793942],
        [0.6637959451, 0.600459172],
        [0.7548692807, 0.3588279287],
        [0.607577625, 0.6510972422],
    ];
    assert_close(&pc, &expected_pc, 1e-9, "component matrix");
    let rotated = rows(find(&tables, "Rotated Component Matrix"), &X);
    let expected_varimax = [
        [0.9104147428, 0.1025196291],
        [0.8092820853, 0.2994919033],
        [0.9217790062, 0.0322101335],
        [0.0976836272, 0.8897382665],
        [0.3262189672, 0.7695234231],
        [0.0220237077, 0.8902770049],
    ];
    assert_close(&rotated, &expected_varimax, 1e-6, "varimax");
    let t = find(&tables, "Component Transformation Matrix");
    assert!(close(number(&t.rows[0][1]), 0.7477673989, 1e-6));
    assert!(close(number(&t.rows[1][1]), -0.6639607798, 1e-6));
    let coefficients = rows(find(&tables, "Component Score Coefficient Matrix"), &X);
    assert!(close(coefficients[0][0], 0.3953602006, 1e-6));
    assert!(close(coefficients[5][1], 0.4281250675, 1e-6));
    let data = engine.dataset().unwrap();
    let scores = |name: &str| match data.variable(name).unwrap().values() {
        Values::Numeric(v) => (0..data.case_count()).map(|k| v.get(k)).collect::<Vec<_>>(),
        Values::String(_) => panic!(),
    };
    let (f1, f2) = (scores("FAC1_1"), scores("FAC2_1"));
    assert!(close(f1[0].unwrap(), 1.1690861752, 1e-6));
    assert!(close(f2[2].unwrap(), 0.6012730613, 1e-6));
    // a case missing a variable gets no score
    assert_eq!(f1[3], None);
    let label = data.variable("FAC2_1").unwrap().label().map(str::to_string);
    assert_eq!(label.as_deref(), Some("REGR factor score 2 for analysis 1"));
}

#[test]
fn unrotated_scores_and_orthogonal_rotations() {
    let tables = run(
        "FACTOR VARIABLES=x1 TO x6 /PRINT=EXTRACTION FSCORE /CRITERIA=FACTORS(2) /EXTRACTION=PC.",
    );
    // EXTRACTION without ROTATION: no rotation
    assert!(tables.iter().all(|t| !t.title.starts_with("Rotated")));
    let w = rows(find(&tables, "Component Score Coefficient Matrix"), &X);
    assert!(close(w[0][0], 0.2422010712, 1e-9) && close(w[0][1], -0.3226849267, 1e-9));
    let quartimax = run("FACTOR VARIABLES=x1 TO x6 /CRITERIA=FACTORS(2) /ROTATION=QUARTIMAX.");
    let q = rows(find(&quartimax, "Rotated Component Matrix"), &X);
    assert_close(
        &q,
        &[
            [0.9106700865, 0.1002261035],
            [0.8100338939, 0.297452491],
            [0.9218572146, 0.029888206],
            [0.0999244367, 0.8894893933],
            [0.3281562483, 0.7686992845],
            [0.0242661142, 0.8902187062],
        ],
        1e-5,
        "quartimax",
    );
    // three components: the default criterion settles the loadings at the optimum
    let three = run("FACTOR VARIABLES=x1 TO x6 /CRITERIA=MINEIGEN(0.4) /ROTATION=VARIMAX.");
    let v = rows(find(&three, "Rotated Component Matrix"), &X);
    let optimum = [
        [0.9030339194, 0.1799655924, -0.0153207194],
        [0.8031200678, 0.0695349489, 0.5056805755],
        [0.9170497178, 0.1332721626, -0.0713784929],
        [0.055638989, 0.8304299742, 0.3618390659],
        [0.2844389033, 0.8723843714, 0.0962076156],
        [-0.0097777657, 0.5445528149, 0.7946355253],
    ];
    for (a, e) in v.iter().zip(optimum) {
        for j in 0..3 {
            assert!((a[j] - e[j]).abs() < 2e-4, "{a:?} {e:?}");
        }
    }
    // with two factors equamax is varimax
    let equamax = run("FACTOR VARIABLES=x1 TO x6 /CRITERIA=FACTORS(2) /ROTATION=EQUAMAX.");
    let e = rows(find(&equamax, "Rotated Component Matrix"), &X);
    assert!(close(e[0][0], 0.9104147428, 1e-5) && close(e[5][1], 0.8902770049, 1e-5));
}

const PAF: [[f64; 2]; 6] = [
    [0.740941221, -0.4696259486],
    [0.7476121175, -0.2346238604],
    [0.7102311145, -0.5392371775],
    [0.6253860609, 0.5683629805],
    [0.6773643947, 0.3142533824],
    [0.5621281925, 0.601367363],
];

#[test]
fn principal_axis_factoring_and_score_methods() {
    let tables = run(
        "FACTOR VARIABLES=x1 TO x6 /PRINT=INITIAL EXTRACTION ROTATION FSCORE /CRITERIA=FACTORS(2) \
         /EXTRACTION=PAF /ROTATION=VARIMAX /SAVE=BART(2 bart).",
    );
    let communalities = rows(find(&tables, "Communalities"), &X);
    assert!(close(communalities[0][0], 0.6774092361, 1e-9));
    assert!(close(communalities[0][1], 0.7695424246, 1e-9));
    let f = find(&tables, "Factor Matrix");
    assert_close(&rows(f, &X), &PAF, 1e-9, "PAF");
    assert!(
        f.caption
            .as_deref()
            .unwrap()
            .contains("10 iterations required")
    );
    let v = rows(find(&tables, "Rotated Factor Matrix"), &X);
    assert!(close(v[0][0], 0.8690657802, 1e-5) && close(v[4][1], 0.6771983201, 1e-5));
    let w = rows(find(&tables, "Factor Score Coefficient Matrix"), &X);
    let bartlett = [
        [0.4477707721, -0.0739628923],
        [0.1983774749, 0.0614771911],
        [0.5330707001, -0.1541986975],
        [-0.0838552448, 0.5271005968],
        [0.0197339911, 0.2523364168],
        [-0.0991543034, 0.468149466],
    ];
    assert_close(&w, &bartlett, 1e-5, "Bartlett");
    let ar = run(
        "FACTOR VARIABLES=x1 TO x6 /PRINT=FSCORE /CRITERIA=FACTORS(2) /EXTRACTION=PAF \
         /ROTATION=VARIMAX /SAVE=AR(ALL).",
    );
    let w = rows(find(&ar, "Factor Score Coefficient Matrix"), &X);
    assert!(close(w[0][0], 0.4212082067, 1e-5) && close(w[5][1], 0.4283505634, 1e-5));
    let reg = run(
        "FACTOR VARIABLES=x1 TO x6 /PRINT=FSCORE /CRITERIA=FACTORS(2) /EXTRACTION=PAF /ROTATION=VARIMAX.",
    );
    let w = rows(find(&reg, "Factor Score Coefficient Matrix"), &X);
    assert!(close(w[0][0], 0.4169338212, 1e-5) && close(w[5][1], 0.3831846349, 1e-5));
}

#[test]
fn least_squares_and_maximum_likelihood() {
    type Case = (&'static str, [[f64; 2]; 6], Option<f64>);
    let cases: [Case; 3] = [
        (
            "ML",
            [
                [0.8184503818, -0.3073190063],
                [0.7844040047, -0.0762728748],
                [0.8009351532, -0.3865384085],
                [0.4994960913, 0.6686284498],
                [0.6053106978, 0.4403650844],
                [0.423053803, 0.7187497683],
            ],
            Some(6.736624447388661),
        ),
        (
            "GLS",
            [
                [0.7987729292, -0.4119217394],
                [0.7901387801, -0.1665131126],
                [0.7402305853, -0.457183844],
                [0.57846539, 0.6265724703],
                [0.6384935879, 0.3693213807],
                [0.5094147324, 0.6951034927],
            ],
            Some(5.589614703598192),
        ),
        (
            "ULS",
            [
                [0.7403622395, -0.4685913221],
                [0.7474513766, -0.2344245404],
                [0.7111396872, -0.54041629],
                [0.6256484531, 0.5690465652],
                [0.6773119751, 0.3142684823],
                [0.5618310929, 0.6008546557],
            ],
            None,
        ),
    ];
    for (method, expected, chi) in cases {
        let tables = run(&format!(
            "FACTOR VARIABLES=x1 TO x6 /CRITERIA=FACTORS(2) /EXTRACTION={method}."
        ));
        assert_close(
            &rows(find(&tables, "Factor Matrix"), &X),
            &expected,
            2e-4,
            method,
        );
        let fit = tables.iter().find(|t| t.title == "Goodness-of-fit Test");
        match chi {
            Some(chi) => {
                let fit = fit.expect("ML and GLS test the fit");
                assert!(close(number(&fit.rows[0][0]), chi, 1e-3), "{method}");
                assert_eq!(number(&fit.rows[0][1]), 4.0);
            }
            None => assert!(fit.is_none()),
        }
    }
}

#[test]
fn alpha_and_image_factoring() {
    let alpha = run("FACTOR VARIABLES=x1 TO x6 /CRITERIA=FACTORS(2) /EXTRACTION=ALPHA.");
    assert_close(
        &rows(find(&alpha, "Factor Matrix"), &X),
        &[
            [0.7040786973, 0.5257292843],
            [0.7268365574, 0.2872731074],
            [0.6721306142, 0.5901733927],
            [0.6667055354, -0.530209587],
            [0.6955484894, -0.2648314049],
            [0.6062353881, -0.5483611943],
        ],
        1e-9,
        "alpha",
    );
    let image = run("FACTOR VARIABLES=x1 TO x6 /CRITERIA=FACTORS(2) /EXTRACTION=IMAGE.");
    assert_close(
        &rows(find(&image, "Factor Matrix"), &X),
        &[
            [0.7252497037, -0.3175043807],
            [0.734700882, -0.1323563924],
            [0.6918844111, -0.3671113886],
            [0.504515092, 0.528913937],
            [0.5930565822, 0.3422971411],
            [0.4468735385, 0.5684896703],
        ],
        1e-9,
        "image",
    );
}

#[test]
fn oblique_rotations() {
    // a tight criterion reaches the optimum of the independent computation
    let tables = run(
        "FACTOR VARIABLES=x1 TO x6 /CRITERIA=FACTORS(2) ITERATE(500) RCONVERGE(1E-12) /ROTATION=OBLIMIN.",
    );
    assert_close(
        &rows(find(&tables, "Pattern Matrix"), &X),
        &[
            [0.923424604, -0.0275045587],
            [0.7905004124, 0.1902877202],
            [0.9453777578, -0.1016278991],
            [-0.0289029157, 0.9026789091],
            [0.2241548089, 0.745358521],
            [-0.1069633468, 0.9143005112],
        ],
        1e-6,
        "oblimin pattern",
    );
    let structure = rows(find(&tables, "Structure Matrix"), &X);
    assert!(close(structure[1][1], 0.409777909, 1e-6));
    let phi = find(&tables, "Component Correlation Matrix");
    assert!(close(number(&phi.rows[0][2]), 0.2776598031, 1e-6));
    let tve = find(&tables, "Total Variance Explained");
    assert!(close(number(&tve.rows[0][7]), 2.6476670507, 1e-6));
    // the default criterion stops within display precision
    let tables = run("FACTOR VARIABLES=x1 TO x6 /CRITERIA=FACTORS(2) /ROTATION=OBLIMIN.");
    let pattern = rows(find(&tables, "Pattern Matrix"), &X);
    assert!(close(pattern[1][1], 0.1902877202, 2e-3));
    assert_eq!(tve.columns.len(), 8);

    let tables = run(
        "FACTOR VARIABLES=x1 TO x6 /CRITERIA=FACTORS(2) /EXTRACTION=PAF /ROTATION=OBLIMIN(-.5).",
    );
    let pattern = rows(find(&tables, "Pattern Matrix"), &X);
    assert!(close(pattern[0][0], 0.8762858818, 2e-3) && close(pattern[5][0], -0.0683356481, 2e-3));
    let phi = find(&tables, "Factor Correlation Matrix");
    assert!(close(number(&phi.rows[0][2]), 0.259997973, 2e-3));

    let tables = run("FACTOR VARIABLES=x1 TO x6 /CRITERIA=FACTORS(2) /ROTATION=PROMAX(4).");
    assert_close(
        &rows(find(&tables, "Pattern Matrix"), &X),
        &[
            [0.9279493946, -0.0412856207],
            [0.7909321748, 0.179517687],
            [0.9511926288, -0.1160895453],
            [-0.043559532, 0.9074427221],
            [0.2131489733, 0.7456261553],
            [-0.1221520903, 0.9202739493],
        ],
        1e-5,
        "promax pattern",
    );
    let phi = find(&tables, "Component Correlation Matrix");
    assert!(close(number(&phi.rows[0][2]), 0.305778021, 1e-5));
    // CRITERIA KAPPA gives the default power of PROMAX
    let again = run("FACTOR VARIABLES=x1 TO x6 /CRITERIA=FACTORS(2) KAPPA(4) /ROTATION=PROMAX.");
    assert_eq!(
        find(&again, "Pattern Matrix").rows,
        find(&tables, "Pattern Matrix").rows
    );
}

#[test]
fn missing_values_weights_and_select() {
    let eigen = |tables: &[Table]| -> Vec<f64> {
        find(tables, "Total Variance Explained")
            .rows
            .iter()
            .map(|r| number(&r[1]))
            .collect()
    };
    let pairwise =
        run("FACTOR VARIABLES=x1 TO x6 /MISSING=PAIRWISE /PRINT=UNIVARIATE INITIAL CORRELATION.");
    let expected = [
        2.9930535241,
        1.7684373954,
        0.4850222538,
        0.3572600548,
        0.2358724108,
        0.160354361,
    ];
    for (a, e) in eigen(&pairwise).iter().zip(expected) {
        assert!(close(*a, e, 1e-9));
    }
    let d = find(&pairwise, "Descriptive Statistics");
    assert_eq!(d.columns.last().unwrap(), "Missing N");
    let x1 = row(d, "x1");
    assert!(close(x1[0], 4.1794871795, 1e-9) && close(x1[1], 1.2327076503, 1e-9));
    assert_eq!(x1[2..], [39.0, 1.0]);
    let meansub = run("FACTOR VARIABLES=x1 TO x6 /MISSING=MEANSUB.");
    let expected = [
        2.9740884951,
        1.7621947395,
        0.4843229202,
        0.3585262979,
        0.2468371638,
        0.1740303835,
    ];
    for (a, e) in eigen(&meansub).iter().zip(expected) {
        assert!(close(*a, e, 1e-9));
    }
    // the weights are whole numbers: the same as the cases repeated
    let weighted = run("WEIGHT BY w.\nFACTOR VARIABLES=x1 TO x6 /PRINT=INITIAL KMO.");
    let expected = [
        3.2729815578,
        1.5539137997,
        0.4922693898,
        0.3666183839,
        0.174083749,
        0.1401331198,
    ];
    for (a, e) in eigen(&weighted).iter().zip(expected) {
        assert!(close(*a, e, 1e-9));
    }
    // SELECT: the matrix from group 1, scores for every case
    let mut engine = Engine::default();
    let selected = run_on(
        &mut engine,
        &format!("{DATA}FACTOR VARIABLES=x1 TO x6 /SELECT=g(1) /PRINT=UNIVARIATE /SAVE=REG(1)."),
    );
    assert_eq!(
        row(find(&selected, "Descriptive Statistics"), "x2")[2],
        18.0
    );
    let data = engine.dataset().unwrap();
    let Values::Numeric(scores) = data.variable("FAC1_1").unwrap().values() else {
        panic!()
    };
    assert!(scores.get(25).is_some() && scores.get(3).is_none());
}

/// The message of the first command that fails.
fn error_of(syntax: &str) -> String {
    let (commands, errors) = parse(&format!("{DATA}{syntax}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in &commands {
        if let Err(error) = engine.execute(&command.command) {
            return error.to_string();
        }
    }
    panic!("no error from {syntax}");
}

#[test]
fn select_skips_missing_values_and_refuses_a_value_of_the_wrong_type() {
    // g = 2 is user-missing: no case has a valid 2, so nothing is left for the matrix
    let message = error_of("MISSING VALUES g (2).\nFACTOR VARIABLES=x1 TO x6 /SELECT=g(2).");
    assert!(message.contains("too few cases"), "{message}");
    // with INCLUDE it counts: the 20 cases of group 2, none of them missing an item
    let tables = run(
        "MISSING VALUES g (2).\nFACTOR VARIABLES=x1 TO x6 /MISSING=INCLUDE /SELECT=g(2) /PRINT=UNIVARIATE.",
    );
    assert_eq!(row(find(&tables, "Descriptive Statistics"), "x2")[2], 20.0);
    // quoted text for a numeric variable selected nothing, silently
    let message = error_of("FACTOR VARIABLES=x1 TO x6 /SELECT=g('1').");
    assert!(
        message.contains("SELECT") && message.contains("numeric"),
        "{message}"
    );
    // the manual: SELECT is not valid with matrix input
    let message = error_of("FACTOR MATRIX=IN(COR=*) /SELECT=g(1).");
    assert!(message.contains("MATRIX=IN"), "{message}");
}

#[test]
fn a_later_mineigen_replaces_an_earlier_factors() {
    // the eigenvalues of R are 3.27, 1.55, 0.49, ...: two are above 1
    let factors = |syntax: &str| {
        let tables = run(&format!(
            "FACTOR VARIABLES=x1 TO x6 {syntax} /PRINT=EXTRACTION."
        ));
        find(&tables, "Component Matrix").columns.len() - 1
    };
    assert_eq!(factors("/CRITERIA=FACTORS(1) /CRITERIA=MINEIGEN(1)"), 2);
    assert_eq!(factors("/CRITERIA=MINEIGEN(1) /CRITERIA=FACTORS(3)"), 3);
    // within one CRITERIA, FACTORS overrides MINEIGEN in either order
    assert_eq!(factors("/CRITERIA=FACTORS(1) MINEIGEN(1)"), 1);
    assert_eq!(factors("/CRITERIA=MINEIGEN(1) FACTORS(1)"), 1);
    // another criterion leaves FACTORS alone
    assert_eq!(factors("/CRITERIA=FACTORS(3) /CRITERIA=ITERATE(50)"), 3);
}

#[test]
fn analysis_order_sort_blank_and_matrix_input() {
    // ANALYSIS: TO runs in the order of VARIABLES; LISTWISE still uses every VARIABLES variable
    let tables = run(
        "FACTOR VARIABLES=x6 x1 x2 x3 /ANALYSIS=x1 TO x3 /PRINT=UNIVARIATE EXTRACTION /FORMAT=SORT BLANK(.5).",
    );
    let d = find(&tables, "Descriptive Statistics");
    assert_eq!(d.rows.len(), 3);
    assert_eq!(row(d, "x1")[2], 38.0);
    let m = find(&tables, "Component Matrix");
    assert_eq!(m.columns.len(), 2);
    // a correlation matrix as input gives the same solution as the cases
    let cases = run(
        "FACTOR VARIABLES=x1 TO x6 /PRINT=EXTRACTION KMO /CRITERIA=FACTORS(2) /FORMAT=SORT BLANK(.4).",
    );
    let sorted = find(&cases, "Component Matrix");
    let order: Vec<String> = sorted.rows.iter().map(|r| label(&r[0])).collect();
    assert_eq!(order, ["x2", "x5", "x1", "x3", "x4", "x6"]);
    assert_eq!(sorted.rows[0][2], Cell::Empty);
    let kmo = number(&find(&cases, "KMO and Bartlett's Test").rows[1][2]);
    let mut matrix = String::from(
        "DATA LIST LIST /ROWTYPE_ (A8) VARNAME_ (A8) x1 x2 x3 x4 x5 x6.\nBEGIN DATA.\n",
    );
    matrix.push_str("N '' 38 38 38 38 38 38\n");
    let r = [
        [
            1.0,
            0.6774173203,
            0.7691873619,
            0.2462841254,
            0.339767113,
            0.0908995692,
        ],
        [
            0.6774173203,
            1.0,
            0.6582459591,
            0.2715487258,
            0.4042380774,
            0.3643649857,
        ],
        [
            0.7691873619,
            0.6582459591,
            1.0,
            0.1297684239,
            0.346066262,
            0.0559300632,
        ],
        [
            0.2462841254,
            0.2715487258,
            0.1297684239,
            1.0,
            0.6320189465,
            0.6854879275,
        ],
        [
            0.339767113,
            0.4042380774,
            0.346066262,
            0.6320189465,
            1.0,
            0.549980722,
        ],
        [
            0.0908995692,
            0.3643649857,
            0.0559300632,
            0.6854879275,
            0.549980722,
            1.0,
        ],
    ];
    for (i, row) in r.iter().enumerate() {
        let values: Vec<String> = row.iter().map(|v| v.to_string()).collect();
        matrix.push_str(&format!("CORR x{} {}\n", i + 1, values.join(" ")));
    }
    matrix.push_str(
        "END DATA.\nFACTOR MATRIX=IN(COR=*) /PRINT=EXTRACTION KMO /CRITERIA=FACTORS(2) /FORMAT=SORT BLANK(.4).\n",
    );
    let from_matrix = run_on(&mut Engine::default(), &matrix);
    let m = find(&from_matrix, "Component Matrix");
    for (a, b) in m.rows.iter().zip(&sorted.rows) {
        assert_eq!(label(&a[0]), label(&b[0]));
        for j in 1..3 {
            match (&a[j], &b[j]) {
                (Cell::Number(x), Cell::Number(y)) => assert!(close(*x, *y, 1e-8)),
                (x, y) => assert_eq!(x, y),
            }
        }
    }
    assert!(close(
        number(&find(&from_matrix, "KMO and Bartlett's Test").rows[1][2]),
        kmo,
        1e-7
    ));
    // a covariance matrix gives the correlations, the counts and the deviations
    let sd = [
        1.2417580343,
        1.4272296076,
        1.2703534975,
        1.5488719338,
        1.2845509425,
        1.4114447871,
    ];
    let mut matrix = String::from(
        "DATA LIST LIST /ROWTYPE_ (A8) VARNAME_ (A8) x1 x2 x3 x4 x5 x6.\nBEGIN DATA.\nN '' 38 38 38 38 38 38\n",
    );
    for (i, row) in r.iter().enumerate() {
        let values: Vec<String> = row
            .iter()
            .enumerate()
            .map(|(j, v)| (v * sd[i] * sd[j]).to_string())
            .collect();
        matrix.push_str(&format!("COV x{} {}\n", i + 1, values.join(" ")));
    }
    matrix.push_str(
        "END DATA.\nFACTOR MATRIX=IN(COV=*) /PRINT=EXTRACTION COVARIANCE /CRITERIA=FACTORS(2) /FORMAT=SORT BLANK(.4).\n",
    );
    let from_cov = run_on(&mut Engine::default(), &matrix);
    for (a, b) in find(&from_cov, "Component Matrix")
        .rows
        .iter()
        .zip(&sorted.rows)
    {
        for j in 1..3 {
            match (&a[j], &b[j]) {
                (Cell::Number(x), Cell::Number(y)) => assert!(close(*x, *y, 1e-8)),
                (x, y) => assert_eq!(x, y),
            }
        }
    }
    let cov = find(&from_cov, "Covariance Matrix");
    assert!(close(row(cov, "x1")[0], sd[0] * sd[0], 1e-9));
}

#[test]
fn a_model_with_more_parameters_than_correlations_has_no_goodness_of_fit_test() {
    for method in ["ML", "GLS"] {
        // 6 variables, 4 factors: df would be -3
        let mut engine = Engine::default();
        let tables = run_on(
            &mut engine,
            &format!("{DATA}FACTOR VARIABLES=x1 TO x6 /CRITERIA=FACTORS(4) /EXTRACTION={method}."),
        );
        assert!(
            tables.iter().all(|t| t.title != "Goodness-of-fit Test"),
            "{method}"
        );
        assert!(
            engine
                .warnings()
                .iter()
                .any(|w| w.contains("goodness-of-fit test is left out")),
            "{method}: {:?}",
            engine.warnings()
        );
        // 3 factors: df 0, the test stays with a chi-square and no significance
        let tables = run(&format!(
            "FACTOR VARIABLES=x1 TO x6 /CRITERIA=FACTORS(3) /EXTRACTION={method}."
        ));
        let fit = find(&tables, "Goodness-of-fit Test");
        assert!(
            matches!(fit.rows[0][1], Cell::Number(d) if d == 0.0),
            "{method}"
        );
        assert!(matches!(fit.rows[0][2], Cell::Empty), "{method}");
    }
}

#[test]
fn ignored_subcommands_and_one_factor_warn() {
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!("{DATA}FACTOR VARIABLES=x1 TO x3 /SAVE=REG /ROTATION=VARIMAX /PLOT=EIGEN."),
    );
    let warnings = engine.warnings();
    assert!(
        warnings.iter().any(|w| w.contains("SAVE is ignored")),
        "{warnings:?}"
    );
    assert!(
        warnings.iter().any(|w| w.contains("cannot be rotated")),
        "{warnings:?}"
    );
    // the scree plot of the three eigenvalues
    let charts = engine.take_charts();
    assert_eq!(charts.len(), 1);
    assert_eq!(charts[0].series[0].values.len(), 3);
}

#[test]
fn quick_cluster_kmeans() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        &format!(
            "{DATA}QUICK CLUSTER x1 x2 x4 /CRITERIA=CLUSTER(3) MXITER(20) /INITIAL=(2 2 5 5 4 2 5 6 6) \
             /PRINT=INITIAL CLUSTER ID(id) DISTANCE ANOVA /SAVE=CLUSTER DISTANCE."
        ),
    );
    let history = find(&tables, "Iteration History");
    assert_eq!(history.rows.len(), 2);
    assert!(close(number(&history.rows[0][1]), 1.3787046262, 1e-9));
    let finals = find(&tables, "Final Cluster Centers");
    assert!(close(row(finals, "x1")[0], 2.9090909091, 1e-9));
    assert!(close(row(finals, "x4")[2], 5.4615384615, 1e-9));
    let counts = find(&tables, "Number of Cases in each Cluster");
    let n: Vec<f64> = counts.rows.iter().map(|r| number(&r[2])).collect();
    assert_eq!(n, [11.0, 15.0, 13.0, 39.0, 1.0]);
    let distances = find(&tables, "Distances between Final Cluster Centers");
    assert!(close(number(&distances.rows[0][2]), 2.7917298829, 1e-9));
    let anova = find(&tables, "ANOVA");
    assert!(close(row(anova, "x2")[4], 26.191096634093377, 1e-9));
    assert!(close(row(anova, "x2")[5], 9.525308918987704e-08, 1e-6));
    let membership = find(&tables, "Cluster Membership");
    // case 18 misses x1: it is left out, and the later cases keep their numbers
    assert_eq!(label(&membership.rows[17][0]), "19");
    assert!(close(number(&membership.rows[0][3]), 1.115546702, 1e-9));
    let data = engine.dataset().unwrap();
    let Values::Numeric(cluster) = data.variable("QCL_1").unwrap().values() else {
        panic!()
    };
    let Values::Numeric(distance) = data.variable("QCL_2").unwrap().values() else {
        panic!()
    };
    assert_eq!(cluster.get(2), Some(1.0));
    assert_eq!(cluster.get(17), None);
    assert!(close(distance.get(4).unwrap(), 1.7558018785, 1e-9));

    // weighted
    let tables = run(
        "WEIGHT BY w.\nQUICK CLUSTER x1 x2 x4 /CRITERIA=CLUSTER(3) MXITER(20) /INITIAL=(2 2 5 5 4 2 5 6 6).",
    );
    assert_eq!(find(&tables, "Iteration History").rows.len(), 3);
    let finals = find(&tables, "Final Cluster Centers");
    assert!(close(row(finals, "x2")[1], 4.5217391304, 1e-9));
    let counts = find(&tables, "Number of Cases in each Cluster");
    assert_eq!(number(&counts.rows[2][2]), 24.0);
}

#[test]
fn quick_cluster_initial_selection_classify_and_outfile() {
    // three tight groups: the initial pass must end with one center in each
    let data = "DATA LIST FREE /a b.\nBEGIN DATA.\n0 0 0.1 0 0 0.2 10 10 10.1 10 20 0 20.2 0 0.1 0.1 10 10.2\nEND DATA.\n";
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        &format!(
            "{data}DATASET NAME cases.\nDATASET DECLARE centers.\nQUICK CLUSTER a b /CRITERIA=CLUSTER(3) /OUTFILE=centers /SAVE=CLUSTER(grp).\n\
             DATASET ACTIVATE centers.\nLIST."
        ),
    );
    let initial = find(&tables, "Initial Cluster Centers");
    let mut firsts: Vec<f64> = row(initial, "a");
    firsts.sort_by(f64::total_cmp);
    assert!(
        firsts[0] < 1.0 && (9.0..11.0).contains(&firsts[1]) && firsts[2] > 19.0,
        "{firsts:?}"
    );
    let list = find(&tables, "List");
    assert_eq!(list.columns[0], "CLUSTER_");
    assert_eq!(list.rows.len(), 3);
    // NOINITIAL keeps the first three cases; CLASSIFY does not move them
    let tables = run_on(
        &mut Engine::default(),
        &format!(
            "{data}QUICK CLUSTER a b /CRITERIA=CLUSTER(3) NOINITIAL /METHOD=CLASSIFY /PRINT=INITIAL."
        ),
    );
    assert_eq!(
        row(find(&tables, "Initial Cluster Centers"), "a"),
        [0.0, 0.1, 0.0]
    );
    assert!(tables.iter().all(|t| t.title != "Iteration History"));
}

#[test]
fn quick_cluster_update_file_and_iteration_limit() {
    let initial = "/INITIAL=(2 2 5 5 4 2 5 6 6)";
    let tables = run(&format!(
        "QUICK CLUSTER x1 x2 x4 /CRITERIA=CLUSTER(3) MXITER(30) /METHOD=KMEANS(UPDATE) {initial}."
    ));
    let history = find(&tables, "Iteration History");
    assert_eq!(history.rows.len(), 18);
    assert!(close(number(&history.rows[0][2]), 1.4037526641, 1e-9));
    let finals = find(&tables, "Final Cluster Centers");
    assert!(close(row(finals, "x1")[0], 2.5555555556, 1e-9));
    assert!(close(row(finals, "x4")[1], 2.875, 1e-9));

    // one pass only: a warning and the reason under the history
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        &format!("{DATA}QUICK CLUSTER x1 x2 x4 /CRITERIA=CLUSTER(3) MXITER(1) {initial}."),
    );
    let caption = find(&tables, "Iteration History").caption.clone().unwrap();
    assert!(caption.starts_with("Iterations stopped"), "{caption}");
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("did not converge"))
    );

    // CONVERGE stops when no center moves more than its share of the initial gap
    let tables = run(&format!(
        "QUICK CLUSTER x1 x2 x4 /CRITERIA=CLUSTER(3) CONVERGE(0.5) {initial}."
    ));
    assert_eq!(find(&tables, "Iteration History").rows.len(), 1);

    // FILE: the centers of an earlier run as the initial centers
    let tables = run(&format!(
        "DATASET NAME cases.\nDATASET DECLARE centers.\n\
         QUICK CLUSTER x1 x2 x4 /CRITERIA=CLUSTER(3) {initial} /OUTFILE=centers.\n\
         QUICK CLUSTER x1 x2 x4 /CRITERIA=CLUSTER(3) /FILE=centers /METHOD=CLASSIFY."
    ));
    let titled =
        |title: &str| -> Vec<&Table> { tables.iter().filter(|t| t.title == title).collect() };
    let (initials, finals) = (
        titled("Initial Cluster Centers"),
        titled("Final Cluster Centers"),
    );
    assert_eq!(initials[1].rows, finals[0].rows);
    assert_eq!(finals[1].rows, finals[0].rows);
}

// ---- METHOD=COVARIANCE ----
// Five items measured on very different scales (variances from 0.2 to 765), so a covariance
// analysis is far from the correlation analysis. Expected numbers from R on these values:
// eigen(cov(X)) for the components (loadings the eigenvectors times the root of the
// eigenvalues, rescaled loadings those divided by the standard deviations), the principal axis
// iteration written out on cov(X) with the diagonal replaced, varimax(normalize = TRUE) on the
// rescaled loadings, and the score coefficients by their formulas.

const SCALES: &str = "DATA LIST FREE /x1 x2 x3 x4 x5.
BEGIN DATA.
1.8 1.5 13 1.13 36\n\
-0.8 0.8 -5 0.06 -21\n\
-0.5 0 -2 -0.11 -32\n\
-0.6 -1.2 -5 -0.25 9\n\
-1.2 -0.5 5 0.29 -24\n\
-0.9 1.2 -6 -0.55 22\n\
0.3 2.6 14 0.26 14\n\
-0.3 -0.2 11 0.34 4\n\
-1.1 -2.8 4 -0.45 -33\n\
1.9 6.7 -8 0.76 55\n\
1.4 -0.5 -22 -0.09 -28\n\
1.4 7.4 4 -0.57 -26\n\
2 6.6 13 -0.1 6\n\
0.4 1.5 3 0.4 20\n\
1.9 6.4 11 -0.06 25\n\
-0.1 -0.6 6 0.69 0\n\
0.2 -0.9 -7 -0.6 -44\n\
-1.3 1.3 14 0.15 35\n\
-0.3 0.6 3 -0.3 2\n\
0.6 4.2 -13 -0.47 4\n\
1 -1.3 19 -0.04 -4\n\
0.9 -0.4 21 -0.39 -20\n\
0.9 3.1 14 0.52 78\n\
-1.8 -2.5 4 0.41 12\n\
1.1 3.7 7 -0.08 38\n\
-1 0.2 5 0.82 26\n\
1.2 -0.3 15 0.26 7\n\
1.1 2.3 13 0.13 23\n\
-0.1 -1.3 -5 0.3 -15\n\
-0.1 -2.9 0 -0.42 32\n\
-0.9 -2.6 -13 0.49 11\n\
0.8 3.8 2 -0.5 4\n\
0.5 -1.7 -8 -0.21 -10\n\
0.4 -0.6 -16 -0.39 -34\n\
-0.9 0.5 -15 -0.04 -23\n\
0.7 -2.9 -8 -0.98 26\n\
-0.2 -1.2 -15 -0.32 20\n\
0 0.2 -5 -0.19 -6\n\
0.6 2.3 -5 -0.02 26\n\
0.4 0.6 26 0.7 59
END DATA.
";

fn on_scales(syntax: &str) -> Vec<Table> {
    run_on(&mut Engine::default(), &format!("{SCALES}{syntax}"))
}

fn check(actual: &[f64], expected: &[f64], tolerance: f64, what: &str) {
    assert_eq!(actual.len(), expected.len(), "{what}: {actual:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert!(
            (a - e).abs() <= tolerance * e.abs().max(1.0),
            "{what}: ours {actual:?}, expected {expected:?}"
        );
    }
}

#[test]
fn covariance_components_match_the_eigen_decomposition_in_r() {
    let tables = on_scales(
        "FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=INITIAL EXTRACTION \
         /CRITERIA=FACTORS(2) /ROTATION=NOROTATE.",
    );
    let loadings = find(&tables, "Component Matrix");
    assert_eq!(loadings.columns.len(), 5);
    let raw = [
        [0.235156458504, 0.1181199405036],
        [0.808446586847, 0.2727588705177],
        [4.852705633854, 10.3046960212127],
        [0.210020032111, 0.0858720235982],
        [27.598556309528, -1.8215437924875],
    ];
    let rescaled = [
        [0.238635927044, 0.1198676901491],
        [0.297521079721, 0.1003795612231],
        [0.426031847694, 0.9046764871160],
        [0.456029853211, 0.1864593863871],
        [0.997826236987, -0.0658579444367],
    ];
    for (i, name) in ["x1", "x2", "x3", "x4", "x5"].iter().enumerate() {
        let got = row(loadings, name);
        check(&got[..2], &raw[i], 1e-9, "raw loadings");
        check(&got[2..], &rescaled[i], 1e-9, "rescaled loadings");
    }
    // communalities: the variance of each item and its share
    let h = find(&tables, "Communalities");
    check(
        &row(h, "x3"),
        &[129.742948717949, 129.7355120584364, 1.0, 0.9999426815901],
        1e-9,
        "x3 communalities",
    );
    check(
        &row(h, "x1"),
        &[0.971051282051, 0.0692508803207, 1.0, 0.0713153688180],
        1e-9,
        "x1 communalities",
    );
    // the total variance: the initial eigenvalues are those of cov(X), a percent of their
    // sum; the extraction is a percent of that sum for the raw loadings and of 5 for the
    // rescaled ones
    let v = find(&tables, "Total Variance Explained");
    check(
        &row(v, "1"),
        &[
            785.982055196670,
            87.0111149142375,
            87.0111149142375,
            785.982055197,
            87.0111149142,
            87.0111149142,
            1.530589460044,
            30.6117892009,
            30.6117892009,
        ],
        1e-9,
        "variance explained, first",
    );
    check(
        &row(v, "2"),
        &[
            109.600505603774,
            12.1331805538006,
            99.1442954680381,
            109.600505604,
            12.1331805538,
            99.1442954680,
            0.881988237411,
            17.6397647482,
            48.2515539491,
        ],
        1e-9,
        "variance explained, second",
    );
}

#[test]
fn mineigen_counts_in_mean_variances() {
    // the mean variance is 180.66: one eigenvalue (785.98) is above it, 109.6 is not
    let tables = on_scales("FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /ROTATION=NOROTATE.");
    assert_eq!(find(&tables, "Component Matrix").columns.len(), 3);
    // MINEIGEN(0.5) is half a mean variance, 90.33: two
    let tables = on_scales(
        "FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /CRITERIA=MINEIGEN(0.5) /ROTATION=NOROTATE.",
    );
    assert_eq!(find(&tables, "Component Matrix").columns.len(), 5);
}

#[test]
fn covariance_principal_axis_matches_the_iteration_in_r() {
    let tables = on_scales(
        "FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=INITIAL EXTRACTION \
         /CRITERIA=FACTORS(2) ECONVERGE(0.0001) ITERATE(500) /EXTRACTION=PAF /ROTATION=NOROTATE.",
    );
    let loadings = find(&tables, "Factor Matrix");
    let raw = [
        [0.392215856955, 0.4601916035720],
        [1.329938062131, 2.2852898056865],
        [7.581811262829, -1.5627108463173],
        [0.343729057156, 0.0526851672131],
        [15.303648052777, 0.5626293092252],
    ];
    let rescaled = [
        [0.398019238856, 0.4670007816715],
        [0.489438157876, 0.8410226495180],
        [0.665627240737, -0.1371945136386],
        [0.746360763322, 0.1143986544002],
        [0.553303635792, 0.0203418715148],
    ];
    for (i, name) in ["x1", "x2", "x3", "x4", "x5"].iter().enumerate() {
        let got = row(loadings, name);
        check(&got[..2], &raw[i], 1e-8, "raw loadings");
        check(&got[2..], &rescaled[i], 1e-8, "rescaled loadings");
    }
    assert!(
        loadings
            .caption
            .as_deref()
            .unwrap()
            .contains("16 iterations")
    );
    let h = find(&tables, "Communalities");
    // initial: the squared multiple correlation times the variance, and itself; extraction
    check(
        &row(h, "x2"),
        &[
            2.8805029620545,
            6.991284745080,
            0.390122631792,
            0.946868807388,
        ],
        1e-8,
        "x2 communalities",
    );
    let v = find(&tables, "Total Variance Explained");
    // the raw extraction is a percent of the total variance, the rescaled one of 5
    let first = row(v, "1");
    assert!(
        (first[5] - 32.516577262357).abs() < 1e-7 * 100.0,
        "{first:?}"
    );
    assert!((first[8] - 34.0845590181).abs() < 1e-7 * 100.0, "{first:?}");
}

#[test]
fn covariance_image_factoring_is_the_correlation_analysis_scaled() {
    let cor = on_scales("FACTOR VARIABLES=x1 TO x5 /EXTRACTION=IMAGE /ROTATION=NOROTATE.");
    let cov = on_scales(
        "FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /EXTRACTION=IMAGE /ROTATION=NOROTATE.",
    );
    let (a, b) = (find(&cor, "Factor Matrix"), find(&cov, "Factor Matrix"));
    let sd = [
        0.971051282051_f64.sqrt(),
        7.383583333333_f64.sqrt(),
        129.742948717949_f64.sqrt(),
        0.212097179487_f64.sqrt(),
        765.002564102564_f64.sqrt(),
    ];
    for (i, name) in ["x1", "x2", "x3", "x4", "x5"].iter().enumerate() {
        let want = row(a, name);
        let got = row(b, name);
        let k = want.len();
        check(
            &got[k..],
            &want,
            1e-9,
            "rescaled equals the correlation loadings",
        );
        let scaled: Vec<f64> = want.iter().map(|v| v * sd[i]).collect();
        check(
            &got[..k],
            &scaled,
            1e-9,
            "raw is the standard deviation times those",
        );
    }
}

#[test]
fn covariance_image_eigenvalues_and_mineigen_are_on_the_covariance_scale() {
    // R (lab/oracles/factor-cov-a15): the eigenvalues of cov(X) and their percents of its
    // trace; the total image variance, sum of var(i) (1 - 1 / r^ii), is 256.798, so
    // MINEIGEN(n) is n times 51.3596
    let factors = |mineigen: &str| {
        let tables = on_scales(&format!(
            "FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=INITIAL EXTRACTION \
             /CRITERIA=MINEIGEN({mineigen}) /EXTRACTION=IMAGE /ROTATION=NOROTATE."
        ));
        let v = find(&tables, "Total Variance Explained");
        check(
            &row(v, "1")[..3],
            &[785.982055196670, 87.0111149142376, 87.0111149142376],
            1e-9,
            "first initial eigenvalue",
        );
        check(
            &matrix_rows(v, "3")[0][..2],
            &[6.98924657590174, 0.773735396322194],
            1e-9,
            "third initial eigenvalue",
        );
        (find(&tables, "Factor Matrix").columns.len() - 1) / 2
    };
    // 1.5 times 51.36 is 77.04: two eigenvalues above it (the correlation eigenvalues, 2.13
    // and 1.32, had one above 1.5); 3 times 51.36 is 154.08: one
    assert_eq!(factors("1.5"), 2);
    assert_eq!(factors("3"), 1);
}

/// The numbers of every row labelled `name` in a matrix table, an empty cell as NaN.
fn matrix_rows(table: &Table, name: &str) -> Vec<Vec<f64>> {
    let h = table.row_headers;
    table
        .rows
        .iter()
        .filter(|r| label(&r[h - 1]) == name)
        .map(|r| {
            r[h..]
                .iter()
                .map(|c| match c {
                    Cell::Empty => f64::NAN,
                    c => number(c),
                })
                .collect()
        })
        .collect()
}

#[test]
fn covariance_repr_reproduces_the_covariances() {
    // R: the raw loadings L of two components of cov(X), L L' and cov(X) - L L'; residuals
    // divided by the two standard deviations above 0.05: 3 of 10
    let tables = on_scales(
        "FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=REPR /CRITERIA=FACTORS(2) \
         /ROTATION=NOROTATE.",
    );
    let t = find(&tables, "Reproduced Covariances");
    let x1 = matrix_rows(t, "x1");
    check(
        &x1[0],
        &[
            0.0692508803206785,
            0.222329697809789,
            2.35833515195246,
            0.0595307652844517,
            6.27481811717622,
        ],
        1e-9,
        "reproduced x1",
    );
    check(
        &x1[1][1..],
        &[
            1.39514466116457,
            -0.053591562208871,
            -0.0610512781049645,
            -0.0386642710223688,
        ],
        1e-9,
        "residual x1",
    );
    let x3 = matrix_rows(t, "x3");
    check(&[x3[0][4]], &[115.157214618576], 1e-9, "reproduced x3 x5");
    check(&[x3[1][1]], &[-0.220965939050186], 1e-9, "residual x3 x2");
    let caption = t.caption.as_deref().unwrap();
    assert!(
        caption.contains("There are 3 (30%) nonredundant residuals"),
        "{caption}"
    );
}

#[test]
fn covariance_rotations_turn_the_raw_loadings() {
    // R (lab/oracles/factor-cov-a15): the raw loadings of two components of cov(X), turned by
    // varimax(normalize = FALSE), and by promax as the manual gives it (varimax with Kaiser
    // normalization, the target from the rows divided by their length, power 4). Turning the
    // rescaled loadings instead gives other numbers (x1 0.2007 and 0.1912 below).
    let rotated = |syntax: &str| {
        on_scales(&format!(
            "FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=ROTATION \
             /CRITERIA=FACTORS(2) RCONVERGE(0.0000000001) ITERATE(1000) {syntax}."
        ))
    };
    let names = ["x1", "x2", "x3", "x4", "x5"];
    let tables = rotated("NOKAISER /ROTATION=VARIMAX");
    let t = find(&tables, "Rotated Component Matrix");
    let raw = [
        [0.224106996602413, 0.137938154237776],
        [0.781944830562076, 0.341387708019968],
        [3.94697970919368, 10.6844215207773],
        [0.201841971957100, 0.103644761957545],
        [27.6528792084606, 0.562675430794991],
    ];
    for (i, name) in names.iter().enumerate() {
        check(&row(t, name)[..2], &raw[i], 1e-6, "NOKAISER varimax raw");
    }
    check(
        &row(t, "x1")[2..],
        &[0.227422972907438, 0.139979142060316],
        1e-6,
        "NOKAISER varimax rescaled x1",
    );
    let tables = rotated("/ROTATION=PROMAX");
    let t = find(&tables, "Pattern Matrix");
    let raw = [
        [0.184992130551018, 0.139945999925672],
        [0.686470039368774, 0.341748977387993],
        [0.838628000978257, 11.1118487726372],
        [0.172647634163981, 0.104475263729997],
        [27.6500039039121, 0.028784638891905],
    ];
    for (i, name) in names.iter().enumerate() {
        check(&row(t, name)[..2], &raw[i], 1e-6, "PROMAX raw pattern");
    }
    check(
        &row(t, "x1")[2..],
        &[0.187729347732201, 0.142016696632031],
        1e-6,
        "PROMAX rescaled x1",
    );
    let phi = find(&tables, "Component Correlation Matrix");
    check(&row(phi, "1"), &[1.0, 0.29827269363871], 1e-6, "PROMAX phi");
}

#[test]
fn covariance_varimax_with_kaiser_normalization_matches_r() {
    let tables = on_scales(
        "FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=EXTRACTION ROTATION \
         /CRITERIA=FACTORS(2) RCONVERGE(0.0000000001) ITERATE(1000) /ROTATION=VARIMAX.",
    );
    let rotated = find(&tables, "Rotated Component Matrix");
    let raw = [
        [0.208514880320, 0.160537923887],
        [0.742118221006, 0.421003362553],
        [2.812245571603, 11.037517243630],
        [0.189944203759, 0.124111312068],
        [27.443737560937, 3.440872105230],
    ];
    let rescaled = [
        [0.211600149467, 0.162913306895],
        [0.273111196196, 0.154935869643],
        [0.246894468249, 0.969012798232],
        [0.412437930266, 0.269490785500],
        [0.992228762699, 0.124404785026],
    ];
    for (i, name) in ["x1", "x2", "x3", "x4", "x5"].iter().enumerate() {
        let got = row(rotated, name);
        check(&got[..2], &raw[i], 2e-5, "raw rotated");
        check(&got[2..], &rescaled[i], 2e-5, "rescaled rotated");
    }
    let t = find(&tables, "Component Transformation Matrix");
    check(
        &row(t, "1"),
        &[0.981884280815, 0.189481553428],
        2e-5,
        "T row 1",
    );
    // the rotation sums of squares: raw as a percent of the total variance, rescaled of 5
    let v = find(&tables, "Total Variance Explained");
    let first = row(v, "1");
    check(
        &first[6..9],
        &[761.697753178, 84.3227530368, 84.3227530368],
        2e-5,
        "rotation raw",
    );
    check(
        &first[9..12],
        &[1.33494419104, 26.6988838208, 26.6988838208],
        2e-5,
        "rotation rescaled",
    );
}

#[test]
fn covariance_component_scores_are_those_of_the_raw_data() {
    let rows = |t: &Table| -> Vec<Vec<f64>> {
        ["x1", "x2", "x3", "x4", "x5"]
            .iter()
            .map(|n| row(t, n))
            .collect()
    };
    let plain = on_scales(
        "FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=FSCORE \
         /CRITERIA=FACTORS(2) /ROTATION=NOROTATE /SAVE=REG(ALL).",
    );
    let w = rows(find(&plain, "Component Score Coefficient Matrix"));
    let want = [
        [0.000294825716908, 0.001062017675508],
        [0.002794938727951, 0.006762385366482],
        [0.070325559982098, 1.070938445289255],
        [0.000123059610571, 0.000360833280136],
        [0.971192185339212, -0.459683065174019],
    ];
    for (a, e) in w.iter().zip(&want) {
        check(a, e, 1e-8, "unrotated coefficients");
    }
    let rotated = on_scales(
        "FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=FSCORE \
         /CRITERIA=FACTORS(2) RCONVERGE(0.0000000001) ITERATE(1000) /ROTATION=VARIMAX.",
    );
    let w = rows(find(&rotated, "Component Score Coefficient Matrix"));
    let want = [
        [8.82519780888e-05, 0.001098642496358],
        [1.46295911870e-03, 0.007169469224066],
        [-1.33871518353e-01, 1.064863021500544],
        [5.24590467738e-05, 0.000377614051936],
        [1.04069980171e+00, -0.267332571896198],
    ];
    for (a, e) in w.iter().zip(&want) {
        check(a, e, 2e-5, "rotated coefficients");
    }
}

#[test]
fn covariance_det_and_inverse_describe_the_covariance_matrix() {
    let tables = on_scales(
        "FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=DET INV /CRITERIA=FACTORS(1).",
    );
    let d = find(&tables, "Covariance Matrix");
    check(
        &[number(&d.rows[0][0])],
        &[54769.1555518],
        1e-9,
        "determinant",
    );
    let inv = find(&tables, "Inverse of Covariance Matrix");
    check(
        &[row(inv, "x1")[0], row(inv, "x3")[2], row(inv, "x5")[4]],
        &[1.67062464807521, 0.00974760570114, 0.00185643530656],
        1e-9,
        "inverse diagonal",
    );
}

/// `actual` within a relative 1e-9 of `expected`, however small `expected` is.
fn relative(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual / expected - 1.0).abs() <= 1e-9,
        "{what}: ours {actual:e}, expected {expected:e}"
    );
}

#[test]
fn covariance_det_inverse_and_scores_do_not_depend_on_the_unit() {
    // x1 in a unit 1E7 times larger: the covariances of x1 grow by 1E7 and 1E14 but the matrix
    // is no closer to singular, so DET, INV and the component scores stay. Expected numbers
    // from R (lab/oracles/factor-1/factor1.R): det and inverse of the covariance matrix by
    // scaling it to correlations and back, the components by a Jacobi eigen decomposition
    // (accurate on such a graded matrix), the z-score coefficients as sd V diag(1/sqrt(values)).
    let tables = on_scales(
        "COMPUTE x1 = x1 * 1E7.\n\
         FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=DET INV FSCORE \
         /CRITERIA=FACTORS(2) /ROTATION=NOROTATE.",
    );
    let d = find(&tables, "Covariance Matrix");
    relative(number(&d.rows[0][0]), 5.476915555185e18, "determinant");
    let inv = find(&tables, "Inverse of Covariance Matrix");
    relative(row(inv, "x1")[0], 1.67062464807521e-14, "inverse x1");
    relative(row(inv, "x3")[2], 0.00974760570114364, "inverse x3");
    relative(row(inv, "x5")[4], 0.00185643530656008, "inverse x5");
    let w = rows(
        find(&tables, "Component Score Coefficient Matrix"),
        &["x1", "x2", "x3", "x4", "x5"],
    );
    let want = [
        [1.0, -0.244083992872505],
        [0.0, 0.001563219608474357],
        [0.0, 0.06716037738142637],
        [0.0, 0.000134272282205453],
        [0.0, 1.002384264683677],
    ];
    for (a, e) in w.iter().zip(&want) {
        check(a, e, 1e-7, "coefficients with x1 in a large unit");
    }
    let rotated = on_scales(
        "COMPUTE x1 = x1 * 1E7.\n\
         FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=FSCORE ROTATION \
         /CRITERIA=FACTORS(2) /ROTATION=VARIMAX.",
    );
    let transformation = find(&rotated, "Component Transformation Matrix");
    let w = rows(
        find(&rotated, "Component Score Coefficient Matrix"),
        &["x1", "x2", "x3", "x4", "x5"],
    );
    for (a, e) in w.iter().zip(&want) {
        let expected: Vec<f64> = (1..=2)
            .map(|j| {
                e[0] * number(&transformation.rows[0][j])
                    + e[1] * number(&transformation.rows[1][j])
            })
            .collect();
        check(
            a,
            &expected,
            1e-7,
            "rotated coefficients with x1 in a large unit",
        );
    }
    // in a unit 1E7 times smaller the determinant is 5.48E-10: shown in E notation, not 0.00
    let tables = on_scales(
        "COMPUTE x1 = x1 * 1E-7.\n\
         FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=DET INV /CRITERIA=FACTORS(1).",
    );
    let d = find(&tables, "Covariance Matrix");
    relative(
        number(&d.rows[0][0]),
        5.476915555185e-10,
        "small determinant",
    );
    assert_eq!(d.formats, vec![vec!["E11.3".to_string()]]);
    let inv = find(&tables, "Inverse of Covariance Matrix");
    relative(
        row(inv, "x1")[0],
        1.67062464807522e14,
        "inverse x1, small unit",
    );
}

#[test]
fn covariance_scores_match_r_with_a_variable_scaled_by_1e8() {
    // R's SVD of the centered cases gives the coefficients for standardized inputs.
    // Multiply the right singular vectors by the item SDs and divide each column
    // by its singular value scaled by 1/sqrt(n - 1).
    let expected = [
        [0.999999999999995, -0.244083992872487],
        [4.59311951587775e-16, 0.00156321960847438],
        [2.74347652734384e-15, 0.06716037738142633],
        [-7.31803165892233e-20, 0.000134272282205453],
        [1.80254044102830e-14, 1.002384264683677],
    ];
    for rotation in ["NOROTATE", "VARIMAX"] {
        let tables = on_scales(&format!(
            "COMPUTE x1 = x1 * 1E8.\n\
             FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=FSCORE ROTATION \
             /CRITERIA=FACTORS(2) /ROTATION={rotation}."
        ));
        let coefficients = rows(
            find(&tables, "Component Score Coefficient Matrix"),
            &["x1", "x2", "x3", "x4", "x5"],
        );
        for (row, want) in coefficients.iter().zip(&expected) {
            let want = if rotation == "VARIMAX" {
                let t = find(&tables, "Component Transformation Matrix");
                [1, 2].map(|j| want[0] * number(&t.rows[0][j]) + want[1] * number(&t.rows[1][j]))
            } else {
                *want
            };
            check(row, &want, 1e-10, rotation);
        }
    }
}

#[test]
fn covariance_scores_keep_small_components_in_mixed_units() {
    // The first item is orthogonal to the others. Their correlation is 4/5,
    // so the two smaller covariance eigenvalues are 72/7 and 8/7.
    let data = "DATA LIST FREE /length width depth.
BEGIN DATA.
-1 -3 -3
-1 -1 1
-1 1 -1
-1 3 3
1 -3 -3
1 -1 1
1 1 -1
1 3 3
END DATA.";
    for rotation in ["NOROTATE", "VARIMAX"] {
        let tables = run_on(
            &mut Engine::default(),
            &format!(
                "{data}\nCOMPUTE length = length * 1E7.\n\
                 FACTOR VARIABLES=length width depth /METHOD=COVARIANCE /PRINT=FSCORE \
                 /CRITERIA=FACTORS(3) /ROTATION={rotation}."
            ),
        );
        let w = rows(
            find(&tables, "Component Score Coefficient Matrix"),
            &["length", "width", "depth"],
        );
        for i in 0..3 {
            for j in 0..3 {
                let score_cov = w[0][i] * w[0][j]
                    + w[1][i] * w[1][j]
                    + w[2][i] * w[2][j]
                    + 0.8 * (w[1][i] * w[2][j] + w[2][i] * w[1][j]);
                let expected = f64::from(u8::from(i == j));
                assert!(
                    close(score_cov, expected, 1e-8),
                    "{rotation} [{i}, {j}]: {score_cov}"
                );
            }
        }
    }
}

#[test]
fn a_covariance_determinant_beyond_the_range_of_numbers_is_empty_with_its_size() {
    // every variable in a unit 1E80 times larger or smaller: the determinant 54769.1555518
    // times (1E160)^5 or (1E-160)^5 is no number, so it is left empty with a warning that
    // gives its size, not shown as 0 or left empty without a word
    for (unit, size) in [("1E80", "1E804"), ("1E-80", "1E-796")] {
        let mut engine = Engine::default();
        let tables = run_on(
            &mut engine,
            &format!(
                "{SCALES}DO REPEAT v = x1 TO x5.\nCOMPUTE v = v * {unit}.\nEND REPEAT.\n\
                 FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=DET /CRITERIA=FACTORS(1)."
            ),
        );
        let d = find(&tables, "Covariance Matrix");
        assert_eq!(d.rows[0][0], Cell::Empty, "unit {unit}");
        let warned = engine
            .warnings()
            .iter()
            .any(|w| w.contains(&format!("about {size}")) && w.contains("left empty"));
        assert!(warned, "unit {unit}: {:?}", engine.warnings());
    }
}

#[test]
fn a_covariance_determinant_can_be_subnormal() {
    let tables = on_scales(
        "DO REPEAT v = x1 TO x5.\nCOMPUTE v = v * 3E-33.\nEND REPEAT.\n\
         FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /PRINT=DET /CRITERIA=FACTORS(1).",
    );
    let det = find(&tables, "Covariance Matrix");
    let actual = number(&det.rows[0][0]);
    // det(cov(x)) * 3^10 * 10^-330, rounded to the nearest representable value.
    assert!((actual - 3.236e-321).abs() <= f64::from_bits(1));
    assert_eq!(det.formats, vec![vec!["E11.3".to_string()]]);
}

#[test]
fn covariance_determinant_keeps_its_sign_with_pairwise_missing_values() {
    // R's pairwise covariances are 2, 2 and -4, with variances 0.8, 3.2 and 3.2.
    // Each pair uses different cases, so the covariance matrix is indefinite.
    let data = "DATA LIST FREE /height width depth.
BEGIN DATA.
1 2 .
2 4 .
3 6 .
1 . 2
2 . 4
3 . 6
. 2 6
. 4 4
. 6 2
END DATA.";
    let tables = run_on(
        &mut Engine::default(),
        &format!(
            "{data}\nCOMPUTE height = height * 1E8.\n\
             FACTOR VARIABLES=height width depth /MISSING=PAIRWISE /METHOD=COVARIANCE \
             /PRINT=DET INV /CRITERIA=FACTORS(1)."
        ),
    );
    let det = find(&tables, "Covariance Matrix");
    relative(number(&det.rows[0][0]), -6.2208e17, "signed determinant");
    let inv = find(&tables, "Inverse of Covariance Matrix");
    relative(row(inv, "height")[1], 0.231481481481481e-8, "inverse");
}

#[test]
fn covariance_matrix_input_can_have_a_zero_diagonal_and_an_inverse() {
    for (covariance, variance, expected) in [
        ("1", "1", Some(1.0)),
        ("1", "1E160", Some(1e160)),
        ("0", "1", None),
    ] {
        let mut engine = Engine::default();
        let tables = run_on(
            &mut engine,
            &format!(
                "DATA LIST LIST /ROWTYPE_ (A8) VARNAME_ (A8) length width.\n\
                 BEGIN DATA.\nCOV length 0 {covariance}\nCOV width {covariance} {variance}\nEND DATA.\n\
                 FACTOR MATRIX=IN(COV=*) /METHOD=COVARIANCE /PRINT=DET INV \
                 /CRITERIA=FACTORS(1) /ROTATION=NOROTATE."
            ),
        );
        let det = number(&find(&tables, "Covariance Matrix").rows[0][0]);
        let inv = tables
            .iter()
            .find(|t| t.title == "Inverse of Covariance Matrix");
        let singular = engine
            .warnings()
            .iter()
            .any(|w| w.contains("singular and has no inverse"));
        let Some(expected) = expected else {
            assert_eq!(det, 0.0);
            assert!(inv.is_none() && singular);
            continue;
        };
        // The determinant is -1 and the inverse comes from the two-by-two adjugate.
        assert!(
            close(det, -1.0, 1e-12) && inv.is_some() && !singular,
            "determinant {det}, inverse present {}, warnings {:?}",
            inv.is_some(),
            engine.warnings()
        );
        let inv = inv.unwrap();
        let first = row(inv, "length");
        relative(first[0], -expected, "inverse diagonal");
        relative(first[1], 1.0, "inverse off diagonal");
        check(&row(inv, "width"), &[1.0, 0.0], 1e-12, "second inverse row");
    }
}

#[test]
fn covariance_matrix_input_can_exceed_the_range_of_diagonal_scaling() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        "DATA LIST LIST /ROWTYPE_ (A8) VARNAME_ (A8) length width.
BEGIN DATA.
COV length 1E-320 1E100
COV width 1E100 1E-320
END DATA.
FACTOR MATRIX=IN(COV=*) /METHOD=COVARIANCE /PRINT=DET INV
 /CRITERIA=FACTORS(1) /ROTATION=NOROTATE.",
    );
    let det = number(&find(&tables, "Covariance Matrix").rows[0][0]);
    let inverse = tables
        .iter()
        .find(|t| t.title == "Inverse of Covariance Matrix");
    // The two-by-two determinant is dominated by the negative squared covariance.
    // Dividing the adjugate by that determinant leaves two representable entries.
    assert!(
        (det / -1e200 - 1.0).abs() <= 1e-9 && inverse.is_some(),
        "determinant {det:e}, inverse present {}, warnings {:?}",
        inverse.is_some(),
        engine.warnings()
    );
    let inverse = inverse.unwrap();
    let length = row(inverse, "length");
    let width = row(inverse, "width");
    assert_eq!(length[0], 0.0);
    assert_eq!(width[1], 0.0);
    relative(length[1], 1e-100, "inverse length, width");
    relative(width[0], 1e-100, "inverse width, length");
    assert!(
        !engine
            .warnings()
            .iter()
            .any(|w| w.contains("singular and has no inverse"))
    );
}

#[test]
fn indefinite_covariance_matrix_input_keeps_all_pivots() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        "DATA LIST LIST /ROWTYPE_ (A8) VARNAME_ (A8) length width depth.
BEGIN DATA.
COV length 1E-100 1 0
COV width 1 1E-100 0
COV depth 0 0 1
END DATA.
FACTOR MATRIX=IN(COV=*) /METHOD=COVARIANCE /PRINT=DET INV
 /CRITERIA=FACTORS(1) /ROTATION=NOROTATE.",
    );
    let det = number(&find(&tables, "Covariance Matrix").rows[0][0]);
    let inverse = tables
        .iter()
        .find(|t| t.title == "Inverse of Covariance Matrix");
    // The depth block is the identity. The other block has determinant
    // (1E-100)^2 - 1, which rounds to -1, and its inverse is its adjugate divided by -1.
    assert!(
        close(det, -1.0, 1e-12) && inverse.is_some(),
        "determinant {det:e}, inverse present {}, warnings {:?}",
        inverse.is_some(),
        engine.warnings()
    );
    let inverse = inverse.unwrap();
    let length = row(inverse, "length");
    let width = row(inverse, "width");
    relative(length[0], -1e-100, "inverse length, length");
    relative(width[1], -1e-100, "inverse width, width");
    check(&length[1..], &[1.0, 0.0], 1e-12, "first inverse row");
    check(
        &[width[0], width[2]],
        &[1.0, 0.0],
        1e-12,
        "second inverse row",
    );
    check(
        &row(inverse, "depth"),
        &[0.0, 0.0, 1.0],
        1e-12,
        "third inverse row",
    );
    assert!(
        !engine
            .warnings()
            .iter()
            .any(|w| w.contains("singular and has no inverse"))
    );
}

#[test]
fn covariance_matrix_input_keeps_inverse_entries_that_fit() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        "DATA LIST LIST /ROWTYPE_ (A8) VARNAME_ (A8) length width.
BEGIN DATA.
COV length 0 1E-120
COV width 1E-120 1E210
END DATA.
FACTOR MATRIX=IN(COV=*) /METHOD=COVARIANCE /PRINT=DET INV
 /CRITERIA=FACTORS(1) /ROTATION=NOROTATE.",
    );
    let det = number(&find(&tables, "Covariance Matrix").rows[0][0]);
    let inverse = tables
        .iter()
        .find(|t| t.title == "Inverse of Covariance Matrix");
    // The determinant is minus the squared covariance. In the inverse, the
    // first diagonal would be -1E450 and the covariance entries are 1E120.
    assert!(
        (det / -1e-240 - 1.0).abs() <= 1e-9 && inverse.is_some(),
        "determinant {det:e}, inverse present {}, warnings {:?}",
        inverse.is_some(),
        engine.warnings()
    );
    let inverse = inverse.unwrap();
    let start = inverse.row_headers;
    assert_eq!(inverse.rows[0][start], Cell::Empty);
    relative(
        number(&inverse.rows[0][start + 1]),
        1e120,
        "inverse length, width",
    );
    let width = row(inverse, "width");
    relative(width[0], 1e120, "inverse width, length");
    assert_eq!(width[1], 0.0);
    let warnings = engine.warnings();
    assert!(warnings.iter().any(|w| {
        w.contains("inverse of the covariance matrix") && w.contains("beyond the range")
    }));
    assert!(
        !warnings
            .iter()
            .any(|w| w.contains("singular and has no inverse"))
    );
}

#[test]
fn a_scaled_duplicate_still_has_zero_determinant_and_no_inverse() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        &format!(
            "{SCALES}COMPUTE duplicate = x1 * 1E80.\n\
             FACTOR VARIABLES=x1 duplicate x3 /METHOD=COVARIANCE /PRINT=DET INV \
             /CRITERIA=FACTORS(1)."
        ),
    );
    let det = find(&tables, "Covariance Matrix");
    assert_eq!(det.rows[0][0], Cell::Number(0.0));
    assert!(
        !tables
            .iter()
            .any(|t| t.title == "Inverse of Covariance Matrix")
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("singular and has no inverse"))
    );
}

/// Eight items that load on one strong component, x = sin(1.3 i) + 0.3 sin(0.7 i j + j^2) for
/// case i = 1..40 and item j = 1..8: det(R) = 7.734092317425e-11 although the smallest
/// eigenvalue is 0.00045 (R, lab/oracles/factor-1/factor2.R).
fn one_strong_component() -> (Engine, Vec<Vec<f64>>) {
    let x: Vec<Vec<f64>> = (1..=8)
        .map(|j| {
            (1..=40)
                .map(|i| {
                    let (i, j) = (f64::from(i), f64::from(j));
                    (1.3 * i).sin() + 0.3 * (0.7 * i * j + j * j).sin()
                })
                .collect()
        })
        .collect();
    let mut data = statscraft_data::Dataset::new(40);
    for (j, column) in x.iter().enumerate() {
        let values = column.iter().map(|v| Some(*v)).collect();
        data.set_numeric_values(&format!("x{}", j + 1), values)
            .unwrap();
    }
    (Engine::with_dataset(Some(data)), x)
}

#[test]
fn a_small_correlation_determinant_shows_in_e_notation() {
    let (mut engine, _) = one_strong_component();
    let tables = run_on(
        &mut engine,
        "FACTOR VARIABLES=x1 TO x8 /PRINT=DET /CRITERIA=FACTORS(1).",
    );
    let d = find(&tables, "Correlation Matrix");
    relative(number(&d.rows[0][0]), 7.734092317425e-11, "determinant");
    assert_eq!(d.formats, vec![vec!["E11.3".to_string()]]);
}

#[test]
fn rotated_component_scores_need_no_determinant_cut() {
    // all eight components kept and rotated: L'L has the determinant of R, far below 1E-8,
    // yet R is well conditioned, so the regression coefficients W = L (L'L)^-1 exist, and
    // with every component kept they turn the z-scores into uncorrelated unit scores: W'RW = I
    let (mut engine, x) = one_strong_component();
    let tables = run_on(
        &mut engine,
        "FACTOR VARIABLES=x1 TO x8 /PRINT=FSCORE /CRITERIA=FACTORS(8) ITERATE(200) \
         /ROTATION=VARIMAX.",
    );
    let names: Vec<String> = (1..=8).map(|j| format!("x{j}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let w = rows(find(&tables, "Component Score Coefficient Matrix"), &names);
    // the correlations of the generated columns, written out
    let n = 40.0;
    let mean: Vec<f64> = x.iter().map(|c| c.iter().sum::<f64>() / n).collect();
    let cov = |a: usize, b: usize| -> f64 {
        x[a].iter()
            .zip(&x[b])
            .map(|(u, v)| (u - mean[a]) * (v - mean[b]))
            .sum::<f64>()
    };
    let r: Vec<Vec<f64>> = (0..8)
        .map(|a| {
            (0..8)
                .map(|b| cov(a, b) / (cov(a, a) * cov(b, b)).sqrt())
                .collect()
        })
        .collect();
    for f in 0..8 {
        for g in 0..8 {
            let wrw: f64 = (0..8)
                .flat_map(|a| (0..8).map(move |b| (a, b)))
                .map(|(a, b)| w[a][f] * r[a][b] * w[b][g])
                .sum();
            let want = f64::from(u8::from(f == g));
            assert!(
                (wrw - want).abs() < 1e-8,
                "W'RW[{f}][{g}] = {wrw}, expected {want}"
            );
        }
    }
}

#[test]
fn component_scores_are_available_for_a_small_positive_eigenvalue() {
    let data = "DATA LIST LIST /ROWTYPE_ (A8) VARNAME_ (A8) a b c.
BEGIN DATA.
CORR a 1 -.499999996 -.499999996
CORR b -.499999996 1 -.499999996
CORR c -.499999996 -.499999996 1
END DATA.";
    for rotation in ["NOROTATE", "VARIMAX"] {
        let tables = run_on(
            &mut Engine::default(),
            &format!(
                "{data}\nFACTOR MATRIX=IN(COR=*) /PRINT=FSCORE \
                 /CRITERIA=FACTORS(3) /ROTATION={rotation}."
            ),
        );
        // R has eigenvalue 8E-9 in the constant direction and 1.499999996 in
        // its orthogonal complement. Evaluate W' R W in those two subspaces.
        let w = rows(
            find(&tables, "Component Score Coefficient Matrix"),
            &["a", "b", "c"],
        );
        let mean = [0, 1, 2].map(|j| w.iter().map(|row| row[j]).sum::<f64>() / 3.0);
        for i in 0..3 {
            for j in 0..3 {
                let centered = w
                    .iter()
                    .map(|row| (row[i] - mean[i]) * (row[j] - mean[j]))
                    .sum::<f64>();
                let covariance = 3.0 * 8e-9 * mean[i] * mean[j] + 1.499999996 * centered;
                let expected = f64::from(u8::from(i == j));
                assert!(
                    close(covariance, expected, 5e-7),
                    "{rotation} score covariance [{i}, {j}]: {covariance}"
                );
            }
        }
    }
}

#[test]
fn a_kept_zero_component_still_omits_scores() {
    for rotation in ["NOROTATE", "VARIMAX"] {
        let mut engine = Engine::default();
        let tables = run_on(
            &mut engine,
            &format!(
                "{SCALES}COMPUTE duplicate = x1.\n\
             FACTOR VARIABLES=x1 duplicate x3 /PRINT=FSCORE \
             /CRITERIA=FACTORS(3) /ROTATION={rotation}."
            ),
        );
        assert!(
            !tables
                .iter()
                .any(|t| t.title == "Component Score Coefficient Matrix"),
            "{rotation}"
        );
        assert!(
            engine
                .warnings()
                .iter()
                .any(|w| w.contains("score coefficients cannot be computed")),
            "{rotation}"
        );
    }
}

#[test]
fn covariance_needs_a_method_that_works_on_covariances() {
    for method in ["ML", "GLS", "ULS", "ALPHA"] {
        let (commands, errors) = parse(&format!(
            "{SCALES}FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /EXTRACTION={method}."
        ));
        assert!(errors.is_empty(), "{errors:?}");
        let mut engine = Engine::default();
        let mut failure = None;
        for c in &commands {
            if let Err(e) = engine.execute(&c.command) {
                failure = Some(e.to_string());
            }
        }
        let message = failure.unwrap_or_else(|| panic!("{method} ran"));
        assert!(
            message.contains("METHOD=COVARIANCE works with PC, PAF and IMAGE"),
            "{message}"
        );
    }
    // a correlation matrix with no standard deviations has no covariances
    let matrix = "DATA LIST LIST /ROWTYPE_ (A8) VARNAME_ (A8) a b.\nBEGIN DATA.\nN '' 30 30\n\
                  CORR a 1 0.4\nCORR b 0.4 1\nEND DATA.\n";
    let (commands, errors) = parse(&format!(
        "{matrix}FACTOR MATRIX=IN(COR=*) /METHOD=COVARIANCE."
    ));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut message = String::new();
    for c in &commands {
        if let Err(e) = engine.execute(&c.command) {
            message = e.to_string();
        }
    }
    assert!(message.contains("standard deviations"), "{message}");
}

// ---- MATRIX=OUT ----

fn texts_of(engine: &Engine, name: &str) -> Vec<String> {
    let data = engine.dataset().expect("data");
    match data.variable(name).expect("variable").values() {
        Values::String(v) => (0..data.case_count())
            .map(|k| v.get(k).trim().to_string())
            .collect(),
        Values::Numeric(_) => panic!("{name} is numeric"),
    }
}

fn numbers_of(engine: &Engine, name: &str) -> Vec<f64> {
    let data = engine.dataset().expect("data");
    match data.variable(name).expect("variable").values() {
        Values::Numeric(v) => (0..data.case_count())
            .map(|k| v.get(k).unwrap_or(f64::NAN))
            .collect(),
        Values::String(_) => panic!("{name} is a string"),
    }
}

#[test]
fn matrix_out_cor_holds_the_means_deviations_counts_and_correlations() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        &format!(
            "{SCALES}FACTOR VARIABLES=x1 TO x5 /MATRIX=OUT(COR=*) /CRITERIA=FACTORS(2) /ROTATION=NOROTATE."
        ),
    );
    // the analysis is shown as usual
    assert!(tables.iter().any(|t| t.title == "Communalities"));
    // the active dataset is now the matrix: records MEAN, STDDEV, N and the correlations
    let kinds = texts_of(&engine, "ROWTYPE_");
    assert_eq!(
        kinds,
        [
            "MEAN", "STDDEV", "N", "CORR", "CORR", "CORR", "CORR", "CORR"
        ]
    );
    let names = texts_of(&engine, "VARNAME_");
    assert_eq!(&names[3..], ["x1", "x2", "x3", "x4", "x5"]);
    // R: colMeans, sd and cor of the 40 cases
    check(
        &[numbers_of(&engine, "x1")[0], numbers_of(&engine, "x5")[0]],
        &[0.2350, 6.85],
        1e-4,
        "means",
    );
    check(
        &[numbers_of(&engine, "x3")[1], numbers_of(&engine, "x5")[1]],
        &[11.3904762287601, 27.6586797245017],
        1e-4,
        "deviations",
    );
    assert_eq!(numbers_of(&engine, "x4")[2], 40.0);
    let x1 = numbers_of(&engine, "x1");
    check(
        &x1[3..],
        &[
            1.0,
            0.604063690101853,
            0.205333424704745,
            -0.003350437776528,
            0.228804358095609,
        ],
        1e-4,
        "correlations of x1",
    );
}

#[test]
fn matrix_out_cov_holds_the_covariances_and_reads_back_as_the_same_analysis() {
    let mut engine = Engine::default();
    let direct = run_on(
        &mut engine,
        &format!(
            "{SCALES}FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /MATRIX=OUT(COV=*) /CRITERIA=FACTORS(2) /ROTATION=NOROTATE."
        ),
    );
    let kinds = texts_of(&engine, "ROWTYPE_");
    assert_eq!(kinds[..3], ["MEAN", "STDDEV", "N"]);
    assert!(kinds[3..].iter().all(|k| k == "COV"));
    let x1 = numbers_of(&engine, "x1");
    check(
        &x1[3..],
        &[
            0.971051282051282,
            1.617474358974359,
            2.304_743_589_743_59,
            -0.001520512820513,
            6.236153846153846,
        ],
        1e-4,
        "covariances of x1",
    );
    // the written matrix, read back, is the same covariance analysis
    let back = run_on(
        &mut engine,
        "FACTOR MATRIX=IN(COV=*) /METHOD=COVARIANCE /CRITERIA=FACTORS(2) /ROTATION=NOROTATE.",
    );
    let (a, b) = (
        find(&direct, "Component Matrix"),
        find(&back, "Component Matrix"),
    );
    for name in ["x1", "x2", "x3", "x4", "x5"] {
        check(
            &row(b, name),
            &row(a, name),
            1e-3,
            "loadings after the round trip",
        );
    }
}

#[test]
fn matrix_out_goes_to_a_file_and_leaves_the_data() {
    let path = std::env::temp_dir().join("statscraft_factor_matrix_out_test.sav");
    let _ = std::fs::remove_file(&path);
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!(
            "{SCALES}FACTOR VARIABLES=x1 TO x5 /MATRIX=OUT(COR='{}') /CRITERIA=FACTORS(1).",
            path.display().to_string().replace('\\', "/")
        ),
    );
    // the data stay active; the file holds the matrix
    assert!(engine.dataset().unwrap().variable("ROWTYPE_").is_err());
    assert!(path.exists());
    let back = run_on(
        &mut engine,
        &format!(
            "GET FILE='{}'.\nFACTOR MATRIX=IN(COR=*) /CRITERIA=FACTORS(1) /ROTATION=NOROTATE.",
            path.display().to_string().replace('\\', "/")
        ),
    );
    assert!(back.iter().any(|t| t.title == "Component Matrix"));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn matrix_out_cov_needs_the_deviations_of_a_correlation_matrix() {
    let matrix = "DATA LIST LIST /ROWTYPE_ (A8) VARNAME_ (A8) a b.\nBEGIN DATA.\nN '' 30 30\n\
                  CORR a 1 0.4\nCORR b 0.4 1\nEND DATA.\n";
    let (commands, errors) = parse(&format!("{matrix}FACTOR MATRIX=IN(COR=*) OUT(COV=*)."));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut message = String::new();
    for c in &commands {
        if let Err(e) = engine.execute(&c.command) {
            message = e.to_string();
        }
    }
    assert!(message.contains("standard deviations"), "{message}");
}

#[test]
fn matrix_out_fac_writes_one_factor_record_per_factor() {
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!(
            "{SCALES}FACTOR VARIABLES=x1 TO x5 /MATRIX=OUT(FAC=*) /CRITERIA=FACTORS(2) /ROTATION=NOROTATE."
        ),
    );
    let names: Vec<String> = engine
        .dataset()
        .unwrap()
        .variable_names()
        .map(str::to_string)
        .collect();
    assert_eq!(names, ["ROWTYPE_", "FACTOR_", "x1", "x2", "x3", "x4", "x5"]);
    assert_eq!(texts_of(&engine, "ROWTYPE_"), ["FACTOR", "FACTOR"]);
    assert_eq!(numbers_of(&engine, "FACTOR_"), [1.0, 2.0]);
    // R: the first two eigenvectors of cor(X) times the root of the eigenvalues
    let want = [
        [0.6328070103205, -0.6337088233055],
        [0.6860881801322, -0.5534307221682],
        [0.6547785269219, 0.3141657024602],
        [0.5443975094509, 0.6477011229140],
        [0.7293499007164, 0.3049315954161],
    ];
    for (i, name) in ["x1", "x2", "x3", "x4", "x5"].iter().enumerate() {
        // a record is a factor: its values are the loadings of the variable on factors 1, 2
        check(&numbers_of(&engine, name), &want[i], 1e-9, "loadings");
    }
}

#[test]
fn matrix_out_fac_of_a_covariance_analysis_is_rescaled_and_follows_the_rotation() {
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!(
            "{SCALES}FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /MATRIX=OUT(FAC=*) /CRITERIA=FACTORS(2) /ROTATION=NOROTATE."
        ),
    );
    // R: the eigenvectors of cov(X) times the root of the eigenvalues, over the deviations
    let want = [
        [0.2386359270444, 0.11986769014908],
        [0.2975210797211, 0.10037956122307],
        [0.4260318476941, 0.90467648711597],
        [0.4560298532110, 0.18645938638711],
        [0.9978262369870, -0.06585794443665],
    ];
    for (i, name) in ["x1", "x2", "x3", "x4", "x5"].iter().enumerate() {
        check(
            &numbers_of(&engine, name),
            &want[i],
            1e-9,
            "rescaled loadings",
        );
    }
    // with a rotation the file holds the rotated loadings
    let mut rotated = Engine::default();
    let tables = run_on(
        &mut rotated,
        &format!(
            "{SCALES}FACTOR VARIABLES=x1 TO x5 /MATRIX=OUT(FAC=*) /CRITERIA=FACTORS(2) /ROTATION=VARIMAX."
        ),
    );
    let shown = find(&tables, "Rotated Component Matrix");
    for name in ["x1", "x3", "x5"] {
        check(
            &numbers_of(&rotated, name),
            &row(shown, name),
            1e-9,
            "rotated loadings",
        );
    }
}

#[test]
fn matrix_out_fsc_holds_the_means_deviations_and_score_coefficients() {
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!(
            "{SCALES}FACTOR VARIABLES=x1 TO x5 /MATRIX=OUT(FSC=*) /CRITERIA=FACTORS(2) /ROTATION=NOROTATE."
        ),
    );
    assert_eq!(
        texts_of(&engine, "ROWTYPE_"),
        ["MEAN", "STDDEV", "FSCOEF", "FSCOEF"]
    );
    assert_eq!(texts_of(&engine, "VARNAME_"), ["", "", "FAC1", "FAC2"]);
    check(
        &[numbers_of(&engine, "x1")[0], numbers_of(&engine, "x5")[1]],
        &[0.2350, 27.6586797245017],
        1e-9,
        "mean and deviation",
    );
    // R: the loadings over the eigenvalues, the regression coefficients of the components
    let want = [
        [0.2973414574571, -0.4804199922330],
        [0.3223770535053, -0.4195604881414],
        [0.3076653676893, 0.2381716630495],
        [0.2557998667148, 0.4910276723253],
        [0.3427047408425, 0.2311712087853],
    ];
    for (i, name) in ["x1", "x2", "x3", "x4", "x5"].iter().enumerate() {
        let column = numbers_of(&engine, name);
        check(&column[2..], &want[i], 1e-9, "score coefficients");
    }
}

#[test]
fn matrix_out_fsc_of_a_covariance_analysis_is_for_the_centered_variables() {
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!(
            "{SCALES}FACTOR VARIABLES=x1 TO x5 /METHOD=COVARIANCE /MATRIX=OUT(FSC=*) /CRITERIA=FACTORS(2) /ROTATION=NOROTATE."
        ),
    );
    // no STDDEV record: the coefficients are those of the centered variables
    assert_eq!(texts_of(&engine, "ROWTYPE_"), ["MEAN", "FSCOEF", "FSCOEF"]);
    // R: L (L'L)^-1 with the raw loadings L of cov(X)
    let want = [
        [0.0002991880755408, 0.0010777317116640],
        [0.0010285814816017, 0.0024886643452523],
        [0.0061740667000850, 0.0940205153657418],
        [0.0002672071591488, 0.0007835002505249],
        [0.0351134687198706, -0.0166198484436986],
    ];
    for (i, name) in ["x1", "x2", "x3", "x4", "x5"].iter().enumerate() {
        let column = numbers_of(&engine, name);
        check(&column[1..], &want[i], 1e-8, "centered score coefficients");
    }
}

// ---- MATRIX=IN(FAC) ----

#[test]
fn matrix_in_fac_rotates_the_loadings_of_a_previous_run() {
    // the loadings of the data run, unrotated, written as a factor-loading matrix
    let mut engine = Engine::default();
    let direct = run_on(
        &mut engine,
        &format!(
            "{SCALES}FACTOR VARIABLES=x1 TO x5 /CRITERIA=FACTORS(2) /ROTATION=VARIMAX.\n\
             FACTOR VARIABLES=x1 TO x5 /CRITERIA=FACTORS(2) /ROTATION=NOROTATE /MATRIX=OUT(FAC=*)."
        ),
    );
    let read = run_on(
        &mut engine,
        "FACTOR MATRIX=IN(FAC=*) /ROTATION=VARIMAX /PRINT=EXTRACTION ROTATION.",
    );
    // the loadings as read, the rotation of them, and what they account for
    let (a, b) = (
        find(&direct, "Rotated Component Matrix"),
        find(&read, "Rotated Factor Matrix"),
    );
    for name in ["x1", "x2", "x3", "x4", "x5"] {
        check(&row(b, name), &row(a, name), 1e-9, "rotated loadings");
    }
    let (a, b) = (
        find(&direct, "Component Transformation Matrix"),
        find(&read, "Factor Transformation Matrix"),
    );
    check(&row(b, "1"), &row(a, "1"), 1e-9, "transformation");
    let h = find(&read, "Communalities");
    let want = find(&direct, "Communalities");
    for name in ["x1", "x3", "x5"] {
        check(&row(h, name), &row(want, name)[1..], 1e-9, "communalities");
    }
    let v = find(&read, "Total Variance Explained");
    assert_eq!(v.columns.len(), 1 + 6);
}

#[test]
fn matrix_in_fac_rotates_obliquely_too() {
    let mut engine = Engine::default();
    let direct = run_on(
        &mut engine,
        &format!(
            "{SCALES}FACTOR VARIABLES=x1 TO x5 /CRITERIA=FACTORS(2) /ROTATION=OBLIMIN(0).\n\
             FACTOR VARIABLES=x1 TO x5 /CRITERIA=FACTORS(2) /ROTATION=NOROTATE /MATRIX=OUT(FAC=*)."
        ),
    );
    let read = run_on(&mut engine, "FACTOR MATRIX=IN(FAC=*) /ROTATION=OBLIMIN(0).");
    let (a, b) = (
        find(&direct, "Pattern Matrix"),
        find(&read, "Pattern Matrix"),
    );
    for name in ["x1", "x3", "x5"] {
        check(&row(b, name), &row(a, name), 1e-9, "pattern");
    }
    let (a, b) = (
        find(&direct, "Component Correlation Matrix"),
        find(&read, "Factor Correlation Matrix"),
    );
    check(&row(b, "1"), &row(a, "1"), 1e-9, "factor correlations");
}

#[test]
fn matrix_in_fac_refuses_what_a_loading_matrix_cannot_give() {
    let run_error = |source: &str| -> String {
        let (commands, errors) = parse(source);
        assert!(errors.is_empty(), "{errors:?}");
        let mut engine = Engine::default();
        let mut message = String::new();
        for c in &commands {
            if let Err(e) = engine.execute(&c.command) {
                message = e.to_string();
            }
        }
        message
    };
    let loadings = "DATA LIST LIST /ROWTYPE_ (A8) FACTOR_ a b c.\nBEGIN DATA.\n\
                    FACTOR 1 0.7 0.6 0.5\nFACTOR 2 0.1 -0.3 0.4\nEND DATA.\n";
    assert!(
        run_error(&format!("{loadings}FACTOR MATRIX=IN(FAC=*) /ANALYSIS=a b."))
            .contains("cannot pick variables")
    );
    let other =
        "DATA LIST LIST /ROWTYPE_ (A8) FACTOR_ a b.\nBEGIN DATA.\nCORR 1 1 0.3\nEND DATA.\n";
    assert!(run_error(&format!("{other}FACTOR MATRIX=IN(FAC=*).")).contains("no FACTOR records"));
    assert!(
        run_error("DATA LIST FREE /a b.\nBEGIN DATA.\n1 2\nEND DATA.\nFACTOR MATRIX=IN(FAC=*).")
            .contains("ROWTYPE_")
    );
}

#[test]
fn quick_cluster_of_a_hundred_thousand_cases_does_not_take_quadratic_time() {
    // 100,000 cases in three groups, one case in ten without a value: counting the cases left
    // out by looking each up in the list of the cases used took 58 seconds at 100,000 cases and
    // never ended at a million. The data are built as columns (no text to parse) and there is
    // no clock: the quadratic version does not end, so the test does not either.
    let (mut a, mut b) = (Vec::new(), Vec::new());
    for i in 0..100_000u32 {
        let (g, noise) = (i % 3, f64::from(i % 17) / 17.0);
        a.push(Some(f64::from(g) * 4.0 + noise));
        b.push((i % 10 != 0).then(|| f64::from(g) * 5.0 + noise));
    }
    let mut data = statscraft_data::Dataset::new(a.len());
    data.set_numeric_values("a", a).unwrap();
    data.set_numeric_values("b", b).unwrap();
    let tables = run_on(
        &mut Engine::with_dataset(Some(data)),
        "QUICK CLUSTER a b /CRITERIA=CLUSTER(3) MXITER(10).",
    );
    let t = find(&tables, "Number of Cases in each Cluster");
    let text = |r: usize| match &t.rows[r][t.row_headers.max(1)] {
        Cell::Number(n) => *n,
        other => panic!("{other:?}"),
    };
    // 90,000 cases used, the 10,000 without b are counted as missing
    let missing = t
        .rows
        .iter()
        .find(|r| matches!(&r[0], Cell::Text(x) if x == "Missing"))
        .map(|r| {
            r.iter().find_map(|c| {
                if let Cell::Number(n) = c {
                    Some(*n)
                } else {
                    None
                }
            })
        });
    assert_eq!(missing, Some(Some(10_000.0)), "{:?}", t.rows);
    assert!(text(0) > 0.0);
}
