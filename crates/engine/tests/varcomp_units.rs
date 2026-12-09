//! VARCOMP with a random slope on a covariate in large or small units. Invented data (33 cases,
//! 7 subjects, 3 treatments). Changing the units of x by c leaves every other component as it is
//! and divides the slope variance by c squared, for every method but MINQUE(1) (whose prior
//! weight of 1 depends on the units). The numbers at c = 1 are from R, written out from the
//! definitions and lme4: lab/oracles/varcomp-1 and lab/oracles/w3b-review, with their output.

use crate::common::{find, label, num, run_on};
use statscraft_engine::Table;

const DATA: &str = "DATA LIST FREE / y trt s x w.
BEGIN DATA
15.57 1 1 4.1 1
20.29 2 1 9.6 1.8
15.45 3 1 5.6 1
17.02 1 1 6 2.1
15.65 2 1 6 2
19.62 3 2 8.7 2.3
10.67 1 2 1.5 1.2
14.78 2 2 2.7 1.6
18.57 3 2 8.7 1.6
20.6 1 3 8.5 1.4
13.04 2 3 1.1 0.7
12.09 3 3 2.3 1
19.84 1 3 8.8 0.7
15.38 2 3 2.4 1.3
18.51 3 3 9.9 1.7
15.74 1 4 6.3 1.4
14.42 2 4 3.6 2.2
12.83 3 4 5.8 1.8
13.99 1 4 7.8 0.6
17.67 2 4 9.3 1.5
15.21 3 5 7.4 1.5
14.14 1 5 7.3 2.4
17.84 2 5 7.6 1
5.42 3 6 1.1 1.9
8.88 1 6 2 1.7
8.14 2 6 1.8 1.3
7.23 3 6 5.6 2
7.23 1 6 3.5 2.3
9.1 2 6 2 1.2
11.52 3 7 5.5 2.3
13.66 1 7 3.1 0.9
14.15 2 7 3.9 0.9
13.36 3 7 6 1.6
END DATA.
";

fn run(c: &str, method: &str) -> Vec<Table> {
    run_on(
        DATA,
        &format!(
            "COMPUTE xx = x * {c}.\nVARCOMP y BY trt s WITH xx /RANDOM=s /METHOD={method} \
             /DESIGN=trt xx s xx*s.\n"
        ),
    )
}

/// Var(s), Var(xx * s) and Var(Error).
fn estimates(tables: &[Table]) -> [f64; 3] {
    let t = find(tables, "Variance Estimates");
    let get = |name: &str| {
        num(&t
            .rows
            .iter()
            .find(|r| label(&r[0]) == name)
            .unwrap_or_else(|| panic!("no {name}"))[1])
    };
    [get("Var(s)"), get("Var(xx * s)"), get("Var(Error)")]
}

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance * expected.abs().max(1e-300),
        "{actual} vs {expected}"
    );
}

#[test]
fn a_random_slope_in_other_units_keeps_every_component() {
    // R at c = 1 (Type III: lab/oracles/w3b-review/varcomp_type3.R, the hypothesis of s at x = 0)
    for (method, base) in [
        ("MINQUE(0)", Some([9.917405756, -0.1436865763, 1.946068543])),
        ("SSTYPE(1)", Some([1.074168299, 0.1334949243, 1.07548549])),
        ("SSTYPE(3)", Some([4.392236663, 0.1334949243, 1.07548549])),
        ("REML", Some([3.447607157, 0.1012997415, 1.110312958])),
    ] {
        let at_one = estimates(&run("1", method));
        if let Some(base) = base {
            for k in 0..3 {
                close(at_one[k], base[k], 1e-6);
            }
        }
        for c in [1e7, 1e-7] {
            let got = estimates(&run(&format!("{c:E}"), method));
            close(got[0], at_one[0], 1e-6);
            close(got[1] * c * c, at_one[1], 1e-6);
            close(got[2], at_one[2], 1e-6);
        }
    }
}

#[test]
fn a_covariate_far_from_zero_leaves_the_components_as_they_are() {
    // without a random slope, where 0 is on x changes no variance: x + 1E6 gives the
    // components of x (R for the ANOVA estimates: lab/oracles/varcomp-1/vc_oracle2.out)
    let components = |shift: &str, method: &str| -> [f64; 2] {
        let tables = run_on(
            DATA,
            &format!(
                "COMPUTE xx = x + {shift}.\nVARCOMP y BY trt s WITH xx /RANDOM=s /METHOD={method} \
                 /DESIGN=trt xx s.\n"
            ),
        );
        let t = find(&tables, "Variance Estimates");
        let get = |name: &str| {
            num(&t
                .rows
                .iter()
                .find(|r| label(&r[0]) == name)
                .unwrap_or_else(|| panic!("no {name}"))[1])
        };
        [get("Var(s)"), get("Var(Error)")]
    };
    for method in ["SSTYPE(1)", "SSTYPE(3)", "MINQUE(0)", "ML", "REML"] {
        let at_zero = components("0", method);
        if method.starts_with("SSTYPE") {
            close(at_zero[0], 5.068958011, 1e-6);
            close(at_zero[1], 1.733257165, 1e-6);
        }
        let shifted = components("1E6", method);
        close(shifted[0], at_zero[0], 1e-6);
        close(shifted[1], at_zero[1], 1e-6);
    }
}

