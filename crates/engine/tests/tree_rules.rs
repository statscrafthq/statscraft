//! TREE /RULES: the rules are run. The INTERNAL scoring rules of a tree, executed on the data it
//! was grown on, must give every case the node and the prediction that SAVE gives it, for each
//! method, a scale dependent, missing values with and without surrogates, and a test sample whose
//! cases the tree routed but did not grow on. The SQL and generic forms are checked as text on
//! small trees.

use crate::common::DATA_2 as DATA;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

fn run(engine: &mut Engine, source: &str) -> Vec<Table> {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}\n{source}");
    let mut tables = Vec::new();
    for command in &commands {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error}\n{source}", command.first_line),
        }
    }
    tables
}

fn engine() -> Engine {
    let mut engine = Engine::default();
    run(&mut engine, DATA);
    engine
}

fn values(engine: &Engine, name: &str) -> Vec<f64> {
    engine
        .dataset()
        .expect("data")
        .variable(name)
        .unwrap_or_else(|_| panic!("no variable {name}"))
        .numeric()
        .expect("numeric")
        .iter()
        .map(|v| v.unwrap_or(f64::NAN))
        .collect()
}

/// The lines of the Rules table.
fn rule_lines(tables: &[Table]) -> Vec<String> {
    let rules = tables
        .iter()
        .find(|t| t.title == "Rules")
        .expect("a Rules table");
    rules
        .rows
        .iter()
        .map(|r| match &r[0] {
            Cell::Text(t) => t.clone(),
            other => panic!("{other:?}"),
        })
        .collect()
}

const SMALL: &str = "/GROWTHLIMIT MAXDEPTH=3 MINPARENTSIZE=30 MINCHILDSIZE=12";

/// Grows the tree with SAVE, runs the INTERNAL scoring rules it prints, and compares the node
/// and the prediction of every case that SAVE fills. Returns the number of cases the rules left
/// without a node.
fn round_trip(tree: &str, rules: &str, scale: bool) -> usize {
    let mut engine = engine();
    run(&mut engine, "WEIGHT BY w.");
    let tables = run(
        &mut engine,
        &format!(
            "{tree} /SAVE NODEID(saved_node) PREDVAL(saved_value) /RULES {rules} SYNTAX=INTERNAL TYPE=SCORING \
             /PRINT NONE /TREE DISPLAY=NONE."
        ),
    );
    let lines = rule_lines(&tables);
    let program = lines.join("\n");
    run(&mut engine, &program);
    let (saved_node, saved_value) = (
        values(&engine, "saved_node"),
        values(&engine, "saved_value"),
    );
    let (node, value) = (values(&engine, "NodeID"), values(&engine, "PredictedValue"));
    let mut unassigned = 0;
    let mut compared = 0;
    for i in 0..node.len() {
        if saved_node[i].is_nan() {
            continue;
        }
        if node[i].is_nan() {
            unassigned += 1;
            continue;
        }
        compared += 1;
        assert_eq!(node[i], saved_node[i], "node of case {i}\n{program}");
        if scale {
            assert!(
                (value[i] - saved_value[i]).abs() < 1e-9,
                "value of case {i}"
            );
        } else {
            assert_eq!(value[i], saved_value[i], "value of case {i}");
        }
    }
    assert!(compared > 100, "only {compared} cases compared\n{program}");
    unassigned
}

const PREDICTORS: &str = "xm [s] z [s] x2 [s] o [o] g [n]";

#[test]
fn chaid_rules_give_every_case_its_node() {
    for method in ["CHAID", "EXHAUSTIVECHAID"] {
        let tree = format!("TREE y3 [n] BY {PREDICTORS} /METHOD TYPE={method} {SMALL}");
        assert_eq!(round_trip(&tree, "NODES=TERMINAL", false), 0, "{method}");
    }
}

#[test]
fn crt_rules_follow_the_surrogates_of_cases_with_missing_values() {
    let tree = format!("TREE y3 [n] BY {PREDICTORS} /METHOD TYPE=CRT {SMALL}");
    assert_eq!(round_trip(&tree, "NODES=TERMINAL", false), 0);
    // with every surrogate, then none (the larger side takes the cases with no value)
    let tree = format!("TREE y3 [n] BY {PREDICTORS} /METHOD TYPE=CRT MAXSURROGATES=0 {SMALL}");
    assert_eq!(round_trip(&tree, "NODES=TERMINAL", false), 0);
    let tree =
        format!("TREE y [n] BY xm [s] z [s] gm [n] o [o] /METHOD TYPE=CRT MAXSURROGATES=2 {SMALL}");
    assert_eq!(round_trip(&tree, "NODES=TERMINAL", false), 0);
}

