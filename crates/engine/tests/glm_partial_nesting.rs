//! Partial models whose selected columns can change when a centering parent enters.
//! Numeric controls use observation-space QR in R on the indicated raw spans.

use crate::common::{find, near, num, row_keys};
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
