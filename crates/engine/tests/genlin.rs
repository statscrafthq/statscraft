//! GENLIN on synthetic data. The expected numbers come from an independent fit of the same
//! models in a general statistics package (its generalized linear model routine, its negative
//! binomial and proportional odds routines), with the standard errors from a numerical second
//! derivative of the log likelihood where the documented observed information differs from
//! the package's expected one. Where the documentation defines a statistic differently from
//! the package (the scale, the subpopulation deviance of a binary response, the multinomial
//! constant), the test converts as its comment says.

use crate::common::find_or_list as find;
use crate::common::{number, run};
use statscraft_data::Values;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

fn tables_of(source: &str) -> Vec<Table> {
    run(&mut Engine::default(), source)
}

fn run_error(source: &str) -> String {
    let (commands, errors) = parse(source);
    if let Some(e) = errors.first() {
        return e.message.clone();
    }
    let mut engine = Engine::default();
    for command in &commands {
        if let Err(error) = engine.execute(&command.command) {
            return error.0;
        }
    }
    panic!("no error");
}

/// The row headers joined with " / ", an empty header taking the one above it.
fn row_keys(table: &Table) -> Vec<String> {
    let mut carried = vec![String::new(); table.row_headers];
    table
        .rows
        .iter()
        .map(|row| {
            for (level, cell) in row.iter().take(table.row_headers).enumerate() {
                if let Cell::Text(t) = cell {
                    carried[level] = t.clone();
                    for deeper in carried.iter_mut().skip(level + 1) {
                        deeper.clear();
                    }
                }
            }
            carried
                .iter()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .collect()
}

fn cell<'t>(tables: &'t [Table], title: &str, row: &str, column: &str) -> &'t Cell {
    let table = find(tables, title);
    let r = if table.row_headers == 0 {
        0
    } else {
        row_keys(table)
            .iter()
            .position(|k| k == row)
            .unwrap_or_else(|| panic!("{title}: no row {row} in {:?}", row_keys(table)))
    };
    let c = table
        .column_titles()
        .iter()
        .position(|t| t == column)
        .unwrap_or_else(|| panic!("{title}: no column {column} in {:?}", table.column_titles()));
    &table.rows[r][c]
}

fn get(tables: &[Table], title: &str, row: &str, column: &str) -> f64 {
    number(cell(tables, title, row, column))
}

fn close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance * expected.abs().max(1.0),
        "{what}: {actual} against {expected}"
    );
}

fn values(engine: &Engine, name: &str) -> Vec<Option<f64>> {
    let data = engine.dataset().unwrap();
    match data.variable(name).unwrap().values() {
        Values::Numeric(v) => (0..data.case_count()).map(|k| v.get(k)).collect(),
        Values::String(_) => panic!("{name} is a string"),
    }
}

const SE: &str = "Std. Error";
const B: &str = "B";
const PE: &str = "Parameter Estimates";
const FIT: &str = "Goodness of Fit";

/// Repairs at bike shops over a number of opening hours, by shop, zone and temperature.
const COUNTS: &str = "DATA LIST FREE /repairs shop (F1) zone (A5) hours temp.
BEGIN DATA.
97 1 north 75 19.9 13 2 north 55 17 13 3 south 59 7.6 15 1 south 51 17.1 9 2 north 50 8 14 3 north 40 11.7
10 1 south 31 13.5 3 2 south 50 17.9 6 3 north 30 8.3 17 1 north 49 11.4 12 2 south 76 15.3 18 3 south 74 25
5 1 north 39 16.1 4 2 north 75 13.6 7 3 south 38 28.8 43 1 south 76 11.8 27 2 north 69 20.1 25 3 north 64 12.9
4 1 south 22 14.2 10 2 south 40 24.1 41 3 north 77 23.7 16 1 north 78 10 16 2 south 69 15.2 7 3 south 33 14.1
38 1 north 73 13.7 9 2 north 43 19 4 3 south 38 11.9 24 1 south 65 26.7 17 2 north 40 29.1 11 3 north 33 12.4
21 1 south 75 16.9 1 2 south 68 10.3 14 3 north 63 21 19 1 north 71 9 3 2 south 57 12.8 13 3 south 41 12.3
END DATA.
COMPUTE lnh = LN(hours).
";

/// Whether a seed sprouted, by soil and moisture; every setting repeats four times.
const SEEDS: &str = "DATA LIST FREE /sprout (F1) soil (A4) moist.
BEGIN DATA.
0 clay 2 1 clay 4 1 clay 6 1 clay 8 0 clay 2 1 clay 4 1 clay 6 1 clay 8 0 clay 2 1 clay 4 1 clay 6 1 clay 8
1 clay 2 1 clay 4 1 clay 6 1 clay 8 0 loam 2 1 loam 4 1 loam 6 1 loam 8 1 loam 2 1 loam 4 1 loam 6 0 loam 8
1 loam 2 1 loam 4 1 loam 6 0 loam 8 1 loam 2 1 loam 4 1 loam 6 1 loam 8 0 sand 2 1 sand 4 0 sand 6 1 sand 8
0 sand 2 0 sand 4 1 sand 6 1 sand 8 0 sand 2 0 sand 4 1 sand 6 1 sand 8 0 sand 2 0 sand 4 1 sand 6 0 sand 8
END DATA.
";

/// The same seeds counted per soil and moisture: sprouted out of planted.
const TRAYS: &str = "DATA LIST FREE /soil (A4) moist ok planted.
BEGIN DATA.
clay 2 1 4 loam 2 3 4 sand 2 0 4 clay 4 4 4 loam 4 4 4 sand 4 1 4
clay 6 4 4 loam 6 4 4 sand 6 3 4 clay 8 4 4 loam 8 2 4 sand 8 3 4
END DATA.
";

/// The cost of a repair job by crew and job size.
const COSTS: &str = "DATA LIST FREE /cost crew size.
BEGIN DATA.
37.33 1 3.1 18.55 2 3.7 24.67 1 4.1 42.01 2 3.3 92.89 1 7.8 8.7 2 3.8
41.29 1 2.7 53.52 2 6.6 39.09 1 4.4 61.17 2 4.2 74.47 1 6.5 29.99 2 6.2
19.89 1 1.9 48.7 2 2.6 39.38 1 6.2 20.07 2 5.9 42.14 1 6.9 59.58 2 5.3
116.65 1 9.2 58.64 2 8.1 42.39 1 4.5 42.56 2 8.2 106.8 1 2.7 13.26 2 2.4
70.16 1 5.5 37.11 2 5.4 18.41 1 1.1 34.09 2 4.9 43.17 1 5.5 17.27 2 4.8
END DATA.
";

/// A taste rating from 1 to 4 by recipe and the amount of sugar.
const TASTES: &str = "DATA LIST FREE /taste recipe sugar.
BEGIN DATA.
2 1 1.7 2 2 3 4 3 3.5 4 1 2.2 4 2 2.6 2 3 3.2 4 1 3.7 4 2 1.9 1 3 1 2 1 0.3 1 2 1.7 1 3 1.5
4 1 3 2 2 2.7 1 3 1.2 3 1 1.6 2 2 3.6 4 3 3.4 1 1 0.2 2 2 2.8 3 3 4.5 3 1 3.5 1 2 2.9 1 3 0.2
1 1 2.1 2 2 2.1 1 3 2.6 1 1 0.1 1 2 1.6 1 3 4.5 3 1 2.7 4 2 0.1 2 3 1.1 4 1 4.5 1 2 0.4 3 3 0.3
2 1 1.7 1 2 2.4 2 3 1.8 1 1 3.7 1 2 4.1 2 3 4.4 4 1 0.4 2 2 2.3 3 3 0.2
END DATA.
";

#[test]
fn poisson_log_link_with_offset_factors_and_covariate() {
    let source = format!(
        "{COUNTS}GENLIN repairs BY shop zone WITH temp
  /MODEL shop zone temp DISTRIBUTION=POISSON LINK=LOG OFFSET=lnh
  /PRINT CPS DESCRIPTIVES MODELINFO FIT SUMMARY SOLUTION(EXPONENTIATED).
"
    );
    let t = tables_of(&source);
    let tol = 1e-7;
    for (row, b, se) in [
        ("(Intercept)", -2.3728723390191_f64, 0.17307140907605),
        ("[shop=1]", 0.5133412346991, 0.09748265262000),
        ("[shop=2]", -0.4440615729282, 0.11782406740205),
        ("[zone=north]", 0.5274349570969, 0.08579585563451),
        ("temp", 0.0471669239866, 0.00721654635595),
    ] {
        close(get(&t, PE, row, B), b, tol, row);
        close(get(&t, PE, row, SE), se, 1e-6, row);
        close(get(&t, PE, row, "Exp(B)"), b.exp(), tol, row);
        close(
            get(&t, PE, row, "Hypothesis Test / Wald Chi-Square"),
            (b / se).powi(2),
            1e-6,
            row,
        );
    }
    assert_eq!(get(&t, PE, "[shop=3]", B), 0.0);
    assert_eq!(get(&t, PE, "(Scale)", B), 1.0);
    close(
        get(&t, FIT, "Deviance", "Value"),
        152.574831177,
        tol,
        "deviance",
    );
    assert_eq!(get(&t, FIT, "Deviance", "df"), 31.0);
    close(
        get(&t, FIT, "Pearson Chi-Square", "Value"),
        153.283974669,
        tol,
        "pearson",
    );
    close(
        get(&t, FIT, "Log Likelihood", "Value"),
        -154.100460417,
        tol,
        "ll",
    );
    close(
        get(&t, FIT, "Akaike's Information Criterion (AIC)", "Value"),
        318.200920834,
        tol,
        "aic",
    );
    close(
        get(&t, FIT, "Finite Sample Corrected AIC (AICC)", "Value"),
        320.200920834,
        tol,
        "aicc",
    );
    close(
        get(&t, FIT, "Bayesian Information Criterion (BIC)", "Value"),
        326.118515526,
        tol,
        "bic",
    );
    close(
        get(&t, FIT, "Consistent AIC (CAIC)", "Value"),
        331.118515526,
        tol,
        "caic",
    );
    close(
        get(&t, "Omnibus Test", "", "Likelihood Ratio Chi-Square"),
        147.725883552,
        1e-6,
        "omnibus",
    );
    assert_eq!(get(&t, "Omnibus Test", "", "df"), 4.0);
    // Type III Wald; the intercept's hypothesis averages the factor levels
    for (row, chi, df) in [
        ("(Intercept)", 235.540446556, 1.0),
        ("shop", 84.8959269196, 2.0),
        ("zone", 37.7924634053, 1.0),
        ("temp", 42.7185297917, 1.0),
    ] {
        close(
            get(
                &t,
                "Tests of Model Effects",
                row,
                "Type III / Wald Chi-Square",
            ),
            chi,
            1e-6,
            row,
        );
        assert_eq!(get(&t, "Tests of Model Effects", row, "Type III / df"), df);
    }
    assert_eq!(get(&t, "Case Processing Summary", "Excluded", "N"), 0.0);
    assert_eq!(
        get(
            &t,
            "Categorical Variable Information",
            "Factor / zone / north",
            "N"
        ),
        18.0
    );
    close(
        get(
            &t,
            "Continuous Variable Information",
            "Offset / lnh",
            "Maximum",
        ),
        78f64.ln(),
        1e-12,
        "offset max",
    );
}

#[test]
fn poisson_likelihood_ratio_tests_of_type_one_and_three() {
    let source = format!(
        "{COUNTS}GENLIN repairs BY shop zone WITH temp
  /MODEL shop zone temp DISTRIBUTION=POISSON OFFSET=lnh
  /CRITERIA ANALYSISTYPE=ALL(LR)
  /PRINT SUMMARY.
"
    );
    let t = tables_of(&source);
    let title = "Tests of Model Effects";
    // Type I adds the effects in order, starting from the model with no parameters
    for (row, chi) in [
        ("(Intercept)", 1322.74847714),
        ("shop", 78.6191950474),
        ("zone", 27.3608720367),
        ("temp", 41.7458164682),
    ] {
        close(
            get(&t, title, row, "Type I / Likelihood Ratio Chi-Square"),
            chi,
            1e-6,
            row,
        );
    }
    for (row, chi, df) in [
        ("(Intercept)", 272.781148487, 1.0),
        ("shop", 89.50535793, 2.0),
        ("zone", 39.13430519, 1.0),
        ("temp", 41.74581647, 1.0),
    ] {
        close(
            get(&t, title, row, "Type III / Likelihood Ratio Chi-Square"),
            chi,
            1e-6,
            row,
        );
        assert_eq!(get(&t, title, row, "Type III / df"), df);
    }
    assert!(t.iter().all(|t| t.title != PE), "PRINT names only SUMMARY");
}

#[test]
fn estimated_marginal_means_on_the_response_scale_with_pairwise_comparisons() {
    let source = format!(
        "{COUNTS}GENLIN repairs BY shop zone WITH temp
  /MODEL shop zone temp DISTRIBUTION=POISSON OFFSET=lnh
  /PRINT NONE
  /EMMEANS TABLES=shop COMPARE=shop
  /EMMEANS TABLES=shop SCALE=TRANSFORMED COMPARE=shop PADJUST=BONFERRONI.
"
    );
    let t = tables_of(&source);
    let emm = "Estimated Marginal Means: shop";
    let means = [0.429188297524, 0.164760505386, 0.256865990177];
    let ses = [0.024832961727, 0.0151709523942, 0.02060564689];
    for (i, (m, se)) in means.iter().zip(&ses).enumerate() {
        let row = format!("{}", i + 1);
        close(get(&t, emm, &row, "Mean"), *m, 1e-7, "mean");
        close(get(&t, emm, &row, SE), *se, 1e-6, "se");
    }
    let pairs = "Pairwise Comparisons: shop";
    close(
        get(&t, pairs, "1 / 2", "Mean Difference (I-J)"),
        0.264427792138,
        1e-7,
        "1-2",
    );
    close(get(&t, pairs, "1 / 2", SE), 0.0287682978811, 1e-6, "1-2 se");
    close(
        get(&t, pairs, "2 / 3", "Sig."),
        0.000194656489143,
        1e-4,
        "2-3 p",
    );
    close(
        get(&t, pairs, "3 / 2", "Mean Difference (I-J)"),
        0.092105484791,
        1e-7,
        "3-2",
    );
    close(
        get(&t, "Overall Test Results: shop", "", "Wald Chi-Square"),
        85.4950944472,
        1e-6,
        "overall",
    );
    // the second EMMEANS: means of the linear predictor, Bonferroni over the three pairs
    let second: Vec<&Table> = t.iter().filter(|t| t.title == emm).collect();
    assert_eq!(second.len(), 2);
    let log_mean = number(&second[1].rows[0][1]);
    close(log_mean, means[0].ln(), 1e-7, "transformed mean");
    let p_second: Vec<&Table> = t.iter().filter(|t| t.title == pairs).collect();
    let sig = p_second[1]
        .column_titles()
        .iter()
        .position(|c| c == "Sig.")
        .unwrap();
    let p = number(&p_second[1].rows[3][sig]);
    assert!(p > 0.0 && p <= 1.0);
}

#[test]
fn saved_predictions_and_residuals_of_a_poisson_model() {
    let mut engine = Engine::default();
    run(
        &mut engine,
        &format!(
            "{COUNTS}GENLIN repairs BY shop zone WITH temp
  /MODEL shop zone temp DISTRIBUTION=POISSON OFFSET=lnh
  /PRINT NONE
  /SAVE XBPRED XBSTDERROR MEANPRED RESID PEARSONRESID DEVIANCERESID LEVERAGE COOK(cook).
"
        ),
    );
    for (name, expected) in [
        ("XBPredicted", [3.92401375365, 2.51967193815, 2.06313372718]),
        (
            "XBStandardError",
            [0.0745055999586, 0.0948665287583, 0.130181677004],
        ),
        (
            "MeanPredicted",
            [50.6031462719, 12.424519984, 7.87059550416],
        ),
        ("Residual", [46.3968537281, 0.575480016042, 5.12940449584]),
        (
            "PearsonResidual",
            [6.52228498605, 0.163264001869, 1.82836606283],
        ),
        (
            "DevianceResidual",
            [5.78286729624, 0.162027373913, 1.66984951283],
        ),
        ("Leverage", [0.280902337644, 0.111816434284, 0.133385099611]),
        ("cook", [4.62177859847, 0.000755633221734, 0.118743900997]),
    ] {
        let v = values(&engine, name);
        for (i, e) in expected.iter().enumerate() {
            close(v[i].unwrap(), *e, 1e-6, name);
        }
    }
}

#[test]
fn binary_logistic_models_the_first_value_unless_reference_says_otherwise() {
    let modeled_one = tables_of(&format!(
        "{SEEDS}GENLIN sprout (REFERENCE=FIRST) BY soil WITH moist
  /MODEL soil moist DISTRIBUTION=BINOMIAL LINK=LOGIT.
"
    ));
    let t = &modeled_one;
    for (row, b, se) in [
        ("(Intercept)", -2.519208059186, 1.122212999868),
        ("[soil=clay]", 2.065757097307, 0.924673337554),
        ("[soil=loam]", 2.065757097307, 0.924673337554),
        ("moist", 0.441720689869, 0.184927274179),
    ] {
        close(get(t, PE, row, B), b, 1e-6, row);
        close(get(t, PE, row, SE), se, 1e-6, row);
    }
    // deviance and Pearson over the 12 subpopulations; the log likelihood adds the binomial
    // coefficients of the subpopulations to the package's Bernoulli log likelihood
    close(
        get(t, FIT, "Deviance", "Value"),
        17.777094874,
        1e-6,
        "deviance",
    );
    assert_eq!(get(t, FIT, "Deviance", "df"), 8.0);
    close(
        get(t, FIT, "Pearson Chi-Square", "Value"),
        27.1386218848,
        1e-6,
        "pearson",
    );
    close(
        get(t, FIT, "Log Likelihood", "Value"),
        -14.1846077768,
        1e-7,
        "ll",
    );
    close(
        get(t, FIT, "Bayesian Information Criterion (BIC)", "Value"),
        43.8540195972,
        1e-7,
        "bic",
    );
    close(
        get(t, FIT, "Finite Sample Corrected AIC (AICC)", "Value"),
        37.2994481117,
        1e-7,
        "aicc",
    );
    close(
        get(t, "Omnibus Test", "", "Likelihood Ratio Chi-Square"),
        13.8086138541,
        1e-6,
        "omnibus",
    );
    close(
        get(
            t,
            "Tests of Model Effects",
            "soil",
            "Type III / Wald Chi-Square",
        ),
        6.85407421762,
        1e-6,
        "soil",
    );
    close(
        get(
            t,
            "Tests of Model Effects",
            "(Intercept)",
            "Type III / Wald Chi-Square",
        ),
        1.71939871612,
        1e-6,
        "intercept",
    );
    // by default the last value (1) is the reference, so the signs turn
    let t = tables_of(&format!(
        "{SEEDS}GENLIN sprout BY soil WITH moist /MODEL soil moist DISTRIBUTION=BINOMIAL.
"
    ));
    close(get(&t, PE, "moist", B), -0.441720689869, 1e-6, "flipped");
    let info = find(&t, "Model Information");
    assert!(
        info.caption
            .as_deref()
            .unwrap()
            .contains("models 0 as the response")
    );
}

#[test]
fn probit_standard_errors_follow_the_method() {
    let source = |method: &str| {
        format!(
            "{SEEDS}GENLIN sprout (REFERENCE=FIRST) BY soil WITH moist
  /MODEL soil moist DISTRIBUTION=BINOMIAL LINK=PROBIT {method}
  /PRINT SOLUTION.
"
        )
    };
    // the default (Fisher scoring, then Newton-Raphson) ends with the observed information,
    // which the package does not report: compared with its numerical second derivative
    let t = tables_of(&source(""));
    for (row, se) in [
        ("(Intercept)", 0.6052878180880),
        ("[soil=clay]", 0.5406311841346),
        ("moist", 0.0956474044481),
    ] {
        close(get(&t, PE, row, SE), se, 1e-5, row);
    }
    close(get(&t, PE, "moist", B), 0.230089603348, 1e-6, "probit b");
    // Fisher scoring throughout gives the package's expected information
    let t = tables_of(&source("/CRITERIA METHOD=FISHER"));
    for (row, se) in [
        ("(Intercept)", 0.6089000316098),
        ("[soil=clay]", 0.5215584903287),
        ("moist", 0.0992308962401),
    ] {
        close(get(&t, PE, row, SE), se, 1e-6, row);
    }
}

#[test]
fn events_over_trials_with_a_complementary_log_log_link() {
    let t = tables_of(&format!(
        "{TRAYS}GENLIN ok OF planted BY soil WITH moist
  /MODEL soil moist LINK=CLOGLOG.
"
    ));
    for (row, b, se) in [
        ("(Intercept)", -1.452806933210, 0.6058354762767),
        ("[soil=clay]", 1.227014713695, 0.5353231944305),
        ("[soil=loam]", 0.902706189310, 0.5004605144387),
        ("moist", 0.184726804478, 0.0877003633269),
    ] {
        close(get(&t, PE, row, B), b, 1e-6, row);
        close(get(&t, PE, row, SE), se, 1e-5, row);
    }
    close(
        get(&t, FIT, "Deviance", "Value"),
        19.9539479459,
        1e-6,
        "deviance",
    );
    close(
        get(&t, FIT, "Pearson Chi-Square", "Value"),
        20.7442955886,
        1e-6,
        "pearson",
    );
    close(
        get(&t, FIT, "Log Likelihood", "Value"),
        -15.2730343127,
        1e-7,
        "ll",
    );
    // N is the number of trials, 48, not the 12 cases
    close(
        get(&t, FIT, "Bayesian Information Criterion (BIC)", "Value"),
        46.0308726691,
        1e-7,
        "bic",
    );
    close(
        get(&t, FIT, "Finite Sample Corrected AIC (AICC)", "Value"),
        39.4763011836,
        1e-7,
        "aicc",
    );
}

