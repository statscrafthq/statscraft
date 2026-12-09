//! MLP and RBF on invented data. The expected results do not depend on luck: a problem that
//! a straight line separates is classified perfectly, a seeded run repeats itself exactly, and
//! the RBF networks used here have least squares solutions worked out by hand (one normalized
//! unit predicts the training mean; two units on two distinct input points reproduce the two
//! group means).

use crate::common::{run, table};
use statscraft_data::Values;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

/// Two groups of a class a and b, apart along x + y; z is noise for nothing; part is the
/// partition by sign.
const DATA: &str = "DATA LIST FREE /x y z part (F8.2) grp (A1).
BEGIN DATA.
-2.1 -1.8 0.3 1 a
-1.7 -2.4 0.9 1 a
-2.6 -2.0 0.1 1 a
-1.9 -1.5 0.4 1 a
-2.3 -2.7 0.8 1 a
-1.4 -2.2 0.2 0 a
-2.8 -1.6 0.6 -1 a
-1.6 -1.9 0.5 1 a
2.2 1.9 0.7 1 b
1.8 2.5 0.2 1 b
2.6 2.1 0.9 1 b
1.5 1.7 0.3 1 b
2.4 2.8 0.1 1 b
1.9 1.4 0.6 0 b
2.9 2.2 0.4 -1 b
1.7 2.0 0.8 1 b
END DATA.
";

fn fails(engine: &mut Engine, source: &str) -> String {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    commands
        .iter()
        .find_map(|c| engine.execute(&c.command).err())
        .expect("an error")
        .to_string()
}

fn numbers(engine: &Engine, name: &str) -> Vec<Option<f64>> {
    let data = engine.dataset().expect("data");
    match data.variable(name).expect(name).values() {
        Values::Numeric(v) => v.iter().collect(),
        Values::String(_) => panic!("{name} is a string"),
    }
}

fn texts(engine: &Engine, name: &str) -> Vec<String> {
    let data = engine.dataset().expect("data");
    match data.variable(name).expect(name).values() {
        Values::String(v) => v.iter().map(|s| s.trim_end().to_string()).collect(),
        Values::Numeric(_) => panic!("{name} is numeric"),
    }
}

fn cell(t: &Table, row: usize, col: usize) -> f64 {
    match &t.rows[row][col] {
        Cell::Number(n) => *n,
        other => panic!("{other:?} at {row},{col} of {}", t.title),
    }
}

#[test]
fn mlp_classifies_a_separable_problem_perfectly() {
    let mut e = Engine::default();
    let tables = run(
        &mut e,
        &format!(
            "{DATA}SET SEED=7.
MLP grp BY WITH x y /PARTITION VARIABLE=part
  /ARCHITECTURE AUTOMATIC=NO HIDDENLAYERS=1 (NUMUNITS=2)
  /PRINT CPS NETWORKINFO SUMMARY CLASSIFICATION SOLUTION IMPORTANCE /PLOT NETWORK ROC GAIN LIFT PREDICTED
  /SAVE PREDVAL PSEUDOPROB."
        ),
    );
    // 12 training, 2 testing, 2 holdout cases
    let cps = table(&tables, "Case Processing Summary");
    assert_eq!(
        [cell(cps, 0, 2), cell(cps, 1, 2), cell(cps, 2, 2)],
        [12.0, 2.0, 2.0]
    );
    let summary = table(&tables, "Model Summary");
    let incorrect: Vec<f64> = summary
        .rows
        .iter()
        .filter(|r| matches!(&r[1], Cell::Text(t) if t == "Percent Incorrect Predictions"))
        .map(|r| match r[2] {
            Cell::Number(n) => n,
            _ => panic!(),
        })
        .collect();
    assert_eq!(incorrect, vec![0.0, 0.0, 0.0]);
    assert_eq!(texts(&e, "MLP_PredictedValue"), texts(&e, "grp"));
    // softmax pseudo-probabilities sum to 1 and favour the observed group
    let (pa, pb) = (
        numbers(&e, "MLP_PseudoProbability_1"),
        numbers(&e, "MLP_PseudoProbability_2"),
    );
    for i in 0..16 {
        let (a, b) = (pa[i].unwrap(), pb[i].unwrap());
        assert!((a + b - 1.0).abs() < 1e-12);
        assert_eq!(a > b, i < 8);
    }
    let auc = table(&tables, "Area Under the Curve");
    assert_eq!(cell(auc, 0, 2), 1.0);
    let importance = table(&tables, "Independent Variable Importance");
    let total = cell(importance, 0, 1) + cell(importance, 1, 1);
    assert!((total - 1.0).abs() < 1e-12);
    assert!(table(&tables, "Parameter Estimates").rows.len() == 3 + 3);
    let charts = e.take_charts();
    assert_eq!(
        charts.len(),
        6,
        "importance, network, boxes, ROC, gains, lift"
    );
}

