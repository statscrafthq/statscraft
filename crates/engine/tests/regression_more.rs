//! PROBIT, CURVEFIT and WLS on invented data. The expected numbers come from an independent
//! general statistics package: binomial models with probit and logit links (standard errors
//! from a numerical Hessian of the log-likelihood, fiducial limits by solving Fieller's
//! quadratic directly), least squares on each curve's linear form, and weighted least squares
//! with the log-likelihood computed by hand.

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

/// Insects of two strains given five doses of a spray: how many were exposed and how many
/// were knocked down.
const SPRAY: &str = "DATA LIST LIST /strain dose exposed down (4F4).
BEGIN DATA
1 2 40 4
1 4 42 9
1 8 38 17
1 16 41 28
1 32 39 35
2 2 44 2
2 4 40 5
2 8 43 12
2 16 39 20
2 32 42 33
END DATA.
VALUE LABELS strain 1 'field' 2 'lab'.
";

/// Seeds soaked at six strengths of a growth agent and an untreated batch (strength 0) that
/// sprouts on its own.
const SEEDS: &str = "DATA LIST LIST /strength sown sprouted (3F4).
BEGIN DATA
0 50 6
1 48 7
2 50 9
4 49 14
8 51 24
16 50 37
32 48 45
END DATA.
";

/// Twelve monthly readings of a growing quantity, with an independent x and case weights.
const SERIES: &str = "DATA LIST LIST /y x w (3F6.2).
BEGIN DATA
3.1 1.5 1
3.9 2.0 2
4.6 2.2 1
5.8 3.1 3
7.2 3.5 1
8.1 4.4 2
10.3 5.0 2
12.2 5.2 1
14.9 6.3 1
17.6 7.1 3
21.4 7.7 2
25.8 8.4 1
END DATA.
";

/// Shop running costs, floor area and staff; the spread of the costs grows with the area.
const SHOPS: &str = "DATA LIST LIST /cost area staff (3F6.2).
BEGIN DATA
12.1 1.2 2
15.8 1.5 3
14.2 1.8 2
19.9 2.1 4
22.5 2.4 3
21.0 2.9 5
30.2 3.3 4
26.1 3.6 6
35.7 4.0 5
41.9 4.4 7
33.0 4.9 6
49.8 5.3 8
44.1 5.8 7
61.5 6.2 9
52.3 6.9 8
END DATA.
";

struct Run {
    tables: Vec<Table>,
    warnings: Vec<String>,
    engine: Engine,
}

fn run(data: &str, source: &str) -> Run {
    let (commands, errors) = parse(&format!("{data}{source}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables = engine
            .execute(&command.command)
            .unwrap_or_else(|e| panic!("line {}: {e}", command.first_line));
    }
    let warnings = engine.warnings().to_vec();
    Run {
        tables,
        warnings,
        engine,
    }
}

fn error(data: &str, source: &str) -> String {
    let (commands, errors) = parse(&format!("{data}{source}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in &commands {
        if let Err(e) = engine.execute(&command.command) {
            return e.to_string();
        }
    }
    panic!("no error")
}

/// The `nth` table (from 0) with this title.
fn find<'a>(tables: &'a [Table], title: &str, nth: usize) -> &'a Table {
    tables
        .iter()
        .filter(|t| t.title == title)
        .nth(nth)
        .unwrap_or_else(|| {
            panic!(
                "no table {title} #{nth}: {:?}",
                tables.iter().map(|t| &t.title).collect::<Vec<_>>()
            )
        })
}

fn num(cell: &Cell) -> f64 {
    match cell {
        Cell::Number(v) => *v,
        other => panic!("not a number: {other:?}"),
    }
}

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance * expected.abs().max(1.0),
        "{actual} vs {expected}"
    );
}

/// The row whose first cells are these texts.
fn row<'a>(table: &'a Table, heads: &[&str]) -> &'a [Cell] {
    table
        .rows
        .iter()
        .find(|r| {
            heads
                .iter()
                .zip(r.iter())
                .all(|(h, c)| matches!(c, Cell::Text(t) if t == h))
        })
        .unwrap_or_else(|| panic!("no row {heads:?} in {}: {:?}", table.title, table.rows))
}

fn values(run: &Run, name: &str) -> Vec<Option<f64>> {
    let data = run.engine.dataset().expect("data");
    data.variable(name)
        .unwrap()
        .numeric()
        .unwrap()
        .iter()
        .collect()
}