#[test]
fn binary_and_events_over_trials_forms_give_the_same_fit_statistics() {
    let binary = tables_of(&format!(
        "{SEEDS}GENLIN sprout (REFERENCE=FIRST) BY soil WITH moist /MODEL soil moist DISTRIBUTION=BINOMIAL.
"
    ));
    let events = tables_of(&format!(
        "{TRAYS}GENLIN ok OF planted BY soil WITH moist /MODEL soil moist.
"
    ));
    for row in [
        "Deviance",
        "Pearson Chi-Square",
        "Log Likelihood",
        "Akaike's Information Criterion (AIC)",
        "Bayesian Information Criterion (BIC)",
    ] {
        close(
            get(&binary, FIT, row, "Value"),
            get(&events, FIT, row, "Value"),
            1e-9,
            row,
        );
    }
    close(
        get(&binary, PE, "moist", B),
        get(&events, PE, "moist", B),
        1e-9,
        "b",
    );
}

#[test]
fn gamma_log_link_with_the_scale_by_maximum_likelihood() {
    let t = tables_of(&format!(
        "{COSTS}GENLIN cost BY crew WITH size
  /MODEL crew size DISTRIBUTION=GAMMA LINK=LOG.
"
    ));
    for (row, b, se) in [
        ("(Intercept)", 2.965321195074, 0.2460265111636),
        ("[crew=1]", 0.385331299198, 0.1737440973894),
        ("size", 0.122267849099, 0.0430792248538),
    ] {
        close(get(&t, PE, row, B), b, 1e-6, row);
        close(get(&t, PE, row, SE), se, 1e-5, row);
    }
    close(get(&t, PE, "(Scale)", B), 0.226346730543, 1e-6, "scale");
    close(get(&t, PE, "(Scale)", SE), 0.056375026595, 1e-5, "scale se");
    close(
        get(&t, FIT, "Deviance", "Value"),
        7.04528416335,
        1e-6,
        "deviance",
    );
    close(
        get(&t, FIT, "Scaled Deviance", "Value"),
        7.04528416335 / 0.226346730543,
        1e-6,
        "scaled",
    );
    close(
        get(&t, FIT, "Log Likelihood", "Value"),
        -130.662267318,
        1e-7,
        "ll",
    );
    // the scale counts as a parameter
    close(
        get(&t, FIT, "Akaike's Information Criterion (AIC)", "Value"),
        269.324534637,
        1e-7,
        "aic",
    );
    close(
        get(&t, FIT, "Consistent AIC (CAIC)", "Value"),
        278.929324163,
        1e-7,
        "caic",
    );
    close(
        get(&t, "Omnibus Test", "", "Likelihood Ratio Chi-Square"),
        11.2015319527,
        1e-5,
        "omnibus",
    );
}

#[test]
fn gamma_default_inverse_link_with_fisher_scoring() {
    // the package's standard errors are its expected information times its Pearson-based
    // scale; the test takes its unscaled matrix times the maximum likelihood scale
    let t = tables_of(&format!(
        "{COSTS}GENLIN cost BY crew WITH size
  /MODEL crew size DISTRIBUTION=GAMMA /CRITERIA METHOD=FISHER.
"
    ));
    for (row, b, se) in [
        ("(Intercept)", 0.04121104144113, 0.005732176543898),
        ("[crew=1]", -0.00839158956384, 0.003973439273325),
        ("size", -0.00257573420630, 0.000832561081662),
    ] {
        close(get(&t, PE, row, B), b, 1e-6, row);
        close(get(&t, PE, row, SE), se, 1e-5, row);
    }
    let info = find(&t, "Model Information");
    assert!(matches!(&info.rows[2][1], Cell::Text(l) if l == "Power(-1)"));
}

#[test]
fn inverse_gaussian_log_link() {
    let t = tables_of(&format!(
        "{COSTS}GENLIN cost BY crew WITH size
  /MODEL crew size DISTRIBUTION=IGAUSS LINK=LOG.
"
    ));
    for (row, b, se) in [
        ("(Intercept)", 3.002759167094, 0.2796550598868),
        ("[crew=1]", 0.366420066404, 0.2052551589443),
        ("size", 0.116183551880, 0.0538745512894),
    ] {
        close(get(&t, PE, row, B), b, 1e-6, row);
        close(get(&t, PE, row, SE), se, 1e-5, row);
    }
    close(get(&t, PE, "(Scale)", B), 0.00746090703506, 1e-6, "scale");
    close(
        get(&t, FIT, "Log Likelihood", "Value"),
        -132.974188212,
        1e-7,
        "ll",
    );
    close(
        get(&t, FIT, "Deviance", "Value"),
        0.223827211052,
        1e-6,
        "deviance",
    );
}

#[test]
fn normal_identity_with_type_one_and_three_wald_tests() {
    let t = tables_of(&format!(
        "{COSTS}GENLIN cost BY crew WITH size
  /MODEL crew size /CRITERIA ANALYSISTYPE=ALL.
"
    ));
    // the maximum likelihood scale is the residual sum of squares over n
    let phi = 13090.25503 / 30.0;
    close(get(&t, PE, "(Scale)", B), phi, 1e-7, "scale");
    for (row, b, se) in [
        ("(Intercept)", 4.07653311960, 11.09496042635),
        ("[crew=1]", 18.97974501378, 7.63930534348),
        ("size", 6.42005309292, 1.92887425493),
    ] {
        close(get(&t, PE, row, B), b, 1e-7, row);
        close(get(&t, PE, row, SE), se, 1e-6, row);
    }
    close(
        get(&t, FIT, "Log Likelihood", "Value"),
        -133.744545389,
        1e-8,
        "ll",
    );
    close(
        get(&t, FIT, "Akaike's Information Criterion (AIC)", "Value"),
        275.489090779,
        1e-8,
        "aic",
    );
    close(
        get(&t, FIT, "Bayesian Information Criterion (BIC)", "Value"),
        281.093880305,
        1e-8,
        "bic",
    );
    // Type I Wald chi-squares are the sequential sums of squares over the scale
    let title = "Tests of Model Effects";
    close(
        get(&t, title, "(Intercept)", "Type I / Wald Chi-Square"),
        140.0416263,
        1e-7,
        "t1 int",
    );
    close(
        get(&t, title, "crew", "Type I / Wald Chi-Square"),
        5.304520039,
        1e-7,
        "t1 crew",
    );
    close(
        get(&t, title, "size", "Type I / Wald Chi-Square"),
        11.0782052252,
        1e-7,
        "t1 size",
    );
    close(
        get(&t, title, "crew", "Type III / Wald Chi-Square"),
        6.17266927804,
        1e-7,
        "t3 crew",
    );
    close(
        get(&t, title, "size", "Type III / Wald Chi-Square"),
        11.0782052252,
        1e-7,
        "t3 size",
    );
}

#[test]
fn deviance_scale_gives_likelihood_ratio_chi_squares_and_f_tests() {
    let t = tables_of(&format!(
        "{COSTS}GENLIN cost BY crew WITH size
  /MODEL crew size /CRITERIA SCALE=DEVIANCE ANALYSISTYPE=3(LR).
"
    ));
    let phi = 484.824260215;
    close(get(&t, PE, "(Scale)", B), phi, 1e-8, "scale");
    // the standard errors are the usual least squares ones
    close(get(&t, PE, "[crew=1]", SE), 8.05253487563, 1e-7, "se");
    close(get(&t, PE, "size", SE), 2.03321198854, 1e-7, "se");
    let title = "Tests of Model Effects";
    close(
        get(&t, title, "crew", "Type III / Likelihood Ratio Chi-Square"),
        5.55540235024,
        1e-6,
        "crew",
    );
    close(
        get(&t, title, "size", "Type III / F"),
        9.97038470267,
        1e-6,
        "size F",
    );
    assert_eq!(get(&t, title, "size", "Type III / df2"), 27.0);
    close(
        get(&t, title, "size", "Type III / Sig. (F)"),
        0.003891,
        1e-3,
        "F p",
    );
    close(
        get(&t, "Omnibus Test", "", "Likelihood Ratio Chi-Square"),
        14.7444527378,
        1e-6,
        "omnibus",
    );
    // the log likelihood is at scale 1, the adjusted one at the estimate
    let rss = 13090.25503;
    let n = 30.0_f64;
    let at_one = -0.5 * rss - 0.5 * n * (2.0 * std::f64::consts::PI).ln();
    close(
        get(&t, FIT, "Log Likelihood", "Value"),
        at_one,
        1e-8,
        "ll at 1",
    );
    let adjusted = -0.5 * rss / phi - 0.5 * n * (phi.ln() + (2.0 * std::f64::consts::PI).ln());
    close(
        get(&t, FIT, "Adjusted Log Likelihood", "Value"),
        adjusted,
        1e-8,
        "adjusted",
    );
}

#[test]
fn negative_binomial_with_k_by_maximum_likelihood() {
    let t = tables_of(&format!(
        "{COUNTS}GENLIN repairs BY shop WITH temp
  /MODEL shop temp DISTRIBUTION=NEGBIN(MLE) OFFSET=lnh.
"
    ));
    // the standard errors invert the joint information of b and ln k
    for (row, b, se) in [
        ("(Intercept)", -1.9378132406424, 0.3051993521463),
        ("[shop=1]", 0.3847826931921, 0.2220683947225),
        ("[shop=2]", -0.5105829980185, 0.2363107698291),
        ("temp", 0.0418464518189, 0.0168037053413),
    ] {
        close(get(&t, PE, row, B), b, 1e-6, row);
        close(get(&t, PE, row, SE), se, 1e-4, row);
    }
    close(
        get(&t, PE, "(Negative binomial)", B),
        0.23120338785,
        1e-6,
        "k",
    );
    close(
        get(&t, PE, "(Negative binomial)", SE),
        0.0709454472312,
        1e-4,
        "k se",
    );
    close(
        get(&t, FIT, "Log Likelihood", "Value"),
        -121.739195694,
        1e-8,
        "ll",
    );
    close(
        get(&t, FIT, "Deviance", "Value"),
        36.9699727392,
        1e-6,
        "deviance",
    );
    // k counts against the degrees of freedom and as a parameter
    assert_eq!(get(&t, FIT, "Deviance", "df"), 31.0);
    close(
        get(&t, FIT, "Akaike's Information Criterion (AIC)", "Value"),
        253.478391388,
        1e-8,
        "aic",
    );
    close(
        get(&t, "Omnibus Test", "", "Likelihood Ratio Chi-Square"),
        14.8455552637,
        1e-5,
        "omnibus",
    );
}

#[test]
fn negative_binomial_with_k_fixed_at_its_default() {
    let t = tables_of(&format!(
        "{COUNTS}GENLIN repairs BY shop WITH temp
  /MODEL shop temp DISTRIBUTION=NEGBIN OFFSET=lnh.
"
    ));
    for (row, b, se) in [
        ("(Intercept)", -1.9420134230985, 0.558263541127),
        ("[shop=1]", 0.3631233663885, 0.421805323114),
        ("temp", 0.0425706369157, 0.0318437254368),
    ] {
        close(get(&t, PE, row, B), b, 1e-6, row);
        close(get(&t, PE, row, SE), se, 1e-5, row);
    }
    assert_eq!(get(&t, PE, "(Negative binomial)", B), 1.0);
    close(
        get(&t, FIT, "Log Likelihood", "Value"),
        -132.409110078,
        1e-8,
        "ll",
    );
    close(
        get(&t, FIT, "Deviance", "Value"),
        11.1636012453,
        1e-6,
        "deviance",
    );
}

#[test]
fn poisson_with_the_pearson_scale() {
    let t = tables_of(&format!(
        "{COUNTS}GENLIN repairs BY shop WITH temp
  /MODEL shop temp DISTRIBUTION=POISSON OFFSET=lnh
  /CRITERIA SCALE=PEARSON ANALYSISTYPE=3(LR).
"
    ));
    let phi = 6.3259974034;
    close(get(&t, PE, "(Scale)", B), phi, 1e-8, "scale");
    close(get(&t, PE, "[shop=1]", SE), 0.242883172868, 1e-6, "se");
    close(get(&t, PE, "temp", SE), 0.017460978198, 1e-6, "se");
    let title = "Tests of Model Effects";
    close(
        get(&t, title, "temp", "Type III / Likelihood Ratio Chi-Square"),
        4.73796958932,
        1e-6,
        "temp",
    );
    assert_eq!(get(&t, title, "temp", "Type III / df2"), 32.0);
}

// The two groups have cumulative odds (3/2, 9) and (1/9, 2/3).
// Centered covariance and Hessian from ordinal::clm with gradTol=1e-12.
#[test]
fn ordinal_shift_preserves_thresholds_inference_and_predictions() {
    let slope = 13.5_f64.ln() / 4.0;
    for repeated in ["", "/REPEATED SUBJECT=id COVB=MODEL"] {
        for shift in [0.0, 1e6, -1e6] {
            let mut engine = Engine::default();
            let t = run(
                &mut engine,
                &format!(
                    "DATA LIST FREE /id x y f.
BEGIN DATA.
1 -2 1 6  2 -2 2 3  3 -2 3 1
4  2 1 1  5  2 2 3  6  2 3 6
7  0 . 1
END DATA.
WEIGHT BY f.
COMPUTE x = x + ({shift}).
GENLIN y WITH x /MODEL x DISTRIBUTION=MULTINOMIAL LINK=CUMLOGIT /CRITERIA ANALYSISTYPE=ALL
 {repeated} /PRINT HISTORY SUMMARY SOLUTION COVB
 /SAVE XBPRED XBSTDERROR MEANPRED PREDVAL."
                ),
            );
            assert!(engine.warnings().is_empty(), "{:?}", engine.warnings());
            close(get(&t, PE, "x", SE), 0.25515518153991, 1e-9, "slope SE");
            close(get(&t, PE, "x", B), slope, 1e-10, "slope");
            let hist = "Iteration History";
            let keys = row_keys(find(&t, hist));
            for (j, sign) in [(1, -1.0), (2, 1.0)] {
                let name = format!("[y = {j}]");
                let row = format!("Threshold {name}");
                let cut = sign * 6_f64.ln() / 2.0;
                let raw = cut + shift * slope;
                close(get(&t, PE, &row, B) - raw, 0.0, 1e-8, &row);
                close(
                    get(&t, hist, keys.last().unwrap(), &name) - raw,
                    0.0,
                    1e-8,
                    &row,
                );
                close(
                    get(&t, "Covariances of Parameter Estimates", &row, "x"),
                    sign * 0.043402777777778 + shift * 0.065104166666667,
                    1e-8,
                    "covariance",
                );
                close(
                    get(&t, "Last Evaluation of the Hessian Matrix", &name, "x"),
                    sign * 3.6 + shift * 2.52,
                    1e-8,
                    "Hessian",
                );
                close(
                    values(&engine, &format!("XBPredicted_{j}"))[6].unwrap(),
                    cut,
                    1e-8,
                    "held out",
                );
            }
            for kind in ["I", "III"] {
                let column = format!("Type {kind} / Wald Chi-Square");
                close(
                    get(&t, "Tests of Model Effects", "x", &column),
                    slope.powi(2) / 0.065104166666667,
                    1e-8,
                    &column,
                );
            }
            close(
                values(&engine, "XBStandardError_1")[0].unwrap(),
                0.637766439808516,
                1e-8,
                "SE",
            );
            close(
                values(&engine, "CumMeanPredicted_2")[0].unwrap(),
                0.9,
                1e-10,
                "probability",
            );
            assert_eq!(values(&engine, "PredictedValue")[5], Some(3.0));
        }
    }
}

#[test]
fn ordinal_shift_checks_parameter_change_in_original_units() {
    // At the initial shares (0.35, 0.65), slope score = 13 and information
    // = 20 * 4 * 2 * 0.35 * 0.65^2. Only a translated threshold moves by over 10.
    for shift in [0, 1000000] {
        let mut engine = Engine::default();
        let t = run(
            &mut engine,
            &format!(
                "DATA LIST FREE /x y w.
BEGIN DATA.
-2 1 6  -2 2 3  -2 3 1
 2 1 1   2 2 3   2 3 6
END DATA.
COMPUTE x = x + {shift}.
GENLIN y WITH x /MODEL x SCALEWEIGHT=w DISTRIBUTION=MULTINOMIAL
 /CRITERIA SINGULAR=1E-9 METHOD=FISHER PCONVERGE=10 MAXITERATIONS=1
 /PRINT HISTORY."
            ),
        );
        let hist = "Iteration History";
        close(get(&t, hist, "1", "x"), 13.0 / 23.66, 1e-10, "Fisher step");
        // The groups are mirror images. Each contributes the same slope score.
        let odds = (2.0_f64 * 13.0 / 23.66).exp();
        let low = 7.0 * odds / (13.0 + 7.0 * odds);
        let high = 13.0 * odds / (7.0 + 13.0 * odds);
        let score = 4.0 * (6.0 * (1.0 - low) + 3.0 * (1.0 - low - high) - high);
        let gradient = "Last Evaluation of the Gradient Vector";
        close(get(&t, gradient, "x", "Gradient"), score, 1e-8, "score");
        let change = get(&t, hist, "1", "[y = 1]") - get(&t, hist, "0", "[y = 1]");
        close(
            change,
            f64::from(shift) * 13.0 / 23.66,
            1e-10,
            "threshold change",
        );
        assert_eq!(
            engine
                .warnings()
                .iter()
                .any(|w| w.contains("MAXITERATIONS")),
            shift != 0
        );
    }
}

#[test]
fn ordinal_multinomial_with_the_cumulative_logit() {
    let t = tables_of(&format!(
        "{TASTES}GENLIN taste BY recipe WITH sugar
  /MODEL recipe sugar DISTRIBUTION=MULTINOMIAL LINK=CUMLOGIT.
"
    ));
    for (row, b, se) in [
        ("Threshold [taste = 1]", 0.256019291702, 0.695998239641),
        ("Threshold [taste = 2]", 1.542832570574, 0.730984400431),
        ("Threshold [taste = 3]", 2.259749197198, 0.775353203611),
        ("[recipe=1]", 0.892150292653, 0.674678933480),
        ("[recipe=2]", -0.185342770666, 0.673254947202),
        ("sugar", 0.301377208237, 0.218343622218),
    ] {
        close(get(&t, PE, row, B), b, 1e-5, row);
        close(get(&t, PE, row, SE), se, 1e-4, row);
    }
    // the full log likelihood adds the multinomial constant of the 41 subpopulations
    close(
        get(&t, FIT, "Log Likelihood", "Value"),
        -55.6199928309,
        1e-7,
        "ll",
    );
    close(
        get(&t, FIT, "Akaike's Information Criterion (AIC)", "Value"),
        123.239985662,
        1e-7,
        "aic",
    );
    close(
        get(&t, FIT, "Bayesian Information Criterion (BIC)", "Value"),
        134.0799606,
        1e-7,
        "bic",
    );
    close(
        get(&t, FIT, "Deviance", "Value"),
        107.081102578,
        1e-6,
        "deviance",
    );
    close(
        get(&t, FIT, "Pearson Chi-Square", "Value"),
        123.546552678,
        1e-6,
        "pearson",
    );
    assert_eq!(get(&t, FIT, "Deviance", "df"), 117.0);
    close(
        get(&t, "Omnibus Test", "", "Likelihood Ratio Chi-Square"),
        4.23641743803,
        1e-6,
        "omnibus",
    );
    close(
        get(
            &t,
            "Tests of Model Effects",
            "recipe",
            "Type III / Wald Chi-Square",
        ),
        2.81381098334,
        1e-4,
        "recipe",
    );
    close(
        get(
            &t,
            "Tests of Model Effects",
            "sugar",
            "Type III / Wald Chi-Square",
        ),
        1.90519656374,
        1e-4,
        "sugar",
    );
    // the kernel leaves the constant out
    let k = tables_of(&format!(
        "{TASTES}GENLIN taste BY recipe WITH sugar
  /MODEL recipe sugar DISTRIBUTION=MULTINOMIAL /CRITERIA LIKELIHOOD=KERNEL /PRINT FIT.
"
    ));
    close(
        get(&k, FIT, "Log Likelihood", "Value"),
        -57.6994343726,
        1e-7,
        "kernel",
    );
}

#[test]
fn ordinal_saved_cumulative_probabilities_and_predicted_category() {
    let mut engine = Engine::default();
    run(
        &mut engine,
        &format!(
            "{TASTES}GENLIN taste BY recipe WITH sugar
  /MODEL recipe sugar DISTRIBUTION=MULTINOMIAL /PRINT NONE
  /SAVE MEANPRED(cum:2) XBPRED PREDVAL.
"
        ),
    );
    // case 1: recipe 1, sugar 1.7
    let eta: f64 = 0.892150292653 + 0.301377208237 * 1.7;
    let gamma1 = 1.0 / (1.0 + (-(0.256019291702 - eta)).exp());
    close(
        values(&engine, "cum_1")[0].unwrap(),
        gamma1,
        1e-5,
        "cumulative 1",
    );
    assert!(
        engine.dataset().unwrap().variable("cum_3").is_err(),
        "only two asked for"
    );
    close(
        values(&engine, "XBPredicted_3")[0].unwrap(),
        2.259749197198 - eta,
        1e-5,
        "xb 3",
    );
    let predicted = values(&engine, "PredictedValue");
    assert!(
        predicted
            .iter()
            .all(|p| matches!(p, Some(v) if (1.0..=4.0).contains(v)))
    );
}

#[test]
fn a_frequency_weight_of_two_is_the_case_twice() {
    let weighted = tables_of(&format!(
        "{COUNTS}COMPUTE w = 1 + (shop = 2).
WEIGHT BY w.
GENLIN repairs BY shop WITH temp /MODEL shop temp DISTRIBUTION=POISSON OFFSET=lnh.
"
    ));
    // the same records with every shop 2 record written twice
    let body = COUNTS
        .split("BEGIN DATA.\n")
        .nth(1)
        .unwrap()
        .split("END DATA.")
        .next()
        .unwrap();
    let words: Vec<&str> = body.split_whitespace().collect();
    let mut doubled = String::new();
    for record in words.chunks(5) {
        let times = if record[1] == "2" { 2 } else { 1 };
        for _ in 0..times {
            doubled.push_str(&record.join(" "));
            doubled.push('\n');
        }
    }
    let doubled = tables_of(&format!(
        "DATA LIST FREE /repairs shop (F1) zone (A5) hours temp.
BEGIN DATA.
{doubled}END DATA.
COMPUTE lnh = LN(hours).
GENLIN repairs BY shop WITH temp /MODEL shop temp DISTRIBUTION=POISSON OFFSET=lnh.
"
    ));
    assert_eq!(
        get(&weighted, "Case Processing Summary", "Included", "N"),
        48.0
    );
    for row in ["(Intercept)", "[shop=2]", "temp"] {
        close(
            get(&weighted, PE, row, B),
            get(&doubled, PE, row, B),
            1e-9,
            row,
        );
        close(
            get(&weighted, PE, row, SE),
            get(&doubled, PE, row, SE),
            1e-9,
            row,
        );
    }
    for row in [
        "Deviance",
        "Log Likelihood",
        "Bayesian Information Criterion (BIC)",
    ] {
        close(
            get(&weighted, FIT, row, "Value"),
            get(&doubled, FIT, row, "Value"),
            1e-9,
            row,
        );
    }
}

