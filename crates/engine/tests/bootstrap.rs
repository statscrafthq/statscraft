//! BOOTSTRAP on invented data.
//!
//! The expected bias, standard errors and intervals come from R's boot package run as a black
//! box on the same twelve cases and the same 99 resamples: the indices were made outside
//! Statscraft from the congruential generator that SET SEED=4242 starts (u = seed / 2^31, pick
//! floor(u * 12)), passed to R, and boot's replicate values replaced by the statistic on those
//! indices. Bias is mean(t*) - t0, the standard error sd(t*), the percentile interval
//! boot.ci(type = "perc"). For BCa the acceleration comes from empinf(type = "jack") and the
//! bias correction is the one the manual gives, qnorm(#(t* <= t0) / (B + 1)); the adjusted
//! tails are read off by boot.ci's percentile interpolation. (boot.ci's own BCa counts t* < t0
//! over B and so differs slightly: 4.45277 to 5.79621 for the mean.)

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

const DATA: &str = "DATA LIST FREE /x y g a b.
BEGIN DATA.
4.2 2.1 1 1 1
5.1 2.9 2 2 1
3.8 1.7 1 1 0
6.0 3.4 2 3 0
5.5 2.6 1 2 1
4.9 2.2 2 1 0
7.2 4.1 1 3 1
3.1 1.5 2 1 1
5.8 3.3 1 2 0
4.4 2.0 2 2 0
6.6 3.9 1 3 1
5.0 2.8 2 3 0
END DATA.
";

fn run(engine: &mut Engine, source: &str) -> Vec<Table> {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut tables = Vec::new();
    for command in &commands {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error}", command.first_line),
        }
    }
    tables
}

fn number(cell: &Cell) -> f64 {
    match cell {
        Cell::Number(n) => *n,
        other => panic!("not a number: {other:?}"),
    }
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-10, "got {got}, want {want}");
}

fn table<'a>(tables: &'a [Table], title: &str) -> &'a Table {
    tables
        .iter()
        .find(|t| t.title == title)
        .unwrap_or_else(|| panic!("no table {title}"))
}

/// The four numbers right of column `col` in row `row`: bias, error, lower, upper.
fn after(t: &Table, row: usize, col: usize) -> Vec<f64> {
    t.rows[row][col + 1..col + 5].iter().map(number).collect()
}

#[test]
fn a_mean_matches_boot_in_r() {
    let mut engine = Engine::default();
    let source = format!(
        "{DATA}SET SEED=4242.
BOOTSTRAP /CRITERIA NSAMPLES=99.
DESCRIPTIVES x /STATISTICS=MEAN."
    );
    let tables = run(&mut engine, &source);
    let t = table(&tables, "Descriptive Statistics");
    let mean = t.columns.iter().position(|c| c == "Statistic").unwrap();
    assert_eq!(t.column_groups[mean], ["Mean"]);
    assert_eq!(
        t.columns[mean + 1..mean + 5],
        ["Bias", "Std. Error", "Lower", "Upper"]
    );
    assert_eq!(
        t.column_groups[mean + 3],
        ["Mean", "Bootstrap", "95% Confidence Interval"]
    );
    close(number(&t.rows[0][mean]), 5.13333333333333);
    let b = after(t, 0, mean);
    close(b[0], 0.01540404040404);
    close(b[1], 0.32013709603171);
    close(b[2], 4.45903749164733);
    close(b[3], 5.81836877923435);
    // the next procedure runs without resampling
    let tables = run(&mut engine, "DESCRIPTIVES x /STATISTICS=MEAN.");
    let t = table(&tables, "Descriptive Statistics");
    assert!(!t.columns.iter().any(|c| c == "Bias"));
}

#[test]
fn a_mean_bca_matches_boot_in_r() {
    let mut engine = Engine::default();
    let source = format!(
        "{DATA}SET SEED=4242.
BOOTSTRAP /CRITERIA CITYPE=BCA NSAMPLES=99.
DESCRIPTIVES x /STATISTICS=MEAN."
    );
    let tables = run(&mut engine, &source);
    let t = table(&tables, "Descriptive Statistics");
    let mean = t.columns.iter().position(|c| c == "Statistic").unwrap();
    assert_eq!(
        t.column_groups[mean + 3],
        ["Mean", "Bootstrap", "BCa 95% Confidence Interval"]
    );
    let b = after(t, 0, mean);
    close(b[0], 0.01540404040404);
    close(b[1], 0.32013709603171);
    close(b[2], 4.4504431455868);
    close(b[3], 5.79166666666667);
}

