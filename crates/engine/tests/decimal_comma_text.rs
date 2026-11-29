//! SET DECIMAL=COMMA and the sentences a procedure writes with a number in them: a caption
//! ("R Squared = 0,720"), a column header ("Subset for alpha = 0,05"), a cell, a warning. Each
//! of about 190 commands runs on invented data under the setting, and no text of any table or
//! warning is left with a number written with a period. A number in the user's own texts, a
//! value label "2.5 kg", a string value "3.14", a variable label with "v1.2", stays as it is.

use crate::common::COMMANDS;
use crate::common::DATA_5 as DATA;
use statscraft_engine::session::Session;

/// A period between two digits, but not in a format name such as F8.2 (a letter, digits, a period, digits):
/// that is how a format is written whatever the decimal setting.
fn has_period_in_a_number(text: &str) -> bool {
    let b = text.as_bytes();
    (1..b.len().saturating_sub(1)).any(|i| {
        if !(b[i] == b'.' && b[i - 1].is_ascii_digit() && b[i + 1].is_ascii_digit()) {
            return false;
        }
        let start = (0..i)
            .rev()
            .find(|&k| !b[k].is_ascii_digit())
            .map_or(0, |k| k + 1);
        !(start > 0 && b[start - 1].is_ascii_uppercase())
    })
}

fn run(source: &str) -> Vec<statscraft_engine::session::CommandResult> {
    Session::default()
        .run(source, None)
        .unwrap_or_else(|e| panic!("{e:?} in {source}"))
        .commands
}

#[test]
fn no_text_of_any_command_keeps_a_period_in_a_number() {
    let mut left: Vec<String> = Vec::new();
    for command in COMMANDS {
        let source = format!("{DATA}SET DECIMAL=COMMA.\n{command}\n");
        let result = match Session::default().run(&source, None) {
            Ok(result) => result,
            Err(error) => {
                left.push(format!("{command}: the run fails: {error:?}"));
                continue;
            }
        };
        for done in result.commands {
            for table in &done.tables {
                let mut texts = vec![table.title.clone()];
                texts.extend(table.columns.iter().cloned());
                texts.extend(table.column_groups.iter().flatten().cloned());
                texts.extend(table.caption.clone());
                for cell in table
                    .rows
                    .iter()
                    .flatten()
                    .filter(|_| table.title != "List")
                {
                    if let statscraft_engine::Cell::Text(t) = cell {
                        texts.push(t.clone());
                    }
                }
                left.extend(
                    texts
                        .into_iter()
                        .filter(|t| has_period_in_a_number(t))
                        .map(|t| format!("{command}: {t}")),
                );
            }
            left.extend(
                done.warnings
                    .iter()
                    .filter(|w| has_period_in_a_number(w))
                    .map(|w| format!("{command}: {w}")),
            );
        }
    }
    left.sort();
    left.dedup();
    assert!(left.is_empty(), "{}", left.join("\n"));
}

#[test]
fn the_users_own_texts_with_a_number_are_kept() {
    let source = "DATA LIST LIST(',') /w (F4.1) kind (A8) v1.2 (F4.1).
BEGIN DATA
1.5,3.14,2.5
2.5,3.14,3.5
3.5,2.71,4.5
4.5,2.71,5.5
END DATA.
VARIABLE LABELS w 'Weight 1.5 kg'.
VALUE LABELS v1.2 2.5 'Under 2.5 kg' 3.5 'Over 2.5 kg'.
SET DECIMAL=COMMA.
FREQUENCIES kind v1.2.
CROSSTABS kind BY v1.2.
MEANS w BY kind.
";
    let commands = run(source);
    let texts: Vec<String> = commands
        .iter()
        .flat_map(|c| &c.tables)
        .flat_map(|t| {
            let mut texts = vec![t.title.clone()];
            texts.extend(t.rows.iter().flatten().filter_map(|cell| match cell {
                statscraft_engine::Cell::Text(x) => Some(x.clone()),
                _ => None,
            }));
            texts
        })
        .collect();
    for kept in [
        "3.14",
        "2.71",
        "Under 2.5 kg",
        "Over 2.5 kg",
        "Weight 1.5 kg",
    ] {
        assert!(
            texts.iter().any(|t| t.contains(kept)),
            "{kept} in {texts:?}"
        );
    }
    assert!(
        !texts
            .iter()
            .any(|t| t.contains("3,14") || t.contains("2,5 kg")),
        "{texts:?}"
    );
}
