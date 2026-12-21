//! COXREG on synthetic data: an invented follow-up of 64 subscription customers, months until
//! they cancel (`ended` = 1; 0 still active and 2 moved away are censored), with the plan (three
//! categories), the monthly spend, the site (two strata) and a case weight. Many cancellations
//! share a month, so the Breslow treatment of ties matters. The expected numbers come from R's
//! `survival` package, run as a black box: `coxph` with Breslow ties on the same coded columns,
//! `survfit` with the direct (Kalbfleisch-Prentice) estimate for the baseline survival, and the
//! `dfbeta` and `schoenfeld` residuals. Where the definitions differ the test converts, as the
//! comments say.

use crate::common::{num, run, values};
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

fn tables(source: &str) -> Vec<Table> {
    run(&mut Engine::default(), &format!("{DATA}{source}"))
}

fn run_error(source: &str) -> String {
    let (commands, errors) = parse(&format!("{DATA}{source}"));
    assert!(errors.is_empty(), "{errors:?}");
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
                carried[level] = text;
                for deeper in carried.iter_mut().skip(level + 1) {
                    deeper.clear();
                }
            }
            carried
                .iter()
                .map(String::as_str)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .collect()
}

/// The number in the last table with this title at the row and column.
fn value(tables: &[Table], title: &str, row: &str, column: &str) -> f64 {
    for table in tables.iter().rev().filter(|t| t.title == title) {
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
            other => panic!("{title} {row} {column}: not a number: {other:?}"),
        };
    }
    panic!("no table {title} with row {row}");
}

/// The row of a table without row headers whose first cell is `first`.
fn row_of(table: &Table, first: f64) -> &[Cell] {
    table
        .rows
        .iter()
        .find(|r| matches!(r[0], Cell::Number(n) if n == first))
        .unwrap_or_else(|| panic!("{}: no row {first}", table.title))
}

#[track_caller]
fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance * expected.abs().max(1.0),
        "{actual} is not {expected}"
    );
}

/// months, ended, plan, spend, site, w; the last three cases are dropped: a missing spend, a
/// negative time and a censored case before the first event.
const DATA: &str = "DATA LIST FREE /months ended plan spend site w.
BEGIN DATA.
4 1 1 51.7 1 1   4 1 1 54.6 1 1   19 0 2 34.5 1 1   9 1 1 44.1 1 1
8 1 1 30.7 1 2   4 1 1 51.1 1 1   14 2 3 53 1 0.5   10 1 2 21.9 1 1
5 1 2 56.4 1 0.5   8 1 1 34.5 1 1   4 1 3 41.8 1 1   11 2 2 57.7 1 0.5
27 2 2 35.2 1 1   15 1 1 56.4 1 1   27 0 3 38.2 1 1   9 0 2 28.2 1 2
16 1 2 56.6 1 1   12 1 2 48.1 1 1   28 2 3 29.5 1 1   9 1 3 37 1 1
5 0 1 28.1 1 2   15 1 1 38.1 1 1   2 1 3 34.2 1 1   21 1 1 29.7 1 1
5 2 2 35 1 1   19 0 3 42.1 1 1   5 1 1 29.7 1 0.5   17 2 2 39.1 1 0.5
9 1 1 60.7 1 2   2 1 2 21.4 1 2   5 0 1 37.4 1 0.5   19 2 3 43.6 1 1
18 0 3 52.8 2 2   11 1 1 38 2 1   5 0 3 21.2 2 1   12 1 1 43.4 2 1
10 2 2 41.2 2 2   6 2 3 39.2 2 2   3 1 1 61.1 2 1   22 2 3 22.6 2 0.5
9 1 3 34.5 2 1   5 1 1 19 2 1   9 0 3 43.3 2 1   15 1 3 34.8 2 0.5
14 0 1 26.8 2 1   19 1 3 42.2 2 1   19 0 2 50.1 2 1   5 1 2 55.9 2 1
12 2 3 35.7 2 1   20 1 2 44.4 2 1   4 1 2 24.4 2 1   8 0 3 30.8 2 1
10 1 3 49.3 2 1   4 1 1 40 2 1   3 1 2 17.7 2 0.5   8 1 1 41.7 2 1
19 0 3 40 2 2   17 2 3 17.4 2 1   24 1 2 35.5 2 0.5   4 1 1 35.9 2 1
5 1 1 44 2 1   11 1 1 53.4 2 1   2 1 1 37.7 2 1   1 1 3 42.1 2 0.5
5 1 2 . 1 1   -2 1 1 40 2 1   0.5 0 3 40 1 1
END DATA.
";

/// Iterations to full convergence, as R runs them; the default criteria stop a little earlier.
const TIGHT: &str = "/CRITERIA=BCON(1E-12) LCON(0) ITERATE(50).";