#[test]
fn errors_for_combinations_the_manual_does_not_allow() {
    assert!(
        run_error(&format!(
            "{COUNTS}GENLIN repairs /MODEL DISTRIBUTION=POISSON LINK=LOGIT.\n"
        ))
        .contains("LINK=LOGIT cannot be used with DISTRIBUTION=POISSON")
    );
    assert!(
        run_error(&format!(
            "{COUNTS}GENLIN repairs /MODEL DISTRIBUTION=POISSON /CRITERIA SCALE=MLE.\n"
        ))
        .contains("SCALE=MLE")
    );
    assert!(
        run_error(&format!(
            "{SEEDS}GENLIN moist /MODEL DISTRIBUTION=BINOMIAL.\n"
        ))
        .contains("exactly two values")
    );
    assert!(
        run_error(&format!("{COUNTS}GENLIN repairs BY shop WITH shop.\n"))
            .contains("more than one role")
    );
}

#[test]
fn robust_covariance_is_the_sandwich() {
    let t = tables_of(&format!(
        "{COUNTS}GENLIN repairs BY shop WITH temp
  /MODEL shop temp DISTRIBUTION=POISSON OFFSET=lnh /CRITERIA COVB=ROBUST.
"
    ));
    for (row, se) in [
        ("(Intercept)", 0.339572601801),
        ("[shop=1]", 0.282597734857),
        ("[shop=2]", 0.217589410915),
        ("temp", 0.018126695671),
    ] {
        close(get(&t, PE, row, SE), se, 1e-6, row);
    }
    close(
        get(
            &t,
            "Tests of Model Effects",
            "shop",
            "Type III / Wald Chi-Square",
        ),
        11.2690683856,
        1e-6,
        "robust wald",
    );
}

#[test]
fn simple_contrast_of_linear_predictor_means_with_sequential_bonferroni() {
    let t = tables_of(&format!(
        "{COUNTS}GENLIN repairs BY shop WITH temp
  /MODEL shop temp DISTRIBUTION=POISSON OFFSET=lnh /PRINT NONE
  /EMMEANS TABLES=shop CONTROL=temp(14) SCALE=TRANSFORMED COMPARE=shop CONTRAST=SIMPLE(1)
    PADJUST=SEQBONFERRONI.
"
    ));
    let title = "Individual Test Results: shop";
    close(
        get(&t, title, "2 vs. 1", "Contrast Estimate"),
        -0.940604419225,
        1e-7,
        "2 vs 1",
    );
    close(get(&t, title, "2 vs. 1", SE), 0.106634298216, 1e-6, "se");
    close(
        get(&t, title, "3 vs. 1", "Contrast Estimate"),
        -0.485319003035,
        1e-7,
        "3 vs 1",
    );
    // the smaller p is doubled, the larger kept
    close(
        get(&t, title, "2 vs. 1", "Sig."),
        2.27202098934e-18,
        1e-4,
        "adjusted",
    );
    close(
        get(&t, title, "3 vs. 1", "Sig."),
        5.01665653789e-07,
        1e-4,
        "adjusted",
    );
    close(
        get(&t, "Overall Test Results: shop", "", "Wald Chi-Square"),
        82.8810877371,
        1e-6,
        "overall",
    );
}

#[test]
fn a_scale_weight_divides_the_variance() {
    let t = tables_of(&format!(
        "{COSTS}COMPUTE w = size / 4.9166666666666667.
GENLIN cost BY crew WITH size /MODEL crew size SCALEWEIGHT=w.
"
    ));
    for (row, b, se) in [
        ("(Intercept)", -4.13037335591, 11.8945663948),
        ("[crew=1]", 22.0055337334, 7.26548626547),
        ("size", 7.59743855706, 1.91716506134),
    ] {
        close(get(&t, PE, row, B), b, 1e-6, row);
        close(get(&t, PE, row, SE), se, 1e-6, row);
    }
    close(get(&t, PE, "(Scale)", B), 394.499710599, 1e-6, "scale");
    close(
        get(&t, FIT, "Log Likelihood", "Value"),
        -133.691752816,
        1e-7,
        "ll",
    );
}

#[test]
fn binary_predicted_category_and_mean_intervals() {
    let mut engine = Engine::default();
    run(
        &mut engine,
        &format!(
            "{SEEDS}GENLIN sprout (REFERENCE=FIRST) BY soil WITH moist
  /MODEL soil moist DISTRIBUTION=BINOMIAL /PRINT NONE
  /SAVE MEANPRED CIMEANPREDL CIMEANPREDU PREDVAL.
"
        ),
    );
    let mean = values(&engine, "MeanPredicted");
    let low = values(&engine, "CIMeanPredictedLower");
    let high = values(&engine, "CIMeanPredictedUpper");
    let predicted = values(&engine, "PredictedValue");
    // case 1: clay at moisture 2
    let eta: f64 = -2.519208059186 + 2.065757097307 + 0.441720689869 * 2.0;
    close(mean[0].unwrap(), 1.0 / (1.0 + (-eta).exp()), 1e-6, "mean");
    for i in 0..mean.len() {
        let (m, l, h) = (mean[i].unwrap(), low[i].unwrap(), high[i].unwrap());
        assert!(l < m && m < h && l > 0.0 && h < 1.0);
        assert_eq!(predicted[i].unwrap(), if m >= 0.5 { 1.0 } else { 0.0 });
    }
}

#[test]
fn factor_order_class_missing_and_excluded_cases() {
    // descending order makes the lowest shop the redundant one
    let t = tables_of(&format!(
        "{COUNTS}GENLIN repairs BY shop (ORDER=DESCENDING) WITH temp
  /MODEL shop temp DISTRIBUTION=POISSON OFFSET=lnh /PRINT SOLUTION.
"
    ));
    assert_eq!(get(&t, PE, "[shop=1]", B), 0.0);
    let ascending = tables_of(&format!(
        "{COUNTS}GENLIN repairs BY shop WITH temp
  /MODEL shop temp DISTRIBUTION=POISSON OFFSET=lnh /PRINT SOLUTION.
"
    ));
    close(
        get(&t, PE, "[shop=3]", B),
        -get(&ascending, PE, "[shop=1]", B),
        1e-9,
        "turned",
    );
    // shop 3 user-missing: left out unless CLASSMISSING=INCLUDE; a negative count is left out
    let source = |missing: &str| {
        format!(
            "{COUNTS}MISSING VALUES shop (3).
IF ($CASENUM = 2) repairs = -1.
GENLIN repairs BY shop WITH temp /MODEL shop temp DISTRIBUTION=POISSON OFFSET=lnh {missing}.
"
        )
    };
    let t = tables_of(&source(""));
    assert_eq!(get(&t, "Case Processing Summary", "Included", "N"), 23.0);
    assert_eq!(get(&t, "Case Processing Summary", "Excluded", "N"), 13.0);
    let t = tables_of(&source("/MISSING CLASSMISSING=INCLUDE"));
    assert_eq!(get(&t, "Case Processing Summary", "Included", "N"), 35.0);
}

#[test]
fn complete_separation_gives_a_warning() {
    let mut engine = Engine::default();
    run(
        &mut engine,
        "DATA LIST FREE /ok dose.
BEGIN DATA.
0 1 0 2 0 3 1 4 1 5 1 6
END DATA.
GENLIN ok WITH dose /MODEL dose DISTRIBUTION=BINOMIAL /PRINT NONE.
",
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("complete separation")),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn intercept_only_normal_model_without_model_subcommand() {
    let t = tables_of(&format!("{COSTS}GENLIN cost.\n"));
    let mean = 1353.95 / 30.0;
    close(get(&t, PE, "(Intercept)", B), mean, 1e-9, "mean");
    assert_eq!(get(&t, "Omnibus Test", "", "df"), 0.0);
}

#[test]
fn a_short_polynomial_metric_leaves_out_the_comparisons_only() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{COUNTS}GENLIN repairs BY shop WITH temp /MODEL shop temp DISTRIBUTION=POISSON OFFSET=lnh
  /EMMEANS TABLES=shop COMPARE=shop CONTRAST=POLYNOMIAL(1 2).
"
        ),
    );
    assert!(t.iter().any(|t| t.title == PE));
    assert!(
        t.iter()
            .any(|t| t.title == "Estimated Marginal Means: shop")
    );
    assert!(
        t.iter()
            .all(|t| !t.title.starts_with("Individual Test Results"))
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("POLYNOMIAL metric"))
    );
}

#[test]
fn events_predictions_reach_cases_outside_the_fit_and_impossible_values_are_missing() {
    let mut engine = Engine::default();
    run(
        &mut engine,
        &format!(
            "{TRAYS}IF ($CASENUM = 1) ok = $SYSMIS.
GENLIN ok OF planted BY soil WITH moist /MODEL soil moist /PRINT NONE
  /SAVE MEANPRED RESID.
GENLIN ok OF planted /MODEL INTERCEPT=NO OFFSET=0 /PRINT NONE /SAVE COOK.
"
        ),
    );
    // the first tray has no count of sprouted seeds: a predicted number, no residual
    let mean = values(&engine, "MeanPredicted");
    assert!(mean[0].is_some_and(|m| m > 0.0 && m < 4.0));
    assert!(values(&engine, "Residual")[0].is_none());
    // a model with no parameters has no Cook's distance
    assert!(values(&engine, "CooksDistance").iter().all(Option::is_none));
}

#[test]
fn type_one_wald_tests_weigh_events_by_their_trials() {
    let binary = tables_of(&format!(
        "{SEEDS}GENLIN sprout (REFERENCE=FIRST) BY soil WITH moist
  /MODEL soil moist DISTRIBUTION=BINOMIAL /CRITERIA ANALYSISTYPE=1 /PRINT SUMMARY.
"
    ));
    let events = tables_of(&format!(
        "{TRAYS}GENLIN ok OF planted BY soil WITH moist /MODEL soil moist
  /CRITERIA ANALYSISTYPE=1 /PRINT SUMMARY.
"
    ));
    for row in ["(Intercept)", "soil", "moist"] {
        let column = "Type I / Wald Chi-Square";
        let title = "Tests of Model Effects";
        close(
            get(&binary, title, row, column),
            get(&events, title, row, column),
            1e-7,
            row,
        );
    }
}

#[test]
fn the_weight_variable_cannot_have_a_role_in_the_model() {
    let error = run_error(&format!(
        "{COUNTS}WEIGHT BY temp.\nGENLIN repairs WITH temp /MODEL temp DISTRIBUTION=POISSON.\n"
    ));
    assert!(error.contains("WEIGHT variable"), "{error}");
}

#[test]
fn a_nearly_exact_normal_fit_gives_no_hessian_warning() {
    let mut engine = Engine::default();
    run(
        &mut engine,
        "DATA LIST FREE /y x.
BEGIN DATA.
0.4 1 0.5 2 0.60000001 3 0.7 4 0.8 5 0.9 6
END DATA.
GENLIN y WITH x /MODEL x /PRINT NONE.
",
    );
    assert!(engine.warnings().is_empty(), "{:?}", engine.warnings());
}

#[test]
fn an_exact_fit_with_an_estimated_scale_is_an_error() {
    let error = run_error(
        "DATA LIST FREE /y x.
BEGIN DATA.
1 1 2 2 3 3 4 4 5 5 6 6
END DATA.
GENLIN y WITH x /MODEL x.
",
    );
    assert!(error.contains("fits every case exactly"), "{error}");
    let t = tables_of(
        "DATA LIST FREE /y x.
BEGIN DATA.
1 1 2 2 3 3 4 4 5 5 6 6
END DATA.
GENLIN y WITH x /MODEL x /CRITERIA SCALE=1 /PRINT SOLUTION.
",
    );
    close(get(&t, PE, "x", B), 1.0, 1e-9, "slope");
}

#[test]
fn negative_binomial_terms_agree_on_both_sides_of_the_large_k_switch() {
    // the series form for small k (large 1/k) must join the direct form smoothly
    let t = |k: f64| {
        tables_of(&format!(
            "{COUNTS}GENLIN repairs BY shop WITH temp /MODEL shop temp DISTRIBUTION=NEGBIN({k}) OFFSET=lnh /PRINT FIT.
"
        ))
    };
    let below = get(&t(1.0001e-4), FIT, "Log Likelihood", "Value");
    let above = get(&t(0.9999e-4), FIT, "Log Likelihood", "Value");
    close(below, above, 1e-6, "log likelihood across the switch");
}

// ---------------------------------------------------------------------------------------------
// REPEATED: generalized estimating equations. The expected numbers come from our own matrix
// implementation of the estimating equations, the working correlation estimators and QIC in a
// general statistics package, run to a change below 1E-13. With the working correlation fixed at
// its final value, that implementation agrees with the package's own estimating equations
// routine to 1E-13 in the estimates and robust standard errors.

/// Persons in two programs (arm) seen at up to four waves: a stress rating, a wellbeing score,
/// the number of clinic visits and whether the person was active. Some waves are missing and
/// the waves of some persons are entered out of order.
const PANEL: &str = "DATA LIST FREE /id wave arm stress score visits active.
BEGIN DATA.
1 1 1 5.0 42.8 2 1  1 2 1 4.8 44.4 6 0  1 3 1 3.0 46.0 6 0  1 4 1 3.3 49.9 8 0  2 1 2 3.1 47.8 4 1  2 2 2 8.1 43.5 6 0
2 4 2 9.4 43.7 7 1  3 2 1 2.0 40.6 0 0  3 3 1 9.5 38.2 1 0  3 1 1 4.0 35.9 4 0  3 4 1 8.4 40.6 6 1  4 1 2 3.6 43.9 4 1
4 2 2 4.2 45.6 5 1  4 3 2 5.1 43.9 3 0  4 4 2 2.6 46.2 4 1  5 1 1 9.9 39.9 3 0  5 2 1 5.2 42.2 1 0  5 3 1 1.6 47.7 2 1
5 4 1 0.8 49.8 8 1  6 1 2 6.6 42.0 1 0  6 3 2 8.2 43.7 2 0  6 4 2 9.4 43.3 4 0  7 1 1 5.0 41.9 1 1  7 2 1 6.6 42.8 3 1
7 3 1 3.0 48.4 1 0  7 4 1 5.0 47.1 7 1  8 3 2 0.8 49.5 3 0  8 1 2 1.4 47.7 2 1  8 4 2 9.0 51.1 6 0  8 2 2 8.6 41.4 3 1
9 1 1 0.5 43.5 0 1  9 2 1 3.9 47.0 2 0  9 3 1 4.5 40.0 1 1  9 4 1 3.1 44.4 3 0  10 1 2 7.3 39.4 2 0  10 3 2 2.0 53.4 7 0
10 4 2 3.2 55.8 7 1  11 1 1 6.9 38.3 2 0  11 2 1 2.4 39.8 1 0  11 3 1 5.3 36.1 3 0  11 4 1 5.9 43.1 3 1  12 1 2 0.8 42.8 0 0
12 2 2 5.9 41.3 3 0  12 3 2 7.3 50.5 5 1  12 4 2 0.4 57.6 4 1  13 1 1 8.4 36.1 3 0  13 2 1 0.7 45.7 4 1  13 4 1 1.9 49.5 1 0
14 1 2 2.7 43.1 5 1  14 2 2 1.1 48.1 9 1  14 3 2 9.3 42.2 13 1  14 4 2 5.6 46.0 8 1  15 2 1 5.3 42.5 1 1  15 3 1 3.0 48.4 2 1
15 1 1 5.6 38.1 1 0  15 4 1 1.9 50.9 3 1  16 1 2 1.8 43.7 2 0  16 2 2 9.2 42.0 4 0  16 3 2 1.5 50.1 2 1  16 4 2 5.0 43.2 3 1
17 1 1 2.2 39.8 3 0  17 3 1 6.8 42.0 3 1  17 4 1 1.8 48.0 5 0  18 1 2 7.9 42.7 6 1  18 2 2 9.4 46.3 10 1  18 3 2 1.7 48.9 6 1
18 4 2 4.0 49.3 9 1  19 1 1 5.3 42.0 0 1  19 2 1 10.0 41.9 5 1  19 3 1 8.1 44.6 4 1  19 4 1 0.9 49.8 4 1  20 3 2 3.7 43.9 1 0
20 2 2 7.1 38.7 1 0  20 4 2 5.9 43.2 2 0  20 1 2 1.7 41.3 1 0  21 1 1 5.6 38.9 3 0  21 2 1 4.2 41.6 1 0  21 4 1 0.9 42.3 0 0
22 1 2 8.8 41.2 1 0  22 2 2 4.9 40.4 5 1  22 3 2 8.9 45.7 8 1  22 4 2 0.8 51.4 6 1  23 1 1 1.4 41.2 1 1  23 3 1 1.5 43.7 0 0
23 4 1 7.1 48.0 2 0  24 1 2 1.7 43.0 1 0  24 2 2 8.7 41.2 3 0  24 3 2 2.6 46.8 2 1  24 4 2 7.1 49.4 4 1  25 1 1 5.8 36.4 5 0
25 2 1 8.3 35.8 3 0  25 3 1 5.7 41.7 4 0  25 4 1 0.7 44.1 2 0  26 2 2 4.4 45.0 2 0  26 3 2 1.5 51.2 5 0  26 4 2 3.6 53.3 4 1
27 1 1 2.7 40.9 0 0  27 2 1 2.3 47.2 2 1  27 3 1 8.4 47.7 1 1  27 4 1 9.2 44.3 1 0  28 1 2 4.4 42.0 2 0  28 2 2 3.1 45.8 3 0
28 3 2 4.9 45.9 4 1  28 4 2 8.3 44.2 6 1  29 1 1 9.7 34.8 1 0  29 2 1 1.9 41.1 2 1  29 3 1 0.9 44.3 1 0  29 4 1 1.9 46.3 1 0
30 1 2 8.8 41.9 4 0  30 3 2 4.1 45.2 3 1  30 4 2 7.7 46.6 7 0  31 1 1 4.0 41.7 0 0  31 2 1 5.5 46.6 6 0  31 3 1 8.4 46.4 5 1
31 4 1 5.9 43.7 3 1  32 1 2 1.7 44.2 0 1  32 2 2 6.5 45.2 1 1  32 4 2 3.2 45.5 3 0  33 1 1 9.8 30.6 0 0  33 2 1 0.9 42.7 3 1
33 3 1 9.6 40.5 3 0  33 4 1 3.2 47.1 4 0  34 1 2 8.9 37.2 2 1  34 2 2 6.9 44.5 3 0  34 3 2 9.2 45.4 4 1  34 4 2 5.0 43.4 6 0
35 1 1 2.8 41.6 0 0  35 2 1 8.8 38.6 2 0  35 3 1 2.6 46.9 4 1  35 4 1 6.5 49.5 3 1  36 1 2 2.3 48.0 0 0  36 3 2 0.4 46.3 3 1
36 4 2 7.8 46.3 5 1  37 1 1 9.4 36.7 3 0  37 2 1 7.0 37.6 1 0  37 3 1 1.8 37.5 3 0  37 4 1 6.7 37.8 1 0  38 1 2 5.8 35.0 0 0
38 2 2 6.5 38.6 0 0  38 3 2 5.5 36.5 3 0  38 4 2 7.2 41.8 4 0  39 1 1 0.3 40.2 4 1  39 2 1 1.9 42.7 0 1  39 4 1 0.7 45.2 1 0
40 1 2 9.3 31.8 0 0  40 2 2 9.8 35.7 2 0  40 3 2 6.4 38.6 1 0  40 4 2 9.2 40.4 2 0
END DATA.
COMPUTE time = wave - 1.
";

const GEE_ROWS: [&str; 4] = ["(Intercept)", "[arm=1]", "time", "stress"];

/// Checks the estimates and standard errors of the four parameters.
fn check_estimates(t: &[Table], b: [f64; 4], se: [f64; 4], what: &str) {
    for (i, row) in GEE_ROWS.iter().enumerate() {
        close(get(t, PE, row, B), b[i], 1e-8, &format!("{what} {row}"));
        close(
            get(t, PE, row, SE),
            se[i],
            1e-7,
            &format!("{what} {row} se"),
        );
    }
}

fn panel(model: &str) -> Vec<Table> {
    tables_of(&format!("{PANEL}{model}"))
}

#[test]
fn poisson_exchangeable_estimating_equations() {
    let t = panel(
        "GENLIN visits BY arm WITH time stress
  /MODEL arm time stress DISTRIBUTION=POISSON LINK=LOG
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=EXCHANGEABLE PCONVERGE=1E-12
  /PRINT CPS MODELINFO FIT SUMMARY SOLUTION WORKINGCORR.
",
    );
    let b = [
        0.704511862636629,
        -0.378225864755569,
        0.243218205797944,
        0.0384294258373128,
    ];
    let se = [
        0.168046616849281,
        0.157465272644031,
        0.0386400987614665,
        0.013189315900894,
    ];
    check_estimates(&t, b, se, "exchangeable");
    // Wald tests of one degree of freedom with the robust covariance
    let tests = "Tests of Model Effects";
    for (row, at) in [("arm", 1), ("time", 2), ("stress", 3)] {
        close(
            get(&t, tests, row, "Type III / Wald Chi-Square"),
            (b[at] / se[at]).powi(2),
            1e-7,
            row,
        );
    }
    assert!(t.iter().all(|t| t.title != "Omnibus Test"));
    close(
        get(
            &t,
            FIT,
            "Quasi-likelihood under Independence Model Criterion (QIC)",
            "Value",
        ),
        241.294648218194,
        1e-8,
        "QIC",
    );
    close(
        get(
            &t,
            FIT,
            "Corrected Quasi-likelihood under Independence Model Criterion (QICC)",
            "Value",
        ),
        234.452210338636,
        1e-8,
        "QICC",
    );
    let wc = "Working Correlation Matrix";
    close(
        get(&t, wc, "[wave=1]", "[wave=2]"),
        0.400334333253509,
        1e-7,
        "alpha",
    );
    close(
        get(&t, wc, "[wave=4]", "[wave=1]"),
        0.400334333253509,
        1e-7,
        "alpha",
    );
    assert_eq!(get(&t, wc, "[wave=3]", "[wave=3]"), 1.0);
    let cds = "Correlated Data Summary";
    assert_eq!(get(&t, cds, "Levels of the Subject Effect / id", "N"), 40.0);
    assert_eq!(
        get(&t, cds, "Levels of the Within-Subject Effect / wave", "N"),
        4.0
    );
    assert_eq!(get(&t, cds, "Number of Subjects", "N"), 40.0);
    assert_eq!(get(&t, cds, "Measurements per Subject / Minimum", "N"), 3.0);
    assert_eq!(get(&t, cds, "Measurements per Subject / Maximum", "N"), 4.0);
    assert_eq!(
        get(&t, cds, "Working Correlation Matrix Dimension", "N"),
        4.0
    );
    let info = find(&t, "Model Information");
    let texts: Vec<String> = info.rows.iter().map(|r| format!("{:?}", r)).collect();
    assert!(
        texts
            .iter()
            .any(|r| r.contains("Subject Effect") && r.contains("id"))
    );
    assert!(texts.iter().any(|r| r.contains("Exchangeable")));
}

