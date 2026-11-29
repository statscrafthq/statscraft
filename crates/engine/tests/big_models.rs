//! Models with more parameters than a dense fit can hold, in every procedure that builds the
//! design as a dense matrix. A UNIANOVA of two factors of 200
//! levels over 20,000 cases had a column for each of about 19,000 level combinations, a row of
//! them for every case and cross-products as wide as they are long (about 14 GB), and was killed
//! when the machine ran out of memory; a NOMREG with a factor of 1,500 levels against one of
//! 1,200 categories had 1,800,000 parameters. Each now stops at once with an error that says
//! why. A factor of a hundred levels still fits. Invented data.

use statscraft_data::Dataset;
use statscraft_engine::Engine;
use statscraft_syntax::parse;

/// `cases` cases: a response, a factor of `a` levels and one of `b` levels, by a fixed
/// scramble so every combination of levels is different. Built as columns, not as text: the
/// parser is not what these tests are about.
fn data(cases: usize, a: usize, b: usize) -> Dataset {
    let column = |f: &dyn Fn(usize) -> f64| (0..cases).map(|i| Some(f(i))).collect::<Vec<_>>();
    let mut data = Dataset::new(cases);
    for (name, values) in [
        ("y", column(&|i| (i * 31 % 17) as f64 / 3.0)),
        ("f1", column(&|i| (1 + i % a) as f64)),
        ("f2", column(&|i| (1 + (i * 7 + i / a) % b) as f64)),
        ("o", column(&|i| (1 + i % 4) as f64)),
        ("w", column(&|_| 1.0)),
    ] {
        data.set_numeric_values(name, values).unwrap();
    }
    data
}

/// The message of the first command of `source` that fails on the data.
fn error_of(data: Dataset, source: &str) -> String {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::with_dataset(Some(data));
    for command in &commands {
        if let Err(error) = engine.execute(&command.command) {
            return error.to_string();
        }
    }
    panic!("no error");
}

#[test]
fn a_design_too_wide_for_memory_is_refused() {
    let message = error_of(data(20_000, 200, 200), "UNIANOVA y BY f1 f2.\n");
    assert!(
        message.contains("UNIANOVA: the model has") && message.contains("more than fit in memory"),
        "{message}"
    );
}

#[test]
fn a_multinomial_model_with_too_many_parameters_is_refused() {
    let message = error_of(data(3_000, 800, 8), "NOMREG f2 BY f1.\n");
    assert!(
        message.contains("NOMREG: the model has") && message.contains("more than the 5000"),
        "{message}"
    );
}

#[test]
fn a_factor_of_a_hundred_levels_still_fits() {
    let (commands, errors) = parse("UNIANOVA y BY f1.\n");
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::with_dataset(Some(data(1_200, 120, 7)));
    for command in &commands {
        engine.execute(&command.command).expect("fits");
    }
}

/// Two factors of 200 levels over 20,000 cases make about 19,000 columns of interaction.
fn refused(command: &str, name: &str) {
    let message = error_of(data(20_000, 200, 200), command);
    assert!(
        message.starts_with(&format!("{name}: the model has"))
            && message.contains("more than fit in memory"),
        "{command}: {message}"
    );
}

#[test]
fn genlin_refuses_a_design_too_wide_for_memory() {
    refused("GENLIN y BY f1 f2 /MODEL f1 f2 f1*f2.", "GENLIN");
}

#[test]
fn mixed_refuses_fixed_and_random_designs_too_wide_for_memory() {
    refused("MIXED y BY f1 f2 /FIXED=f1 f2 f1*f2.", "MIXED");
    refused("MIXED y BY f1 f2 /FIXED=f1 /RANDOM=f1*f2.", "MIXED");
}

#[test]
fn quantile_regression_refuses_a_design_too_wide_for_memory() {
    refused(
        "QUANTILE REGRESSION y BY f1 f2 /MODEL f1 f2 f1*f2.",
        "QUANTILE REGRESSION",
    );
}

#[test]
fn plum_refuses_a_design_too_wide_for_memory() {
    refused("PLUM o BY f1 f2 /LOCATION=f1 f2 f1*f2.", "PLUM");
}

#[test]
fn pls_refuses_a_design_too_wide_for_memory() {
    refused("PLS y BY f1 f2 /MODEL f1 f2 f1*f2.", "PLS");
}

#[test]
fn varcomp_refuses_a_design_too_wide_for_memory() {
    refused(
        "VARCOMP y BY f1 f2 /RANDOM=f1 f2 /DESIGN=f1 f2 f1*f2.",
        "VARCOMP",
    );
}

#[test]
fn anova_refuses_a_design_too_wide_for_memory() {
    refused("ANOVA y BY f1(1,200) f2(1,200).", "ANOVA");
}

#[test]
fn csglm_refuses_a_design_too_wide_for_memory() {
    let dir = std::env::temp_dir().join(format!("statscraft-big-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plan = dir.join("plan.json").display().to_string();
    refused(
        &format!(
            "CSPLAN ANALYSIS /PLAN FILE='{plan}' /PLANVARS ANALYSISWEIGHT=w /DESIGN STRATA=o /ESTIMATOR TYPE=WR.\nCSGLM y BY f1 f2 /PLAN FILE='{plan}' /MODEL f1 f2 f1*f2."
        ),
        "CSGLM",
    );
}

/// 100,000 cases whose second variable has a different value for each: a continuous variable
/// taken for a factor or a dependent by mistake.
fn all_different(cases: u32) -> Dataset {
    let column = |f: &dyn Fn(u32) -> f64| (0..cases).map(|i| Some(f(i))).collect::<Vec<_>>();
    let mut data = Dataset::new(cases as usize);
    for (name, values) in [
        ("x", column(&|i| f64::from(i) * 0.37)),
        ("z", column(&|i| f64::from(i * 7919 % 100_003) / 7.0)),
        ("g", column(&|i| f64::from(1 + i % 3))),
    ] {
        data.set_numeric_values(name, values).unwrap();
    }
    data
}

#[test]
fn a_variable_with_a_value_for_every_case_is_refused_at_once() {
    // looking each case's value up in the list of those found so far took a minute at 300,000
    // cases before the refusal; a sort and a hash set take a fraction of a second. There is no
    // clock here: the quadratic version does not end, so the test does not either.
    for (command, said) in [
        ("LOGISTIC REGRESSION z WITH x.", "LOGISTIC REGRESSION"),
        ("NOMREG z WITH x.", "NOMREG"),
        ("PLUM z BY g WITH x.", "PLUM"),
        (
            "GENLIN z BY g WITH x /MODEL g x DISTRIBUTION=BINOMIAL LINK=LOGIT.",
            "GENLIN",
        ),
    ] {
        let message = error_of(all_different(100_000), command);
        assert!(message.contains(said), "{command}: {message}");
    }
}