#[test]
fn enter_with_deviation_coding_matches_r() {
    let t = tables(
        "COXREG months WITH plan spend /STATUS=ended(1) /CATEGORICAL=plan /PRINT=CI(95) BASELINE
          /CRITERIA=BCON(1E-12) LCON(0).",
    );
    let cps = "Case Processing Summary";
    near(
        value(&t, cps, "Cases available in analysis / Event", "N"),
        39.0,
        0.0,
    );
    near(
        value(&t, cps, "Cases available in analysis / Censored", "N"),
        25.0,
        0.0,
    );
    near(
        value(&t, cps, "Cases dropped / Cases with missing values", "N"),
        1.0,
        0.0,
    );
    near(
        value(&t, cps, "Cases dropped / Cases with negative time", "N"),
        1.0,
        0.0,
    );
    let early = "Cases dropped / Censored cases before the earliest event in a stratum";
    near(value(&t, cps, early, "N"), 1.0, 0.0);
    // deviation coding: the last plan is -1 on both columns
    let codings = "Categorical Variable Codings";
    near(
        value(&t, codings, "plan / 3", "Parameter coding / (1)"),
        -1.0,
        1e-12,
    );
    near(value(&t, codings, "plan / 3", "Frequency"), 22.0, 0.0);
    let block0 = t
        .iter()
        .find(|t| t.title == "Omnibus Tests of Model Coefficients")
        .unwrap();
    near(num(&block0.rows[0][0]), 275.8461041115, 1e-9);
    let omnibus = "Omnibus Tests of Model Coefficients";
    near(
        value(&t, omnibus, "Step 1", "-2 Log Likelihood"),
        261.3617866911,
        1e-9,
    );
    near(
        value(&t, omnibus, "Step 1", "Overall (score) / Chi-square"),
        15.64687006851,
        1e-7,
    );
    let eq = "Variables in the Equation";
    near(
        value(&t, eq, "Step 1 / plan(1)", "B"),
        0.80632561355487,
        1e-6,
    );
    near(
        value(&t, eq, "Step 1 / plan(2)", "B"),
        -0.19153675560431,
        1e-6,
    );
    near(value(&t, eq, "Step 1 / spend", "B"), 0.01195809997402, 1e-6);
    near(
        value(&t, eq, "Step 1 / plan(1)", "SE"),
        0.22676763084064,
        1e-6,
    );
    near(
        value(&t, eq, "Step 1 / spend", "SE"),
        0.01583652715434,
        1e-6,
    );
    near(value(&t, eq, "Step 1 / plan", "Wald"), 13.00684550483, 1e-6);
    near(value(&t, eq, "Step 1 / plan", "df"), 2.0, 0.0);
    near(
        value(&t, eq, "Step 1 / spend", "95% CI for Exp(B) / Lower"),
        0.981099965587,
        1e-6,
    );
    near(
        value(&t, eq, "Step 1 / spend", "95% CI for Exp(B) / Upper"),
        1.043934891275,
        1e-6,
    );
    near(
        value(&t, "Covariate Means", "spend", "Mean"),
        39.31875,
        1e-12,
    );
    // R's survfit: stype=1 survival; its SE as survival times the std.err of stype=2 (the
    // Breslow cumulative hazard); the cumulative hazard as -log of that survival; the baseline at
    // covariates 0 as that hazard times exp(-mean'b)
    let table = t.iter().find(|t| t.title == "Survival Table").unwrap();
    for (time, surv, se, cum, base) in [
        (
            1.0,
            0.9874005787447,
            0.01255390643498,
            0.01267946702765,
            0.007634196160295,
        ),
        (
            4.0,
            0.8300671419473,
            0.04336873648636,
            0.18624868755082,
            0.112138705219979,
        ),
        (
            24.0,
            0.1327410328197,
            0.07082910160382,
            2.01935517052236,
            1.215836080132693,
        ),
    ] {
        let row = row_of(table, time);
        near(num(&row[1]), base, 1e-6);
        near(num(&row[2]), surv, 1e-6);
        near(num(&row[3]), se, 1e-6);
        near(num(&row[4]), cum, 1e-6);
    }
}

#[test]
fn strata_and_indicator_coding_match_r() {
    let t = tables(&format!(
        "COXREG months WITH plan spend /STATUS=ended(1) /STRATA=site
          /CATEGORICAL=plan /CONTRAST(plan)=INDICATOR(1) /PRINT=BASELINE {TIGHT}"
    ));
    let eq = "Variables in the Equation";
    near(
        value(&t, eq, "Step 1 / plan(1)", "B"),
        -1.09342062977244,
        1e-6,
    );
    near(
        value(&t, eq, "Step 1 / plan(2)", "B"),
        -1.39369105486327,
        1e-6,
    );
    near(value(&t, eq, "Step 1 / spend", "B"), 0.01198165733053, 1e-6);
    near(
        value(&t, eq, "Step 1 / plan(2)", "SE"),
        0.43813900487990,
        1e-6,
    );
    let omnibus = "Omnibus Tests of Model Coefficients";
    near(
        value(&t, omnibus, "Step 1", "-2 Log Likelihood"),
        206.7122407939,
        1e-9,
    );
    near(
        value(&t, omnibus, "Step 1", "Overall (score) / Chi-square"),
        15.48495506693,
        1e-7,
    );
    let second: Vec<&Table> = t.iter().filter(|t| t.title == "Survival Table").collect();
    assert_eq!(second.len(), 2);
    assert_eq!(second[1].caption.as_deref(), Some("site = 2"));
    for (time, surv, se, cum, base) in [
        (
            1.0,
            0.9732315578193,
            0.02634193351450,
            0.02713324173944,
            0.03719824830913,
        ),
        (
            3.0,
            0.8899989623795,
            0.05104883560663,
            0.11653498212236,
            0.15976333544354,
        ),
    ] {
        let row = row_of(second[1], time);
        near(num(&row[1]), base, 1e-6);
        near(num(&row[2]), surv, 1e-6);
        near(num(&row[3]), se, 1e-6);
        near(num(&row[4]), cum, 1e-6);
    }
}

#[test]
fn case_weights_match_r() {
    let t = tables(&format!(
        "WEIGHT BY w.\nCOXREG months WITH plan spend /STATUS=ended(1) /CATEGORICAL=plan {TIGHT}"
    ));
    let eq = "Variables in the Equation";
    near(
        value(&t, eq, "Step 1 / plan(1)", "B"),
        0.859658454310029,
        1e-6,
    );
    near(
        value(&t, eq, "Step 1 / spend", "B"),
        0.007642202377226,
        1e-6,
    );
    // R gives a robust variance with fractional weights; this is its naive.var
    near(
        value(&t, eq, "Step 1 / plan(1)", "SE"),
        0.22813403591715,
        1e-6,
    );
    let omnibus = "Omnibus Tests of Model Coefficients";
    near(
        value(&t, omnibus, "Step 1", "-2 Log Likelihood"),
        263.4758497895,
        1e-9,
    );
    near(
        value(&t, omnibus, "Step 1", "Overall (score) / Chi-square"),
        17.90407146196,
        1e-7,
    );
}

#[test]
fn saved_case_statistics_match_r() {
    let mut engine = Engine::default();
    run(
        &mut engine,
        &format!(
            "{DATA}COXREG months WITH plan spend /STATUS=ended(1) /STRATA=site /CATEGORICAL=plan
              /SAVE=SURVIVAL SE HAZARD LML XBETA DFBETA PRESID {TIGHT}"
        ),
    );
    let sur = values(&engine, "SUR_1");
    let se = values(&engine, "SE_1");
    let haz = values(&engine, "HAZ_1");
    let lml = values(&engine, "LML_1");
    let xbe = values(&engine, "XBE_1");
    let dfb: Vec<Vec<Option<f64>>> = (1..=3)
        .map(|j| values(&engine, &format!("DFB{j}_1")))
        .collect();
    let pre: Vec<Vec<Option<f64>>> = (1..=3)
        .map(|j| values(&engine, &format!("PRE{j}_1")))
        .collect();
    // survival and its SE as in the survival table; the hazard as -log of the survival; R's
    // dfbeta is the same one-step change b minus b without the case
    for (k, s, e, h, x, d) in [
        (
            0,
            0.6719788249421,
            0.1090770319731,
            0.3975284494582,
            0.9349537470563,
            [0.013415366066110, -0.012918713287043, 0.001335738627765],
        ),
        (
            2,
            0.5072951132551,
            0.1308788518884,
            0.6786623673061,
            -0.3645513888012,
            [0.025406704831356, -0.048455559340689, 0.001411432530885],
        ),
        (
            39,
            0.4226815063249,
            0.1671619470977,
            0.8611363236679,
            -0.8074035361253,
            [0.014816064687226, 0.039606532418409, 0.002551811212496],
        ),
    ] {
        near(sur[k].unwrap(), s, 1e-6);
        near(se[k].unwrap(), e, 1e-6);
        near(haz[k].unwrap(), h, 1e-6);
        near(lml[k].unwrap(), h.ln(), 1e-6);
        near(xbe[k].unwrap(), x, 1e-6);
        for j in 0..3 {
            near(dfb[j][k].unwrap(), d[j], 1e-5);
        }
    }
    // Schoenfeld residuals of an event (R names its rows by time; ties share the risk-set
    // mean, which gives case 1's row); none for a censored case or a dropped one
    for (j, r) in [0.37305249926835, -0.09010014693505, 8.45163331843301]
        .into_iter()
        .enumerate()
    {
        near(pre[j][0].unwrap(), r, 1e-6);
        assert_eq!(pre[j][2], None);
    }
    assert_eq!(sur[64], None);
}

