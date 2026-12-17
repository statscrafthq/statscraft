//! NOMREG on synthetic data. The expected numbers come from an independent fit of the same
//! data by a general statistics package (multinomial logit by quasi-Newton, converged tightly),
//! with its reference category set to ours and its factor contrasts set to make the last level
//! the reference; the multinomial constant, the goodness-of-fit sums and the intercept-only
//! likelihood were written out separately from the fitted probabilities.

use crate::common::{run, run_error, values};
use statscraft_data::Values;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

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
            let parts: Vec<&str> = carried
                .iter()
                .map(String::as_str)
                .filter(|s| !s.is_empty())
                .collect();
            parts.join(" / ")
        })
        .collect()
}

fn cell<'t>(tables: &'t [Table], title: &str, row: &str, column: &str) -> &'t Cell {
    let table = tables
        .iter()
        .rev()
        .find(|t| t.title == title)
        .unwrap_or_else(|| panic!("no table {title}"));
    let r = row_keys(table)
        .iter()
        .position(|k| k == row)
        .unwrap_or_else(|| panic!("{title}: no row {row} in {:?}", row_keys(table)));
    let c = table
        .column_titles()
        .iter()
        .position(|t| t == column)
        .unwrap_or_else(|| panic!("{title}: no column {column} in {:?}", table.column_titles()));
    &table.rows[r][c]
}

fn value(tables: &[Table], title: &str, row: &str, column: &str) -> f64 {
    match cell(tables, title, row, column) {
        Cell::Number(n) => *n,
        other => panic!("{title} / {row} / {column}: not a number: {other:?}"),
    }
}

fn check(tables: &[Table], title: &str, row: &str, column: &str, expected: f64) {
    let actual = value(tables, title, row, column);
    assert!(
        (actual - expected).abs() <= 1e-6 * expected.abs().max(1.0),
        "{title} / {row} / {column}: {actual} != {expected}"
    );
}

/// How 84 invented commuters get to work: mode (1 walk, 2 bike, 3 bus), district (1 to 3, 9
/// user-missing), shift, the distance in km and a case weight w. One case lacks km, one the
/// mode, one has district 9 and one a weight of 0.
const DATA: &str = "DATA LIST FREE /mode district (F1) shift (A5) km w.
BEGIN DATA.
3 1 day 5.7 1
3 1 day 6.4 1
3 3 day 13.5 1.5
3 1 night 13.4 2
1 1 day 5.1 2
3 3 night . 1
1 2 day 1.2 1
3 1 day 9.4 2
1 1 night 8.6 1
1 1 day 9.1 0.5
3 3 day 8.7 1.5
3 3 day 6.3 1
1 2 day 8.1 1.5
3 1 day 12.2 1.5
3 3 day 10.1 0.5
1 1 day 3.9 1
3 1 night 0.9 1
. 1 day 12.5 2
2 2 night 6.5 1
3 3 night 13.2 0.5
3 3 day 13.3 1
3 3 night 9.2 1
3 2 day 13.1 2
3 2 night 7.6 1
1 1 day 7.1 1
3 2 night 6.2 1
2 2 night 7.3 2
1 1 day 5.1 1
3 1 day 10.1 2
3 1 day 10.9 1.5
3 9 night 9.5 1
1 1 day 6.9 0.5
1 2 day 12.2 1.5
3 3 night 11.1 0.5
1 3 day 6.6 0.5
1 3 night 5.5 2
1 1 day 3.7 2
2 2 day 4.3 2
3 3 night 13.7 1
1 2 day 3.2 1.5
3 1 day 13.3 2
3 2 day 5.8 1
1 3 day 9.6 0.5
3 2 day 13.7 1
2 2 day 2.3 0
3 1 night 0.9 1.5
2 1 night 13.2 1
3 1 day 9.9 1
3 1 day 3.1 0.5
1 2 night 2.7 0.5
1 3 day 3.2 1.5
2 3 night 5.9 1
2 2 night 13.8 0.5
3 3 night 1.5 2
1 2 night 3.1 1
1 1 night 8.7 1.5
3 1 day 11.1 1
3 1 day 11.4 1
1 1 night 6.6 0.5
2 3 night 9.8 0.5
1 2 night 1.1 1
2 2 day 3.6 1
2 2 day 12.0 1.5
2 1 night 5.9 1.5
1 3 night 1.9 0.5
3 3 night 11.7 1.5
2 2 day 13.2 1
2 2 night 8.3 1.5
2 2 night 3.2 2
1 3 day 4.1 0.5
2 1 night 10.3 0.5
3 2 day 8.2 0.5
3 3 night 8.3 1
2 2 day 8.5 1
3 3 night 5.1 1.5
2 2 night 1.2 0.5
1 1 night 1.4 1
3 2 day 8.1 0.5
1 3 night 7.5 1
1 2 night 3.3 0.5
3 2 day 3.4 1
1 1 day 10.5 1
1 1 day 12.8 1
1 1 day 1.4 1
END DATA.
MISSING VALUES district (9).
";

const MFI: &str = "Model Fitting Information";
const PE: &str = "Parameter Estimates";
const LRT: &str = "Likelihood Ratio Tests";
const CHI: &str = "Likelihood Ratio Tests / Chi-Square";
const DF: &str = "Likelihood Ratio Tests / df";
const SIG: &str = "Likelihood Ratio Tests / Sig.";
const M2LL: &str = "Model Fitting Criteria / -2 Log Likelihood";
const REDUCED: &str = "Model Fitting Criteria / -2 Log Likelihood of Reduced Model";

#[test]
fn nomreg_main_effects_match_the_reference_fit_with_the_last_category_as_base() {
    let mut engine = Engine::default();
    let source = format!(
        "{DATA}NOMREG mode BY district WITH km /PRINT=CPS MFI PARAMETER LRT FIT SUMMARY CLASSTABLE IC\n\
         /SAVE=ESTPROB PREDCAT PCPROB ACPROB(hit)."
    );
    let t = run(&mut engine, &source);
    // the three cases missing on some variable are left out; the zero weight counts without WEIGHT
    check(&t, "Case Processing Summary", "Valid", "N", 81.0);
    check(&t, "Case Processing Summary", "Missing", "N", 3.0);
    check(&t, "Case Processing Summary", "mode / 2", "N", 17.0);
    check(&t, "Case Processing Summary", "Subpopulation", "N", 75.0);
    // -2LL with the multinomial constant 2.07944154168 of the 75 subpopulations
    check(&t, MFI, "Intercept Only", M2LL, 167.235103832);
    check(&t, MFI, "Final", M2LL, 142.367209019);
    check(&t, MFI, "Final", CHI, 24.8678948133);
    check(&t, MFI, "Final", DF, 6.0);
    check(&t, MFI, "Final", SIG, 0.000361228787352);
    check(
        &t,
        MFI,
        "Final",
        "Model Fitting Criteria / AIC",
        158.367209019,
    );
    check(
        &t,
        MFI,
        "Final",
        "Model Fitting Criteria / BIC",
        177.522802256,
    );
    check(
        &t,
        "Goodness-of-Fit",
        "Pearson",
        "Chi-Square",
        150.232928942,
    );
    check(
        &t,
        "Goodness-of-Fit",
        "Deviance",
        "Chi-Square",
        138.208325936,
    );
    check(&t, "Goodness-of-Fit", "Deviance", "df", 142.0);
    check(&t, "Goodness-of-Fit", "Pearson", "Sig.", 0.301955273837);
    check(
        &t,
        "Pseudo R-Square",
        "Cox and Snell",
        "Value",
        0.264357525837,
    );
    check(&t, "Pseudo R-Square", "Nagelkerke", "Value", 0.300582431489);
    check(&t, "Pseudo R-Square", "McFadden", "Value", 0.145091991037);
    // reduced kernels 158.253739974 and 160.171124358, less the same constant
    check(&t, LRT, "km", REDUCED, 158.253739974 - 2.0 * 2.07944154168);
    check(&t, LRT, "km", CHI, 11.7276478712);
    check(&t, LRT, "km", DF, 2.0);
    check(&t, LRT, "km", SIG, 0.00284036152998);
    check(&t, LRT, "district", CHI, 13.6450322561);
    check(&t, LRT, "district", DF, 4.0);
    check(&t, LRT, "district", SIG, 0.00851854378715);
    check(&t, PE, "1 / Intercept", "B", 1.22824445009);
    check(&t, PE, "1 / km", "B", -0.2403875092570);
    check(&t, PE, "1 / [district=1]", "B", 0.613240403266);
    check(&t, PE, "1 / [district=2]", "Std. Error", 0.745852690021);
    check(&t, PE, "2 / Intercept", "Std. Error", 1.066107992901);
    check(&t, PE, "2 / km", "Std. Error", 0.0855600614629);
    check(&t, PE, "2 / [district=2]", "B", 2.218031641361);
    check(
        &t,
        PE,
        "2 / [district=2]",
        "Wald",
        (2.218031641361f64 / 0.893264444473).powi(2),
    );
    check(
        &t,
        PE,
        "2 / [district=2]",
        "Exp(B)",
        2.218031641361f64.exp(),
    );
    check(
        &t,
        PE,
        "1 / km",
        "95% Confidence Interval for Exp(B) / Lower Bound",
        (-0.2403875092570f64 - 1.959963984540054 * 0.0782506635171).exp(),
    );
    check(&t, PE, "1 / [district=3]", "B", 0.0);
    check(&t, PE, "1 / [district=3]", "df", 0.0);
    assert_eq!(cell(&t, PE, "1 / Intercept", "Exp(B)"), &Cell::Empty);
    // rows observed, columns predicted
    check(&t, "Classification", "1", "Predicted / 1", 18.0);
    check(&t, "Classification", "1", "Predicted / 3", 9.0);
    check(&t, "Classification", "3", "Predicted / 2", 7.0);
    check(
        &t,
        "Classification",
        "Overall Percentage",
        "Predicted / Percent Correct",
        100.0 * 46.0 / 81.0,
    );
    // saved: case 1 (district 1, 5.7 km, bus) and case 18, whose mode is missing
    let close = |a: Option<f64>, e: f64| (a.unwrap() - e).abs() < 1e-7;
    let est1 = values(&engine, "EST1_1");
    let est3 = values(&engine, "EST3_1");
    assert!(close(est1[0], 0.562459903238) && close(est3[0], 0.351090420239));
    assert!(close(est1[17], 0.208794128557) && close(est3[17], 0.668280334567));
    assert_eq!(est1[5], None, "km is missing");
    assert_eq!(est1[30], None, "district is user-missing");
    assert_eq!(values(&engine, "PRE_1")[0], Some(1.0));
    assert_eq!(values(&engine, "PRE_1")[17], Some(3.0));
    assert!(close(values(&engine, "PCP_1")[0], 0.562459903238));
    let hit = values(&engine, "hit");
    assert!(close(hit[0], 0.351090420239));
    assert_eq!(hit[17], None, "no observed category");
}