#[test]
fn rules_without_surrogates_leave_the_cases_with_missing_values_out() {
    let tree = format!("TREE y3 [n] BY {PREDICTORS} /METHOD TYPE=CRT {SMALL}");
    // they agree wherever they assign a node, and miss some cases
    assert!(round_trip(&tree, "NODES=TERMINAL SURROGATES=EXCLUDE", false) > 0);
}

#[test]
fn quest_rules_with_a_nominal_predictor_of_five_categories() {
    let tree = format!(
        "TREE y3 [n] BY xm [s] z [s] x2 [s] o [o] g4 [n] /METHOD TYPE=QUEST /QUEST ALPHASPLIT=.2 {SMALL}"
    );
    assert_eq!(round_trip(&tree, "NODES=TERMINAL", false), 0);
}

#[test]
fn rules_of_a_scale_dependent_predict_the_node_mean() {
    for method in ["CRT", "CHAID"] {
        let tree = format!("TREE r [s] BY {PREDICTORS} /METHOD TYPE={method} {SMALL}");
        assert_eq!(round_trip(&tree, "NODES=TERMINAL", true), 0, "{method}");
    }
}

#[test]
fn rules_for_all_nodes_end_with_the_terminal_node() {
    for method in ["CHAID", "CRT"] {
        let tree = format!("TREE y3 [n] BY {PREDICTORS} /METHOD TYPE={method} {SMALL}");
        assert_eq!(round_trip(&tree, "NODES=ALL", false), 0, "{method}");
    }
}

#[test]
fn rules_of_a_tree_grown_on_a_training_sample_score_the_test_cases_too() {
    for method in ["CHAID", "CRT", "QUEST"] {
        let tree = format!(
            "TREE y3 [n] BY xm [s] z [s] x2 [s] o [o] g4 [n] /METHOD TYPE={method} {SMALL} \
             /VALIDATION TYPE=SPLITSAMPLE(tr)"
        );
        assert_eq!(round_trip(&tree, "NODES=TERMINAL", false), 0, "{method}");
    }
}

#[test]
fn a_category_only_the_test_cases_have_follows_the_surrogate_or_the_larger_side() {
    // category 4 of g is in the test cases only: the rules must send it where the tree does
    let mut source = String::from("DATA LIST FREE / y g x tr.\nBEGIN DATA\n");
    for i in 0..120 {
        let g = i % 3 + 1;
        let y = if (g == 1) == (i % 7 != 0) { 1 } else { 2 };
        source.push_str(&format!("{y} {g} {} 1\n", (i * 7) % 23));
    }
    for i in 0..30 {
        source.push_str(&format!("{} 4 {} 0\n", i % 2 + 1, (i * 5) % 23));
    }
    source.push_str("END DATA.\n");
    for method in ["CHAID", "CRT", "QUEST"] {
        let mut engine = Engine::default();
        run(&mut engine, &source);
        let tables = run(
            &mut engine,
            &format!(
                "TREE y [n] BY g [n] x [s] /METHOD TYPE={method} /GROWTHLIMIT MINPARENTSIZE=20 MINCHILDSIZE=8 \
                 /VALIDATION TYPE=SPLITSAMPLE(tr) /SAVE NODEID(saved) /RULES NODES=TERMINAL /PRINT NONE /TREE DISPLAY=NONE."
            ),
        );
        let program = rule_lines(&tables).join("\n");
        run(&mut engine, &program);
        let (saved, node) = (values(&engine, "saved"), values(&engine, "NodeID"));
        assert_eq!(saved.len(), 150);
        for i in 0..150 {
            assert_eq!(node[i], saved[i], "{method}: case {i}\n{program}");
        }
    }
}