#[test]
fn probit_two_strains_both_links() {
    let r = run(
        SPRAY,
        "PROBIT down OF exposed BY strain(1,2) WITH dose /MODEL=BOTH /PRINT=ALL.",
    );
    // logit first, then probit
    let expected = [
        // slope, intercepts, their standard errors (observed information), Pearson chi-square
        (
            3.56516972993,
            [-3.41460862702, -4.15452445924],
            [0.355403335390152, 0.375523152124944, 0.416567034227628],
            0.514013191371,
        ),
        (
            2.09655996831,
            [-2.00214601763, -2.43111401164],
            [0.191525606512551, 0.203561113363678, 0.220692126235744],
            0.767753497432,
        ),
    ];
    for (i, (slope, intercepts, ses, chi)) in expected.iter().enumerate() {
        let t = find(&r.tables, "Parameter Estimates", i);
        let dose = row(t, &["dose"]);
        close(num(&dose[1]), *slope, 1e-6);
        close(num(&dose[2]), ses[0], 1e-8);
        for (g, label) in ["field", "lab"].iter().enumerate() {
            let a = row(t, &[&format!("Intercept, strain = {label}")]);
            close(num(&a[1]), intercepts[g], 1e-6);
            close(num(&a[2]), ses[g + 1], 1e-8);
        }
        let tests = find(&r.tables, "Chi-Square Tests", i);
        let pearson = row(tests, &["Pearson Goodness-of-Fit Test"]);
        close(num(&pearson[1]), *chi, 1e-6);
        assert_eq!(num(&pearson[2]), 7.0);
    }
    assert!(
        find(&r.tables, "Parameter Estimates", 0)
            .caption
            .as_deref()
            .unwrap()
            .starts_with("LOGIT")
    );
    // probit: observed and expected responses
    let cells = find(&r.tables, "Cell Counts and Residuals", 1);
    close(num(&cells.rows[0][5]), 3.40738328602, 1e-6);
    close(num(&cells.rows[9][6]), 0.843636644055, 1e-5);
    close(num(&cells.rows[3][7]), 0.6992914496132, 1e-6);
    // fiducial limits (doses and log doses) for p = 0.1, 0.5 and 0.9 of each strain
    let limits = find(&r.tables, "Confidence Limits", 1);
    let probit_limits = [
        (
            "field",
            0.10,
            [2.2064964807, 1.5157702671, 2.9412108090],
            [0.3437032391, 0.1806333838, 0.4685261533],
        ),
        (
            "field",
            0.50,
            [9.0150306411, 7.2340650060, 11.2926216901],
            [0.9549672072, 0.8593824071, 1.0527947792],
        ),
        (
            "lab",
            0.90,
            [58.9979355624, 42.2504486935, 92.3863500067],
            [1.7708368152, 1.6258313255, 1.9656078094],
        ),
    ];
    for (group, rate, dose, log) in probit_limits {
        let line = limits
            .rows
            .iter()
            .find(|l| {
                matches!(&l[0], Cell::Text(t) if t == group) && (num(&l[1]) - rate).abs() < 1e-9
            })
            .unwrap();
        for k in 0..3 {
            close(num(&line[2 + k]), dose[k], 1e-5);
            close(num(&line[5 + k]), log[k], 1e-5);
        }
    }
    assert_eq!(limits.rows.len(), 70);
    let logit = find(&r.tables, "Confidence Limits", 0);
    let line = logit
        .rows
        .iter()
        .find(|l| matches!(&l[0], Cell::Text(t) if t == "lab") && (num(&l[1]) - 0.1).abs() < 1e-9)
        .unwrap();
    close(num(&line[2]), 3.5400230246, 1e-5);
    close(num(&line[3]), 2.4261238019, 1e-5);
    close(num(&line[4]), 4.7040700370, 1e-5);
    // relative median potency of field against lab
    for (i, (est, lo, hi)) in [
        (0.6200973251, 0.4452118798, 0.8509496486),
        (0.6243014736, 0.4499290026, 0.8523377264),
    ]
    .iter()
    .enumerate()
    {
        let rmp = &find(&r.tables, "Relative Median Potency Estimates", i).rows[0];
        close(num(&rmp[2]), *est, 1e-5);
        close(num(&rmp[3]), *lo, 1e-5);
        close(num(&rmp[4]), *hi, 1e-5);
    }
    // parallelism
    let tests = find(&r.tables, "Chi-Square Tests", 1);
    let par = row(tests, &["Parallelism Test"]);
    close(num(&par[1]), 0.00798093128742, 1e-4);
    assert_eq!(num(&par[2]), 1.0);
    close(num(&par[3]), 0.928814838354, 1e-4);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

/// With no response at all, or every subject responding, there is no curve to fit.
#[test]
fn probit_without_variation_in_the_responses() {
    let none = error(
        SPRAY,
        "COMPUTE zero = 0.\nPROBIT zero OF exposed WITH dose.",
    );
    assert!(none.contains("none of the subjects responded"), "{none}");
    let all = error(SPRAY, "PROBIT exposed OF exposed WITH dose.");
    assert!(all.contains("all of the subjects responded"), "{all}");
}

#[test]
fn probit_heterogeneity_factor_and_print_none() {
    let r = run(
        SPRAY,
        "PROBIT down OF exposed BY strain(1,2) WITH dose /CRITERIA=P(1) /PRINT=CI.",
    );
    let limits = find(&r.tables, "Confidence Limits", 0);
    assert!(limits.caption.as_deref().unwrap().contains("heterogeneity"));
    for (rate, log) in [
        (0.1, [0.3437032391, 0.2844270644, 0.3970388687]),
        (0.9, [1.5662311753, 1.5095630328, 1.6295365610]),
    ] {
        let line = limits
            .rows
            .iter()
            .find(|l| {
                matches!(&l[0], Cell::Text(t) if t == "field") && (num(&l[1]) - rate).abs() < 1e-9
            })
            .unwrap();
        for k in 0..3 {
            close(num(&line[5 + k]), log[k], 1e-5);
        }
    }
    assert!(
        !r.tables
            .iter()
            .any(|t| t.title == "Cell Counts and Residuals")
    );
    let r = run(
        SPRAY,
        "PROBIT down OF exposed WITH dose /PRINT=NONE /LOG=NONE.",
    );
    let titles: Vec<&str> = r.tables.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Data Information",
            "Convergence Information",
            "Parameter Estimates",
            "Covariances and Correlations of Parameter Estimates",
            "Chi-Square Tests"
        ]
    );
}

#[test]
fn probit_natural_response() {
    // estimated: the control batch only starts the rate; it stays out of the fit under the log.
    // Newton's method on the analytic score and observed information to a score below 1e-13
    // (lab/oracles/og2-regression-more/oracle.R); the earlier constants came from a numerical
    // Hessian a little away from the optimum and were off by up to 3.3e-5.
    let expected = [
        (
            "PROBIT",
            [-2.7469121304551, 2.73487508675867, 0.152601905476687],
            [0.631093219697722, 0.519832184301655, 0.0465892858851789],
            0.266630869859559,
        ),
        (
            "LOGIT",
            [-4.59764148870796, 4.59116778507332, 0.146489511558339],
            [1.1537508969025, 0.963278185065114, 0.0491959667340933],
            0.396002514574311,
        ),
    ];
    for (model, est, se, chi) in expected {
        let r = run(
            SEEDS,
            &format!("PROBIT sprouted OF sown WITH strength /MODEL={model} /NATRES."),
        );
        let t = find(&r.tables, "Parameter Estimates", 0);
        close(num(&row(t, &["Intercept"])[1]), est[0], 1e-8);
        close(num(&row(t, &["strength"])[1]), est[1], 1e-8);
        close(num(&row(t, &["Intercept"])[2]), se[0], 1e-8);
        close(num(&row(t, &["strength"])[2]), se[1], 1e-8);
        let natural = &find(&r.tables, "Natural Response Rate", 0).rows[0];
        close(num(&natural[1]), est[2], 1e-8);
        close(num(&natural[2]), se[2], 1e-8);
        let tests = find(&r.tables, "Chi-Square Tests", 0);
        close(num(&tests.rows[0][1]), chi, 1e-8);
        assert_eq!(num(&tests.rows[0][2]), 3.0);
        let info = find(&r.tables, "Data Information", 0);
        assert_eq!(num(&row(info, &["Valid cases"])[1]), 6.0);
        assert_eq!(num(&row(info, &["Control group"])[1]), 1.0);
        let cov = find(
            &r.tables,
            "Covariances and Correlations of Parameter Estimates",
            0,
        );
        assert_eq!(cov.rows.len(), 3);
    }
    // fixed at 0.1
    let r = run(SEEDS, "PROBIT sprouted OF sown WITH strength /NATRES=0.1.");
    let t = find(&r.tables, "Parameter Estimates", 0);
    close(num(&row(t, &["Intercept"])[1]), -2.24128805652842, 1e-8);
    close(num(&row(t, &["strength"])[1]), 2.35586640062613, 1e-8);
    close(num(&row(t, &["strength"])[2]), 0.343622639379868, 1e-8);
    let tests = find(&r.tables, "Chi-Square Tests", 0);
    close(num(&tests.rows[0][1]), 1.48035150124598, 1e-8);
    assert_eq!(num(&tests.rows[0][2]), 4.0);
}