// OUTFILE MODEL and PARAMETER write our JSON model file: the estimates of each logit in table
// order, a redundant one 0, and for MODEL the covariance matrix of the estimated ones, logit by
// logit. Expected values: lab/oracles/doc-nomreg-1/outfile.R (Newton-Raphson on the same cases
// with the analytic information matrix). Under SPLIT FILE no file is written, with a warning.
#[test]
fn nomreg_outfile_writes_the_estimates_and_their_covariance_matrix() {
    let dir = std::env::temp_dir().join(format!("statscraft-nomreg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    run(
        &mut Engine::default(),
        &format!(
            "{DATA}CD '{}'.\nNOMREG mode BY district WITH km /OUTFILE=MODEL('full.json') PARAMETER('est.json').",
            dir.display()
        ),
    );
    let read = |name: &str| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(dir.join(name)).unwrap()).unwrap()
    };
    let near = |a: &serde_json::Value, e: f64, what: &str| {
        let a = a.as_f64().unwrap_or_else(|| panic!("{what}: {a}"));
        assert!(
            (a - e).abs() <= 1e-6 * e.abs().max(1.0),
            "{what}: {a} != {e}"
        );
    };
    let full = read("full.json");
    assert_eq!(full["format"], "statscraft-nomreg-model");
    assert_eq!(full["dependent"], "mode");
    assert_eq!(full["reference"], "3");
    // the parameters in table order, covariates before factors: Intercept, km, then the
    // district levels, the last of them redundant
    let names = [
        "Intercept",
        "km",
        "[district=1]",
        "[district=2]",
        "[district=3]",
    ];
    // the estimated parameters, logit 1 then logit 2: Intercept, km, [district=1], [district=2]
    let b = [
        1.228244427257,
        -0.240387510198,
        0.613240454817,
        0.227531014199,
        -1.490235819417,
        -0.042889357977,
        0.333223844002,
        2.218031701322,
    ];
    let logits = full["logits"].as_array().unwrap();
    assert_eq!(logits.len(), 2);
    for (l, logit) in logits.iter().enumerate() {
        assert_eq!(logit["category"], ["1", "2"][l]);
        let parameters = logit["parameters"].as_array().unwrap();
        assert_eq!(parameters.len(), 5);
        for (k, parameter) in parameters.iter().enumerate() {
            assert_eq!(parameter["name"], names[k]);
            assert_eq!(parameter["redundant"], k == 4);
            let want = if k == 4 { 0.0 } else { b[4 * l + k] };
            near(&parameter["estimate"], want, names[k]);
        }
    }
    // entries of the covariance matrix of the eight estimated parameters (logit 1: Intercept
    // 0, km 1, [district=1] 2, [district=2] 3; logit 2 the same from 4)
    let covariance = full["covariance"].as_array().unwrap();
    assert_eq!(covariance.len(), 8);
    for (i, j, want) in [
        (0, 0, 5.821225465471e-01),
        (0, 4, 2.513393958527e-01),
        (3, 3, 5.562962370326e-01),
        (3, 7, 2.075674318068e-01),
        (5, 1, 2.313441780822e-03),
        (5, 5, 7.320524159038e-03),
    ] {
        near(&covariance[i][j], want, &format!("covariance {i} {j}"));
    }
    // PARAMETER: the same estimates without the covariance matrix
    let estimates = read("est.json");
    assert_eq!(estimates["logits"], full["logits"]);
    assert!(estimates.get("covariance").is_none());
    // SPLIT FILE: no file
    let mut engine = Engine::default();
    run(
        &mut engine,
        &format!(
            "{DATA}CD '{}'.\nSORT CASES BY shift.\nSPLIT FILE BY shift.\n\
             NOMREG mode BY district WITH km /OUTFILE=PARAMETER('split.json').",
            dir.display()
        ),
    );
    assert!(!dir.join("split.json").exists());
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("OUTFILE is not written under SPLIT FILE")),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn nomreg_kernel_drops_the_multinomial_constant() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!("{DATA}NOMREG mode BY district WITH km /PRINT=MFI LRT KERNEL."),
    );
    check(&t, MFI, "Intercept Only", M2LL, 171.393986916);
    check(&t, MFI, "Final", M2LL, 146.526092102);
    check(&t, LRT, "km", REDUCED, 158.253739974);
}

#[test]
fn nomreg_weighted_with_a_covariate_by_factor_interaction_and_the_first_category_as_base() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}WEIGHT BY w.\nNOMREG mode (BASE=FIRST) BY district shift WITH km\n\
             /MODEL=km district shift km*shift /PRINT=CPS MFI PARAMETER LRT FIT SUMMARY CLASSTABLE."
        ),
    );
    check(&t, "Case Processing Summary", "Valid", "N", 90.0);
    check(&t, "Case Processing Summary", "Subpopulation", "N", 77.0);
    check(&t, MFI, "Intercept Only", M2LL, 187.645333117);
    check(&t, MFI, "Final", M2LL, 142.946632062);
    check(&t, MFI, "Final", CHI, 44.6987010543);
    check(&t, MFI, "Final", DF, 10.0);
    check(
        &t,
        "Goodness-of-Fit",
        "Pearson",
        "Chi-Square",
        153.191076055,
    );
    check(
        &t,
        "Goodness-of-Fit",
        "Deviance",
        "Chi-Square",
        141.755784579,
    );
    check(&t, "Pseudo R-Square", "Nagelkerke", "Value", 0.446263364962);
    check(&t, "Pseudo R-Square", "McFadden", "Value", 0.236872256126);
    check(&t, PE, "2 / Intercept", "B", -3.0002586282243);
    check(&t, PE, "2 / km", "B", 0.262681551899);
    check(&t, PE, "2 / [district=2]", "B", 2.960201264689);
    check(&t, PE, "2 / [shift=day]", "B", -1.14472658868);
    check(&t, PE, "2 / km * [shift=day]", "B", -0.0994815337891);
    check(&t, PE, "3 / km * [shift=day]", "B", 0.2090982973676);
    check(&t, PE, "3 / [district=1]", "Std. Error", 0.667626665925);
    check(&t, PE, "3 / km * [shift=day]", "Std. Error", 0.152043258026);
    check(&t, PE, "2 / km * [shift=night]", "df", 0.0);
    // without km the interaction spans the same space: no test
    check(&t, LRT, "km", CHI, 0.0);
    check(&t, LRT, "km", DF, 0.0);
    check(&t, LRT, "district", CHI, 23.5960933374);
    check(&t, LRT, "shift", CHI, 2.55922208495);
    check(&t, LRT, "km * shift", CHI, 3.5862670948);
    check(&t, LRT, "km * shift", DF, 2.0);
    check(&t, "Classification", "1", "Predicted / 3", 11.5);
    check(&t, "Classification", "2", "Predicted / 2", 8.5);
    check(&t, "Classification", "3", "Predicted / 3", 31.5);
}

