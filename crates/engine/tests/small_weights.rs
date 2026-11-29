//! Weights that add up to no more than the number of groups, or than 2, 1: the tests that need
//! W - k, W - 2 or W - 1 degrees of freedom have none and are left empty. Before, the degrees of
//! freedom came out negative, the statistics negative, and the significance 1.000.

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

fn run(syntax: &str) -> Vec<Table> {
    let (commands, errors) = parse(syntax);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables.extend(engine.execute(&command.command).expect("runs"));
    }
    tables
}

fn table<'t>(tables: &'t [Table], title: &str) -> &'t Table {
    tables
        .iter()
        .find(|t| t.title.starts_with(title))
        .unwrap_or_else(|| panic!("no table {title}"))
}

fn row<'t>(t: &'t Table, label: &str) -> &'t [Cell] {
    t.rows
        .iter()
        .find(|r| r.iter().any(|c| matches!(c, Cell::Text(s) if s == label)))
        .unwrap_or_else(|| panic!("no row {label} in {}: {:?}", t.title, t.rows))
}

fn numbers(cells: &[Cell]) -> usize {
    cells
        .iter()
        .filter(|c| matches!(c, Cell::Number(_)))
        .count()
}

// Two groups of two cases, every weight 0.3: W = 1.2, so the pooled t has 1.2 - 2 degrees of
// freedom, which is below 0. Levene's F, the pooled t, its df, significance, interval and the
// pooled Cohen's d are empty; the group means stay.
#[test]
fn t_test_with_weights_below_two_has_no_pooled_test() {
    let t = run(
        "DATA LIST FREE /y g w.\nBEGIN DATA\n1 1 .3\n2 1 .3\n3 2 .3\n5 2 .3\nEND DATA.\n\
         WEIGHT BY w.\nT-TEST GROUPS=g(1,2) /VARIABLES=y.",
    );
    let test = table(&t, "Independent Samples Test");
    let assumed = row(test, "Equal variances assumed");
    // F, Sig., t, df, Sig. (2-tailed), standard error and the interval are empty; the mean
    // difference (1.5 - 4 with equal weights) stays
    assert_eq!(numbers(assumed), 1, "{assumed:?}");
    assert!(
        assumed
            .iter()
            .any(|c| matches!(c, Cell::Number(d) if (d + 2.5).abs() < 1e-12)),
        "{assumed:?}"
    );
}

// Three groups of two cases, every weight 0.4: W = 2.4 is below the 3 groups, so Levene's
// statistic has W - k < 0 degrees of freedom. Its F, df2 and significance are empty (the
// group df1 = k - 1 = 2 stays).
#[test]
fn oneway_with_weights_below_the_groups_has_no_levene_test() {
    let t = run(
        "DATA LIST FREE /y g w.\nBEGIN DATA\n1 1 .4\n2 1 .4\n3 2 .4\n5 2 .4\n4 3 .4\n9 3 .4\nEND DATA.\n\
         WEIGHT BY w.\nONEWAY y BY g /STATISTICS=HOMOGENEITY.",
    );
    let levene = table(&t, "Test of Homogeneity of Variances");
    let based = row(levene, "Based on Mean");
    // only df1 is a number
    assert_eq!(numbers(based), 1, "{based:?}");
    assert!(
        matches!(based.iter().find(|c| matches!(c, Cell::Number(_))), Some(Cell::Number(d)) if *d == 2.0)
    );
}

// Three cases of weight 0.2: W = 0.6, below 1, so the covariance (cross-products over W - 1)
// and the significance (W - 2 degrees of freedom) are empty; the cross-product sum stays.
#[test]
fn correlations_with_weights_below_one_have_no_covariance_or_significance() {
    let t = run(
        "DATA LIST FREE /x y w.\nBEGIN DATA\n1 2 .2\n2 1 .2\n3 5 .2\nEND DATA.\nWEIGHT BY w.\n\
         CORRELATIONS /VARIABLES=x y /STATISTICS=XPROD.",
    );
    let t = table(&t, "Correlations");
    assert_eq!(numbers(row(t, "Covariance")), 0, "{:?}", t.rows);
    assert_eq!(numbers(row(t, "Sig. (2-tailed)")), 0, "{:?}", t.rows);
    assert!(numbers(row(t, "Sum of Squares and Cross-products")) > 0);
}

// Four cells of weight 0.2: W = 0.8, so N - 1 is negative and the linear-by-linear chi-square
// is empty; at W = 2 (weights 0.5) the Pearson and Spearman T have W - 2 = 0 degrees of
// freedom and are empty.
#[test]
fn crosstabs_with_small_weights_leave_the_correlation_tests_empty() {
    let cells = |w: &str| {
        format!(
            "DATA LIST FREE /r c w.\nBEGIN DATA\n1 1 {w}\n1 2 {w}\n2 1 {w}\n2 2 {w}\nEND DATA.\nWEIGHT BY w.\n\
             CROSSTABS r BY c /STATISTICS=CHISQ CORR."
        )
    };
    let t = run(&cells(".2"));
    let chi = table(&t, "Chi-Square Tests");
    let linear = row(chi, "Linear-by-Linear Association");
    assert_eq!(numbers(linear), 1, "{linear:?}");
    let t = run(&cells(".5"));
    let symmetric = table(&t, "Symmetric Measures");
    let pearson = row(symmetric, "Pearson's R");
    let n = pearson.len();
    assert!(matches!(pearson[n - 1], Cell::Empty), "{pearson:?}");
    assert!(matches!(pearson[n - 2], Cell::Empty), "{pearson:?}");
}

// One case in the first group: its adjusted degrees of freedom would need that group's W - 1,
// which is 0, so the median-adjusted test is empty; the others (W = 5 above 2 groups) stay.
#[test]
fn examine_spread_level_with_a_group_of_one_has_no_adjusted_df() {
    let t = run(
        "DATA LIST FREE /y g.\nBEGIN DATA\n10 1\n1 2\n2 2\n3 2\n4 2\nEND DATA.\n\
         EXAMINE y BY g /PLOT=SPREADLEVEL(1).",
    );
    let levene = table(&t, "Test of Homogeneity of Variance");
    let adjusted = row(levene, "Based on Median and with adjusted df");
    // the statistic and df1 are numbers; df2 and the significance are empty
    assert_eq!(numbers(adjusted), 2, "{adjusted:?}");
    assert!(matches!(adjusted[4], Cell::Empty) && matches!(adjusted[5], Cell::Empty));
    let based = row(levene, "Based on Mean");
    assert_eq!(numbers(based), 4, "{based:?}");
}
