//! TREE with COSTS CUSTOM on an invented sample of 150 cases (y with 2 classes, y3 with 3, by x1,
//! x2, o and g among others). The expected CRT trees with Gini and costs, their assignments and
//! risks come from an independent grower written in R from the manual's rules: the Gini measure
//! with costs i(t) = sum over i and j of C(i|j) p(i|t) p(j|t), the assignment of the class with the
//! least expected cost, the risk and its standard error as the mean cost of the assignments (M1 for
//! priors from the data, M2 otherwise). Other checks are by symmetry: a cost of c on every
//! misclassification scales improvements, risk and error by c.

use crate::common::DATA;
use crate::common::{column, number, run, table, text};
use statscraft_engine::{Cell, Engine};

/// Parent node, class counts, the assigned class, the split variable and its improvement.
type Node = (usize, &'static [f64], usize, &'static str, Option<f64>);

const EXPECTED_K1: &[Node] = &[
    (0, &[70.0, 48.0, 32.0], 3, "x1", Some(0.451577777778)),
    (0, &[52.0, 7.0, 1.0], 1, "o", Some(0.0127587301587)),
    (0, &[18.0, 41.0, 31.0], 3, "g", Some(0.163808080808)),
    (1, &[33.0, 2.0, 0.0], 1, "g", Some(0.00406349206349)),
    (1, &[19.0, 5.0, 1.0], 1, "", None),
    (2, &[14.0, 6.0, 2.0], 2, "", None),
    (2, &[4.0, 35.0, 29.0], 3, "x1", Some(0.035)),
    (3, &[13.0, 2.0, 0.0], 1, "", None),
    (3, &[20.0, 0.0, 0.0], 1, "", None),
    (6, &[4.0, 30.0, 17.0], 3, "", None),
    (6, &[0.0, 5.0, 12.0], 3, "", None),
];
const RISK_K1: (f64, f64) = (0.553333333333, 0.0676833586418);

const EXPECTED_K2: &[Node] = &[
    (0, &[70.0, 48.0, 32.0], 3, "x1", Some(0.453881899556)),
    (0, &[52.0, 7.0, 1.0], 1, "o", Some(0.0190353374129)),
    (0, &[18.0, 41.0, 31.0], 3, "g", Some(0.122991099095)),
    (1, &[33.0, 2.0, 0.0], 1, "g", Some(0.00566886537659)),
    (1, &[19.0, 5.0, 1.0], 2, "", None),
    (2, &[14.0, 6.0, 2.0], 2, "", None),
    (2, &[4.0, 35.0, 29.0], 3, "x1", Some(0.0430184473708)),
    (3, &[13.0, 2.0, 0.0], 1, "", None),
    (3, &[20.0, 0.0, 0.0], 1, "", None),
    (6, &[3.0, 30.0, 16.0], 3, "", None),
    (6, &[1.0, 5.0, 13.0], 3, "", None),
];
const RISK_K2: (f64, f64) = (0.523412698413, 0.0494226013367);

const EXPECTED_K3: &[Node] = &[
    (0, &[88.0, 62.0], 2, "x1", Some(0.132240102171)),
    (0, &[49.0, 14.0], 2, "x2", Some(0.0225342859489)),
    (0, &[39.0, 48.0], 2, "x2", Some(0.103325295394)),
    (1, &[14.0, 8.0], 2, "", None),
    (1, &[35.0, 6.0], 1, "x1", Some(0.0103648811608)),
    (2, &[17.0, 5.0], 2, "", None),
    (2, &[22.0, 43.0], 2, "x2", Some(0.0083966033966)),
    (4, &[17.0, 5.0], 2, "", None),
    (4, &[18.0, 1.0], 1, "", None),
    (6, &[9.0, 12.0], 2, "", None),
    (6, &[13.0, 31.0], 2, "", None),
];
const RISK_K3: (f64, f64) = (0.493333333333, 0.0469009989627);

