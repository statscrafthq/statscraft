//! Partial models whose selected columns can change when a centering parent enters.
//! Numeric controls use observation-space QR in R on the indicated raw spans.

use crate::common::{find, near, near_9, num, row_keys};
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

const BETWEEN: &str = "Tests of Between-Subjects Effects";
const BLOCKS: &str = "DATA LIST FREE /g d e y.
BEGIN DATA
1 -1 -1 1
1 -1  1 -2
1  1 -1 2
1  1  1 0
2 -1 -1 1
2 -1  1 -2
2  1 -1 2
2  1  1 0
END DATA.
";
const PAIR: &str = "DATA LIST FREE /d y.
BEGIN DATA
-1 1
-1 2
1 4
1 7
END DATA.
COMPUTE x=12000000+d.
COMPUTE z=12000000-d.
";

fn run(source: &str) -> (Vec<Table>, Vec<String>) {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for c in commands {
        tables.extend(engine.execute(&c.command).unwrap());
    }
    (tables, engine.warnings().to_vec())
}

fn row<'a>(tables: &'a [Table], title: &str, key: &str) -> &'a [Cell] {
    let table = find(tables, title);
    let keys = row_keys(table);
    let i = keys
        .iter()
        .position(|k| k == key)
        .unwrap_or_else(|| panic!("{title} {key} {keys:?}"));
    &table.rows[i][table.row_headers..]
}

fn empty(cells: &[Cell]) {
    assert!(cells.iter().all(|c| *c == Cell::Empty), "{cells:?}");
}

#[test]
fn intercept_loses_rank_even_with_weights_or_a_smaller_eps() {
    // x,z span 1,d with SSE 5. Once centered, each pivot is 4 below the raw floor 5.76.
    for (setup, options, df) in [
        ("", "", 3.0),
        // The exact full design is independent with this perturbation.
        (
            "COMPUTE z=z+0.25*(2*($CASENUM=1 OR $CASENUM=3)-1).\n",
            "",
            3.0,
        ),
        (
            "COMPUTE wt=2.\nWEIGHT BY wt.\nCOMPUTE rw=0.5.\n",
            "/REGWGT=rw /CRITERIA=EPS(1E-14)",
            7.0,
        ),
    ] {
        let (t, w) = run(&format!(
            "{PAIR}{setup}UNIANOVA y WITH x z {options} /METHOD=SSTYPE(2)
            /TEST=INTERCEPT VS 1 DF(10) /PRINT=PARAMETER TEST(LMATRIX) /DESIGN=x z."
        ));
        empty(row(&t, BETWEEN, "Intercept"));
        assert!(
            w.iter()
                .any(|s| s.contains("Intercept") && s.contains("2 to 1")),
            "{w:?}"
        );
        assert!(!t.iter().any(|t| t.title.ends_with("Matrix): Intercept")));
        assert_eq!(
            &row(&t, BETWEEN, "Error")[..2],
            &[Cell::Number(21.0), Cell::Number(df)]
        );
        assert_eq!(num(&row(&t, "Parameter Estimates", "Intercept")[0]), 3.5);
    }
}

fn sequential(shift: usize, setup: &str, options: &str) -> (Vec<Table>, Vec<String>) {
    run(&format!(
        "{BLOCKS}COMPUTE h=g.
COMPUTE x={shift}+d.
COMPUTE z={shift}+e.
COMPUTE w=(g=1)*(d+0.01+0.00001*d*e).
{setup}GLM y BY g h WITH x z w /INTERCEPT=EXCLUDE /METHOD=SSTYPE(1) {options} /DESIGN=g*x h*z w g h."
    ))
}

#[test]
fn sequential_rank_loss_and_excess_gain() {
    let (t, w) = sequential(1000000, "", "");
    empty(row(&t, BETWEEN, "g"));
    empty(row(&t, BETWEEN, "h"));
    assert!(w.iter().any(|s| s.contains("5 to 4")), "{w:?}");
    assert!(w.iter().any(|s| s.contains("4 to 7")), "{w:?}");
    near(num(&row(&t, BETWEEN, "w")[0]), 0.49999049994478, "w");
    near(num(&row(&t, BETWEEN, "Error")[0]), 0.25, "error");
}

