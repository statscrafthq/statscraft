//! TREE with CHAID and exhaustive CHAID on a scale dependent (r), on an invented sample of 150
//! cases with the ordinal o, the nominal g, b and g4 as predictors. The expected trees come from an
//! independent implementation in R of the manual's rules for a scale dependent: merging by the
//! largest p-value of the ANOVA F test of a pair of categories (adjacent ones for an ordinal
//! predictor), the minimum child size merge, the Bonferroni multipliers, the predictor of the
//! smallest adjusted p-value, split when it is at most ALPHASPLIT.

use crate::common::DATA;
use crate::common::{column, number, run, table, text};
use statscraft_engine::{Cell, Engine, Table};

/// Parent node, N, mean, standard deviation, the split variable, its adjusted significance, F and
/// the two degrees of freedom.
type Node = (
    usize,
    f64,
    f64,
    f64,
    &'static str,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
);

const EXPECTED_C1: &[Node] = &[
    (
        0,
        150.0,
        21.3220666667,
        5.17539575333,
        "g",
        Some(5.462352063e-05),
        Some(12.57346078),
        Some(2.0),
        Some(147.0),
    ),
    (
        0,
        38.0,
        18.7873684211,
        4.81500452371,
        "",
        None,
        None,
        None,
        None,
    ),
    (
        0,
        77.0,
        21.1627272727,
        4.80350930827,
        "b",
        Some(0.006446300118),
        Some(7.855038017),
        Some(1.0),
        Some(75.0),
    ),
    (
        0,
        35.0,
        24.4245714286,
        4.84014179596,
        "",
        None,
        None,
        None,
        None,
    ),
    (
        2,
        41.0,
        19.7858536585,
        4.51930413648,
        "",
        None,
        None,
        None,
        None,
    ),
    (
        2,
        36.0,
        22.7308333333,
        4.6915957535,
        "",
        None,
        None,
        None,
        None,
    ),
];

const EXPECTED_C3: &[Node] = &[
    (
        0,
        150.0,
        21.3220666667,
        5.17539575333,
        "g",
        Some(5.462352063e-05),
        Some(12.57346078),
        Some(2.0),
        Some(147.0),
    ),
    (
        0,
        38.0,
        18.7873684211,
        4.81500452371,
        "",
        None,
        None,
        None,
        None,
    ),
    (
        0,
        77.0,
        21.1627272727,
        4.80350930827,
        "b",
        Some(0.006446300118),
        Some(7.855038017),
        Some(1.0),
        Some(75.0),
    ),
    (
        0,
        35.0,
        24.4245714286,
        4.84014179596,
        "b",
        Some(0.1311661737),
        Some(2.396226535),
        Some(1.0),
        Some(33.0),
    ),
    (
        2,
        41.0,
        19.7858536585,
        4.51930413648,
        "",
        None,
        None,
        None,
        None,
    ),
    (
        2,
        36.0,
        22.7308333333,
        4.6915957535,
        "g",
        Some(0.2732692944),
        Some(1.240065552),
        Some(1.0),
        Some(34.0),
    ),
    (
        3,
        15.0,
        22.9913333333,
        5.14436288804,
        "",
        None,
        None,
        None,
        None,
    ),
    (3, 20.0, 25.4995, 4.42536049676, "", None, None, None, None),
    (5, 19.0, 21.91, 4.33890795273, "", None, None, None, None),
    (
        5,
        17.0,
        23.6482352941,
        5.02747480761,
        "",
        None,
        None,
        None,
        None,
    ),
];