#[test]
fn poisson_time_structures_and_model_based_errors() {
    for (corr, extra, b, se, qic) in [
        (
            "AR(1)",
            "",
            [
                0.654563230095701,
                -0.349553497089478,
                0.251614356479344,
                0.0384709587651064,
            ],
            [
                0.172359136662159,
                0.158930169318541,
                0.0402412634859607,
                0.0135220329604915,
            ],
            241.696989199688,
        ),
        (
            "AR(1)",
            "COVB=MODEL",
            [
                0.654563230095701,
                -0.349553497089478,
                0.251614356479344,
                0.0384709587651064,
            ],
            [
                0.144150079777374,
                0.130583325181978,
                0.0417545256693158,
                0.0131439224854754,
            ],
            241.696989199688,
        ),
        (
            "MDEPENDENT(2)",
            "",
            [
                0.618494415732957,
                -0.306601535076875,
                0.232282924970726,
                0.0458597352122075,
            ],
            [
                0.180233250477956,
                0.166793211319502,
                0.0395264607146703,
                0.015268825725667,
            ],
            243.806792302822,
        ),
        (
            "UNSTRUCTURED",
            "",
            [
                0.795910770335938,
                -0.44453150698138,
                0.194134421708201,
                0.0369036337113296,
            ],
            [
                0.172295609183761,
                0.174698839000002,
                0.047777904017582,
                0.0173725220930604,
            ],
            246.701916972777,
        ),
        (
            "UNSTRUCTURED",
            "ADJUSTCORR=NO",
            [
                0.745135195768292,
                -0.384416976157917,
                0.211461515331614,
                0.0367187285541319,
            ],
            [
                0.166347901182589,
                0.160623958554953,
                0.0407979702791597,
                0.0155889035347207,
            ],
            242.814937248915,
        ),
    ] {
        let t = panel(&format!(
            "GENLIN visits BY arm WITH time stress
  /MODEL arm time stress DISTRIBUTION=POISSON
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE={corr} {extra} PCONVERGE=1E-12
  /PRINT FIT SOLUTION WORKINGCORR.
"
        ));
        let what = format!("{corr} {extra}");
        check_estimates(&t, b, se, &what);
        close(
            get(
                &t,
                FIT,
                "Quasi-likelihood under Independence Model Criterion (QIC)",
                "Value",
            ),
            qic,
            1e-8,
            &what,
        );
    }
    // the matrices themselves
    let t = panel(
        "GENLIN visits BY arm WITH time stress /MODEL arm time stress DISTRIBUTION=POISSON
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=MDEPENDENT(2) PCONVERGE=1E-12
  /PRINT WORKINGCORR.
",
    );
    let wc = "Working Correlation Matrix";
    close(
        get(&t, wc, "[wave=1]", "[wave=2]"),
        0.512854598618658,
        1e-7,
        "lag 1",
    );
    close(
        get(&t, wc, "[wave=1]", "[wave=3]"),
        0.413566067887356,
        1e-7,
        "lag 2",
    );
    assert_eq!(get(&t, wc, "[wave=1]", "[wave=4]"), 0.0);
    let t = panel(
        "GENLIN visits BY arm WITH time stress /MODEL arm time stress DISTRIBUTION=POISSON
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=UNSTRUCTURED PCONVERGE=1E-12
  /PRINT WORKINGCORR.
",
    );
    close(
        get(&t, wc, "[wave=2]", "[wave=3]"),
        0.916240131214379,
        1e-7,
        "2-3",
    );
    close(
        get(&t, wc, "[wave=3]", "[wave=4]"),
        0.494422935226873,
        1e-7,
        "3-4",
    );
}

#[test]
fn binary_exchangeable_with_saved_values() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{PANEL}GENLIN active (REFERENCE=FIRST) BY arm WITH time stress
  /MODEL arm time stress DISTRIBUTION=BINOMIAL LINK=LOGIT
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=EXCHANGEABLE PCONVERGE=1E-12
  /PRINT FIT SOLUTION WORKINGCORR
  /SAVE MEANPRED XBSTDERROR PEARSONRESID LEVERAGE.
"
        ),
    );
    check_estimates(
        &t,
        [
            -0.0238444484616804,
            -0.385534796903718,
            0.242041179588297,
            -0.0818823668277366,
        ],
        [
            0.455486054790276,
            0.376865346643433,
            0.166750114636787,
            0.0499911301579503,
        ],
        "binary",
    );
    close(
        get(
            &t,
            FIT,
            "Quasi-likelihood under Independence Model Criterion (QIC)",
            "Value",
        ),
        205.772203918029,
        1e-8,
        "QIC",
    );
    close(
        get(&t, "Working Correlation Matrix", "[wave=2]", "[wave=3]"),
        0.0962292470952251,
        1e-7,
        "alpha",
    );
    for (name, expected) in [
        (
            "MeanPredicted",
            [0.306020340400179, 0.363461060423734, 0.457367768848711],
        ),
        (
            "XBStandardError",
            [0.356404770561658, 0.268470244094594, 0.26351106354666],
        ),
        (
            "PearsonResidual",
            [1.50590724888004, -0.755642639771266, -0.918078855020115],
        ),
    ] {
        let v = values(&engine, name);
        for (i, e) in expected.iter().enumerate() {
            close(v[i].unwrap(), *e, 1e-7, name);
        }
    }
    assert!(engine.dataset().unwrap().variable("Leverage").is_err());
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w
                .contains("SAVE LEVERAGE is not available for generalized estimating equations")),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn binary_ar1_with_the_kernel_quasi_likelihood() {
    let t = panel(
        "GENLIN active (REFERENCE=FIRST) BY arm WITH time stress
  /MODEL arm time stress DISTRIBUTION=BINOMIAL
  /CRITERIA LIKELIHOOD=KERNEL
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=AR(1) PCONVERGE=1E-12
  /PRINT FIT SOLUTION.
",
    );
    check_estimates(
        &t,
        [
            0.0144043066258222,
            -0.407737494848398,
            0.235526373395587,
            -0.0905707495312397,
        ],
        [
            0.432849303204828,
            0.372600570831996,
            0.162596819441313,
            0.0488797892788535,
        ],
        "binary ar1",
    );
    close(
        get(
            &t,
            FIT,
            "Quasi-likelihood under Independence Model Criterion (QIC)",
            "Value",
        ),
        205.456899668638,
        1e-8,
        "QIC",
    );
}

#[test]
fn normal_ar1_updates_the_scale_and_gives_marginal_means() {
    let source = "GENLIN score BY arm WITH time stress
  /MODEL arm time stress
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=AR(1) PCONVERGE=1E-12 COVB
  /PRINT FIT SOLUTION
  /EMMEANS TABLES=arm.
";
    let b = [
        44.5786568012956,
        -2.33750134674831,
        1.96573243476415,
        -0.56388942875969,
    ];
    let t = panel(&source.replace("COVB", "COVB=ROBUST"));
    check_estimates(
        &t,
        b,
        [
            0.630448160242324,
            0.775652269337606,
            0.196496385472131,
            0.0594705243621189,
        ],
        "robust",
    );
    close(get(&t, PE, "(Scale)", B), 10.8515095331394, 1e-8, "scale");
    close(
        get(
            &t,
            FIT,
            "Quasi-likelihood under Independence Model Criterion (QIC)",
            "Value",
        ),
        1676.0043939734,
        1e-8,
        "QIC",
    );
    close(
        get(
            &t,
            FIT,
            "Corrected Quasi-likelihood under Independence Model Criterion (QICC)",
            "Value",
        ),
        1570.61737277208,
        1e-8,
        "QICC",
    );
    let emm = "Estimated Marginal Means: arm";
    close(get(&t, emm, "1", "Mean"), 42.4121111695476, 1e-8, "mean 1");
    close(get(&t, emm, "2", "Mean"), 44.7496125162959, 1e-8, "mean 2");
    close(get(&t, emm, "1", SE), 0.500265641205375, 1e-7, "se 1");
    close(get(&t, emm, "2", SE), 0.594008253337632, 1e-7, "se 2");
    let t = panel(&source.replace("COVB", "COVB=MODEL"));
    check_estimates(
        &t,
        b,
        [
            0.743705399898288,
            0.827051847551395,
            0.20707540323616,
            0.06210741914508,
        ],
        "model",
    );
}

#[test]
fn normal_exchangeable_and_fixed_structures() {
    let t = panel(
        "GENLIN score BY arm WITH time stress /MODEL arm time stress
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=EXCHANGEABLE PCONVERGE=1E-12
  /PRINT FIT SOLUTION WORKINGCORR.
",
    );
    check_estimates(
        &t,
        [
            44.8201280757571,
            -2.30575465721225,
            1.92859195401153,
            -0.587716702346627,
        ],
        [
            0.644336422574544,
            0.782836374283529,
            0.204333927795719,
            0.0658805100383203,
        ],
        "exchangeable",
    );
    close(get(&t, PE, "(Scale)", B), 10.8067737935674, 1e-8, "scale");
    close(
        get(&t, "Working Correlation Matrix", "[wave=1]", "[wave=2]"),
        0.470636527984629,
        1e-7,
        "alpha",
    );
    let t = panel(
        "GENLIN score BY arm WITH time stress /MODEL arm time stress
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=FIXED(0.6 0.4 0.6 0.3 0.4 0.6)
    PCONVERGE=1E-12
  /PRINT FIT SOLUTION WORKINGCORR.
",
    );
    check_estimates(
        &t,
        [
            44.6531754583505,
            -2.32752003671959,
            1.9583454839578,
            -0.573502339351372,
        ],
        [
            0.620948997095577,
            0.771191654699056,
            0.197516224261084,
            0.0600159007024564,
        ],
        "fixed",
    );
    close(
        get(
            &t,
            FIT,
            "Quasi-likelihood under Independence Model Criterion (QIC)",
            "Value",
        ),
        1672.38668550047,
        1e-8,
        "QIC",
    );
    assert_eq!(
        get(&t, "Working Correlation Matrix", "[wave=4]", "[wave=1]"),
        0.3
    );
}

const GEE_BALANCED: &str = "DATA LIST FREE /id x y.
BEGIN DATA.
1 -2 4  1 2 12
2 -2 2  2 2 10
3 -2 3  3 2 11
END DATA.";

#[test]
fn gee_shift_preserves_model_inference() {
    for shift in [0.0, 1e6] {
        let t = tables_of(&format!(
            "{GEE_BALANCED}
COMPUTE x = x + {shift}.
GENLIN y WITH x /MODEL x /CRITERIA SCALE=1 ANALYSISTYPE=ALL
 /REPEATED SUBJECT=id CORRTYPE=INDEPENDENT COVB=MODEL
 /PRINT SOLUTION SUMMARY LMATRIX COVB."
        ));
        let se = get(&t, PE, "x", SE);
        let wald = get(&t, PE, "x", "Hypothesis Test / Wald Chi-Square");
        // The two fitted means are 3 and 11. The centered sum of squares is 6 * 4.
        close(se, (1.0_f64 / 24.0).sqrt(), 1e-11, "slope SE");
        close(wald, 96.0, 1e-10, "Wald");
        let cov = "Covariances of Parameter Estimates";
        close(
            get(&t, cov, "(Intercept)", "x"),
            -shift / 24.0,
            1e-11,
            "covariance",
        );
        close(
            get(&t, PE, "(Intercept)", B),
            7.0 - 2.0 * shift,
            1e-11,
            "intercept",
        );
        let tests = "Tests of Model Effects";
        close(
            get(&t, tests, "x", "Type III / Wald Chi-Square"),
            96.0,
            1e-10,
            "slope",
        );
        close(
            get(&t, tests, "(Intercept)", "Type I / Wald Chi-Square"),
            294.0,
            1e-9,
            "mean",
        );
        let l = "Contrast Coefficients (L' Matrix): Type I (Intercept)";
        close(get(&t, l, "x", "L1"), shift, 1e-12, "mean contrast");
    }
}

#[test]
fn gee_shift_reports_poisson_start_and_derivatives_in_original_units() {
    let t = tables_of(&format!(
        "{GEE_BALANCED}
COMPUTE x = x + 1E6.
GENLIN y WITH x /MODEL x DISTRIBUTION=POISSON LINK=LOG
 /CRITERIA INITIAL=-125000 0.125 MAXITERATIONS=0
 /REPEATED SUBJECT=id MAXITERATIONS=0
 /PRINT HISTORY SOLUTION."
    ));
    let hist = "Iteration History";
    close(get(&t, hist, "0", "(Intercept)"), -125000.0, 1e-12, "start");
    close(get(&t, PE, "x", B), 0.125, 1e-12, "slope");
    // At the supplied start the two log means are -1/4 and 1/4.
    let low = 3.0 * (-0.25_f64).exp();
    let high = 3.0 * 0.25_f64.exp();
    let score = (9.0 - low) * 999998.0 + (33.0 - high) * 1000002.0;
    let info = low * 999998.0_f64.powi(2) + high * 1000002.0_f64.powi(2);
    let gradient = "Last Evaluation of the Gradient Vector";
    let hessian = "Last Evaluation of the Hessian Matrix";
    close(get(&t, gradient, "x", "Gradient"), score, 1e-10, "score");
    close(get(&t, hessian, "x", "x"), -info, 1e-10, "Hessian");
}

// R oracle on the unshifted data. Invert each pair's covariance with correlation
// 1/2 and variances 1/a. Fit by GLS, then sum the outer products of subject
// scores with each frequency applied once. For each score test, compute the
// residuals from GLS with the tested column removed at the requested origin.
const GEE_PAIRS: &str = "DATA LIST FREE /id x y a f.
BEGIN DATA.
1 -2 4 1 1   1 1 11 4 1
2 -1 3 4 2   2 3 13 1 2
3 -3 2 1 1   3 2  8 1 1
4  0 8 4 3   4 2  9 4 3
END DATA.
WEIGHT BY f.";

#[test]
fn gee_shift_keeps_cluster_covariance_predictions_and_original_history() {
    for shift in [0.0, -1e6] {
        let mut engine = Engine::default();
        let t = run(
            &mut engine,
            &format!(
                "{GEE_PAIRS}
COMPUTE x = x + ({shift}).
COMPUTE duplicate = x.
GENLIN y WITH x duplicate /MODEL x duplicate SCALEWEIGHT=a
 /CRITERIA SINGULAR=1E-9
 /REPEATED SUBJECT=id CORRTYPE=FIXED(0.5) COVB=ROBUST PCONVERGE=1
 /PRINT HISTORY SOLUTION FIT COVB
 /SAVE MEANPRED(pred) XBSTDERROR(err)."
            ),
        );
        let slope = 1.71439992005596;
        let intercept = 6.519436394523834 - shift * slope;
        close(get(&t, PE, "x", B), slope, 1e-10, "slope");
        close(get(&t, PE, "(Intercept)", B), intercept, 1e-10, "intercept");
        close(get(&t, PE, "(Scale)", B), 8.529606436481773, 1e-10, "scale");
        assert_eq!(get(&t, PE, "duplicate", B), 0.0);
        assert_eq!(cell(&t, PE, "duplicate", SE), &Cell::Empty);
        let cov = "Covariances of Parameter Estimates";
        close(
            get(&t, cov, "x", "x"),
            0.1224285397529755,
            1e-10,
            "sandwich",
        );
        close(
            get(&t, cov, "x", "(Intercept)"),
            -0.1142203689161756 - shift * 0.1224285397529755,
            1e-10,
            "covariance",
        );
        close(
            get(&t, PE, "x", "Hypothesis Test / Wald Chi-Square"),
            24.00720527924495,
            1e-10,
            "robust Wald",
        );
        let hist = "Iteration History";
        // Only the shifted intercept moves by more than one in the first step.
        let last = if shift == 0.0 { "1" } else { "2" };
        assert_eq!(row_keys(find(&t, hist)).last().unwrap(), last);
        close(
            get(&t, hist, "0", "(Intercept)"),
            6.646464646464647 - shift * 1.717171717171717,
            1e-10,
            "start",
        );
        close(
            get(&t, hist, last, "(Intercept)"),
            intercept,
            1e-10,
            "last intercept",
        );
        close(get(&t, hist, last, "x"), slope, 1e-10, "last slope");
        let qic = "Quasi-likelihood under Independence Model Criterion (QIC)";
        close(get(&t, FIT, qic, "Value"), 143.1008804091884, 1e-10, "QIC");
        close(
            values(&engine, "pred")[0].unwrap(),
            3.090636554411913,
            1e-10,
            "prediction",
        );
        close(
            values(&engine, "err")[0].unwrap(),
            1.1348863519018402,
            1e-10,
            "prediction SE",
        );
    }
}

#[test]
fn gee_shift_changes_the_intercept_constraint_but_keeps_the_slope_test() {
    for (shift, intercept) in [(0, 6.379046688075568), (1000000, 4.620177265397324)] {
        let t = tables_of(&format!(
            "{GEE_PAIRS}
COMPUTE x = x + {shift}.
GENLIN y WITH x /MODEL x SCALEWEIGHT=a
 /CRITERIA SCALE=1 ANALYSISTYPE=3(LR)
 /REPEATED SUBJECT=id CORRTYPE=FIXED(0.5) COVB=MODEL
 /PRINT SOLUTION SUMMARY."
        ));
        close(
            get(&t, PE, "x", SE).powi(2),
            0.006595383231737783,
            1e-12,
            "model variance",
        );
        let tests = "Tests of Model Effects";
        let score = "Type III / Generalized Score Chi-Square";
        close(
            get(&t, tests, "x", score),
            4.620196394740423,
            1e-10,
            "slope",
        );
        close(
            get(&t, tests, "(Intercept)", score),
            intercept,
            1e-10,
            "origin",
        );
    }
}

#[test]
fn independent_working_correlation_reduces_to_the_generalized_linear_model() {
    let model = "GENLIN visits BY arm WITH time stress /MODEL arm time stress DISTRIBUTION=POISSON";
    // model-based errors under independence are those of the plain fit
    let plain = panel(&format!(
        "{model}.
"
    ));
    let gee = panel(&format!(
        "{model} /REPEATED SUBJECT=id WITHINSUBJECT=wave COVB=MODEL PCONVERGE=1E-12.
"
    ));
    for row in GEE_ROWS {
        close(get(&gee, PE, row, B), get(&plain, PE, row, B), 1e-10, row);
        close(get(&gee, PE, row, SE), get(&plain, PE, row, SE), 1e-9, row);
    }
    // robust errors with one case a subject are the sandwich of the plain fit
    let sandwich = panel(&format!(
        "{model} /CRITERIA COVB=ROBUST.
"
    ));
    let single = panel(&format!(
        "COMPUTE case = $CASENUM.
{model} /REPEATED SUBJECT=case PCONVERGE=1E-12.
"
    ));
    for row in GEE_ROWS {
        close(
            get(&single, PE, row, SE),
            get(&sandwich, PE, row, SE),
            1e-9,
            row,
        );
    }
    // and by person, the cluster sandwich
    check_estimates(
        &panel(&format!(
            "{model} /REPEATED SUBJECT=id PCONVERGE=1E-12 /PRINT FIT SOLUTION.
"
        )),
        [
            0.73955768479059,
            -0.356352781034674,
            0.239635921828399,
            0.0315882629955167,
        ],
        [
            0.179027869627651,
            0.15895876386162,
            0.0390441254776384,
            0.0170993242899202,
        ],
        "independent",
    );
}

#[test]
fn a_frequency_weight_copies_a_whole_subject() {
    let model = "GENLIN visits BY arm WITH time stress /MODEL arm time stress DISTRIBUTION=POISSON
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=EXCHANGEABLE PCONVERGE=1E-12
  /PRINT FIT SOLUTION WORKINGCORR.
";
    let weighted = panel(&format!(
        "COMPUTE w = 1 + (id = 5 OR id = 12).
WEIGHT BY w.
{model}"
    ));
    // persons 5 and 12 written twice, the copies as persons 105 and 112
    let body = PANEL
        .split("BEGIN DATA.\n")
        .nth(1)
        .unwrap()
        .split("END DATA.")
        .next()
        .unwrap();
    let words: Vec<&str> = body.split_whitespace().collect();
    let mut doubled = body.to_string();
    for record in words.chunks(7) {
        if record[0] == "5" || record[0] == "12" {
            doubled.push_str(&format!("1{:0>2} {}\n", record[0], record[1..].join(" ")));
        }
    }
    let copies = tables_of(&format!(
        "DATA LIST FREE /id wave arm stress score visits active.
BEGIN DATA.
{doubled}END DATA.
COMPUTE time = wave - 1.
{model}"
    ));
    for row in GEE_ROWS {
        close(
            get(&weighted, PE, row, B),
            get(&copies, PE, row, B),
            1e-9,
            row,
        );
        close(
            get(&weighted, PE, row, SE),
            get(&copies, PE, row, SE),
            1e-8,
            row,
        );
    }
    let wc = "Working Correlation Matrix";
    close(
        get(&weighted, wc, "[wave=1]", "[wave=2]"),
        get(&copies, wc, "[wave=1]", "[wave=2]"),
        1e-9,
        "alpha",
    );
    let qic = "Quasi-likelihood under Independence Model Criterion (QIC)";
    close(
        get(&weighted, FIT, qic, "Value"),
        get(&copies, FIT, qic, "Value"),
        1e-9,
        "QIC",
    );
}

