//! HILOGLINEAR: the df of a fit with cells fitted as 0 follow the Algorithms chapter (cells
//! minus parameters minus cells fitted as 0), as LOGLINEAR and GENLOG do, and the default
//! convergence criterion warns when its floor of 0.25 is large against the cells. Invented data;
//! R loglin (eps 1e-12) in lab/oracles/hiloglinear-1 and hiloglinear-2.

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

#[test]
fn a_df_below_zero_is_shown_as_zero_with_a_note() {
    // two empty columns: 9 cells - 5 parameters - 6 cells fitted as 0 = -2, shown as 0
    let (tables, _) = run(
        "DATA LIST FREE / a b n.\nBEGIN DATA\n1 1 12\n1 2 0\n1 3 0\n2 1 25\n2 2 0\n2 3 0\n\
         3 1 7\n3 2 0\n3 3 0\nEND DATA.\nWEIGHT BY n.\n\
         HILOGLINEAR a b (1,3) /DESIGN=a b.\n",
    );
    let (_, df) = likelihood_ratio(&tables);
    assert_eq!(df, 0.0);
    let caption = find(&tables, "Goodness-of-Fit Tests")
        .caption
        .clone()
        .unwrap();
    assert!(
        caption.contains("6 cell(s) are fitted as 0; df is adjusted for them (unadjusted df 4)."),
        "{caption}"
    );
    assert!(
        caption.contains("outnumber the unadjusted df, so the df is shown as 0 and Sig. is empty"),
        "{caption}"
    );
}

const SMALL: &str = "DATA LIST FREE / a b c n.
BEGIN DATA
1 1 1 35
1 1 2 28
1 2 1 12
1 2 2 20
2 1 1 9
2 1 2 30
2 2 1 21
2 2 2 17
3 1 1 14
3 1 2 22
3 2 1 25
3 2 2 0
END DATA.
COMPUTE w = n / 1000.
WEIGHT BY w.
";

#[test]
fn the_default_criterion_warns_on_small_cells() {
    let (_, warnings) = run(&format!(
        "{SMALL}HILOGLINEAR a(1,3) b c(1,2) /DESIGN=a*b a*c b*c.\n"
    ));
    assert!(
        warnings.iter().any(|w| w.contains("CRITERIA=CONVERGE")),
        "{warnings:?}"
    );
    // a criterion of one's own: no warning, and the fit of R
    let (tables, warnings) = run(&format!(
        "{SMALL}HILOGLINEAR a(1,3) b c(1,2) /CRITERIA=CONVERGE(1E-12) ITERATE(1000) \
         /DESIGN=a*b a*c b*c.\n"
    ));
    assert!(
        !warnings.iter().any(|w| w.contains("CRITERIA=CONVERGE")),
        "{warnings:?}"
    );
    let (lr, _) = likelihood_ratio(&tables);
    assert!((lr - 0.0331306922311).abs() < 1e-9, "{lr}");
}