const EXPECTED_E1: &[Node] = &[
    (
        0,
        150.0,
        21.3220666667,
        5.17539575333,
        "g",
        Some(9.103920105e-05),
        Some(12.57346078),
        Some(2.0),
        Some(147.0),
    ),
    (
        0,
        38.0,
        18.7873684211,
        4.81500452371,
        "",
        None,
        None,
        None,
        None,
    ),
    (
        0,
        77.0,
        21.1627272727,
        4.80350930827,
        "b",
        Some(0.006446300118),
        Some(7.855038017),
        Some(1.0),
        Some(75.0),
    ),
    (
        0,
        35.0,
        24.4245714286,
        4.84014179596,
        "b",
        Some(0.1311661737),
        Some(2.396226535),
        Some(1.0),
        Some(33.0),
    ),
    (
        2,
        41.0,
        19.7858536585,
        4.51930413648,
        "",
        None,
        None,
        None,
        None,
    ),
    (
        2,
        36.0,
        22.7308333333,
        4.6915957535,
        "g",
        Some(0.2732692944),
        Some(1.240065552),
        Some(1.0),
        Some(34.0),
    ),
    (
        3,
        15.0,
        22.9913333333,
        5.14436288804,
        "",
        None,
        None,
        None,
        None,
    ),
    (3, 20.0, 25.4995, 4.42536049676, "", None, None, None, None),
    (5, 19.0, 21.91, 4.33890795273, "", None, None, None, None),
    (
        5,
        17.0,
        23.6482352941,
        5.02747480761,
        "",
        None,
        None,
        None,
        None,
    ),
];

fn engine() -> Engine {
    let mut engine = Engine::default();
    run(&mut engine, DATA);
    engine
}

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance * expected.abs().max(1e-300),
        "{actual} is not {expected}"
    );
}

const PREDICTORS: &str = "o [o] g [n] b [n] g4 [n]";

fn matches_r(command: &str, expected: &[Node]) -> Vec<Table> {
    let mut engine = engine();
    let tables = run(
        &mut engine,
        &format!("{command} /PRINT TREETABLE /TREE DISPLAY=NONE."),
    );
    let tree = table(&tables, "Tree Table");
    assert_eq!(tree.rows.len(), expected.len(), "{command}");
    let c = |name: &str| column(tree, name);
    for (id, (row, want)) in tree.rows.iter().zip(expected).enumerate() {
        if id > 0 {
            assert_eq!(
                number(&row[c("Parent Node")]),
                want.0 as f64,
                "parent of node {id}"
            );
        }
        assert_eq!(number(&row[c("N")]), want.1, "N of node {id}");
        close(number(&row[c("Mean")]), want.2, 1e-9);
        close(number(&row[c("Std. Deviation")]), want.3, 1e-9);
        assert_eq!(
            text(&row[c("Variable")]),
            want.4,
            "split variable of node {id}"
        );
        for (name, expected) in [
            ("Adj. Sig.", want.5),
            ("F", want.6),
            ("df", want.7),
            ("Error df", want.8),
        ] {
            match expected {
                Some(e) => close(number(&row[c(name)]), e, 1e-8),
                None => assert!(matches!(row[c(name)], Cell::Empty), "node {id}, {name}"),
            }
        }
    }
    tables
}

#[test]
fn chaid_of_a_scale_dependent_merges_by_the_f_test() {
    let tables = matches_r(
        &format!(
            "TREE r [s] BY {PREDICTORS} /METHOD TYPE=CHAID /GROWTHLIMIT MAXDEPTH=3 MINPARENTSIZE=30 MINCHILDSIZE=12"
        ),
        EXPECTED_C1,
    );
    let summary = table(
        &run(
            &mut engine(),
            &format!("TREE r [s] BY {PREDICTORS} /PRINT MODELSUMMARY /TREE DISPLAY=NONE."),
        ),
        "Model Summary",
    )
    .rows
    .len();
    assert!(summary > 5);
    assert!(tables.iter().any(|t| t.title == "Tree Table"));
}

#[test]
fn a_looser_alpha_grows_the_tree_deeper() {
    matches_r(
        &format!(
            "TREE r [s] BY {PREDICTORS} /METHOD TYPE=CHAID /CHAID ALPHASPLIT=.3 ALPHAMERGE=.2 /GROWTHLIMIT MAXDEPTH=4 MINPARENTSIZE=12 MINCHILDSIZE=5"
        ),
        EXPECTED_C3,
    );
}