#[test]
fn forward_stepwise_scores_match_r() {
    let t = tables(&format!(
        "COXREG months WITH plan spend site /STATUS=ended(1) /CATEGORICAL=plan /METHOD=FSTEP(LR) {TIGHT}"
    ));
    let not_in = "Variables not in the Equation";
    // block 0: score tests at b = 0
    let block0 = t.iter().find(|t| t.title == not_in).unwrap();
    let keys = row_keys(block0);
    let at = |key: &str| num(&block0.rows[keys.iter().position(|k| k == key).unwrap()][2]);
    near(at("Step 0 / plan"), 15.08410446512, 1e-7);
    near(at("Step 0 / spend"), 1.115641647733, 1e-7);
    near(at("Step 0 / site"), 0.2327510716202, 1e-7);
    // plan enters; spend and site stay out
    near(
        value(&t, not_in, "Step 1 / spend", "Score"),
        0.5714025873041,
        1e-6,
    );
    near(
        value(&t, not_in, "Step 1 / site", "Score"),
        1.106055238518,
        1e-6,
    );
    near(
        value(&t, not_in, "Step 1 / Residual Chi Square", "Score"),
        1.817669835563,
        1e-6,
    );
    let omnibus = "Omnibus Tests of Model Coefficients";
    near(
        value(&t, omnibus, "Step 1", "-2 Log Likelihood"),
        261.931985375,
        1e-9,
    );
    let eq = "Variables in the Equation";
    near(
        value(&t, eq, "Step 1 / plan(1)", "B"),
        0.8112524943775,
        1e-6,
    );
    assert!(
        t.iter()
            .filter(|t| t.title == eq)
            .all(|t| !row_keys(t).iter().any(|k| k.contains("spend")))
    );
}

#[test]
fn backward_removal_statistics_match_r() {
    for (method, plan, spend, site) in [
        ("COND", 14.23127448898, 0.7172620287832, 1.241851099585),
        ("WALD", 13.73579905479, 0.7147031828356, 1.243976700992),
        ("LR", 14.21798813504, 0.7172160223896, 1.241783130596),
    ] {
        let t = tables(&format!(
            "COXREG months WITH plan spend site /STATUS=ended(1) /CATEGORICAL=plan
              /METHOD=BSTEP({method}) {TIGHT}"
        ));
        let omnibus = "Omnibus Tests of Model Coefficients";
        let first = t.iter().filter(|t| t.title == omnibus).nth(1).unwrap();
        near(num(&first.rows[0][1]), 260.1200035605, 1e-9);
        if method == "WALD" {
            // the Wald statistics are the rows of Variables in the Equation
            let eq = "Variables in the Equation";
            let table = t.iter().find(|t| t.title == eq).unwrap();
            let keys = row_keys(table);
            let wald = |key: &str| num(&table.rows[keys.iter().position(|k| k == key).unwrap()][4]);
            near(wald("Step 1 / plan"), plan, 1e-6);
            near(wald("Step 1 / spend"), spend, 1e-6);
            near(wald("Step 1 / site"), site, 1e-6);
        } else {
            let removed = "Model if Term Removed";
            let table = t.iter().find(|t| t.title == removed).unwrap();
            let keys = row_keys(table);
            let loss = |key: &str| num(&table.rows[keys.iter().position(|k| k == key).unwrap()][2]);
            near(loss("Step 1 / plan"), plan, 1e-6);
            near(loss("Step 1 / spend"), spend, 1e-6);
            near(loss("Step 1 / site"), site, 1e-6);
        }
        // spend and then site leave; plan stays
        near(
            value(&t, omnibus, "Step 3", "-2 Log Likelihood"),
            261.931985375,
            1e-9,
        );
    }
}

#[test]
fn second_block_changes_from_step_and_block() {
    let t = tables(&format!(
        "COXREG months WITH plan spend /STATUS=ended(1) /CATEGORICAL=plan
          /METHOD=ENTER plan /METHOD=ENTER spend {TIGHT}"
    ));
    let omnibus: Vec<&Table> = t
        .iter()
        .filter(|t| t.title == "Omnibus Tests of Model Coefficients")
        .collect();
    let block2 = omnibus[2];
    let column = |name: &str| {
        let c = block2
            .column_titles()
            .iter()
            .position(|t| t == name)
            .unwrap();
        num(&block2.rows[0][c])
    };
    near(column("-2 Log Likelihood"), 261.3617866911, 1e-9);
    // the overall score test of plan and spend at b = 0
    near(column("Overall (score) / Chi-square"), 15.64687006851, 1e-7);
    near(column("Overall (score) / df"), 3.0, 0.0);
    near(
        column("Change From Previous Step / Chi-square"),
        261.931985375 - 261.3617866911,
        1e-7,
    );
    near(column("Change From Previous Block / df"), 1.0, 0.0);
}