// SAVE ASSIGNMENT under split-sample validation saves each case's sample, 1 training and 0
// test, so it equals the SPLITSAMPLE variable here; without validation it is ignored, with a
// warning (the manual).
#[test]
fn save_assignment_holds_the_sample_of_each_case() {
    let mut source = String::from("DATA LIST FREE / y g x tr.\nBEGIN DATA\n");
    for i in 0..120 {
        let g = i % 3 + 1;
        let y = if (g == 1) == (i % 7 != 0) { 1 } else { 2 };
        source.push_str(&format!(
            "{y} {g} {} {}\n",
            (i * 7) % 23,
            i32::from(i % 4 != 0)
        ));
    }
    source.push_str("END DATA.\n");
    let mut engine = Engine::default();
    run(&mut engine, &source);
    run(
        &mut engine,
        "TREE y [n] BY g [n] x [s] /VALIDATION TYPE=SPLITSAMPLE(tr) /SAVE ASSIGNMENT(smp) \
         /PRINT NONE /TREE DISPLAY=NONE.",
    );
    assert_eq!(values(&engine, "smp"), values(&engine, "tr"));
    assert!(engine.warnings().is_empty(), "{:?}", engine.warnings());
    run(
        &mut engine,
        "TREE y [n] BY g [n] x [s] /SAVE ASSIGNMENT(none) /PRINT NONE /TREE DISPLAY=NONE.",
    );
    assert!(engine.dataset().unwrap().variable("none").is_err());
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("SAVE ASSIGNMENT needs split-sample validation")),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn selection_rules_pick_the_cases_of_the_nodes() {
    let mut engine = engine();
    let tables = run(
        &mut engine,
        &format!(
            "TREE y3 [n] BY {PREDICTORS} /METHOD TYPE=CRT {SMALL} /RULES TYPE=SELECTION /PRINT NONE /TREE DISPLAY=NONE."
        ),
    );
    run(&mut engine, &rule_lines(&tables).join("\n"));
    // every terminal node together holds every case: the filter keeps all of them
    let filter = values(&engine, "filter_$");
    assert_eq!(filter.len(), 150);
    assert!(filter.iter().all(|&f| f == 1.0), "{filter:?}");
}

const TINY: &str = "DATA LIST FREE / y a.
BEGIN DATA
2 3
2 3
2 2
2 3
1 1
1 1
1 3
1 1
1 2
1 1
2 1
1 1
2 3
2 1
2 2
1 1
1 1
2 2
1 1
2 2
END DATA.
VALUE LABELS y 1 'no' 2 'yes'.
VALUE LABELS a 1 'Low' 2 'Mid' 3 'High'.
VARIABLE LABELS a 'Spending level'.
";

fn tiny_rules(clause: &str) -> Vec<String> {
    let mut engine = Engine::default();
    run(&mut engine, TINY);
    let tables = run(
        &mut engine,
        &format!(
            "TREE y [n] BY a [n] /GROWTHLIMIT MINPARENTSIZE=6 MINCHILDSIZE=3 /RULES {clause} /PRINT NONE /TREE DISPLAY=NONE."
        ),
    );
    rule_lines(&tables)
}