/// The Pearson row of x with y and its four bootstrap rows below it.
fn correlation(bca: bool) -> Vec<f64> {
    let mut engine = Engine::default();
    let citype = if bca { "BCA" } else { "PERCENTILE" };
    let source = format!(
        "{DATA}SET SEED=4242.
BOOTSTRAP /CRITERIA CITYPE={citype} NSAMPLES=99.
CORRELATIONS x y."
    );
    let tables = run(&mut engine, &source);
    let t = table(&tables, "Correlations");
    let labels: Vec<String> = (0..t.rows.len())
        .map(|r| statscraft_engine::cell_text(t, r, t.row_headers - 1))
        .collect();
    let pearson = labels
        .iter()
        .position(|l| l == "Pearson Correlation")
        .unwrap();
    assert_eq!(labels[pearson + 1], "Bootstrap Bias");
    assert!(labels[pearson + 4].ends_with("Upper"));
    let y = t.columns.iter().position(|c| c == "y").unwrap();
    (pearson..pearson + 5)
        .map(|r| number(&t.rows[r][y]))
        .collect()
}

#[test]
fn a_correlation_matches_boot_in_r() {
    let r = correlation(false);
    close(r[0], 0.96909800177698);
    close(r[1], -0.00434244618694);
    close(r[2], 0.02417617086953);
    close(r[3], 0.88655427924151);
    close(r[4], 0.99359853213688);
    let r = correlation(true);
    close(r[3], 0.8686735715517);
    close(r[4], 0.98904493825694);
}

#[test]
fn the_same_seed_gives_the_same_results() {
    let source = format!(
        "{DATA}SET SEED=77.
BOOTSTRAP /CRITERIA NSAMPLES=50.
MEANS x BY g."
    );
    let first = run(&mut Engine::default(), &source);
    let second = run(&mut Engine::default(), &source);
    let rows = |tables: &[Table]| {
        tables
            .iter()
            .find(|t| t.title.starts_with("Report"))
            .unwrap()
            .rows
            .clone()
    };
    assert_eq!(rows(&first), rows(&second));
    // the MEANS report has its bootstrap columns
    let report = first
        .iter()
        .find(|t| t.title.starts_with("Report"))
        .unwrap();
    assert!(report.columns.iter().any(|c| c == "Bias"));
}

#[test]
fn stratified_resamples_keep_the_strata() {
    // within each stratum of g the mean of a constant-per-stratum variable never moves
    let mut engine = Engine::default();
    let source = format!(
        "{DATA}COMPUTE s = g * 10.
SET SEED=5.
BOOTSTRAP /SAMPLING METHOD=STRATIFIED(STRATA=g) /CRITERIA NSAMPLES=40.
DESCRIPTIVES s /STATISTICS=MEAN STDDEV."
    );
    let tables = run(&mut engine, &source);
    let t = table(&tables, "Descriptive Statistics");
    let mean = t.columns.iter().position(|c| c == "Statistic").unwrap();
    // six cases of 10 and six of 20 in every resample: the mean stays 15
    let b = after(t, 0, mean);
    close(b[0], 0.0);
    close(b[1], 0.0);
    close(b[2], 15.0);
    close(b[3], 15.0);
}

#[test]
fn missing_values_of_the_named_variables_set_the_cases() {
    let mut engine = Engine::default();
    let source = format!(
        "{DATA}COMPUTE z = x.
IF (g = 2) z = $SYSMIS.
SET SEED=3.
BOOTSTRAP /VARIABLES INPUT=z /CRITERIA NSAMPLES=20.
DESCRIPTIVES x /STATISTICS=MEAN."
    );
    let tables = run(&mut engine, &source);
    let t = table(&tables, "Descriptive Statistics");
    let n = t.columns.iter().position(|c| c == "N").unwrap();
    // only the six cases of g = 1 take part, the original run included
    close(number(&t.rows[0][n]), 6.0);
}

