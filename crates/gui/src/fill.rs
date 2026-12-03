//! The fill handle of the Data View: drag the corner of the selected cells over more cells to
//! repeat what the selection holds or, for numbers that step by the same amount, to continue
//! the series. The result is the same text a paste would put in those cells, so it takes the
//! same cell edit syntax, the same checks and one step to undo.

use crate::edits::{self, Pasted};
use crate::grid::Selection;
use crate::i18n::t;
use statscraft_data::{Dataset, Values, Variable};
use std::ops::Range;

/// Rows and columns of cells, each counted from 0.
pub type Block = (Range<usize>, Range<usize>);

/// The block of cells a plain selection covers, when it lies in the cases and variables the
/// dataset has: whole rows or columns selected by their numbers have no handle.
pub fn block_of(selection: &Selection, cases: usize, variables: usize) -> Option<Block> {
    if !selection.rows.is_empty() || !selection.columns.is_empty() {
        return None;
    }
    let (a, c) = (selection.anchor, selection.cursor);
    let rows = a.0.min(c.0)..a.0.max(c.0) + 1;
    let columns = a.1.min(c.1)..a.1.max(c.1) + 1;
    (rows.end <= cases && columns.end <= variables).then_some((rows, columns))
}

/// What the grid draws for a fill: the handle at the corner of the selected `block`, and while
/// a drag is on, the `preview` of the cells it would fill.
pub struct Handle {
    pub block: Block,
    pub preview: Option<Block>,
}

/// Which way a fill goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Direction {
    Down,
    Up,
    Right,
    Left,
}

impl Direction {
    fn vertical(self) -> bool {
        matches!(self, Direction::Down | Direction::Up)
    }
}

/// The cells a drag to the cell `over` fills, beside `block`: the way it goes along the axis
/// where the pointer went further, and the new cells, never beyond the cases or variables.
pub fn extent(
    block: &Block,
    over: (usize, usize),
    cases: usize,
    variables: usize,
) -> Option<(Direction, Block)> {
    let (rows, columns) = block;
    let (down, up) = (
        over.0.saturating_sub(rows.end - 1),
        rows.start.saturating_sub(over.0),
    );
    let (right, left) = (
        over.1.saturating_sub(columns.end - 1),
        columns.start.saturating_sub(over.1),
    );
    let (vertical, horizontal) = (down.max(up), right.max(left));
    if vertical == 0 && horizontal == 0 {
        return None;
    }
    let (direction, new) = if vertical >= horizontal {
        match down >= up {
            true => (
                Direction::Down,
                (rows.end..(over.0 + 1).min(cases), columns.clone()),
            ),
            false => (Direction::Up, (over.0..rows.start, columns.clone())),
        }
    } else {
        match right >= left {
            true => (
                Direction::Right,
                (rows.clone(), columns.end..(over.1 + 1).min(variables)),
            ),
            false => (Direction::Left, (rows.clone(), over.1..columns.start)),
        }
    };
    // a drag past the last case or variable has nothing left to fill
    (!new.0.is_empty() && !new.1.is_empty()).then_some((direction, new))
}

/// One cell of the cells to repeat: how it reads in the editor, and its number when it is a
/// valid number.
struct Source {
    text: String,
    number: Option<f64>,
}

fn source(variable: &Variable, case: usize, comma: bool) -> Source {
    let number = match variable.values() {
        Values::Numeric(values) => values.get(case),
        Values::String(_) => None,
    };
    Source {
        text: edits::edit_text(variable, case, comma),
        number,
    }
}

/// A number with the digits a sum of steps cannot hold cut off: 1.1 + 2 * 0.1 is 1.3.
fn tidy(v: f64) -> f64 {
    format!("{v:.12e}").parse().unwrap_or(v)
}

/// The step of a run of numbers that goes up or down by the same amount, 0 for a repeated
/// number; None for one number alone, for a gap, and for steps that differ.
fn step(line: &[Source]) -> Option<f64> {
    let numbers: Vec<f64> = line.iter().map(|s| s.number).collect::<Option<_>>()?;
    let [first, .., last] = numbers[..] else {
        return None;
    };
    let step = (last - first) / (numbers.len() - 1) as f64;
    let same = numbers.windows(2).all(|w| {
        let diff = w[1] - w[0];
        (diff - step).abs() <= 1e-9 * step.abs().max(diff.abs()).max(1e-300)
    });
    same.then_some(step)
}

/// What the cell `offset` places from the first of `line` (negative before it) holds when the
/// line is continued: the number that goes on the series, or the cells repeated over and over.
fn continued(line: &[Source], offset: isize, target: &Variable, comma: bool) -> String {
    if let (Some(step), Some(first)) = (step(line), line[0].number) {
        return edits::edit_number_text(target, tidy(first + step * offset as f64), comma);
    }
    let n = line.len() as isize;
    line[offset.rem_euclid(n) as usize].text.clone()
}