const EXPECTED_PB0: &[(usize, &[f64], usize, &str)] = &[
    (0, &[70.0, 48.0, 32.0], 2, "x1"),
    (0, &[52.0, 7.0, 1.0], 1, "o"),
    (0, &[18.0, 41.0, 31.0], 3, "x1"),
    (1, &[33.0, 2.0, 0.0], 1, "x2"),
    (1, &[19.0, 5.0, 1.0], 1, "x2"),
    (2, &[18.0, 33.0, 17.0], 2, "o"),
    (2, &[0.0, 8.0, 14.0], 3, ""),
    (3, &[16.0, 2.0, 0.0], 1, "x2"),
    (3, &[17.0, 0.0, 0.0], 1, ""),
    (4, &[9.0, 0.0, 0.0], 1, ""),
    (4, &[10.0, 5.0, 1.0], 2, ""),
    (5, &[11.0, 17.0, 6.0], 2, ""),
    (5, &[7.0, 16.0, 11.0], 2, "x2"),
    (7, &[11.0, 0.0, 0.0], 1, ""),
    (7, &[5.0, 2.0, 0.0], 2, ""),
    (12, &[6.0, 14.0, 4.0], 2, ""),
    (12, &[1.0, 2.0, 7.0], 3, ""),
];

const EXPECTED_PB1: &[(usize, &[f64], usize, &str)] = &[
    (0, &[70.0, 48.0, 32.0], 2, "x1"),
    (0, &[52.0, 7.0, 1.0], 1, "o"),
    (0, &[18.0, 41.0, 31.0], 3, "x1"),
    (1, &[33.0, 2.0, 0.0], 1, ""),
    (1, &[19.0, 5.0, 1.0], 1, "x2"),
    (2, &[18.0, 33.0, 17.0], 2, "o"),
    (2, &[0.0, 8.0, 14.0], 3, ""),
    (4, &[9.0, 0.0, 0.0], 1, ""),
    (4, &[10.0, 5.0, 1.0], 2, ""),
    (5, &[11.0, 17.0, 6.0], 2, ""),
    (5, &[7.0, 16.0, 11.0], 2, "x2"),
    (10, &[6.0, 14.0, 4.0], 2, ""),
    (10, &[1.0, 2.0, 7.0], 3, ""),
];

const EXPECTED_A1: &[Node] = &[
    (0, &[70.0, 48.0, 32.0], 3, "x1", Some(0.130462536446)),
    (0, &[52.0, 7.0, 1.0], 1, "o", Some(0.00907743031857)),
    (0, &[18.0, 41.0, 31.0], 3, "g", Some(0.0326284616994)),
    (1, &[33.0, 2.0, 0.0], 1, "g", Some(0.00366002905148)),
    (1, &[19.0, 5.0, 1.0], 1, "", None),
    (2, &[17.0, 23.0, 9.0], 2, "x1", Some(0.0221958007823)),
    (2, &[1.0, 18.0, 22.0], 3, "x1", Some(0.0348837653236)),
    (3, &[13.0, 2.0, 0.0], 1, "", None),
    (3, &[20.0, 0.0, 0.0], 1, "", None),
    (5, &[17.0, 16.0, 3.0], 2, "", None),
    (5, &[0.0, 7.0, 6.0], 3, "", None),
    (6, &[0.0, 16.0, 9.0], 2, "", None),
    (6, &[1.0, 2.0, 13.0], 3, "", None),
];
const RISK_A1: (f64, f64) = (0.343525179856, 0.0441425363519);

const EXPECTED_A2: &[Node] = &[
    (0, &[70.0, 48.0, 32.0], 3, "x1", Some(0.0949257563006)),
    (0, &[52.0, 7.0, 1.0], 1, "o", Some(0.00998744669804)),
    (0, &[18.0, 41.0, 31.0], 3, "g", Some(0.0293262835907)),
    (1, &[33.0, 2.0, 0.0], 1, "g", Some(0.00409025438461)),
    (1, &[19.0, 5.0, 1.0], 1, "", None),
    (2, &[17.0, 23.0, 9.0], 3, "x1", Some(0.0226556297579)),
    (2, &[1.0, 18.0, 22.0], 3, "x1", Some(0.0288676393084)),
    (3, &[13.0, 2.0, 0.0], 1, "", None),
    (3, &[20.0, 0.0, 0.0], 1, "", None),
    (5, &[17.0, 16.0, 3.0], 2, "", None),
    (5, &[0.0, 7.0, 6.0], 3, "", None),
    (6, &[0.0, 16.0, 9.0], 3, "", None),
    (6, &[1.0, 2.0, 13.0], 3, "", None),
];
const RISK_A2: (f64, f64) = (0.311996336996, 0.0386510710614);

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

