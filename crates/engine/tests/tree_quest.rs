//! TREE with METHOD TYPE=QUEST on an invented sample of 150 cases: y (1, 2) and y3 (1 to 3) by
//! x1 (scale), x2 (scale, ties), o (ordinal 1 to 4), g (nominal 1 to 4), xm (x1 with 14
//! system-missing values), z (scale with 6 missing), r (scale), b (nominal, two categories that
//! follow y), v (scale whose spread, not its mean, follows y) and zv (scale, constant in class 2 of
//! y), g4 (g with category 4 split in two: five categories) and gm (g with 6 missing values). The expected trees come from an independent grower written in R from the manual's rules
//! (F by lm and anova, Pearson chi-square by chisq.test, Levene as the F on the absolute
//! deviations, 2-means by kmeans, the quadratic discriminant roots by polyroot, then the
//! surrogates and pruning of the CRT grower's checks).

use crate::common::DATA;
use crate::common::{column, number, run, table, text};
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

/// Parent node, class counts, the assigned class, the split variable, the test that chose it, its
/// statistic, df, error df and significance, and the split point of a scale or ordinal predictor.
type Node = (
    usize,
    &'static [f64],
    usize,
    &'static str,
    &'static str,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
);

const EXPECTED_A: &[Node] = &[
    (
        0,
        &[88.0, 62.0],
        1,
        "x1",
        "F",
        Some(12.53259364),
        Some(1.0),
        Some(148.0),
        Some(0.0005349135583),
        Some(44.24012212),
    ),
    (
        0,
        &[59.0, 31.0],
        1,
        "x1",
        "F",
        Some(8.662092258),
        Some(1.0),
        Some(88.0),
        Some(0.004153647691),
        Some(37.49356583),
    ),
    (
        0,
        &[29.0, 31.0],
        2,
        "x2",
        "F",
        Some(10.05429715),
        Some(1.0),
        Some(58.0),
        Some(0.002428725314),
        Some(6.138670985),
    ),
    (1, &[52.0, 18.0], 1, "", "", None, None, None, None, None),
    (1, &[7.0, 13.0], 2, "", "", None, None, None, None, None),
    (2, &[19.0, 8.0], 1, "", "", None, None, None, None, None),
    (2, &[10.0, 23.0], 2, "", "", None, None, None, None, None),
];