#[test]
fn other_procedures_warn_and_run_as_usual() {
    let mut engine = Engine::default();
    let tables = run(
        &mut engine,
        &format!("{DATA}BOOTSTRAP.\nNPAR TESTS /M-W=x BY g(1 2)."),
    );
    assert!(!tables.is_empty());
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("BOOTSTRAP is not applied to NPARTESTS")),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn split_groups_and_weights_are_resampled_too() {
    let mut engine = Engine::default();
    let source = format!(
        "{DATA}COMPUTE w = 2.
WEIGHT BY w.
SORT CASES BY g.
SPLIT FILE LAYERED BY g.
SET SEED=9.
BOOTSTRAP /CRITERIA CITYPE=BCA NSAMPLES=30.
DESCRIPTIVES x /STATISTICS=MEAN."
    );
    let tables = run(&mut engine, &source);
    let t = table(&tables, "Descriptive Statistics");
    let n = t.columns.iter().position(|c| c == "N").unwrap();
    let mean = t.columns.iter().position(|c| c == "Statistic").unwrap();
    let rows: Vec<&Vec<Cell>> = t
        .rows
        .iter()
        .filter(|r| matches!(r[mean + 2], Cell::Number(_)))
        .collect();
    // one row per group, each with its weighted count and a positive standard error
    assert_eq!(rows.len(), 2);
    for row in rows {
        close(number(&row[n]), 12.0);
        assert!(number(&row[mean + 2]) > 0.0);
    }
}

#[test]
fn t_test_frequencies_and_regression_get_bootstrap_results() {
    let mut engine = Engine::default();
    let source = format!(
        "{DATA}SET SEED=11.
BOOTSTRAP /CRITERIA NSAMPLES=30.
T-TEST GROUPS=g(1 2) /VARIABLES=x.
BOOTSTRAP /CRITERIA NSAMPLES=30.
FREQUENCIES x /FORMAT=NOTABLE /STATISTICS=MEAN MEDIAN.
BOOTSTRAP /CRITERIA NSAMPLES=30.
REGRESSION /DEPENDENT=y /METHOD=ENTER x."
    );
    let tables = run(&mut engine, &source);
    let has_columns = |title: &str| {
        let t = tables.iter().find(|t| t.title.starts_with(title)).unwrap();
        t.columns.iter().any(|c| c == "Bias")
    };
    assert!(has_columns("Group Statistics"));
    assert!(has_columns("Independent Samples Test"));
    assert!(has_columns("Coefficients"));
    let stats = table(&tables, "Statistics");
    let labels: Vec<String> = (0..stats.rows.len())
        .map(|r| statscraft_engine::cell_text(stats, r, stats.row_headers - 1))
        .collect();
    assert_eq!(labels.iter().filter(|l| *l == "Bootstrap Bias").count(), 2);
}

// The procedures below are checked the same way, against boot in R on the resample indices of
// SET SEED=4242 (SET SEED=2 for LOGISTIC REGRESSION, whose 99 resamples then never separate b
// by x completely). The statistics in R: Cramer's V from chisq.test, tau-b from cor(method =
// "kendall"), the median and 25th percentile from quantile(type = 6), the contrast as the
// difference of two group means, Spearman's rho from cor(method = "spearman"), the partial
// correlation from the residuals of x and y on a, the slope of y from lm(x ~ factor(a) + y) and
// the logit slope from glm(binomial) with epsilon 1e-14. Resamples where the statistic has no
// value (a group missing for the contrast: 2 of 99) are left out, as Statscraft leaves them out.

/// The row whose labels include `label`.
fn row_with(t: &Table, label: &str) -> usize {
    (0..t.rows.len())
        .find(|&r| (0..t.row_headers).any(|h| statscraft_engine::cell_text(t, r, h) == label))
        .unwrap_or_else(|| panic!("no row {label} in {}", t.title))
}

fn column(t: &Table, title: &str) -> usize {
    let titles = t.column_titles();
    titles
        .iter()
        .position(|c| c == title)
        .unwrap_or_else(|| panic!("no column {title} in {titles:?}"))
}

/// The column exists and holds at least one finite number above 0 (an error that is empty or
/// zero everywhere is no bootstrap error).
fn positive_errors(t: &Table, title: &str) {
    let c = column(t, title);
    assert!(
        t.rows
            .iter()
            .any(|r| matches!(r[c], Cell::Number(n) if n.is_finite() && n > 0.0)),
        "{title}: no positive number in {:?}",
        t.rows.iter().map(|r| &r[c]).collect::<Vec<_>>()
    );
}