#[test]
fn subjects_without_sorting_are_runs_of_equal_values() {
    let data = "DATA LIST FREE /team week y.
BEGIN DATA.
1 1 3.1 1 2 4.0 2 1 2.2 1 3 5.3 2 2 2.9 2 3 4.4 3 1 1.8 3 3 3.9
END DATA.
";
    let summary = |sort: &str| {
        let mut engine = Engine::default();
        let t = run(
            &mut engine,
            &format!(
                "{data}GENLIN y
  /REPEATED SUBJECT=team WITHINSUBJECT=week SORT={sort} CORRTYPE=EXCHANGEABLE /PRINT CPS.
"
            ),
        );
        let cds = "Correlated Data Summary";
        let numbers = [
            get(&t, cds, "Number of Subjects", "N"),
            get(&t, cds, "Measurements per Subject / Minimum", "N"),
            get(&t, cds, "Measurements per Subject / Maximum", "N"),
            get(&t, cds, "Working Correlation Matrix Dimension", "N"),
        ];
        (numbers, engine.warnings().to_vec())
    };
    let (sorted, warnings) = summary("YES");
    assert_eq!(sorted, [3.0, 2.0, 3.0, 3.0]);
    assert!(warnings.is_empty(), "{warnings:?}");
    // in file order team 1 and team 2 each come in two runs
    let (runs, warnings) = summary("NO");
    assert_eq!(runs, [5.0, 1.0, 2.0, 2.0]);
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("WITHINSUBJECT is ignored"))
    );
}

#[test]
fn repeated_errors() {
    let model = "GENLIN visits BY arm WITH time stress /MODEL arm time stress DISTRIBUTION=POISSON";
    for (tail, message) in [
        (
            "/REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=FIXED(0.5 0.5 0.5).",
            "needs 6",
        ),
        (
            "/REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=FIXED(1 0 0 0 0 0).",
            "not positive definite",
        ),
        (
            "/REPEATED SUBJECT=arm WITHINSUBJECT=wave.",
            "same WITHINSUBJECT values",
        ),
        ("/REPEATED SUBJECT=stress.", "cannot be a SUBJECT"),
        (
            "/REPEATED SUBJECT=id WITHINSUBJECT=visits.",
            "cannot be a SUBJECT",
        ),
    ] {
        let e = run_error(&format!(
            "{PANEL}{model} {tail}
"
        ));
        assert!(e.contains(message), "{tail}: {e}");
    }
    let e = run_error(&format!(
        "{PANEL}GENLIN visits BY arm /MODEL arm DISTRIBUTION=MULTINOMIAL /REPEATED SUBJECT=id CORRTYPE=FIXED(0.2).
"
    ));
    assert!(e.contains("does not allow CORRTYPE=FIXED"), "{e}");
    let e = run_error(&format!(
        "{PANEL}COMPUTE w = 1 + (wave = 2).
WEIGHT BY w.
{model} /REPEATED SUBJECT=id.
"
    ));
    assert!(e.contains("same for every case of a subject"), "{e}");
}

#[test]
fn gamma_with_the_pearson_scale_held_from_the_first_fit() {
    let source = "GENLIN score BY arm WITH time stress
  /MODEL arm time stress DISTRIBUTION=GAMMA LINK=LOG
  /CRITERIA SCALE=PEARSON PCONVERGE=1E-12
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=EXCHANGEABLE PCONVERGE=1E-12 COVB
  /PRINT FIT SOLUTION WORKINGCORR.
";
    let b = [
        3.80007864497866,
        -0.0528701236793887,
        0.0446989938214625,
        -0.01356457785648,
    ];
    let t = panel(&source.replace("COVB", "COVB=ROBUST"));
    check_estimates(
        &t,
        b,
        [
            0.0149134967911842,
            0.0179788331783936,
            0.00456787267111524,
            0.00158433587067826,
        ],
        "robust",
    );
    close(
        get(&t, PE, "(Scale)", B),
        0.00565534688913337,
        1e-8,
        "scale",
    );
    close(
        get(&t, "Working Correlation Matrix", "[wave=1]", "[wave=2]"),
        0.478038209204034,
        1e-7,
        "alpha",
    );
    close(
        get(
            &t,
            FIT,
            "Quasi-likelihood under Independence Model Criterion (QIC)",
            "Value",
        ),
        0.89766936894172,
        1e-7,
        "QIC",
    );
    let t = panel(&source.replace("COVB", "COVB=MODEL"));
    check_estimates(
        &t,
        b,
        [
            0.0173409279249992,
            0.0187914727880157,
            0.00390896047900123,
            0.00169989324070798,
        ],
        "model",
    );
}

#[test]
fn negative_binomial_keeps_the_k_of_the_first_fit() {
    let t = panel(
        "GENLIN visits BY arm WITH time stress
  /MODEL arm time stress DISTRIBUTION=NEGBIN(MLE)
  /CRITERIA PCONVERGE=1E-12
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=AR(1) PCONVERGE=1E-12
  /PRINT FIT SOLUTION.
",
    );
    close(
        get(&t, PE, "(Negative binomial)", B),
        0.130935170296472,
        1e-6,
        "k",
    );
    check_estimates(
        &t,
        [
            0.65092257200504,
            -0.339325040623231,
            0.254115722104049,
            0.037806872547385,
        ],
        [
            0.176396366344534,
            0.158586793589574,
            0.0418694409635987,
            0.0142275147184177,
        ],
        "negbin",
    );
    close(
        get(
            &t,
            FIT,
            "Quasi-likelihood under Independence Model Criterion (QIC)",
            "Value",
        ),
        179.471132194918,
        1e-7,
        "QIC",
    );
}

#[test]
fn kernel_quasi_likelihood_and_a_correlation_that_is_never_updated() {
    let t = panel(
        "GENLIN visits BY arm WITH time stress /MODEL arm time stress DISTRIBUTION=POISSON
  /CRITERIA LIKELIHOOD=KERNEL
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=EXCHANGEABLE PCONVERGE=1E-12
  /PRINT FIT.
",
    );
    let qic = "Quasi-likelihood under Independence Model Criterion (QIC)";
    let qicc = "Corrected Quasi-likelihood under Independence Model Criterion (QICC)";
    close(get(&t, FIT, qic, "Value"), -167.262419899394, 1e-8, "QIC");
    close(get(&t, FIT, qicc, "Value"), -174.104857778952, 1e-8, "QICC");
    // UPDATECORR=0 keeps the matrix of the start values
    let t = panel(
        "GENLIN visits BY arm WITH time stress /MODEL arm time stress DISTRIBUTION=POISSON
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=EXCHANGEABLE PCONVERGE=1E-12 UPDATECORR=0
  /PRINT SOLUTION WORKINGCORR.
",
    );
    check_estimates(
        &t,
        [
            0.704484249404739,
            -0.378465064615982,
            0.243228654090408,
            0.0384490231541395,
        ],
        [
            0.168026072168536,
            0.157491230944596,
            0.0386392587196823,
            0.0131829348807102,
        ],
        "updatecorr 0",
    );
    close(
        get(&t, "Working Correlation Matrix", "[wave=1]", "[wave=2]"),
        0.402643127344845,
        1e-7,
        "alpha",
    );
}

#[test]
fn positions_come_from_every_case_and_runs_from_the_whole_file() {
    let summary = |data: &str, sort: &str| {
        let t = tables_of(&format!(
            "DATA LIST FREE /team week y.
BEGIN DATA.
{data}
END DATA.
GENLIN y /REPEATED SUBJECT=team WITHINSUBJECT=week SORT={sort} /PRINT CPS.
"
        ));
        let cds = "Correlated Data Summary";
        [
            get(&t, cds, "Number of Subjects", "N"),
            get(&t, cds, "Measurements per Subject / Minimum", "N"),
            get(&t, cds, "Measurements per Subject / Maximum", "N"),
            get(&t, cds, "Working Correlation Matrix Dimension", "N"),
        ]
    };
    // week 3 has no response at all, but it is still a position
    let gap = "1 1 3.2 1 2 4.1 1 3 . 2 1 2.5 2 2 3.3 2 3 . 1 4 5.0 2 4 3.6";
    assert_eq!(summary(gap, "YES"), [2.0, 3.0, 3.0, 4.0]);
    // the case of team 2 is left out, yet it still ends the first run of team 1
    let runs = "1 1 3.2 1 2 4.1 2 1 . 1 3 4.4 1 4 5.0";
    assert_eq!(summary(runs, "NO"), [2.0, 2.0, 2.0, 2.0]);
    // a case without a team is not used and does not end the run around it
    let unknown = "1 1 3.2 . 2 4.1 1 3 4.4 2 1 2.0 2 2 2.5";
    assert_eq!(summary(unknown, "NO"), [2.0, 2.0, 2.0, 2.0]);
}

// PRINT LAGRANGE: the expected statistics are s^2 / A from a numerical gradient and Hessian of
// the full log likelihood in (b, ln scale) or (b, ln k) at the fitted b and the fixed value,
// the information of the scale taken after b is swept out. The statistic moves with the score at
// the fitted b, so the iterative fits agree with the package to the 1E-4 the default
// PCONVERGE leaves, the closed-form normal case to 1E-8. The normal model with the Pearson
// scale has the closed form p^2 / (2 (n - p)).
#[test]
fn lagrange_test_of_a_fixed_scale() {
    let lagrange = |model: &str, criteria: &str| -> Vec<Table> {
        tables_of(&format!(
            "{COSTS}GENLIN cost BY crew WITH size /MODEL crew size {model} {criteria} /PRINT LAGRANGE."
        ))
    };
    let lm = "Lagrange Multiplier Test";
    let t = lagrange("DISTRIBUTION=NORMAL LINK=IDENTITY", "/CRITERIA SCALE=1");
    close(
        get(&t, lm, "Scale parameter", "Lagrange Multiplier"),
        6515.16189,
        1e-8,
        "normal 1",
    );
    assert_eq!(get(&t, lm, "Scale parameter", "df"), 1.0);
    assert!(get(&t, lm, "Scale parameter", "Sig.") < 1e-10);
    let t = lagrange(
        "DISTRIBUTION=NORMAL LINK=IDENTITY",
        "/CRITERIA SCALE=PEARSON",
    );
    close(
        get(&t, lm, "Scale parameter", "Lagrange Multiplier"),
        9.0 / (2.0 * 27.0),
        1e-9,
        "normal pearson",
    );
    let t = lagrange("DISTRIBUTION=GAMMA LINK=LOG", "/CRITERIA SCALE=0.3");
    close(
        get(&t, lm, "Scale parameter", "Lagrange Multiplier"),
        1.283634829,
        1e-4,
        "gamma 0.3",
    );
    close(
        get(&t, lm, "Scale parameter", "Fixed Value"),
        0.3,
        1e-12,
        "value",
    );
    let t = lagrange("DISTRIBUTION=GAMMA LINK=LOG", "/CRITERIA SCALE=PEARSON");
    close(
        get(&t, lm, "Scale parameter", "Lagrange Multiplier"),
        0.9244459609,
        1e-4,
        "gamma pearson",
    );
    close(
        get(&t, lm, "Scale parameter", "Fixed Value"),
        0.2875052,
        1e-6,
        "pearson scale",
    );
    let t = lagrange("DISTRIBUTION=IGAUSS LINK=LOG", "/CRITERIA SCALE=0.05");
    close(
        get(&t, lm, "Scale parameter", "Lagrange Multiplier"),
        72.76219471,
        1e-4,
        "igauss",
    );
}

#[test]
fn lagrange_test_of_the_negative_binomial_k() {
    let lm = "Lagrange Multiplier Test";
    for (k, expected) in [
        ("0.5", 6.493663921),
        ("0.05", 36.77139157),
        ("1.2", 30.53209303),
    ] {
        let t = tables_of(&format!(
            "{COUNTS}GENLIN repairs BY shop WITH temp /MODEL shop temp DISTRIBUTION=NEGBIN({k}) OFFSET=lnh /PRINT LAGRANGE."
        ));
        close(
            get(&t, lm, "Ancillary parameter (k)", "Lagrange Multiplier"),
            expected,
            1e-4,
            k,
        );
    }
    // k = 0: the z of the auxiliary regression, with the three p-values
    let t = tables_of(&format!(
        "{COUNTS}GENLIN repairs BY shop WITH temp /MODEL shop temp DISTRIBUTION=NEGBIN(0) OFFSET=lnh /PRINT LAGRANGE."
    ));
    let row = "Over- or under-dispersion";
    close(get(&t, lm, row, "Alpha"), 0.3711897, 1e-6, "alpha");
    close(get(&t, lm, row, "Std. Error"), 0.1097534, 1e-6, "se");
    let z = get(&t, lm, row, "z");
    close(z, 3.382035, 1e-6, "z");
    let over = get(&t, lm, row, "Sig. (k > 0)");
    close(over, 3.597549e-4, 1e-3, "over");
    close(get(&t, lm, row, "Sig. (k < 0)"), 1.0 - over, 1e-12, "under");
    close(get(&t, lm, row, "Sig. (k not 0)"), 2.0 * over, 1e-12, "two");
}

#[test]
fn lagrange_test_is_ignored_when_there_is_nothing_fixed_to_test() {
    let t = tables_of(&format!(
        "{COSTS}GENLIN cost BY crew WITH size /MODEL crew size DISTRIBUTION=GAMMA LINK=LOG /PRINT LAGRANGE SOLUTION."
    ));
    assert!(t.iter().all(|t| t.title != "Lagrange Multiplier Test"));
}

// PRINT HISTORY: the last iteration is the fit the other tables show, the likelihood never goes
// down, the last gradient is zero and the inverse of the last Hessian is the covariance matrix
// the standard errors come from (the canonical link of the Poisson makes the observed and the
// expected information the same).
#[test]
fn history_ends_at_the_reported_fit_and_hessian_gives_the_standard_errors() {
    let source = |print: &str| {
        format!(
            "{COUNTS}GENLIN repairs WITH temp /MODEL temp DISTRIBUTION=POISSON LINK=LOG OFFSET=lnh /PRINT {print}."
        )
    };
    let t = tables_of(&source("HISTORY SOLUTION FIT"));
    let history = find(&t, "Iteration History");
    let keys = row_keys(history);
    assert_eq!(keys[0], "0");
    assert!(keys.len() >= 4, "{keys:?}");
    let last = keys.last().unwrap().clone();
    for param in ["(Intercept)", "temp"] {
        close(
            get(&t, "Iteration History", &last, param),
            get(&t, PE, param, B),
            1e-12,
            param,
        );
    }
    close(
        get(&t, "Iteration History", &last, "Log Likelihood"),
        get(&t, FIT, "Log Likelihood", "Value"),
        1e-9,
        "log likelihood",
    );
    let lls: Vec<f64> = keys
        .iter()
        .map(|k| get(&t, "Iteration History", k, "Log Likelihood"))
        .collect();
    assert!(lls.windows(2).all(|w| w[1] >= w[0] - 1e-9), "{lls:?}");
    let g = "Last Evaluation of the Gradient Vector";
    for param in ["(Intercept)", "temp"] {
        assert!(get(&t, g, param, "Gradient").abs() < 1e-4, "{param}");
    }
    let h = "Last Evaluation of the Hessian Matrix";
    let (a, b, d) = (
        get(&t, h, "(Intercept)", "(Intercept)"),
        get(&t, h, "(Intercept)", "temp"),
        get(&t, h, "temp", "temp"),
    );
    let det = a * d - b * b;
    close(
        (-d / det).sqrt(),
        get(&t, PE, "(Intercept)", SE),
        1e-6,
        "se intercept",
    );
    close((-a / det).sqrt(), get(&t, PE, "temp", SE), 1e-6, "se temp");
    // every second iteration, and the last
    let t2 = tables_of(&source("HISTORY(2)"));
    let shown = row_keys(find(&t2, "Iteration History"));
    assert_eq!(shown[0], "0");
    assert_eq!(shown[1], "2");
    assert_eq!(shown.last().unwrap(), &last);
}

// HISTORY of the ordinal model and of the estimating equations: the last row is the fit the
// Parameter Estimates show, the last gradient is zero, and the inverse of the last Hessian is the
// covariance of the estimates (the generalized estimating equations: the model-based one).
#[test]
fn history_of_the_ordinal_model_and_of_the_estimating_equations() {
    let hist = "Iteration History";
    let t = tables_of(&format!(
        "{TASTES}GENLIN taste WITH sugar /MODEL sugar DISTRIBUTION=MULTINOMIAL LINK=CUMLOGIT /PRINT HISTORY SOLUTION FIT."
    ));
    let keys = row_keys(find(&t, hist));
    let last = keys.last().unwrap().clone();
    assert_eq!(keys[0], "0");
    // the scale is not iterated, so the history has no column for it
    let rows: Vec<String> = row_keys(find(&t, PE))
        .into_iter()
        .filter(|r| r != "(Scale)")
        .collect();
    // the history names a threshold by its category only
    let short = |r: &str| r.strip_prefix("Threshold ").unwrap_or(r).to_string();
    for r in &rows {
        let name = short(r);
        close(get(&t, hist, &last, &name), get(&t, PE, r, B), 1e-12, r);
        assert!(
            get(
                &t,
                "Last Evaluation of the Gradient Vector",
                &name,
                "Gradient"
            )
            .abs()
                < 1e-4,
            "{r}"
        );
    }
    close(
        get(&t, hist, &last, "Log Likelihood"),
        get(&t, FIT, "Log Likelihood", "Value"),
        1e-9,
        "log likelihood",
    );
    let lls: Vec<f64> = keys
        .iter()
        .map(|k| get(&t, hist, k, "Log Likelihood"))
        .collect();
    assert!(lls.windows(2).all(|w| w[1] >= w[0] - 1e-9), "{lls:?}");
    // the Hessian is minus a positive definite matrix whose diagonal exceeds 1 / SE^2
    let h = "Last Evaluation of the Hessian Matrix";
    for r in rows.iter().filter(|r| !r.starts_with("Threshold")) {
        assert!(get(&t, h, r, r) < 0.0);
        assert!(
            -get(&t, h, r, r) >= 1.0 / get(&t, PE, r, SE).powi(2) - 1e-8,
            "{r}"
        );
    }

    let t = panel(
        "GENLIN visits BY arm WITH time stress
  /MODEL arm time stress DISTRIBUTION=POISSON LINK=LOG
  /REPEATED SUBJECT=id WITHINSUBJECT=wave CORRTYPE=EXCHANGEABLE PCONVERGE=1E-12 COVB=MODEL
  /PRINT HISTORY SOLUTION.
",
    );
    let table = find(&t, hist);
    assert!(!table.column_titles().iter().any(|c| c == "Log Likelihood"));
    let keys = row_keys(table);
    let last = keys.last().unwrap().clone();
    // a redundant parameter and the scale have no column
    let columns = table.column_titles();
    for r in row_keys(find(&t, PE))
        .into_iter()
        .filter(|r| columns.contains(r))
    {
        close(get(&t, hist, &last, &r), get(&t, PE, &r, B), 1e-12, &r);
        assert!(
            get(&t, "Last Evaluation of the Gradient Vector", &r, "Gradient").abs() < 1e-6,
            "{r}"
        );
    }
}

// The estimated scale and the estimated k are not iterated with b: the history is the last fit of
// b at their final values, so its last row is still the reported fit and likelihood.
#[test]
fn history_with_an_estimated_scale_or_k_ends_at_the_reported_fit() {
    for source in [
        format!(
            "{COSTS}GENLIN cost BY crew WITH size /MODEL crew size DISTRIBUTION=GAMMA LINK=LOG /PRINT HISTORY SOLUTION FIT."
        ),
        format!(
            "{COUNTS}GENLIN repairs BY shop WITH temp /MODEL shop temp DISTRIBUTION=NEGBIN(MLE) OFFSET=lnh /PRINT HISTORY SOLUTION FIT."
        ),
    ] {
        let t = tables_of(&source);
        let hist = "Iteration History";
        let last = row_keys(find(&t, hist)).pop().unwrap();
        let columns = find(&t, hist).column_titles();
        for r in row_keys(find(&t, PE))
            .iter()
            .filter(|r| columns.contains(r))
        {
            close(get(&t, hist, &last, r), get(&t, PE, r, B), 1e-12, r);
        }
        close(
            get(&t, hist, &last, "Log Likelihood"),
            get(&t, FIT, "Log Likelihood", "Value"),
            1e-9,
            "log likelihood",
        );
    }
}