#[test]
fn auxiliary_parents_keep_the_selected_direction() {
    // The tiny d*e term in w remains in the selected span. h aliases g exactly.
    let (t, w) = sequential(50, "", "");
    assert!(w.is_empty(), "{w:?}");
    near(num(&row(&t, BETWEEN, "g")[0]), 0.75995811247034, "g");
    assert_eq!(
        &row(&t, BETWEEN, "h")[..2],
        &[Cell::Number(0.0), Cell::Number(0.0)]
    );
}

fn groups(three: bool) -> String {
    let data = if three {
        BLOCKS.replace(
            "END DATA.",
            "3 -1 -1 1\n3 -1 1 -2\n3 1 -1 2\n3 1 1 0\nEND DATA.",
        )
    } else {
        BLOCKS.to_string()
    };
    format!(
        "{data}COMPUTE x=(g=1)*12000000+d.
COMPUTE z=(g=1)*(12000000-d)+(g>1)*e.
"
    )
}

#[test]
fn non_nested_models_with_equal_or_increasing_ranks() {
    for (three, ranks) in [(false, "4 to 4"), (true, "6 to 7")] {
        let (t, w) = run(&format!(
            "{}GLM y BY g WITH x z /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2)
 /ROBUST=HC0 /PRINT=TEST(LMATRIX) /TEST=g*x VS g /TEST=g*z VS 1 DF(10) /DESIGN=g g*x g*z.",
            groups(three)
        ));
        empty(row(&t, BETWEEN, "g"));
        assert!(w.iter().any(|s| s.contains(ranks)), "{w:?}");
        assert!(w.iter().any(|s| s.contains("TEST 1")), "{w:?}");
        assert!(!t.iter().any(|t| t.title.ends_with("Matrix): g")));
        assert!(
            !row_keys(find(&t, "Robust Tests of Between-Subjects Effects"))
                .contains(&"g".to_owned())
        );
        let valid = row(&t, "Tests of Hypothesis 2", "Hypothesis");
        near(
            num(&valid[0]),
            if three { 12.5 } else { 6.25 },
            "valid test",
        );
    }
}

#[test]
fn positive_diagonal_does_not_certify_the_hypothesis_sscp() {
    // The unmatched difference would have eigenvalues 25 and -4.5.
    let (t, w) = run(&format!(
        "{}COMPUTE y=y+1.\nCOMPUTE q=y-1.5*d.\nGLM y q BY g WITH x z /INTERCEPT=EXCLUDE
 /METHOD=SSTYPE(2) /PRINT=TEST(SSCP) /DESIGN=g g*x g*z.",
        groups(true)
    ));
    assert!(w.iter().any(|s| s.contains("6 to 7")), "{w:?}");
    empty(row(&t, "Multivariate Tests", "g / Pillai's Trace"));
    empty(row(&t, BETWEEN, "g / y"));
    let sscp = find(&t, "Between-Subjects SSCP Matrix");
    empty(&sscp.rows[0][3..]);
    empty(&sscp.rows[1][3..]);
    near(num(&sscp.rows[2][3]), 4.5, "g*x");
}

#[test]
fn separate_ill_conditioned_group_does_not_hide_a_missing_direction() {
    // The first group's raw x differs from its indicator by 1E-10 in relative norm.
    // The second group's nearly parallel slopes amplify only its own rounding error.
    let (t, w) = run(&format!(
        "{BLOCKS}COMPUTE x=(g=1)*1E10+(g=2)*7000000+d.
COMPUTE z=(g=2)*(7000000-d).
GLM y BY g WITH x z /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2) /DESIGN=g g*x g*z."
    ));
    empty(row(&t, BETWEEN, "g"));
    assert!(
        w.iter()
            .any(|s| s.contains("3 to 3") && s.contains("contain")),
        "{w:?}"
    );
}

#[test]
fn interchangeable_aliased_columns_are_a_valid_zero_df_comparison() {
    // The two uncentered slopes span the constant and d. In the larger sweep
    // the constant and a single centered slope represent the identical space.
    let (t, w) = run(&format!(
        "{}UNIANOVA y WITH x z /METHOD=SSTYPE(2) /DESIGN=x z.",
        PAIR.replace("12000000", "1000000")
    ));
    assert!(w.is_empty(), "{w:?}");
    assert_eq!(
        &row(&t, BETWEEN, "Intercept")[..2],
        &[Cell::Number(0.0), Cell::Number(0.0)]
    );
    assert_eq!(num(&row(&t, BETWEEN, "Error")[0]), 5.0);
}