/// The statistic and its four bootstrap numbers below it.
fn below(t: &Table, row: usize, col: usize) -> Vec<f64> {
    (row..row + 5).map(|r| number(&t.rows[r][col])).collect()
}

/// The statistic and its four bootstrap numbers right of it.
fn beside(t: &Table, row: usize, col: usize) -> Vec<f64> {
    t.rows[row][col..col + 5].iter().map(number).collect()
}

fn all_close(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len());
    for (g, w) in got.iter().zip(want) {
        close(*g, *w);
    }
}

fn first<'a>(tables: &'a [Table], title: &str) -> &'a Table {
    tables
        .iter()
        .find(|t| t.title.starts_with(title))
        .unwrap_or_else(|| panic!("no table {title}"))
}

fn resampled(seed: u32, procedure: &str) -> Vec<Table> {
    let source = format!("{DATA}SET SEED={seed}.\nBOOTSTRAP /CRITERIA NSAMPLES=99.\n{procedure}\n");
    run(&mut Engine::default(), &source)
}

#[test]
fn crosstabs_measures_match_boot_in_r() {
    let tables = resampled(4242, "CROSSTABS a BY g /STATISTICS=PHI BTAU.");
    let t = first(&tables, "Symmetric Measures");
    let value = column(t, "Value / Statistic");
    let v = beside(t, row_with(t, "Cramer's V"), value);
    all_close(
        &v,
        &[
            0.0,
            0.39566349821404,
            0.17770814818985,
            0.040990209213697,
            0.70600970226352,
        ],
    );
    let tau = beside(t, row_with(t, "Kendall's tau-b"), value);
    all_close(
        &tau,
        &[
            0.0,
            -0.017481199668265,
            0.26799116084784,
            -0.51420849741028,
            0.44078834514466,
        ],
    );
    // the count of cases is not resampled
    let n = row_with(t, "N of Valid Cases");
    assert_eq!(t.rows[n][value + 1], Cell::Empty);
}

#[test]
fn examine_statistics_and_percentiles_match_boot_in_r() {
    let tables = resampled(4242, "EXAMINE x /PERCENTILES(25) /MESTIMATORS /PLOT=NONE.");
    let t = first(&tables, "Descriptives");
    let statistic = column(t, "Statistic");
    let median = beside(t, row_with(t, "Median"), statistic);
    all_close(
        &median,
        &[
            5.05,
            0.094444444444445,
            0.38794913989773,
            4.254224949884,
            5.945775050116,
        ],
    );
    // the bounds of the parametric interval are not bootstrapped
    let bound = row_with(t, "Lower Bound");
    assert_eq!(t.rows[bound][statistic + 1], Cell::Empty);
    let t = first(&tables, "Percentiles");
    let p25 = below(t, 0, column(t, "Percentiles / 25"));
    all_close(
        &p25,
        &[4.25, -0.0065656565656562, 0.49299410439858, 3.275, 5.1],
    );
    let m = first(&tables, "M-Estimators");
    assert!(m.columns.iter().any(|c| c == "Bias"));
}

#[test]
fn oneway_contrast_and_comparisons_match_boot_in_r() {
    let tables = resampled(
        4242,
        "ONEWAY x BY a /STATISTICS=DESCRIPTIVES /CONTRAST=1 -1 0 /POSTHOC=TUKEY.",
    );
    let want = [
        -1.2,
        -0.071849533627884,
        0.49655817018301,
        -2.275,
        -0.25743700483525,
    ];
    let t = first(&tables, "Contrast Tests");
    all_close(
        &beside(t, 0, column(t, "Value of Contrast / Statistic")),
        &want,
    );
    // the Tukey mean difference of groups 1 and 2 is the same difference of means
    let t = first(&tables, "Multiple Comparisons");
    let difference = column(t, "Mean Difference (I-J) / Statistic");
    all_close(&beside(t, 0, difference), &want);
    let t = first(&tables, "Descriptives");
    column(t, "Std. Deviation / Bootstrap / Bias");
}