#[test]
fn nomreg_without_intercept_compares_with_equal_probabilities() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}NOMREG mode BY district WITH km /INTERCEPT=EXCLUDE /PRINT=MFI PARAMETER SUMMARY."
        ),
    );
    check(&t, MFI, "Null", M2LL, 173.816307681);
    check(&t, MFI, "Final", M2LL, 142.367209019);
    check(&t, MFI, "Final", CHI, 31.449098662);
    check(&t, MFI, "Final", DF, 8.0);
    check(
        &t,
        "Pseudo R-Square",
        "Cox and Snell",
        "Value",
        0.321764344744,
    );
    check(&t, PE, "1 / [district=3]", "B", 1.22824423755);
    check(&t, PE, "2 / [district=1]", "B", -1.15701184312);
    check(&t, PE, "2 / [district=1]", "Std. Error", 0.986695105075);
}

#[test]
fn nomreg_string_dependent_in_descending_order_with_a_base_value() {
    // walk, bus, bike in descending order; bus as base gives the numbers of the first test
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}SELECT IF NOT MISSING(mode).\nSTRING how (A4).\n\
             RECODE mode (1='walk') (2='bike') (3='bus') INTO how.\n\
             NOMREG how (ORDER=DESCENDING BASE='bus') BY district WITH km /PRINT=PARAMETER CLASSTABLE /SAVE=PREDCAT."
        ),
    );
    check(&t, PE, "walk / km", "B", -0.2403875092570);
    check(&t, PE, "bike / [district=2]", "B", 2.218031641361);
    let table = t.iter().find(|t| t.title == "Classification").unwrap();
    assert_eq!(table.columns[1], "walk");
    assert_eq!(table.columns[3], "bike");
    let data = engine.dataset().unwrap();
    match data.variable("PRE_1").unwrap().values() {
        Values::String(v) => assert_eq!(v.get(0).trim_end(), "walk"),
        Values::Numeric(_) => panic!("a string category saves as a string"),
    }
}

#[test]
fn nomreg_explains_what_it_cannot_fit() {
    assert!(
        run_error(&format!("{DATA}NOMREG mode (BASE=7) BY district.")).contains("BASE value 7")
    );
    assert!(
        run_error(&format!("{DATA}NOMREG mode BY district WITH shift."))
            .contains("string variable")
    );
    assert!(
        run_error(&format!(
            "{DATA}SELECT IF mode = 1.\nNOMREG mode BY district."
        ))
        .contains("at least two categories")
    );
    assert!(
        run_error(&format!(
            "{DATA}NOMREG mode BY district WITH km /SUBPOP=district."
        ))
        .contains("SUBPOP")
    );
}

const STEP: &str = "Step Summary";
const SEL_CHI: &str = "Effect Selection Tests / Chi-Square";
const SEL_DF: &str = "Effect Selection Tests / df";
const SEL_SIG: &str = "Effect Selection Tests / Sig.";
const STEP_M2LL: &str = "Model Fitting Criteria / -2 Log Likelihood";

/// The rows of the Step Summary as (action, effect).
fn steps(tables: &[Table]) -> Vec<(String, String)> {
    let table = tables
        .iter()
        .find(|t| t.title == STEP)
        .expect("a step summary");
    let texts = |row: &Vec<Cell>, at: usize| match &row[at] {
        Cell::Text(t) => t.clone(),
        other => panic!("{other:?}"),
    };
    table
        .rows
        .iter()
        .map(|row| (texts(row, 1), texts(row, 2)))
        .collect()
}

/// Stepwise methods. The expected values come from R: each model of the path fitted by
/// nnet's multinom (then polished by Newton steps), the likelihood ratio chi-squares from
/// their log likelihoods, the score statistics from the gradient and information of the
/// weighted multinomial log likelihood written out separately, and the Wald statistics from a
/// numerical Hessian of it.
#[test]
fn nomreg_forward_entry_by_likelihood_ratio() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}WEIGHT BY w.\nNOMREG mode BY district shift WITH km\n\
             /MODEL=| FORWARD=km district shift district*shift /PRINT=STEP MFI KERNEL."
        ),
    );
    assert_eq!(
        steps(&t),
        [
            ("Entered".into(), "Intercept".into()),
            ("Entered".into(), "district".into()),
            ("Entered".into(), "km".into()),
            ("Entered".into(), "shift".into()),
        ]
    );
    check(&t, STEP, "0", STEP_M2LL, 188.7038262);
    check(&t, STEP, "1", SEL_CHI, 19.27417417);
    check(&t, STEP, "1", SEL_SIG, 0.0006942069745);
    assert_eq!(value(&t, STEP, "1", SEL_DF), 4.0);
    check(&t, STEP, "2", SEL_CHI, 13.42983607);
    check(&t, STEP, "3", SEL_CHI, 8.408423726);
    check(&t, STEP, "3", STEP_M2LL, 147.5913923);
    // the interaction (p 0.43) stays out; the final model is the one of the last step
    check(&t, MFI, "Final", M2LL, 147.5913923);
    // MAXEFFECT stops after the first effect
    let t = run(
        &mut engine,
        "NOMREG mode BY district shift WITH km /MODEL=| FORWARD=km district shift\n\
         /STEPWISE=MAXEFFECT(1) /PRINT=STEP KERNEL.",
    );
    assert_eq!(steps(&t).len(), 2);
}

#[test]
fn nomreg_forward_stepwise_by_score_and_backward_by_wald() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}WEIGHT BY w.\nNOMREG mode BY district shift WITH km\n\
             /MODEL=km | FSTEP=district shift district*shift\n\
             /STEPWISE=ENTRYMETHOD(SCORE) PIN(0.2) POUT(0.25) /PRINT=STEP KERNEL."
        ),
    );
    assert_eq!(
        steps(&t),
        [
            ("Entered".into(), "Intercept, km".into()),
            ("Entered".into(), "district".into()),
            ("Entered".into(), "shift".into()),
        ]
    );
    check(&t, STEP, "0", STEP_M2LL, 175.2658946);
    check(&t, STEP, "1", SEL_CHI, 20.04097664);
    check(&t, STEP, "2", SEL_CHI, 8.186459356);
    check(&t, STEP, "2", SEL_SIG, 0.01668525843);
    let t = run(
        &mut engine,
        "NOMREG mode BY district shift WITH km /MODEL=| BACKWARD=km district shift\n\
         /STEPWISE=REMOVALMETHOD(WALD) POUT(0.02) /PRINT=STEP KERNEL.",
    );
    assert_eq!(
        steps(&t),
        [
            ("Entered".into(), "Intercept, km, district, shift".into()),
            ("Removed".into(), "shift".into()),
        ]
    );
    check(&t, STEP, "0", STEP_M2LL, 147.5913923);
    check(&t, STEP, "1", SEL_CHI, 7.343015698);
    assert_eq!(value(&t, STEP, "1", SEL_DF), 2.0);
    check(&t, STEP, "1", SEL_SIG, 0.02543808423);
    check(&t, STEP, "1", STEP_M2LL, 155.999816);
    // BSTEP drops the interaction by its likelihood ratio, then finds nothing to enter
    let t = run(
        &mut engine,
        "NOMREG mode BY district shift WITH km /MODEL=| BSTEP=km district shift district*shift\n\
         /PRINT=STEP KERNEL.",
    );
    assert_eq!(steps(&t)[1], ("Removed".into(), "district * shift".into()));
    assert_eq!(steps(&t).len(), 2);
    check(&t, STEP, "1", SEL_CHI, 3.807959116);
    check(&t, STEP, "1", STEP_M2LL, 147.5913923);
    // MINEFFECT(4) keeps all four effects
    let t = run(
        &mut engine,
        "NOMREG mode BY district shift WITH km /MODEL=| BSTEP=km district shift district*shift\n\
         /STEPWISE=MINEFFECT(4) /PRINT=STEP.",
    );
    assert_eq!(steps(&t).len(), 1);
}

