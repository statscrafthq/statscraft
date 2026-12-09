//! Results that cannot be computed stay empty, with a warning that says why:
//! - a Kaplan-Meier group of one case has no standard error or interval for its mean and median;
//! - a negative Yates-Grundy variance (UNEQUAL_WOR) leaves the standard error, interval, test and
//!   design effect of an odds ratio, a relative risk and every model parameter empty;
//! - a parameter variance that the sandwich turns negative while the score variances are not is
//!   empty too, with the same warning;
//! - a design with one sampling unit in every stratum warns that nothing can be estimated.
//!
//! The expected numbers are those of lab/oracles/wave1-audit/cs_check.R (R: OR 4/3 with a
//! Yates-Grundy variance of -0.395062; OLS 10 and 3.666667 with negative score and parameter
//! variances), on the same invented data.

use crate::common::find_table as table;
use crate::common::near;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

/// The tables and the warnings of every command.
fn run(source: &str) -> (Vec<Table>, Vec<String>) {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let (mut tables, mut warnings) = (Vec::new(), Vec::new());
    for command in &commands {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error}", command.first_line),
        }
        warnings.extend(engine.warnings().iter().cloned());
    }
    (tables, warnings)
}

fn folder(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("statscraft-cskm-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    format!("CD '{}'.\n", dir.display())
}

fn number(cell: &Cell) -> Option<f64> {
    match cell {
        Cell::Number(n) => Some(*n),
        Cell::Empty => None,
        other => panic!("not a number: {other:?}"),
    }
}

/// Three units of one stratum, each with the inclusion probability 0.5 and the joint probability
/// 0.45 for every pair: the Yates-Grundy factor is 0.5 * 0.5 / 0.45 - 1 = -4/9.
const JOINT: &str = "DATA LIST FREE / str psu Unit_No_ Joint_Prob_1_ Joint_Prob_2_ Joint_Prob_3_.
BEGIN DATA
1 1 1 0.5 0.45 0.45
1 2 2 0.45 0.5 0.45
1 3 3 0.45 0.45 0.5
END DATA.
SAVE OUTFILE='jp_neg.sav'.
";

const PLAN: &str = "CSPLAN ANALYSIS /PLAN FILE='plan_neg.csaplan' /PLANVARS ANALYSISWEIGHT=w
  /DESIGN STRATA=str CLUSTER=psu /ESTIMATOR TYPE=UNEQUAL_WOR.
";

#[test]
fn a_negative_yates_grundy_variance_leaves_the_odds_ratio_interval_empty() {
    let source = format!(
        "{}{JOINT}DATA LIST FREE / str psu w r c.
BEGIN DATA
1 1 2 0 0  1 1 2 0 0  1 1 2 0 1  1 1 2 1 0  1 1 2 1 1
1 2 2 0 0  1 2 2 0 1  1 2 2 0 1  1 2 2 1 0  1 2 2 1 1
1 3 2 0 0  1 3 2 0 1  1 3 2 1 0  1 3 2 1 1  1 3 2 1 1
END DATA.
{PLAN}CSTABULATE /PLAN FILE='plan_neg.csaplan' /JOINTPROB FILE='jp_neg.sav'
  /TABLES VARIABLES=r BY c /CELLS POPSIZE /STATISTICS SE CIN
  /TEST ODDSRATIO RELRISK RISKDIFF.",
        folder("or")
    );
    let (tables, warnings) = run(&source);
    let t = table(&tables, "Odds Ratios and Risks");
    // columns: estimate, standard error, lower, upper; R: OR = 4/3
    let or = &t.rows[0][t.row_headers..];
    near(number(&or[0]).unwrap(), 4.0 / 3.0, "odds ratio");
    for row in &t.rows {
        let cells = &row[t.row_headers..];
        assert_eq!(cells[1..].iter().map(number).collect::<Vec<_>>(), [None; 3]);
    }
    assert!(warnings.iter().any(|w| w.contains("Yates-Grundy")));
}

#[test]
fn a_negative_yates_grundy_variance_leaves_model_standard_errors_empty() {
    let source = format!(
        "{}{JOINT}DATA LIST FREE / str psu w x y.
BEGIN DATA
1 1 2 0 10  1 1 2 1 12  1 1 2 2 14  1 1 2 3 20
1 2 2 0 11  1 2 2 1 15  1 2 2 2 13  1 2 2 3 22
1 3 2 0 9   1 3 2 1 18  1 3 2 2 17  1 3 2 3 25
END DATA.
{PLAN}CSGLM y WITH x /PLAN FILE='plan_neg.csaplan' /JOINTPROB FILE='jp_neg.sav'
  /MODEL x /STATISTICS PARAMETER SE CINTERVAL TTEST.",
        folder("glm")
    );
    let (tables, warnings) = run(&source);
    let t = table(&tables, "Parameter Estimates");
    // R lm: intercept 10, slope 3.666667; the variances it gives are negative
    let (a, b) = (&t.rows[0][t.row_headers..], &t.rows[1][t.row_headers..]);
    near(number(&a[0]).unwrap(), 10.0, "intercept");
    near(number(&b[0]).unwrap(), 11.0 / 3.0, "slope");
    for cells in [a, b] {
        assert_eq!(number(&cells[1]), None, "standard error: {cells:?}");
        assert_eq!(number(&cells[2]), None, "lower: {cells:?}");
        assert_eq!(number(&cells[3]), None, "upper: {cells:?}");
    }
    assert!(warnings.iter().any(|w| w.contains("Yates-Grundy")));
}

/// Units 1 and 2 have the joint probability 0.2, the other pairs 0.3, each unit 0.5: the
/// Yates-Grundy factors are 0.25, -1/6 and -1/6, so a variance can come out either way.
const JOINT_MIXED: &str =
    "DATA LIST FREE / str psu Unit_No_ Joint_Prob_1_ Joint_Prob_2_ Joint_Prob_3_.
BEGIN DATA
1 1 1 0.5 0.2 0.3
1 2 2 0.2 0.5 0.3
1 3 3 0.3 0.3 0.5
END DATA.
SAVE OUTFILE='jp_neg.sav'.
";

/// Both score variances are positive (133.67 and 1644), but the covariance they make is not, so
/// the intercept's variance comes out negative (-1.187315) after the sandwich while the slope's
/// stays positive: lab/oracles/cs-negative-parameter/oracle.R.
#[test]
fn a_negative_parameter_variance_from_positive_score_variances_is_empty() {
    let source = format!(
        "{}{JOINT_MIXED}DATA LIST FREE / str psu w x y.
BEGIN DATA
1 1 2 0 22  1 1 2 1 9   1 1 2 2 30  1 1 2 3 22
1 2 2 0 18  1 2 2 1 29  1 2 2 2 11  1 2 2 3 10
1 3 2 0 9   1 3 2 1 28  1 3 2 2 10  1 3 2 3 25
END DATA.
{PLAN}CSGLM y WITH x /PLAN FILE='plan_neg.csaplan' /JOINTPROB FILE='jp_neg.sav'
  /MODEL x /STATISTICS PARAMETER SE TTEST.",
        folder("mixed")
    );
    let (tables, warnings) = run(&source);
    let t = table(&tables, "Parameter Estimates");
    let (a, b) = (&t.rows[0][t.row_headers..], &t.rows[1][t.row_headers..]);
    near(number(&a[0]).unwrap(), 18.0 + 2.0 / 15.0, "intercept");
    near(number(&b[0]).unwrap(), 0.3, "slope");
    assert_eq!(number(&a[1]), None, "intercept standard error: {a:?}");
    near(number(&b[1]).unwrap(), 0.3570714214, "slope standard error");
    assert!(
        warnings.iter().any(|w| w.contains("Yates-Grundy")),
        "{warnings:?}"
    );
}

#[test]
fn one_sampling_unit_in_every_stratum_warns() {
    // two strata of one unit each: df = 2 - 2 = 0; the variance is 0 by the rule for a stratum
    // of one unit (mean of y = (20 + 31 + 25 + 32) / 4 = 27), and the warning says what that
    // means
    let source = format!(
        "{}DATA LIST FREE / str psu w x y.
BEGIN DATA
1 1 1 1 20
1 1 1 2 31
2 1 1 3 25
2 1 1 4 32
END DATA.
CSPLAN ANALYSIS /PLAN FILE='plan5.csaplan' /PLANVARS ANALYSISWEIGHT=w
  /DESIGN STRATA=str CLUSTER=psu /ESTIMATOR TYPE=WR.
CSDESCRIPTIVES /PLAN FILE='plan5.csaplan' /SUMMARY VARIABLES=y /MEAN /STATISTICS SE CIN.",
        folder("single")
    );
    let (tables, warnings) = run(&source);
    let t = tables.last().unwrap();
    let cells = &t.rows[0][t.row_headers..];
    near(number(&cells[0]).unwrap(), 27.0, "mean");
    assert!(warnings.iter().any(|w| w.contains("single sampling unit")));
}

#[test]
fn a_design_with_several_units_in_a_stratum_does_not_warn() {
    let source = format!(
        "{}DATA LIST FREE / str psu w x y.
BEGIN DATA
1 1 1 1 20
1 2 1 2 31
2 1 1 3 25
2 2 1 4 32
END DATA.
CSPLAN ANALYSIS /PLAN FILE='plan6.csaplan' /PLANVARS ANALYSISWEIGHT=w
  /DESIGN STRATA=str CLUSTER=psu /ESTIMATOR TYPE=WR.
CSDESCRIPTIVES /PLAN FILE='plan6.csaplan' /SUMMARY VARIABLES=y /MEAN /STATISTICS SE CIN.",
        folder("several")
    );
    let (_, warnings) = run(&source);
    assert!(warnings.iter().all(|w| !w.contains("single sampling unit")));
}

#[test]
fn a_km_group_of_one_case_has_no_standard_error() {
    // group 2 holds one case (t = 5): its mean and median are 5, with no spread to speak of;
    // group 1 (t = 1 and 3, both events): S is 1 up to 1, 0.5 up to 3, then 0, so the mean is
    // 1 * 1 + 0.5 * 2 = 2 and the median is the first time with S <= 0.5, which is 1
    let data = "DATA LIST FREE / t status g.
BEGIN DATA
1 1 1
3 1 1
5 1 2
END DATA.
";
    let (tables, warnings) = run(&format!("{data}KM t BY g /STATUS=status(1) /PRINT=MEAN."));
    let t = table(&tables, "Means and Medians for Survival Time");
    // columns: mean estimate, SE, lower, upper, median estimate, SE, lower, upper
    let (one, two) = (&t.rows[0][t.row_headers..], &t.rows[1][t.row_headers..]);
    near(number(&one[0]).unwrap(), 2.0, "mean of group 1");
    near(number(&one[4]).unwrap(), 1.0, "median of group 1");
    assert!(
        number(&one[1]).is_some(),
        "group 1 keeps its standard error"
    );
    near(number(&two[0]).unwrap(), 5.0, "mean of group 2");
    near(number(&two[4]).unwrap(), 5.0, "median of group 2");
    for i in [1, 2, 3, 5, 6, 7] {
        assert_eq!(number(&two[i]), None, "cell {i}: {two:?}");
    }
    assert!(warnings.iter().any(|w| w.contains("one case")));
}

#[test]
fn a_km_group_is_judged_by_its_total_weight() {
    // a weight counts as repeated cases: one row of weight 2 is two cases and keeps its standard
    // error; weights that sum to 1 or less leave it empty, like a single case
    let data = |w: &str| {
        format!(
            "DATA LIST FREE / t status g w.
BEGIN DATA
1 1 1 1
3 1 1 1
5 1 2 {w}
END DATA.
WEIGHT BY w.
"
        )
    };
    let second = |w: &str| {
        let (tables, warnings) = run(&format!(
            "{}KM t BY g /STATUS=status(1) /PRINT=MEAN.",
            data(w)
        ));
        let t = table(&tables, "Means and Medians for Survival Time");
        (
            t.rows[1][t.row_headers..]
                .iter()
                .map(number)
                .collect::<Vec<_>>(),
            warnings,
        )
    };
    let (heavy, warnings) = second("2");
    assert!(
        heavy[1].is_some(),
        "two cases keep the standard error: {heavy:?}"
    );
    assert!(warnings.iter().all(|w| !w.contains("one case")));
    let (light, warnings) = second("0.5");
    assert_eq!([light[1], light[2], light[3]], [None; 3]);
    assert!(warnings.iter().any(|w| w.contains("one case")));
}