#[test]
fn the_three_forms_of_the_rules_of_a_small_tree() {
    // generic: sentences, with the labels of the variable and its values, or without them
    assert_eq!(
        tiny_rules("SYNTAX=GENERIC"),
        [
            "Node 1: if Spending level is Low then the predicted y is no with probability 0.8",
            "Node 2: if Spending level is Mid or High then the predicted y is yes with probability 0.8",
        ]
    );
    assert_eq!(
        tiny_rules("SYNTAX=GENERIC LABELS=NO"),
        [
            "Node 1: if a is 1 then the predicted y is no with probability 0.8",
            "Node 2: if a is 2 or 3 then the predicted y is yes with probability 0.8",
        ]
    );
    assert_eq!(
        tiny_rules("SYNTAX=GENERIC TYPE=SELECTION"),
        ["Select the cases for which (Spending level is Low) or (Spending level is Mid or High)"]
    );
    // SQL: a CASE for each value of a node; the first node also takes the values no category
    // holds, as the tree sends them
    let unknown = "(a IN (1) OR (a IS NULL OR a NOT IN (1, 2, 3)))";
    assert_eq!(
        tiny_rules("SYNTAX=SQL"),
        [
            "/* Node 1 */".to_string(),
            format!(
                "SELECT CASE WHEN {unknown} THEN 1 END AS NodeID, CASE WHEN {unknown} THEN 1 END AS PredictedValue, CASE WHEN {unknown} THEN 0.8 END AS PredictedProbability;"
            ),
            "/* Node 2 */".to_string(),
            "SELECT CASE WHEN a IN (2, 3) THEN 2 END AS NodeID, CASE WHEN a IN (2, 3) THEN 2 END AS PredictedValue, CASE WHEN a IN (2, 3) THEN 0.8 END AS PredictedProbability;".to_string(),
        ]
    );
    assert_eq!(
        tiny_rules("SYNTAX=SQL TYPE=SELECTION"),
        [format!("WHERE ({unknown} OR a IN (2, 3))")]
    );
    // the command language: DO IF blocks that compute the node, the value and the probability
    let lines = tiny_rules("SYNTAX=INTERNAL");
    assert_eq!(lines[0], "/* Node 1 */.");
    assert_eq!(
        lines[1],
        "DO IF (ANY(a, 1) OR (SYSMIS(a) OR NOT ANY(a, 1, 2, 3)))."
    );
    assert_eq!(
        &lines[2..5],
        [
            "COMPUTE NodeID = 1.",
            "COMPUTE PredictedValue = 1.",
            "COMPUTE PredictedProbability = 0.8."
        ]
    );
    assert_eq!(lines[5], "END IF.");
    assert_eq!(lines[7], "DO IF ANY(a, 2, 3).");
    assert_eq!(lines.last().map(String::as_str), Some("EXECUTE."));
    assert_eq!(
        tiny_rules("SYNTAX=INTERNAL NODES=ALL TYPE=SELECTION"),
        [
            "COMPUTE filter_$ = (1 = 1).",
            "FILTER BY filter_$.",
            "EXECUTE."
        ]
    );
}

#[test]
fn string_values_are_quoted_and_a_string_dependent_is_declared() {
    let mut engine = Engine::default();
    run(
        &mut engine,
        "DATA LIST FREE / y (A5) r (A6).\nBEGIN DATA\n\
         up north\nup north\nup north\nup north\nup south\ndown south\ndown south\ndown south\ndown south\ndown north\n\
         up north\nup north\nup north\ndown south\ndown south\ndown south\nup south\nup south\nup south\nup north\n\
         END DATA.",
    );
    let tables = run(
        &mut engine,
        "TREE y [n] BY r [n] /GROWTHLIMIT MINPARENTSIZE=6 MINCHILDSIZE=3 /RULES /PRINT NONE /TREE DISPLAY=NONE.",
    );
    let lines = rule_lines(&tables);
    assert_eq!(lines[0], "STRING PredictedValue (A4).");
    assert!(
        lines.iter().any(|l| l.contains("ANY(r, 'north')")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l == "COMPUTE PredictedValue = 'up'."),
        "{lines:?}"
    );
    // the rules run
    run(&mut engine, &lines.join("\n"));
}

#[test]
fn a_generic_rule_says_a_group_with_the_missing_category_as_a_choice() {
    // the group of a split that holds the missing category with values reads "(x <= v or x is
    // missing)", never "x <= v and x is missing"
    let mut engine = engine();
    run(&mut engine, "WEIGHT BY w.");
    let mut said_or = false;
    for (method, extra) in [
        ("CHAID", "/CHAID ALPHASPLIT=.5 ALPHAMERGE=.9"),
        ("EXHAUSTIVECHAID", "/CHAID ALPHASPLIT=.5"),
    ] {
        let tables = run(
            &mut engine,
            &format!(
                "TREE y3 [n] BY xm [s] z [s] o [o] /METHOD TYPE={method} {extra} \
                 /GROWTHLIMIT MAXDEPTH=3 MINPARENTSIZE=12 MINCHILDSIZE=5 /RULES SYNTAX=GENERIC NODES=ALL /PRINT NONE /TREE DISPLAY=NONE."
            ),
        );
        for line in rule_lines(&tables) {
            for name in ["xm", "z"] {
                let value_step =
                    line.contains(&format!("{name} <=")) || line.contains(&format!("{name} >"));
                assert!(
                    !(value_step && line.contains(&format!(" and {name} is missing"))),
                    "{line}"
                );
                said_or |= line.contains(&format!("or {name} is missing)"));
            }
        }
    }
    assert!(said_or, "no group held the missing category with values");
}