#[test]
fn time_dependent_covariate_matches_r() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}TIME PROGRAM.
COMPUTE spend_t = spend * LN(T_ + 1).
COXREG months WITH plan spend spend_t /STATUS=ended(1) /CATEGORICAL=plan /SAVE=DFBETA {TIGHT}"
        ),
    );
    // R: coxph with tt(spend) = spend * log(t + 1), and dfbeta of the counting-process form
    // collapsed by case
    let eq = "Variables in the Equation";
    near(
        value(&t, eq, "Step 1 / plan(1)", "B"),
        0.82229843031116,
        1e-6,
    );
    near(
        value(&t, eq, "Step 1 / spend", "B"),
        -0.08181003183942,
        1e-6,
    );
    near(
        value(&t, eq, "Step 1 / spend_t", "B"),
        0.04797026618358,
        1e-6,
    );
    near(
        value(&t, eq, "Step 1 / spend_t", "SE"),
        0.02818261751005,
        1e-6,
    );
    let omnibus = "Omnibus Tests of Model Coefficients";
    near(
        value(&t, omnibus, "Step 1", "-2 Log Likelihood"),
        258.3866149926,
        1e-9,
    );
    near(
        value(&t, omnibus, "Step 1", "Overall (score) / Chi-square"),
        18.67129144839,
        1e-7,
    );
    for (k, d) in [
        (
            0,
            [
                0.014993823477150,
                -0.009491832994857,
                0.004798384021318,
                -0.001449017980813,
            ],
        ),
        (
            2,
            [
                0.021571324379048,
                -0.047155556512628,
                -0.002726249658188,
                0.002118283694588,
            ],
        ),
    ] {
        for (j, expected) in d.into_iter().enumerate() {
            near(
                values(&engine, &format!("DFB{}_1", j + 1))[k].unwrap(),
                expected,
                1e-5,
            );
        }
    }
    // the codings count each case once, not once per event time
    let codings = "Categorical Variable Codings";
    near(value(&t, codings, "plan / 3", "Frequency"), 22.0, 0.0);
    // the time program ran with COXREG and is gone; its variables never reach the data
    assert!(engine.dataset().unwrap().variable("spend_t").is_err());
    assert!(run_error("COXREG months WITH spend_t /STATUS=ended(1).").contains("spend_t"));
}

#[test]
fn plots_follow_the_patterns() {
    use statscraft_engine::plot::Plot;
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}COXREG months WITH plan spend /STATUS=ended(1) /CATEGORICAL=plan
              /PLOT=SURVIVAL LML /PATTERN=spend(50) BY plan {TIGHT}"
        ),
    );
    let charts = engine.take_charts();
    let titles: Vec<&str> = charts.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Survival Function at mean of covariates",
            "Survival Function for pattern 1",
            "LML Function at mean of covariates",
            "LML Function for pattern 1",
        ]
    );
    let groups = |c: usize| match &charts[c].plot {
        Some(Plot::Points { groups, .. }) => groups.clone(),
        other => panic!("{other:?}"),
    };
    // a step: the level before and after each event time
    let mean = groups(0);
    let at4: Vec<f64> = mean[0]
        .points
        .iter()
        .filter(|p| p.x == 4.0)
        .map(|p| p.y)
        .collect();
    near(at4[1], 0.8300671419473, 1e-6);
    assert_eq!(mean[0].points[0].x, 0.0);
    // R: survfit at plan 1 (coded 1, 0) and plan 3 (-1, -1) with spend 50
    let pattern = groups(1);
    assert_eq!(pattern.len(), 3);
    assert_eq!(pattern[0].name, "plan = 1");
    for (g, expected) in [(0, 0.6333875517073), (2, 0.8956001158324)] {
        let y = pattern[g].points.iter().rfind(|p| p.x == 4.0).unwrap().y;
        near(y, expected, 1e-6);
    }
    near(
        value(&t, "Covariate Means", "spend", "Pattern 1"),
        50.0,
        0.0,
    );
}

#[test]
fn a_variable_named_t_is_an_ordinary_covariate_without_a_program() {
    let t = tables("COMPUTE T_ = spend.\nCOXREG months WITH T_ /STATUS=ended(1).");
    near(
        value(
            &t,
            "Case Processing Summary",
            "Cases dropped / Cases with missing values",
            "N",
        ),
        1.0,
        0.0,
    );
}

#[test]
fn errors_and_unsupported_parts() {
    assert!(run_error("COXREG months WITH spend /STATUS=plan('a').").contains("numbers"));
    assert!(run_error("COXREG months WITH months /STATUS=ended(1).").contains("survival time"));
    assert!(run_error("COXREG months WITH spend /STATUS=ended(9).").contains("at least one event"));
    assert!(
        run_error("COXREG months WITH spend /STATUS=ended(1) /PATTERN=plan(1).")
            .contains("not a covariate")
    );
    assert!(
        run_error(
            "TIME PROGRAM.\nCOMPUTE z = spend * T_.\nCOXREG months WITH z T_ /STATUS=ended(1)."
        )
        .contains("T_")
    );
}

#[test]
fn null_model_gives_the_initial_likelihood_and_the_baseline() {
    let t = tables("COXREG months /STATUS=ended(1) /PRINT=BASELINE.");
    let block0 = t
        .iter()
        .find(|t| t.title == "Omnibus Tests of Model Coefficients")
        .unwrap();
    // the case missing only on spend is in: R's coxph with no covariates on 65 cases
    near(num(&block0.rows[0][0]), 284.373710197, 1e-9);
    // without covariates the baseline survival is the Kaplan-Meier estimate (R's survfit)
    let table = t.iter().find(|t| t.title == "Survival Table").unwrap();
    near(num(&row_of(table, 5.0)[2]), 0.7076923076923, 1e-12);
    // no covariate, so no Covariate Means table
    assert!(t.iter().all(|t| t.title != "Covariate Means"));
}

#[test]
fn a_time_program_may_change_a_covariate_of_the_data() {
    // R: the counting-process form with spend + 10 after month 12
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}SELECT IF NOT MISSING(spend).
TIME PROGRAM.
IF (T_ > 12) spend = spend + 10.
COXREG months WITH spend /STATUS=ended(1) {TIGHT}"
        ),
    );
    let eq = "Variables in the Equation";
    near(value(&t, eq, "Step 1 / spend", "B"), 0.01687282043637, 1e-6);
    // the data keeps its own values
    assert_eq!(values(&engine, "spend")[0], Some(51.7));
    // a missing value from the program for a case missing on what the program reads: the case
    // is left out
    let t = tables(
        "TIME PROGRAM.\nCOMPUTE spend = spend + T_.\nCOXREG months WITH spend /STATUS=ended(1).",
    );
    near(
        value(
            &t,
            "Case Processing Summary",
            "Cases dropped / Cases with missing values",
            "N",
        ),
        1.0,
        0.0,
    );
    // also when the program only sometimes replaces the value
    let t = tables(
        "TIME PROGRAM.\nIF (T_ > 12) spend = 10.\nCOXREG months WITH spend /STATUS=ended(1).",
    );
    near(
        value(
            &t,
            "Case Processing Summary",
            "Cases dropped / Cases with missing values",
            "N",
        ),
        1.0,
        0.0,
    );
    // otherwise it is an error
    assert!(
        run_error("TIME PROGRAM.\nCOMPUTE spend_t = $SYSMIS * T_.\nCOXREG months WITH spend_t /STATUS=ended(1).")
            .contains("missing")
    );
}

#[test]
fn a_covariate_constant_within_strata_is_left_out() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}COMPUTE size = site * 0.1.\nCOXREG months WITH spend size /STATUS=ended(1) /STRATA=site."
        ),
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("size is a linear combination"))
    );
    let eq = t
        .iter()
        .find(|t| t.title == "Variables in the Equation")
        .unwrap();
    assert!(row_keys(eq).iter().all(|k| !k.contains("size")));
}

