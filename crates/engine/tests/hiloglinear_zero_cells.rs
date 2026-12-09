//! HILOGLINEAR: the df of a fit with cells fitted as 0 follow the Algorithms chapter (cells
//! minus parameters minus cells fitted as 0), as LOGLINEAR and GENLOG do. Invented data; R
//! loglin in lab/oracles/hiloglinear-1.

use crate::common::{find, label, num};
use statscraft_engine::{Engine, Table};
use statscraft_syntax::parse;

fn run(source: &str) -> (Vec<Table>, Vec<String>) {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    for command in &commands {
        tables.extend(engine.execute(&command.command).unwrap());
    }
    (tables, engine.warnings().to_vec())
}

fn likelihood_ratio(tables: &[Table]) -> (f64, f64) {
    let t = find(tables, "Goodness-of-Fit Tests");
    let r = t
        .rows
        .iter()
        .find(|r| label(&r[0]) == "Likelihood Ratio")
        .unwrap();
    (num(&r[1]), num(&r[2]))
}

#[test]
fn an_empty_column_takes_its_cells_from_the_df() {
    // 3 x 3 with the third column empty: 9 cells - 5 parameters - 3 cells fitted as 0 = 1
    let (tables, _) = run(
        "DATA LIST FREE / a b n.\nBEGIN DATA\n1 1 12\n1 2 30\n1 3 0\n2 1 25\n2 2 9\n2 3 0\n\
         3 1 7\n3 2 18\n3 3 0\nEND DATA.\nWEIGHT BY n.\n\
         HILOGLINEAR a b (1,3) /CRITERIA=CONVERGE(1E-10) ITERATE(500) /DESIGN=a b.\n",
    );
    let (lr, df) = likelihood_ratio(&tables);
    assert!((lr - 19.136818732).abs() < 1e-6, "{lr}");
    assert_eq!(df, 1.0);
}