/// RULE decides when km * shift may enter. On its own it has the smallest p, so it enters first
/// when nothing holds it back: under SFACTOR (the rule covers only effects of factors alone)
/// and NONE. CONTAINMENT makes it wait for km (the same covariate, fewer factors), SINGLE for
/// km and shift. A stepwise effect that repeats one of the model is refused.
#[test]
fn nomreg_stepwise_rules_and_errors() {
    let mut engine = Engine::default();
    run(&mut engine, &format!("{DATA}WEIGHT BY w."));
    let entered = |engine: &mut Engine, rule: &str| -> Vec<String> {
        let t = run(
            engine,
            &format!(
                "NOMREG mode BY shift WITH km /MODEL=| FORWARD=km*shift km shift\n\
                 /STEPWISE=RULE({rule}) PIN(1) /PRINT=STEP."
            ),
        );
        steps(&t).into_iter().skip(1).map(|(_, e)| e).collect()
    };
    assert_eq!(entered(&mut engine, "SFACTOR")[0], "km * shift");
    assert_eq!(entered(&mut engine, "NONE")[0], "km * shift");
    assert_eq!(
        entered(&mut engine, "CONTAINMENT"),
        ["km", "shift", "km * shift"]
    );
    assert_eq!(
        entered(&mut engine, "SINGLE"),
        ["km", "shift", "km * shift"]
    );
    // without intercept and with nothing entering, the result is the null model
    let t = run(
        &mut engine,
        "NOMREG mode BY shift /INTERCEPT=EXCLUDE /MODEL=| FORWARD=shift /STEPWISE=PIN(0.000001)\n\
         /PRINT=STEP MFI.",
    );
    assert_eq!(steps(&t), [("Entered".to_string(), "(none)".to_string())]);
    assert!(
        run_error(&format!(
            "{DATA}NOMREG mode BY district /MODEL=district | FORWARD=district."
        ))
        .contains("repeats")
    );
}

#[test]
fn nomreg_history_lists_the_iterations_from_the_intercept_only_start_to_the_final_fit() {
    let mut engine = Engine::default();
    let all = run(
        &mut engine,
        &format!("{DATA}NOMREG mode BY district WITH km /PRINT=MFI PARAMETER HISTORY."),
    );
    let history = all.iter().find(|t| t.title == "Iteration History").unwrap();
    // it comes before the model fitting information
    let at = |title: &str| all.iter().position(|t| t.title == title).unwrap();
    assert!(at("Iteration History") < at(MFI));
    let number = |cell: &Cell| match cell {
        Cell::Number(n) => *n,
        other => panic!("{other:?}"),
    };
    // iteration 0 is the intercept-only model, the last row the final one, -2LL falls throughout
    let first = &history.rows[0];
    assert_eq!(number(&first[0]), 0.0);
    assert!((number(&first[1]) - 167.235_103_832).abs() < 1e-6);
    let last = history.rows.last().unwrap();
    assert!((number(&last[1]) - 142.367_209_019).abs() < 1e-6);
    let falling: Vec<f64> = history.rows.iter().map(|r| number(&r[1])).collect();
    assert!(
        falling.windows(2).all(|w| w[1] <= w[0] + 1e-9),
        "{falling:?}"
    );
    // the last row holds the estimates of the Parameter Estimates table
    let estimates = all.iter().find(|t| t.title == PE).unwrap();
    let df = estimates
        .column_titles()
        .iter()
        .position(|t| t == "df")
        .unwrap();
    let b = estimates
        .column_titles()
        .iter()
        .position(|t| t == "B")
        .unwrap();
    let mut from_table: Vec<f64> = estimates
        .rows
        .iter()
        .filter(|r| r[df] == Cell::Number(1.0))
        .map(|r| number(&r[b]))
        .collect();
    let mut from_history: Vec<f64> = last[2..].iter().map(number).collect();
    from_table.sort_by(f64::total_cmp);
    from_history.sort_by(f64::total_cmp);
    assert_eq!(from_table.len(), from_history.len());
    for (a, b) in from_table.iter().zip(&from_history) {
        assert!((a - b).abs() < 1e-8, "{a} vs {b}");
    }
    // HISTORY(3) keeps iterations 0, 3, 6, ... and the last one
    let every_third = run(
        &mut engine,
        &format!("{DATA}NOMREG mode BY district WITH km /PRINT=HISTORY(3)."),
    );
    let rows = &every_third
        .iter()
        .find(|t| t.title == "Iteration History")
        .unwrap()
        .rows;
    let numbers: Vec<f64> = rows.iter().map(|r| number(&r[0])).collect();
    let total = history.rows.len() as f64 - 1.0;
    assert!(
        numbers.iter().all(|n| n % 3.0 == 0.0 || *n == total),
        "{numbers:?}"
    );
    assert_eq!(*numbers.last().unwrap(), total);
    let (_, errors) = parse("NOMREG mode BY district /PRINT=HISTORY(0).");
    assert!(errors[0].message.contains("positive whole number"));
}

// Forty cases of a two-category response and one covariate. Expected values: the pairs counted one
// by one in R from glm(), with the fitted probability of the first category cut to 1/500.
#[test]
fn nomreg_association_counts_the_pairs_of_a_two_category_response() {
    let mut engine = Engine::default();
    let tables = run(
        &mut engine,
        "DATA LIST FREE / y x.\nBEGIN DATA\n1 12.4
2 11.6
1 15.2
1 6.2
2 16.6
1 11.3
1 5.3
1 7.2
2 10.2
2 10
1 3.2
2 12.3
1 8.4
1 10.5
2 11.7
1 14.5
2 12
1 13.4
2 7.6
1 8.7
1 11.2
2 10.1
2 6.9
1 6.2
1 9.3
1 12.2
1 11
2 6.6
1 7.9
2 7.8
1 4.5
1 8.8
1 10.1
2 12.7
2 14.9
1 10.2
2 15.5
1 10.2
2 14.3
1 14.4\nEND DATA.\nNOMREG y WITH x /PRINT=ASSOCIATION.",
    );
    let name = "Measures of Monotone Association";
    let near = |row: &str, column: &str, expected: f64| {
        let got = value(&tables, name, row, column);
        assert!(
            (got - expected).abs() < 1e-9 * expected.abs().max(1.0),
            "{row}: {got} vs {expected}"
        );
    };
    near("Concordant Pairs", "Value", 241.0);
    near("Discordant Pairs", "Value", 140.0);
    near("Tied Pairs", "Value", 3.0);
    near("Total Pairs", "Value", 384.0);
    near("Concordant Pairs", "Percent", 100.0 * 241.0 / 384.0);
    near("Somers' D", "Value", 0.263_020_833_333_333);
    near("Goodman and Kruskal's Gamma", "Value", 0.265_091_863_517_06);
    near("Kendall's Tau-a", "Value", 0.129_487_179_487_179);
    near("Concordance Index C", "Value", 0.631_510_416_666_667);
}

#[test]
fn nomreg_association_warns_for_more_than_two_categories() {
    let mut engine = Engine::default();
    let tables = run(
        &mut engine,
        &format!("{DATA}NOMREG mode BY district WITH km /PRINT=ASSOCIATION."),
    );
    assert!(
        tables
            .iter()
            .all(|t| t.title != "Measures of Monotone Association")
    );
    assert!(
        engine.warnings()[0].contains("ASSOCIATION needs a dependent variable with two categories")
    );
}