#[test]
fn rank_and_partial_correlations_match_boot_in_r() {
    let tables = resampled(4242, "NONPAR CORR x y.");
    let t = first(&tables, "Correlations");
    let rho = below(t, row_with(t, "Correlation Coefficient"), column(t, "y"));
    all_close(
        &rho,
        &[
            0.97202797202797,
            -0.019205020663176,
            0.056514858503875,
            0.80581192430256,
            1.0,
        ],
    );
    let tables = resampled(4242, "PARTIAL CORR x y BY a.");
    let t = first(&tables, "Correlations");
    let r = below(t, row_with(t, "Correlation"), column(t, "y"));
    all_close(
        &r,
        &[
            0.91393245596685,
            -0.022924765161036,
            0.075775453035394,
            0.61529205779465,
            0.97614761085916,
        ],
    );
}

#[test]
fn unianova_coefficients_match_boot_in_r() {
    let tables = resampled(
        4242,
        "UNIANOVA x BY a WITH y /PRINT=PARAMETER /EMMEANS=TABLES(a) COMPARE /POSTHOC=a(TUKEY).",
    );
    let t = first(&tables, "Parameter Estimates");
    let b = column(t, "B / Statistic");
    let slope = beside(t, row_with(t, "y"), b);
    all_close(
        &slope,
        &[
            1.4301675977654,
            0.0014376206094149,
            0.26909115670735,
            0.86822227640699,
            1.9329494316462,
        ],
    );
    // the redundant parameter is fixed at zero and is not resampled
    let redundant = row_with(t, "[a=3] (redundant)");
    assert_eq!(t.rows[redundant][b + 1], Cell::Empty);
    for title in [
        "Estimated Marginal Means",
        "Pairwise Comparisons",
        "Multiple Comparisons",
    ] {
        assert!(first(&tables, title).columns.iter().any(|c| c == "Bias"));
    }
}

#[test]
fn logistic_regression_coefficients_match_boot_in_r() {
    let tables = resampled(
        2,
        "LOGISTIC REGRESSION b WITH x /CRITERIA BCON(1E-12) ITERATE(100).",
    );
    let t = tables
        .iter()
        .rfind(|t| t.title.starts_with("Variables in the Equation"))
        .unwrap();
    let slope = beside(t, row_with(t, "x"), column(t, "B / Statistic"));
    all_close(
        &slope,
        &[
            0.24106868619727,
            0.14055873434394,
            0.75691594987641,
            -1.223236392246,
            1.9979299540908,
        ],
    );
}

#[test]
fn nomreg_and_plum_estimates_get_bootstrap_results() {
    let tables = resampled(7, "NOMREG a WITH x /PRINT=PARAMETER.");
    positive_errors(
        first(&tables, "Parameter Estimates"),
        "B / Bootstrap / Std. Error",
    );
    let tables = resampled(7, "PLUM a WITH x.");
    positive_errors(
        first(&tables, "Parameter Estimates"),
        "Estimate / Bootstrap / Std. Error",
    );
}

// RESIDUAL and WILD resampling rebuild the target from its predicted values and residuals and
// keep the inputs: the bootstrap error of the slope of y on x is then known in closed form (the
// residuals are those of the least squares fit, computed in R): the root of the mean squared
// residual over the sum of squares of x for drawn residuals, and the root of the sum of squares
// of (x - mean) times the residual over the same sum for the wild sign changes.
fn slope_error(sampling: &str, samples: u32) -> f64 {
    let t = run(
        &mut Engine::default(),
        &format!(
            "{DATA}REGRESSION /DEPENDENT=y /METHOD=ENTER x /SAVE=PRED(p) RESID(e).
SET SEED=19.
BOOTSTRAP /SAMPLING METHOD={sampling} /VARIABLES TARGET=y /CRITERIA NSAMPLES={samples}.
REGRESSION /DEPENDENT=y /METHOD=ENTER x."
        ),
    );
    let coefficients = t.iter().rfind(|t| t.title == "Coefficients").unwrap();
    let c = (0..coefficients.columns.len())
        .find(|&c| {
            coefficients.columns[c] == "Std. Error"
                && coefficients.column_groups[c]
                    .last()
                    .is_some_and(|g| g == "Bootstrap")
        })
        .expect("bootstrap columns");
    number(&coefficients.rows[1][c])
}