#[test]
fn repeated_effects_and_crossings_stay_unavailable() {
    let (t, w) = run(&format!(
        "{}COMPUTE q=y-1.5*d.\nGLM y q BY g WITH x z /WSFACTOR=time 2
 /INTERCEPT=EXCLUDE /METHOD=SSTYPE(2) /PRINT=ETASQ OPOWER /DESIGN=g g*x g*z.",
        groups(true)
    ));
    assert!(w.iter().any(|s| s.contains("6 to 7")), "{w:?}");
    empty(row(&t, BETWEEN, "g"));
    empty(row(&t, "Multivariate Tests", "time * g / Pillai's Trace"));
    empty(row(
        &t,
        "Tests of Within-Subjects Effects",
        "time * g / Sphericity Assumed",
    ));
    empty(row(
        &t,
        "Tests of Within-Subjects Contrasts",
        "time * g / Linear",
    ));
}

#[test]
fn posthoc_skips_only_the_unavailable_denominator() {
    let (t, w) = sequential(1000000, "", "/POSTHOC=h(LSD) VS g /POSTHOC=h(LSD)");
    assert!(
        w.iter().any(|s| s.contains("POSTHOC") && s.contains("g")),
        "{w:?}"
    );
    assert_eq!(
        t.iter()
            .filter(|t| t.title.starts_with("Multiple Comparisons"))
            .count(),
        1
    );
}

#[test]
fn random_effect_does_not_receive_a_negative_mean_square() {
    let (t, w) = run(&format!(
        "{}GLM y BY g WITH x z /INTERCEPT=EXCLUDE
 /RANDOM=g /METHOD=SSTYPE(2) /DESIGN=g g*x g*z.",
        groups(true)
    ));
    assert!(w.iter().any(|s| s.contains("6 to 7")), "{w:?}");
    empty(row(&t, BETWEEN, "g / Hypothesis"));
    empty(row(&t, "Expected Mean Squares", "g"));
    near(
        num(&row(&t, BETWEEN, "g * x / Hypothesis")[0]),
        4.5,
        "valid random model test",
    );
}

#[test]
fn unavailable_random_denominator_preserves_the_hypothesis_ss() {
    let (t, w) = sequential(1000000, "", "/RANDOM=g /PRINT=ETASQ OPOWER");
    assert!(
        w.iter()
            .any(|s| s.contains("RANDOM") && s.contains("g * x")),
        "{w:?}"
    );
    let test = row(&t, BETWEEN, "g * x / Hypothesis");
    near(num(&test[0]), 0.500003000004, "g * x");
    empty(&test[3..]);
    empty(row(&t, BETWEEN, "g / Hypothesis"));
}

#[test]
fn weight_product_controls_projection_but_only_frequency_counts_cases() {
    // Varying the regression weights in both groups leaves g=1 redundant
    // under the original pivot rules. Use the retained raw span in each case.
    for (weight, ss, sse, df) in [
        ("1+(g=2)*(e=1)/4", 1.00801672553677, 0.27777777776961, 5.0),
        ("1+(e=1)/4", 0.50799652138377, 0.83335454752091, 6.0),
    ] {
        let (t, w) = sequential(
            50,
            &format!("COMPUTE wt=1+(g=1).\nWEIGHT BY wt.\nCOMPUTE rw={weight}.\n"),
            "/REGWGT=rw",
        );
        assert!(w.is_empty(), "{w:?}");
        near(num(&row(&t, BETWEEN, "g")[0]), ss, "weighted g");
        assert_eq!(
            &row(&t, BETWEEN, "h")[..2],
            &[Cell::Number(0.0), Cell::Number(0.0)]
        );
        let error = row(&t, BETWEEN, "Error");
        near(num(&error[0]), sse, "weighted error");
        assert_eq!(num(&error[1]), df);
    }
}

