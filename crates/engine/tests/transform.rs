//! Expressions and the commands that use them. The expected values are worked out by hand from
//! the first twelve cases of `survey_basic.sav` (listed in `survey_basic_phpwriter.input.json`)
//! and agree with the reference program; the counts over all 200 cases come from it.

use crate::common::fixture;
use statscraft_engine::Engine;
use statscraft_syntax::parse;

fn try_run(engine: &mut Engine, source: &str) -> Result<(), String> {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    for parsed in &commands {
        engine.execute(&parsed.command).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn loaded(name: &str) -> Engine {
    let mut engine = Engine::default();
    try_run(&mut engine, &format!("GET FILE='{}'.", fixture(name))).unwrap();
    engine
}

/// The survey after running `source`.
fn survey(source: &str) -> Engine {
    let mut engine = loaded("survey_basic.sav");
    try_run(&mut engine, source).unwrap();
    engine
}

/// The error of the last command of `source`, run on the survey.
fn error(source: &str) -> String {
    try_run(&mut loaded("survey_basic.sav"), source).unwrap_err()
}

fn numbers(engine: &Engine, name: &str) -> Vec<Option<f64>> {
    let variable = engine.dataset().unwrap().variable(name).unwrap();
    variable.numeric().unwrap().iter().collect()
}

/// The value of a numeric variable in a case, counted from 1 as in the data listing.
fn number(engine: &Engine, name: &str, case: usize) -> Option<f64> {
    numbers(engine, name)[case - 1]
}

fn text(engine: &Engine, name: &str, case: usize) -> String {
    let variable = engine.dataset().unwrap().variable(name).unwrap();
    variable.string().unwrap().get(case - 1).to_string()
}

/// How many cases have this value.
fn count(engine: &Engine, name: &str, value: Option<f64>) -> usize {
    let values = numbers(engine, name);
    values.iter().filter(|v| **v == value).count()
}

fn close(actual: Option<f64>, expected: f64) {
    let actual = actual.expect("a value, not missing");
    assert!(
        (actual - expected).abs() <= 1e-12 * expected.abs(),
        "{actual} vs {expected}"
    );
}

/// One COMPUTE of a constant expression, read from the first case.
fn constant(expr: &str) -> Option<f64> {
    number(&survey(&format!("COMPUTE r = {expr}.")), "r", 1)
}

fn constant_text(expr: &str) -> String {
    let engine = survey(&format!("STRING s (A20).\nCOMPUTE s = {expr}."));
    text(&engine, "s", 1)
}

#[test]
fn compute_domain_warnings_count_valid_operands_in_active_cases() {
    let mut engine = Engine::default();
    try_run(
        &mut engine,
        "DATA LIST FREE / x d enabled.
BEGIN DATA
-4 0 1
9 2 1
-16 0 0
. 0 1
-99 0 1
END DATA.
MISSING VALUES x (-99).
IF (enabled = 1) y = SQRT(x) + SQRT(x) + x / d.",
    )
    .unwrap();
    assert_eq!(numbers(&engine, "y"), [None, Some(10.5), None, None, None]);
    assert_eq!(
        engine.warnings(),
        ["Numeric domain errors produced system-missing results for / in 1 case, SQRT in 1 case."]
    );
    try_run(&mut engine, "COMPUTE huge = 1E308 + 1E308.").unwrap();
    assert_eq!(numbers(&engine, "huge"), [None; 5]);
    assert_eq!(
        engine.warnings(),
        ["Numeric domain errors produced system-missing results for + in 5 cases."]
    );
    assert!(try_run(&mut engine, "COMPUTE bad = SQRT(x) + absent.").is_err());
    try_run(&mut engine, "COMPUTE clean = SQRT(25).").unwrap();
    assert!(engine.warnings().is_empty());
    try_run(
        &mut engine,
        "VECTOR pair = x TO d.\nCOMPUTE bad = SQRT(x) + pair(3).",
    )
    .unwrap();
    assert_eq!(
        engine.warnings(),
        [
            "an index of pair is missing or outside 1 to 2; those cases read system-missing",
            "Numeric domain errors produced system-missing results for SQRT in 2 cases.",
        ]
    );
    try_run(
        &mut engine,
        "COMPUTE bad = (-9)**.5 + MOD(7, 0) + TRUNC(7, 0) + DATE.DMY(35, 8, 2014)
              + VARIANCE(1E308, -1E308).",
    )
    .unwrap();
    assert_eq!(
        engine.warnings(),
        [
            "Numeric domain errors produced system-missing results for ** in 5 cases, DATE.DMY in 5 cases, MOD in 5 cases, TRUNC in 5 cases, VARIANCE in 5 cases."
        ]
    );
    try_run(&mut engine, "COMPUTE unavailable = MEAN.4(6, 7).").unwrap();
    assert_eq!(numbers(&engine, "unavailable"), [None; 5]);
    assert!(engine.warnings().is_empty());
}

#[test]
fn statistical_domain_warnings_use_the_valid_argument_threshold() {
    let mut engine = Engine::default();
    try_run(
        &mut engine,
        "DATA LIST FREE / a b c.
BEGIN DATA
1E308 1E308 .
1E308 1E308 1
4 6 -99
4 6 8
. . .
1E308 -1E308 .
1E308 . .
END DATA.
MISSING VALUES c (-99).
COMPUTE total = SUM(a, b, c).",
    )
    .unwrap();
    assert_eq!(
        numbers(&engine, "total"),
        [
            None,
            None,
            Some(10.0),
            Some(18.0),
            None,
            Some(0.0),
            Some(1e308)
        ]
    );
    assert_eq!(
        engine.warnings(),
        ["Numeric domain errors produced system-missing results for SUM in 2 cases."]
    );

    try_run(&mut engine, "COMPUTE strict_total = SUM.3(a, b, c).").unwrap();
    assert_eq!(
        numbers(&engine, "strict_total"),
        [None, None, None, Some(18.0), None, None, None]
    );
    assert_eq!(
        engine.warnings(),
        ["Numeric domain errors produced system-missing results for SUM in 1 case."]
    );

    try_run(&mut engine, "COMPUTE dispersion = VARIANCE(a, b, $SYSMIS).").unwrap();
    assert_eq!(
        numbers(&engine, "dispersion"),
        [Some(0.0), Some(0.0), Some(2.0), Some(2.0), None, None, None]
    );
    assert_eq!(
        engine.warnings(),
        ["Numeric domain errors produced system-missing results for VARIANCE in 1 case."]
    );
    try_run(
        &mut engine,
        "COMPUTE strict_dispersion = VARIANCE.3(a, b, $SYSMIS).",
    )
    .unwrap();
    assert_eq!(numbers(&engine, "strict_dispersion"), [None; 7]);
    assert!(engine.warnings().is_empty());
}

#[test]
fn compute_domain_warnings_keep_distribution_values_and_random_stream() {
    let mut engine = Engine::default();
    try_run(
        &mut engine,
        "DATA LIST FREE / p.
BEGIN DATA
-1
.5
2
.
END DATA.
COMPUTE z = PROBIT(p) + IDF.NORMAL(p, 0, 1) + CDF.NORMAL(p, 0, 0).",
    )
    .unwrap();
    assert_eq!(numbers(&engine, "z"), [None; 4]);
    assert_eq!(
        engine.warnings(),
        [
            "Numeric domain errors produced system-missing results for CDF.NORMAL in 3 cases, IDF.NORMAL in 2 cases, PROBIT in 2 cases."
        ]
    );
    try_run(
        &mut engine,
        "COMPUTE center = CDF.NORMAL(0, 0, 1).
COMPUTE endpoint = IDF.UNIFORM(1, -3, 5).",
    )
    .unwrap();
    assert_eq!(numbers(&engine, "center"), [Some(0.5); 4]);
    assert_eq!(numbers(&engine, "endpoint"), [Some(5.0); 4]);
    assert!(engine.warnings().is_empty());

    try_run(
        &mut engine,
        "SET SEED = 817.\nCOMPUTE drawn = RV.NORMAL(0, p).",
    )
    .unwrap();
    let draw = number(&engine, "drawn", 2);
    assert!(draw.is_some());
    assert_eq!(number(&engine, "drawn", 1), None);
    assert_eq!(number(&engine, "drawn", 4), None);
    assert_eq!(
        engine.warnings(),
        ["Numeric domain errors produced system-missing results for RV.NORMAL in 1 case."]
    );
    try_run(&mut engine, "COMPUTE next_draw = RV.NORMAL(0, 1).").unwrap();
    try_run(
        &mut engine,
        "SET SEED = 817.
IF ($CASENUM = 2 OR $CASENUM = 3) expected = RV.NORMAL(0, p).
COMPUTE expected_next = RV.NORMAL(0, 1).",
    )
    .unwrap();
    assert_eq!(numbers(&engine, "drawn"), numbers(&engine, "expected"));
    assert_eq!(
        numbers(&engine, "next_draw"),
        numbers(&engine, "expected_next")
    );
    assert!(engine.warnings().is_empty());
}

#[test]
fn compute_domain_warnings_cover_loop_conditions_and_deferred_cases() {
    let mut engine = Engine::default();
    try_run(
        &mut engine,
        "DATA LIST FREE / x.
BEGIN DATA
-1
0
4
END DATA.
LOOP outer = 1 TO 2.
  LOOP probe = 1 TO 1 IF (LG10(x) > 0).
    COMPUTE seen = probe.
  END LOOP.
  LOOP inner = 1 TO 3.
    COMPUTE y = 1 / x + SQRT(x).
  END LOOP IF (LN(x) > 90).
END LOOP.",
    )
    .unwrap();
    assert_eq!(
        engine.warnings(),
        [
            "Numeric domain errors produced system-missing results for / in 1 case, LG10 in 2 cases, LN in 2 cases, SQRT in 1 case."
        ]
    );
    try_run(
        &mut engine,
        "COMPUTE y = SQRT(LAG(x)).
LOOP outer = 1 TO 3.
  COMPUTE y = SQRT(LAG(x)) + 1 / x.
END LOOP.",
    )
    .unwrap();
    assert!(engine.warnings().is_empty());
    try_run(&mut engine, "EXECUTE.").unwrap();
    assert_eq!(
        engine.warnings(),
        ["Numeric domain errors produced system-missing results for / in 1 case, SQRT in 1 case."]
    );
    try_run(&mut engine, "COMPUTE y = SQRT(LAG(x)).").unwrap();
    engine.finish().unwrap();
    assert_eq!(
        engine.warnings(),
        ["Numeric domain errors produced system-missing results for SQRT in 1 case."]
    );
    assert!(
        try_run(
            &mut engine,
            "LOOP outer = 1 TO 2.
               COMPUTE y = SQRT(x).
               COMPUTE y = missing_name.
             END LOOP.",
        )
        .is_err()
    );
    try_run(&mut engine, "COMPUTE y = SQRT(9).").unwrap();
    assert_eq!(numbers(&engine, "y"), [Some(3.0); 3]);
    assert!(engine.warnings().is_empty());
}

#[test]
fn compute_domain_warnings_count_input_program_cases_instead_of_records() {
    let mut engine = Engine::default();
    try_run(
        &mut engine,
        "INPUT PROGRAM.
LOOP i = 1 TO 2.
  DATA LIST FREE / v.
  COMPUTE bad = SQRT(v).
END LOOP.
END CASE.
END INPUT PROGRAM.
BEGIN DATA
-2
-3
-4
-5
END DATA.",
    )
    .unwrap();
    assert_eq!(numbers(&engine, "bad"), [None; 2]);
    assert_eq!(
        engine.warnings(),
        ["Numeric domain errors produced system-missing results for SQRT in 2 cases."]
    );
}

#[test]
fn compute_domain_warnings_keep_case_identity_after_queued_selection() {
    let mut engine = Engine::default();
    try_run(
        &mut engine,
        "DATA LIST FREE / id x.
COMPUTE first = SQRT(x).
COMPUTE date_check = 0.
IF ($CASENUM = 1) date_check = DATE.DMY(35, 8, 2014).
IF ($CASENUM = 2) date_check = DATE.DMY(35, 8, 2014).
SELECT IF id = 2.
COMPUTE second = SQRT(-x).
BEGIN DATA
1 -3
2 9
END DATA.",
    )
    .unwrap();
    assert_eq!(numbers(&engine, "first"), [Some(3.0)]);
    assert_eq!(numbers(&engine, "date_check"), [None]);
    assert_eq!(numbers(&engine, "second"), [None]);
    assert_eq!(
        engine.warnings(),
        [
            "Numeric domain errors produced system-missing results for DATE.DMY in 2 cases, SQRT in 2 cases."
        ]
    );
}

#[test]
fn a_user_missing_value_is_missing_in_an_expression() {
    let engine = survey(
        "COMPUTE r = q1_satisfaction + 1.
COMPUTE copy = q1_satisfaction.
COMPUTE raw = VALUE(q1_satisfaction) + 1.
COMPUTE neg = -q2_recommend.",
    );
    // case 8 has the user-missing code 99, case 3 has 99 in q2_recommend
    let first: Vec<Option<f64>> = numbers(&engine, "r")[..8].to_vec();
    let expected = [4.0, 5.0, 5.0, 5.0, 4.0, 6.0, 6.0].map(Some);
    assert_eq!(first[..7], expected);
    assert_eq!(first[7], None);
    assert_eq!(number(&engine, "copy", 8), None);
    assert_eq!(count(&engine, "copy", None), 21);
    assert_eq!(number(&engine, "raw", 8), Some(100.0));
    assert_eq!(number(&engine, "neg", 1), Some(-6.0));
    assert_eq!(number(&engine, "neg", 3), None);
    let data = engine.dataset().unwrap();
    assert_eq!(data.variable("r").unwrap().format(), "F8.2");
    // the source keeps its code
    assert_eq!(number(&engine, "q1_satisfaction", 8), Some(99.0));
}

#[test]
fn arithmetic_with_missing_and_zero() {
    let engine = survey(
        "COMPUTE product = q2_recommend * monthly_spend.
COMPUTE ratio = q5_1 / monthly_spend.
COMPUTE by_zero = age / q5_1.
COMPUTE zeros = q5_1 / q5_3.
COMPUTE power = monthly_spend ** 0.
COMPUTE sum = q2_recommend + monthly_spend.
COMPUTE root = SQRT(age - 50).
COMPUTE log = LN(q2_recommend).",
    );
    // case 12: q2_recommend 0, monthly_spend system-missing, q5_1 0
    assert_eq!(number(&engine, "product", 12), Some(0.0));
    assert_eq!(number(&engine, "product", 3), None);
    assert_eq!(number(&engine, "ratio", 12), Some(0.0));
    assert_eq!(number(&engine, "sum", 12), None);
    // a power is not among the operations that survive a missing operand
    assert_eq!(number(&engine, "power", 12), None);
    assert_eq!(number(&engine, "by_zero", 1), Some(49.0));
    assert_eq!(number(&engine, "by_zero", 2), None);
    assert_eq!(number(&engine, "zeros", 1), None);
    assert_eq!(number(&engine, "zeros", 2), Some(0.0));
    // case 7 is 0 / 0
    assert_eq!(number(&engine, "zeros", 7), None);
    assert_eq!(number(&engine, "root", 1), None);
    assert_eq!(number(&engine, "root", 2), Some(3.0));
    assert_eq!(number(&engine, "root", 8), Some(0.0));
    assert_eq!(number(&engine, "log", 12), None);

    assert_eq!(constant("2 + 3 * 4 - 6 / 4"), Some(12.5));
    assert_eq!(constant("-2 ** 2"), Some(-4.0));
    assert_eq!(constant("2 ** 3 ** 2"), Some(64.0));
    assert_eq!(constant("0 ** 0"), None);
    assert_eq!(constant("0 ** -1"), None);
    assert_eq!(constant("(-8) ** 0.5"), None);
    assert_eq!(constant("0 ** $SYSMIS"), None);
    assert_eq!(constant("$SYSMIS ** 0"), None);
    assert_eq!(constant("5 ** 0"), Some(1.0));
    assert_eq!(constant("0 * $SYSMIS"), Some(0.0));
    assert_eq!(constant("0 / $SYSMIS"), Some(0.0));
    // a divisor of 0 is a domain error, also when the dividend is 0
    assert_eq!(constant("0 / 0"), None);
    assert_eq!(constant("1 / 0"), None);
    assert_eq!(constant("10 ** 200 * 10 ** 200"), None);
}

#[test]
fn comparisons_and_three_valued_logic() {
    let engine = survey(
        "COMPUTE high = q1_satisfaction > 3.
COMPUTE and_false = q1_satisfaction > 3 AND q5_1 = 1.
COMPUTE and_true = q1_satisfaction > 3 AND q5_5 = 1.
COMPUTE or_true = q1_satisfaction > 3 OR q5_5 = 1.
COMPUTE or_false = q1_satisfaction > 3 OR q5_1 = 1.
COMPUTE inverse = NOT (q1_satisfaction > 3).
COMPUTE both = q1_satisfaction > 3 AND q2_recommend > 5.
COMPUTE either = q1_satisfaction > 3 | q2_recommend > 5.",
    );
    assert_eq!(numbers(&engine, "high")[..3], [0.0, 1.0, 1.0].map(Some));
    assert_eq!(
        [
            count(&engine, "high", Some(0.0)),
            count(&engine, "high", Some(1.0)),
            count(&engine, "high", None)
        ],
        [76, 103, 21]
    );
    // case 8: q1_satisfaction is missing, q5_1 is 0, q5_5 is 1
    assert_eq!(number(&engine, "and_false", 8), Some(0.0));
    assert_eq!(number(&engine, "and_true", 8), None);
    assert_eq!(number(&engine, "or_true", 8), Some(1.0));
    assert_eq!(number(&engine, "or_false", 8), None);
    assert_eq!(numbers(&engine, "inverse")[..2], [1.0, 0.0].map(Some));
    assert_eq!(number(&engine, "inverse", 8), None);
    assert_eq!(
        [
            count(&engine, "both", Some(0.0)),
            count(&engine, "both", Some(1.0)),
            count(&engine, "both", None)
        ],
        [97, 74, 29]
    );
    assert_eq!(
        [
            count(&engine, "either", Some(0.0)),
            count(&engine, "either", Some(1.0)),
            count(&engine, "either", None)
        ],
        [10, 174, 16]
    );

    assert_eq!(constant("3 >= 3 AND 2 <> 2"), Some(0.0));
    assert_eq!(constant("1 LT 2 OR $SYSMIS"), Some(1.0));
    assert_eq!(constant("$SYSMIS = $SYSMIS"), None);
    let message = error("COMPUTE r = age AND 1.");
    assert!(
        message.contains("the left operand of AND must be 0 or 1")
            && message.contains("49 in case 1"),
        "{message}"
    );
}

#[test]
fn arithmetic_functions() {
    assert_eq!(constant("RND(2.5)"), Some(3.0));
    assert_eq!(constant("RND(-2.5)"), Some(-3.0));
    assert_eq!(constant("RND(2.4)"), Some(2.0));
    close(constant("RND(1.2345, 0.01)"), 1.23);
    assert_eq!(constant("RND(7, 5)"), Some(5.0));
    assert_eq!(constant("RND(7, 0)"), None);
    // a value that earlier arithmetic left a hair below the half still rounds up
    assert_eq!(constant("RND(0.49999999999999994)"), Some(1.0));
    assert_eq!(constant("RND(0.4999)"), Some(0.0));
    assert_eq!(constant("RND(0.5 - 2 ** -40)"), Some(0.0));
    assert_eq!(constant("RND(0.5 - 2 ** -40, 1, 20)"), Some(1.0));
    // the sum is 1.5 less 2^-49: 0 and 3 fuzz bits round down, 4 round up
    let sum = "9.62 - 5.82 - 9.21 + 6.91";
    assert_eq!(constant(&format!("RND({sum}, 1, 0)")), Some(1.0));
    assert_eq!(constant(&format!("RND({sum}, 1, 3)")), Some(1.0));
    assert_eq!(constant(&format!("RND({sum}, 1, 4)")), Some(2.0));
    assert_eq!(constant(&format!("RND({sum})")), Some(2.0));
    // in steps of 0.1 it falls 1.8e-14 short of 15 steps, which 4 fuzz bits cover (15 * 2^-49)
    close(constant(&format!("TRUNC({sum}, 0.1, 0)")), 1.4);
    close(constant(&format!("TRUNC({sum}, 0.1, 3)")), 1.4);
    close(constant(&format!("TRUNC({sum}, 0.1, 4)")), 1.5);
    close(constant(&format!("TRUNC({sum}, 0.1)")), 1.5);
    // the fuzz is relative: a large value a few units short of a half still rounds up
    assert_eq!(constant("RND(1000000.5 - 2 ** -32)"), Some(1_000_001.0));
    assert_eq!(constant("TRUNC(-1.99)"), Some(-1.0));
    assert_eq!(constant("TRUNC(1.99)"), Some(1.0));
    assert_eq!(constant("TRUNC(57, 10)"), Some(50.0));
    assert_eq!(constant("MOD(7, 3)"), Some(1.0));
    assert_eq!(constant("MOD(-7, 3)"), Some(-1.0));
    assert_eq!(constant("MOD(7, 0)"), None);
    assert_eq!(constant("MOD(0, $SYSMIS)"), Some(0.0));
    assert_eq!(constant("ABS(-3.5)"), Some(3.5));
    assert_eq!(constant("SQRT(16)"), Some(4.0));
    assert_eq!(constant("SQRT(-1)"), None);
    assert_eq!(constant("EXP(0)"), Some(1.0));
    assert_eq!(constant("LN(0)"), None);
    assert_eq!(constant("LG10(1000)"), Some(3.0));
    assert_eq!(constant("LG10(-1)"), None);
    assert_eq!(constant("ABS($SYSMIS)"), None);

    let engine =
        survey("COMPUTE cents = TRUNC(monthly_spend * 100).\nCOMPUTE whole = RND(monthly_spend).");
    // 78.28 * 100 is 7828.000000000001 and 113.80 * 100 is 11379.999999999998
    assert_eq!(number(&engine, "cents", 1), Some(7828.0));
    assert_eq!(number(&engine, "cents", 5), Some(11380.0));
    assert_eq!(number(&engine, "whole", 1), Some(78.0));
    assert_eq!(number(&engine, "whole", 12), None);
}

#[test]
fn statistical_functions_skip_missing_arguments() {
    let engine = survey(
        "COMPUTE channels = SUM(q5_1 TO q5_5).
COMPUTE mean = MEAN(q1_satisfaction, q2_recommend, monthly_spend).
COMPUTE mean2 = MEAN.2(q1_satisfaction, q2_recommend, monthly_spend).
COMPUTE mean3 = MEAN.3(q1_satisfaction, q2_recommend, monthly_spend).
COMPUTE low = MIN(q6_mention1 TO q6_mention3).
COMPUTE top = MAX(q6_mention1, q6_mention2, q6_mention3).
COMPUTE sd = SD(q6_mention1 TO q6_mention3).
COMPUTE var = VARIANCE(q6_mention1 TO q6_mention3).
COMPUTE sd3 = SD.3(q6_mention1 TO q6_mention3).
COMPUTE cv = CFVAR(q6_mention1 TO q6_mention3).
COMPUTE valid = NVALID(q1_satisfaction, q2_recommend, monthly_spend).
COMPUTE gaps = NMISS(q6_mention1 TO q6_mention3).",
    );
    assert_eq!(numbers(&engine, "channels")[..3], [4.0, 2.0, 3.0].map(Some));
    let total: f64 = numbers(&engine, "channels").iter().flatten().sum();
    assert_eq!(total, 482.0);
    close(number(&engine, "mean", 1), (3.0 + 6.0 + 78.28) / 3.0);
    // case 3: q2_recommend is user-missing
    close(number(&engine, "mean", 3), (4.0 + 278.21) / 2.0);
    close(number(&engine, "mean2", 3), (4.0 + 278.21) / 2.0);
    assert_eq!(number(&engine, "mean3", 3), None);
    assert_eq!(count(&engine, "mean2", None), 4);
    // case 8 mentions 1, 6, 2; case 1 mentions 5, 3; case 3 only 1; case 11 nothing
    assert_eq!(number(&engine, "low", 8), Some(1.0));
    assert_eq!(number(&engine, "top", 8), Some(6.0));
    assert_eq!(number(&engine, "low", 11), None);
    close(number(&engine, "sd", 8), 7f64.sqrt());
    close(number(&engine, "var", 8), 7.0);
    close(number(&engine, "sd", 1), 2f64.sqrt());
    assert_eq!(number(&engine, "sd", 3), None);
    assert_eq!(number(&engine, "sd3", 1), None);
    close(number(&engine, "sd3", 8), 7f64.sqrt());
    close(number(&engine, "cv", 8), 7f64.sqrt() / 3.0);
    assert_eq!(numbers(&engine, "valid")[..3], [3.0, 3.0, 2.0].map(Some));
    assert_eq!(number(&engine, "gaps", 11), Some(3.0));
    assert_eq!(number(&engine, "gaps", 8), Some(0.0));

    assert_eq!(constant("SUM(1, $SYSMIS, 3)"), Some(4.0));
    assert_eq!(constant("SUM($SYSMIS)"), None);
    assert_eq!(constant("SUM.2(1, $SYSMIS)"), None);
    assert_eq!(constant("CFVAR(-1, 1)"), None);
}

#[test]
fn spread_survives_extreme_units() {
    let mut engine = Engine::default();
    try_run(
        &mut engine,
        "DATA LIST FREE /u.
BEGIN DATA
1e-310
8e307
END DATA.
COMPUTE spread = SD(0, u, 2*u).
COMPUTE ratio = CFVAR(0, u, 2*u).
COMPUTE squared = VARIANCE(-1e154, 0, 1e154).",
    )
    .unwrap();
    // Three equally spaced values have sample SD equal to their spacing.
    close(number(&engine, "spread", 1), 1e-310);
    close(number(&engine, "spread", 2), 8e307);
    assert_eq!(numbers(&engine, "ratio"), [Some(1.0), Some(1.0)]);
    close(number(&engine, "squared", 1), 1e308);
    // The opposite values cancel, leaving mean 1/3 and sample SD 1e200.
    close(constant("CFVAR(1e200, 1, -1e200)"), 3e200);
    // Two pairs cancel at different scales. The sum is tiny and SD rounds to big / sqrt(3).
    let big = 2f64.powi(60);
    let tiny = 2f64.powi(-54);
    close(
        constant(&format!(
            "CFVAR({big:e}, 1, {tiny:e}, -1, -{tiny:e}, -{big:e}, {tiny:e})"
        )),
        big / 3f64.sqrt() * 7.0 / tiny,
    );
    // Sample SD rounds to x. Dividing by z/3 puts the ratio just below the maximum.
    let x = 2f64.powi(500);
    let z = 3.0 * 2f64.powi(-524) + 2f64.powi(-574);
    close(
        constant(&format!("CFVAR({x:e}, -{x:e}, {z:e})")),
        3.0 * x / z,
    );
    // Here SD rounds to x/2. Rounding the sum and then the mean would overflow the ratio.
    let x = (1.25 + 4.0 * f64::EPSILON) * 2f64.powi(500);
    let u = 2f64.powi(-577);
    let z = 11.25 * 2f64.powi(-525) + 40.0 * u;
    close(
        constant(&format!(
            "CFVAR({x:e}, -{x:e}, {z:e}, {:e}, 0, 0, 0, 0, 0)",
            3.0 * u
        )),
        f64::MAX,
    );
    let same = "1.5000000000000004, 1.5000000000000004, 1.5000000000000004";
    for function in ["SD", "VARIANCE", "CFVAR"] {
        assert_eq!(constant(&format!("{function}({same})")), Some(0.0));
    }
    assert_eq!(constant("CFVAR(0, 0)"), None);
    // Two adjacent values have sample SD equal to their distance divided by sqrt(2).
    close(
        constant("SD(1, 1.0000000000000002)"),
        f64::EPSILON / 2f64.sqrt(),
    );
}

#[test]
fn missing_value_functions() {
    let engine = survey(
        "COMPUTE any_missing = MISSING(q1_satisfaction).
COMPUTE system = SYSMIS(q1_satisfaction).
COMPUTE no_spend = SYSMIS(monthly_spend).
COMPUTE sum_missing = MISSING(q1_satisfaction + q2_recommend).
COMPUTE raw = VALUE(q2_recommend).",
    );
    // case 8 has the user-missing code 99, case 12 has no monthly_spend
    assert_eq!(number(&engine, "any_missing", 8), Some(1.0));
    assert_eq!(number(&engine, "any_missing", 1), Some(0.0));
    assert_eq!(count(&engine, "any_missing", Some(1.0)), 21);
    assert_eq!(number(&engine, "system", 8), Some(0.0));
    assert_eq!(number(&engine, "no_spend", 12), Some(1.0));
    assert_eq!(number(&engine, "no_spend", 1), Some(0.0));
    assert_eq!(number(&engine, "sum_missing", 3), Some(1.0));
    assert_eq!(number(&engine, "raw", 3), Some(99.0));

    // MISSING also takes a string variable and sees its user-missing values, which every
    // other part of an expression treats as valid
    let first = text(&survey(""), "plan", 1);
    let first = first.trim_end();
    let engine = survey(&format!(
        "MISSING VALUES plan ('{first}').
COMPUTE missing = MISSING(plan).
COMPUTE same = plan = '{first}'.
COMPUTE literal = MISSING('{first}')."
    ));
    assert_eq!(number(&engine, "missing", 1), Some(1.0));
    assert_eq!(number(&engine, "same", 1), Some(1.0));
    assert_eq!(number(&engine, "literal", 1), Some(0.0));
    assert_eq!(numbers(&engine, "missing"), numbers(&engine, "same"));
}

#[test]
fn any_and_range() {
    let engine = survey(
        "COMPUTE odd_region = ANY(region, 1, 3, 5).
COMPUTE unhappy = ANY(q1_satisfaction, 1, 2, 98).
COMPUTE third = ANY(3, q6_mention1, q6_mention2, q6_mention3).
COMPUTE young_or_old = RANGE(age, 18, 29, 60, 99).
COMPUTE basic = ANY(plan, 'BASIC', 'PLUS').
COMPUTE early = RANGE(plan, 'A', 'F').",
    );
    // regions 2, 4, 4, 3; plans BASIC, PREMIUM
    assert_eq!(
        numbers(&engine, "odd_region")[..4],
        [0.0, 0.0, 0.0, 1.0].map(Some)
    );
    assert_eq!(number(&engine, "unhappy", 8), None);
    assert_eq!(number(&engine, "unhappy", 12), Some(1.0));
    // mentions 5, 3 in case 1; 4, 1 in case 2; none in case 11
    assert_eq!(number(&engine, "third", 1), Some(1.0));
    assert_eq!(number(&engine, "third", 2), Some(0.0));
    assert_eq!(number(&engine, "third", 11), None);
    // ages 49, 59, 75 and 25 in case 7
    assert_eq!(
        numbers(&engine, "young_or_old")[..3],
        [0.0, 0.0, 1.0].map(Some)
    );
    assert_eq!(number(&engine, "young_or_old", 7), Some(1.0));
    assert_eq!(numbers(&engine, "basic")[..2], [1.0, 0.0].map(Some));
    assert_eq!(numbers(&engine, "early")[..2], [1.0, 0.0].map(Some));

    assert_eq!(constant("RANGE(3, 1, 5)"), Some(1.0));
    assert_eq!(constant("RANGE(3, 4, 5, $SYSMIS, 9)"), Some(0.0));
    assert_eq!(constant("RANGE(3, $SYSMIS, 9)"), None);
    // a range that runs backwards makes the result missing
    assert_eq!(constant("RANGE(3, 1, 5, 4, 2)"), None);
    assert_eq!(constant("ANY($SYSMIS, 1, 2)"), None);
    assert_eq!(constant("ANY(2, 1, $SYSMIS)"), Some(0.0));
}

#[test]
fn string_functions() {
    let engine = survey(
        "STRING joined (A30) / part rest none lower trimmed short (A12).
COMPUTE joined = CONCAT(plan, '/', RTRIM(plan), '!').
COMPUTE part = SUBSTR(plan, 2, 3).
COMPUTE rest = SUBSTR(plan, 4).
COMPUTE none = SUBSTR(plan, 0).
COMPUTE lower = LOWER(plan).
COMPUTE trimmed = LTRIM(STRING(age, F8.2)).
COMPUTE short = UPCASE(SUBSTR(q3_comment, 1, 6)).
COMPUTE width = LENGTH(plan).
COMPUTE used = LENGTH(RTRIM(plan)).
COMPUTE at = INDEX(plan, 'S').
COMPUTE at2 = INDEX(plan, 'SIC').
COMPUTE is_basic = plan = 'BASIC'.
COMPUTE before = plan < 'PLUS'.",
    );
    // plans: BASIC, PREMIUM, ..., ENTERPRISE in case 6, PLUS in case 7
    assert_eq!(text(&engine, "joined", 1), "BASIC/BASIC!");
    assert_eq!(text(&engine, "part", 1), "ASI");
    assert_eq!(text(&engine, "rest", 2), "MIUM");
    assert_eq!(text(&engine, "none", 1), "");
    assert_eq!(text(&engine, "lower", 6), "enterprise");
    assert_eq!(text(&engine, "trimmed", 1), "49.00");
    assert_eq!(text(&engine, "short", 1), "PLEASE");
    assert_eq!(number(&engine, "width", 1), Some(5.0));
    assert_eq!(number(&engine, "used", 1), Some(5.0));
    assert_eq!(number(&engine, "used", 6), Some(10.0));
    assert_eq!(number(&engine, "at", 1), Some(3.0));
    assert_eq!(number(&engine, "at", 2), Some(0.0));
    assert_eq!(number(&engine, "at", 7), Some(4.0));
    assert_eq!(number(&engine, "at2", 1), Some(3.0));
    assert_eq!(numbers(&engine, "is_basic")[..2], [1.0, 0.0].map(Some));
    assert_eq!(numbers(&engine, "before")[..2], [1.0, 0.0].map(Some));

    assert_eq!(constant("'a' < 'B'"), Some(0.0));
    assert_eq!(constant("'ab' = 'ab   '"), Some(1.0));
    assert_eq!(constant("LENGTH('')"), Some(0.0));
    assert_eq!(constant_text("CONCAT('[', RTRIM('ab  '), ']')"), "[ab]");
    assert_eq!(constant_text("CONCAT('[', LTRIM('  ab'), ']')"), "[ab]");
    // a value longer than its variable is cut
    assert_eq!(
        constant_text("'abcdefghijklmnopqrstuvwxyz'"),
        "abcdefghijklmnopqrst"
    );
}

#[test]
fn string_functions_drop_variable_padding_and_preserve_explicit_spaces() {
    let mut engine = Engine::default();
    try_run(
        &mut engine,
        "DATA LIST FREE / word token (A8).
BEGIN DATA
'émi ' '1'
'x y' '2'
' ' '3'
END DATA.
MISSING VALUES word ('x y').
VECTOR phrases = word TO token.
STRING joined padded previous indexed chosen (A16) / copy (A6).
COMPUTE joined = CONCAT(word, '|').
COMPUTE padded = CONCAT(NTRIM(word), '|').
COMPUTE previous = CONCAT(LAG(word), '|').
COMPUTE indexed = CONCAT(PHRASES(1), '|').
COMPUTE chosen = CONCAT(MIN(word, 'zz'), '|').
COMPUTE copy = word.
COMPUTE bytes = LENGTH(word).
COMPUTE chars = CHAR.LENGTH(word).
COMPUTE space_at = CHAR.INDEX(word, ' ').
COMPUTE literal_bytes = LENGTH('émi ').
COMPUTE result_bytes = LENGTH(CONCAT(word, '  ')).
COMPUTE copy_width = LENGTH(NTRIM(copy)).
COMPUTE missing_word = MISSING(word).
COMPUTE same = word = 'émi   '.
COMPUTE in_set = ANY('émi   ', word, 'absent').
COMPUTE parsed = NUMBER(token, F8.0).
EXECUTE.",
    )
    .unwrap();
    let texts = |name| {
        (1..=3)
            .map(|case| text(&engine, name, case))
            .collect::<Vec<_>>()
    };
    assert_eq!(texts("joined"), ["émi|", "x y|", "|"]);
    assert_eq!(texts("padded"), ["émi    |", "x y     |", "        |"]);
    assert_eq!(texts("previous"), ["|", "émi|", "x y|"]);
    assert_eq!(texts("indexed"), texts("joined"));
    assert_eq!(texts("chosen"), ["zz|", "x y|", "|"]);
    assert_eq!(texts("copy"), ["émi", "x y", ""]);
    assert_eq!(numbers(&engine, "bytes"), [4.0, 3.0, 0.0].map(Some));
    assert_eq!(numbers(&engine, "chars"), [3.0, 3.0, 0.0].map(Some));
    assert_eq!(numbers(&engine, "space_at"), [0.0, 2.0, 0.0].map(Some));
    assert_eq!(numbers(&engine, "literal_bytes"), [5.0; 3].map(Some));
    assert_eq!(numbers(&engine, "result_bytes"), [6.0, 5.0, 2.0].map(Some));
    assert_eq!(numbers(&engine, "copy_width"), [6.0; 3].map(Some));
    assert_eq!(numbers(&engine, "missing_word"), [0.0, 1.0, 0.0].map(Some));
    assert_eq!(numbers(&engine, "same"), [1.0, 0.0, 0.0].map(Some));
    assert_eq!(numbers(&engine, "in_set"), [1.0, 0.0, 0.0].map(Some));
    assert_eq!(numbers(&engine, "parsed"), [1.0, 2.0, 3.0].map(Some));
}

#[test]
fn strings_count_bytes_for_width_and_characters_for_positions() {
    let mut engine = loaded("unicode.sav");
    try_run(
        &mut engine,
        "STRING first (A12).
COMPUTE bytes = LENGTH(RTRIM(tervitus)).
COMPUTE characters = CHAR.LENGTH(RTRIM(tervitus)).
COMPUTE width = LENGTH(tervitus).
COMPUTE first = SUBSTR(tervitus, 1, 2).
COMPUTE comma = INDEX(tervitus, ',').",
    )
    .unwrap();
    // case 2 is five CJK characters of three bytes each; case 1 is Cyrillic with a comma
    assert_eq!(number(&engine, "bytes", 2), Some(15.0));
    assert_eq!(number(&engine, "characters", 2), Some(5.0));
    assert_eq!(number(&engine, "width", 2), Some(15.0));
    assert_eq!(text(&engine, "first", 2).chars().count(), 2);
    assert_eq!(text(&engine, "first", 2).len(), 6);
    assert_eq!(number(&engine, "comma", 1), Some(12.0));
}

#[test]
fn number_to_string_in_f_format() {
    let engine = survey("STRING spend (A8).\nCOMPUTE spend = STRING(monthly_spend, F8.2).");
    assert_eq!(text(&engine, "spend", 1), "   78.28");
    assert_eq!(text(&engine, "spend", 12), "     .");

    for (expr, expected) in [
        ("STRING(0.5, F5.0)", "    1"),
        ("STRING(-0.5, F3.1)", "-.5"),
        ("STRING(0, F8.2)", "     .00"),
        ("STRING(0, F3.0)", "  0"),
        ("STRING(-0.001, F8.2)", "     .00"),
        // too wide for two decimals: fewer decimals, then scientific notation, then asterisks
        ("STRING(1234567.891, F8.2)", " 1234568"),
        ("STRING(123456789, F8.2)", "1.2E+008"),
        ("STRING(-1234567890123, F8.0)", " -1E+012"),
        ("STRING(123456, F3.0)", "***"),
        ("STRING(9.99, F3.2)", " 10"),
        // values stored a little below a half: the reference program rounds some of them up
        ("STRING(0.285, F8.2)", "     .29"),
        ("STRING(1.005, F8.2)", "    1.00"),
        ("STRING(99999.995, F9.2)", "100000.00"),
        ("STRING(2.1895, F6.3)", " 2.189"),
        ("STRING(98.85, F4.2)", "98.9"),
        ("STRING(12.449, F4.2)", "12.4"),
    ] {
        assert_eq!(constant_text(expr), expected, "{expr}");
    }
    let message = error("COMPUTE r = LENGTH(STRING(age, F41.2)).");
    assert!(
        message.contains("format such as F8.2 (width 1 to 40"),
        "{message}"
    );
}

#[test]
fn string_to_number_in_f_format() {
    for (expr, expected) in [
        ("NUMBER('12345', F8.0)", Some(12345.0)),
        // only the width is read; without a decimal point the last digits are decimals
        ("NUMBER('12345', F3.0)", Some(123.0)),
        ("NUMBER('12345', F8.2)", Some(123.45)),
        ("NUMBER('12.5', F8.2)", Some(12.5)),
        ("NUMBER('1.5e3', F8.2)", Some(1500.0)),
        ("NUMBER('1+2', F5)", Some(100.0)),
        ("NUMBER(' -12 ', F8.0)", Some(-12.0)),
        ("NUMBER('- 5', F8.0)", Some(-5.0)),
        ("NUMBER('.5', F8.0)", Some(0.5)),
        ("NUMBER('  ', F5)", None),
        ("NUMBER('abc', F8.2)", None),
        ("NUMBER('12abc', F8.0)", None),
        ("NUMBER('1.2.3', F8.0)", None),
        ("NUMBER('1 2', F8.0)", None),
    ] {
        assert_eq!(constant(expr), expected, "{expr}");
    }
    let engine = survey("COMPUTE back = NUMBER(STRING(monthly_spend, F8.2), F8.2).");
    assert_eq!(number(&engine, "back", 1), Some(78.28));
    assert_eq!(number(&engine, "back", 12), None);
}

#[test]
fn dates_are_seconds_since_1582() {
    let engine = survey(
        "COMPUTE y = XDATE.YEAR(signup_date).
COMPUTE m = XDATE.MONTH(signup_date).
COMPUTE d = XDATE.MDAY(signup_date).
COMPUTE same = DATE.DMY(d, m, y) = signup_date.",
    );
    // signup dates: 2023-11-01, 2021-02-27
    assert_eq!(
        [
            number(&engine, "y", 1),
            number(&engine, "m", 1),
            number(&engine, "d", 1)
        ],
        [2023.0, 11.0, 1.0].map(Some)
    );
    assert_eq!(
        [
            number(&engine, "y", 2),
            number(&engine, "m", 2),
            number(&engine, "d", 2)
        ],
        [2021.0, 2.0, 27.0].map(Some)
    );
    assert_eq!(count(&engine, "same", Some(1.0)), 200);

    assert_eq!(constant("DATE.DMY(1, 11, 2023)"), Some(13_918_176_000.0));
    assert_eq!(constant("DATE.MDY(11, 1, 2023)"), Some(13_918_176_000.0));
    assert_eq!(constant("DATE.DMY(15, 10, 1582)"), Some(86400.0));
    assert_eq!(constant("DATE.DMY(14, 10, 1582)"), None);
    // day 0 is the last day of the month before, 29 February 2023 is 1 March
    assert_eq!(constant("DATE.DMY(0, 1, 2000)"), Some(13_165_977_600.0));
    assert_eq!(constant("DATE.DMY(29, 2, 2023)"), Some(13_897_008_000.0));
    assert_eq!(constant("DATE.DMY(15, 13, 2000)"), Some(13_198_896_000.0));
    assert_eq!(constant("DATE.DMY(32, 1, 2000)"), None);
    assert_eq!(constant("DATE.DMY(1, 14, 2000)"), None);
    assert_eq!(constant("DATE.DMY(1, 0, 2000)"), None);
    assert_eq!(constant("DATE.MDY(0, 1, 2000)"), None);
    assert_eq!(constant("DATE.DMY(1.5, 1, 2000)"), None);
    assert_eq!(constant("XDATE.YEAR(86400)"), Some(1582.0));
    assert_eq!(constant("XDATE.YEAR(0)"), None);
    assert_eq!(constant("XDATE.MDAY(13918262399)"), Some(1.0));
}

#[test]
fn if_assigns_only_where_the_condition_is_true() {
    let engine = survey(
        "IF (age >= 65) senior = 1.
IF (age > 50) age = 0.
IF (q1_satisfaction > 3) happy = 1.
IF (q1_satisfaction <= 3) happy = 0.
STRING note (A8).
IF (gender = 1) note = 'male'.",
    );
    // ages 49, 59, 75; case 8 has no valid q1_satisfaction
    assert_eq!(numbers(&engine, "senior")[..3], [None, None, Some(1.0)]);
    assert_eq!(numbers(&engine, "age")[..3], [49.0, 0.0, 0.0].map(Some));
    assert_eq!(numbers(&engine, "happy")[..2], [0.0, 1.0].map(Some));
    assert_eq!(number(&engine, "happy", 8), None);
    assert_eq!(count(&engine, "happy", None), 21);
    assert_eq!(text(&engine, "note", 1), "male");
    assert_eq!(text(&engine, "note", 3), "");
}

#[test]
fn select_if_keeps_the_cases_where_the_condition_is_true() {
    let engine = survey("SELECT IF q1_satisfaction > 3.");
    assert_eq!(engine.dataset().unwrap().case_count(), 103);
    assert_eq!(number(&engine, "resp_id", 1), Some(1002.0));
    let engine = survey("SELECT IF age > 40.\nSELECT IF resp_id <= 1003.");
    assert_eq!(numbers(&engine, "age"), [49.0, 59.0, 75.0].map(Some));
}

#[test]
fn string_and_numeric_declare_variables() {
    let engine = survey("STRING code1 code2 (A8) / memo (A40).\nNUMERIC score (F5.1) / flag.");
    let data = engine.dataset().unwrap();
    assert_eq!(data.variable("code2").unwrap().format(), "A8");
    assert_eq!(data.variable("memo").unwrap().string_width(), Some(40));
    assert_eq!(text(&engine, "memo", 1), "");
    assert_eq!(data.variable("score").unwrap().format(), "F5.1");
    assert_eq!(data.variable("flag").unwrap().format(), "F8.2");
    assert_eq!(count(&engine, "score", None), 200);

    let mut engine = loaded("survey_basic.sav");
    let message = try_run(&mut engine, "NUMERIC fresh age.").unwrap_err();
    assert_eq!(message, "variable age already exists");
    assert!(engine.dataset().unwrap().variable("fresh").is_err());
    assert_eq!(error("STRING plan (A5)."), "variable plan already exists");
}

#[test]
fn do_if_runs_the_first_true_branch_and_stops_at_a_missing_condition() {
    let engine = survey(
        "DO IF (q1_satisfaction > 3).
COMPUTE g = 1.
ELSE IF (q2_recommend > 5).
COMPUTE g = 2.
ELSE IF (monthly_spend > 100).
COMPUTE g = 3.
ELSE.
COMPUTE g = 4.
END IF.",
    );
    // case 5: q1 is 3 and q2 is user-missing; case 8: q1 is user-missing;
    // case 12: q1 is 2, q2 is 0 and monthly_spend is missing
    let first: Vec<Option<f64>> = numbers(&engine, "g")[..5].to_vec();
    assert_eq!(first, [Some(2.0), Some(1.0), Some(1.0), Some(1.0), None]);
    assert_eq!(number(&engine, "g", 8), None);
    assert_eq!(number(&engine, "g", 12), None);
    let counts = [Some(1.0), Some(2.0), Some(3.0), Some(4.0), None].map(|v| count(&engine, "g", v));
    assert_eq!(counts, [103, 55, 4, 4, 34]);
}

#[test]
fn do_if_blocks_nest_and_keep_their_cases() {
    let mut engine = loaded("survey_basic.sav");
    assert!(engine.active_cases().is_none());
    try_run(&mut engine, "DO IF (age < 30).").unwrap();
    // ages 49 and, in case 7, 25
    let active = engine.active_cases().unwrap();
    assert_eq!((active.len(), active[0], active[6]), (200, false, true));
    try_run(
        &mut engine,
        "COMPUTE age = 99.
ELSE IF (age > 60).
COMPUTE g = 2.
DO IF (gender = 2).
COMPUTE h = 1.
ELSE.
IF (region = 4) h = 2.
END IF.
ELSE.
COMPUTE g = 3.
END IF.",
    )
    .unwrap();
    assert!(engine.active_cases().is_none());
    engine.finish().unwrap();
    // case 7 was 25: it took the first branch, and its new age does not take it into the second
    assert_eq!(number(&engine, "age", 7), Some(99.0));
    assert_eq!(number(&engine, "g", 7), None);
    // case 1: 49; case 3: 75, female; case 6: 83, female; case 12: 84
    assert_eq!(number(&engine, "g", 1), Some(3.0));
    assert_eq!(number(&engine, "g", 3), Some(2.0));
    assert_eq!(number(&engine, "h", 3), Some(1.0));
    assert_eq!(number(&engine, "h", 1), None);
}

#[test]
fn do_if_errors() {
    assert_eq!(error("ELSE."), "ELSE without DO IF");
    assert_eq!(error("ELSE IF (age > 1)."), "ELSE IF without DO IF");
    assert_eq!(error("END IF."), "END IF without DO IF");
    let message = error("DO IF (age > 1).\nELSE.\nELSE IF (age > 2).");
    assert!(message.starts_with("ELSE IF after ELSE"), "{message}");
    let message = error("DO IF (age > 1).\nSELECT IF age > 2.");
    assert!(message.contains("inside DO IF or LOOP"), "{message}");

    let mut engine = loaded("survey_basic.sav");
    try_run(&mut engine, "DO IF (age > 1).\nCOMPUTE x = 1.").unwrap();
    let message = engine.finish().unwrap_err().to_string();
    assert!(message.starts_with("DO IF without END IF"), "{message}");
    // a failed DO IF opens no block
    let mut engine = loaded("survey_basic.sav");
    try_run(&mut engine, "DO IF (nothing > 1).").unwrap_err();
    engine.finish().unwrap();
}

#[test]
fn a_value_error_is_reported_only_for_the_cases_that_use_it() {
    // region is 1 to 5, so it is no valid operand of AND except where it is 1
    let message = error("IF (region AND q5_1) x = 1.");
    assert!(message.contains("must be 0 or 1"), "{message}");
    survey("DO IF (region = 1).\nIF (region AND q5_1) x = 1.\nEND IF.");
    survey("IF (region = 1) x = region AND q5_1.");
    let message = error("IF (age) x = 1.");
    assert!(message.contains("a condition must be 0 or 1"), "{message}");
}

#[test]
fn errors_name_what_is_wrong() {
    for (source, expected) in [
        ("COMPUTE r = agee + 1.", "unknown variable agee"),
        (
            "COMPUTE r = SUM(age TO nowhere).",
            "unknown variable nowhere",
        ),
        ("COMPUTE r = FOO(age).", "unknown function FOO"),
        (
            "COMPUTE r = APPLYMODEL(m, 'predict').",
            "function APPLYMODEL is not supported",
        ),
        (
            "COMPUTE r = CDF.NORMAL(age, 0).",
            "wrong number of arguments for CDF.NORMAL: expected CDF.NORMAL(x, mean, sd), got 2",
        ),
        (
            "COMPUTE r = DATEDIFF(age, age, 'fortnights').",
            "the unit of DATEDIFF must be years, quarters, months, weeks, days, hours, minutes \
             or seconds, not 'fortnights'",
        ),
        (
            "COMPUTE r = DATESUM(age, 1, 'days', 'nearest').",
            "the method of DATESUM must be 'rollover' or 'closest', not 'nearest'",
        ),
        (
            "COMPUTE r = DATEDIFF(age, age, plan).",
            "the unit of DATEDIFF must be a quoted word such as 'days'",
        ),
        (
            "STRING s (A8).\nCOMPUTE s = STRING(age, A8).",
            "argument 2 of STRING must be a format such as F8.2",
        ),
        (
            "COMPUTE r = NUMBER('1', RBHEX8).",
            "argument 2 of NUMBER must be a format such as F8.2",
        ),
        (
            "STRING s (A8).\nCOMPUTE s = VALUELABEL(age + 1).",
            "the argument of VALUELABEL must be a variable name",
        ),
        (
            "STRING s (A8).\nCOMPUTE s = NTRIM(CONCAT(plan)).",
            "the argument of NTRIM must be a variable name",
        ),
        (
            "COMPUTE r = MIN(plan, age).",
            "argument 1 of MIN must be a number, but variable plan is a string",
        ),
        ("COMPUTE r = $today.", "unknown system variable $TODAY"),
        (
            "COMPUTE r = MOD(age).",
            "wrong number of arguments for MOD: expected MOD(number, divisor), got 1",
        ),
        (
            "COMPUTE r = SD(age).",
            "SD needs at least 2 arguments, got 1",
        ),
        (
            "COMPUTE r = ABS(plan).",
            "argument 1 of ABS must be a number, but variable plan is a string",
        ),
        (
            "COMPUTE r = LENGTH(age).",
            "argument 1 of LENGTH must be a string, but variable age is a number",
        ),
        (
            "COMPUTE r = plan + 1.",
            "the left operand of + must be a number, but variable plan is a string",
        ),
        (
            "COMPUTE r = age = 'x'.",
            "= cannot compare a number with a string: variable age is a number, 'x' is a string",
        ),
        (
            "COMPUTE r = SYSMIS(plan).",
            "argument 1 of SYSMIS must be a number, but variable plan is a string",
        ),
        (
            "COMPUTE r = VALUE(age + 1).",
            "the argument of VALUE must be a variable name",
        ),
        (
            "COMPUTE r = SUM(q5_5 TO q5_1).",
            "the first variable must come before the second",
        ),
        (
            "SELECT IF plan.",
            "a condition must be a number, but variable plan is a string",
        ),
        (
            "COMPUTE label = 'x'.",
            "declare it first, for example STRING label (A20)",
        ),
        (
            "COMPUTE plan = 1.",
            "plan is a string variable, but the expression gives a number",
        ),
        (
            "COMPUTE age = 'x'.",
            "age is a numeric variable, but the expression gives a string",
        ),
    ] {
        let message = error(source);
        assert!(message.contains(expected), "{source}: {message}");
    }
    let message = try_run(&mut Engine::default(), "COMPUTE r = 1.").unwrap_err();
    assert!(message.contains("GET FILE"), "{message}");
    // a type error is found even when there is no case to evaluate
    let mut empty = loaded("empty.sav");
    let message = try_run(&mut empty, "COMPUTE r = name + 1.").unwrap_err();
    assert!(message.contains("variable name is a string"), "{message}");
    try_run(&mut empty, "COMPUTE r = id + 1.\nSELECT IF r > 1.").unwrap();
}

// COUNT inside DO IF is our extension: the reference program rejects it there.
// gender is 1 1 2 3 2 2 2 2 2 1 1 2 and region 2 4 4 3 2 3 2 5 4 2 2 2 in the first twelve cases.
#[test]
fn recode_and_count_change_only_the_cases_of_the_open_branch() {
    let engine = survey(
        "DO IF (gender = 1).
RECODE region (1 THRU 5=0).
COUNT c = q5_1 (1).
END IF.",
    );
    let first = |name: &str| numbers(&engine, name)[..12].to_vec();
    let some = |values: [f64; 12]| values.map(Some).to_vec();
    assert_eq!(
        first("region"),
        some([0., 0., 4., 3., 2., 3., 2., 5., 4., 0., 0., 2.])
    );
    let c = first("c");
    assert_eq!(
        (c[0], c[1], c[2], c[9]),
        (Some(1.0), Some(0.0), None, Some(0.0))
    );
}

// age is 49 59 75 in the first three cases and plan BASIC PREMIUM BASIC.
#[test]
fn casenum_counts_cases_from_one_so_one_case_can_be_changed() {
    let engine = survey(
        "COMPUTE n = $CASENUM.
IF ($CASENUM = 2) age = 33.
IF ($casenum = 3) plan = 'GOLD'.
IF ($CASENUM = 1) monthly_spend = $SYSMIS.",
    );
    assert_eq!(
        numbers(&engine, "n")[..3],
        [Some(1.0), Some(2.0), Some(3.0)]
    );
    assert_eq!(number(&engine, "n", 200), Some(200.0));
    let age: Vec<_> = (1..=3).map(|case| number(&engine, "age", case)).collect();
    assert_eq!(age, [Some(49.0), Some(33.0), Some(75.0)]);
    assert_eq!(text(&engine, "plan", 3), "GOLD");
    assert_eq!(text(&engine, "plan", 1), "BASIC");
    assert_eq!(number(&engine, "monthly_spend", 1), None);
    assert_eq!(number(&engine, "monthly_spend", 2), Some(127.1));
}

#[test]
fn system_variables_give_today_now_and_the_page_size() {
    let today = |engine: &Engine| number(engine, "day", 1).unwrap();
    let mut engine = Engine::default();
    let program = "DATA LIST FREE /x.\nBEGIN DATA\n4 7\nEND DATA.\n\
                   STRING short (A9) / long (A11).\n\
                   COMPUTE day = $JDATE.\nCOMPUTE now = $TIME.\n\
                   COMPUTE short = $date.\nCOMPUTE long = $DATE11.\n\
                   COMPUTE same = $DATE11 = STRING($JDATE * 86400, DATE11).\n\
                   COMPUTE inside = $TIME >= $JDATE * 86400 AND $TIME < ($JDATE + 1) * 86400.\n\
                   COMPUTE len = $LENGTH.\nCOMPUTE wid = $WIDTH.\n\
                   SET LENGTH=NONE WIDTH=132.\nCOMPUTE len2 = $LENGTH.\nCOMPUTE wid2 = $WIDTH.";
    let before = chrono::Local::now().date_naive();
    try_run(&mut engine, program).unwrap();
    let after = chrono::Local::now().date_naive();
    // day 1 is 15 October 1582
    let start = chrono::NaiveDate::from_ymd_opt(1582, 10, 14).unwrap();
    let day = today(&engine);
    let days = |d: chrono::NaiveDate| (d - start).num_days() as f64;
    assert!(day == days(before) || day == days(after), "{day}");
    assert_eq!(numbers(&engine, "inside"), [Some(1.0), Some(1.0)]);
    assert!(number(&engine, "now", 2).unwrap() >= day * 86_400.0);
    let on = start + chrono::Days::new(day as u64);
    let long = on.format("%d-%b-%Y").to_string().to_uppercase();
    assert_eq!(text(&engine, "long", 2), long);
    assert_eq!(
        text(&engine, "short", 1),
        on.format("%d-%b-%y").to_string().to_uppercase()
    );
    assert_eq!(numbers(&engine, "same"), [Some(1.0), Some(1.0)]);
    assert_eq!(numbers(&engine, "len"), [Some(59.0), Some(59.0)]);
    assert_eq!(numbers(&engine, "wid"), [Some(80.0), Some(80.0)]);
    assert_eq!(numbers(&engine, "len2"), [None, None]);
    assert_eq!(numbers(&engine, "wid2"), [Some(132.0), Some(132.0)]);
}

#[test]
fn a_function_name_may_be_shortened_to_three_letters_that_start_only_it() {
    let mut engine = Engine::default();
    let data = "DATA LIST FREE /x.\nBEGIN DATA\n1 . 3\nEND DATA.\n";
    let syntax = "COMPUTE y = 0.\nIF (sys(x)) y = 1.\nCOMPUTE n = NVAL(x, 2).\n\
                  COMPUTE m = mea(x, 5).";
    try_run(&mut engine, &format!("{data}{syntax}")).unwrap();
    assert_eq!(numbers(&engine, "y"), [Some(0.0), Some(1.0), Some(0.0)]);
    assert_eq!(numbers(&engine, "n"), [Some(2.0), Some(1.0), Some(2.0)]);
    assert_eq!(numbers(&engine, "m"), [Some(3.0), Some(5.0), Some(4.0)]);
    for (syntax, expected) in [
        // STR starts STRING and STRUNC, SY is too short
        ("COMPUTE z = STR(x, F2.0).", "unknown function STR"),
        ("COMPUTE z = SY(x).", "unknown function SY"),
    ] {
        let message = try_run(&mut engine, syntax).unwrap_err();
        assert_eq!(message, expected, "{syntax}");
    }
}

fn near(actual: Option<f64>, expected: f64) {
    let actual = actual.expect("a value, not missing");
    assert!((actual - expected).abs() <= 1e-12, "{actual} vs {expected}");
}

#[test]
fn trigonometric_and_gamma_functions() {
    near(constant("LNGAMMA(0.5)"), std::f64::consts::PI.sqrt().ln());
    near(constant("LNGAMMA(1)"), 0.0);
    close(constant("LNGAMMA(5)"), 24f64.ln());
    assert_eq!(constant("LNGAMMA(0)"), None);
    assert_eq!(constant("LNGAMMA(-1.5)"), None);
    near(constant("SIN(0)"), 0.0);
    near(constant("COS(0)"), 1.0);
    near(constant("TAN(0)"), 0.0);
    near(constant("ARSIN(1)"), std::f64::consts::FRAC_PI_2);
    near(constant("ARCOS(-1)"), std::f64::consts::PI);
    near(constant("ARTAN(1)"), std::f64::consts::FRAC_PI_4);
    assert_eq!(constant("ARSIN(1.5)"), None);
    assert_eq!(constant("ARCOS(-2)"), None);
    assert_eq!(constant("SIN($SYSMIS)"), None);
}

#[test]
fn median_and_string_minimum_and_maximum() {
    assert_eq!(constant("MEDIAN(1, 5, 2, 8)"), Some(3.5));
    assert_eq!(constant("MEDIAN(3, $SYSMIS, 1, 2)"), Some(2.0));
    assert_eq!(constant("MEDIAN.3(1, $SYSMIS, 8)"), None);
    assert_eq!(constant("MEDIAN.2(1, $SYSMIS, 8)"), Some(4.5));
    // a .n larger than the number of arguments makes the result missing
    assert_eq!(constant("MEAN.4(1, 2)"), None);
    assert_eq!(constant_text("MIN('b', 'ab', 'c')"), "ab");
    assert_eq!(constant_text("MAX('b', 'ab', 'c')"), "c");
    // the shorter string counts as padded with blanks: 'ab' sorts before 'ab!'
    assert_eq!(constant_text("MAX('ab!', 'ab')"), "ab!");
    let engine = survey("STRING s (A8).\nCOMPUTE s = MIN(plan, 'C').");
    assert_eq!(text(&engine, "s", 1), "BASIC");
}

#[test]
fn distribution_functions() {
    use std::f64::consts::{E, PI};
    close(constant("CDF.NORMAL(1.96, 0, 1)"), 0.975_002_104_851_780);
    close(constant("CDF.NORMAL(13, 10, 2)"), 0.933_192_798_731_141_9);
    close(constant("IDF.NORMAL(0.975, 0, 1)"), 1.959_963_984_540_054);
    close(constant("PDF.NORMAL(0, 0, 1)"), 1.0 / (2.0 * PI).sqrt());
    near(constant("CDFNORM(0)"), 0.5);
    near(constant("PROBIT(0.5)"), 0.0);
    close(constant("PROBIT(0.025)"), -1.959_963_984_540_054);
    close(constant("CDF.EXP(1, 2)"), 1.0 - (-2f64).exp());
    close(constant("IDF.EXP(0.5, 1)"), 2f64.ln());
    close(constant("PDF.POISSON(2, 3)"), 4.5 * (-3f64).exp());
    near(constant("CDF.BINOM(1, 3, 0.5)"), 0.5);
    near(constant("PDF.BINOM(2, 4, 0.5)"), 0.375);
    near(constant("CDF.GEOM(2, 0.5)"), 0.75);
    close(constant("PDF.HYPER(1, 4, 2, 2)"), 4.0 / 6.0);
    near(constant("CDF.UNIFORM(0.25, 0, 1)"), 0.25);
    close(constant("IDF.UNIFORM(0.3, 2, 4)"), 2.6);
    near(constant("CDF.LOGISTIC(0, 0, 1)"), 0.5);
    close(constant("CDF.CAUCHY(1, 0, 1)"), 0.75);
    close(constant("IDF.CAUCHY(0.75, 0, 1)"), 1.0);
    near(constant("CDF.T(0, 5)"), 0.5);
    close(constant("CDF.BVNOR(0, 0, 0)"), 0.25);
    close(constant("SIG.CHISQ(2, 2)"), 1.0 / E);
    close(constant("SIG.F(1, 2, 2)"), 0.5);
    close(constant("IDF.CHISQ(0.95, 3)"), 7.814_727_903_251_178);
    close(constant("NCDF.CHISQ(2, 2, 0)"), 1.0 - 1.0 / E);
    close(constant("NPDF.T(0, 1, 0)"), 1.0 / PI);
    // a parameter or value out of range, or a missing argument, is system-missing
    assert_eq!(constant("CDF.NORMAL(0, 0, -1)"), None);
    assert_eq!(constant("IDF.NORMAL(1.5, 0, 1)"), None);
    assert_eq!(constant("CDF.NORMAL($SYSMIS, 0, 1)"), None);
    assert_eq!(constant("PROBIT(0)"), None);
    assert_eq!(constant("PROBIT(1)"), None);
    assert_eq!(constant("CDF.BINOM(1, 2.5, 0.5)"), None);
    assert_eq!(constant("PDF.BETA(0.5, 0, 1)"), None);
    // x must be a value the distribution takes: the ranges are closed, discrete ones whole
    assert_eq!(constant("CDF.EXP(-1, 2)"), None);
    assert_eq!(constant("SIG.CHISQ(-1, 2)"), None);
    assert_eq!(constant("CDF.UNIFORM(81, 18, 80)"), None);
    near(constant("CDF.UNIFORM(80, 18, 80)"), 1.0);
    near(constant("CDF.PARETO(50, 50, 2)"), 0.0);
    assert_eq!(constant("CDF.PARETO(49, 50, 2)"), None);
    assert_eq!(constant("PDF.BINOM(2.5, 4, 0.5)"), None);
    assert_eq!(constant("CDF.BINOM(5, 4, 0.5)"), None);
    assert_eq!(constant("CDF.POISSON(1.5, 2)"), None);
    assert_eq!(constant("CDF.GEOM(0, 0.5)"), None);
    assert_eq!(constant("CDF.HYPER(7, 20, 6, 8)"), None);
    near(constant("CDF.HYPER(6, 20, 6, 8)"), 1.0);
    // IDF at an end of the range: its value where finite (R qchisq(0, 3) = 0, qlnorm(0) = 0),
    // system-missing where the quantile is infinite (qchisq(1, 3), qt(0, 3)), never the point
    // where a search stopped (lab/oracles/matrix-f3)
    assert_eq!(constant("IDF.CHISQ(0, 3)"), Some(0.0));
    assert_eq!(constant("IDF.LNORMAL(0, 1, 1)"), Some(0.0));
    assert_eq!(constant("IDF.CHISQ(1, 3)"), None);
    assert_eq!(constant("IDF.F(1, 2, 3)"), None);
    assert_eq!(constant("IDF.T(1, 3)"), None);
    assert_eq!(constant("IDF.T(0, 3)"), None);
    assert_eq!(constant("IDF.SMOD(1, 3, 12)"), None);
}

#[test]
fn date_aggregation_and_conversion() {
    // 14 March 2011 is day 156 475 after 14 October 1582; 07:18:45 and 2.25 days
    assert_eq!(constant("DATE.DMY(14, 3, 2011)"), Some(13_519_440_000.0));
    assert_eq!(constant("DATE.MDY(3, 14, 2011)"), Some(13_519_440_000.0));
    assert_eq!(constant("DATE.MOYR(3, 2011)"), Some(13_518_316_800.0));
    assert_eq!(constant("TIME.HMS(7, 18, 45)"), Some(26_325.0));
    assert_eq!(constant("TIME.DAYS(2.25)"), Some(194_400.0));
    assert_eq!(constant("TIME.HMS(25.5)"), Some(91_800.0));
    assert_eq!(constant("TIME.HMS(0, 90, 25.5)"), Some(5_425.5));
    assert_eq!(constant("TIME.HMS(25.5, 30)"), None);
    assert_eq!(constant("TIME.HMS(25, 90)"), None);
    assert_eq!(constant("TIME.HMS(-1, 30, 5)"), None);
    assert_eq!(constant("TIME.HMS(1, $SYSMIS)"), None);
    let same = |a: &str, b: &str| assert_eq!(constant(a), constant(b), "{a} = {b}");
    same("DATE.QYR(2, 2004)", "DATE.DMY(1, 4, 2004)");
    same("DATE.WKYR(53, 2003)", "DATE.DMY(31, 12, 2003)");
    same("DATE.YRDAY(2003, 366)", "DATE.DMY(1, 1, 2004)");
    same("DATE.MOYR(13, 2003)", "DATE.DMY(1, 1, 2004)");
    assert_eq!(constant("DATE.QYR(5, 2003)"), None);
    assert_eq!(constant("DATE.WKYR(54, 2003)"), None);
    assert_eq!(constant("DATE.YRDAY(2004, 0)"), None);
    assert_eq!(constant("DATE.MOYR(0, 2003)"), None);
    assert_eq!(constant("YRMODA(1990, 3, 0)"), Some(148_791.0));
    assert_eq!(constant("YRMODA(90, 13, 1)"), Some(149_098.0));
    assert_eq!(constant("YRMODA(1582, 10, 15)"), Some(1.0));
    assert_eq!(constant("YRMODA(1582, 10, 14)"), None);
    assert_eq!(constant("YRMODA(47517, 1, 1)"), None);
    assert_eq!(constant("YRMODA(1990, 1, 32)"), None);
    assert_eq!(constant("CTIME.DAYS(129600)"), Some(1.5));
    assert_eq!(constant("CTIME.HOURS(86400)"), Some(24.0));
    assert_eq!(constant("CTIME.MINUTES(2700)"), Some(45.0));
    assert_eq!(constant("CTIME.SECONDS(5.5)"), Some(5.5));
}

#[test]
fn date_extraction() {
    // 6 August 2009 at 16:41:37, a Thursday, day 218 of its year
    let at = "(DATE.DMY(6, 8, 2009) + 60097)";
    let part = |f: &str| constant(&format!("XDATE.{f}({at})"));
    assert_eq!(part("DATE"), constant("DATE.DMY(6, 8, 2009)"));
    assert_eq!(part("TIME"), Some(60_097.0));
    assert_eq!(part("HOUR"), Some(16.0));
    assert_eq!(part("MINUTE"), Some(41.0));
    assert_eq!(part("SECOND"), Some(37.0));
    assert_eq!(part("WKDAY"), Some(5.0));
    assert_eq!(part("JDAY"), Some(218.0));
    assert_eq!(part("WEEK"), Some(32.0));
    assert_eq!(part("QUARTER"), Some(3.0));
    assert_eq!(part("YEAR"), Some(2009.0));
    assert_eq!(part("MONTH"), Some(8.0));
    assert_eq!(part("MDAY"), Some(6.0));
    assert_eq!(constant("XDATE.WEEK(DATE.DMY(31, 12, 2004))"), Some(53.0));
    assert_eq!(constant("XDATE.TDAY(129600)"), Some(1.0));
    // a negative time splits into parts with its sign: -1:30:00 and -0:01:30.5
    assert_eq!(constant("XDATE.HOUR(-5400)"), Some(-1.0));
    assert_eq!(constant("XDATE.MINUTE(-5400)"), Some(-30.0));
    assert_eq!(constant("XDATE.MINUTE(-90.5)"), Some(-1.0));
    assert_eq!(constant("XDATE.SECOND(-90.5)"), Some(-30.5));
    assert_eq!(constant("XDATE.TDAY(-90000)"), Some(-1.0));
    assert_eq!(constant("XDATE.TIME(-90000)"), Some(-3600.0));
    // a calendar part of a value that is no date is missing
    assert_eq!(constant("XDATE.WKDAY(0)"), None);
    assert_eq!(constant("XDATE.JDAY($SYSMIS)"), None);
}

#[test]
fn date_differences_and_sums() {
    let diff = |a: &str, b: &str, unit: &str| {
        constant(&format!("DATEDIFF(DATE.MDY({a}), DATE.MDY({b}), '{unit}')"))
    };
    // whole units only: a day short of three years is two
    assert_eq!(diff("3, 11, 2012", "3, 11, 2009", "years"), Some(3.0));
    assert_eq!(diff("3, 10, 2012", "3, 11, 2009", "years"), Some(2.0));
    assert_eq!(diff("8, 2, 2012", "8, 3, 2011", "years"), Some(0.0));
    assert_eq!(diff("5, 21, 2015", "2, 21, 2015", "months"), Some(3.0));
    assert_eq!(diff("5, 20, 2015", "2, 21, 2015", "months"), Some(2.0));
    assert_eq!(diff("9, 1, 2019", "7, 4, 2019", "Days"), Some(59.0));
    assert_eq!(diff("4, 1, 2018", "10, 1, 2019", "quarter"), Some(-6.0));
    assert_eq!(diff("6, 30, 2020", "5, 12, 2020", "weeks"), Some(7.0));
    assert_eq!(constant("DATEDIFF(5400, 0, 'hours')"), Some(1.0));
    assert_eq!(constant("DATEDIFF(0, 5400, 'minutes')"), Some(-90.0));
    assert_eq!(constant("DATEDIFF($SYSMIS, 0, 'seconds')"), None);
    assert_eq!(constant("DATEDIFF(5400, 0, 'months')"), None);

    let sum = |date: &str, rest: &str| constant(&format!("DATESUM(DATE.MDY({date}), {rest})"));
    let mdy = |date: &str| constant(&format!("DATE.MDY({date})"));
    assert_eq!(
        sum("2, 29, 2012", "1, 'years', 'rollover'"),
        mdy("3, 1, 2013")
    );
    assert_eq!(
        sum("2, 29, 2012", "1, 'years', 'closest'"),
        mdy("2, 28, 2013")
    );
    assert_eq!(sum("2, 29, 2012", "1.5, 'years'"), mdy("2, 28, 2013"));
    assert_eq!(
        sum("10, 31, 2017", "1, 'months', 'rollover'"),
        mdy("12, 1, 2017")
    );
    assert_eq!(
        sum("3, 30, 2016", "-1, 'months', 'rollover'"),
        mdy("3, 1, 2016")
    );
    assert_eq!(sum("3, 30, 2016", "-1, 'months'"), mdy("2, 29, 2016"));
    assert_eq!(sum("6, 30, 2016", "-1, 'months'"), mdy("5, 30, 2016"));
    assert_eq!(sum("8, 31, 2016", "1, 'quarters'"), mdy("11, 30, 2016"));
    assert_eq!(sum("1, 5, 2016", "-2, 'weeks'"), mdy("12, 22, 2015"));
    assert_eq!(
        sum("3, 10, 2016", "1.5, 'days'"),
        mdy("3, 11, 2016").map(|d| d + 43_200.0)
    );
    assert_eq!(constant("DATESUM(60, 2, 'minutes')"), Some(180.0));
    assert_eq!(constant("DATESUM($SYSMIS, 2, 'days')"), None);
}

#[test]
fn string_searching_padding_and_trimming() {
    assert_eq!(constant("CHAR.INDEX('abcabc', 'cb', 1)"), Some(2.0));
    assert_eq!(constant("INDEX('abcabc', 'xbca', 2)"), Some(3.0));
    assert_eq!(constant("INDEX('abcabc', 'abc', 2)"), None);
    assert_eq!(constant("INDEX('abcabc', 'a', $SYSMIS)"), None);
    assert_eq!(constant("RINDEX('abcabc', 'abc')"), Some(4.0));
    assert_eq!(constant("CHAR.RINDEX('abcabc', 'ab', 1)"), Some(5.0));
    assert_eq!(constant("RINDEX('abcabc', 'x')"), Some(0.0));
    assert_eq!(constant("CHAR.RINDEX('äbä', 'ä')"), Some(3.0));
    assert_eq!(constant_text("LPAD('ab', 6, 'xy')"), "xyxyab");
    assert_eq!(constant_text("LPAD('ab', 5, 'xy')"), "xyab");
    assert_eq!(constant_text("CONCAT(RPAD('ab', 5, '*'), '|')"), "ab***|");
    assert_eq!(constant_text("CONCAT(CHAR.LPAD('äb', 4), '|')"), "  äb|");
    assert_eq!(constant_text("CONCAT(CHAR.RPAD('ab', 1), '|')"), "ab|");
    // a missing or invalid length gives the null string
    assert_eq!(constant_text("CONCAT(LPAD('ab', $SYSMIS), '|')"), "|");
    assert_eq!(constant_text("CONCAT(RPAD('ab', 0), '|')"), "|");
    assert_eq!(constant_text("CONCAT(RPAD('ab', 3.5), '|')"), "|");
    assert_eq!(constant_text("LTRIM('aab', 'a')"), "b");
    assert_eq!(constant_text("RTRIM('abcc', 'c')"), "ab");
    assert_eq!(constant_text("CONCAT(RTRIM('abc', 'bc'), '|')"), "|");
    let engine = survey(
        "STRING s t (A12).\nCOMPUTE s = CONCAT('[', NTRIM(plan), ']').\n\
         COMPUTE t = CONCAT('[', RTRIM(plan, ' '), ']').\nCOMPUTE n = CHAR.LENGTH(plan).\n\
         COMPUTE w = LENGTH(plan).",
    );
    assert_eq!(text(&engine, "s", 1), "[BASIC     ]");
    assert_eq!(text(&engine, "t", 1), "[BASIC]");
    assert_eq!(number(&engine, "n", 1), Some(5.0));
    assert_eq!(number(&engine, "w", 1), Some(5.0));
}

#[test]
fn string_replacing_cutting_and_conversion() {
    assert_eq!(constant_text("REPLACE('abcabc', 'a', 'x')"), "xbcxbc");
    assert_eq!(constant_text("REPLACE('abcabc', 'a', 'x', 1)"), "xbcabc");
    assert_eq!(constant_text("REPLACE('abcabc', 'bc', '')"), "aa");
    assert_eq!(constant_text("REPLACE('abcabc', '', 'z')"), "abcabc");
    assert_eq!(
        constant_text("CONCAT(REPLACE('abc', 'a', 'x', -1), '|')"),
        "|"
    );
    assert_eq!(constant_text("CONCAT(STRUNC('abc  d', 4), '|')"), "abc|");
    // two bytes cut the two-byte ä, which goes as a whole
    assert_eq!(constant_text("CONCAT(STRUNC('aäb', 2), '|')"), "a|");
    assert_eq!(constant_text("CONCAT(STRUNC('ab', $SYSMIS), '|')"), "|");
    assert_eq!(constant("CHAR.MBLEN('aäb', 2)"), Some(2.0));
    assert_eq!(constant("MBLEN.BYTE('aäb', 3)"), Some(2.0));
    assert_eq!(constant("MBLEN.BYTE('aäb', 4)"), Some(1.0));
    assert_eq!(constant("MBLEN.BYTE('aäb', 5)"), None);
    assert_eq!(constant_text("NORMALIZE('e\u{301}')"), "\u{e9}");
    assert_eq!(constant("LENGTH(NORMALIZE('e\u{301}'))"), Some(2.0));
    let engine =
        survey("STRING r p (A20).\nCOMPUTE r = VALUELABEL(region).\nCOMPUTE p = VALUELABEL(plan).");
    assert_eq!(text(&engine, "r", 1), "South");
    assert_eq!(text(&engine, "p", 1), "");
    // NUMBER and STRING with formats other than F
    assert_eq!(constant("NUMBER('1,234.5', COMMA8.1)"), Some(1234.5));
    assert_eq!(
        constant("NUMBER('28-OCT-2006', DATE11)"),
        Some(13_381_372_800.0)
    );
    assert_eq!(
        constant("NUMBER('10/28/2006', ADATE10)"),
        Some(13_381_372_800.0)
    );
    assert_eq!(constant("NUMBER('0012', N4)"), Some(12.0));
    assert_eq!(constant("NUMBER('12a', N4)"), None);
    assert_eq!(constant("NUMBER('15%', PCT4)"), Some(15.0));
    assert_eq!(constant_text("STRING(12, N4)"), "0012");
    assert_eq!(constant_text("STRING(-1.5, F5.2)"), "-1.50");
    assert_eq!(constant_text("STRING(1234.5, COMMA9.1)"), "  1,234.5");
    assert_eq!(constant_text("STRING(13381372800, DATE11)"), "28-OCT-2006");
    assert_eq!(constant_text("STRING(86070, TIME8)"), "23:54:30");
}

// RECODE (CONVERT) (Command Syntax Reference, RECODE, CONVERT keyword): at its place among the
// specifications it turns a string that reads as a number (F format) into that number and a
// blank one into system-missing, even if a later specification names blanks; any other string
// goes on to the specifications after it, or becomes system-missing.
#[test]
fn recode_convert_reads_numbers_at_its_place() {
    let mut engine = Engine::default();
    try_run(
        &mut engine,
        "DATA LIST LIST /s (A8).\nBEGIN DATA\n\" 12 \"\n\"-3.5\"\n\"1E2\"\n\"\"\n\"x\"\n\"-\"\n\"0\"\n\
         \"1 2\"\nEND DATA.\n\
         RECODE s (CONVERT) ('-'=11) ('0'=10) (' '=99) INTO a.\n\
         RECODE s ('0'=10) (CONVERT) ('x'=7) INTO b.\n\
         RECODE s ('x'=7) (CONVERT) (ELSE=5) INTO c.",
    )
    .unwrap();
    let n = Some;
    assert_eq!(
        numbers(&engine, "a"),
        [
            n(12.0),
            n(-3.5),
            n(100.0),
            None,
            None,
            n(11.0),
            n(0.0),
            None
        ]
    );
    assert_eq!(
        numbers(&engine, "b"),
        [
            n(12.0),
            n(-3.5),
            n(100.0),
            None,
            n(7.0),
            None,
            n(10.0),
            None
        ]
    );
    assert_eq!(
        numbers(&engine, "c"),
        [
            n(12.0),
            n(-3.5),
            n(100.0),
            None,
            n(7.0),
            n(5.0),
            n(0.0),
            n(5.0)
        ]
    );
    // CONVERT reads strings: a numeric source is an error
    assert!(
        try_run(&mut engine, "RECODE a (CONVERT) INTO d.")
            .unwrap_err()
            .contains("numeric")
    );
}