#[test]
fn backward_stepping_may_remove_every_term() {
    // site alone has a score p of 0.63, above POUT, so BSTEP takes it out again
    let t = tables(&format!(
        "COXREG months WITH site /STATUS=ended(1) /METHOD=BSTEP(LR) {TIGHT}"
    ));
    let omnibus = "Omnibus Tests of Model Coefficients";
    // back at the null model of the 65 cases valid on site
    near(
        value(&t, omnibus, "Step 2", "-2 Log Likelihood"),
        284.373710197,
        1e-9,
    );
}

#[test]
fn time_program_edge_cases() {
    // CLEAR TRANSFORMATIONS drops a waiting time program too
    assert!(
        run_error(
            "TIME PROGRAM.\nCOMPUTE spend_t = spend * T_.\nCLEAR TRANSFORMATIONS.\n\
             COXREG months WITH spend_t /STATUS=ended(1)."
        )
        .contains("spend_t")
    );
    // so does any other procedure that reads the data
    assert!(
        run_error(
            "TIME PROGRAM.\nCOMPUTE spend_t = spend * T_.\nDESCRIPTIVES spend.\n\
             COXREG months WITH spend_t /STATUS=ended(1)."
        )
        .contains("spend_t")
    );
    // and any other command that reads the data
    assert!(
        run_error(
            "TIME PROGRAM.\nCOMPUTE spend_t = spend * T_.\nEXECUTE.\n\
             COXREG months WITH spend_t /STATUS=ended(1)."
        )
        .contains("spend_t")
    );
    // as does a procedure such as LOGISTIC REGRESSION
    assert!(
        run_error(
            "TIME PROGRAM.\nCOMPUTE spend_t = spend * T_.\n\
             LOGISTIC REGRESSION site WITH months.\nCOXREG months WITH spend_t /STATUS=ended(1)."
        )
        .contains("spend_t")
    );
    // a COXREG that stops with an error leaves the program for the corrected one
    let mut engine = Engine::default();
    run(
        &mut engine,
        &format!("{DATA}TIME PROGRAM.\nCOMPUTE spend_t = spend * LN(T_ + 1).\n"),
    );
    let (failing, errors) = parse("COXREG months WITH spend_t /STATUS=nothing(1).\n");
    assert!(errors.is_empty(), "{errors:?}");
    engine.execute(&failing[0].command).unwrap_err();
    let last = run(
        &mut engine,
        &format!(
            "COXREG months WITH plan spend spend_t /STATUS=ended(0.5 THRU 1.5) /CATEGORICAL=plan {TIGHT}"
        ),
    );
    near(
        value(&last, "Variables in the Equation", "Step 1 / spend_t", "B"),
        0.04797026618358,
        1e-6,
    );
    // an open LOOP, and PRINT, are errors in a program
    assert!(
        run_error(
            "TIME PROGRAM.\nCOMPUTE spend_t = spend.\nLOOP #i = 1 TO 2.\nCOMPUTE spend_t = spend_t * T_.\n\
             COXREG months WITH spend_t /STATUS=ended(1)."
        )
        .contains("not closed")
    );
    assert!(
        run_error(
            "TIME PROGRAM.\nCOMPUTE spend_t = spend * T_.\nPRINT / spend_t.\n\
             COXREG months WITH spend_t /STATUS=ended(1)."
        )
        .contains("PRINT")
    );
    for pass in [
        "DO IF (spend > 0).\nCOMPUTE before = LAG(spend).\nEND IF.",
        "COMPUTE #running = #running + spend.",
    ] {
        assert!(
            run_error(&format!(
                "TIME PROGRAM.\n{pass}\nCOMPUTE spend_t = spend * T_.\n\
                 COXREG months WITH spend_t /STATUS=ended(1)."
            ))
            .contains("the previous row can represent a different event time or case")
        );
    }
    assert!(
        run_error(
            "TIME PROGRAM.\nSELECT IF ($CASENUM <> 1).\n\
             COMPUTE spend_t = $CASENUM * T_.\nCOXREG months WITH spend_t /STATUS=ended(1)."
        )
        .contains("the transformations cannot add or drop cases")
    );
    // a case missing on a variable the program reads is dropped, not an error
    let t = tables(
        "TIME PROGRAM.\nCOMPUTE spend_t = spend * T_.\nCOXREG months WITH spend_t /STATUS=ended(1).",
    );
    near(
        value(
            &t,
            "Case Processing Summary",
            "Cases dropped / Cases with missing values",
            "N",
        ),
        1.0,
        0.0,
    );
    // a program that never changes the covariate is not used, and the case missing on spend is
    // dropped as usual
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}TIME PROGRAM.\nIF (T_ > 1000) spend = 1.\n\
             COXREG months WITH plan spend /STATUS=ended(1) /CATEGORICAL=plan {TIGHT}"
        ),
    );
    assert!(engine.warnings().iter().any(|w| w.contains("changes none")));
    near(
        value(&t, "Variables in the Equation", "Step 1 / spend", "B"),
        0.01195809997402,
        1e-6,
    );
}

#[test]
fn string_categories_in_a_pattern_and_dfbeta_out_of_the_model() {
    let mut engine = Engine::default();
    run(
        &mut engine,
        &format!(
            "{DATA}STRING tier (A6).
RECODE plan (1='basic') (2='plus') (ELSE='top') INTO tier.
COXREG months WITH tier spend site /STATUS=ended(1) /METHOD=FSTEP(LR)
  /PLOT=SURVIVAL /PATTERN=tier('plus') /SAVE=DFBETA {TIGHT}"
        ),
    );
    // tier is the only term in the final model: spend and site have empty DFBETA columns
    assert!(values(&engine, "DFB1_1")[0].is_some());
    assert!(values(&engine, "DFB3_1").iter().all(Option::is_none));
    assert_eq!(engine.take_charts().len(), 2);
}

#[test]
fn covariate_lists_take_to() {
    // plan TO site spans plan, spend and site in the data
    let t = tables(&format!(
        "COXREG months WITH plan TO site /STATUS=ended(9) /STATUS=ended(1)
          /CATEGORICAL=plan /METHOD=BSTEP(WALD) {TIGHT}"
    ));
    let omnibus = "Omnibus Tests of Model Coefficients";
    near(
        value(&t, omnibus, "Step 1", "-2 Log Likelihood"),
        260.1200035605,
        1e-9,
    );
}

