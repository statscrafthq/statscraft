//! Waller-Duncan in UNIANOVA POSTHOC against R (agricolae `waller.test`, K = 100): the observed
//! means of the factor, the one-way F of those means over the model's error mean square, and the
//! model's error df. An unbalanced design of two factors (16 cases, a with 4, 3, 5 and 4): with b
//! in the model all four means of a stand apart; ONEWAY, with the one-way error, puts groups 1
//! and 3 together. The script and its output are in lab/oracles/w4e-waller.

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

const DATA: &str = "DATA LIST FREE / a b y.
BEGIN DATA
1 1 10.2 1 2 12.1 1 1 11.0 1 2 12.8 2 1 13.9 2 2 15.2 2 2 14.6 3 1 11.4
3 2 13.0 3 1 12.2 3 2 13.5 3 1 11.9 4 1 16.1 4 2 17.8 4 1 15.9 4 2 17.0
END DATA.
";

fn subsets(syntax: &str) -> Table {
    let (commands, errors) = parse(&format!("{DATA}{syntax}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables.extend(engine.execute(&command.command).expect("runs"));
    }
    tables
        .into_iter()
        .find(|t| t.title == "Homogeneous Subsets: y")
        .expect("subsets")
}

/// The subset column of each group, in the order the table lists them.
fn columns(table: &Table) -> Vec<(String, usize)> {
    table
        .rows
        .iter()
        .filter_map(|r| {
            let group = match &r[1] {
                Cell::Text(s) if s != "Sig." => s.clone(),
                Cell::Number(n) => n.to_string(),
                _ => return None,
            };
            let at = r[3..].iter().position(|c| matches!(c, Cell::Number(_)))?;
            Some((group, at))
        })
        .collect()
}

#[test]
fn waller_in_unianova_uses_the_models_error() {
    let t = subsets("UNIANOVA y BY a b /DESIGN=a b /POSTHOC=a (WALLER).");
    let found = columns(&t);
    assert_eq!(found.len(), 4, "{found:?}");
    // R: d (group 1), c (3), b (2), a (4): four subsets of one mean each
    let order: Vec<f64> = found
        .iter()
        .map(|(g, _)| g.parse().expect("a value"))
        .collect();
    assert_eq!(order, [1.0, 3.0, 2.0, 4.0]);
    let subset: Vec<usize> = found.iter().map(|(_, s)| *s).collect();
    assert_eq!(subset, [0, 1, 2, 3]);
}

#[test]
fn waller_in_oneway_keeps_the_one_way_error() {
    // R on y ~ a: groups 1 and 3 share a subset
    let found = columns(&subsets("ONEWAY y BY a /POSTHOC=WALLER."));
    let subset: Vec<usize> = found.iter().map(|(_, s)| *s).collect();
    assert_eq!(subset, [0, 0, 1, 2], "{found:?}");
}