// A logistic fit on forty cases in R (glm): the cell of x = 12.4 holds one case of category 1,
// that of x = 11.6 one of category 2; every subpopulation is one value of the covariate.
#[test]
fn nomreg_cellprob_gives_counts_proportions_and_residuals_per_subpopulation() {
    let mut engine = Engine::default();
    let tables = run(
        &mut engine,
        "DATA LIST FREE / y x.\nBEGIN DATA\n1 12.4
2 11.6
1 15.2
1 6.2
2 16.6
1 11.3
1 5.3
1 7.2
2 10.2
2 10
1 3.2
2 12.3
1 8.4
1 10.5
2 11.7
1 14.5
2 12
1 13.4
2 7.6
1 8.7
1 11.2
2 10.1
2 6.9
1 6.2
1 9.3
1 12.2
1 11
2 6.6
1 7.9
2 7.8
1 4.5
1 8.8
1 10.1
2 12.7
2 14.9
1 10.2
2 15.5
1 10.2
2 14.3
1 14.4\nEND DATA.\nNOMREG y WITH x /PRINT=CELLPROB.",
    );
    let table = tables
        .iter()
        .find(|t| t.title == "Observed and Predicted Frequencies")
        .expect("the table");
    assert_eq!(table.columns[1], "Response");
    let number = |cell: &Cell| match cell {
        Cell::Number(n) => *n,
        other => panic!("{other:?}"),
    };
    let label = |r: usize| match &table.rows[r][0] {
        Cell::Text(t) => t.clone(),
        _ => String::new(),
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    // the first subpopulation is the first case, x = 12.4; category 1 is the first response row
    assert_eq!(label(0), "x=12.4");
    let row = &table.rows[0];
    near(number(&row[2]), 1.0);
    near(number(&row[3]), 0.520_689_189_257_153);
    near(number(&row[4]), 1.0);
    near(number(&row[5]), 0.520_689_189_257_153);
    near(number(&row[6]), 0.479_310_810_742_847);
    near(number(&row[7]), 0.959_443_338_516_696);
    let second = &table.rows[1];
    near(number(&second[2]), 0.0);
    near(number(&second[3]), 0.479_310_810_742_847);
    // x = 11.6 is the second subpopulation: categories 1 and 2, the single case in category 2
    let next = table
        .rows
        .iter()
        .position(|r| matches!(&r[0], Cell::Text(t) if t == "x=11.6"))
        .unwrap();
    near(number(&table.rows[next][5]), 0.554_436_026_527_294);
    near(number(&table.rows[next][7]), -1.115_502_857_373_8);
    // over every subpopulation the predicted counts add up to the observed ones of each category
    let sum = |c: usize, r0: usize| -> f64 {
        table
            .rows
            .iter()
            .skip(r0)
            .step_by(2)
            .map(|r| number(&r[c]))
            .sum()
    };
    near(sum(2, 0), sum(3, 0));
    near(sum(2, 1), sum(3, 1));
}

#[test]
fn nomreg_cellprob_of_a_factor_alone_fits_every_cell_exactly() {
    let mut engine = Engine::default();
    let tables = run(
        &mut engine,
        &format!("{DATA}NOMREG mode BY district /PRINT=CELLPROB."),
    );
    let table = tables
        .iter()
        .find(|t| t.title == "Observed and Predicted Frequencies")
        .expect("the table");
    // with a factor alone the model is saturated: predicted = observed, residuals 0
    let mut residuals = 0;
    for row in &table.rows {
        let (Cell::Number(observed), Cell::Number(predicted)) = (&row[2], &row[3]) else {
            panic!("{row:?}")
        };
        assert!((observed - predicted).abs() < 1e-6, "{row:?}");
        if let Cell::Number(raw) = &row[6] {
            assert!(raw.abs() < 1e-6);
            residuals += 1;
        } else {
            assert_eq!(row[6], Cell::Empty, "{row:?}");
        }
    }
    assert!(table.rows.len() >= 6);
    assert!(residuals > 0, "no residual was checked");
}

// A single coefficient tested alone: the Wald of its logit is the Wald of the Parameter Estimates
// (with a constant, ((b - c) / se)^2), and for all logits together it is b' V^-1 b of the two
// coefficients with the covariance matrix PRINT COVB shows; the numbers of those two tables
// agree with the independent fit in the tests above.
#[test]
fn nomreg_test_gives_wald_for_each_logit_and_for_all_logits() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}NOMREG mode BY district WITH km /PRINT=PARAMETER COVB\n\
             /TEST=km 1 /TEST (1.5)='shifted' km 1."
        ),
    );
    let b1 = value(&t, PE, "1 / km", "B");
    let b2 = value(&t, PE, "2 / km", "B");
    let se1 = value(&t, PE, "1 / km", "Std. Error");
    let se2 = value(&t, PE, "2 / km", "Std. Error");
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-8 * b.abs().max(1.0), "{a} vs {b}");
    let first = "Custom Hypothesis Test 1";
    near(
        value(&t, first, "1", "Wald"),
        value(&t, PE, "1 / km", "Wald"),
    );
    near(
        value(&t, first, "2", "Wald"),
        value(&t, PE, "2 / km", "Wald"),
    );
    assert_eq!(value(&t, first, "1", "df"), 1.0);
    assert_eq!(value(&t, first, "All logits", "df"), 2.0);
    // the covariance of the two km coefficients, from PRINT COVB
    let cov = t
        .iter()
        .find(|t| t.title == "Asymptotic Covariance Matrix")
        .unwrap();
    let names: Vec<String> = row_keys(cov);
    let at = |logit: &str| {
        names
            .iter()
            .position(|n| n == &format!("{logit}: km"))
            .unwrap()
    };
    let (i, j) = (at("1"), at("2"));
    let v = |a: usize, b: usize| match &cov.rows[a][b + 1] {
        Cell::Number(n) => *n,
        other => panic!("{other:?}"),
    };
    near(v(i, i).sqrt(), se1);
    near(v(j, j).sqrt(), se2);
    let det = v(i, i) * v(j, j) - v(i, j) * v(i, j);
    let joint = (b1 * b1 * v(j, j) - 2.0 * b1 * b2 * v(i, j) + b2 * b2 * v(i, i)) / det;
    near(value(&t, first, "All logits", "Wald"), joint);
    // a constant moves the test value
    let second = "shifted";
    near(value(&t, second, "1", "Wald"), ((b1 - 1.5) / se1).powi(2));
    let joint = ((b1 - 1.5).powi(2) * v(j, j) - 2.0 * (b1 - 1.5) * (b2 - 1.5) * v(i, j)
        + (b2 - 1.5).powi(2) * v(i, i))
        / det;
    near(value(&t, second, "All logits", "Wald"), joint);
    // the manual's ALL form: as many values as parameters, redundant ones included
    let all = run(
        &mut engine,
        &format!("{DATA}NOMREG mode BY district WITH km /TEST=ALL 0 1 0 0 0."),
    );
    near(
        value(&all, "Custom Hypothesis Test 1", "1", "Wald"),
        value(&t, PE, "1 / km", "Wald"),
    );
}

#[test]
fn nomreg_test_names_what_it_cannot_use() {
    let error = run_error(&format!(
        "{DATA}NOMREG mode BY district WITH km /TEST=km 1 2."
    ));
    assert!(error.contains("coefficients where 1 parameters"), "{error}");
    let error = run_error(&format!(
        "{DATA}NOMREG mode BY district WITH km /TEST=shift 1."
    ));
    assert!(
        error.contains("not an effect of the model") || error.contains("shift"),
        "{error}"
    );
}

/// A predictor that separates the two outcomes completely: the fit ends on the likelihood
/// criterion before CHKSEP (20) iterations, and still says that the estimates are not reliable.
#[test]
fn complete_separation_is_reported_even_when_the_fit_ends_before_the_check_starts() {
    let mut engine = Engine::default();
    run(
        &mut engine,
        "DATA LIST FREE /x b.\nBEGIN DATA\n1.2 0\n2.1 0\n2.9 0\n3.4 0\n4.1 0\n6.2 1\n6.9 1\n7.4 1\n8.8 1\n9.5 1\nEND DATA.\n",
    );
    run(&mut engine, "NOMREG b WITH x.");
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("complete separation")),
        "{:?}",
        engine.warnings()
    );
    // the same data with two cases of the other outcome inside the range are not separated
    run(
        &mut engine,
        "DATA LIST FREE /x b.\nBEGIN DATA\n1.2 0\n2.1 0\n2.9 1\n3.4 0\n4.1 0\n6.2 1\n6.9 0\n7.4 1\n8.8 1\n9.5 1\nEND DATA.\n",
    );
    run(&mut engine, "NOMREG b WITH x.");
    assert!(
        !engine
            .warnings()
            .iter()
            .any(|w| w.contains("complete separation")),
        "{:?}",
        engine.warnings()
    );
}

/// Invented data with quasi-complete separation: the five cases with g = 1 are all in category
/// 1, the ten with g = 2 are spread over 1, 2 and 3; x adds nothing that separates.
const QUASI: &str = "DATA LIST FREE /y g x.
BEGIN DATA.
1 1 0.3 1 1 1.2 1 1 0.7 1 1 0.5 1 1 1.1
2 2 0.6 1 2 0.2 3 2 1.3 2 2 0.9 3 2 0.4 2 2 1.0 1 2 0.8 2 2 0.1 3 2 1.4 3 2 0.6
END DATA.
";

/// Quasi-complete separation when LCONVERGE ends the fit: the likelihood rises without end as
/// the g = 1 effect on the first logit grows (lab/oracles/w4d-separation), so that estimate does
/// not exist. LCONVERGE stopped the iterations near 13.6 with a standard error of 283, long
/// before the information matrix is singular, and nothing was said. The iterations are now
/// continued without LCONVERGE to look: a warning names the separation and no standard error
/// is shown, with or without a covariate. A fit that LCONVERGE ends at a true maximum keeps its
/// standard errors.
#[test]
fn quasi_complete_separation_is_found_when_lconverge_ends_the_fit() {
    for model in ["y BY g", "y BY g WITH x"] {
        let mut engine = Engine::default();
        let t = run(
            &mut engine,
            &format!("{QUASI}NOMREG {model} /CRITERIA = LCONVERGE(0.0001) /PRINT = PARAMETER."),
        );
        assert!(
            engine.warnings().iter().any(|w| w.contains("separation")),
            "{model}: {:?}",
            engine.warnings()
        );
        for row in ["1 / Intercept", "1 / [g=1]", "2 / [g=1]"] {
            assert!(
                matches!(cell(&t, PE, row, "Std. Error"), Cell::Empty),
                "{model} {row}: {:?}",
                cell(&t, PE, row, "Std. Error")
            );
        }
    }
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{DATA}NOMREG mode BY district WITH km /CRITERIA = LCONVERGE(0.0001) /PRINT = PARAMETER."
        ),
    );
    assert!(
        !engine.warnings().iter().any(|w| w.contains("separation")),
        "{:?}",
        engine.warnings()
    );
    assert!(value(&t, PE, "1 / km", "Std. Error") > 0.0);
}