#[test]
fn an_entered_term_never_pushes_out_one_already_in() {
    // first is plan 1 as a 0/1 column; INDICATOR(3) codes plan(1) the same way, so when plan
    // enters after first, plan(1) is the redundant column, not first
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}COMPUTE first = plan = 1.
COXREG months WITH first plan /STATUS=ended(1) /CATEGORICAL=plan /CONTRAST(plan)=INDICATOR(3)
  /METHOD=ENTER first /METHOD=ENTER plan {TIGHT}"
        ),
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.starts_with("plan(1) is a linear"))
    );
    let eq = "Variables in the Equation";
    let table = t.iter().rfind(|t| t.title == eq).unwrap();
    assert!(row_keys(table).iter().any(|k| k == "Step 1 / first"));
}

#[test]
fn time_program_casenum_uses_file_positions_with_and_without_filter() {
    let program = "TIM PROG.
COMPUTE c_t = MOD($CASENUM, 3) * LN(T_ + 1).
COXREG months WITH spend c_t /STATUS=ended(1)";
    // R coxph with Breslow ties on counting-process rows. Each row uses its source
    // case's position and the event time at the end of the interval.
    for (setup, b, se, deviance) in [
        ("", 0.04810695905422, 0.09498847628093, 274.4667192985113),
        (
            "COMPUTE keep = site = 2 AND $CASENUM <= 64.\nFILTER BY keep.\n",
            -0.09830178014494,
            0.13875654568564,
            108.5211705340815,
        ),
    ] {
        let t = tables(&format!("{setup}{program} {TIGHT}"));
        let eq = "Variables in the Equation";
        near(value(&t, eq, "Step 1 / c_t", "B"), b, 1e-6);
        near(value(&t, eq, "Step 1 / c_t", "SE"), se, 1e-6);
        near(
            value(
                &t,
                "Omnibus Tests of Model Coefficients",
                "Step 1",
                "-2 Log Likelihood",
            ),
            deviance,
            1e-8,
        );
    }
}