// PRINT LMATRIX and GEF: the L' matrix of each effect is the hypothesis its test tests, so the
// Wald statistic of the printed rows (with b and its covariance matrix) is the chi-square of
// Tests of Model Effects; in this additive model the Type III rows are the unit contrasts of
// the parameters of the effect, and the Type I rows of the last effect equal them. The general
// estimable function of the factor with three levels makes the intercept free and the last
// level the intercept less the other two.
#[test]
fn lmatrix_rows_are_the_tested_hypotheses_and_gef_is_the_general_form() {
    let t = tables_of(&format!(
        "{COUNTS}GENLIN repairs BY shop WITH temp /MODEL shop temp DISTRIBUTION=POISSON LINK=LOG OFFSET=lnh /CRITERIA ANALYSISTYPE=ALL /PRINT LMATRIX GEF SUMMARY COVB SOLUTION."
    ));
    let l3 = "Contrast Coefficients (L' Matrix): Type III shop";
    let rows = [
        "Intercept",
        "[shop=1]",
        "[shop=2]",
        "[shop=3] (redundant)",
        "temp",
    ];
    for (r, (a, b)) in
        rows.iter()
            .zip([(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (-1.0, -1.0), (0.0, 0.0)])
    {
        close(get(&t, l3, r, "L1"), a, 1e-12, r);
        close(get(&t, l3, r, "L2"), b, 1e-12, r);
    }
    // the Wald chi-square of those two rows is the Type III chi-square of shop
    let covariance = t
        .iter()
        .find(|t| t.title.contains("Covariance"))
        .expect("covariance");
    let keys = row_keys(covariance);
    let at = |name: &str| keys.iter().position(|k| k.ends_with(name)).unwrap();
    let v = |a: usize, b: usize| match &covariance.rows[a][covariance.row_headers + b] {
        Cell::Number(n) => *n,
        other => panic!("{other:?}"),
    };
    let (i, j) = (at("[shop=1]"), at("[shop=2]"));
    let (b1, b2) = (get(&t, PE, "[shop=1]", B), get(&t, PE, "[shop=2]", B));
    let det = v(i, i) * v(j, j) - v(i, j) * v(i, j);
    let wald = (b1 * b1 * v(j, j) - 2.0 * b1 * b2 * v(i, j) + b2 * b2 * v(i, i)) / det;
    close(
        get(
            &t,
            "Tests of Model Effects",
            "shop",
            "Type III / Wald Chi-Square",
        ),
        wald,
        1e-9,
        "wald",
    );
    // the last effect: Type I and Type III test the same thing
    let temp = [
        "Intercept",
        "[shop=1]",
        "[shop=2]",
        "[shop=3] (redundant)",
        "temp",
    ];
    for r in temp {
        close(
            get(
                &t,
                "Contrast Coefficients (L' Matrix): Type I temp",
                r,
                "L1",
            ),
            get(
                &t,
                "Contrast Coefficients (L' Matrix): Type III temp",
                r,
                "L1",
            ),
            1e-9,
            r,
        );
    }
    // Type I of the factor uses the weights of the cases, not the unit contrasts
    assert!(
        get(
            &t,
            "Contrast Coefficients (L' Matrix): Type I shop",
            "temp",
            "L1"
        )
        .abs()
            > 0.1
    );
    let gef = "General Estimable Function";
    let expected = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [1.0, -1.0, -1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    for (r, row) in rows.iter().zip(expected) {
        for (c, v) in row.iter().enumerate() {
            close(get(&t, gef, r, &format!("L{}", c + 1)), *v, 1e-12, r);
        }
    }
}

// The ordinal model: a row per threshold stands where the intercept's row would be. The tests
// give the thresholds 0 and are built over the design with its intercept as for the other
// distributions; L B is estimable when the sum of the threshold coefficients and the rest are an
// estimable function of that design, so in the general estimable function each threshold has
// its own free coefficient and the redundant level carries their sum. Expected values:
// lab/oracles/genlin-ordinal-lmatrix/lmatrix.R (the L matrices written out by hand, the Type I
// rows from the residuals of the earlier columns, their estimability checked, and the Wald
// statistics from ordinal::clm).
#[test]
fn ordinal_lmatrix_and_gef_put_the_thresholds_in_place_of_the_intercept() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{TASTES}GENLIN taste BY recipe WITH sugar /MODEL recipe sugar DISTRIBUTION=MULTINOMIAL \
             /CRITERIA ANALYSISTYPE=ALL /PRINT LMATRIX GEF SUMMARY."
        ),
    );
    assert!(
        engine.warnings().iter().all(|w| !w.contains("LMATRIX")),
        "{:?}",
        engine.warnings()
    );
    let rows = [
        "Threshold [taste = 1]",
        "Threshold [taste = 2]",
        "Threshold [taste = 3]",
        "[recipe=1]",
        "[recipe=2]",
        "[recipe=3] (redundant)",
        "sugar",
    ];
    let check = |title: &str, want: &[[f64; 7]]| {
        assert_eq!(row_keys(find(&t, title)), rows, "{title}");
        for (c, column) in want.iter().enumerate() {
            for (r, v) in rows.iter().zip(column.iter()) {
                close(get(&t, title, r, &format!("L{}", c + 1)), *v, 1e-9, r);
            }
        }
    };
    // Type III recipe: [recipe=1] and [recipe=2] each against [recipe=3]
    check(
        "Contrast Coefficients (L' Matrix): Type III recipe",
        &[
            [0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0],
            [0.0, 0.0, 0.0, 0.0, 1.0, -1.0, 0.0],
        ],
    );
    // Type I recipe: the reduction of X'X after the intercept
    check(
        "Contrast Coefficients (L' Matrix): Type I recipe",
        &[
            [0.0, 0.0, 0.0, 1.0, -0.5, -0.5, -0.16],
            [0.0, 0.0, 0.0, 0.0, 1.0, -1.0, 0.053333333333333],
        ],
    );
    for kind in ["I", "III"] {
        check(
            &format!("Contrast Coefficients (L' Matrix): Type {kind} sugar"),
            &[[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]],
        );
    }
    // the rows are the hypotheses tested: the Wald statistics of the same rows
    let tests = "Tests of Model Effects";
    for (row, column, want) in [
        ("recipe", "Type III / Wald Chi-Square", 2.813811155497),
        ("recipe", "Type I / Wald Chi-Square", 2.582236968124),
        ("sugar", "Type III / Wald Chi-Square", 1.905196329122),
        ("sugar", "Type I / Wald Chi-Square", 1.905196329122),
    ] {
        close(get(&t, tests, row, column), want, 1e-4, column);
    }
    check(
        "General Estimable Function",
        &[
            [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            [0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0],
            [0.0, 0.0, 0.0, 0.0, 1.0, -1.0, 0.0],
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
        ],
    );
    assert_eq!(find(&t, "General Estimable Function").columns.len(), 7);
}

// With EMMEANS the L' of each estimated marginal mean is printed too: for the factor with three
// levels and a covariate at its mean, a cell's row has the intercept 1, the cell's own parameter
// 1 and each other factor level 0 (one factor: nothing to average), and the covariate its mean.
#[test]
fn lmatrix_gives_the_coefficients_of_each_estimated_marginal_mean() {
    let t = tables_of(&format!(
        "{COUNTS}GENLIN repairs BY shop WITH temp /MODEL shop temp DISTRIBUTION=POISSON LINK=LOG OFFSET=lnh /EMMEANS TABLES=shop /PRINT LMATRIX."
    ));
    let title = "Contrast Coefficients (L' Matrix): Estimated Marginal Means shop";
    let columns = find(&t, title).column_titles();
    assert_eq!(columns.len(), 4, "{columns:?}");
    // the second mean: intercept 1, [shop=2] 1, the others 0, temp at its mean
    let col = &columns[2];
    close(get(&t, title, "Intercept", col), 1.0, 1e-12, "intercept");
    close(get(&t, title, "[shop=1]", col), 0.0, 1e-12, "shop 1");
    close(get(&t, title, "[shop=2]", col), 1.0, 1e-12, "shop 2");
    close(
        get(&t, title, "[shop=3] (redundant)", col),
        0.0,
        1e-12,
        "shop 3",
    );
    close(get(&t, title, "temp", col), 15.9, 1e-9, "temp mean");
}

const PROFILE_DATA: &str = "DATA LIST FREE /cnt yb yg yn x g.
BEGIN DATA
5 1 3.734 4.749 1.83 1
7 0 1.869 4.643 1.87 2
1 1 2.468 1.498 0.57 3
4 1 2.859 3.987 1.66 1
0 0 2.813 3.435 1.28 2
4 1 1.368 2.924 1.04 3
0 1 5.246 3.905 1.47 1
1 1 2.207 1.273 0.27 2
5 0 2.555 3.783 1.31 3
3 1 2.924 4.335 1.41 1
2 1 2.91 4.105 0.92 2
3 1 2.691 3.428 1.44 3
1 1 4.709 5.206 1.87 1
6 1 1.562 3.092 0.51 2
2 1 2.783 2.448 0.92 3
8 1 5.778 5.31 1.88 1
8 1 2.051 4.629 1.96 2
2 0 1.811 0.329 0.23 3
6 1 4.193 2.05 0.95 1
4 1 2.508 4.172 1.12 2
3 1 1.366 4.65 1.81 3
1 0 0.839 1.459 0.28 1
5 1 4.631 5.358 1.98 2
6 1 4.738 4.753 1.89 3
0 1 3.129 0.869 0.16 1
4 1 1.135 3.829 1.03 2
3 1 2.863 1.477 0.78 3
2 1 3.759 5.313 1.81 1
2 1 1.2 3.017 0.89 2
4 1 3.562 5.209 1.67 3
END DATA.
";

fn limits(source: &str, row: &str) -> (f64, f64) {
    let t = tables_of(&format!("{PROFILE_DATA}{source}"));
    (
        get(
            &t,
            "Parameter Estimates",
            row,
            "95% Profile Likelihood Confidence Interval / Lower",
        ),
        get(
            &t,
            "Parameter Estimates",
            row,
            "95% Profile Likelihood Confidence Interval / Upper",
        ),
    )
}

// The profile likelihood interval is the set of values of one coefficient whose likelihood ratio
// test is not significant, the other coefficients refitted. The expected limits are the roots of
// that statistic found with a general statistics package's constrained fits (the coefficient
// moved into the offset), with the scale re-estimated by maximum likelihood where it is.
#[test]
fn profile_likelihood_intervals_of_four_distributions() {
    let cases = [
        (
            "GENLIN cnt BY g WITH x /MODEL g x DISTRIBUTION=POISSON LINK=LOG /CRITERIA CITYPE=PROFILE /PRINT SOLUTION.",
            [
                ("(Intercept)", -0.2713416998, 0.9512767761),
                ("[g=1]", -0.7239019060, 0.2810880705),
                ("[g=2]", -0.3189944478, 0.6132507320),
                ("x", 0.2903268106, 1.0489061212),
            ],
        ),
        (
            "GENLIN yb (REFERENCE=FIRST) BY g WITH x /MODEL g x DISTRIBUTION=BINOMIAL LINK=LOGIT /CRITERIA CITYPE=PROFILE /PRINT SOLUTION.",
            [
                ("(Intercept)", -1.8549634516, 3.126972708),
                ("[g=1]", -1.8345153044, 3.933594470),
                ("[g=2]", -2.3496750509, 2.338826155),
                ("x", -0.9215509918, 2.690566699),
            ],
        ),
        (
            "GENLIN yn BY g WITH x /MODEL g x DISTRIBUTION=NORMAL LINK=IDENTITY /CRITERIA CITYPE=PROFILE /PRINT SOLUTION.",
            [
                ("(Intercept)", -0.1501482649, 0.8494876113),
                ("[g=1]", -0.1761725619, 0.7441248187),
                ("[g=2]", 0.2090627634, 1.1229998171),
                ("x", 1.9887532102, 2.6428597003),
            ],
        ),
        (
            "GENLIN yg BY g WITH x /MODEL g x DISTRIBUTION=GAMMA LINK=LOG /CRITERIA CITYPE=PROFILE /PRINT SOLUTION.",
            [
                ("(Intercept)", 0.21408766710, 0.9180477527),
                ("[g=1]", -0.05327242781, 0.6041159454),
                ("[g=2]", -0.47016007729, 0.1800743718),
                ("x", 0.10544519116, 0.5691906273),
            ],
        ),
        // the scale of DEVIANCE stays at the full fit's value in every refit
        (
            "GENLIN yg BY g WITH x /MODEL g x DISTRIBUTION=GAMMA LINK=LOG /CRITERIA CITYPE=PROFILE SCALE=DEVIANCE /PRINT SOLUTION.",
            [
                ("(Intercept)", 0.19659392743, 0.9375792399),
                ("[g=1]", -0.07060842263, 0.6214629943),
                ("[g=2]", -0.48731634747, 0.1972306969),
                ("x", 0.09302543990, 0.5811696357),
            ],
        ),
    ];
    for (source, rows) in cases {
        for (row, lower, upper) in rows {
            let (lo, hi) = limits(source, row);
            close(lo, lower, 1e-6, &format!("{source} {row} lower"));
            close(hi, upper, 1e-6, &format!("{source} {row} upper"));
        }
    }
}

#[test]
fn profile_intervals_name_themselves_and_exponentiate() {
    let t = tables_of(&format!(
        "{PROFILE_DATA}GENLIN cnt BY g WITH x /MODEL g x DISTRIBUTION=POISSON LINK=LOG /CRITERIA CITYPE=PROFILE(0.001) CILEVEL=90 /PRINT SOLUTION(EXPONENTIATED)."
    ));
    let table = find(&t, "Parameter Estimates");
    let groups: Vec<String> = table.column_groups.iter().flatten().cloned().collect();
    assert!(
        groups
            .iter()
            .any(|g| g == "90% Profile Likelihood Confidence Interval"),
        "{groups:?}"
    );
    assert!(
        groups
            .iter()
            .any(|g| g == "90% Profile Likelihood Confidence Interval for Exp(B)")
    );
    // Exp(B) limits are the exponentiated ones
    let row = row_keys(table).iter().position(|k| k == "x").unwrap();
    let titles = table.column_titles();
    let at = |name: &str| titles.iter().position(|t| t == name).unwrap();
    let lower = number(&table.rows[row][at("90% Profile Likelihood Confidence Interval / Lower")]);
    let exp = number(
        &table.rows[row][at("90% Profile Likelihood Confidence Interval for Exp(B) / Lower")],
    );
    close(exp, lower.exp(), 1e-12, "Exp(B) lower");
    // the Wald interval is still the default
    let t = tables_of(&format!(
        "{PROFILE_DATA}GENLIN cnt BY g WITH x /MODEL g x DISTRIBUTION=POISSON LINK=LOG /PRINT SOLUTION."
    ));
    let groups: Vec<String> = find(&t, "Parameter Estimates")
        .column_groups
        .iter()
        .flatten()
        .cloned()
        .collect();
    assert!(
        groups
            .iter()
            .any(|g| g.contains("Wald Confidence Interval"))
    );
}

#[test]
fn profile_intervals_fall_back_to_wald_with_a_warning_for_the_ordinal_model() {
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{PROFILE_DATA}GENLIN cnt WITH x /MODEL x DISTRIBUTION=MULTINOMIAL LINK=CUMLOGIT /CRITERIA CITYPE=PROFILE /PRINT SOLUTION."
        ),
    );
    let groups: Vec<String> = find(&t, "Parameter Estimates")
        .column_groups
        .iter()
        .flatten()
        .cloned()
        .collect();
    assert!(
        groups
            .iter()
            .any(|g| g.contains("Wald Confidence Interval"))
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("CITYPE=PROFILE"))
    );
}

// INITIAL gives the start of the fit for every parameter, a redundant one included, and the
// iteration history starts there; the log likelihood of the start is that of the Poisson model
// at those coefficients in a general statistics package, and the fit still ends at the same
// estimates.
#[test]
fn initial_values_start_the_fit_and_every_parameter_needs_one() {
    let source = |criteria: &str| {
        format!(
            "{PROFILE_DATA}GENLIN cnt BY g WITH x /MODEL g x DISTRIBUTION=POISSON LINK=LOG {criteria} /PRINT SOLUTION HISTORY(1)."
        )
    };
    let from_start = tables_of(&source("/CRITERIA INITIAL=0.1 0.2, 0.3 0 0.5"));
    let history = find(&from_start, "Iteration History");
    assert_eq!(history.rows[0][0], Cell::Text("0".into()));
    near_cell(&history.rows[0][1], -66.19012726, 1e-8);
    for (i, want) in [0.1, 0.2, 0.3, 0.5].into_iter().enumerate() {
        near_cell(&history.rows[0][2 + i], want, 1e-12);
    }
    let plain = tables_of(&source(""));
    let (a, b) = (
        get(&from_start, "Parameter Estimates", "x", "B"),
        get(&plain, "Parameter Estimates", "x", "B"),
    );
    close(a, b, 1e-6, "same estimate from another start");
    // too few values, and the normal distribution with the identity link ignores them
    let message = run_error(&source("/CRITERIA INITIAL=0.1 0.2"));
    assert!(message.contains("INITIAL gives 2 values"), "{message}");
}

// After the parameters INITIAL may give the scale parameter, which starts the search for the
// scale of SCALE=MLE, and end with NEGBIN(k), which starts the search for k of NEGBIN(MLE);
// numbers after those are not used. From any start the fit ends at the maximum likelihood
// estimates: lab/oracles/doc-genlin-1/initial.R (gamma scale 1 / shape 0.226346730543, size
// 0.122267849099; k 1 / theta 0.23120338785, temp 0.0418464518).
#[test]
fn initial_takes_the_scale_and_k_starts_and_leaves_numbers_after_them() {
    // parameters: intercept, [crew=1], [crew=2] (redundant), size
    for list in ["3 0.4 0 0.1", "3 0.4 0 0.1 5", "3 0.4 0 0.1 0.01 7 8"] {
        let t = tables_of(&format!(
            "{COSTS}GENLIN cost BY crew WITH size /MODEL crew size DISTRIBUTION=GAMMA LINK=LOG \
             /CRITERIA INITIAL={list}."
        ));
        close(get(&t, PE, "(Scale)", B), 0.226346730543, 1e-6, list);
        close(get(&t, PE, "size", B), 0.122267849099, 1e-6, list);
    }
    let message = run_error(&format!(
        "{COSTS}GENLIN cost BY crew WITH size /MODEL crew size DISTRIBUTION=GAMMA LINK=LOG \
         /CRITERIA INITIAL=3 0.4 0 0.1 0."
    ));
    assert!(message.contains("a scale starts above 0"), "{message}");
    // from a scale of 1E-200 the second derivative overflows and the steps stop short of the
    // maximum (lab/oracles/doc-genlin-1/scale_search.R): the search starts again from the
    // computed estimate, with a warning, and ends at the same scale
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        &format!(
            "{COSTS}GENLIN cost BY crew WITH size /MODEL crew size DISTRIBUTION=GAMMA LINK=LOG \
             /CRITERIA INITIAL=3 0.4 0 0.1 1E-200."
        ),
    );
    close(
        get(&t, PE, "(Scale)", B),
        0.226346730543,
        1e-6,
        "scale from 1E-200",
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("started again from the computed estimate")),
        "{:?}",
        engine.warnings()
    );
    // a start that works gives no warning
    let mut engine = Engine::default();
    run(
        &mut engine,
        &format!(
            "{COSTS}GENLIN cost BY crew WITH size /MODEL crew size DISTRIBUTION=GAMMA LINK=LOG \
             /CRITERIA INITIAL=3 0.4 0 0.1 5."
        ),
    );
    assert!(
        engine.warnings().iter().all(|w| !w.contains("INITIAL")),
        "{:?}",
        engine.warnings()
    );
    // parameters: intercept, [shop=1], [shop=2], [shop=3] (redundant), temp; then the scale
    // value, which the fixed scale of NEGBIN does not use
    let negbin = |distribution: &str, list: &str| {
        let mut engine = Engine::default();
        let t = run(
            &mut engine,
            &format!(
                "{COUNTS}GENLIN repairs BY shop WITH temp /MODEL shop temp DISTRIBUTION={distribution} \
                 OFFSET=lnh /CRITERIA INITIAL={list}."
            ),
        );
        (t, engine.warnings().to_vec())
    };
    for list in [
        "-2 0.4 -0.5 0 0.04 NEGBIN(3)",
        "-2 0.4 -0.5 0 0.04 1 NEGBIN(0.05)",
    ] {
        let (t, warnings) = negbin("NEGBIN(MLE)", list);
        close(
            get(&t, PE, "(Negative binomial)", B),
            0.23120338785,
            1e-6,
            list,
        );
        close(get(&t, PE, "temp", B), 0.0418464518, 1e-6, list);
        assert!(
            warnings.iter().all(|w| !w.contains("INITIAL")),
            "{warnings:?}"
        );
    }
    // 0 cannot start a search on ln k: it starts at 1, with a warning
    let (t, warnings) = negbin("NEGBIN(MLE)", "-2 0.4 -0.5 0 0.04 NEGBIN(0)");
    close(
        get(&t, PE, "(Negative binomial)", B),
        0.23120338785,
        1e-6,
        "k from 0",
    );
    assert!(
        warnings.iter().any(|w| w.contains("starts at 1")),
        "{warnings:?}"
    );
    // a fixed k does not use NEGBIN(k)
    let (t, _) = negbin("NEGBIN(0.5)", "-2 0.4 -0.5 0 0.04 NEGBIN(3)");
    close(get(&t, PE, "(Negative binomial)", B), 0.5, 1e-12, "fixed k");
}