#[test]
fn probit_errors_and_weights() {
    let bad = "DATA LIST LIST /dose n r (3F4).\nBEGIN DATA\n1 10 3\n2 10 12\n4 10 8\nEND DATA.\n";
    assert!(error(bad, "PROBIT r OF n WITH dose.").contains("responses"));
    // a case weight of 2 is the same as doubling both counts
    let doubled = SPRAY.replace("1 8 38 17", "1 8 76 34");
    let weighted = format!("{SPRAY}COMPUTE w = 1 + (strain = 1 AND dose = 8).\nWEIGHT BY w.\n");
    let a = run(
        &weighted,
        "PROBIT down OF exposed BY strain(1,2) WITH dose /PRINT=NONE.",
    );
    let b = run(
        &doubled,
        "PROBIT down OF exposed BY strain(1,2) WITH dose /PRINT=NONE.",
    );
    let (ta, tb) = (
        find(&a.tables, "Parameter Estimates", 0),
        find(&b.tables, "Parameter Estimates", 0),
    );
    for k in 0..3 {
        close(num(&ta.rows[k][1]), num(&tb.rows[k][1]), 1e-9);
    }
    // a level whose doses are all equal cannot be fitted alone: no parallelism test, a warning
    let flat = SPRAY
        .replace("2 2 44 2", "2 8 44 9")
        .replace("2 4 40 5", "2 8 40 11")
        .replace("2 16 39 20", "2 8 39 10")
        .replace("2 32 42 33", "2 8 42 12");
    let r = run(
        &flat,
        "PROBIT down OF exposed BY strain(1,2) WITH dose /PRINT=PARALL.",
    );
    let tests = find(&r.tables, "Chi-Square Tests", 0);
    assert_eq!(tests.rows.len(), 1);
    assert!(
        r.warnings.iter().any(|w| w.contains("parallelism")),
        "{:?}",
        r.warnings
    );
    // a range below 0 keeps its levels apart
    let shifted = format!("{SPRAY}COMPUTE strain = strain - 2.\n");
    let r = run(
        &shifted,
        "PROBIT down OF exposed BY strain(-1,0) WITH dose /PRINT=NONE.",
    );
    let t = find(&r.tables, "Parameter Estimates", 0);
    close(
        num(&row(t, &["Intercept, strain = -1"])[1]),
        -2.00214601763,
        1e-6,
    );
    close(
        num(&row(t, &["Intercept, strain = 0"])[1]),
        -2.43111401164,
        1e-6,
    );
}

#[test]
fn curvefit_every_model_of_a_series() {
    let r = run(SERIES, "CURVEFIT y /MODEL=ALL /PLOT=NONE.");
    let t = find(&r.tables, "Model Summary and Parameter Estimates", 0);
    // R square, F, df2, constant, b1, b2, b3 (the multiplicative ones as exp)
    let e = |v: f64| v.exp();
    // b2 and b3 are NaN where the model has none
    let n = f64::NAN;
    let expected: [(&str, [f64; 7]); 11] = [
        (
            "Linear",
            [
                0.930858188456,
                134.6302863160,
                10.0,
                -1.50606060606,
                1.96118881119,
                n,
                n,
            ],
        ),
        (
            "Logarithmic",
            [
                0.709050237246,
                24.3701947214,
                10.0,
                -2.35808428986,
                8.16507030100,
                n,
                n,
            ],
        ),
        (
            "Inverse",
            [
                0.407797355166,
                6.8861116836,
                10.0,
                15.8387526727,
                -17.7767601987,
                n,
                n,
            ],
        ),
        (
            "Quadratic",
            [
                0.997104491603,
                1549.6312210688,
                9.0,
                3.688636363636,
                -0.265109890110,
                0.171253746254,
                n,
            ],
        ),
        (
            "Cubic",
            [
                0.999519017000,
                5541.5348300095,
                8.0,
                2.1737373737374,
                0.9057461057461,
                -0.0451603951604,
                0.0110981610982,
            ],
        ),
        (
            "Compound",
            [
                0.998868173040,
                8825.2728399112,
                10.0,
                e(0.973164564357),
                e(0.190780366372),
                n,
                n,
            ],
        ),
        (
            "Power",
            [
                0.906097700828,
                96.4936650987,
                10.0,
                e(0.769520472451),
                0.866783997523,
                n,
                n,
            ],
        ),
        (
            "S",
            [
                0.630321974689,
                17.0505664803,
                10.0,
                2.74995177668,
                -2.07545624153,
                n,
                n,
            ],
        ),
        (
            "Growth",
            [
                0.998868173040,
                8825.2728399112,
                10.0,
                0.973164564357,
                0.190780366372,
                n,
                n,
            ],
        ),
        (
            "Exponential",
            [
                0.998868173040,
                8825.2728399112,
                10.0,
                e(0.973164564357),
                0.190780366372,
                n,
                n,
            ],
        ),
        (
            "Logistic",
            [
                0.998868173040,
                8825.2728399112,
                10.0,
                e(-0.973164564357),
                e(-0.190780366372),
                n,
                n,
            ],
        ),
    ];
    assert_eq!(t.rows.len(), 11);
    for (name, [r2, f, df2, b0, b1, b2, b3]) in expected {
        let line = row(t, &[name]);
        close(num(&line[1]), r2, 1e-9);
        close(num(&line[2]), f, 1e-7);
        assert_eq!(num(&line[4]), df2);
        close(num(&line[6]), b0, 1e-8);
        close(num(&line[7]), b1, 1e-8);
        for (at, b) in [(8, b2), (9, b3)] {
            match b.is_nan() {
                true => assert_eq!(line[at], Cell::Empty),
                false => close(num(&line[at]), b, 1e-8),
            }
        }
    }
    assert!(t.caption.as_deref().unwrap().contains("case sequence"));
}