/// PRINT=IC alone used to show nothing: the AIC and BIC of the final model live in the Model
/// Fitting Information table, which a PRINT list without MFI left out. IC now shows it, with
/// the values of the reference fit (as in the main-effects test).
#[test]
fn print_ic_alone_shows_the_information_criteria() {
    for print in ["IC", "IC LRT"] {
        let mut engine = Engine::default();
        let t = run(
            &mut engine,
            &format!("{DATA}NOMREG mode BY district WITH km /PRINT={print}."),
        );
        check(
            &t,
            MFI,
            "Final",
            "Model Fitting Criteria / AIC",
            158.367209019,
        );
        check(
            &t,
            MFI,
            "Final",
            "Model Fitting Criteria / BIC",
            177.522802256,
        );
        check(&t, MFI, "Final", M2LL, 142.367209019);
    }
}

/// TEST with a stepwise method: the manual has TEST ignored then (the two exclude each other).
/// It used to run on the final model, and to stop the whole command with an error when the
/// method left the tested effect out (here km cannot enter with PIN 1E-5). Now both give the
/// step summary and a warning, and no test.
#[test]
fn test_is_ignored_with_a_stepwise_method() {
    for stepwise in ["", " /STEPWISE=PIN(0.00001)"] {
        let mut engine = Engine::default();
        let t = run(
            &mut engine,
            &format!(
                "{DATA}NOMREG mode BY district WITH km /MODEL=district | FORWARD=km{stepwise}\n\
                 /TEST=km 1."
            ),
        );
        assert!(
            engine
                .warnings()
                .iter()
                .any(|w| w.contains("TEST is ignored")),
            "{stepwise}: {:?}",
            engine.warnings()
        );
        assert!(t.iter().any(|t| t.title == "Step Summary"), "{stepwise}");
        assert!(
            !t.iter()
                .any(|t| t.title.starts_with("Custom Hypothesis Test")),
            "{stepwise}"
        );
    }
}

/// Synthetic responses. The reference fits use Newton steps in R on
/// columns with the known shift removed, then map B and its covariance
/// back to the requested units. For slopes alone only their sum can move.
const SHIFTED: &str = "DATA LIST FREE /g x nom w.
BEGIN DATA
1 2.66 2 0.99  2 2.83 1 0.69  3 2.26 1 0.94  1 1.49 2 0.96
2 2.61 2 1.21  3 1.78 3 0.7  1 3.36 1 1.22  2 2.49 2 1.6
3 1.46 1 0.88  1 1.77 1 1.16  2 2.54 1 1.3  3 2 3 0.83
1 3.09 3 1.59  2 3.33 1 0.97  3 1.31 3 1.54  1 1.59 3 1.61
2 1.3 3 1.07  3 2.29 3 1.17  1 3.35 3 0.77  2 3.09 2 1.39
3 2.07 3 1.08  1 1.21 2 0.51  2 2.92 3 1.69  3 3.26 2 0.87
1 2.85 2 1.18  2 1 1 1.4  3 3.2 1 1  1 3.77 2 0.77
2 2.9 3 0.93  3 2.01 3 1.11  1 3.42 2 1.21  2 1.72 3 0.61
3 2.45 2 0.53  1 1.07 3 0.63  2 2.63 2 0.79  3 2.06 3 1.4
1 1.74 3 2  2 2.33 2 1.14  3 2.67 3 1.23  1 2.66 1 1.95
2 3.48 2 1.19  3 3.59 2 0.75  1 3.56 3 1.88  2 2.35 3 1.07
3 1.61 2 0.82  1 1.83 3 1.7  2 1.08 2 0.84  3 2.3 3 1.87
END DATA.
COMPUTE xm=x+1E6.
COMPUTE xb=x*10+1E8.
";

fn shifted(model: &str) -> Vec<Table> {
    crate::common::run_on(
        SHIFTED,
        &format!(
            "NOMREG nom BY g WITH xm xb /MODEL={model}
        /PRINT=PARAMETER FIT MFI KERNEL LRT COVB STEP
        /CRITERIA=PCONVERGE(1E-12) LCONVERGE(0) MXITER(200)."
        ),
    )
}

fn check_shifted(t: &[Table], title: &str, row: &str, column: &str, expected: f64) {
    let actual = value(t, title, row, column);
    assert!(
        (actual - expected).abs() <= 1e-9 * expected.abs(),
        "{title} / {row} / {column}: {actual} != {expected}"
    );
}

fn kernel(t: &[Table], expected: f64, df: f64) {
    let actual = value(t, MFI, "Final", M2LL);
    assert!((actual - expected).abs() < 1e-8, "{actual} vs {expected}");
    assert_eq!(value(t, MFI, "Final", DF), df);
}

#[test]
fn nomreg_common_slope_with_different_group_origins() {
    // Independent R fits subtract the known offset from the stored z in
    // each group, then map the three constants and covariance back.
    for model in ["g z", "z g"] {
        for (intercept, df, without_g) in [
            ("", 6.0, 101.3043645357852),
            ("/INTERCEPT=EXCLUDE", 8.0, 103.0726430754308),
        ] {
            let t = crate::common::run_on(
                SHIFTED,
                &format!(
                    "COMPUTE z=x+1E6*(g<>1).
NOMREG nom BY g WITH z /MODEL={model} {intercept} /CRITERIA=PCONVERGE(1E-10)
 /PRINT=PARAMETER COVB MFI KERNEL LRT."
                ),
            );
            kernel(&t, 96.71652307928984, df);
            check_shifted(&t, PE, "1 / z", "B", 0.442521194727148);
            check_shifted(&t, PE, "1 / z", "Std. Error", 0.521287112677785);
            check_shifted(&t, LRT, "g", REDUCED, without_g);
            check_shifted(&t, LRT, "z", REDUCED, 99.17344077240504);
            assert_eq!(value(&t, LRT, "g", DF), df - 2.0);
            assert_eq!(value(&t, LRT, "z", DF), 2.0);
            let base = if intercept.is_empty() {
                "Intercept"
            } else {
                "[g=3]"
            };
            check_shifted(&t, PE, &format!("1 / {base}"), "B", -442523.2901452269);
            check_shifted(
                &t,
                "Asymptotic Covariance Matrix",
                &format!("1: {base}"),
                "1: z",
                -271740.8756474302,
            );
        }
    }
}

#[test]
fn nomreg_group_offsets_with_a_flat_group_and_reordered_levels() {
    for (weight, expected, slope, se) in [
        ("", 96.38422011762411, 0.543446150056186, 0.699744996353966),
        (
            "WEIGHT BY w.",
            106.488525532419,
            0.277072758078687,
            0.675570625000468,
        ),
    ] {
        for model in [
            "h z",
            "z h",
            "h z /INTERCEPT=EXCLUDE",
            "z h /INTERCEPT=EXCLUDE",
        ] {
            let t = crate::common::run_on(
                SHIFTED,
                &format!(
                    "COMPUTE z=xm*(g<>1).
COMPUTE h=4-g.
{weight}
NOMREG nom BY h WITH z /MODEL={model} /PRINT=PARAMETER MFI KERNEL."
                ),
            );
            kernel(
                &t,
                expected,
                if model.contains("EXCLUDE") { 8.0 } else { 6.0 },
            );
            check_shifted(&t, PE, "1 / z", "B", slope);
            check_shifted(&t, PE, "1 / z", "Std. Error", se);
        }
    }
}

#[test]
fn nomreg_group_offsets_keep_small_within_group_differences() {
    // The R fit uses the remaining differences in the stored z values.
    for model in ["z g", "g z"] {
        let t = crate::common::run_on(
            SHIFTED,
            &format!(
                "COMPUTE z=x*1E-4+1E6*(g-2).
NOMREG nom BY g WITH z /MODEL={model} /PRINT=PARAMETER MFI KERNEL."
            ),
        );
        kernel(&t, 96.7165246890944, 6.0);
        check_shifted(&t, PE, "1 / z", "B", 4425.20794419704);
        check_shifted(&t, PE, "1 / z", "Std. Error", 5212.87038093572);
    }
}

#[test]
fn nomreg_group_offsets_preserve_exact_alias_order() {
    for (model, slope, indicator) in [("g z", 0.0, 1.0), ("z g", 1.0, 0.0)] {
        let t = crate::common::run_on(
            SHIFTED,
            &format!(
                "COMPUTE z=.3+1E6*(g<>1).
NOMREG nom BY g WITH z /MODEL={model} /PRINT=PARAMETER MFI KERNEL."
            ),
        );
        kernel(&t, 99.17344077240504, 4.0);
        assert_eq!(value(&t, PE, "1 / z", "df"), slope);
        assert_eq!(value(&t, PE, "1 / [g=1]", "df"), indicator);
    }
}

