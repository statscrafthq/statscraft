//! The Huynh-Feldt epsilon of GLM and MANOVA when the error has fewer degrees of freedom than
//! there are transformed variables. Invented data. With an error matrix of rank 1 the
//! Greenhouse-Geisser epsilon is 1/d exactly and the Huynh-Feldt denominator is 0: a positive
//! numerator makes the epsilon 1, a numerator of 0 leaves it undefined (lab/oracles/glmrm-2).
//! An epsilon is never below the lower bound 1/d and never makes a negative df.

use crate::common::{find, label, run_on};
use statscraft_engine::{Cell, Table};

const TWO_GROUPS: &str = "DATA LIST FREE / g y1 y2 y3 y4.
BEGIN DATA
1 10 12 15 13
1 11 12 13 17
2 9 14 14 18
END DATA.
";

fn value(c: &Cell) -> Option<f64> {
    match c {
        Cell::Number(v) => Some(*v),
        Cell::Empty => None,
        other => panic!("not a number: {other:?}"),
    }
}

/// The row of the averaged tests of `source` with `correction`.
fn corrected<'a>(t: &'a Table, source: &str, correction: &str) -> &'a [Cell] {
    let start = t
        .rows
        .iter()
        .position(|r| label(&r[0]) == source)
        .unwrap_or_else(|| panic!("no {source}"));
    t.rows[start..]
        .iter()
        .find(|r| label(&r[1]) == correction)
        .unwrap()
}

#[test]
fn glm_takes_an_epsilon_of_one_when_the_denominator_vanishes() {
    let tables = run_on(TWO_GROUPS, "GLM y1 y2 y3 y4 BY g /WSFACTOR=time 4.\n");
    let m = &find(&tables, "Mauchly's Test of Sphericity").rows[0];
    let gg = value(&m[5]).unwrap();
    assert!((gg - 1.0 / 3.0).abs() < 1e-12, "{gg}");
    assert_eq!(value(&m[6]), Some(1.0));
    let t = find(&tables, "Tests of Within-Subjects Effects");
    for source in ["time", "time * g"] {
        let assumed = corrected(t, source, "Sphericity Assumed");
        let hf = corrected(t, source, "Huynh-Feldt");
        for k in 2..7 {
            assert_eq!(value(&hf[k]), value(&assumed[k]), "{source} column {k}");
        }
    }
}

#[test]
fn glm_leaves_an_undefined_epsilon_empty_with_a_note() {
    // one group of two cases: numerator and denominator both 0
    let data = "DATA LIST FREE / y1 y2 y3 y4.\nBEGIN DATA\n10 12 15 13\n11 12 13 17\nEND DATA.\n";
    let tables = run_on(data, "GLM y1 y2 y3 y4 /WSFACTOR=time 4.\n");
    let t = find(&tables, "Mauchly's Test of Sphericity");
    assert_eq!(t.rows[0][6], Cell::Empty);
    assert!(
        t.caption
            .as_deref()
            .unwrap()
            .contains("Huynh-Feldt epsilon that is empty")
    );
    let hf = corrected(
        find(&tables, "Tests of Within-Subjects Effects"),
        "time",
        "Huynh-Feldt",
    );
    for k in [3, 4, 6] {
        assert_eq!(hf[k], Cell::Empty, "column {k}");
    }
    // the averaged tests say why their Huynh-Feldt row is empty
    let caption = |tables: &[Table], title: &str| find(tables, title).caption.clone().unwrap();
    assert!(
        caption(&tables, "Tests of Within-Subjects Effects")
            .contains("An empty Huynh-Feldt row has an undefined epsilon")
    );
    // a single case: no error variation, so no W and no epsilons but the lower bound
    let data = "DATA LIST FREE / y1 y2 y3 y4.\nBEGIN DATA\n10 12 15 13\nEND DATA.\n";
    let tables = run_on(data, "GLM y1 y2 y3 y4 /WSFACTOR=time 4.\n");
    let m = &find(&tables, "Mauchly's Test of Sphericity").rows[0];
    assert_eq!(m[1], Cell::Empty);
    assert_eq!(m[5], Cell::Empty);
    assert_eq!(m[6], Cell::Empty);
    // with its own reason, not that of too few error df for Huynh-Feldt
    let sphericity = caption(&tables, "Mauchly's Test of Sphericity");
    assert!(
        sphericity.contains("time has no error variation"),
        "{sphericity}"
    );
    assert!(
        !sphericity.contains("Huynh-Feldt epsilon that is empty"),
        "{sphericity}"
    );
    assert!(
        caption(&tables, "Tests of Within-Subjects Effects")
            .contains("belongs to an effect with no error variation")
    );
}