#[test]
fn curvefit_shifted_constants_preserve_tests_and_predictions() {
    // R lm on the predictor minus its first value, then move the intercept back.
    let r = run(
        "DATA LIST FREE /x y.
BEGIN DATA
1.32 4.498  2.33 6.163  1.13 2.969  1.72 3.915  3.68 7.497  2.03 5.404  3.36 6.928  1.43 3.647
3.77 8.951  3.01 6.045  2.91 6.922  3.22 6.736  2.95 6.681  1.64 4.774  3.86 7.931  3.29 6.327
1.4 3.426  3.5 7.631  3.16 7.341  1.23 3.957  2.49 4.905  2.75 6.222  1.46 4.184  2.59 6.266
2.89 5.707  2.76 6.878  3.21 6.11  2.85 6.158  3.6 6.77  3.89 7.641  2.72 6.806  2.94 6.554
3.76 8.207  2.1 5.849  1.08 2.28  1.09 3.258  3.59 7.158  1.95 4.775  3.42 7.285  3.47 6.678
END DATA.
COMPUTE xm = x + 1E6.
",
        "CURVEFIT y WITH xm /MODEL=COMPOUND POWER EXPONENTIAL LGSTIC /PRINT=ANOVA /PLOT=NONE /SAVE=PRED CIN.",
    );
    let summary = find(&r.tables, "Model Summary and Parameter Estimates", 0);
    let b = 0.3175898261966_f64;
    let expected = [
        ("Compound", b.exp(), "-317588.925", "underflow"),
        ("Power", 317590.6313029, "-4387675.8", "underflow"),
        ("Exponential", b, "-317588.925", "underflow"),
        ("Logistic", (-b).exp(), "317588.925", "overflow"),
    ];
    for (i, (model, slope, log, loss)) in expected.into_iter().enumerate() {
        let line = row(summary, &[model]);
        assert_eq!(line[6], Cell::Empty, "{model}");
        close(num(&line[7]), slope, 1e-9);
        let coefficients = find(&r.tables, "Coefficients", i);
        let constant = row(coefficients, &["(Constant)"]);
        assert_eq!(constant[1..3], [Cell::Empty, Cell::Empty]);
        let (t, p, fit) = match model {
            "Power" => (-14.3563616902, 6.2500341117e-17, 3.7449617984),
            "Logistic" => (14.3562816528, 6.2511572846e-17, 3.7449622055),
            _ => (-14.3562816528, 6.2511572846e-17, 3.7449622055),
        };
        close(num(&constant[4]), t, 1e-8);
        close(num(&constant[5]) / p, 1.0, 1e-7);
        close(values(&r, &format!("FIT_{}", i + 1))[0].unwrap(), fit, 1e-8);
        assert!(
            r.warnings.iter().any(|w| {
                w.contains(&format!("{model} model of y"))
                    && w.contains("constant")
                    && w.contains(log)
                    && w.contains(&format!("estimate {loss}"))
                    && w.contains(&format!("standard error {loss}"))
            }),
            "{:?}",
            r.warnings
        );
    }
    assert_eq!(r.warnings.len(), 4);
    let compound = row(summary, &["Compound"]);
    close(num(&compound[1]), 0.8443293357321, 1e-9);
    close(num(&compound[2]), 206.1050802905, 1e-9);
    close(values(&r, "LCL_4")[0].unwrap(), 2.88649550582, 1e-8);
    close(values(&r, "UCL_4")[0].unwrap(), 4.85874372297, 1e-8);
}

#[test]
fn curvefit_constant_and_standard_error_have_independent_ranges() {
    // The fitted log slope is one. Moving x changes the intercept, and the
    // residuals (e, -2e, e) control its standard error independently.
    for (shift, noise, estimate, se, loss) in [
        (
            746,
            0.1,
            None,
            Some(f64::from_bits(27)),
            "estimate underflow",
        ),
        (
            -710,
            0.00001,
            None,
            Some(2.74727044823e306),
            "estimate overflow",
        ),
        (
            -708,
            0.1,
            Some(3.02338314428e307),
            None,
            "standard error overflow",
        ),
        (
            744,
            0.00001,
            Some(f64::from_bits(2)),
            None,
            "standard error underflow",
        ),
        (
            720,
            0.1,
            Some(2.03223080242e-313),
            Some(2.5343490714e-311),
            "",
        ),
    ] {
        let r = run(
            "DATA LIST FREE /x z.\nBEGIN DATA\n-1 1\n0 -2\n1 1\nEND DATA.\n",
            &format!(
                "COMPUTE y = EXP(x + z * {noise}).\nCOMPUTE t = x + ({shift}).\n\
                CURVEFIT y WITH t /MODEL=EXPONENTIAL /PRINT=ANOVA /PLOT=NONE."
            ),
        );
        let constant = row(find(&r.tables, "Coefficients", 0), &["(Constant)"]);
        for (cell, expected) in [(&constant[1], estimate), (&constant[2], se)] {
            match expected {
                Some(v) => close(num(cell) / v, 1.0, 1e-8),
                None => assert_eq!(*cell, Cell::Empty),
            }
        }
        assert_eq!(
            r.warnings.len(),
            usize::from(!loss.is_empty()),
            "{:?}",
            r.warnings
        );
        if !loss.is_empty() {
            let warning = &r.warnings[0];
            assert!(warning.contains(loss), "{warning}");
            assert_eq!(warning.contains("standard error"), se.is_none());
            assert_eq!(warning.contains("estimate "), estimate.is_none());
        }
    }
}

#[test]
fn curvefit_zero_standard_error_survives_estimate_overflow() {
    let r = run(
        "DATA LIST FREE /x.\nBEGIN DATA\n0 0 1 1\nEND DATA.\n",
        "COMPUTE y = EXP(x).\nCOMPUTE t = x - 1000.\n\
         CURVEFIT y WITH t /MODEL=COMPOUND /PRINT=ANOVA /PLOT=NONE.",
    );
    let constant = row(find(&r.tables, "Coefficients", 0), &["(Constant)"]);
    assert_eq!(constant[1], Cell::Empty);
    assert_eq!(num(&constant[2]), 0.0);
    assert_eq!(r.warnings.len(), 1);
    assert!(r.warnings[0].contains("estimate overflow"));
    assert!(!r.warnings[0].contains("standard error"));
}

#[test]
fn curvefit_multiplicative_slopes_on_apply_fit() {
    let r = run(
        SERIES,
        "TSET NEWVAR=NONE.\nCOMPUTE tiny = x / 10000.\n\
         CURVEFIT y WITH tiny /MODEL=COMPOUND LGSTIC /PLOT=NONE.\n\
         COMPUTE z = y + 1.\nCURVEFIT z WITH tiny /APPLY FIT /PRINT=ANOVA /SAVE=PRED.",
    );
    let summary = find(&r.tables, "Model Summary and Parameter Estimates", 0);
    for (i, model, loss) in [(0, "Compound", "overflow"), (1, "Logistic", "underflow")] {
        let line = row(summary, &[model]);
        assert!(num(&line[6]) > 0.0);
        assert_eq!(line[7], Cell::Empty);
        let slope = row(find(&r.tables, "Coefficients", i), &["tiny"]);
        assert_eq!(slope[1..3], [Cell::Empty, Cell::Empty]);
        assert!(num(&slope[4]).is_finite());
        assert_eq!(
            r.warnings
                .iter()
                .filter(|w| {
                    w.contains(&format!("{model} model of z"))
                        && w.contains("b1")
                        && w.contains(loss)
                })
                .count(),
            1,
            "{:?}",
            r.warnings
        );
    }
    close(values(&r, "FIT_1")[0].unwrap(), 3.561433163245882, 1e-9);
    close(values(&r, "FIT_2")[0].unwrap(), 3.561433163245882, 1e-9);
}