// OUTFILE COVB and CORB write RowType_, VarName_ and a column for every parameter (the
// redundant one too) and the scale parameter: a COV or CORR record per estimated parameter,
// then EST, SE, SIG and DF. The numbers are those of the Parameter Estimates and the
// covariance and correlation tables; a file, or the dataset, starts the next fit (INITIAL).
#[test]
fn outfile_writes_the_parameter_statistics_and_initial_reads_them_back() {
    let mut engine = Engine::default();
    let fit = format!(
        "{PROFILE_DATA}DATASET DECLARE est.\nDATASET DECLARE corr.\n\
         GENLIN cnt BY g WITH x /MODEL g x DISTRIBUTION=POISSON LINK=LOG \
         /PRINT SOLUTION COVB CORB /OUTFILE COVB=est.\n\
         GENLIN cnt BY g WITH x /MODEL g x DISTRIBUTION=POISSON LINK=LOG /OUTFILE CORB=corr."
    );
    let tables = run(&mut engine, &fit);
    let rows = |engine: &mut Engine, name: &str| -> Vec<(String, String, Vec<Option<f64>>)> {
        run(engine, &format!("DATASET ACTIVATE {name}."));
        let data = engine.dataset().unwrap();
        let text = |variable: &str| -> Vec<String> {
            match data.variable(variable).unwrap().values() {
                Values::String(v) => (0..data.case_count())
                    .map(|k| v.get(k).trim_end().to_string())
                    .collect(),
                Values::Numeric(_) => panic!("{variable} is not a string"),
            }
        };
        let (kinds, names) = (text("ROWTYPE_"), text("VARNAME_"));
        let columns: Vec<Vec<Option<f64>>> =
            (1..=5).map(|k| values(engine, &format!("P{k}"))).collect();
        (0..kinds.len())
            .map(|r| {
                (
                    kinds[r].clone(),
                    names[r].clone(),
                    columns.iter().map(|c| c[r]).collect(),
                )
            })
            .collect()
    };
    let covariance = rows(&mut engine, "est");
    // three parameters estimated (the intercept, g=1 and g=2 are four with the redundant g=3,
    // and x makes five), the scale parameter last: 5 + 1 columns, the sixth is P6
    let kinds: Vec<&str> = covariance.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(
        kinds,
        ["COV", "COV", "COV", "COV", "EST", "SE", "SIG", "DF"]
    );
    // the estimates of the Parameter Estimates table, in its order, the redundant one 0
    let est = &covariance[4].2;
    let keys = row_keys(find(&tables, PE));
    assert_eq!(keys.len(), 6, "{keys:?}");
    for (k, key) in keys.iter().take(5).enumerate() {
        close(est[k].unwrap(), get(&tables, PE, key, B), 1e-12, "estimate");
    }
    // a covariance record is the covariance table's row; the redundant parameter's column is blank
    let covb = find(&tables, "Covariances of Parameter Estimates");
    for (r, record) in covariance.iter().take(4).enumerate() {
        let mut kept = 0;
        for (k, value) in record.2.iter().enumerate().take(5) {
            match value {
                Some(v) => {
                    close(*v, number(&covb.rows[r][1 + kept]), 1e-12, "covariance");
                    kept += 1;
                }
                None => assert_eq!(k, 3, "only the redundant parameter is blank"),
            }
        }
        assert_eq!(kept, 4);
    }
    // the standard errors, the significances and the degrees of freedom of the estimated
    for (k, key) in keys.iter().take(5).enumerate() {
        if k == 3 {
            assert_eq!(covariance[5].2[k], None);
            continue;
        }
        close(
            covariance[5].2[k].unwrap(),
            get(&tables, PE, key, SE),
            1e-12,
            "standard error",
        );
        close(
            covariance[6].2[k].unwrap(),
            get(&tables, PE, key, "Hypothesis Test / Sig."),
            1e-12,
            "significance",
        );
        assert_eq!(covariance[7].2[k], Some(1.0));
    }
    // the scale parameter of the Poisson model is 1 and has no standard error
    let correlation = rows(&mut engine, "corr");
    let kinds: Vec<&str> = correlation.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(kinds[..4], ["CORR"; 4]);
    for (r, record) in correlation.iter().take(4).enumerate() {
        let diagonal = [0, 1, 2, 4][r];
        close(
            record.2[diagonal].unwrap(),
            1.0,
            1e-12,
            "correlation of a parameter with itself",
        );
    }
    // INITIAL from the dataset: with no iterations the fit stays at the estimates in the file
    let initial = run(
        &mut engine,
        &format!(
            "{PROFILE_DATA}GENLIN cnt BY g WITH x /MODEL g x DISTRIBUTION=POISSON LINK=LOG \
             /CRITERIA INITIAL=est MAXITERATIONS=0 /PRINT SOLUTION HISTORY(1)."
        ),
    );
    let history = find(&initial, "Iteration History");
    for (k, want) in [0usize, 1, 2, 4].into_iter().enumerate() {
        close(
            number(&history.rows[0][2 + k]),
            est[want].unwrap(),
            1e-12,
            "start value",
        );
    }
}

// OUTFILE MODEL and PARAMETER write our JSON model file: the estimates in table order (a
// redundant one 0, None below), the thresholds of the ordinal model apart, the scale, k of
// NEGBIN, and for MODEL the covariance matrix of the estimated parameters, the thresholds first.
// Expected values: lab/oracles/genlin-outfile/outfile.R (lm, glm, a joint fit of b and k with
// the observed information of both, ordinal::clm). Under SPLIT FILE no file is written, with a
// warning.
#[test]
fn outfile_model_and_parameter_write_the_json_model_files() {
    let dir = std::env::temp_dir().join(format!("statscraft-genlin-model-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cd = format!("CD '{}'.\n", dir.display());
    let read = |name: &str| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(dir.join(name)).unwrap()).unwrap()
    };
    let num = |v: &serde_json::Value, what: &str| -> f64 {
        v.as_f64().unwrap_or_else(|| panic!("{what}: {v}"))
    };
    let estimates = |model: &serde_json::Value, key: &str, want: &[(&str, Option<f64>)]| {
        let list = model[key]
            .as_array()
            .unwrap_or_else(|| panic!("{key}: {model}"));
        assert_eq!(list.len(), want.len(), "{key}");
        for (entry, &(name, b)) in list.iter().zip(want) {
            assert_eq!(entry["name"], name);
            assert_eq!(entry["redundant"], b.is_none(), "{name}");
            close(num(&entry["estimate"], name), b.unwrap_or(0.0), 1e-5, name);
        }
    };
    let covariance = |model: &serde_json::Value, want: &[f64]| {
        let rows = model["covariance"].as_array().unwrap();
        assert_eq!(rows.len() * rows.len(), want.len());
        for (i, row) in rows.iter().enumerate() {
            for (j, &v) in want[i * rows.len()..(i + 1) * rows.len()]
                .iter()
                .enumerate()
            {
                close(
                    num(&row[j], "covariance"),
                    v,
                    1e-4,
                    &format!("covariance {i} {j}"),
                );
            }
        }
    };
    // normal: the scale by maximum likelihood, RSS / n
    tables_of(&format!(
        "{COSTS}{cd}GENLIN cost BY crew WITH size /MODEL crew size /OUTFILE MODEL='normal.json'."
    ));
    let m = read("normal.json");
    assert_eq!(m["format"], "statscraft-genlin-model");
    assert_eq!(m["dependent"], "cost");
    assert_eq!(m["distribution"], "Normal");
    assert_eq!(m["link"], "Identity");
    assert_eq!(m["factors"], serde_json::json!(["crew"]));
    assert_eq!(m["covariates"], serde_json::json!(["size"]));
    assert_eq!(m["intercept"], true);
    estimates(
        &m,
        "parameters",
        &[
            ("(Intercept)", Some(4.076533119597)),
            ("[crew=1]", Some(18.97974501378)),
            ("[crew=2]", None),
            ("size", Some(6.420053092918)),
        ],
    );
    close(num(&m["scale"], "scale"), 436.3418341934, 1e-8, "scale");
    covariance(
        &m,
        &[
            123.0981468623,
            -33.20389435458,
            -18.70199428039,
            -33.20389435458,
            58.35898613093,
            0.8185222960915,
            -18.70199428039,
            0.8185222960915,
            3.720555891325,
        ],
    );
    assert!(m.get("thresholds").is_none() && m.get("negative_binomial").is_none());
    // binary: PARAMETER has no covariance matrix; COVB writes its own file next to it
    tables_of(&format!(
        "{SEEDS}{cd}GENLIN sprout BY soil WITH moist /MODEL soil moist DISTRIBUTION=BINOMIAL \
         /OUTFILE COVB='binary.sav' PARAMETER='binary.json'."
    ));
    let m = read("binary.json");
    assert!(dir.join("binary.sav").exists());
    assert_eq!(m["reference"], "1");
    estimates(
        &m,
        "parameters",
        &[
            ("(Intercept)", Some(2.519208059186)),
            ("[soil=clay]", Some(-2.065757097307)),
            ("[soil=loam]", Some(-2.065757097307)),
            ("[soil=sand]", None),
            ("moist", Some(-0.4417206898691)),
        ],
    );
    assert_eq!(num(&m["scale"], "scale"), 1.0);
    assert!(m.get("covariance").is_none());
    // negative binomial with k by maximum likelihood and an offset
    tables_of(&format!(
        "{COUNTS}{cd}GENLIN repairs BY shop WITH temp \
         /MODEL shop temp DISTRIBUTION=NEGBIN(MLE) OFFSET=lnh /OUTFILE MODEL='negbin.json'."
    ));
    let m = read("negbin.json");
    assert_eq!(m["offset"], "lnh");
    estimates(
        &m,
        "parameters",
        &[
            ("(Intercept)", Some(-1.937813241144)),
            ("[shop=1]", Some(0.384782692899)),
            ("[shop=2]", Some(-0.510582998622)),
            ("[shop=3]", None),
            ("temp", Some(0.04184645186863)),
        ],
    );
    close(
        num(&m["negative_binomial"], "k"),
        0.2312033878845,
        1e-6,
        "k",
    );
    covariance(
        &m,
        &[
            9.314648625928e-02,
            -2.674176821561e-02,
            -1.498826402262e-02,
            -4.345155350442e-03,
            -2.674176821561e-02,
            4.931429277000e-02,
            2.622851633210e-02,
            2.924612227126e-05,
            -1.498826402262e-02,
            2.622851633210e-02,
            5.584280433418e-02,
            -7.341150022266e-04,
            -4.345155350442e-03,
            2.924612227126e-05,
            -7.341150022266e-04,
            2.823641462671e-04,
        ],
    );
    // ordinal: thresholds apart, no intercept, the covariance with the thresholds first
    tables_of(&format!(
        "{TASTES}{cd}GENLIN taste BY recipe WITH sugar /MODEL recipe sugar \
         DISTRIBUTION=MULTINOMIAL /OUTFILE MODEL='ordinal.json'."
    ));
    let m = read("ordinal.json");
    assert_eq!(m["intercept"], false);
    estimates(
        &m,
        "thresholds",
        &[
            ("[taste = 1]", Some(0.2560192889865)),
            ("[taste = 2]", Some(1.542832567656)),
            ("[taste = 3]", Some(2.259749194225)),
        ],
    );
    estimates(
        &m,
        "parameters",
        &[
            ("[recipe=1]", Some(0.892150290741)),
            ("[recipe=2]", Some(-0.1853427718116)),
            ("[recipe=3]", None),
            ("sugar", Some(0.3013772076239)),
        ],
    );
    covariance(
        &m,
        &[
            4.844135171025e-01,
            4.575921820160e-01,
            4.601612167875e-01,
            2.470368378322e-01,
            2.117530399016e-01,
            1.061109193731e-01,
            4.575921820160e-01,
            5.343381799398e-01,
            5.292592667762e-01,
            2.717647146505e-01,
            1.977114085105e-01,
            1.153647772979e-01,
            4.601612167875e-01,
            5.292592667762e-01,
            6.011726015387e-01,
            2.888584175713e-01,
            1.908618878984e-01,
            1.203503000947e-01,
            2.470368378322e-01,
            2.717647146505e-01,
            2.888584175713e-01,
            4.551916002873e-01,
            2.169277444302e-01,
            1.612423741203e-02,
            2.117530399016e-01,
            1.977114085105e-01,
            1.908618878984e-01,
            2.169277444302e-01,
            4.532721549901e-01,
            -8.640271523878e-03,
            1.061109193731e-01,
            1.153647772979e-01,
            1.203503000947e-01,
            1.612423741203e-02,
            -8.640271523878e-03,
            4.767394304033e-02,
        ],
    );
    // SPLIT FILE: no file, a warning
    let mut engine = Engine::default();
    run(
        &mut engine,
        &format!(
            "{COSTS}{cd}SORT CASES BY crew.\nSPLIT FILE BY crew.\n\
             GENLIN cost WITH size /MODEL size /OUTFILE PARAMETER='split.json'."
        ),
    );
    assert!(!dir.join("split.json").exists());
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("not written under SPLIT FILE")),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn initial_from_a_file_needs_an_est_record_and_a_value_for_every_parameter() {
    let model = "GENLIN cnt BY g WITH x /MODEL g x DISTRIBUTION=POISSON LINK=LOG \
                 /CRITERIA INITIAL=bad.";
    let file = |records: &str| {
        format!(
            "DATA LIST FREE /RowType_ (A8) VarName_ (A8) P1 P2 P3 P4 P5 P6.\nBEGIN DATA\n{records}\n\
             END DATA.\nDATASET NAME bad.\n{PROFILE_DATA}{model}"
        )
    };
    // no EST record
    let message = run_error(&file("COV a 1 2 3 4 5 6"));
    assert!(message.contains("no record with RowType_ EST"), "{message}");
    // the five parameters need five values: two are too few
    let message = run_error(&file("EST . 0.1 0.2 . . . ."));
    assert!(message.contains("INITIAL gives 2 values"), "{message}");
    // the normal distribution with the identity link ignores INITIAL, so its file is not read
    let mut engine = Engine::default();
    run(
        &mut engine,
        &format!(
            "{PROFILE_DATA}GENLIN cnt BY g WITH x /MODEL g x /CRITERIA INITIAL=nosuchfile.sav."
        ),
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("INITIAL is ignored"))
    );
}

// Under SPLIT FILE the file keeps the split variable in front of RowType_, the groups one after
// the other, and INITIAL from the file starts each group from its own EST record.
#[test]
fn outfile_and_initial_follow_the_split_groups() {
    let mut engine = Engine::default();
    let fit = |tail: &str| {
        format!(
            "{PROFILE_DATA}COMPUTE s = x > 1.2.\nSORT CASES BY s.\nSPLIT FILE BY s.\n\
             GENLIN cnt WITH x /MODEL x DISTRIBUTION=POISSON LINK=LOG {tail}"
        )
    };
    run(
        &mut engine,
        &format!("DATASET DECLARE est.\n{}", fit("/OUTFILE COVB=est.")),
    );
    run(&mut engine, "DATASET ACTIVATE est.");
    // per group: two COV records, then EST, SE, SIG, DF
    let split = values(&engine, "s");
    assert_eq!(split.len(), 12);
    assert_eq!(split[..6], [Some(0.0); 6]);
    assert_eq!(split[6..], [Some(1.0); 6]);
    let (p1, p2) = (values(&engine, "P1"), values(&engine, "P2"));
    let (est0, est1) = (
        (p1[2].unwrap(), p2[2].unwrap()),
        (p1[8].unwrap(), p2[8].unwrap()),
    );
    assert!(
        (est0.1 - est1.1).abs() > 1e-6,
        "the groups give different slopes"
    );
    // each group starts from its own estimates: the history of each begins there
    let tables = run(
        &mut engine,
        &fit("/CRITERIA INITIAL=est MAXITERATIONS=0 /PRINT SOLUTION HISTORY(1)."),
    );
    // one Iteration History table with the split variable in front: iteration 0 of each group
    let history = find(&tables, "Iteration History");
    let numbers = |row: &Vec<Cell>| -> Vec<f64> {
        row.iter()
            .filter_map(|c| match c {
                Cell::Number(n) => Some(*n),
                _ => None,
            })
            .collect()
    };
    let starts: Vec<Vec<f64>> = history
        .rows
        .iter()
        .filter(|row| row.iter().take(3).any(|c| *c == Cell::Text("0".into())))
        .map(numbers)
        .collect();
    assert_eq!(
        starts.len(),
        2,
        "{:?} {:?}",
        history.column_titles(),
        history.rows[0]
    );
    // the log likelihood comes first among the numbers, then intercept and slope
    for (start, est) in starts.iter().zip([est0, est1]) {
        let k = start.len();
        close(start[k - 2], est.0, 1e-12, "start intercept");
        close(start[k - 1], est.1, 1e-12, "start slope");
    }
}

fn near_cell(cell: &Cell, want: f64, tolerance: f64) {
    close(number(cell), want, tolerance, "cell");
}

const NEGBIN_DATA: &str = "DATA LIST FREE /c2 x g.
BEGIN DATA
3 1.83 1
5 1.87 2
2 0.57 3
0 1.66 1
4 1.28 2
1 1.04 3
4 1.47 1
4 0.27 2
1 1.31 3
1 1.41 1
4 0.92 2
1 1.44 3
2 1.87 1
4 0.51 2
6 0.92 3
0 1.88 1
14 1.96 2
0 0.23 3
8 0.95 1
3 1.12 2
5 1.81 3
1 0.28 1
4 1.98 2
2 1.89 3
2 0.16 1
3 1.03 2
4 0.78 3
3 1.81 1
0 0.89 2
10 1.67 3
END DATA.
";

// The scale (and an estimated k) is a parameter of its own, ln of it the one profiled: the values
// whose fit, the coefficients refitted with that value held, loses the chi-square quantile in
// twice the log likelihood. The limits were found in a general statistics package from the
// log likelihood at the coefficients of the fit (gamma and normal, whose coefficients do not
// depend on the scale) and by refitting a negative binomial model at each k.
#[test]
fn profile_intervals_of_the_scale_and_of_the_negative_binomial_k() {
    let lower = "95% Profile Likelihood Confidence Interval / Lower";
    let upper = "95% Profile Likelihood Confidence Interval / Upper";
    let pairs = [
        (
            format!(
                "{PROFILE_DATA}GENLIN yg BY g WITH x /MODEL g x DISTRIBUTION=GAMMA LINK=LOG /CRITERIA CITYPE=PROFILE /PRINT SOLUTION."
            ),
            "(Scale)",
            0.08135228556,
            0.22036696147,
        ),
        (
            format!(
                "{PROFILE_DATA}GENLIN yn BY g WITH x /MODEL g x DISTRIBUTION=NORMAL LINK=IDENTITY /CRITERIA CITYPE=PROFILE /PRINT SOLUTION."
            ),
            "(Scale)",
            0.1597261512,
            0.4426577126,
        ),
        (
            format!(
                "{NEGBIN_DATA}GENLIN c2 WITH x /MODEL x DISTRIBUTION=NEGBIN(MLE) LINK=LOG /CRITERIA CITYPE=PROFILE /PRINT SOLUTION."
            ),
            "(Negative binomial)",
            0.1340288485,
            0.9626646791,
        ),
    ];
    for (source, row, low, high) in pairs {
        let t = tables_of(&source);
        close(
            get(&t, "Parameter Estimates", row, lower),
            low,
            1e-6,
            &format!("{row} lower"),
        );
        close(
            get(&t, "Parameter Estimates", row, upper),
            high,
            1e-6,
            &format!("{row} upper"),
        );
    }
}

/// Twenty-four subjects of four waves: the generalized score statistics come from an own R
/// implementation of the Algorithms manual's steps for a normal response with the identity link
/// (the constrained equations solved on the reduced design, the scale from the Pearson moment,
/// ADJUSTCORR taking off the six parameters of the whole model,
/// the working correlation re-estimated at every iteration, T = s' M L' (L C L')^- L M s).
const SCORE_PANEL: &str = "DATA LIST FREE /subj time group x y.\n\
BEGIN DATA.\n\
1 1 1 -0.23 3.224 \n\
1 2 1 0.75 3.801 \n\
1 3 1 0.33 4.412 \n\
1 4 1 -1.12 4.317 \n\
2 1 1 -0.71 2.95 \n\
2 2 1 -0.73 4.256 \n\
2 3 1 -1.83 2.3 \n\
2 4 1 -0.41 3.409 \n\
3 1 1 0.03 4.201 \n\
3 2 1 0.91 6.334 \n\
3 3 1 1.63 6.264 \n\
3 4 1 0.06 6.777 \n\
4 1 1 1.85 2.239 \n\
4 2 1 0.08 2.889 \n\
4 3 1 1.42 3.096 \n\
4 4 1 1.46 4.583 \n\
5 1 1 0.06 4.074 \n\
5 2 1 -1.52 4.5 \n\
5 3 1 -0.05 4.292 \n\
5 4 1 -0.21 5 \n\
6 1 1 2.1 4.999 \n\
6 2 1 0.2 3.069 \n\
6 3 1 0.52 3.33 \n\
6 4 1 1.68 5.87 \n\
7 1 1 0.39 0.893 \n\
7 2 1 -1.28 -0.415 \n\
7 3 1 -0.58 2.137 \n\
7 4 1 1.77 2.34 \n\
8 1 1 -0.21 1.517 \n\
8 2 1 -0.35 2.522 \n\
8 3 1 0.59 3.201 \n\
8 4 1 1.01 2.817 \n\
9 1 1 -0.02 1.8 \n\
9 2 1 -0.9 2.772 \n\
9 3 1 0.91 4.413 \n\
9 4 1 1.16 4.912 \n\
10 1 1 -0.46 3.335 \n\
10 2 1 0.93 2.906 \n\
10 3 1 -2.1 2.702 \n\
10 4 1 -1.68 2.024 \n\
11 1 1 1.77 1.587 \n\
11 2 1 0.79 1.228 \n\
11 3 1 -0.48 0.752 \n\
11 4 1 1.93 1.307 \n\
12 1 1 -0.38 3.023 \n\
12 2 1 -1.59 3.578 \n\
12 3 1 0.21 5.741 \n\
12 4 1 -1.14 4.655 \n\
13 1 2 0.49 0.242 \n\
13 2 2 -1.75 0.619 \n\
13 3 2 0.5 3.275 \n\
13 4 2 0.09 1.311 \n\
14 1 2 0.19 1.888 \n\
14 2 2 0.83 1.188 \n\
14 3 2 -0.68 1.901 \n\
14 4 2 0.3 2.989 \n\
15 1 2 1.11 2.938 \n\
15 2 2 0.36 3.35 \n\
15 3 2 -0.27 3.395 \n\
15 4 2 -0.2 2.133 \n\
16 1 2 0.07 3.589 \n\
16 2 2 -0.87 2.956 \n\
16 3 2 -0.36 3.873 \n\
16 4 2 -1.14 3.622 \n\
17 1 2 -0.82 1.806 \n\
17 2 2 1.31 3.671 \n\
17 3 2 -0.26 3.246 \n\
17 4 2 0.61 4.115 \n\
18 1 2 0.31 3.313 \n\
18 2 2 0.05 3.912 \n\
18 3 2 1.13 4.766 \n\
18 4 2 -0.56 4.405 \n\
19 1 2 1.54 1.046 \n\
19 2 2 -0.06 1.247 \n\
19 3 2 0.02 1.832 \n\
19 4 2 -2.09 2.195 \n\
20 1 2 -0.81 0.813 \n\
20 2 2 -2.94 1.36 \n\
20 3 2 -0.02 2.461 \n\
20 4 2 -0.35 3.71 \n\
21 1 2 0.04 3.011 \n\
21 2 2 0.49 1.842 \n\
21 3 2 -0.66 3.166 \n\
21 4 2 1 3.962 \n\
22 1 2 1.07 2.398 \n\
22 2 2 0.76 2.803 \n\
22 3 2 -1.46 1.724 \n\
22 4 2 0.94 4.236 \n\
23 1 2 -1.87 -0.181 \n\
23 2 2 -0.25 0.973 \n\
23 3 2 -0.29 2.195 \n\
23 4 2 0.22 2.125 \n\
24 1 2 -1.36 2.138 \n\
24 2 2 -0.12 0.645 \n\
24 3 2 -0.45 1.263 \n\
24 4 2 0.1 0.867 \n\
END DATA.\n\
";