#[test]
fn time_program_casenum_replays_vectors_in_filtered_split_groups() {
    use statscraft_engine::session::Session;

    let mut waiting = Session::default();
    waiting
        .run(
            &format!(
                "{DATA}COMPUTE keep = MOD($CASENUM, 5) <> 0 AND $CASENUM <= 64.
FILTER BY keep.
SPLIT FILE SEPARATE BY site.
COMPUTE feed = 0.
VECTOR bins = spend TO site.
TIME PROGRAM.
COMPUTE #slot = 1 + MOD($CASENUM, 2).
COMPUTE c_t = MOD($CASENUM, 3) * LN(T_ + 1) + bins(#slot) / 20 + feed.
IF ($CASENUM = 54) c_t = 3.5."
            ),
            None,
        )
        .unwrap();
    let settings = waiting.settings_syntax();
    assert!(settings.contains("VECTOR bins = spend TO site."));
    let mut restored = Session::with_dataset(waiting.dataset().cloned());
    restored.restore_settings(&settings).unwrap();
    for session in [&mut waiting, &mut restored] {
        // These edits are outside the saved program. Removing case 64 during the fit
        // removes site 2's first event time and leaves case 33 censored before any event.
        session
            .run(
                "IF ($CASENUM = 33) months = 1.5.\nIF ($CASENUM = 64) feed = $SYSMIS.",
                None,
            )
            .unwrap();
        let result = session
            .run(
                &format!("COXREG months WITH spend c_t /STATUS=ended(1) /SAVE=DFBETA {TIGHT}"),
                None,
            )
            .unwrap();
        let t: Vec<Table> = crate::common::tables(&result)
            .into_iter()
            .cloned()
            .collect();
        // R coxph on each site's counting-process rows after filtering and removing
        // case 64. Case 54 uses 3.5 in every interval it contributes.
        for (site, b, se, deviance) in [
            (1, -0.02630706639744, 0.13858175898876, 79.36845246136767),
            (2, -0.04537248308836, 0.13969340651778, 77.6188005109352),
        ] {
            let eq = format!("Variables in the Equation (site = {site})");
            let omnibus = format!("Omnibus Tests of Model Coefficients (site = {site})");
            near(value(&t, &eq, "Step 1 / c_t", "B"), b, 1e-6);
            near(value(&t, &eq, "Step 1 / c_t", "SE"), se, 1e-6);
            near(
                value(&t, &omnibus, "Step 1", "-2 Log Likelihood"),
                deviance,
                1e-8,
            );
        }
        assert_eq!(
            value(
                &t,
                "Case Processing Summary (site = 2)",
                "Cases dropped / Censored cases before the earliest event in a stratum",
                "N",
            ),
            1.0,
        );
        let dataset = session.dataset().unwrap();
        let dfb = dataset.variable("DFB2_1").unwrap().numeric().unwrap();
        near(dfb.get(53).unwrap(), 0.00885091954479, 1e-6);
        assert_eq!(dfb.get(32), None);
        assert_eq!(dfb.get(63), None);
        assert!(dataset.variable_index("c_t").is_none());
    }
}

#[test]
fn compute_domain_warnings_use_source_cases_across_split_time_programs() {
    use statscraft_engine::session::Session;

    let result = Session::default()
        .run(
            &format!(
                "{DATA}COMPUTE keep = MOD($CASENUM, 5) <> 0.
FILTER BY keep.
SPLIT FILE SEPARATE BY site.
TIME PROGRAM.
IF ($CASENUM = 4 OR $CASENUM = 54) bad = SQRT(-T_).
COMPUTE timed = spend * LN(T_ + 1).
COXREG months WITH spend timed /STATUS=ended(1) {TIGHT}"
            ),
            None,
        )
        .unwrap();
    let last = result.commands.last().unwrap();
    let warnings: Vec<_> = last
        .warnings
        .iter()
        .filter(|warning| warning.contains("domain errors"))
        .collect();
    assert_eq!(
        warnings,
        ["Numeric domain errors produced system-missing results for SQRT in 2 cases."]
    );
    assert_eq!(
        last.tables
            .iter()
            .filter(|t| t.title.starts_with("Variables in the Equation"))
            .count(),
        2
    );
}

#[test]
fn a_time_program_may_use_vectors() {
    // the same model as time_dependent_covariate_matches_r, written with a vector
    let t = tables(&format!(
        "VECTOR money = spend TO spend.
TIME PROGRAM.
COMPUTE spend_t = money(1) * LN(T_ + 1).
COXREG months WITH plan spend spend_t /STATUS=ended(1) /CATEGORICAL=plan {TIGHT}"
    ));
    near(
        value(&t, "Variables in the Equation", "Step 1 / spend_t", "B"),
        0.04797026618358,
        1e-6,
    );
}

#[test]
fn summary_keeps_a_line_per_step_and_strings_use_eight_characters() {
    let t = tables(&format!(
        "STRING tier (A12).
RECODE plan (1='standard-one') (2='standard-two') (ELSE='premium') INTO tier.
VALUE LABELS tier 'standard-one' 'Standard plan'.
COXREG months WITH tier spend site /STATUS=ended(1) /METHOD=BSTEP(LR) /PRINT=SUMMARY
  /PLOT=SURVIVAL /PATTERN=tier('standard-two') {TIGHT}"
    ));
    // standard-one and standard-two share their first eight characters: two categories
    let codings = t
        .iter()
        .find(|t| t.title == "Categorical Variable Codings")
        .unwrap();
    assert_eq!(codings.rows.len(), 2);
    assert!(
        row_keys(codings)
            .iter()
            .any(|k| k == "tier / Standard plan")
    );
    let omnibus = t
        .iter()
        .rfind(|t| t.title == "Omnibus Tests of Model Coefficients")
        .unwrap();
    assert!(omnibus.rows.len() > 1);
    let eq = t
        .iter()
        .rfind(|t| t.title == "Variables in the Equation")
        .unwrap();
    assert!(row_keys(eq).iter().all(|k| !k.starts_with("Step 1 ")));
}

#[test]
fn the_last_event_alone_at_risk_keeps_a_finite_hazard() {
    let t = run(
        &mut Engine::default(),
        "DATA LIST FREE /weeks failed load.
BEGIN DATA.
1 1 3  2 0 5  2 1 4  3 1 2  4 1 6  5 1 1
END DATA.
COXREG weeks WITH load /STATUS=failed(1) /PRINT=BASELINE.",
    );
    let table = t.iter().find(|t| t.title == "Survival Table").unwrap();
    let last = row_of(table, 5.0);
    assert_eq!(num(&last[2]), 0.0);
    assert!(num(&last[4]).is_finite() && num(&last[4]) > 0.0);
}

// OUTFILE COEFF writes the coefficients of the final model, one record per column, and TABLE the
// survival table of every stratum, at the baseline (covariates 0), at the covariate means and for
// each line of PATTERN. The numbers are those of the printed tables and of R's survfit, spelled
// out in the tests above.
#[test]
fn outfile_writes_the_coefficients_and_the_survival_table() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}DATASET DECLARE coef.\nDATASET DECLARE surv.\n\
             COXREG months WITH plan spend /STATUS=ended(1) /CATEGORICAL=plan
              /PRINT=BASELINE /PATTERN=spend(50) BY plan {TIGHT}\n\
             COXREG months WITH plan spend /STATUS=ended(1) /CATEGORICAL=plan
              /PATTERN=spend(50) BY plan
              /OUTFILE=COEFF(coef) TABLE(surv) {TIGHT}"
        ),
    );
    drop(t);
    let tables = run(
        &mut engine,
        "COXREG months WITH plan spend /STATUS=ended(1) /CATEGORICAL=plan /PRINT=BASELINE
          /CRITERIA=BCON(1E-12) LCON(0) ITERATE(50).",
    );
    // the coefficients: R's coxph with the deviation coding and Breslow ties
    run(&mut engine, "DATASET ACTIVATE coef.");
    let data = engine.dataset().unwrap();
    assert_eq!(data.case_count(), 3);
    let b = values(&engine, "B");
    let se = values(&engine, "SE");
    for (k, (want_b, want_se)) in [
        (0.8063256135549, 0.2267676308406),
        (-0.1915367556043, 0.2570577029169),
        (0.0119580999740, 0.0158365271543),
    ]
    .into_iter()
    .enumerate()
    {
        near(b[k].unwrap(), want_b, 1e-6);
        near(se[k].unwrap(), want_se, 1e-6);
    }
    // the same numbers as the Variables in the Equation table
    let eq = "Variables in the Equation";
    for (k, row) in ["Step 1 / plan(1)", "Step 1 / plan(2)", "Step 1 / spend"]
        .into_iter()
        .enumerate()
    {
        near(
            values(&engine, "WALD")[k].unwrap(),
            value(&tables, eq, row, "Wald"),
            1e-9,
        );
        near(
            values(&engine, "SIG")[k].unwrap(),
            value(&tables, eq, row, "Sig."),
            1e-9,
        );
        near(
            values(&engine, "EXPB")[k].unwrap(),
            value(&tables, eq, row, "Exp(B)"),
            1e-9,
        );
        assert_eq!(values(&engine, "DF")[k], Some(1.0));
    }
    // the survival table: one record per event time (R: 16 distinct event times of 39 events)
    run(&mut engine, "DATASET ACTIVATE surv.");
    let time = values(&engine, "TIME_");
    assert_eq!(time.len(), 16);
    let row = |t: f64| time.iter().position(|x| *x == Some(t)).unwrap();
    let col = |name: &str, t: f64| values(&engine, name)[row(t)].unwrap();
    // R's survfit at the means: survival, its standard error and the cumulative hazard
    for (at, surv, se, cum, base) in [
        (
            1.0,
            0.9874005787447,
            0.01255390643498,
            0.01267946702765,
            0.007634196160295,
        ),
        (
            4.0,
            0.8300671419473,
            0.04336873648636,
            0.18624868755082,
            0.112138705219979,
        ),
    ] {
        near(col("SURVIVAL_M", at), surv, 1e-6);
        near(col("SE_M", at), se, 1e-6);
        near(col("HAZARD_M", at), cum, 1e-6);
        near(col("HAZARD_0", at), base, 1e-6);
        near(col("SURVIVAL_0", at), (-base).exp(), 1e-6);
    }
    // R's survfit at plan 1 and plan 3 with spend 50 (lines 1 and 3 of PATTERN ... BY plan)
    near(col("SURVIVAL_1", 4.0), 0.6333875517073, 1e-6);
    near(col("SURVIVAL_3", 4.0), 0.8956001158324, 1e-6);
    assert!(values(&engine, "SURVIVAL_2")[row(4.0)].is_some());
    assert!(engine.dataset().unwrap().variable("SURVIVAL_4").is_err());
}