#[test]
fn curvefit_upper_bound_anova_and_saved_intervals() {
    let mut r = run(
        SERIES,
        "CURVEFIT VARIABLES=y /MODEL=LGSTIC LINEAR COMPOUND /UPPERBOUND=40 /PRINT=ANOVA /SAVE=PRED RESID CIN.",
    );
    let t = find(&r.tables, "Model Summary and Parameter Estimates", 0);
    let logistic = row(t, &["Logistic"]);
    close(num(&logistic[1]), 0.988007662875, 1e-9);
    close(num(&logistic[6]), (-0.844215264790f64).exp(), 1e-8);
    close(num(&logistic[7]), (-0.266972074341f64).exp(), 1e-8);
    assert_eq!(num(&logistic[10]), 40.0);
    // compound coefficients: b0 = exp(a) with standard error exp(a) se(a)
    let coefficients = find(&r.tables, "Coefficients", 1);
    assert!(
        coefficients
            .caption
            .as_deref()
            .unwrap()
            .starts_with("Compound")
    );
    let constant = row(coefficients, &["(Constant)"]);
    close(num(&constant[1]), 0.973164564357f64.exp(), 1e-8);
    close(
        num(&constant[2]),
        0.973164564357f64.exp() * 0.01494636773791,
        1e-7,
    );
    close(num(&constant[4]), 65.1104389656, 1e-7);
    let anova = find(&r.tables, "ANOVA", 0);
    assert_eq!(num(&anova.rows[1][2]), 10.0);
    // FIT_1 and its interval belong to the first model in order: LINEAR
    let fit = values(&r, "FIT_1");
    close(fit[2].unwrap(), 4.37750582751, 1e-9);
    close(values(&r, "LCL_1")[2].unwrap(), -0.491778279648, 1e-7);
    close(values(&r, "UCL_1")[11].unwrap(), 27.15294325518, 1e-7);
    close(values(&r, "ERR_1")[2].unwrap(), 4.6 - 4.37750582751, 1e-8);
    // COMPOUND: back from the log scale
    close(
        values(&r, "FIT_2")[2].unwrap(),
        1.54550566347f64.exp(),
        1e-8,
    );
    close(
        values(&r, "LCL_2")[11].unwrap(),
        3.20095554261f64.exp(),
        1e-7,
    );
    close(
        values(&r, "UCL_2")[11].unwrap(),
        3.32410237903f64.exp(),
        1e-7,
    );
    // LGSTIC: 1 / (exp(v) + 1/u), the limits swap
    close(
        values(&r, "FIT_3")[2].unwrap(),
        1.0 / ((-1.64513148781f64).exp() + 1.0 / 40.0),
        1e-8,
    );
    close(
        values(&r, "LCL_3")[2].unwrap(),
        1.0 / ((-1.37718091695f64).exp() + 1.0 / 40.0),
        1e-7,
    );
    close(
        values(&r, "UCL_3")[2].unwrap(),
        1.0 / ((-1.91308205867f64).exp() + 1.0 / 40.0),
        1e-7,
    );
    let label = run_label(&r, "LCL_2");
    assert!(
        label.contains("95% lower") && label.contains("Compound"),
        "{label}"
    );
    let charts = r.engine.take_charts();
    assert_eq!(charts.len(), 1);
    assert_eq!(charts[0].title, "CURVEFIT: y");
    // too small a bound is an error
    assert!(error(SERIES, "CURVEFIT y /MODEL=LGSTIC /UPPERBOUND=20.").contains("UPPERBOUND"));
}

// USE gives the cases of the fit and PREDICT the forecasts after them (values from R lm and
// predict, interval="prediction"): the sequence starts at 1 on the first case of USE, goes on
// past the file, which gets the new cases, and an independent variable forecasts only where it
// has values.
#[test]
fn curvefit_forecasts_the_predict_period() {
    let r = run(SERIES, "USE 1 THRU 8.\nPREDICT 9 THRU 14.\nCURVEFIT y.");
    let summary = find(&r.tables, "Case Processing Summary", 0);
    assert_eq!(num(&summary.rows[0][1]), 8.0);
    let (fit, low, high, err) = (
        values(&r, "FIT_1"),
        values(&r, "LCL_1"),
        values(&r, "UCL_1"),
        values(&r, "ERR_1"),
    );
    assert_eq!(fit.len(), 14);
    for (k, f, l, u) in [
        (8, 12.6642857142857, 10.7838833501002, 14.5446880784712),
        (11, 16.5071428571429, 14.1786812737737, 18.8356044405120),
        (13, 19.0690476190476, 16.3852469846660, 21.7528482534292),
    ] {
        close(fit[k].unwrap(), f, 1e-10);
        close(low[k].unwrap(), l, 1e-10);
        close(high[k].unwrap(), u, 1e-10);
    }
    close(err[8].unwrap(), 14.9 - 12.6642857142857, 1e-10);
    assert_eq!((err[12], values(&r, "y")[12]), (None, None));
    // the sequence starts on the first case of USE; cases before it get no fit
    let r = run(SERIES, "USE 3 THRU 10.\nPREDICT 11 THRU 12.\nCURVEFIT y.");
    let fit = values(&r, "FIT_1");
    assert_eq!((fit.len(), fit[0], fit[1]), (12, None, None));
    close(fit[10].unwrap(), 18.3214285714286, 1e-10);
    close(fit[11].unwrap(), 20.1511904761905, 1e-10);
    // with an independent: forecasts where it has values, and no new cases
    let r = run(
        SERIES,
        "USE 1 THRU 8.\nPREDICT 9 THRU 14.\nCURVEFIT y WITH x.",
    );
    let (fit, high) = (values(&r, "FIT_1"), values(&r, "UCL_1"));
    assert_eq!(fit.len(), 12);
    close(fit[8].unwrap(), 13.3926702041550, 1e-10);
    close(fit[11].unwrap(), 18.0342386905297, 1e-10);
    close(high[11].unwrap(), 21.1136912113766, 1e-10);
    assert!(
        r.warnings
            .iter()
            .any(|w| w.contains("the file is not extended")),
        "{:?}",
        r.warnings
    );
}

fn run_label(run: &Run, name: &str) -> String {
    let data = run.engine.dataset().expect("data");
    data.variable(name)
        .unwrap()
        .label()
        .unwrap_or_default()
        .to_string()
}

#[test]
fn curvefit_without_constant_with_weights_and_undefined_forms() {
    let r = run(
        SERIES,
        "CURVEFIT y /MODEL=LINEAR COMPOUND /NOCONSTANT /SAVE=CIN.",
    );
    let t = find(&r.tables, "Model Summary and Parameter Estimates", 0);
    let linear = row(t, &["Linear"]);
    close(num(&linear[1]), 0.97777236008, 1e-9);
    close(num(&linear[2]), 483.879350193, 1e-8);
    assert_eq!(num(&linear[4]), 11.0);
    assert_eq!(linear[6], Cell::Empty);
    close(num(&linear[7]), 1.78046153846, 1e-9);
    let compound = row(t, &["Compound"]);
    close(num(&compound[1]), 0.960836990615, 1e-9);
    close(num(&compound[7]), 0.307560114095f64.exp(), 1e-8);
    close(values(&r, "LCL_1")[2].unwrap(), 0.76814587513, 1e-7);
    close(values(&r, "UCL_2")[11].unwrap(), 127.97483213187, 1e-7);
    // case weights count as cases against an independent variable
    let weighted = format!("{SERIES}WEIGHT BY w.\n");
    let r = run(
        &weighted,
        "CURVEFIT y WITH x /MODEL=QUADRATIC COMPOUND /PRINT=ANOVA.",
    );
    let t = find(&r.tables, "Model Summary and Parameter Estimates", 0);
    let quadratic = row(t, &["Quadratic"]);
    close(num(&quadratic[1]), 0.993532729421, 1e-9);
    close(num(&quadratic[2]), 1305.81024813, 1e-8);
    assert_eq!(num(&quadratic[4]), 17.0);
    close(num(&quadratic[8]), 0.342046265262, 1e-8);
    let coefficients = find(&r.tables, "Coefficients", 0);
    close(
        num(&row(coefficients, &["x ** 2"])[2]),
        0.0346913094418,
        1e-7,
    );
    let compound = row(t, &["Compound"]);
    close(num(&compound[1]), 0.990228407136, 1e-9);
    assert_eq!(num(&compound[4]), 18.0);
    // without an independent the weights do not count
    let r = run(&weighted, "CURVEFIT y /PLOT=NONE.");
    close(
        num(&find(&r.tables, "Model Summary and Parameter Estimates", 0).rows[0][2]),
        134.6302863160,
        1e-7,
    );
    // a zero makes the logarithm undefined: that model is left out with a warning
    let zero = SERIES.replace("3.1 1.5 1", "0 1.5 1");
    let r = run(&zero, "CURVEFIT y /MODEL=LINEAR GROWTH /PLOT=NONE.");
    assert_eq!(
        find(&r.tables, "Model Summary and Parameter Estimates", 0)
            .rows
            .len(),
        1
    );
    assert!(
        r.warnings.iter().any(|w| w.contains("Growth")),
        "{:?}",
        r.warnings
    );
}