#[test]
fn generalized_score_tests_under_repeated() {
    for (corr, expected) in [
        (
            "INDEPENDENT",
            [
                ("group", 3.19291615, 1.0),
                ("x", 3.96402229, 1.0),
                ("time", 14.31412766, 3.0),
            ],
        ),
        (
            "EXCHANGEABLE",
            [
                ("group", 2.95464221, 1.0),
                ("x", 9.70599582, 1.0),
                ("time", 14.45305757, 3.0),
            ],
        ),
    ] {
        let t = tables_of(&format!(
            "{SCORE_PANEL}GENLIN y BY group time WITH x
  /MODEL group x time DISTRIBUTION=NORMAL LINK=IDENTITY
  /CRITERIA ANALYSISTYPE=3(LR)
  /REPEATED SUBJECT=subj WITHINSUBJECT=time CORRTYPE={corr} PCONVERGE=1E-12 MAXITERATIONS=200
  /PRINT SUMMARY."
        ));
        for (row, chi, df) in expected {
            let tests = "Tests of Model Effects";
            close(
                get(&t, tests, row, "Type III / Generalized Score Chi-Square"),
                chi,
                1e-6,
                &format!("{corr} {row}"),
            );
            close(get(&t, tests, row, "Type III / df"), df, 1e-12, row);
        }
    }
}

// Tweedie (1 < q < 2) against an independent R computation: Fisher scoring of the means, the
// scale by maximum likelihood from the density of Dunn and Smyth (mgcv's ldTweedie), the
// standard errors from the observed information, and the Lagrange statistic from the density's
// derivatives in ln(scale). Two of the 36 responses are 0.
const TWEEDIE_DATA: &str = "DATA LIST FREE /y g x.
BEGIN DATA.
0.611 1 0.55
0.17 2 0
2.288 3 1.02
0 1 0.03
1.148 2 0.13
0.648 3 1.91
0.899 1 0.17
4.756 2 0.58
2.019 3 1.76
1.159 1 0.25
1.143 2 0.35
0 3 0.88
2.081 1 1.81
8.465 2 1.7
1.716 3 1.47
3.161 1 1.15
7.296 2 0.96
1.247 3 0.66
0.366 1 0.32
2.466 2 0.96
0.465 3 0.41
5.572 1 1.36
1.37 2 0.73
2.655 3 0.7
0.594 1 0.12
4.955 2 0.97
0.509 3 0.8
1.709 1 0.03
4.083 2 0.25
0.448 3 0.8
0.02 1 1.01
4.197 2 0.66
0.262 3 0.82
0.782 1 0.4
10.117 2 1.63
0.428 3 1.28
END DATA.
";

#[test]
fn tweedie_default_and_log_links_with_the_scale_by_maximum_likelihood() {
    let t = tables_of(&format!(
        "{TWEEDIE_DATA}GENLIN y BY g WITH x /MODEL g x DISTRIBUTION=TWEEDIE(1.5)."
    ));
    for (row, b, se) in [
        ("(Intercept)", 1.2794217300, 0.1419137228),
        ("[g=1]", -0.2260615618, 0.1503268575),
        ("[g=2]", -0.5208117647, 0.1238533976),
        ("x", -0.2706272948, 0.0646160048),
    ] {
        close(get(&t, PE, row, B), b, 1e-6, row);
        close(get(&t, PE, row, SE), se, 1e-5, row);
    }
    close(get(&t, PE, "(Scale)", B), 0.7400269452, 1e-6, "scale");
    close(get(&t, PE, "(Scale)", SE), 0.1470308452, 1e-5, "scale se");
    close(
        get(&t, FIT, "Deviance", "Value"),
        30.8380299006,
        1e-6,
        "deviance",
    );
    close(
        get(&t, FIT, "Pearson Chi-Square", "Value"),
        24.6135018999,
        1e-6,
        "pearson",
    );
    close(
        get(&t, FIT, "Log Likelihood", "Value"),
        -56.7543615953,
        1e-6,
        "ll",
    );
    let t = tables_of(&format!(
        "{TWEEDIE_DATA}GENLIN y BY g WITH x /MODEL g x DISTRIBUTION=TWEEDIE(1.5) LINK=LOG."
    ));
    for (row, b, se) in [
        ("(Intercept)", -0.9751032527, 0.3462690126),
        ("[g=1]", 0.5750360513, 0.3433627522),
        ("[g=2]", 1.5408567215, 0.3034171506),
        ("x", 0.9575557018, 0.2283176016),
    ] {
        close(get(&t, PE, row, B), b, 1e-6, row);
        close(get(&t, PE, row, SE), se, 1e-5, row);
    }
    close(get(&t, PE, "(Scale)", B), 0.7352135589, 1e-6, "log scale");
    close(
        get(&t, PE, "(Scale)", SE),
        0.1462677981,
        1e-5,
        "log scale se",
    );
    close(
        get(&t, FIT, "Deviance", "Value"),
        30.5944818290,
        1e-6,
        "log deviance",
    );
    close(
        get(&t, FIT, "Log Likelihood", "Value"),
        -56.5892708321,
        1e-6,
        "log ll",
    );
}

#[test]
fn tweedie_lagrange_test_and_the_other_scale_methods() {
    let lm = "Lagrange Multiplier Test";
    let run = |criteria: &str| {
        tables_of(&format!(
            "{TWEEDIE_DATA}GENLIN y BY g WITH x /MODEL g x DISTRIBUTION=TWEEDIE(1.5) LINK=LOG {criteria} /PRINT LAGRANGE SOLUTION."
        ))
    };
    for (criteria, scale, statistic) in [
        ("/CRITERIA SCALE=0.3", 0.3, 20.2401999022),
        ("/CRITERIA SCALE=1", 1.0, 2.3630173195),
        ("/CRITERIA SCALE=DEVIANCE", 0.9560775572, 1.7289716313),
        ("/CRITERIA SCALE=PEARSON", 0.7708569693, 0.0566134039),
    ] {
        let t = run(criteria);
        close(get(&t, PE, "(Scale)", B), scale, 1e-6, criteria);
        close(
            get(&t, lm, "Scale parameter", "Lagrange Multiplier"),
            statistic,
            1e-4,
            criteria,
        );
    }
}

#[test]
fn tweedie_parameter_is_between_one_and_two_and_the_response_not_negative() {
    for q in ["1", "2", "0.5", "3"] {
        let message = run_error(&format!(
            "{TWEEDIE_DATA}GENLIN y BY g WITH x /MODEL g x DISTRIBUTION=TWEEDIE({q})."
        ));
        assert!(message.contains("above 1 and below 2"), "{q}: {message}");
    }
    // a negative response is not used, as the manual says
    let t = tables_of(&format!(
        "{TWEEDIE_DATA}COMPUTE y = y - 1.5 * (x > 1.5).\nGENLIN y BY g WITH x /MODEL g x DISTRIBUTION=TWEEDIE(1.5) LINK=LOG."
    ));
    assert!(get(&t, "Case Processing Summary", "Included", "N") < 36.0);
}

// REPEATED with the ordinal multinomial model and the INDEPENDENT working correlation: the
// estimating equations are the score equations of the plain ordinal model, so the estimates are its
// maximum likelihood estimates; the model-based covariance is the inverse of the expected
// information and the robust one sums the scores of each subject first. Expected numbers: our own
// Fisher scoring in R (it agrees with MASS::polr to 7E-6, the optimiser's tolerance) with the
// information and the sandwich taken from the analytic scores.
const ORDINAL_PANEL: &str = "DATA LIST FREE /id wave g x y.
BEGIN DATA.
1 1 1 0.6 4
1 2 1 2.8 1
1 3 1 0.5 4
1 4 1 2.5 3
2 1 0 0.5 1
2 2 0 1.6 1
2 3 0 1.5 2
3 1 1 0.9 3
3 2 1 1.7 4
4 1 0 1.5 4
4 2 0 2.5 4
4 3 0 0.6 1
4 4 0 2 3
5 1 1 1.5 1
5 2 1 0.5 2
5 3 1 0.3 3
6 1 0 1.9 4
6 2 0 2.5 2
7 1 1 0.7 1
7 2 1 0.1 3
7 3 1 1 4
8 1 0 2.8 4
8 2 0 1.7 2
8 3 0 1.6 4
8 4 0 1.6 2
9 1 1 2.8 4
9 2 1 1.6 4
10 1 0 1.6 3
10 2 0 0.7 4
10 3 0 2 4
11 1 1 2.9 1
11 2 1 1.9 3
11 3 1 0.3 1
11 4 1 0.8 3
12 1 0 1.4 3
12 2 0 0.1 4
13 1 1 1.5 3
13 2 1 0.5 2
13 3 1 2.5 4
14 1 0 2.5 1
14 2 0 0.1 1
14 3 0 0.1 4
15 1 1 2.1 2
15 2 1 1.6 4
15 3 1 1.6 2
16 1 0 1.8 1
16 2 0 0.4 1
16 3 0 2.1 3
16 4 0 0.1 2
17 1 1 1.7 2
17 2 1 2.4 1
18 1 0 0.9 4
18 2 0 1.1 4
18 3 0 2.6 3
19 1 1 1.6 1
19 2 1 0.6 3
19 3 1 1.1 4
20 1 0 0.7 4
20 2 0 0.4 2
20 3 0 2.2 4
20 4 0 0.2 3
21 1 1 2.6 3
21 2 1 0.9 3
22 1 0 0.1 1
22 2 0 0 1
22 3 0 1.2 1
22 4 0 1.5 1
23 1 1 1.1 2
23 2 1 1.5 2
23 3 1 2.1 3
23 4 1 0.8 1
24 1 0 0.3 2
24 2 0 1.3 1
END DATA.
";

#[test]
fn ordinal_shift_keeps_aliases_refits_and_robust_scores() {
    // Centered clm fits with x, g, both or neither. Sandwich meat sums the
    // outer products of case scores, or of their sums within each id.
    for shift in [0, -1000000, 1000000] {
        let model = format!(
            "{ORDINAL_PANEL}COMPUTE x = x + ({shift}).
COMPUTE duplicate = x.
GENLIN y BY g WITH x duplicate /MODEL x g duplicate OFFSET=0.25 DISTRIBUTION=MULTINOMIAL"
        );
        for (settings, se) in [
            ("/CRITERIA COVB=ROBUST", 0.270375206640069),
            (
                "/REPEATED SUBJECT=id WITHINSUBJECT=wave COVB=ROBUST",
                0.270547632222829,
            ),
        ] {
            let t = tables_of(&format!("{model} {settings} /PRINT SOLUTION."));
            assert_eq!(get(&t, PE, "duplicate", B), 0.0);
            assert_eq!(cell(&t, PE, "duplicate", SE), &Cell::Empty);
            close(get(&t, PE, "x", SE), se, 1e-8, settings);
            let cut = get(&t, PE, "Threshold [y = 1]", B) - f64::from(shift) * get(&t, PE, "x", B);
            close(cut, -0.692117033705687 - 0.25, 1e-8, "threshold");
        }
        let t = tables_of(&format!(
            "{model} /CRITERIA ANALYSISTYPE=ALL(LR) LCONVERGE=1E-12 /PRINT SUMMARY."
        ));
        let title = "Tests of Model Effects";
        for (effect, kind, expected) in [
            ("x", "I", 0.900203035915752),
            ("x", "III", 0.886142134126914),
            ("g", "I", 0.024289379133393),
            ("g", "III", 0.024289379133393),
        ] {
            let column = format!("Type {kind} / Likelihood Ratio Chi-Square");
            close(get(&t, title, effect, &column), expected, 1e-8, &column);
        }
    }
}

#[test]
fn ordinal_multinomial_with_repeated_and_independent_correlation() {
    let estimates = [
        (
            "Threshold [y = 1]",
            -0.6921170337,
            0.4133359322,
            0.4923539179,
        ),
        (
            "Threshold [y = 2]",
            0.1558771166,
            0.4720056466,
            0.4845681666,
        ),
        (
            "Threshold [y = 3]",
            1.1444600689,
            0.4817196313,
            0.5030348758,
        ),
        ("[g=0]", -0.0656621557, 0.4731600593, 0.4229510075),
        ("x", 0.2446729051, 0.2705476322, 0.2576479514),
    ];
    let source = |covb: &str| {
        format!(
            "{ORDINAL_PANEL}GENLIN y BY g WITH x /MODEL g x DISTRIBUTION=MULTINOMIAL
  /REPEATED SUBJECT=id WITHINSUBJECT=wave {covb}
  /PRINT MODELINFO CPS SOLUTION SUMMARY FIT."
        )
    };
    let robust = tables_of(&source("COVB=ROBUST"));
    let model = tables_of(&source("COVB=MODEL"));
    for (row, b, robust_se, model_se) in estimates {
        close(get(&robust, PE, row, B), b, 1e-7, row);
        close(get(&robust, PE, row, SE), robust_se, 1e-7, row);
        close(get(&model, PE, row, B), b, 1e-7, row);
        close(get(&model, PE, row, SE), model_se, 1e-7, row);
    }
    // the Wald tests of the effects use the covariance in force
    let wald = |tables: &[Table], effect: &str| {
        get(
            tables,
            "Tests of Model Effects",
            effect,
            "Type III / Wald Chi-Square",
        )
    };
    close(wald(&robust, "g"), 0.0192581302, 1e-6, "robust g");
    close(wald(&robust, "x"), 0.8178700078, 1e-6, "robust x");
    close(wald(&model, "g"), 0.0241018370, 1e-6, "model g");
    close(wald(&model, "x"), 0.9018169007, 1e-6, "model x");
    // the estimating equations have no likelihood: no omnibus test and no goodness of fit
    let titles: Vec<&str> = robust.iter().map(|t| t.title.as_str()).collect();
    assert!(!titles.contains(&"Omnibus Test") && !titles.contains(&"Goodness of Fit"));
    // the information about the data counts the 24 subjects
    let subjects = robust
        .iter()
        .flat_map(|t| &t.rows)
        .find(|r| matches!(&r[0], Cell::Text(t) if t == "Number of Subjects"))
        .expect("Number of Subjects");
    assert_eq!(number(&subjects[2]), 24.0);
    let plain = tables_of(&format!(
        "{ORDINAL_PANEL}GENLIN y BY g WITH x /MODEL g x DISTRIBUTION=MULTINOMIAL /PRINT SOLUTION."
    ));
    for (row, b, _, _) in estimates {
        close(get(&plain, PE, row, B), b, 1e-6, row);
    }
}

// A case left out for a missing response gives the results of a file without it: the rows of the
// subjects and of the fit are the same ones.
#[test]
fn ordinal_multinomial_with_repeated_leaves_out_cases_consistently() {
    let model = "GENLIN y BY g WITH x /MODEL g x DISTRIBUTION=MULTINOMIAL
  /REPEATED SUBJECT=id WITHINSUBJECT=wave /PRINT SOLUTION.";
    let missing = tables_of(&format!(
        "{ORDINAL_PANEL}IF (id = 3 AND wave = 2) y = $SYSMIS.\nIF (id = 8 AND wave = 1) x = $SYSMIS.\n{model}"
    ));
    let deleted = tables_of(&format!(
        "{ORDINAL_PANEL}SELECT IF NOT ((id = 3 AND wave = 2) OR (id = 8 AND wave = 1)).\n{model}"
    ));
    for row in [
        "Threshold [y = 1]",
        "Threshold [y = 2]",
        "Threshold [y = 3]",
        "[g=0]",
        "x",
    ] {
        for column in [B, SE] {
            close(
                get(&missing, PE, row, column),
                get(&deleted, PE, row, column),
                1e-9,
                row,
            );
        }
    }
}

#[test]
fn ordinal_multinomial_with_repeated_refuses_what_it_cannot_do() {
    let e = run_error(&format!(
        "{ORDINAL_PANEL}GENLIN y BY g /MODEL g DISTRIBUTION=MULTINOMIAL /REPEATED SUBJECT=id CORRTYPE=FIXED(0.2)."
    ));
    assert!(e.contains("does not allow CORRTYPE=FIXED"), "{e}");
    let e = run_error(&format!(
        "{ORDINAL_PANEL}GENLIN y BY g /MODEL g DISTRIBUTION=MULTINOMIAL /CRITERIA ANALYSISTYPE=3(LR) /REPEATED SUBJECT=id."
    ));
    assert!(e.contains("generalized score statistic"), "{e}");
}

// CRITERIA CHECKSEP: from iteration CHECKSEP on, the manual's separation rule stops the
// iterations. Expected numbers from lab/oracles/genlin-edges/oracle.R, scoring written out from
// the manual with the rule checked at every iteration (glm() with maxit gives the same iterates).
#[test]
fn separation_stops_the_iterations_from_checksep_on() {
    // g = 1 is always 0 (the event): quasi-complete separation, first met at iteration 15
    let quasi = |checksep: u32| {
        let mut engine = Engine::default();
        let t = run(
            &mut engine,
            &format!(
                "DATA LIST FREE / g ybin.\nBEGIN DATA\n1 0 1 0 2 0 2 1\nEND DATA.\n\
                 GENLIN ybin BY g /MODEL g DISTRIBUTION=BINOMIAL LINK=LOGIT\n\
                 /CRITERIA CHECKSEP={checksep} /PRINT SOLUTION."
            ),
        );
        (get(&t, PE, "[g=1]", B), engine.warnings().to_vec())
    };
    let (b, warnings) = quasi(5);
    close(b, 17.5660684863591, 1e-7, "B at iteration 15");
    assert!(
        warnings.len() == 1 && warnings[0].contains("quasi-complete separation"),
        "{warnings:?}"
    );
    let (b, _) = quasi(20);
    close(b, 22.5660685232924, 1e-7, "B at iteration 20");
    let (_, warnings) = quasi(0);
    assert!(
        !warnings.iter().any(|w| w.contains("separation")),
        "{warnings:?}"
    );
    // x below 2.5 always 0: complete separation, met at iteration 4 with CHECKSEP=3
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        "DATA LIST FREE / x ybin.\nBEGIN DATA\n1 0 2 0 3 1 4 1\nEND DATA.\n\
         GENLIN ybin WITH x /MODEL x DISTRIBUTION=BINOMIAL LINK=LOGIT\n\
         /CRITERIA CHECKSEP=3 /PRINT SOLUTION.",
    );
    close(
        get(&t, PE, "(Intercept)", B),
        23.1003932386834,
        1e-7,
        "intercept",
    );
    close(get(&t, PE, "x", B), -9.24015729547338, 1e-7, "slope");
    let warnings = engine.warnings();
    assert!(
        warnings.len() == 1 && warnings[0].contains("There is complete separation"),
        "{warnings:?}"
    );
}

#[test]
fn a_lagrange_test_without_information_is_empty() {
    // an exact fit with the scale fixed at 1: every residual is 0, so the information about the
    // scale, the sum of (y - mu)^2 / 2, is 0 and s^2 / information has no value
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        "DATA LIST FREE / x y.\nBEGIN DATA\n1 2 2 4 3 6 4 8\nEND DATA.\n\
         GENLIN y WITH x /MODEL x DISTRIBUTION=NORMAL LINK=IDENTITY\n\
         /CRITERIA SCALE=1 /PRINT LAGRANGE.",
    );
    let lm = "Lagrange Multiplier Test";
    assert_eq!(
        *cell(&t, lm, "Scale parameter", "Lagrange Multiplier"),
        Cell::Empty
    );
    assert_eq!(*cell(&t, lm, "Scale parameter", "Sig."), Cell::Empty);
    assert!(
        engine.warnings()[0].contains("Lagrange multiplier test cannot be computed"),
        "{:?}",
        engine.warnings()
    );
    // NEGBIN(0) with one case: the regression of the test has no residual variance
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        "DATA LIST FREE / y.\nBEGIN DATA\n3\nEND DATA.\n\
         GENLIN y /MODEL DISTRIBUTION=NEGBIN(0) LINK=LOG /PRINT LAGRANGE.",
    );
    let row = "Over- or under-dispersion";
    assert_eq!(*cell(&t, lm, row, SE), Cell::Empty);
    assert_eq!(*cell(&t, lm, row, "z"), Cell::Empty);
    assert!(
        engine.warnings()[0].contains("has no standard error"),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn goodness_of_fit_df_is_empty_below_zero() {
    // two cases, an intercept, a slope and k by maximum likelihood: N - p - 1 = -1
    let mut engine = Engine::default();
    let t = run(
        &mut engine,
        "DATA LIST FREE / x y.\nBEGIN DATA\n1 1 2 4\nEND DATA.\n\
         GENLIN y WITH x /MODEL x DISTRIBUTION=NEGBIN(MLE) LINK=LOG /PRINT FIT.",
    );
    for row in ["Deviance", "Scaled Deviance", "Pearson Chi-Square"] {
        assert_eq!(*cell(&t, FIT, row, "df"), Cell::Empty, "{row}");
    }
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("goodness of fit has no degrees of freedom")),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn the_units_of_a_predictor_do_not_move_the_separation_stop() {
    // the quasi-complete data of separation_stops_the_iterations_from_checksep_on with the
    // dummy of g = 1 as a covariate of 0.0001: the stop stays at iteration 15, the slope 10000
    // times larger (lab/oracles/genlin-edges/oracle.R)
    let t = tables_of(
        "DATA LIST FREE / d ybin.\nBEGIN DATA\n0.0001 0 0.0001 0 0 0 0 1\nEND DATA.\n\
         GENLIN ybin WITH d /MODEL d DISTRIBUTION=BINOMIAL LINK=LOGIT\n\
         /CRITERIA CHECKSEP=5 /PRINT SOLUTION.",
    );
    close(
        get(&t, PE, "d", B) * 1e-4,
        17.5660684863591,
        1e-7,
        "B at iteration 15",
    );
}

// Under SPLIT FILE one INITIAL list serves every group, so the manual wants it to fit each
// exactly: numbers past the parameters and the scale value are an error there, not ignored.
#[test]
fn initial_under_split_file_must_fit_exactly() {
    let split = format!("{COSTS}COMPUTE part = 1.\nSPLIT FILE BY part.\n");
    let model = "GENLIN cost BY crew WITH size /MODEL crew size DISTRIBUTION=GAMMA LINK=LOG";
    let message = run_error(&format!(
        "{split}{model} /CRITERIA INITIAL=3 0.4 0 0.1 0.01 7 8."
    ));
    assert!(
        message.contains("under SPLIT FILE the INITIAL list must fit every group exactly"),
        "{message}"
    );
    let t = tables_of(&format!("{split}{model} /CRITERIA INITIAL=3 0.4 0 0.1 5."));
    // under SPLIT FILE each row starts with its group
    close(
        get(&t, PE, "1 / (Scale)", B),
        0.226346730543,
        1e-6,
        "split, with the scale",
    );
}