#[test]
fn a_seeded_run_repeats_itself_exactly() {
    let syntax = format!(
        "{DATA}SET SEED=4242.
MLP x (MLEVEL=S) BY grp WITH y z /CRITERIA TRAINING=MINIBATCH MINIBATCHSIZE=3
  /STOPPINGRULES MAXEPOCHS=30 /PRINT NONE /PLOT NONE /SAVE PREDVAL(xhat)."
    );
    let mut first = Engine::default();
    run(&mut first, &syntax);
    let mut second = Engine::default();
    run(&mut second, &syntax);
    let a = numbers(&first, "xhat");
    assert!(a.iter().all(Option::is_some));
    assert_eq!(a, numbers(&second, "xhat"));
}

#[test]
fn rbf_one_normalized_unit_predicts_the_training_mean() {
    let mut e = Engine::default();
    let tables = run(
        &mut e,
        &format!(
            "{DATA}RBF z (MLEVEL=S) WITH x y /PARTITION VARIABLE=part /ARCHITECTURE NUMUNITS=1
  /PRINT SUMMARY /PLOT NONE /SAVE PREDVAL."
        ),
    );
    // the training cases (part = 1) of z: their mean is the prediction for every case
    let z = numbers(&e, "z");
    let part = numbers(&e, "part");
    let train: Vec<f64> = (0..16)
        .filter(|&i| part[i] == Some(1.0))
        .map(|i| z[i].unwrap())
        .collect();
    let mean = train.iter().sum::<f64>() / train.len() as f64;
    for p in numbers(&e, "RBF_PredictedValue") {
        assert!((p.unwrap() - mean).abs() < 1e-12);
    }
    // standardized z predicted by 0: the training error is half of n - 1, the relative error 1
    let summary = table(&tables, "Model Summary");
    assert!((cell(summary, 0, 2) - 0.5 * (train.len() as f64 - 1.0)).abs() < 1e-9);
    assert!((cell(summary, 1, 2) - 1.0).abs() < 1e-12);
}

/// MAXUNITS given with MINUNITS=AUTO: the automatic minimum gives way to the given maximum, so
/// one normalized unit predicts the mean, as NUMUNITS=1 does.
#[test]
fn rbf_keeps_a_given_maximum_above_an_automatic_minimum() {
    let mut e = Engine::default();
    run(
        &mut e,
        &format!(
            "{DATA}RBF z (MLEVEL=S) WITH x y /PARTITION TRAINING=1 TESTING=0
  /ARCHITECTURE MINUNITS=AUTO MAXUNITS=1 /PRINT SUMMARY /PLOT NONE /SAVE PREDVAL."
        ),
    );
    let z: Vec<f64> = numbers(&e, "z").into_iter().map(Option::unwrap).collect();
    let mean = z.iter().sum::<f64>() / z.len() as f64;
    for p in numbers(&e, "RBF_PredictedValue") {
        assert!((p.unwrap() - mean).abs() < 1e-12, "{p:?} {mean}");
    }
}