#[test]
fn gains_must_come_from_the_tested_columns_even_when_the_count_fits() {
    // The rank before h is five. The second group indicator is already present,
    // so h can reach six, while the larger sweep recovers w and reaches seven.
    let (t, w) = sequential(1000000, "COMPUTE z=(g=1)*1000000+e.\n", "");
    assert!(
        w.iter()
            .any(|s| s.contains("5 to 7") && s.contains("tested columns")),
        "{w:?}"
    );
    empty(row(&t, BETWEEN, "h"));
}

#[test]
fn a_new_pivot_for_the_same_group_indicator_is_valid() {
    // Both g indicators are swept instead of h. They add the two directions of h.
    let (t, w) = sequential(1000000, "", "/CRITERIA=EPS(1E-11)");
    assert!(w.is_empty(), "{w:?}");
    let h = row(&t, BETWEEN, "h");
    near(num(&h[0]), 0.75001050005497, "h");
    assert_eq!(num(&h[1]), 2.0);
}

#[test]
fn small_partial_sums_survive_large_within_cell_errors() {
    // The first two cases cancel for every cell indicator. Their slopes
    // differ by 47, so a partial fit retaining a slope can still gain SS.
    // Rational projection and weighted QR in R on the selected raw columns.
    let data = "DATA LIST FREE /g x.
BEGIN DATA
1 8.9
1 4.2
1 1.9
1 1.6
1 2.9
2 7.3
2 3.7
2 8.8
2 2.3
2 4.7
2 2.4
2 2.9
2 7.2
2 1.8
END DATA.
COMPUTE xs=x*10+1.3E10.
COMPUTE h=1+(x>4).
COMPUTE v=1E9*(($CASENUM=1)-($CASENUM=2)).
";
    for (setup, options, h, a, b, error_df) in [
        (
            "",
            "",
            1.3750019038604135,
            2.546299821114962,
            5.729174597571623,
            10.0,
        ),
        (
            "COMPUTE wt=1.2+(g=1).\nWEIGHT BY wt.\nCOMPUTE rw=1-.25*(g=1).\n",
            "/REGWGT=rw",
            2.632255025813536,
            3.249697561649528,
            9.952198782691255,
            15.0,
        ),
    ] {
        for (design, h_ss, interaction) in [
            ("g*h g*xs g h", h, a),
            ("g*h h g*xs g", h, b),
            ("g g*xs h g*h", 0.0, 0.0),
        ] {
            let (t, warnings) = run(&format!(
                "{data}{setup}UNIANOVA v BY g h WITH xs {options} /INTERCEPT=EXCLUDE
                 /METHOD=SSTYPE(2) /DESIGN={design}."
            ));
            assert_eq!(
                warnings.iter().filter(|w| w.contains("outside")).count(),
                if h_ss == 0.0 { 0 } else { 2 },
                "{design}: {warnings:?}"
            );
            for (name, expected) in [("h", h_ss), ("g * h", interaction)] {
                let cells = row(&t, BETWEEN, name);
                assert_eq!(num(&cells[1]), 1.0);
                near_9(num(&cells[0]), expected, name);
            }
            assert_eq!(num(&row(&t, BETWEEN, "Error")[1]), error_df);
        }
    }
}

#[test]
fn small_group_cross_products_keep_their_sign_and_response_origin() {
    // The group means differ by (6, +/-4). Their outer product is
    // multiplied by W1 W2 / (W1 + W2), with group masses (4,4) or (12,4).
    for (setup, options, weight) in [
        ("", "", 2.0),
        (
            "COMPUTE wt=1+(g=1).\nWEIGHT BY wt.\nCOMPUTE rw=1+.5*(g=1).\n",
            "/REGWGT=rw",
            3.0,
        ),
    ] {
        for method in [1, 2] {
            for (origin, change) in [(0.0, -4.0), (1e12, 4.0)] {
                let (t, _) = run(&format!(
                    "{BLOCKS}{setup}COMPUTE v={origin}+1E9*d+6*(g=1).
                     COMPUTE u={origin}-1E9*d+1E7*e+({change})*(g=1).
                     GLM v u BY g {options} /METHOD=SSTYPE({method}) /PRINT=TEST(SSCP) /DESIGN=g."
                ));
                let title = "Between-Subjects SSCP Matrix";
                let v = row(&t, title, "Hypothesis / g / v");
                let u = row(&t, title, "Hypothesis / g / u");
                near_9(num(&v[0]), weight * 36.0, "vv");
                near_9(num(&v[1]), weight * 6.0 * change, "vu");
                assert_eq!(v[1], u[0]);
                near_9(num(&u[1]), weight * 16.0, "uu");
                let mass = if setup.is_empty() { 8.0 } else { 16.0 };
                let mean = origin + 6.0 * weight / 4.0;
                let intercept = row(&t, title, "Hypothesis / Intercept / v");
                near_9(num(&intercept[0]), mass * mean * mean, "intercept");
            }
        }
    }
}