#[test]
fn the_reml_covariance_of_a_random_slope_follows_its_units() {
    let matrix = |tables: &[Table]| -> Vec<Vec<f64>> {
        find(tables, "Asymptotic Covariance Matrix")
            .rows
            .iter()
            .map(|r| r[1..4].iter().map(num).collect())
            .collect()
    };
    let at_one = matrix(&run("1", "REML"));
    for c in [1e7, 1e-7] {
        let tables = run(&format!("{c:E}"), "REML");
        let got = matrix(&tables);
        // the slope variance is in units of 1 / c^2, so its row and column scale by c^2
        let unit = |i: usize| if i == 1 { c * c } else { 1.0 };
        for i in 0..3 {
            for j in 0..3 {
                close(got[i][j] * unit(i) * unit(j), at_one[i][j], 1e-5);
            }
        }
    }
}

#[test]
fn a_random_factor_with_one_level_is_left_out_and_shown_empty() {
    // its variance is confounded with the intercept: lme4 refuses it, and the model without it
    // gives the other components (lab/oracles/varcomp-2, lme4 with tight tolerances: its default
    // optimizer stops about 1e-4 short of the REML optimum here)
    for (method, s, error) in [
        ("REML", 9.30436423, 6.706989409),
        ("ML", 7.901067775, 6.186968679),
    ] {
        let source = format!(
            "{DATA}COMPUTE one = 1.\nVARCOMP y BY trt one s /RANDOM=one s /METHOD={method} \
             /DESIGN=trt one s.\n"
        );
        let (commands, errors) = statscraft_syntax::parse(&source);
        assert!(errors.is_empty(), "{errors:?}");
        let mut engine = statscraft_engine::Engine::default();
        let mut tables = Vec::new();
        for command in &commands {
            tables = engine.execute(&command.command).unwrap();
        }
        let t = find(&tables, "Variance Estimates");
        let get = |name: &str| t.rows.iter().find(|r| label(&r[0]) == name).unwrap()[1].clone();
        assert_eq!(get("Var(one)"), statscraft_engine::Cell::Empty);
        close(num(&get("Var(s)")), s, 1e-6);
        close(num(&get("Var(Error)")), error, 1e-6);
        assert!(
            engine
                .warnings()
                .iter()
                .any(|w| w.contains("variance of one cannot be estimated")),
            "{:?}",
            engine.warnings()
        );
    }
}

#[test]
fn the_anova_method_leaves_a_random_effect_without_df_empty() {
    // one level: no mean square of its own; the other components are those of the design
    // without it
    for t in [1, 3] {
        let method = format!("SSTYPE({t})");
        let without = run_on(
            DATA,
            &format!("VARCOMP y BY trt s /RANDOM=s /METHOD={method} /DESIGN=trt s.\n"),
        );
        let without = find(&without, "Variance Estimates");
        let source = format!(
            "{DATA}COMPUTE one = 1.\nVARCOMP y BY trt one s /RANDOM=one s /METHOD={method} \
             /DESIGN=trt one s.\n"
        );
        let (commands, errors) = statscraft_syntax::parse(&source);
        assert!(errors.is_empty(), "{errors:?}");
        let mut engine = statscraft_engine::Engine::default();
        let mut tables = Vec::new();
        for command in &commands {
            tables = engine.execute(&command.command).unwrap();
        }
        let t = find(&tables, "Variance Estimates");
        let get = |t: &Table, name: &str| {
            t.rows.iter().find(|r| label(&r[0]) == name).unwrap()[1].clone()
        };
        assert_eq!(get(t, "Var(one)"), statscraft_engine::Cell::Empty);
        for name in ["Var(s)", "Var(Error)"] {
            close(num(&get(t, name)), num(&get(without, name)), 1e-9);
        }
        assert!(
            engine
                .warnings()
                .iter()
                .any(|w| w.contains("variance of one cannot be estimated")),
            "{:?}",
            engine.warnings()
        );
    }
}