/// A field of the tab-separated text a paste takes: in quotes, so a text with a tab or a line
/// break, and an empty one, stay one field.
fn field(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

/// The paste that fills `target`, the cells `extent` found beside `block`, from the cells of
/// the block. `Err` when a value does not fit its variable, as a paste says, or when the cells
/// are too many.
pub fn fill(
    data: &Dataset,
    block: &Block,
    (direction, target): &(Direction, Block),
    comma: bool,
) -> Result<Pasted, String> {
    let (rows, columns) = block;
    let (new_rows, new_columns) = target;
    if new_rows.is_empty() || new_columns.is_empty() {
        return Err(t("data-fill-nothing").into());
    }
    let mut lines = Vec::new();
    for r in new_rows.clone() {
        let mut fields = Vec::new();
        for c in new_columns.clone() {
            let target = data.variable_at(c);
            // the cells of the line this cell continues, and its place from the first of them
            let (line, offset): (Vec<Source>, isize) = match direction.vertical() {
                true => (
                    rows.clone()
                        .map(|r| source(&data.variable_at(c), r, comma))
                        .collect(),
                    r as isize - rows.start as isize,
                ),
                false => (
                    columns
                        .clone()
                        .map(|c| source(&data.variable_at(c), r, comma))
                        .collect(),
                    c as isize - columns.start as isize,
                ),
            };
            fields.push(field(&continued(&line, offset, &target, comma)));
        }
        lines.push(fields.join("\t"));
    }
    edits::paste_cells(
        data,
        (new_rows.start, new_columns.start),
        &lines.join("\n"),
        comma,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::testing::run_in;
    use statscraft_engine::session::Session;

    const DATA: &str = "DATA LIST LIST /n (F8.2) m (F8.2) s (A6) d (DATE11) k (F3).
BEGIN DATA
1 10 'a' 30-JAN-2024 1
2 10 'b' 31-JAN-2024 2
3 10 'c' 01-JAN-2000 .
. 10 'it\"s' 01-JAN-2000 9
. 10 ' ' 01-JAN-2000 9
. 10 'z' 01-JAN-2000 9
. 10 'z' 01-JAN-2000 9
END DATA.
";

    fn open() -> Session {
        let mut session = Session::default();
        run_in(&mut session, DATA);
        session
    }

    /// Fills `block` toward `over`, runs the syntax and returns what the cells hold.
    fn filled(session: &mut Session, block: Block, over: (usize, usize)) -> Result<(), String> {
        let data = session.dataset().unwrap();
        let found = extent(&block, over, data.case_count(), data.variable_count())
            .ok_or("no extent".to_string())?;
        let pasted = fill(data, &block, &found, false)?;
        run_in(session, &pasted.syntax);
        Ok(())
    }

    fn numbers(session: &Session, name: &str) -> Vec<Option<f64>> {
        let data = session.dataset().unwrap();
        data.variable(name)
            .unwrap()
            .numeric()
            .unwrap()
            .iter()
            .collect()
    }

    #[test]
    fn the_drag_goes_along_the_axis_it_went_further_and_stays_in_the_data() {
        let block: Block = (2..4, 1..3);
        // below, above, right and left of the block
        assert_eq!(
            extent(&block, (5, 1), 7, 5),
            Some((Direction::Down, (4..6, 1..3)))
        );
        assert_eq!(
            extent(&block, (0, 2), 7, 5),
            Some((Direction::Up, (0..2, 1..3)))
        );
        assert_eq!(
            extent(&block, (3, 4), 7, 5),
            Some((Direction::Right, (2..4, 3..5)))
        );
        assert_eq!(
            extent(&block, (3, 0), 7, 5),
            Some((Direction::Left, (2..4, 0..1)))
        );
        // further down than right: down; a tie goes down
        assert_eq!(
            extent(&block, (6, 3), 7, 5),
            Some((Direction::Down, (4..7, 1..3)))
        );
        assert_eq!(
            extent(&block, (4, 3), 7, 5),
            Some((Direction::Down, (4..5, 1..3)))
        );
        // inside the block: nothing; past the last case: up to the last case
        assert_eq!(extent(&block, (3, 2), 7, 5), None);
        assert_eq!(
            extent(&block, (9, 1), 7, 5),
            Some((Direction::Down, (4..7, 1..3)))
        );
        // the block already ends at the last case: nothing below it
        assert_eq!(extent(&(5..7, 1..3), (9, 1), 7, 5), None);
    }

    #[test]
    fn only_a_plain_block_in_the_data_has_a_handle() {
        let mut s = Selection::cell((1, 1));
        assert_eq!(block_of(&s, 7, 5), Some((1..2, 1..2)));
        s.extend_to((3, 0));
        assert_eq!(block_of(&s, 7, 5), Some((1..4, 0..2)));
        assert_eq!(block_of(&Selection::cell((7, 1)), 7, 5), None);
        let mut rows = Selection::cell((1, 1));
        rows.click_row(2, false, false);
        assert_eq!(block_of(&rows, 7, 5), None);
    }

    #[test]
    fn numbers_that_step_alike_continue_down_up_and_a_lone_number_repeats() {
        let mut session = open();
        // 1, 2, 3 down: 4, 5
        filled(&mut session, (0..3, 0..1), (4, 0)).unwrap();
        assert_eq!(
            &numbers(&session, "n")[..6],
            [Some(1.0), Some(2.0), Some(3.0), Some(4.0), Some(5.0), None]
        );
        // 2, 3 up from rows 1 and 2: row 0 becomes 1 again (the series backwards)
        filled(&mut session, (2..4, 0..1), (0, 0)).unwrap();
        assert_eq!(
            &numbers(&session, "n")[..4],
            [Some(1.0), Some(2.0), Some(3.0), Some(4.0)]
        );
        // one number alone repeats
        filled(&mut session, (0..1, 1..2), (3, 1)).unwrap();
        assert_eq!(&numbers(&session, "m")[..4], [Some(10.0); 4]);
    }

    #[test]
    fn steps_of_a_fraction_and_dates_by_the_day_continue_without_noise() {
        let mut session = open();
        run_in(
            &mut session,
            "IF ($CASENUM = 1) n = 1.1.\nIF ($CASENUM = 2) n = 1.2.\nIF ($CASENUM = 3) n = 1.3.",
        );
        filled(&mut session, (0..3, 0..1), (5, 0)).unwrap();
        assert_eq!(
            &numbers(&session, "n")[3..6],
            [Some(1.4), Some(1.5), Some(1.6)]
        );
        // dates a day apart go on a day at a time
        let before = numbers(&session, "d");
        filled(&mut session, (0..2, 3..4), (6, 3)).unwrap();
        assert_eq!(
            numbers(&session, "d"),
            (0..7)
                .map(|i| Some(before[0].unwrap() + i as f64 * 86400.0))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn text_and_numbers_without_one_step_repeat_the_block_over_and_over() {
        let mut session = open();
        // a, b, c repeated over the rows below, with the quote and a blank kept
        filled(&mut session, (0..3, 2..3), (6, 2)).unwrap();
        let data = session.dataset().unwrap();
        let text: Vec<String> = match data.variable("s").unwrap().values() {
            Values::String(v) => v.iter().map(str::to_string).collect(),
            _ => unreachable!(),
        };
        assert_eq!(text, ["a", "b", "c", "a", "b", "c", "a"]);
        // 1, 2, then a missing value: no step, so the three repeat, the missing one included
        filled(&mut session, (0..3, 4..5), (5, 4)).unwrap();
        assert_eq!(
            &numbers(&session, "k")[..6],
            [Some(1.0), Some(2.0), None, Some(1.0), Some(2.0), None]
        );
    }

    #[test]
    fn a_text_with_a_quote_a_blank_and_an_empty_one_stay_as_they_are() {
        let mut session = open();
        run_in(
            &mut session,
            "IF ($CASENUM = 1) s = 'a\"b'.\nIF ($CASENUM = 2) s = ''.",
        );
        filled(&mut session, (0..2, 2..3), (3, 2)).unwrap();
        let data = session.dataset().unwrap();
        let text: Vec<String> = match data.variable("s").unwrap().values() {
            Values::String(v) => v.iter().map(str::to_string).collect(),
            _ => unreachable!(),
        };
        assert_eq!(&text[..4], ["a\"b", "", "a\"b", ""]);
    }

    #[test]
    fn a_fill_to_the_right_continues_each_row_across_the_variables() {
        let mut session = open();
        // row 0 holds 1 and 10 in n and m: a step of 9, so s gets 19
        filled(&mut session, (0..1, 0..2), (0, 2)).unwrap();
        let data = session.dataset().unwrap();
        // a number into a text variable is its digits
        let s = match data.variable("s").unwrap().values() {
            Values::String(v) => v.get(0).to_string(),
            _ => unreachable!(),
        };
        assert_eq!(s, "19");
    }

    #[test]
    fn a_value_that_does_not_fit_refuses_the_whole_fill_and_changes_nothing() {
        let session = open();
        let before = numbers(&session, "n");
        // text into a number: a, b, c over n is no number
        let data = session.dataset().unwrap();
        let block: Block = (0..3, 2..3);
        let found = (Direction::Right, (0..3, 3..4));
        let error = match fill(data, &block, &found, false) {
            Ok(p) => panic!("{}", p.syntax),
            Err(e) => e,
        };
        assert!(error.contains("row 1, d:"), "{error}");
        assert_eq!(numbers(&session, "n"), before);
    }

    #[test]
    fn a_fill_is_one_step_to_undo() {
        let mut session = open();
        let before = numbers(&session, "n");
        filled(&mut session, (0..3, 0..1), (6, 0)).unwrap();
        assert_ne!(numbers(&session, "n"), before);
        assert!(session.undo());
        assert_eq!(numbers(&session, "n"), before);
    }
}