const SMALL: &str = "/GROWTHLIMIT MAXDEPTH=3 MINPARENTSIZE=30 MINCHILDSIZE=12";

/// The tree table and the risk of a command.
/// The rows of the tree table, the columns of the assignment, the variable and the improvement,
/// the risk and its error, and the warnings.
type Grown = (Vec<Vec<Cell>>, Vec<usize>, (f64, f64), Vec<String>);

fn grown(command: &str) -> Grown {
    let mut engine = engine();
    let tables = run(
        &mut engine,
        &format!("{command} /PRINT RISK TREETABLE /TREE DISPLAY=NONE."),
    );
    let tree = table(&tables, "Tree Table");
    let improvement = tree.columns.iter().position(|c| c == "Improvement");
    let columns: Vec<usize> = ["Predicted Category", "Variable"]
        .iter()
        .map(|c| column(tree, c))
        .chain(improvement)
        .collect();
    let risk = table(&tables, "Risk");
    (
        tree.rows.clone(),
        columns,
        (number(&risk.rows[0][0]), number(&risk.rows[0][1])),
        engine.warnings().to_vec(),
    )
}

/// The tree of `command` against the R grower's nodes and risk.
fn matches_r(command: &str, classes: usize, expected: &[Node], risk: (f64, f64)) {
    let (rows, columns, found, warnings) = grown(command);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(rows.len(), expected.len(), "{command}");
    let parent = 1;
    for (id, (row, want)) in rows.iter().zip(expected).enumerate() {
        if id > 0 {
            assert_eq!(number(&row[parent]), want.0 as f64, "parent of node {id}");
        }
        for j in 0..classes {
            assert_eq!(number(&row[3 + 2 * j]), want.1[j], "node {id}, class {j}");
        }
        assert_eq!(
            text(&row[columns[0]]),
            want.2.to_string(),
            "assignment of node {id}"
        );
        assert_eq!(
            text(&row[columns[1]]),
            want.3,
            "split variable of node {id}"
        );
        match want.4 {
            Some(g) => close(number(&row[columns[2]]), g, 1e-9),
            None => assert!(matches!(row[columns[2]], Cell::Empty), "node {id} splits"),
        }
    }
    close(found.0, risk.0, 1e-9);
    close(found.1, risk.1, 1e-9);
}

#[test]
fn three_classes_with_asymmetric_costs_and_priors_from_the_data() {
    matches_r(
        &format!(
            "TREE y3 [n] BY x1 [s] x2 [s] o [o] g [n] /METHOD TYPE=CRT /COSTS CUSTOM=3 1 [5] 3 2 [2] 2 1 [3] {SMALL}"
        ),
        3,
        EXPECTED_K1,
        RISK_K1,
    );
}

#[test]
fn three_classes_with_asymmetric_costs_and_equal_priors() {
    matches_r(
        &format!(
            "TREE y3 [n] BY x1 [s] x2 [s] o [o] g [n] /METHOD TYPE=CRT /PRIORS EQUAL /COSTS CUSTOM=3 1 [5] 3 2 [2] 2 1 [3] {SMALL}"
        ),
        3,
        EXPECTED_K2,
        RISK_K2,
    );
}

#[test]
fn two_classes_with_a_cost_on_one_kind_of_mistake() {
    matches_r(
        &format!(
            "TREE y [n] BY x1 [s] x2 [s] o [o] /METHOD TYPE=CRT /COSTS CUSTOM=2 1 [4] {SMALL}"
        ),
        2,
        EXPECTED_K3,
        RISK_K3,
    );
}