#[test]
fn manova_uses_the_same_epsilon() {
    let tables = run_on(
        TWO_GROUPS,
        "MANOVA y1 y2 y3 y4 BY g(1,2) /WSFACTORS=time(4) /PRINT=SIGNIF(AVERF HF GG).\n",
    );
    let m = &find(&tables, "Mauchly Sphericity Test").rows[0];
    assert_eq!(value(&m[6]), Some(1.0));
    let t = find(&tables, "Averaged Tests of Significance");
    for r in t.rows.iter().filter(|r| label(&r[0]) != "WITHIN CELLS") {
        // Sig of F, then Greenhouse-Geisser, then Huynh-Feldt
        assert_eq!(value(&r[7]), value(&r[5]), "{:?}", r[0]);
    }
    // two cases, one group: undefined, not 0
    let data = "DATA LIST FREE / y1 y2 y3 y4.\nBEGIN DATA\n10 12 15 13\n11 12 13 17\nEND DATA.\n";
    let tables = run_on(
        data,
        "MANOVA y1 y2 y3 y4 /WSFACTORS=time(4) /PRINT=SIGNIF(AVERF HF GG).\n",
    );
    let t = find(&tables, "Mauchly Sphericity Test");
    assert_eq!(t.rows[0][6], Cell::Empty);
    assert!(
        t.caption
            .as_deref()
            .unwrap()
            .contains("Huynh-Feldt epsilon that is empty")
    );
    // the averaged tests say why their Huynh-Feldt significance is empty
    let averaged = find(&tables, "Averaged Tests of Significance");
    assert!(
        averaged
            .caption
            .as_deref()
            .unwrap()
            .contains("An empty Sig. (Huynh-Feldt) has an undefined epsilon")
    );
}

#[test]
fn an_error_df_below_the_transformed_variables_leaves_the_multivariate_tests_empty() {
    // 3 cases in 2 groups: 1 error df for 3 transformed variables, a singular error SSCP
    let (commands, errors) = statscraft_syntax::parse(&format!(
        "{TWO_GROUPS}GLM y1 y2 y3 y4 BY g /WSFACTOR=time 4.\n"
    ));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = statscraft_engine::Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables = engine.execute(&command.command).unwrap();
    }
    let mv = find(&tables, "Multivariate Tests");
    for r in &mv.rows {
        assert!(r[2..].iter().all(|c| *c == Cell::Empty), "{r:?}");
    }
    // the tables say why, as MANOVA's do
    assert!(
        mv.caption
            .as_deref()
            .unwrap()
            .contains("fewer than the 3 transformed variables")
    );
    let sphericity = find(&tables, "Mauchly's Test of Sphericity");
    assert!(
        sphericity
            .caption
            .as_deref()
            .unwrap()
            .contains("fewer than the 3 transformed variables")
    );
    let m = &sphericity.rows[0];
    assert_eq!(m[1], Cell::Empty);
    assert_eq!(m[2], Cell::Empty);
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("1 degrees of freedom, fewer than the 3 transformed variables")),
        "{:?}",
        engine.warnings()
    );
    // the univariate tests stay
    let t = find(&tables, "Tests of Within-Subjects Effects");
    assert!(value(&corrected(t, "time", "Sphericity Assumed")[6]).is_some());

    let tables = run_on(
        TWO_GROUPS,
        "MANOVA y1 y2 y3 y4 BY g(1,2) /WSFACTORS=time(4) /PRINT=SIGNIF(AVERF HF GG).\n",
    );
    let mv = find(&tables, "Multivariate Tests of Significance");
    for r in &mv.rows {
        assert!(r[2..].iter().all(|c| *c == Cell::Empty), "{r:?}");
    }
    assert!(
        mv.caption
            .as_deref()
            .unwrap()
            .contains("fewer than the 3 transformed variables")
    );
    let m = find(&tables, "Mauchly Sphericity Test");
    assert_eq!(m.rows[0][1], Cell::Empty);
    assert!(
        m.caption
            .as_deref()
            .unwrap()
            .contains("fewer than the 3 transformed variables")
    );
}

#[test]
fn manova_leaves_the_roots_of_a_singular_error_empty_too() {
    // the eigenvalues and the dimension reduction come from the same singular error SSCP as the
    // multivariate tests, so they are empty with them, under the same note
    let tables = run_on(
        TWO_GROUPS,
        "MANOVA y1 y2 y3 y4 BY g(1,2) /WSFACTORS=time(4) /PRINT=SIGNIF(MULTIV EIGEN DIMENR).\n",
    );
    for title in [
        "Eigenvalues and Canonical Correlations",
        "Dimension Reduction Analysis",
    ] {
        let t = find(&tables, title);
        assert!(!t.rows.is_empty(), "{title} has its roots");
        for r in &t.rows {
            assert!(r[2..].iter().all(|c| *c == Cell::Empty), "{title}: {r:?}");
        }
        assert!(
            t.caption
                .as_deref()
                .unwrap()
                .contains("fewer than the 3 transformed variables"),
            "{title}"
        );
    }
}