// OUTFILE PARAMETER writes our JSON model file: the name, coefficient and mean of every covariate
// column of the final model. Expected values: lab/oracles/doc-coxreg-1/parameter.R (coxph with
// Breslow ties on the deviation-coded columns, and the column means of the cases used). Under
// SPLIT FILE no file is written, with a warning.
#[test]
fn outfile_parameter_writes_the_coefficients_and_means_as_a_model_file() {
    let dir = std::env::temp_dir().join(format!("statscraft-coxreg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    run(
        &mut Engine::default(),
        &format!(
            "{DATA}CD '{}'.\nCOXREG months WITH plan spend /STATUS=ended(1) /CATEGORICAL=plan\n\
             /OUTFILE=PARAMETER('cox.json') {TIGHT}",
            dir.display()
        ),
    );
    let model: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("cox.json")).unwrap()).unwrap();
    assert_eq!(model["format"], "statscraft-coxreg-model");
    assert_eq!(model["time"], "months");
    let parameters = model["parameters"].as_array().unwrap();
    assert_eq!(parameters.len(), 3);
    for (k, (name, b, mean)) in [
        ("plan(1)", 0.8063256136499, 0.03125),
        ("plan(2)", -0.1915367558213, -0.0625),
        ("spend", 0.0119580999743, 39.31875),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(parameters[k]["name"], name);
        near(parameters[k]["estimate"].as_f64().unwrap(), b, 1e-6);
        near(parameters[k]["mean"].as_f64().unwrap(), mean, 1e-9);
    }
    let mut engine = Engine::default();
    run(
        &mut engine,
        &format!(
            "{DATA}CD '{}'.\nSORT CASES BY site.\nSPLIT FILE BY site.\n\
             COXREG months WITH spend /STATUS=ended(1) /OUTFILE=PARAMETER('split.json').",
            dir.display()
        ),
    );
    assert!(!dir.join("split.json").exists());
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("OUTFILE PARAMETER is not written under SPLIT FILE")),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn outfile_table_has_a_record_per_stratum_and_event_time() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}DATASET DECLARE surv.\n\
             COXREG months WITH plan spend /STATUS=ended(1) /STRATA=site
              /CATEGORICAL=plan /CONTRAST(plan)=INDICATOR(1) /PRINT=BASELINE
              /OUTFILE=TABLE(surv) {TIGHT}"
        ),
    );
    let printed: Vec<&Table> = t.iter().filter(|t| t.title == "Survival Table").collect();
    assert_eq!(printed.len(), 2);
    run(&mut engine, "DATASET ACTIVATE surv.");
    let site = values(&engine, "site");
    let time = values(&engine, "TIME_");
    let hazard = values(&engine, "HAZARD_M");
    assert_eq!(site.len(), printed[0].rows.len() + printed[1].rows.len());
    // the records of each stratum, in time order, are the rows of its printed table
    let mut at = 0;
    for (s, table) in printed.iter().enumerate() {
        for row in &table.rows {
            assert_eq!(site[at], Some(s as f64 + 1.0));
            near(time[at].unwrap(), num(&row[0]), 1e-12);
            near(hazard[at].unwrap(), num(&row[4]), 1e-9);
            at += 1;
        }
    }
    // no PATTERN: the baseline and the means only
    assert!(engine.dataset().unwrap().variable("SURVIVAL_1").is_err());
}

#[test]
fn a_waiting_time_program_warns_once_per_unsavable_program() {
    use statscraft_engine::session::{RunResult, Session};
    let mut session = Session::default();
    session.run(DATA, None).unwrap();
    let program = "TIME PROGRAM.\nCOMPUTE risk = spend * LN(T_ + LENGTH('north\nsouth')).";
    let warnings = |result: RunResult| {
        result
            .commands
            .iter()
            .flat_map(|c| &c.warnings)
            .filter(|w| w.contains("TIME PROGRAM") && w.contains("session file"))
            .count()
    };
    assert_eq!(warnings(session.check(program, None).unwrap()), 1);
    assert_eq!(warnings(session.run(program, None).unwrap()), 1);
    let failed = format!("{program}\nCOXREG months WITH nonexistent /STATUS=ended(1).");
    assert!(session.run(&failed, None).is_err());
    assert_eq!(warnings(session.run("SET FORMAT=F6.1.", None).unwrap()), 0);
    assert_eq!(warnings(session.run(program, None).unwrap()), 1);
    assert!(!session.settings_syntax().contains("TIME PROGRAM"));
    let cox = "COXREG months WITH risk /STATUS=ended(1).";
    assert_eq!(warnings(session.run(cox, None).unwrap()), 0);
    assert!(session.run(cox, None).is_err());
}

#[test]
fn a_waiting_time_program_stays_for_the_coxreg_of_a_later_run() {
    use crate::common::tables as of;
    use statscraft_engine::session::Session;
    let program = "TIME PROGRAM.\nCOMPUTE spend_t = spend * LN(T_ + 1).";
    let cox = "COXREG months WITH spend_t /STATUS=ended(1).";
    let equation = |session: &mut Session, source: &str| {
        let result = session.run(source, None).unwrap();
        let table = of(&result)
            .into_iter()
            .find(|t| t.title == "Variables in the Equation")
            .cloned()
            .expect("the equation");
        table.rows
    };
    let mut one = Session::default();
    one.run(DATA, None).unwrap();
    let expected = equation(&mut one, &format!("{program}\n{cox}"));

    // the end of the run that gave the program leaves it waiting, also through a run that
    // stops at an error (the session goes back to how it was before that run)
    let mut later = Session::default();
    later.run(DATA, None).unwrap();
    later.run(program, None).unwrap();
    assert!(
        later
            .run(
                "COXREG months WITH spend_t nonexistent /STATUS=ended(1).",
                None
            )
            .is_err()
    );
    assert_eq!(equation(&mut later, cox), expected);
    // COXREG used it up
    assert!(later.run(cox, None).is_err());

    // the session file keeps it as syntax: a new session that reads it back has the program
    let mut saved = Session::default();
    saved.run(DATA, None).unwrap();
    saved.run(program, None).unwrap();
    let text = saved.settings_syntax();
    assert_eq!(
        text,
        "TIME PROGRAM.\nCOMPUTE spend_t = spend * LN ( T_ + 1 ).\n"
    );
    let mut next = Session::with_dataset(saved.dataset().cloned());
    next.restore_settings(&text).unwrap();
    assert_eq!(next.settings_syntax(), text);
    assert_eq!(equation(&mut next, cox), expected);

    // a vector defined before the program goes into the file with it
    let mut vector = Session::default();
    vector.run(DATA, None).unwrap();
    vector
        .run(
            "VECTOR s = spend TO site.\nTIME PROGRAM.\nCOMPUTE spend_t = s(1) * LN(T_ + 1).",
            None,
        )
        .unwrap();
    let text = vector.settings_syntax();
    assert_eq!(
        text,
        "TIME PROGRAM.\nVECTOR s = spend TO site.\nCOMPUTE spend_t = s ( 1 ) * LN ( T_ + 1 ).\n"
    );
    let mut next = Session::with_dataset(vector.dataset().cloned());
    next.restore_settings(&text).unwrap();
    assert_eq!(equation(&mut next, cox), expected);
    assert_eq!(equation(&mut vector, cox), expected);

    // the end of the run ends the program's list: a COMPUTE in the next run changes the data
    let mut closed = Session::default();
    closed.run(DATA, None).unwrap();
    closed.run(program, None).unwrap();
    closed.run("COMPUTE other = 1.", None).unwrap();
    assert!(closed.dataset().unwrap().variable_index("other").is_some());
    assert_eq!(equation(&mut closed, cox), expected);
}