const PAIRED: &str = "DATA LIST FREE /g y.
BEGIN DATA
17 1000000003
17 -999999997
29 1000000000
29 -1000000000
END DATA.
";

#[test]
fn model_sums_keep_the_variation_between_group_means() {
    // The pair means are 3 and 0. Rounded frequencies and regression
    // weights change the group masses from (2,2) to (6,2).
    for (setup, options, corrected, raw, error, df) in [
        ("", "", 9.0, 18.0, 4e18, 2.0),
        (
            "COMPUTE wt=1.2+(g=17).\nWEIGHT BY wt.\nCOMPUTE rw=1+.5*(g=17).\n",
            "/REGWGT=rw",
            13.5,
            54.0,
            8e18,
            4.0,
        ),
    ] {
        for (command, intercept, name, ss, rank) in [
            ("UNIANOVA", "INCLUDE", "Corrected Model", corrected, 1.0),
            ("GLM", "EXCLUDE", "Model", raw, 2.0),
        ] {
            let (t, _) = run(&format!(
                "{PAIRED}{setup}{command} y BY g {options} /INTERCEPT={intercept}
                 /METHOD=SSTYPE(2) /PRINT=ETASQ /DESIGN=g."
            ));
            let model = row(&t, BETWEEN, name);
            near_9(num(&model[0]), ss, name);
            assert_eq!(num(&model[1]), rank);
            near_9(num(&model[2]), ss / rank, "MS");
            near_9(
                num(&model[3]) * 1e18,
                (ss / rank) / (error / df) * 1e18,
                "scaled F",
            );
            near_9(
                num(&model[5]) * 1e18,
                ss / (ss + error) * 1e18,
                "scaled eta squared",
            );
            let residual = row(&t, BETWEEN, "Error");
            near_9(num(&residual[0]), error, "error");
            assert_eq!(num(&residual[1]), df);
        }
    }
}

#[test]
fn model_uses_the_retained_fit_even_when_partial_sums_do_not_add() {
    // R QR on the four pair means (5,9,8,16), each with mass 2.
    // The common slope and group have Type II SS 80 and 90/13.
    let data = "DATA LIST FREE /g x.
BEGIN DATA
17 1
17 1
17 3
17 3
29 4
29 4
29 8
29 8
END DATA.
COMPUTE xm=x+1E6.
COMPUTE y=2*x+3*(g=17)+1E9*(2*MOD($CASENUM,2)-1).
COMPUTE shifted=y+1E12.
";
    for (design, df) in [("xm g", 2.0), ("g*xm g", 3.0), ("g g*xm", 3.0)] {
        let (t, _) = run(&format!(
            "{data}GLM y shifted BY g WITH xm /METHOD=SSTYPE(2) /DESIGN={design}."
        ));
        for dep in ["y", "shifted"] {
            let model = row(&t, BETWEEN, &format!("Corrected Model / {dep}"));
            near_9(num(&model[0]), 130.0, design);
            assert_eq!(num(&model[1]), df);
        }
        if design == "xm g" {
            near_9(num(&row(&t, BETWEEN, "xm / y")[0]), 80.0, "slope");
            near_9(num(&row(&t, BETWEEN, "g / y")[0]), 90.0 / 13.0, "group");
        } else {
            let (t, _) = run(&format!(
                "{data}UNIANOVA y BY g WITH xm /INTERCEPT=EXCLUDE /DESIGN={design}."
            ));
            let model = row(&t, BETWEEN, "Model");
            near_9(num(&model[0]), 852.0, design);
            assert_eq!(num(&model[1]), 4.0);
        }
    }
}