const EXPECTED_B: &[Node] = &[
    (
        0,
        &[70.0, 48.0, 32.0],
        1,
        "x1",
        "F",
        Some(50.68026572),
        Some(2.0),
        Some(147.0),
        Some(1.816579629e-17),
        Some(34.72588732),
    ),
    (
        0,
        &[53.0, 8.0, 3.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        0,
        &[17.0, 40.0, 29.0],
        2,
        "x1",
        "F",
        Some(5.199051331),
        Some(2.0),
        Some(83.0),
        Some(0.007459532312),
        Some(54.77226282),
    ),
    (
        2,
        &[17.0, 35.0, 20.0],
        2,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (2, &[0.0, 5.0, 9.0], 3, "", "", None, None, None, None, None),
];

const EXPECTED_C: &[Node] = &[
    (
        0,
        &[88.0, 62.0],
        1,
        "b",
        "Chi-Square",
        Some(43.90275458),
        Some(1.0),
        None,
        Some(3.451028421e-11),
        None,
    ),
    (0, &[68.0, 14.0], 1, "", "", None, None, None, None, None),
    (0, &[20.0, 48.0], 2, "", "", None, None, None, None, None),
];

const EXPECTED_D: &[Node] = &[
    (
        0,
        &[88.0, 62.0],
        1,
        "v",
        "Levene F",
        Some(79.74862741),
        Some(1.0),
        Some(148.0),
        Some(1.53590164e-15),
        Some(34.34857785),
    ),
    (
        0,
        &[86.0, 41.0],
        1,
        "v",
        "F",
        Some(34.17839118),
        Some(1.0),
        Some(125.0),
        Some(4.112221839e-08),
        Some(25.35156197),
    ),
    (0, &[2.0, 21.0], 2, "", "", None, None, None, None, None),
    (1, &[2.0, 17.0], 2, "", "", None, None, None, None, None),
    (1, &[84.0, 24.0], 1, "", "", None, None, None, None, None),
];

const EXPECTED_E: &[Node] = &[
    (
        0,
        &[88.0, 62.0],
        1,
        "zv",
        "F",
        Some(45.99309583),
        Some(1.0),
        Some(148.0),
        Some(2.648109379e-10),
        Some(8.0),
    ),
    (0, &[65.0, 0.0], 1, "", "", None, None, None, None, None),
    (
        0,
        &[23.0, 62.0],
        2,
        "zv",
        "F",
        Some(90.59631568),
        Some(1.0),
        Some(83.0),
        Some(6.005563561e-15),
        Some(8.0),
    ),
    (2, &[2.0, 62.0], 2, "", "", None, None, None, None, None),
    (2, &[21.0, 0.0], 1, "", "", None, None, None, None, None),
];

const EXPECTED_F: &[Node] = &[
    (
        0,
        &[70.0, 48.0, 32.0],
        1,
        "x1",
        "F",
        Some(50.68026572),
        Some(2.0),
        Some(147.0),
        Some(1.816579629e-17),
        Some(30.81044301),
    ),
    (
        0,
        &[49.0, 7.0, 1.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        0,
        &[21.0, 41.0, 31.0],
        3,
        "x1",
        "F",
        Some(6.33567793),
        Some(2.0),
        Some(90.0),
        Some(0.00266498364),
        Some(45.09037698),
    ),
    (
        2,
        &[12.0, 17.0, 8.0],
        2,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        2,
        &[9.0, 24.0, 23.0],
        3,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
];

const EXPECTED_G: &[Node] = &[
    (
        0,
        &[88.0, 62.0],
        1,
        "b",
        "Chi-Square",
        Some(43.90275458),
        Some(1.0),
        None,
        Some(3.451028421e-11),
        None,
    ),
    (0, &[68.0, 14.0], 1, "", "", None, None, None, None, None),
    (
        0,
        &[20.0, 48.0],
        2,
        "z",
        "F",
        Some(10.96607522),
        Some(1.0),
        Some(63.0),
        Some(0.001539373067),
        Some(5.22315824),
    ),
    (2, &[10.0, 8.0], 1, "", "", None, None, None, None, None),
    (2, &[10.0, 40.0], 2, "", "", None, None, None, None, None),
];

const SURROGATES_G: &[(usize, &str, f64)] = &[
    (0, "xm", 0.1269071848),
    (0, "z", 0.07872852032),
    (0, "x2", 0.02941176471),
    (2, "xm", 1.0),
    (2, "x2", 0.05518707483),
];

const EXPECTED_H: &[Node] = &[
    (
        0,
        &[70.0, 48.0, 32.0],
        1,
        "z",
        "F",
        Some(49.90522955),
        Some(2.0),
        Some(141.0),
        Some(4.091057407e-17),
        Some(7.018504279),
    ),
    (
        0,
        &[54.0, 10.0, 4.0],
        1,
        "o",
        "F",
        Some(5.053646768),
        Some(2.0),
        Some(65.0),
        Some(0.009120432444),
        Some(2.744708995),
    ),
    (
        0,
        &[16.0, 38.0, 28.0],
        2,
        "z",
        "F",
        Some(4.766164778),
        Some(2.0),
        Some(73.0),
        Some(0.01133716873),
        Some(9.547235023),
    ),
    (
        1,
        &[34.0, 2.0, 0.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        1,
        &[20.0, 8.0, 4.0],
        1,
        "x2",
        "F",
        Some(5.138634427),
        Some(2.0),
        Some(29.0),
        Some(0.01229482603),
        Some(8.129470352),
    ),
    (
        2,
        &[8.0, 14.0, 8.0],
        2,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        2,
        &[8.0, 24.0, 20.0],
        2,
        "z",
        "F",
        Some(4.246583851),
        Some(2.0),
        Some(43.0),
        Some(0.02074699484),
        Some(10.0),
    ),
    (
        4,
        &[14.0, 3.0, 0.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (4, &[6.0, 5.0, 4.0], 1, "", "", None, None, None, None, None),
    (
        6,
        &[8.0, 15.0, 6.0],
        2,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        6,
        &[0.0, 9.0, 14.0],
        3,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
];

const EXPECTED_I: &[Node] = &[(0, &[88.0, 62.0], 1, "", "", None, None, None, None, None)];

const EXPECTED_P0: &[Node] = &[
    (
        0,
        &[70.0, 48.0, 32.0],
        1,
        "x1",
        "F",
        Some(50.68026572),
        Some(2.0),
        Some(147.0),
        Some(1.816579629e-17),
        Some(34.72588732),
    ),
    (
        0,
        &[53.0, 8.0, 3.0],
        1,
        "z",
        "Levene F",
        Some(4.763094227),
        Some(2.0),
        Some(59.0),
        Some(0.01208830317),
        Some(4.776836158),
    ),
    (
        0,
        &[17.0, 40.0, 29.0],
        2,
        "z",
        "F",
        Some(5.232082022),
        Some(2.0),
        Some(79.0),
        Some(0.007347343276),
        Some(10.92108989),
    ),
    (
        1,
        &[29.0, 5.0, 1.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        1,
        &[24.0, 3.0, 2.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        2,
        &[17.0, 31.0, 15.0],
        2,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        2,
        &[0.0, 9.0, 14.0],
        3,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
];

const EXPECTED_PB0: &[Node] = &[
    (
        0,
        &[70.0, 48.0, 32.0],
        1,
        "x1",
        "F",
        Some(50.68026572),
        Some(2.0),
        Some(147.0),
        Some(1.816579629e-17),
        Some(34.72588732),
    ),
    (
        0,
        &[53.0, 8.0, 3.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        0,
        &[17.0, 40.0, 29.0],
        2,
        "z",
        "F",
        Some(5.232082022),
        Some(2.0),
        Some(79.0),
        Some(0.007347343276),
        Some(10.92108989),
    ),
    (
        2,
        &[17.0, 31.0, 15.0],
        2,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        2,
        &[0.0, 9.0, 14.0],
        3,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
];

const EXPECTED_PB1: &[Node] = &[
    (
        0,
        &[70.0, 48.0, 32.0],
        1,
        "x1",
        "F",
        Some(50.68026572),
        Some(2.0),
        Some(147.0),
        Some(1.816579629e-17),
        Some(34.72588732),
    ),
    (
        0,
        &[53.0, 8.0, 3.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        0,
        &[17.0, 40.0, 29.0],
        2,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
];

const EXPECTED_N2: &[Node] = &[
    (
        0,
        &[70.0, 48.0, 32.0],
        1,
        "g4",
        "Chi-Square",
        Some(30.47086303),
        Some(8.0),
        None,
        Some(0.0001744584443),
        None,
    ),
    (
        0,
        &[30.0, 6.0, 2.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        0,
        &[40.0, 42.0, 30.0],
        2,
        "o",
        "F",
        Some(4.121319045),
        Some(2.0),
        Some(109.0),
        Some(0.01881827972),
        Some(1.079889979),
    ),
    (
        2,
        &[18.0, 11.0, 5.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        2,
        &[22.0, 31.0, 25.0],
        2,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
];

const EXPECTED_N3: &[Node] = &[
    (
        0,
        &[70.0, 48.0, 32.0],
        1,
        "z",
        "F",
        Some(49.90522955),
        Some(2.0),
        Some(141.0),
        Some(4.091057407e-17),
        Some(7.018504279),
    ),
    (
        0,
        &[54.0, 12.0, 4.0],
        1,
        "x2",
        "Levene F",
        Some(5.893845765),
        Some(2.0),
        Some(67.0),
        Some(0.004386824883),
        Some(8.462121212),
    ),
    (
        0,
        &[16.0, 36.0, 28.0],
        2,
        "gm",
        "Chi-Square",
        Some(31.80107052),
        Some(6.0),
        None,
        Some(1.78145163e-05),
        None,
    ),
    (
        1,
        &[34.0, 7.0, 0.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        1,
        &[20.0, 5.0, 4.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        2,
        &[10.0, 5.0, 2.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        2,
        &[6.0, 31.0, 26.0],
        2,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
];

const SURROGATES_N3: &[(usize, &str, f64)] = &[
    (0, "gm", 0.1166673833),
    (0, "x2", 0.03849654859),
    (1, "z", 0.1466674688),
    (1, "gm", 0.09097133759),
];

const EXPECTED_N4: &[Node] = &[
    (
        0,
        &[70.0, 48.0, 32.0],
        1,
        "g",
        "Chi-Square",
        Some(29.77539109),
        Some(6.0),
        None,
        Some(4.336755423e-05),
        None,
    ),
    (
        0,
        &[30.0, 6.0, 2.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        0,
        &[40.0, 42.0, 30.0],
        3,
        "b",
        "Chi-Square",
        Some(7.89047619),
        Some(2.0),
        None,
        Some(0.01934660949),
        None,
    ),
    (
        2,
        &[27.0, 18.0, 11.0],
        1,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
    (
        2,
        &[13.0, 24.0, 19.0],
        3,
        "",
        "",
        None,
        None,
        None,
        None,
        None,
    ),
];

fn error(engine: &mut Engine, source: &str) -> String {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    for command in &commands {
        if let Err(error) = engine.execute(&command.command) {
            return error.0;
        }
    }
    panic!("no error")
}

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance * expected.abs(),
        "{actual} is not {expected}"
    );
}

fn engine() -> Engine {
    let mut engine = Engine::default();
    run(&mut engine, DATA);
    engine
}

/// Runs a QUEST tree and compares its tree table with `expected`.
fn grown(command: &str, more: &str, classes: usize, expected: &[Node]) -> (Engine, Vec<Table>) {
    let mut engine = engine();
    let source = format!("{command} /PRINT MODELSUMMARY RISK TREETABLE{more} /TREE DISPLAY=NONE.");
    let tables = run(&mut engine, &source);
    let tree = table(&tables, "Tree Table");
    assert_eq!(tree.rows.len(), expected.len(), "{command}");
    let names = [
        "Parent Node",
        "Variable",
        "Test",
        "Statistic",
        "df",
        "Error df",
        "Sig.",
        "Split Point",
    ];
    let c: Vec<usize> = names.iter().map(|n| column(tree, n)).collect();
    let predicted = column(tree, "Predicted Category");
    for (id, (row, want)) in tree.rows.iter().zip(expected).enumerate() {
        if id > 0 {
            assert_eq!(number(&row[c[0]]), want.0 as f64, "parent of node {id}");
        }
        for j in 0..classes {
            // the N column of class j, after Node, Parent Node and Definition
            assert_eq!(number(&row[3 + 2 * j]), want.1[j], "node {id}, class {j}");
        }
        assert_eq!(
            text(&row[predicted]),
            want.2.to_string(),
            "prediction of node {id}"
        );
        assert_eq!(text(&row[c[1]]), want.3, "split variable of node {id}");
        assert_eq!(text(&row[c[2]]), want.4, "test of node {id}");
        for (k, expected) in [
            (3, want.5),
            (4, want.6),
            (5, want.7),
            (6, want.8),
            (7, want.9),
        ] {
            match expected {
                Some(e) => close(number(&row[c[k]]), e, 1e-8),
                None => assert!(matches!(row[c[k]], Cell::Empty), "node {id}, {}", names[k]),
            }
        }
    }
    (engine, tables)
}

const SMALL: &str = "/GROWTHLIMIT MAXDEPTH=3 MINPARENTSIZE=30 MINCHILDSIZE=12";

#[test]
fn f_tests_on_scale_and_ordinal_predictors_two_classes() {
    let (engine, tables) = grown(
        &format!("TREE y [n] BY x1 [s] x2 [s] o [o] /METHOD TYPE=QUEST MAXSURROGATES=0 {SMALL}"),
        "",
        2,
        EXPECTED_A,
    );
    // the cut named in a node is the largest value of the data that goes left
    let tree = table(&tables, "Tree Table");
    assert_eq!(text(&tree.rows[1][2]), "x1 = <= 44.2");
    assert_eq!(text(&tree.rows[2][2]), "x1 = > 44.2");
    assert!(engine.warnings().is_empty(), "{:?}", engine.warnings());
    let summary = table(&tables, "Model Summary");
    assert!(summary.rows.iter().any(|r| text(&r[2]) == "QUEST"));
    assert!(
        summary
            .rows
            .iter()
            .any(|r| text(&r[1]) == "Alpha for Split Selection")
    );
    assert!(
        !summary
            .rows
            .iter()
            .any(|r| text(&r[1]) == "Impurity Measure")
    );
}

#[test]
fn three_classes_make_two_superclasses_by_two_means() {
    grown(
        &format!("TREE y3 [n] BY x1 [s] x2 [s] o [o] /METHOD TYPE=QUEST MAXSURROGATES=0 {SMALL}"),
        "",
        3,
        EXPECTED_B,
    );
}

#[test]
fn a_nominal_predictor_of_two_categories_goes_by_the_chi_square() {
    grown(
        &format!("TREE y [n] BY x2 [s] b [n] o [o] /METHOD TYPE=QUEST MAXSURROGATES=0 {SMALL}"),
        "",
        2,
        EXPECTED_C,
    );
}

#[test]
fn levene_picks_a_predictor_whose_spread_differs() {
    grown(
        &format!("TREE y [n] BY v [s] x2 [s] /METHOD TYPE=QUEST MAXSURROGATES=0 {SMALL}"),
        "",
        2,
        EXPECTED_D,
    );
}

#[test]
fn a_superclass_of_zero_variance_is_cut_just_beyond_its_mean() {
    grown(
        &format!("TREE y [n] BY zv [s] x2 [s] /METHOD TYPE=QUEST MAXSURROGATES=0 {SMALL}"),
        "",
        2,
        EXPECTED_E,
    );
}

#[test]
fn the_priors_enter_the_quadratic_discriminant() {
    grown(
        &format!(
            "TREE y3 [n] BY x1 [s] o [o] /METHOD TYPE=QUEST MAXSURROGATES=0 /PRIORS EQUAL {SMALL}"
        ),
        "",
        3,
        EXPECTED_F,
    );
}

#[test]
fn missing_values_follow_the_surrogates() {
    let (_, tables) = grown(
        &format!(
            "TREE y [n] BY xm [s] z [s] x2 [s] o [o] b [n] /METHOD TYPE=QUEST MAXSURROGATES=3 {SMALL}"
        ),
        " SURROGATES",
        2,
        EXPECTED_G,
    );
    let found = table(&tables, "Surrogates");
    assert_eq!(found.rows.len(), SURROGATES_G.len());
    for (row, (node, variable, association)) in found.rows.iter().zip(SURROGATES_G) {
        assert_eq!(number(&row[0]), *node as f64);
        assert!(
            text(&row[2]).starts_with(variable),
            "{} for {variable}",
            text(&row[2])
        );
        close(number(&row[3]), *association, 1e-9);
    }
}

#[test]
fn alphasplit_sets_the_level_of_the_selection() {
    grown(
        &format!(
            "TREE y3 [n] BY x2 [s] o [o] z [s] /METHOD TYPE=QUEST MAXSURROGATES=0 /QUEST ALPHASPLIT=.2 {SMALL}"
        ),
        "",
        3,
        EXPECTED_H,
    );
}

#[test]
fn a_split_that_leaves_a_small_child_is_not_made() {
    grown(
        "TREE y [n] BY x1 [s] /METHOD TYPE=QUEST /GROWTHLIMIT MAXDEPTH=3 MINPARENTSIZE=62 MINCHILDSIZE=61",
        "",
        2,
        EXPECTED_I,
    );
}

#[test]
fn pruning_works_on_a_quest_tree() {
    let grow = "TREE y3 [n] BY x1 [s] x2 [s] o [o] z [s] /QUEST ALPHASPLIT=.2 /GROWTHLIMIT MAXDEPTH=5 MINPARENTSIZE=10 MINCHILDSIZE=5";
    grown(
        &format!("{grow} /METHOD TYPE=QUEST MAXSURROGATES=0"),
        "",
        3,
        EXPECTED_P0,
    );
    grown(
        &format!("{grow} /METHOD TYPE=QUEST MAXSURROGATES=0 PRUNE=SE(0)"),
        "",
        3,
        EXPECTED_PB0,
    );
    grown(
        &format!("{grow} /METHOD TYPE=QUEST MAXSURROGATES=0 PRUNE=SE(1)"),
        "",
        3,
        EXPECTED_PB1,
    );
}

#[test]
fn what_quest_cannot_do_is_refused_or_ignored() {
    let mut engine = engine();
    let message = error(&mut engine, "TREE r BY x1 /METHOD TYPE=QUEST.");
    assert!(message.contains("needs a nominal dependent"), "{message}");
    let message = error(&mut engine, "TREE o [o] BY x1 /METHOD TYPE=QUEST.");
    assert!(message.contains("needs a nominal dependent"), "{message}");
    // the settings of CRT are ignored with a warning, the importance too
    let mut engine = self::engine();
    run(
        &mut engine,
        "TREE y [n] BY x1 [s] /METHOD TYPE=QUEST /CRT IMPURITY=TWOING /PRINT IMPORTANCE.",
    );
    assert_eq!(engine.warnings().len(), 2, "{:?}", engine.warnings());
}

#[test]
fn a_nominal_predictor_of_more_categories_is_scored_and_cut() {
    grown(
        &format!("TREE y3 [n] BY g4 [n] o [o] /METHOD TYPE=QUEST MAXSURROGATES=0 {SMALL}"),
        "",
        3,
        EXPECTED_N2,
    );
}

#[test]
fn nominal_predictors_with_missing_values_follow_the_surrogates() {
    let (_, tables) = grown(
        &format!("TREE y3 [n] BY gm [n] z [s] x2 [s] /METHOD TYPE=QUEST MAXSURROGATES=2 {SMALL}"),
        " SURROGATES",
        3,
        EXPECTED_N3,
    );
    let found = table(&tables, "Surrogates");
    assert_eq!(found.rows.len(), SURROGATES_N3.len());
    for (row, (node, variable, association)) in found.rows.iter().zip(SURROGATES_N3) {
        assert_eq!(number(&row[0]), *node as f64);
        assert!(
            text(&row[2]).starts_with(variable),
            "{} for {variable}",
            text(&row[2])
        );
        close(number(&row[3]), *association, 1e-9);
    }
}

#[test]
fn equal_priors_and_a_nominal_predictor_with_three_classes() {
    grown(
        "TREE y3 [n] BY g [n] b [n] /METHOD TYPE=QUEST MAXSURROGATES=0 /PRIORS EQUAL /QUEST ALPHASPLIT=.2 /GROWTHLIMIT MAXDEPTH=3 MINPARENTSIZE=20 MINCHILDSIZE=8",
        "",
        3,
        EXPECTED_N4,
    );
}

#[test]
fn a_nominal_predictor_with_too_many_categories_is_refused() {
    let mut engine = Engine::default();
    let mut source = String::from(
        "DATA LIST FREE / y c.
BEGIN DATA
",
    );
    for i in 0..60 {
        source.push_str(&format!(
            "{} {}
",
            i % 2 + 1,
            i % 30 + 1
        ));
    }
    source.push_str(
        "END DATA.
",
    );
    run(&mut engine, &source);
    let message = error(&mut engine, "TREE y [n] BY c [n] /METHOD TYPE=QUEST.");
    assert!(message.contains("at most 25 categories"), "{message}");
}