#[test]
fn exhaustive_chaid_of_a_scale_dependent() {
    matches_r(
        &format!(
            "TREE r [s] BY {PREDICTORS} /METHOD TYPE=EXHAUSTIVECHAID /CHAID ALPHASPLIT=.3 /GROWTHLIMIT MAXDEPTH=4 MINPARENTSIZE=12 MINCHILDSIZE=5"
        ),
        EXPECTED_E1,
    );
}

#[test]
fn a_scale_dependent_is_saved_as_its_node_mean_and_ignores_the_chi_square_settings() {
    let mut engine = engine();
    run(
        &mut engine,
        &format!(
            "TREE r [s] BY {PREDICTORS} /CHAID CHISQUARE=LR CONVERGE=.01 /GROWTHLIMIT MAXDEPTH=2 MINPARENTSIZE=30 MINCHILDSIZE=12 \
             /SAVE NODEID(node) PREDVAL(guess) /PRINT NONE."
        ),
    );
    let warnings = engine.warnings().to_vec();
    assert!(
        warnings.iter().any(|w| w.contains("CHISQUARE")),
        "{warnings:?}"
    );
    assert!(
        warnings.iter().any(|w| w.contains("CONVERGE")),
        "{warnings:?}"
    );
    let data = engine.dataset().expect("data");
    let values = |name: &str| -> Vec<f64> {
        data.variable(name)
            .unwrap()
            .numeric()
            .unwrap()
            .iter()
            .map(|v| v.unwrap())
            .collect()
    };
    let (node, guess, r) = (values("node"), values("guess"), values("r"));
    let mut seen = 0;
    for id in node.iter().copied().fold(Vec::<f64>::new(), |mut a, n| {
        if !a.contains(&n) {
            a.push(n);
        }
        a
    }) {
        let members: Vec<usize> = (0..node.len()).filter(|&i| node[i] == id).collect();
        let mean = members.iter().map(|&i| r[i]).sum::<f64>() / members.len() as f64;
        assert!(members.iter().all(|&i| (guess[i] - mean).abs() < 1e-9));
        seen += members.len();
    }
    assert_eq!(seen, 150);
}

/// With an influence k each case counts k times in the F test (its sums of squares), in the node
/// means the nodes predict and shows, while the sizes, the error degrees of freedom and the
/// standard deviation count the cases once. The expected root split of the invented sample, from
/// an independent R implementation of the manual's weighted F statistic with the same merging.
#[test]
fn an_influence_weights_the_f_test_and_the_node_means() {
    let mut engine = engine();
    let tables = run(
        &mut engine,
        &format!(
            "COMPUTE k = 1 + 0.5 * o + 2 * (b = 2).
             TREE r [s] BY {PREDICTORS} /INFLUENCE k
              /GROWTHLIMIT MAXDEPTH=1 MINPARENTSIZE=2 MINCHILDSIZE=1
              /PRINT TREETABLE /TREE DISPLAY=NONE."
        ),
    );
    let tree = table(&tables, "Tree Table");
    let c = |name: &str| column(tree, name);
    let want = [
        (150.0, 21.8978969957, 5.17539575333),
        (38.0, 19.02, 4.81500452371),
        (77.0, 21.7547609148, 4.80350930827),
        (35.0, 24.9367965368, 4.84014179596),
    ];
    assert_eq!(tree.rows.len(), 4);
    for (row, (n, mean, sd)) in tree.rows.iter().zip(want) {
        assert_eq!(number(&row[c("N")]), n);
        close(number(&row[c("Mean")]), mean, 1e-9);
        close(number(&row[c("Std. Deviation")]), sd, 1e-9);
    }
    let root = &tree.rows[0];
    assert_eq!(text(&root[c("Variable")]), "g");
    close(number(&root[c("F")]), 14.0951743854, 1e-8);
    close(number(&root[c("Adj. Sig.")]), 1.50652841798e-05, 1e-8);
    assert_eq!(number(&root[c("df")]), 2.0);
    assert_eq!(number(&root[c("Error df")]), 147.0);
}