#[test]
fn wls_power_search() {
    let r = run(
        SHOPS,
        "WLS cost WITH area staff /SOURCE=area /POWER=0 TO 2 BY 0.5 /SAVE=WEIGHT /PRINT=ALL.",
    );
    let ll = find(&r.tables, "Log-Likelihood Values", 0);
    let expected = [
        -42.5972205932,
        -41.6993005507,
        -40.8131543524,
        -40.0113000972,
        -39.3675249260,
    ];
    assert_eq!(ll.rows.len(), 5);
    for (line, value) in ll.rows.iter().zip(expected) {
        close(num(&line[1]), value, 1e-9);
    }
    assert!(ll.caption.as_deref().unwrap().contains("power 2 "));
    let summary = find(&r.tables, "Model Summary", 0);
    close(num(&row(summary, &["Multiple R"])[1]), 0.968182913097, 1e-9);
    close(
        num(&row(summary, &["Adjusted R Square"])[1]),
        0.926941178747,
        1e-9,
    );
    close(
        num(&row(summary, &["Std. Error of the Estimate"])[1]),
        1.11346346299,
        1e-9,
    );
    close(
        num(&row(summary, &["Log-likelihood Function Value"])[1]),
        -39.3675249260,
        1e-9,
    );
    let anova = find(&r.tables, "ANOVA", 0);
    close(num(&row(anova, &["Residual"])[1]), 14.87761060, 1e-8);
    close(num(&row(anova, &["Regression"])[4]), 89.8132074949, 1e-8);
    // five coefficient tables for PRINT=ALL, then the best one
    let best = find(&r.tables, "Coefficients", 5);
    let area = row(best, &["area"]);
    close(num(&area[1]), 6.24423029848, 1e-9);
    close(num(&area[2]), 1.56285609147, 1e-8);
    close(num(&area[3]), 0.774317783003, 1e-8);
    close(num(&area[6]), 0.00177635060277, 1e-6);
    close(num(&row(best, &["(Constant)"])[2]), 1.63826386099, 1e-8);
    let half = find(&r.tables, "Coefficients", 3);
    close(num(&row(half, &["staff"])[1]), 1.38222620821, 1e-9);
    let saved = values(&r, "WGT_1");
    close(saved[0].unwrap(), 1.2f64.powf(-2.0), 1e-12);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

#[test]
fn wls_weight_variable_and_defaults() {
    let data = format!("{SHOPS}COMPUTE inv = 1 / staff.\n");
    let r = run(&data, "WLS cost WITH area staff /WEIGHT=inv /NOCONSTANT.");
    assert!(!r.tables.iter().any(|t| t.title == "Log-Likelihood Values"));
    let summary = find(&r.tables, "Model Summary", 0);
    close(num(&row(summary, &["R Square"])[1]), 0.985961170321, 1e-9);
    close(
        num(&row(summary, &["Log-likelihood Function Value"])[1]),
        -40.7832695715,
        1e-9,
    );
    let coefficients = find(&r.tables, "Coefficients", 0);
    close(num(&row(coefficients, &["staff"])[2]), 1.25994395921, 1e-8);
    assert_eq!(coefficients.rows.len(), 2);
    // no SOURCE, DELTA or WEIGHT: area to the power -1, with a warning
    let r = run(SHOPS, "WLS cost WITH area staff.");
    close(
        num(&find(&r.tables, "Log-Likelihood Values", 0).rows[0][1]),
        -40.8131543524,
        1e-9,
    );
    assert!(r.warnings.iter().any(|w| w.contains("neither")));
    // a power outside the range moves to its end
    let r = run(SHOPS, "WLS cost WITH area staff /DELTA=9.");
    assert_eq!(
        num(&find(&r.tables, "Log-Likelihood Values", 0).rows[0][0]),
        7.5
    );
    // a negative power reads as a positive exponent
    let r = run(SHOPS, "WLS cost WITH area staff /DELTA=-0.5.");
    let caption = find(&r.tables, "ANOVA", 0).caption.clone().unwrap();
    assert!(caption.contains("area to the power 0.5"), "{caption}");
}

#[test]
fn a_constant_dependent_has_no_fit_whatever_the_weights() {
    // the sum of squares about the mean of equal values is 0 by definition, so there is no
    // residual variance and no log-likelihood; with these weights a mean taken as
    // sum(w y) / sum(w) missed 5 (area to the power -1 or -2) or 0.7 (1 / staff) by a
    // rounding, and WLS reported a log-likelihood near 1000 with t about 1E16
    let data = format!("{SHOPS}COMPUTE k = 5.\nCOMPUTE j = 0.7.\nCOMPUTE inv = 1 / staff.\n");
    for source in [
        "WLS k WITH area staff /SOURCE=area /POWER=1.",
        "WLS k WITH area staff /SOURCE=area /POWER=2.",
        "WLS k WITH area staff /SOURCE=area /POWER=0 TO 2 BY 0.5.",
        "WLS j WITH area staff /WEIGHT=inv.",
    ] {
        let message = error(&data, source);
        assert!(
            message.contains("a variable is constant"),
            "{source}: {message}"
        );
    }
    // REGRESSION with the same regression weights leaves the equation out with a warning
    let r = run(
        &data,
        "REGRESSION /DEPENDENT=j /METHOD=ENTER area staff /REGWGT=inv.",
    );
    assert!(
        r.warnings.iter().any(|w| w.contains("j has no variance")),
        "{:?}",
        r.warnings
    );
    assert!(!r.tables.iter().any(|t| t.title == "Coefficients"));
    // MEANSUBSTITUTION fills a missing 0.1 with the mean, which may miss 0.1 by a rounding; that
    // spread is within 64 roundings of the mean, so the dependent is still constant
    let data = format!(
        "{SHOPS}COMPUTE j = 0.1.\nIF ($CASENUM = 2) j = $SYSMIS.\nCOMPUTE inv = 1 / staff.\n"
    );
    for weights in ["", " /REGWGT=inv"] {
        let r = run(
            &data,
            &format!(
                "REGRESSION /MISSING=MEANSUBSTITUTION /DEPENDENT=j /METHOD=ENTER area staff{weights}."
            ),
        );
        assert!(
            r.warnings.iter().any(|w| w.contains("j has no variance")),
            "{weights}: {:?}",
            r.warnings
        );
    }
}

#[test]
fn a_dependent_far_from_zero_with_a_spread_of_one_is_fitted() {
    // 1E12 and 1E12 + 1 are exact doubles: the spread is real, not rounding of the mean
    let r = run(
        &format!("{SHOPS}COMPUTE big = 1E12 + MOD($CASENUM, 2).\n"),
        "REGRESSION /DEPENDENT=big /METHOD=ENTER area staff.",
    );
    assert!(
        !r.warnings.iter().any(|w| w.contains("no variance")),
        "{:?}",
        r.warnings
    );
    assert!(r.tables.iter().any(|t| t.title == "Coefficients"));
}

/// Two runs' tables agree: the same titles and shapes, the words equal, the numbers to 1e-9.
fn same_tables(got: &[Table], want: &[Table]) {
    assert_eq!(got.len(), want.len(), "number of tables");
    assert!(got.len() >= 2);
    for (g, w) in got.iter().zip(want) {
        assert_eq!((&g.title, &g.columns), (&w.title, &w.columns));
        assert_eq!(g.rows.len(), w.rows.len(), "{}", g.title);
        for (rg, rw) in g.rows.iter().zip(&w.rows) {
            for (cg, cw) in rg.iter().zip(rw) {
                match (cg, cw) {
                    (Cell::Number(a), Cell::Number(b)) => {
                        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{}", g.title)
                    }
                    _ => assert_eq!(cg, cw, "{}", g.title),
                }
            }
        }
    }
}

/// APPLY runs the previous CURVEFIT's specifications again, those the command gives replacing
/// theirs, on the variables it names or else the previous ones.
#[test]
fn curvefit_apply_reuses_the_previous_specifications() {
    let first = "CURVEFIT y /MODEL=QUADRATIC COMPOUND /PRINT=ANOVA /PLOT=NONE.\n";
    // other variables, the same models and options
    let applied = run(SERIES, &format!("{first}CURVEFIT x /APPLY."));
    let direct = run(
        SERIES,
        "CURVEFIT x /MODEL=QUADRATIC COMPOUND /PRINT=ANOVA /PLOT=NONE.",
    );
    same_tables(&applied.tables, &direct.tables);
    // the same variables, another model, the rest as before
    let applied = run(SERIES, &format!("{first}CURVEFIT APPLY /MODEL=CUBIC."));
    let direct = run(SERIES, "CURVEFIT y /MODEL=CUBIC /PRINT=ANOVA /PLOT=NONE.");
    same_tables(&applied.tables, &direct.tables);
    // an independent variable and a changed option
    let applied = run(
        SERIES,
        &format!("{first}CURVEFIT APPLY /NOCONSTANT /SAVE=PRED."),
    );
    let direct = run(
        SERIES,
        "CURVEFIT y /MODEL=QUADRATIC COMPOUND /PRINT=ANOVA /PLOT=NONE /NOCONSTANT /SAVE=PRED.",
    );
    same_tables(&applied.tables, &direct.tables);
}

/// A model named in quotes is any earlier one, MOD_1, MOD_2, ... in the order the session made
/// them, and the command that applies it makes a new one.
#[test]
fn curvefit_apply_a_named_model() {
    let source = "CURVEFIT y /MODEL=LINEAR /PLOT=NONE.\n\
                  CURVEFIT y /MODEL=CUBIC /PLOT=NONE.\n";
    // MOD_1 is the linear one, though the cubic one is the previous
    let applied = run(SERIES, &format!("{source}CURVEFIT x /APPLY 'MOD_1'."));
    let direct = run(SERIES, "CURVEFIT x /MODEL=LINEAR /PLOT=NONE.");
    same_tables(&applied.tables, &direct.tables);
    // the name is not case sensitive, and what the command gives replaces the model's own
    let applied = run(
        SERIES,
        &format!("{source}CURVEFIT APPLY='mod_2' /MODEL=QUADRATIC."),
    );
    let direct = run(SERIES, "CURVEFIT y /MODEL=QUADRATIC /PLOT=NONE.");
    same_tables(&applied.tables, &direct.tables);
    // the applied model is MOD_3 and can be applied itself
    let applied = run(
        SERIES,
        &format!("{source}CURVEFIT x /APPLY 'MOD_1'.\nCURVEFIT y /APPLY 'MOD_3'."),
    );
    let direct = run(SERIES, "CURVEFIT y /MODEL=LINEAR /PLOT=NONE.");
    same_tables(&applied.tables, &direct.tables);
}

/// A named APPLY that fails leaves the previous model as it was.
#[test]
fn a_failed_named_apply_keeps_the_previous_model() {
    let mut setup = run(
        SERIES,
        "CURVEFIT y /MODEL=LINEAR /PLOT=NONE.\nCURVEFIT y /MODEL=CUBIC /PLOT=NONE.\n",
    );
    let (failing, errors) = parse("CURVEFIT nosuch /APPLY 'MOD_1'.");
    assert!(errors.is_empty(), "{errors:?}");
    let message = setup
        .engine
        .execute(&failing[0].command)
        .unwrap_err()
        .to_string();
    assert!(message.contains("nosuch"), "{message}");
    let (applied, errors) = parse("CURVEFIT x /APPLY.");
    assert!(errors.is_empty(), "{errors:?}");
    let last = setup.engine.execute(&applied[0].command).unwrap();
    let direct = run(SERIES, "CURVEFIT x /MODEL=CUBIC /PLOT=NONE.");
    same_tables(&last, &direct.tables);
}

#[test]
fn a_named_model_must_exist_and_be_of_the_command() {
    let message = error(SERIES, "CURVEFIT y /MODEL=LINEAR.\nCURVEFIT APPLY 'MOD_7'.");
    assert!(message.contains("no model named 'MOD_7'"), "{message}");
    let message = error(
        SERIES,
        "ACF y.\nCURVEFIT y /MODEL=LINEAR.\nCURVEFIT x /APPLY 'MOD_1'.",
    );
    assert!(
        message.contains("was made by ACF, not by CURVEFIT"),
        "{message}"
    );
}

#[test]
fn curvefit_apply_is_checked() {
    assert!(error(SERIES, "CURVEFIT APPLY.").contains("no earlier CURVEFIT"));
    assert!(
        error(SERIES, "CURVEFIT y /MODEL=LINEAR.\nCURVEFIT APPLY 'quad'.")
            .contains("no model named")
    );
}

#[test]
fn wls_apply_reuses_the_previous_specifications() {
    let first = "WLS cost WITH area staff /SOURCE=area /DELTA=1.5.\n";
    let applied = run(SHOPS, &format!("{first}WLS APPLY /DELTA=2."));
    let direct = run(SHOPS, "WLS cost WITH area staff /SOURCE=area /DELTA=2.");
    same_tables(&applied.tables, &direct.tables);
    // a weight variable replaces the source and the power
    let applied = run(
        SHOPS,
        &format!("{first}WLS APPLY /WEIGHT=staff /PRINT=ALL."),
    );
    let direct = run(SHOPS, "WLS cost WITH area staff /WEIGHT=staff /PRINT=ALL.");
    same_tables(&applied.tables, &direct.tables);
    // other variables, the same source and power
    let applied = run(SHOPS, &format!("{first}WLS staff WITH area /APPLY."));
    let direct = run(SHOPS, "WLS staff WITH area /SOURCE=area /DELTA=1.5.");
    same_tables(&applied.tables, &direct.tables);
    assert!(error(SHOPS, "WLS APPLY.").contains("no earlier WLS"));
}

/// APPLY FIT keeps the estimates of the original fit: the tables are the original ones, while
/// the saved values put its coefficients to use on the current data, with the original error
/// variance and degrees of freedom for the limits (least squares in R, the limits from the
/// original design).
#[test]
fn curvefit_apply_fit_puts_the_original_coefficients_to_use() {
    let first = "TSET NEWVAR=NONE.\nCURVEFIT y WITH x /MODEL=LINEAR /PLOT=NONE.\n";
    let original = run(SERIES, first);
    let r = run(
        SERIES,
        &format!("{first}COMPUTE x2 = x + 1.\nCURVEFIT y WITH x2 /APPLY FIT /SAVE=PRED RESID CIN."),
    );
    same_tables(&r.tables, &original.tables);
    assert!(
        r.warnings.iter().any(|w| w.contains("APPLY FIT")),
        "{:?}",
        r.warnings
    );
    // the fit at x2 = 3.2 with the coefficients of y on x
    close(values(&r, "FIT_1")[2].unwrap(), 6.615780141844, 1e-9);
    close(values(&r, "ERR_1")[2].unwrap(), -2.015780141844, 1e-9);
    close(values(&r, "LCL_1")[2].unwrap(), 2.692293245066, 1e-7);
    close(values(&r, "UCL_1")[2].unwrap(), 10.539267038621, 1e-7);
    // a plain APPLY afterwards fits anew, and the latest fit is what FIT uses
    let again = run(
        SERIES,
        &format!(
            "{first}COMPUTE x2 = x + 1.\nCURVEFIT y WITH x2 /APPLY FIT.\n\
             CURVEFIT y WITH x2 /APPLY.\nCURVEFIT y WITH x2 /APPLY FIT /SAVE=PRED."
        ),
    );
    // the plain APPLY fitted y on x2, whose estimates FIT then used: the line of y on x at 2.2
    close(values(&again, "FIT_1")[2].unwrap(), 3.531855791962, 1e-9);
    let refit = run(
        SERIES,
        &format!(
            "{first}COMPUTE x2 = x + 1.\nCURVEFIT y WITH x2 /APPLY FIT.\nCURVEFIT y WITH x2 /APPLY."
        ),
    );
    let direct = run(
        SERIES,
        "COMPUTE x2 = x + 1.\nCURVEFIT y WITH x2 /MODEL=LINEAR /PLOT=NONE.",
    );
    same_tables(&refit.tables, &direct.tables);
}

#[test]
fn curvefit_apply_fit_needs_the_original_models() {
    // CUBIC was not fitted the first time: it is left out with a warning
    let r = run(
        SERIES,
        "CURVEFIT y WITH x /MODEL=LINEAR QUADRATIC /PLOT=NONE.\n\
         CURVEFIT y WITH x /APPLY FIT /MODEL=QUADRATIC CUBIC.",
    );
    let t = find(&r.tables, "Model Summary and Parameter Estimates", 0);
    assert_eq!(t.rows.len(), 1);
    assert!(
        r.warnings.iter().any(|w| w.contains("no Cubic model")),
        "{:?}",
        r.warnings
    );
    let message = error(SERIES, "CURVEFIT y WITH x /APPLY FIT.");
    assert!(message.contains("no earlier CURVEFIT"), "{message}");
}

#[test]
fn curvefit_apply_fit_of_a_named_model_uses_that_models_estimates() {
    let r = run(
        SERIES,
        "TSET NEWVAR=NONE.\nCURVEFIT y WITH x /MODEL=LINEAR /PLOT=NONE.\n\
         CURVEFIT y WITH x /MODEL=CUBIC /PLOT=NONE.\nCOMPUTE x2 = x + 1.\n\
         CURVEFIT y WITH x2 /APPLY 'MOD_1' FIT /SAVE=PRED.",
    );
    close(values(&r, "FIT_1")[2].unwrap(), 6.615780141844, 1e-9);
}

#[test]
fn an_independent_below_the_tolerance_is_left_out() {
    // near is area + staff plus a small curve, so its weighted tolerance among the three is
    // about 5E-9 at every power (lab/oracles/w4d-wls-2/wls_tolerance.R); entered third, it is
    // left out as REGRESSION's ENTER does, and each power is lm on area and staff alone
    let data = format!(
        "{SHOPS}COMPUTE near = area + staff + 1E-4 * (staff - 2 * area) ** 2.\nCOMPUTE inv = 1 / area.\n"
    );
    let r = run(
        &data,
        "WLS cost WITH area staff near /SOURCE=area /POWER=0 TO 2 BY 1 /PRINT=ALL.",
    );
    let ll = find(&r.tables, "Log-Likelihood Values", 0);
    for (line, value) in ll
        .rows
        .iter()
        .zip([-42.5972205932, -40.8131543524, -39.3675249260])
    {
        close(num(&line[1]), value, 1e-9);
    }
    for power in ["0", "1", "2"] {
        assert!(
            r.warnings.iter().any(|w| w.contains(&format!(
                "near is left out of the equation at power {power}:"
            )) && w.contains("below 0.0001")),
            "{:?}",
            r.warnings
        );
    }
    // three coefficient tables for PRINT=ALL, then the best one (power 2)
    let best = find(&r.tables, "Coefficients", 3);
    close(num(&row(best, &["area"])[1]), 6.2442302985, 1e-9);
    close(num(&row(best, &["area"])[2]), 1.5628560915, 1e-8);
    close(num(&row(best, &["staff"])[1]), 1.2428487824, 1e-9);
    close(num(&row(best, &["(Constant)"])[1]), 1.8695023259, 1e-9);
    assert!(row(best, &["near"])[1..].iter().all(|c| *c == Cell::Empty));
    let power_one = find(&r.tables, "Coefficients", 1);
    close(num(&row(power_one, &["staff"])[1]), 1.6851618172, 1e-9);
    // with WEIGHT there is no power to name
    let r = run(&data, "WLS cost WITH area staff near /WEIGHT=inv.");
    assert!(
        r.warnings
            .iter()
            .any(|w| w.contains("near is left out of the equation: its tolerance")),
        "{:?}",
        r.warnings
    );
    close(
        num(&row(find(&r.tables, "Coefficients", 0), &["area"])[1]),
        5.8838483236,
        1e-9,
    );
}
