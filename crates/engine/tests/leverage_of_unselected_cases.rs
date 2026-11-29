//! The leverage of a case that SELECT left out of the fit is the hat value it would have if it
//! were added: h / (1 + h), where h = w x'(X'WX)^-1 x already holds the case's weight (less
//! w / (W + w) when the intercept's share is taken out). Expected values from
//! lab/oracles/leverage-unselected/leverage.R, which adds the case to the fit and reads
//! `hatvalues`.

use statscraft_data::Values;
use statscraft_engine::Engine;
use statscraft_syntax::parse;

fn saved(source: &str, name: &str) -> Vec<f64> {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in &commands {
        engine.execute(&command.command).expect("runs");
    }
    let data = engine.dataset().unwrap();
    let Values::Numeric(v) = data.variable(name).unwrap().values() else {
        panic!("{name} is not numeric")
    };
    (0..data.case_count())
        .map(|c| v.get(c).unwrap_or(f64::NAN))
        .collect()
}

const REGRESSION_DATA: &str = "DATA LIST FREE /x y g sel.\nBEGIN DATA\n\
    1.2 2.1 1 1\n2.5 3.9 2 1\n3.1 4.0 1 1\n4.8 7.2 3 1\n5.0 6.8 2 1\n6.7 9.9 1 1\n7.4 10.5 4 1\n\
    8.9 13.0 2 1\n9.5 14.0 10 0\nEND DATA.\n";

#[test]
fn regression_leverage_of_an_unselected_case_with_a_regression_weight_stays_below_one() {
    let lever = |option: &str| {
        saved(
            &format!(
                "{REGRESSION_DATA}REGRESSION /SELECT=sel EQ 1 /REGWGT=g {option} /DEPENDENT=y \
                 /METHOD=ENTER x /SAVE=LEVER(lv)."
            ),
            "lv",
        )[8]
    };
    let centred = lever("");
    assert!((centred - 0.3344626966).abs() < 1e-8, "{centred}");
    let origin = lever("/ORIGIN");
    assert!((origin - 0.6149831007).abs() < 1e-8, "{origin}");
}

#[test]
fn logistic_leverage_of_an_unselected_case_stays_below_one() {
    let lever = saved(
        "DATA LIST FREE /y x sel.\nBEGIN DATA\n\
         0 1.2 1\n0 2.5 1\n1 3.1 1\n0 4.8 1\n1 5.0 1\n1 6.7 1\n0 7.4 1\n1 8.9 1\n1 9.5 0\nEND DATA.\n\
         LOGISTIC REGRESSION y WITH x /SELECT=sel EQ 1 /CRITERIA=BCON(1E-12) /SAVE=LEVER(lv).",
        "lv",
    )[8];
    assert!((lever - 0.2894599864).abs() < 1e-6, "{lever}");
}