#[test]
fn residual_resampling_gives_the_residual_bootstrap_error_of_a_slope() {
    let se = slope_error("RESIDUAL(RESIDUALS=e)", 800);
    assert!((se / 0.0512612941 - 1.0).abs() < 0.12, "{se}");
}

#[test]
fn wild_resampling_gives_the_wild_bootstrap_error_of_a_slope() {
    let se = slope_error("WILD(RESIDUALS=e)", 800);
    assert!((se / 0.0376651792 - 1.0).abs() < 0.12, "{se}");
}

#[test]
fn predicted_values_do_the_same_as_the_residuals_they_leave() {
    let by_residual = slope_error("RESIDUAL(RESIDUALS=e)", 60);
    let by_predicted = slope_error("RESIDUAL(PREDICTED=p)", 60);
    assert!(
        (by_residual - by_predicted).abs() < 1e-12,
        "{by_residual} {by_predicted}"
    );
}

#[test]
fn a_target_with_no_residual_does_not_move() {
    let t = run(
        &mut Engine::default(),
        &format!(
            "{DATA}REGRESSION /DEPENDENT=y /METHOD=ENTER x /SAVE=PRED(p).
COMPUTE none = 0.
COMPUTE y2 = p.
BOOTSTRAP /SAMPLING METHOD=WILD(RESIDUALS=none) /VARIABLES TARGET=y2 /CRITERIA NSAMPLES=20.
REGRESSION /DEPENDENT=y2 /METHOD=ENTER x."
        ),
    );
    let coefficients = t.iter().rfind(|t| t.title == "Coefficients").unwrap();
    let c = (0..coefficients.columns.len())
        .find(|&c| {
            coefficients.columns[c] == "Std. Error"
                && coefficients.column_groups[c]
                    .last()
                    .is_some_and(|g| g == "Bootstrap")
        })
        .unwrap();
    assert!(number(&coefficients.rows[1][c]) < 1e-9);
    assert!(number(&coefficients.rows[1][c - 1]).abs() < 1e-9);
    let caption = coefficients.caption.clone().unwrap();
    assert!(caption.contains("wild resamples"), "{caption}");
}

#[test]
fn residual_resampling_needs_one_variable_for_each_target() {
    let (_, errors) = parse("BOOTSTRAP /SAMPLING METHOD=RESIDUAL(RESIDUALS=e).");
    assert!(
        errors[0].message.contains("needs the target variables"),
        "{errors:?}"
    );
    let mut engine = Engine::default();
    let _ = run(
        &mut engine,
        &format!(
            "{DATA}COMPUTE e = 0.\nBOOTSTRAP /SAMPLING METHOD=WILD(RESIDUALS=e) /VARIABLES TARGET=x y."
        ),
    );
    let (commands, _) = parse("MEANS x BY g.");
    let error = engine.execute(&commands[0].command).unwrap_err();
    assert!(
        error.0.contains("one for each of the 2 TARGET variables"),
        "{}",
        error.0
    );
}

// Twelve cases of weight 1E9 are a population of 1.2E10. Drawing that many cases one by one is
// out of the question; a resample is one multinomial draw. By hand: the mean of a resample of N
// draws has variance sigma2 / N, with sigma2 = sum((x - 5.13333)^2) / 12 = 1.262222 (the population
// variance, every weight being equal), so the standard error of the mean is
// sqrt(sigma2 / 1.2E10) = 1.026e-05. The standard error of 1000 resamples is within 12 percent of it
// (five standard errors of a standard deviation).
#[test]
fn weights_in_the_billions_are_resampled_without_copying_cases() {
    let mut engine = Engine::default();
    let source = format!(
        "{DATA}COMPUTE w = 1E9.\nWEIGHT BY w.\nSET SEED=3.\nBOOTSTRAP /CRITERIA NSAMPLES=1000.\nDESCRIPTIVES x /STATISTICS=MEAN."
    );
    let tables = run(&mut engine, &source);
    let t = table(&tables, "Descriptive Statistics");
    let statistic = t.columns.iter().position(|c| c == "Statistic").unwrap();
    let error = number(&t.rows[0][statistic + 2]);
    let expected = 1.0255982897079402e-05;
    assert!(
        (error / expected - 1.0).abs() < 0.12,
        "{error} for {expected}"
    );
}