/// The nodes the rules of `tree` with `NODES=nodes` are written for.
fn rules_of(engine: &mut Engine, tree: &str, nodes: &str) -> Vec<usize> {
    rule_nodes(&run(
        engine,
        &format!("{tree} /RULES NODES={nodes} /PRINT NONE /TREE DISPLAY=NONE."),
    ))
}

/// The nodes a Rules table writes rules for, in the order it lists them.
fn rule_nodes(tables: &[Table]) -> Vec<usize> {
    rule_lines(tables)
        .iter()
        .filter_map(|l| l.strip_prefix("/* Node "))
        .map(|rest| {
            rest.split(' ')
                .next()
                .expect("a number")
                .parse()
                .expect("a node")
        })
        .collect()
}

#[test]
fn the_top_nodes_by_index_are_the_rules_of_topn_toppct_and_minindex() {
    let mut engine = engine();
    run(&mut engine, "WEIGHT BY w.");
    let tree = format!(
        "TREE y3 [n] BY x1 [s] x2 [s] o [o] g [n] /METHOD TYPE=CRT {SMALL} /DEPCATEGORIES TARGET=[1] \
         /GAIN CATEGORYTABLE=YES CUMULATIVE=YES"
    );
    // the gain table lists the terminal nodes by index, highest first
    let tables = run(
        &mut engine,
        &format!("{tree} /PRINT NONE /TREE DISPLAY=NONE."),
    );
    let gain = tables
        .iter()
        .find(|t| t.title == "Gain Summary for Nodes")
        .expect("a gain table");
    let number = |c: &Cell| match c {
        Cell::Number(n) => *n,
        other => panic!("{other:?}"),
    };
    let text = |c: &Cell| match c {
        Cell::Text(t) => t.parse::<usize>().expect("a node"),
        other => panic!("{other:?}"),
    };
    let order: Vec<usize> = gain.rows.iter().map(|r| text(&r[0])).collect();
    let index: Vec<f64> = gain.rows.iter().map(|r| number(&r[6])).collect();
    // the cumulative share of the cases before each node
    let share_before: Vec<f64> = gain
        .rows
        .iter()
        .enumerate()
        .map(|(k, _)| {
            if k == 0 {
                0.0
            } else {
                number(&gain.rows[k - 1][8])
            }
        })
        .collect();
    assert_eq!(rules_of(&mut engine, &tree, "TOPN(2)"), order[..2]);
    assert_eq!(rules_of(&mut engine, &tree, "TOPN(1)"), order[..1]);
    let wanted: Vec<usize> = (0..order.len())
        .filter(|&k| share_before[k] < 30.0 - 1e-9)
        .map(|k| order[k])
        .collect();
    assert_eq!(rules_of(&mut engine, &tree, "TOPPCT(30)"), wanted);
    assert!(!wanted.is_empty() && wanted.len() < order.len());
    let cutoff = (index[0] + index[index.len() - 1]) / 2.0;
    let wanted: Vec<usize> = (0..order.len())
        .filter(|&k| index[k] >= cutoff)
        .map(|k| order[k])
        .collect();
    assert_eq!(
        rules_of(&mut engine, &tree, &format!("MININDEX({cutoff})")),
        wanted
    );
    assert!(!wanted.is_empty() && wanted.len() < order.len());
    // more nodes than there are: all the terminal nodes, with a warning
    let mut all = rules_of(&mut engine, &tree, "TOPN(100)");
    let said = engine.warnings().to_vec();
    all.sort_unstable();
    let mut terminal = rules_of(&mut engine, &tree, "TERMINAL");
    terminal.sort_unstable();
    assert_eq!(all, terminal);
    assert!(said.iter().any(|w| w.contains("TOPN(100)")), "{said:?}");
}

#[test]
fn top_nodes_need_target_categories() {
    let mut engine = engine();
    let tables = run(
        &mut engine,
        &format!(
            "TREE y3 [n] BY x1 [s] x2 [s] /METHOD TYPE=CRT {SMALL} /RULES NODES=TOPN(1) /PRINT NONE /TREE DISPLAY=NONE."
        ),
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("target categories"))
    );
    assert!(rule_nodes(&tables).len() > 1);
}