#[test]
fn rbf_two_units_on_two_points_give_the_group_means() {
    let mut e = Engine::default();
    run(
        &mut e,
        "DATA LIST FREE /x y.
BEGIN DATA.
0 1.0
0 1.4
0 0.6
0 1.0
10 5.2
10 4.8
10 5.0
10 5.0
END DATA.
RBF y (MLEVEL=S) WITH x /PARTITION TRAINING=1 TESTING=0 /ARCHITECTURE NUMUNITS=2 HIDDENFUNCTION=ORBF
  /PRINT SOLUTION /PLOT NONE /SAVE PREDVAL(yhat).",
    );
    let got = numbers(&e, "yhat");
    for (i, p) in got.iter().enumerate() {
        let want = if i < 4 { 1.0 } else { 5.0 };
        assert!((p.unwrap() - want).abs() < 1e-9, "{got:?}");
    }
}

#[test]
fn rbf_classifies_the_separable_problem_and_writes_its_model() {
    let dir = std::env::temp_dir().join(format!("neural-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("rbf.json");
    let mut e = Engine::default();
    let tables = run(
        &mut e,
        &format!(
            "{DATA}RBF grp BY WITH x y /PARTITION VARIABLE=part /ARCHITECTURE NUMUNITS=2
  /PRINT CLASSIFICATION /PLOT NONE /SAVE PREDVAL /OUTFILE MODEL='{}'.",
            file.display()
        ),
    );
    assert_eq!(texts(&e, "RBF_PredictedValue"), texts(&e, "grp"));
    let classification = table(&tables, "Classification");
    assert_eq!(cell(classification, 2, 4), 100.0);
    let model: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(model["format"], "statscraft-rbf-model");
    assert_eq!(model["dependent"], "grp");
    assert_eq!(model["network"]["centers"].as_array().unwrap().len(), 2);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn neural_refuses_bad_variables() {
    let mut e = Engine::default();
    run(&mut e, DATA);
    assert!(fails(&mut e, "MLP grp (MLEVEL=S) WITH x.").contains("string"));
    assert!(fails(&mut e, "MLP x WITH x y.").contains("predictor"));
    assert!(fails(&mut e, "MLP x BY grp WITH grp.").contains("both"));
    assert!(fails(&mut e, "MLP x WITH grp.").contains("string"));
    assert!(
        fails(
            &mut e,
            "MLP x (MLEVEL=S) WITH y /ARCHITECTURE AUTOMATIC=NO OUTPUTFUNCTION=SOFTMAX."
        )
        .contains("SOFTMAX")
    );
    assert!(fails(&mut e, "MLP x WITH y /PARTITION VARIABLE=y.").contains("partition"));
}

/// The 40 cases of lab/oracles/mlp/mlp.R: y is a smooth function of x1 and x2 with noise.
const SMOOTH: &str = "DATA LIST FREE /x1 x2 y.
BEGIN DATA.
-0.82 -0.07 -1.64
0.84 0.68 1.35
-0.26 0.25 -1.19
-1.66 -1.08 -2.04
0.43 0.46 0.88
0.52 0.96 0.57
-1.53 1.36 -1.05
1.76 0.5 2.86
-0.37 -0.52 -0.89
1.23 0.52 2.16
1.49 -0.9 0.99
0.98 -0.85 1.04
1.88 0.5 2.55
1.55 0.03 1.96
1.18 -1.34 0.64
0.33 1.57 -0.51
1.04 -0.76 1.54
-0.19 0.86 -0.97
-0.41 1.15 -0.78
-1.87 0.89 -1.2
1.79 -0.69 1.7
0.87 1.96 0.12
0.42 -1.02 0.98
-1.69 1.06 -1.43
0.92 -1.96 0.73
0.77 1.21 0.93
-0.45 0.96 -1.04
-1.08 -1.17 -1.92
0.91 1.56 0.75
-0.01 -1.24 1.03
0.01 1.81 -0.48
1.39 -1.91 0.54
0.22 0.39 -0.04
1.01 0.65 2.08
1.78 0.62 2.3
0.98 -0.43 1.48
-1.78 0.82 -1.1
-1.52 -1.97 -1.91
-1.91 1.76 -0.09
-1.85 0.49 -1.48
END DATA.
";

/// The training error cannot fall below the best a network of this shape can do, which nnet finds
/// from 200 random starts (lab/oracles/mlp/mlp.R: a sum of squares of 0.5984228948 on the
/// standardized values, so 0.2992114474 as the engine counts it, half the sum); and the best of a few
/// seeded runs of the engine must come close to it, which a wrong gradient or error would not.
#[test]
fn mlp_reaches_the_error_the_best_nnet_network_reaches() {
    let best_nnet = 0.2992114474;
    let mut lowest = f64::INFINITY;
    for seed in 1..=6 {
        let mut e = Engine::default();
        let tables = run(
            &mut e,
            &format!(
                "{SMOOTH}SET SEED={seed}.
MLP y WITH x1 x2 /RESCALE COVARIATE=STANDARDIZED DEPENDENT=STANDARDIZED
  /PARTITION TRAINING=100 TESTING=0 HOLDOUT=0
  /ARCHITECTURE AUTOMATIC=NO HIDDENLAYERS=1 (NUMUNITS=3) HIDDENFUNCTION=TANH OUTPUTFUNCTION=IDENTITY
  /CRITERIA TRAINING=BATCH OPTIMIZATION=SCALEDCONJUGATE
  /PRINT SUMMARY."
            ),
        );
        let summary = table(&tables, "Model Summary");
        let error = summary
            .rows
            .iter()
            .find(|r| matches!(&r[1], Cell::Text(t) if t == "Sum of Squares Error"))
            .map(|r| match r[2] {
                Cell::Number(n) => n,
                _ => panic!("no number"),
            })
            .expect("the error row");
        assert!(
            error >= best_nnet * (1.0 - 1e-6),
            "seed {seed}: {error} is below the best that nnet found, {best_nnet}"
        );
        lowest = lowest.min(error);
    }
    assert!(
        lowest <= best_nnet * 1.10,
        "the best of six runs, {lowest}, is more than 10 percent above nnet's {best_nnet}"
    );
}

#[test]
fn the_overall_relative_error_counts_every_output_unit() {
    // a scale and a categorical dependent: the overall relative error is the squared error over
    // all output units (the standardized z and the two one-of-c units of grp) over their squared
    // deviations from the unit means, recomputed here from the saved outputs
    let mut e = Engine::default();
    let tables = run(
        &mut e,
        &format!(
            "{DATA}RBF z (MLEVEL=S) grp (MLEVEL=N) WITH x y /PARTITION TRAINING=1 TESTING=0
  /ARCHITECTURE NUMUNITS=2 /PRINT SUMMARY /PLOT NONE /SAVE PREDVAL PSEUDOPROB."
        ),
    );
    let z: Vec<f64> = numbers(&e, "z").into_iter().map(Option::unwrap).collect();
    let zhat: Vec<f64> = numbers(&e, "RBF_PredictedValue_1")
        .into_iter()
        .map(Option::unwrap)
        .collect();
    let n = z.len() as f64;
    let mean = z.iter().sum::<f64>() / n;
    let sd = (z.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    // (observed, output) pairs of each output unit
    let mut units: Vec<Vec<(f64, f64)>> = vec![
        z.iter()
            .zip(&zhat)
            .map(|(y, a)| ((y - mean) / sd, (a - mean) / sd))
            .collect(),
    ];
    let grp = texts(&e, "grp");
    for (j, code) in ["a", "b"].iter().enumerate() {
        let p = numbers(&e, &format!("RBF_PseudoProbability_2_{}", j + 1));
        units.push(
            grp.iter()
                .zip(&p)
                .map(|(g, p)| (f64::from(g == code), p.unwrap()))
                .collect(),
        );
    }
    let (mut res, mut tot) = (0.0, 0.0);
    for unit in &units {
        let m = unit.iter().map(|v| v.0).sum::<f64>() / unit.len() as f64;
        res += unit.iter().map(|(y, a)| (y - a).powi(2)).sum::<f64>();
        tot += unit.iter().map(|(y, _)| (y - m).powi(2)).sum::<f64>();
    }
    let summary = table(&tables, "Model Summary");
    let value = |label: &str| {
        let row = summary
            .rows
            .iter()
            .position(|r| matches!(&r[1], Cell::Text(t) if t == label))
            .unwrap_or_else(|| panic!("no {label}"));
        cell(summary, row, 2)
    };
    let overall = value("Relative Error");
    assert!(
        (overall - res / tot).abs() < 1e-9,
        "{overall} {}",
        res / tot
    );
    // the categorical units count: the value is not that of z alone
    assert!((overall - value("Relative Error for z")).abs() > 1e-3);
}

#[test]
fn mlp_warns_when_training_ends_worse_than_the_mean() {
    // a dependent in millionths, not rescaled: training stops while the network still predicts
    // the training cases worse than their mean (relative error far above 1), and says so
    let mut rows = String::new();
    for i in 0..60 {
        let x1 = f64::from(i * 7 % 23) / 2.3;
        let x2 = f64::from(i * 5 % 11) / 2.2;
        let noise = (f64::from(i * 13 % 7) - 3.0) / 3.0;
        rows.push_str(&format!(
            "{x1} {x2} {}\n",
            (3.0 + 2.0 * x1 - 1.5 * x2 + noise) * 1e-6
        ));
    }
    let fit = |rescale: &str| {
        let mut engine = Engine::default();
        run(
            &mut engine,
            &format!(
                "DATA LIST FREE / x1 x2 y.\nBEGIN DATA\n{rows}END DATA.\nSET SEED=123.\n\
                 MLP y (MLEVEL=S) WITH x1 x2 /PARTITION TRAINING=100 TESTING=0\n\
                 /ARCHITECTURE AUTOMATIC=NO HIDDENLAYERS=1 (NUMUNITS=3) {rescale} /PRINT SUMMARY."
            ),
        );
        engine.warnings().to_vec()
    };
    let raw = fit("/RESCALE DEPENDENT=NONE");
    assert!(
        raw.iter().any(|w| w.contains("relative error in training")),
        "{raw:?}"
    );
    // the default rescaling fits well: no warning
    let rescaled = fit("");
    assert!(
        rescaled
            .iter()
            .all(|w| !w.contains("relative error in training")),
        "{rescaled:?}"
    );
}

#[test]
fn maxtime_bounds_the_search_for_the_architecture_too() {
    // 60 invented cases, three classes by two factors and two covariates; the automatic
    // architecture searches for minutes on such data, so MAXTIME must cut the search short
    let mut data = String::from("DATA LIST FREE /c f x1 x2.\nBEGIN DATA.\n");
    for i in 0..60u32 {
        let x1 = (f64::from(i) * 0.37).sin();
        let x2 = f64::from((i * i) % 17) / 4.0;
        data.push_str(&format!(
            "{} {} {x1:.3} {x2:.2}\n",
            i % 3 + 1,
            (i * 7 / 5) % 3 + 1
        ));
    }
    data.push_str("END DATA.\n");
    let mut e = Engine::default();
    let started = std::time::Instant::now();
    let tables = run(
        &mut e,
        &format!(
            "{data}SET SEED=123.\n\
             MLP c BY f WITH x1 x2 /STOPPINGRULES TRAININGTIMER=ON (MAXTIME=0.0001) /PRINT SUMMARY."
        ),
    );
    // 0.0001 minutes is 6 ms; a minute leaves room for a slow machine and is far below the
    // minutes the search takes without the limit
    assert!(started.elapsed().as_secs() < 60, "{:?}", started.elapsed());
    let summary = table(&tables, "Model Summary");
    let rule = summary.rows.iter().flatten().find_map(|c| match c {
        Cell::Text(t) if t.contains("time limit") => Some(t.clone()),
        _ => None,
    });
    assert_eq!(rule.as_deref(), Some("The training time limit was reached"));
}