#[test]
fn model_outputs_use_the_same_full_fit() {
    let (engine, _) = crate::common::engine_run_on(
        PAIRED,
        "DATASET DECLARE effects.
         UNIANOVA y BY g /METHOD=SSTYPE(1) /OUTFILE=EFFECT(effects).
         DATASET ACTIVATE effects.",
    );
    let first = |name| crate::common::values(&engine, name)[0].unwrap();
    near_9(first("SS"), 9.0, "exported model SS");
    near_9(first("F") * 1e18, 4.5, "scaled exported F");

    // Same means with residual SS 16, so both R squared values are visible.
    for (intercept, shift, r2, adjusted) in [
        ("INCLUDE", "0", "0.360", "0.040"),
        ("INCLUDE", "4503599627370496", "0.360", "0.040"),
        ("EXCLUDE", "0", "0.529", "0.059"),
    ] {
        let (t, _) = run(&format!(
            "{PAIRED}COMPUTE v=3*(g=17)+2*(2*MOD($CASENUM,2)-1)+{shift}.
             GLM v BY g /INTERCEPT={intercept}."
        ));
        let caption = find(&t, BETWEEN).caption.as_deref().unwrap();
        assert!(
            caption.contains(&format!(
                "R Squared = {r2} (Adjusted R Squared = {adjusted})"
            )),
            "{caption}"
        );
    }
}

#[test]
fn model_without_intercept_retains_the_difference_of_large_products() {
    // The response product is 47 * 1E9. R uses this difference before
    // multiplying, then divides its square by the squared length of x.
    let (t, _) = run("DATA LIST FREE /x y.
BEGIN DATA
13000000089 1000000000
13000000042 -1000000000
END DATA.
UNIANOVA y WITH x /INTERCEPT=EXCLUDE /METHOD=SSTYPE(1) /DESIGN=x.");
    let model = row(&t, BETWEEN, "Model");
    near_9(num(&model[0]), 6.535502892722121, "raw slope");
    assert_eq!(num(&model[1]), 1.0);
}

#[test]
fn opposite_responses_cancel_before_the_model_projection() {
    let (t, _) = run("DATA LIST FREE /x a b.
BEGIN DATA
1 1 0
1 0 3
1 -1 0
1 0 -3
1 0 0
END DATA.
COMPUTE y=a*1E100+b*2**200.
UNIANOVA y WITH x /INTERCEPT=EXCLUDE /METHOD=SSTYPE(1) /DESIGN=x.");
    for label in ["Model", "x"] {
        assert_eq!(num(&row(&t, BETWEEN, label)[0]), 0.0);
    }
}

#[test]
fn an_exact_response_product_needs_no_inverse_correction() {
    // Both fitted values are 1.5 even though the inverse pivot overflows.
    let (t, _) = run("DATA LIST FREE /x y.
BEGIN DATA
1E-155 1
1E-155 2
END DATA.
UNIANOVA y WITH x /INTERCEPT=EXCLUDE /METHOD=SSTYPE(1) /DESIGN=x.");
    near_9(num(&row(&t, BETWEEN, "Model")[0]), 4.5, "model");
    near_9(num(&row(&t, BETWEEN, "Error")[0]), 0.5, "error");
}

#[test]
fn a_nonzero_response_correction_survives_an_infinite_inverse() {
    let (t, _) = run("DATA LIST FREE /x y.
BEGIN DATA
1E-155 1
1E-155 1E-17
1E-155 -1
END DATA.
UNIANOVA y WITH x /INTERCEPT=EXCLUDE /METHOD=SSTYPE(1) /DESIGN=x.");
    // Three identical fitted values, each one third of the middle response.
    near_9(num(&row(&t, BETWEEN, "Model")[0]) * 3e34, 1.0, "model");
}

#[test]
fn model_ignores_overflow_in_products_of_a_redundant_column() {
    // z repeats the first group indicator in units that overflow z'y.
    for (intercept, name, ss) in [
        ("INCLUDE", "Corrected Model", 9.0),
        ("EXCLUDE", "Model", 18.0),
    ] {
        let (t, _) = run(&format!(
            "{PAIRED}COMPUTE z=(g=17)*1E303.
             UNIANOVA y BY g WITH z /INTERCEPT={intercept} /METHOD=SSTYPE(1) /DESIGN=g z."
        ));
        assert_eq!(num(&row(&t, BETWEEN, "z")[1]), 0.0);
        near_9(num(&row(&t, BETWEEN, name)[0]), ss, name);
    }
}