#[test]
fn nomreg_group_offsets_stepwise_entry_in_both_orders() {
    // Use the fitted probabilities of each reduced model in the R score test.
    for (model, df, score, lr) in [
        ("g | FORWARD=z", 2.0, 2.43703011320119, 2.45691769311518),
        ("z | FORWARD=g", 4.0, 4.45230845920823, 4.58784145649536),
    ] {
        for (method, chi) in [("SCORE", score), ("LR", lr)] {
            let t = crate::common::run_on(
                SHIFTED,
                &format!(
                    "COMPUTE z=x+1E6*(g<>1).
NOMREG nom BY g WITH z /MODEL={model} /STEPWISE=ENTRYMETHOD({method}) PIN(.95)
 /PRINT=STEP MFI KERNEL."
                ),
            );
            kernel(&t, 96.71652307928984, 6.0);
            assert_eq!(value(&t, STEP, "1", SEL_DF), df);
            check_shifted(&t, STEP, "1", SEL_CHI, chi);
        }
    }
}

#[test]
fn nomreg_shifted_slopes_keep_the_first_independent_columns() {
    let t = shifted("g xm g*xm");
    kernel(&t, 95.0613926370093, 10.0);
    check_shifted(&t, PE, "1 / [g=1] * xm", "B", -0.478420244966659);
    check_shifted(&t, PE, "1 / [g=1] * xm", "Std. Error", 1.44660303103786);
    check_shifted(&t, PE, "2 / [g=1]", "B", 1582130.17027704);
    check_shifted(
        &t,
        "Asymptotic Covariance Matrix",
        "1: [g=1]",
        "1: [g=1] * xm",
        -2092665.16448259,
    );
    assert_eq!(value(&t, PE, "1 / [g=3] * xm", "df"), 0.0);
    assert_eq!(value(&t, LRT, "xm", DF), 0.0);
    assert_eq!(value(&t, LRT, "g", DF), 4.0);
    assert!((value(&t, LRT, "g", REDUCED) - 96.7165245822937).abs() < 1e-8);
    assert!((value(&t, LRT, "g * xm", REDUCED) - 96.7165230792211).abs() < 1e-8);
    let t = shifted("g*xm g xm");
    kernel(&t, 95.0613926370093, 10.0);
    assert_eq!(value(&t, PE, "1 / xm", "df"), 0.0);
    check_shifted(&t, PE, "1 / [g=3] * xm", "B", 0.833639496277524);
    for model in ["g*xb g", "g g*xb"] {
        let t = shifted(model);
        kernel(&t, 95.0613926409764, 10.0);
        check_shifted(&t, PE, "2 / [g=2] * xb", "B", 0.0536305331419912);
        check_shifted(&t, PE, "2 / [g=2] * xb", "Std. Error", 0.0805456557773439);
    }
}

#[test]
fn nomreg_slopes_alone_keep_the_common_intercept() {
    let t = shifted("g*xm");
    kernel(&t, 96.7165245822937, 6.0);
    check_shifted(&t, PE, "1 / Intercept", "B", -442522.937940007);
    check_shifted(&t, PE, "2 / [g=3] * xm", "Std. Error", 0.455071762549168);
    let t = shifted("g*xb");
    kernel(&t, 96.7165232316673, 6.0);
    check_shifted(&t, PE, "1 / [g=2] * xb", "B", 0.0442521243714569);
}

#[test]
fn nomreg_group_slopes_keep_their_rank_in_different_units() {
    // Rescaling group 3 changes only its slope and SE in the unshifted R fit.
    // Relabel the same group to put its column first as well as last.
    for (labels, small) in [("g", 3), ("4-g", 1)] {
        let t = crate::common::run_on(
            SHIFTED,
            &format!(
                "COMPUTE z=x.
IF (g=3) z=x*1E-7.
COMPUTE h={labels}.
NOMREG nom BY h WITH z /MODEL=h*z /PRINT=PARAMETER MFI KERNEL."
            ),
        );
        kernel(&t, 97.3466925529951, 6.0);
        let row = format!("1 / [h={small}] * z");
        check_shifted(&t, PE, &row, "B", 0.319506751934988 / 1e-7);
        check_shifted(&t, PE, &row, "Std. Error", 0.60371108133856 / 1e-7);
        check_shifted(&t, PE, "2 / [h=2] * z", "B", 0.897571086527605);
        check_shifted(&t, PE, "2 / [h=2] * z", "Std. Error", 0.50892341465287);
    }
}

#[test]
fn nomreg_group_slope_basis_uses_the_fit_weights() {
    // At equal weights the relative pivot is 3/7 for the last slope and
    // 4/7 for the sum. With w the same pivots are 5/7 and 2/7.
    let data = "DATA LIST FREE /g x y w.
BEGIN DATA
1 1 1 9
1 1 2 9
1 3 1 9
1 3 2 9
2 2 1 2
2 2 2 2
END DATA.
";
    for (weight, n) in [("", 6.0), ("WEIGHT BY w.", 40.0)] {
        let t = crate::common::run_on(
            data,
            &format!(
                "{weight}
NOMREG y BY g WITH x /MODEL=g*x /CRITERIA=SINGULAR(.5) /PRINT=MFI KERNEL."
            ),
        );
        kernel(&t, 2.0 * n * std::f64::consts::LN_2, 2.0);
    }
}

const ORDERED_SLOPES: &str = "DATA LIST FREE /g x y z.
BEGIN DATA
1 1 17 -1
1 1 29 1
1 1 17 1
1 1 29 -1
2 1 17 -1
2 1 29 1
2 1 17 1
2 1 29 -1
3 .9 17 -1
3 .9 29 1
3 1.1 17 -1
3 1.1 29 1
END DATA.
COMPUTE c=0.
";

#[test]
fn nomreg_only_retained_columns_can_shift_a_later_slope() {
    // QR gives relative pivots .75 for slope 2 and .7536945813 for
    // slope 3 after slope 1. The same issue arises with group indicators.
    for model in ["g*x", "g g*x", "g*x g"] {
        let t = crate::common::run_on(
            ORDERED_SLOPES,
            &format!(
                "NOMREG y BY g WITH x /MODEL={model} /CRITERIA=SINGULAR(.8) /PRINT=PARAMETER MFI KERNEL."
            ),
        );
        kernel(&t, 24.0 * std::f64::consts::LN_2, 1.0);
        assert_eq!(value(&t, PE, "17 / [g=3] * x", "df"), 0.0);
    }
    // At .7 the second slope is retained and the centered sum has pivot 1.
    let t = crate::common::run_on(
        ORDERED_SLOPES,
        "NOMREG y BY g WITH x /MODEL=g*x /CRITERIA=SINGULAR(.7) /PRINT=PARAMETER MFI KERNEL.",
    );
    kernel(&t, 24.0 * std::f64::consts::LN_2, 3.0);
    check_shifted(&t, PE, "17 / [g=3] * x", "Std. Error", 10.0);
}

#[test]
fn nomreg_score_entry_keeps_the_retained_prefix() {
    // The zero column adds no rank. For z the score is 2 and information 3.
    let t = crate::common::run_on(
        ORDERED_SLOPES,
        "NOMREG y BY g WITH x z c /MODEL=g*x | FORWARD=c z
 /STEPWISE=ENTRYMETHOD(SCORE) PIN(.95) /CRITERIA=SINGULAR(.8)
 /PRINT=PARAMETER STEP MFI KERNEL LRT.",
    );
    kernel(&t, 15.27634003907551, 2.0);
    assert_eq!(value(&t, STEP, "1", SEL_DF), 1.0);
    check_shifted(&t, STEP, "1", SEL_CHI, 4.0 / 3.0);
    check_shifted(&t, PE, "17 / z", "B", -std::f64::consts::LN_2);
    assert_eq!(value(&t, LRT, "z", DF), 1.0);
    check_shifted(&t, LRT, "z", REDUCED, 24.0 * std::f64::consts::LN_2);
}

fn check_lr_warning(engine: &Engine, reduced: usize, full: usize) {
    let message =
        format!("for g: the reduced model has {reduced} parameters and the full model has {full}");
    assert!(
        engine.warnings().iter().any(|w| w.contains(&message)),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn nomreg_lr_keeps_reduced_criteria_when_rank_increases() {
    // At .7 the indicators leave the last paired slope with pivot .6.
    // Omitting g instead lets all three slopes survive alongside the intercept.
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{ORDERED_SLOPES}NOMREG y BY g WITH x /MODEL=g g*x
 /CRITERIA=SINGULAR(.7) /PRINT=IC MFI KERNEL LRT."
        ),
    );
    let ll = 24.0 * std::f64::consts::LN_2;
    kernel(&t, ll, 2.0);
    check_shifted(&t, LRT, "g", REDUCED, ll);
    check_shifted(
        &t,
        LRT,
        "g",
        "Model Fitting Criteria / AIC of Reduced Model",
        ll + 8.0,
    );
    check_shifted(
        &t,
        LRT,
        "g",
        "Model Fitting Criteria / BIC of Reduced Model",
        ll + 4.0 * 12_f64.ln(),
    );
    for column in [CHI, DF, SIG] {
        assert_eq!(cell(&t, LRT, "g", column), &Cell::Empty);
    }
    assert_eq!(value(&t, LRT, "g * x", CHI), 0.0);
    assert_eq!(value(&t, LRT, "g * x", DF), 0.0);
    assert_eq!(cell(&t, LRT, "g * x", SIG), &Cell::Empty);
    check_lr_warning(&engine, 4, 3);
}