#[test]
fn selection_rules_of_the_top_nodes_pick_their_cases() {
    let mut engine = engine();
    let tables = run(
        &mut engine,
        &format!(
            "TREE y3 [n] BY x1 [s] x2 [s] o [o] /METHOD TYPE=CRT {SMALL} /DEPCATEGORIES TARGET=[1] \
             /SAVE NODEID(saved) /RULES NODES=TOPN(2) TYPE=SELECTION /PRINT NONE /TREE DISPLAY=NONE."
        ),
    );
    run(&mut engine, &rule_lines(&tables).join("\n"));
    let (filter, saved) = (values(&engine, "filter_$"), values(&engine, "saved"));
    // the cases of two nodes only, which are not all of them
    let picked = filter.iter().filter(|&&f| f == 1.0).count();
    assert!(picked > 0 && picked < 150, "{picked}");
    let nodes: std::collections::BTreeSet<i64> = (0..150)
        .filter(|&i| filter[i] == 1.0)
        .map(|i| saved[i] as i64)
        .collect();
    assert_eq!(nodes.len(), 2, "{nodes:?}");
}

#[test]
fn outfile_writes_the_rules_as_text() {
    let folder = std::env::temp_dir().join(format!("statscraft-rules-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let file = folder.join("rules.sps");
    let mut engine = engine();
    let tables = run(
        &mut engine,
        &format!(
            "TREE y3 [n] BY x1 [s] x2 [s] /METHOD TYPE=CRT {SMALL} /RULES OUTFILE='{}' /PRINT NONE /TREE DISPLAY=NONE.",
            file.display()
        ),
    );
    let written = std::fs::read_to_string(&file).expect("the file");
    assert_eq!(written, rule_lines(&tables).join("\n") + "\n");
    // NODES=NONE writes nothing and says so
    let other = folder.join("none.sps");
    run(
        &mut engine,
        &format!(
            "TREE y3 [n] BY x1 [s] /METHOD TYPE=CRT {SMALL} /RULES NODES=NONE OUTFILE='{}' /PRINT NONE /TREE DISPLAY=NONE.",
            other.display()
        ),
    );
    assert!(!other.exists());
    assert!(engine.warnings().iter().any(|w| w.contains("NODES=NONE")));
    // a folder that is not there is an error
    let (commands, _) = parse(&format!(
        "TREE y3 [n] BY x1 [s] /METHOD TYPE=CRT {SMALL} /RULES OUTFILE='{}'.",
        folder.join("missing").join("r.sps").display()
    ));
    let error = engine.execute(&commands[0].command).expect_err("an error");
    assert!(error.0.contains("cannot write"), "{error}");
    std::fs::remove_dir_all(&folder).ok();
}

/// Whether a condition of the JSON model file holds for case `i`.
fn holds(cond: &serde_json::Value, value: &dyn Fn(&str) -> f64) -> bool {
    if let Some(b) = cond.as_bool() {
        return b;
    }
    let listed = |spec: &serde_json::Value| {
        let x = value(spec["variable"].as_str().unwrap());
        !x.is_nan()
            && spec
                .get("values")
                .is_none_or(|v| v.as_array().unwrap().iter().any(|k| k.as_f64() == Some(x)))
    };
    if let Some(parts) = cond.get("all") {
        return parts.as_array().unwrap().iter().all(|c| holds(c, value));
    }
    if let Some(parts) = cond.get("any") {
        return parts.as_array().unwrap().iter().any(|c| holds(c, value));
    }
    if let Some(spec) = cond.get("known") {
        return listed(spec);
    }
    if let Some(spec) = cond.get("unknown") {
        return !listed(spec);
    }
    let x = value(cond["variable"].as_str().unwrap());
    if let Some(keys) = cond.get("in") {
        return keys
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k.as_f64() == Some(x));
    }
    if let Some(v) = cond.get("le") {
        return !x.is_nan() && x <= v.as_f64().unwrap();
    }
    let v = cond["gt"].as_f64().unwrap();
    !x.is_nan() && x > v
}

/// The node a case ends in when the model file's conditions route it from the root.
fn route(model: &serde_json::Value, value: &dyn Fn(&str) -> f64) -> usize {
    let nodes = model["nodes"].as_array().unwrap();
    let mut at = 0;
    loop {
        let next = nodes
            .iter()
            .find(|n| n["parent"].as_u64() == Some(at as u64) && holds(&n["condition"], value));
        match next {
            Some(n) => at = n["id"].as_u64().unwrap() as usize,
            None => return at,
        }
    }
}

/// OUTFILE TRAININGMODEL writes the tree as JSON: routing every case by the file's conditions
/// alone (surrogates and missing values included) ends where SAVE puts it, with SAVE's prediction,
/// for each method, a scale dependent and a tree grown on a training sample. TESTMODEL holds the
/// same nodes counting the test sample's cases.
#[test]
fn the_model_file_routes_every_case_to_its_saved_node() {
    let dir = std::env::temp_dir().join(format!("statscraft-treemodel-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cases = [
        ("y3 [n]", "CHAID", ""),
        ("y3 [n]", "CRT", ""),
        ("y3 [n]", "CRT MAXSURROGATES=0", ""),
        ("y3 [n]", "QUEST", "/VALIDATION TYPE=SPLITSAMPLE(tr)"),
        ("r [s]", "CRT", ""),
    ];
    for (dependent, method, validation) in cases {
        let mut engine = engine();
        run(&mut engine, "WEIGHT BY w.");
        let train = dir.join("train.json");
        let test = dir.join("test.json");
        run(
            &mut engine,
            &format!(
                "TREE {dependent} BY {PREDICTORS} /METHOD TYPE={method} {SMALL} {validation} \
                 /SAVE NODEID(saved_node) PREDVAL(saved_value) \
                 /OUTFILE TRAININGMODEL='{}' TESTMODEL='{}' /PRINT NONE /TREE DISPLAY=NONE.",
                train.display(),
                test.display()
            ),
        );
        let read = |path: &std::path::Path| -> serde_json::Value {
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
        };
        let model = read(&train);
        assert_eq!(model["format"], "statscraft-tree-model");
        assert_eq!(model["sample"], "training");
        let columns: Vec<(&str, Vec<f64>)> = ["xm", "z", "x2", "o", "g"]
            .into_iter()
            .map(|name| (name, values(&engine, name)))
            .collect();
        let (saved_node, saved_value) = (
            values(&engine, "saved_node"),
            values(&engine, "saved_value"),
        );
        let nodes = model["nodes"].as_array().unwrap();
        let mut compared = 0;
        for i in 0..saved_node.len() {
            if saved_node[i].is_nan() {
                continue;
            }
            let value = |name: &str| {
                columns
                    .iter()
                    .find(|(n, _)| *n == name)
                    .unwrap_or_else(|| panic!("{name}"))
                    .1[i]
            };
            let at = route(&model, &value);
            assert_eq!(at as f64, saved_node[i], "{method}: node of case {i}");
            let node = &nodes[at];
            assert_eq!(node["terminal"], true);
            let predicted = if dependent.starts_with('r') {
                node["mean"].as_f64().unwrap()
            } else {
                node["predicted"].as_f64().unwrap()
            };
            assert!(
                (predicted - saved_value[i]).abs() < 1e-9,
                "{method}: value of case {i}"
            );
            compared += 1;
        }
        assert!(compared > 100, "{method}: only {compared} cases");
        if validation.is_empty() {
            assert!(!test.exists(), "{method}");
            assert!(
                engine
                    .warnings()
                    .iter()
                    .any(|w| w.contains("TESTMODEL is ignored")),
                "{:?}",
                engine.warnings()
            );
        } else {
            // the test model: the same tree, each terminal node counting the weights of the test
            // cases SAVE puts there
            let tested = read(&test);
            assert_eq!(tested["sample"], "test");
            let (tr, w) = (values(&engine, "tr"), values(&engine, "w"));
            for node in tested["nodes"].as_array().unwrap() {
                let id = node["id"].as_u64().unwrap() as usize;
                assert_eq!(node["condition"], nodes[id]["condition"]);
                if node["terminal"] == true {
                    let n: f64 = (0..tr.len())
                        .filter(|&i| tr[i] == 0.0 && saved_node[i] == id as f64)
                        .map(|i| w[i])
                        .sum();
                    let got = node["n"].as_f64().unwrap();
                    assert!((got - n).abs() < 1e-9, "test node {id}: {got} vs {n}");
                }
            }
        }
        std::fs::remove_file(&train).ok();
        std::fs::remove_file(&test).ok();
    }
}