#[test]
fn one_cost_on_every_mistake_scales_improvements_risk_and_error() {
    let plain =
        "TREE y3 [n] BY x1 [s] x2 [s] o [o] g [n] /METHOD TYPE=CRT /CRT MINIMPROVEMENT=.0000001";
    let costs = "/COSTS CUSTOM=1 2 [3] 1 3 [3] 2 1 [3] 2 3 [3] 3 1 [3] 3 2 [3]";
    let (a, columns, risk_a, _) = grown(&format!("{plain} {SMALL}"));
    let (b, _, risk_b, _) = grown(&format!("{plain} {costs} {SMALL}"));
    assert_eq!(a.len(), b.len());
    let mut compared = 0;
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(text(&x[columns[0]]), text(&y[columns[0]]));
        assert_eq!(text(&x[columns[1]]), text(&y[columns[1]]));
        if let (Cell::Number(g), Cell::Number(h)) = (&x[columns[2]], &y[columns[2]]) {
            close(*h, 3.0 * g, 1e-9);
            compared += 1;
        } else {
            // a node with no improvement (a leaf) is one in both trees
            assert_eq!(x[columns[2]], y[columns[2]]);
        }
    }
    assert!(compared > 0, "no improvement was compared");
    close(risk_b.0, 3.0 * risk_a.0, 1e-9);
    close(risk_b.1, 3.0 * risk_a.1, 1e-9);
}

#[test]
fn two_classes_scale_the_improvement_by_the_mean_of_the_two_costs() {
    let plain = "TREE y [n] BY x1 [s] x2 [s] o [o] /METHOD TYPE=CRT";
    let (a, columns, _, _) = grown(&format!("{plain} {SMALL}"));
    // 4 for a case of class 2 assigned class 1, 1 the other way: the Gini measure is (4 + 1) / 2
    // times the plain one, so the same splits are best
    let (b, _, _, _) = grown(&format!("{plain} /COSTS CUSTOM=2 1 [4] {SMALL}"));
    assert_eq!(a.len(), b.len());
    let mut compared = 0;
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(text(&x[columns[1]]), text(&y[columns[1]]));
        if let (Cell::Number(g), Cell::Number(h)) = (&x[columns[2]], &y[columns[2]]) {
            close(*h, 2.5 * g, 1e-9);
            compared += 1;
        } else {
            assert_eq!(x[columns[2]], y[columns[2]]);
        }
    }
    assert!(compared > 0, "no improvement was compared");
}

#[test]
fn costs_leave_chaid_quest_and_twoing_trees_as_they_are_and_change_assignments() {
    let costs = "/COSTS CUSTOM=3 1 [9] 3 2 [9] 2 1 [4]";
    let methods = [
        "/METHOD TYPE=CHAID",
        "/METHOD TYPE=CRT /CRT IMPURITY=TWOING",
        "/METHOD TYPE=QUEST",
    ];
    let mut moved = false;
    for method in methods {
        let command = format!("TREE y3 [n] BY x1 [s] x2 [s] o [o] {method} {SMALL}");
        let (a, columns_a, risk_a, _) = grown(&command);
        let (b, columns_b, risk_b, _) = grown(&format!("{command} {costs}"));
        assert_eq!(a.len(), b.len(), "{method}");
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(text(&x[columns_a[1]]), text(&y[columns_b[1]]), "{method}");
            for k in 3..9 {
                assert_eq!(x[k], y[k], "{method}");
            }
            moved |= text(&x[columns_a[0]]) != text(&y[columns_b[0]]);
        }
        assert!((risk_a.0 - risk_b.0).abs() > 1e-9, "{method}");
    }
    assert!(moved, "no assignment changed");
}

#[test]
fn what_costs_cannot_say_is_warned() {
    let mut engine = engine();
    run(
        &mut engine,
        &format!(
            "TREE y3 [n] BY x1 [s] /METHOD TYPE=CRT /COSTS CUSTOM=1 1 [2] 7 1 [3] 2 1 [4] {SMALL}."
        ),
    );
    let warnings = engine.warnings().to_vec();
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("classifying category 1 correctly")),
        "{warnings:?}"
    );
    assert!(
        warnings.iter().any(|w| w.contains("not in the analysis")),
        "{warnings:?}"
    );
    let mut engine = self::engine();
    run(
        &mut engine,
        "TREE r [s] BY x1 [s] /METHOD TYPE=CRT /COSTS CUSTOM=1 2 [3].",
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("COSTS needs a categorical"))
    );
}