#[test]
fn nomreg_lr_backward_can_remove_another_effect() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{ORDERED_SLOPES}NOMREG y BY g WITH x /MODEL= | BACKWARD=g g*x
 /CRITERIA=SINGULAR(.7) /STEPWISE=RULE(NONE) REMOVALMETHOD(LR) MINEFFECT(1)
 /PRINT=STEP MFI KERNEL."
        ),
    );
    assert_eq!(steps(&t)[1], ("Removed".into(), "g * x".into()));
    assert_eq!(value(&t, STEP, "1", SEL_DF), 0.0);
    assert_eq!(value(&t, STEP, "1", SEL_SIG), 1.0);
    kernel(&t, 24.0 * std::f64::consts::LN_2, 2.0);
    check_lr_warning(&engine, 4, 3);
}

#[test]
fn nomreg_lr_forward_can_enter_another_effect() {
    // Independent weighted binomial fits give a smaller entry p for g*x
    // than for r. Adding g would then reduce the fitted parameter count.
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{ORDERED_SLOPES}COMPUTE r=z*(g<>3).
COMPUTE w=2+.2*r*(2*(y=29)-1).
IF (g=3) w=2+(2*(x>1)-1)*(2*(y=29)-1).
WEIGHT BY w.
NOMREG y BY g WITH x r /MODEL= | FORWARD=g g*x r
 /CRITERIA=SINGULAR(.7) /STEPWISE=RULE(NONE) ENTRYMETHOD(LR) PIN(.95)
 /PRINT=STEP MFI KERNEL."
        ),
    );
    assert_eq!(
        steps(&t),
        [
            ("Entered".into(), "Intercept".into()),
            ("Entered".into(), "g * x".into()),
            ("Entered".into(), "r".into()),
        ]
    );
    check_shifted(&t, STEP, "1", SEL_CHI, 2.09299257505819);
    check_shifted(&t, STEP, "2", SEL_CHI, 0.160267739083416);
    assert_eq!(value(&t, STEP, "1", SEL_DF), 3.0);
    assert_eq!(value(&t, STEP, "2", SEL_DF), 1.0);
    kernel(&t, 31.01780435273577, 4.0);
    check_lr_warning(&engine, 4, 3);
    check_lr_warning(&engine, 5, 4);
}

const PAIRED_MODELS: [(&str, f64); 6] = [
    ("g g*x", 3.0),
    ("g*x g", 3.0),
    ("g g*x /INTERCEPT=EXCLUDE", 4.0),
    ("g*x g /INTERCEPT=EXCLUDE", 4.0),
    ("g x /INTERCEPT=EXCLUDE", 3.0),
    ("x g /INTERCEPT=EXCLUDE", 3.0),
];

#[test]
fn nomreg_orthogonal_slopes_keep_their_rank_in_either_order() {
    // Both group slopes are orthogonal to the indicators. With an intercept
    // the second indicator is the only redundant column.
    for (model, df) in PAIRED_MODELS {
        let t = crate::common::run_on(
            "DATA LIST FREE /g x y.
BEGIN DATA
1 -1 17
1 -1 29
1 1 17
1 1 29
2 -1 17
2 -1 29
2 1 17
2 1 29
END DATA.
",
            &format!(
                "NOMREG y BY g WITH x /MODEL={model} /CRITERIA=SINGULAR(.8) /PRINT=PARAMETER MFI KERNEL."
            ),
        );
        kernel(&t, 16.0 * std::f64::consts::LN_2, df);
        if model.contains("g*x") {
            check_shifted(&t, PE, "17 / [g=1] * x", "Std. Error", 1.0);
            assert_eq!(value(&t, PE, "17 / [g=2]", "df"), df - 3.0);
        }
    }
}

#[test]
fn nomreg_tiny_weight_at_a_large_predictor_keeps_the_slope() {
    // The two distant cases add 2 to the weighted sum of squares in group 1.
    // At probability 1/2, slope information is a quarter of the within-group sum.
    for (model, df) in PAIRED_MODELS {
        let t = crate::common::run_on(
            "DATA LIST FREE /g x y w.
BEGIN DATA
1 -1 17 1
1 -1 29 1
1 1 17 1
1 1 29 1
1 1E6 17 1E-12
1 1E6 29 1E-12
2 -1 17 1
2 -1 29 1
2 1 17 1
2 1 29 1
END DATA.
WEIGHT BY w.
",
            &format!("NOMREG y BY g WITH x /MODEL={model} /PRINT=PARAMETER MFI KERNEL LRT."),
        );
        kernel(&t, (16.0 + 4e-12) * std::f64::consts::LN_2, df);
        let (row, ss) = if model.contains("g*x") {
            ("17 / [g=1] * x", 6.0)
        } else {
            ("17 / x", 10.0)
        };
        let within = ss - (2e-6_f64).powi(2) / (4.0 + 2e-12);
        check_shifted(&t, PE, row, "Std. Error", (4.0 / within).sqrt());
        assert_eq!(
            value(&t, LRT, "g", DF),
            if model.contains("EXCLUDE") { 2.0 } else { 1.0 }
        );
    }
}

#[test]
fn nomreg_indicators_supply_a_constant_without_an_intercept() {
    for model in ["g xb", "xb g"] {
        let t = shifted(&format!("{model} /INTERCEPT=EXCLUDE"));
        kernel(&t, 96.7165230813597, 8.0);
        check_shifted(&t, PE, "1 / [g=1]", "B", -4425213.84034886);
        check_shifted(&t, PE, "2 / xb", "Std. Error", 0.0455071721472652);
    }
}

#[test]
fn nomreg_stepwise_tests_the_shifted_candidate() {
    for (method, chi) in [("LR", 1.6551304422118), ("SCORE", 1.56948729071254)] {
        let t = shifted(&format!(
            "g xm | FORWARD=g*xm /STEPWISE=ENTRYMETHOD({method}) PIN(.95)"
        ));
        kernel(&t, 95.0613926370093, 10.0);
        assert_eq!(value(&t, STEP, "1", SEL_DF), 4.0);
        check_shifted(&t, STEP, "1", SEL_CHI, chi);
    }
}

#[test]
fn nomreg_weighted_slopes_use_only_observed_group_combinations() {
    // Only three of the six combinations occur. Reversing the factor order
    // changes which group's slope is the coefficient of xm.
    for (factors, b, se) in [
        ("g*h", 0.95701987410133, 1.23708063171991),
        ("h*g", 0.390715580374817, 0.711284673582281),
    ] {
        let t = crate::common::run_on(
            SHIFTED,
            &format!(
                "COMPUTE h=(g=1).
WEIGHT BY w.
NOMREG nom BY g h WITH xm /MODEL=g*h xm {factors}*xm /PRINT=PARAMETER MFI KERNEL."
            ),
        );
        kernel(&t, 104.553652491116, 10.0);
        check_shifted(&t, PE, "1 / xm", "B", b);
        check_shifted(&t, PE, "1 / xm", "Std. Error", se);
    }
}

#[test]
fn nomreg_constant_group_keeps_the_earlier_term_and_other_slopes() {
    // In group 1 the slope is exactly a multiple of the indicator.
    // The R fit uses three group constants and two unshifted slopes.
    for (model, first) in [("g g*z", 1.0), ("g*z g", 0.0)] {
        let t = crate::common::run_on(
            SHIFTED,
            &format!(
                "COMPUTE z=1E6+x*(g<>1).
NOMREG nom BY g WITH z /MODEL={model} /PRINT=PARAMETER MFI KERNEL."
            ),
        );
        kernel(&t, 95.3965609953864, 8.0);
        assert_eq!(value(&t, PE, "1 / [g=1]", "df"), first);
        assert_eq!(value(&t, PE, "1 / [g=1] * z", "df"), 1.0 - first);
        check_shifted(&t, PE, "1 / [g=3] * z", "Std. Error", 1.212200930008226);
    }
}

#[test]
fn nomreg_singular_still_controls_nearly_dependent_predictors() {
    // The fraction of z's variance left after x is 3.792617e-7.
    for (tol, expected, df) in [
        ("1E-6", 98.6329638421795, 2.0),
        ("1E-8", 98.570778013397, 4.0),
    ] {
        let t = crate::common::run_on(
            SHIFTED,
            &format!(
                "COMPUTE z=x+.001*(g=1).
NOMREG nom WITH x z /MODEL=x z /CRITERIA=SINGULAR({tol}) /PRINT=PARAMETER MFI KERNEL."
            ),
        );
        kernel(&t, expected, df);
        assert_eq!(value(&t, PE, "1 / x", "df"), 1.0);
    }
}