#[test]
fn pruning_counts_the_cost_of_each_nodes_assignment() {
    for (b, expected) in [(0, EXPECTED_PB0), (1, EXPECTED_PB1)] {
        let command = format!(
            "TREE y3 [n] BY x1 [s] x2 [s] o [o] z [s] /METHOD TYPE=CRT MAXSURROGATES=0 PRUNE=SE({b})              /CRT MINIMPROVEMENT=.0000001 /COSTS CUSTOM=3 1 [6] 3 2 [2] 2 1 [3] 1 3 [2]              /GROWTHLIMIT MAXDEPTH=5 MINPARENTSIZE=10 MINCHILDSIZE=5"
        );
        let (rows, columns, _, _) = grown(&command);
        assert_eq!(rows.len(), expected.len(), "b = {b}");
        for (id, (row, want)) in rows.iter().zip(expected).enumerate() {
            if id > 0 {
                assert_eq!(
                    number(&row[1]),
                    want.0 as f64,
                    "parent of node {id}, b = {b}"
                );
            }
            for j in 0..3 {
                assert_eq!(number(&row[3 + 2 * j]), want.1[j], "node {id}, class {j}");
            }
            assert_eq!(
                text(&row[columns[0]]),
                want.2.to_string(),
                "assignment of node {id}"
            );
            assert_eq!(
                text(&row[columns[1]]),
                want.3,
                "split variable of node {id}"
            );
        }
    }
}

#[test]
fn adjusted_priors_fold_the_costs_into_the_priors_and_drop_the_costs() {
    // C(j), the sum over the assigned categories of the cost of j, is 2, 4 and 7 here; the priors
    // times that, scaled to sum to 1, grow the tree, assign its nodes and weigh the risk
    let costs = "/COSTS CUSTOM=3 1 [5] 3 2 [2] 2 1 [3]";
    matches_r(
        &format!(
            "TREE y3 [n] BY x1 [s] x2 [s] o [o] g [n] /METHOD TYPE=CRT {costs} /PRIORS ADJUST=YES {SMALL}"
        ),
        3,
        EXPECTED_A1,
        RISK_A1,
    );
    matches_r(
        &format!(
            "TREE y3 [n] BY x1 [s] x2 [s] o [o] g [n] /METHOD TYPE=CRT {costs} /PRIORS EQUAL ADJUST=YES {SMALL}"
        ),
        3,
        EXPECTED_A2,
        RISK_A2,
    );
}

#[test]
fn adjusting_with_equal_costs_changes_nothing_and_chaid_ignores_the_priors() {
    let tree = "TREE y3 [n] BY x1 [s] x2 [s] o [o] g [n]";
    for method in ["/METHOD TYPE=CRT", "/METHOD TYPE=QUEST"] {
        let (a, _, risk_a, _) = grown(&format!("{tree} {method} {SMALL}"));
        let (b, _, risk_b, _) = grown(&format!("{tree} {method} /PRIORS ADJUST=YES {SMALL}"));
        assert_eq!(a, b, "{method}");
        assert_eq!(risk_a, risk_b, "{method}");
    }
    // CHAID takes no priors, so the adjustment is ignored (with a warning) and the costs still
    // decide the assignments
    let costs = "/COSTS CUSTOM=3 1 [9] 2 1 [4]";
    let chaid = format!("{tree} /METHOD TYPE=CHAID {costs} {SMALL}");
    let (a, _, risk_a, _) = grown(&chaid);
    let (b, _, risk_b, warnings) = grown(&format!("{chaid} /PRIORS ADJUST=YES"));
    assert_eq!(a, b);
    assert_eq!(risk_a, risk_b);
    assert!(
        warnings.iter().any(|w| w.contains("PRIORS")),
        "{warnings:?}"
    );
}
