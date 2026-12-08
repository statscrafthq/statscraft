//! Which part of a large grid is visible, so only those cells are drawn, where a click lands,
//! where the keyboard moves the selected cell, what is selected, and the text a selection copies.

use crate::i18n::t_args;
use eframe::egui::{Key, Pos2, Rect, Vec2, pos2};
use std::collections::BTreeSet;
use std::ops::Range;

/// What is selected in a grid: a block of cells between the anchor and the cursor, or whole
/// rows picked by their numbers, or whole columns picked by their headers. The cursor is the
/// cell the keyboard moves and Enter edits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selection {
    pub cursor: (usize, usize),
    pub anchor: (usize, usize),
    pub rows: BTreeSet<usize>,
    pub columns: BTreeSet<usize>,
}

impl Selection {
    /// One cell.
    pub fn cell(at: (usize, usize)) -> Self {
        Self {
            cursor: at,
            anchor: at,
            ..Default::default()
        }
    }

    /// The block from the anchor to `at` (Shift+click, Shift+arrow).
    pub fn extend_to(&mut self, at: (usize, usize)) {
        self.cursor = at;
        self.rows.clear();
        self.columns.clear();
    }

    /// A click on a row number: that row alone, with Shift the rows from the anchor's to it,
    /// with Ctrl that row added or taken out.
    pub fn click_row(&mut self, row: usize, shift: bool, ctrl: bool) {
        let rows_before = std::mem::take(&mut self.rows);
        self.columns.clear();
        if shift {
            let from = self.anchor.0;
            self.rows = (from.min(row)..=from.max(row)).collect();
        } else if ctrl && !rows_before.is_empty() {
            self.rows = rows_before;
            if !self.rows.remove(&row) {
                self.rows.insert(row);
            }
            self.anchor = (row, 0);
        } else {
            self.rows.insert(row);
            self.anchor = (row, 0);
        }
        self.cursor = (row, self.cursor.1);
    }

    /// A click on a column header, as `click_row` for columns.
    pub fn click_column(&mut self, column: usize, shift: bool, ctrl: bool) {
        let columns_before = std::mem::take(&mut self.columns);
        self.rows.clear();
        if shift {
            let from = self.anchor.1;
            self.columns = (from.min(column)..=from.max(column)).collect();
        } else if ctrl && !columns_before.is_empty() {
            self.columns = columns_before;
            if !self.columns.remove(&column) {
                self.columns.insert(column);
            }
            self.anchor = (0, column);
        } else {
            self.columns.insert(column);
            self.anchor = (0, column);
        }
        self.cursor = (self.cursor.0, column);
    }

    /// A right click on a row number: a selection that holds the row stays, for a menu over all
    /// of it; otherwise the row is selected alone.
    pub fn right_click_row(&mut self, row: usize) {
        if !self.rows.contains(&row) {
            self.click_row(row, false, false);
        }
    }

    /// A right click on a column header, as `right_click_row` for columns.
    pub fn right_click_column(&mut self, column: usize) {
        if !self.columns.contains(&column) {
            self.click_column(column, false, false);
        }
    }

    /// A drag that began on `from` and is now over `to`: from a cell the block to the cell
    /// under the pointer, from a column header the columns, from a row number the rows, from
    /// where the drag began to where it is.
    pub fn drag(&mut self, from: Hit, to: Hit) {
        match (from, to) {
            (Hit::Cell(..), Hit::Cell(r, c)) => self.extend_to((r, c)),
            (Hit::Header(_), Hit::Header(c) | Hit::Cell(_, c)) => self.click_column(c, true, false),
            (Hit::Number(_), Hit::Number(r) | Hit::Cell(r, _)) => self.click_row(r, true, false),
            _ => {}
        }
    }

    fn block(&self) -> (Range<usize>, Range<usize>) {
        let (a, c) = (self.anchor, self.cursor);
        (
            a.0.min(c.0)..a.0.max(c.0) + 1,
            a.1.min(c.1)..a.1.max(c.1) + 1,
        )
    }

    pub fn contains(&self, row: usize, column: usize) -> bool {
        if !self.rows.is_empty() {
            return self.rows.contains(&row);
        }
        if !self.columns.is_empty() {
            return self.columns.contains(&column);
        }
        let (rows, columns) = self.block();
        rows.contains(&row) && columns.contains(&column)
    }

    /// More than the cursor's cell is selected.
    pub fn is_wide(&self) -> bool {
        !self.rows.is_empty() || !self.columns.is_empty() || self.anchor != self.cursor
    }

    /// The selected rows and columns of a grid of (rows, columns), in order.
    pub fn span(&self, (rows, columns): (usize, usize)) -> (Vec<usize>, Vec<usize>) {
        if !self.rows.is_empty() {
            let picked = self.rows.iter().copied().filter(|&r| r < rows).collect();
            return (picked, (0..columns).collect());
        }
        if !self.columns.is_empty() {
            let picked = self.columns.iter().copied().filter(|&c| c < columns);
            return ((0..rows).collect(), picked.collect());
        }
        let (r, c) = self.block();
        (
            r.filter(|&r| r < rows).collect(),
            c.filter(|&c| c < columns).collect(),
        )
    }
}

/// Where a point of a grid lies: the corner over the row numbers, a column header, a row number
/// or a cell, by index.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Corner,
    Header(usize),
    Number(usize),
    Cell(usize, usize),
}

/// What lies under `at`, a point measured from the grid's top left corner on screen, when the
/// cells are scrolled `scroll` points right and down. The header row and the row numbers stay
/// in view, at the top and left; `offsets` are the left edges of the columns.
pub fn hit(
    at: Vec2,
    scroll: (f64, f64),
    (number_width, header_height, row_height): (f32, f32, f32),
    offsets: &[f64],
    rows: usize,
) -> Option<Hit> {
    let columns = offsets.len().saturating_sub(1);
    let header = at.y <= header_height;
    let numbers = at.x <= number_width;
    let x = scroll.0 + f64::from(at.x - number_width);
    let c = offsets.partition_point(|&o| o <= x).saturating_sub(1);
    let y = scroll.1 + f64::from(at.y - header_height);
    let r = (y / f64::from(row_height)).max(0.0) as usize;
    match (header, numbers) {
        (true, true) => Some(Hit::Corner),
        (true, false) => (c < columns).then_some(Hit::Header(c)),
        (false, true) => (r < rows).then_some(Hit::Number(r)),
        (false, false) => (r < rows && c < columns).then_some(Hit::Cell(r, c)),
    }
}

/// The selected part of a grid as tab-separated text with a header row, for a spreadsheet or
/// a text editor. Tabs and line breaks in a cell become blanks.
pub fn copy_text(
    headers: &[String],
    (rows, columns): &(Vec<usize>, Vec<usize>),
    cell: impl Fn(usize, usize) -> String,
) -> String {
    let clean = |text: &str| text.replace(['\t', '\n', '\r'], " ");
    let line = |texts: Vec<String>| texts.join("\t") + "\n";
    let mut out = line(columns.iter().map(|&c| clean(&headers[c])).collect());
    for &r in rows {
        out.push_str(&line(columns.iter().map(|&c| clean(&cell(r, c))).collect()));
    }
    out
}

/// The most cells one copy takes. shortcut: a fixed cap on text built in memory; stream to the
/// clipboard when someone needs more.
pub const COPY_CAP: usize = 2_000_000;

/// What Ctrl+C puts on the clipboard for a selection in a grid of (rows, columns): one cell
/// alone as its text, more as `copy_text` with the headers; an error above `COPY_CAP` cells.
pub fn copy(
    selection: &Selection,
    size: (usize, usize),
    headers: &[String],
    cell: impl Fn(usize, usize) -> String,
) -> Result<String, String> {
    copy_up_to(selection, size, headers, COPY_CAP, cell)
}

/// `copy` with the cap as a parameter, so a test can reach it with a few cells.
fn copy_up_to(
    selection: &Selection,
    size: (usize, usize),
    headers: &[String],
    cap: usize,
    cell: impl Fn(usize, usize) -> String,
) -> Result<String, String> {
    let span = selection.span(size);
    let cells = span.0.len() * span.1.len();
    if cells > cap {
        return Err(t_args(
            "core-copy-too-much",
            &[("cells", cells.into()), ("most", cap.into())],
        ));
    }
    if !selection.is_wide() && cells == 1 {
        return Ok(cell(span.0[0], span.1[0]).replace(['\t', '\n', '\r'], " "));
    }
    Ok(copy_text(headers, &span, cell))
}

/// The next variable after `after` (or the first, from the start) whose name or label holds
/// `needle`, ignoring case, wrapping around at the end. `items` holds name and label.
pub fn find(items: &[(String, String)], needle: &str, after: Option<usize>) -> Option<usize> {
    let needle = needle.trim().to_lowercase();
    if needle.is_empty() || items.is_empty() {
        return None;
    }
    let start = after.map_or(0, |a| a + 1);
    (0..items.len())
        .map(|i| (start + i) % items.len())
        .find(|&i| {
            let (name, label) = &items[i];
            name.to_lowercase().contains(&needle) || label.to_lowercase().contains(&needle)
        })
}

/// Where `key` moves the selected cell `at` in a grid of (rows, columns); `page` is the number
/// of rows in view. With `ctrl`, the arrows go to the first or last row or column, Home and End
/// to the first and the last cell. Tab moves right and on to the next row, Shift+Tab back.
pub fn moved(
    key: Key,
    ctrl: bool,
    shift: bool,
    at: (usize, usize),
    (rows, columns): (usize, usize),
    page: usize,
) -> (usize, usize) {
    let (last_row, last_column) = (rows.saturating_sub(1), columns.saturating_sub(1));
    // the data may have shrunk since the cell was selected
    let (r, c) = (at.0.min(last_row), at.1.min(last_column));
    match key {
        Key::ArrowUp if ctrl => (0, c),
        Key::ArrowDown if ctrl => (last_row, c),
        Key::ArrowLeft if ctrl => (r, 0),
        Key::ArrowRight if ctrl => (r, last_column),
        Key::ArrowUp => (r.saturating_sub(1), c),
        Key::ArrowDown => ((r + 1).min(last_row), c),
        Key::ArrowLeft => (r, c.saturating_sub(1)),
        Key::ArrowRight => (r, (c + 1).min(last_column)),
        Key::PageUp => (r.saturating_sub(page), c),
        Key::PageDown => ((r + page).min(last_row), c),
        Key::Home if ctrl => (0, 0),
        Key::End if ctrl => (last_row, last_column),
        Key::Home => (r, 0),
        Key::End => (r, last_column),
        Key::Tab if shift => match (r, c) {
            (0, 0) => (0, 0),
            (r, 0) => (r - 1, last_column),
            (r, c) => (r, c - 1),
        },
        Key::Tab if c < last_column => (r, c + 1),
        Key::Tab if r < last_row => (r + 1, 0),
        _ => (r, c),
    }
}

/// Left edge of every column, plus the total width as the last entry. In f64, so the edges of
/// ten thousand wide columns stay exact.
pub fn offsets(widths: &[f32]) -> Vec<f64> {
    let mut x = 0.0;
    let mut offsets = Vec::with_capacity(widths.len() + 1);
    offsets.push(0.0);
    for &w in widths {
        x += f64::from(w);
        offsets.push(x);
    }
    offsets
}

/// The rows of equal height that intersect the band from `top` to `bottom`, in points from
/// the top of the first row.
pub fn visible_rows(top: f64, bottom: f64, row_height: f32, count: usize) -> Range<usize> {
    let row_height = f64::from(row_height);
    let first = ((top / row_height).floor().max(0.0) as usize).min(count);
    let last = ((bottom / row_height).ceil().max(0.0) as usize).min(count);
    first..last.max(first)
}

/// The columns, given by `offsets`, that intersect the band from `left` to `right`.
pub fn visible_columns(offsets: &[f64], left: f64, right: f64) -> Range<usize> {
    let count = offsets.len().saturating_sub(1);
    // a column is visible when its right edge is past `left` and its left edge before `right`
    let first = offsets[1..].partition_point(|&end| end <= left).min(count);
    let last = offsets[..count].partition_point(|&start| start < right);
    first..last.max(first)
}

/// Where an edge `at` points into the cells lies on screen, relative to the cells' top or left
/// edge, when they are scrolled `scroll` points. Screen coordinates are f32, which holds whole
/// points only up to about 16 million, so a grid of a million rows is never laid out at its
/// full size: the difference is taken in f64 and only that small number becomes f32.
pub fn on_screen(at: f64, scroll: f64) -> f32 {
    (at - scroll) as f32
}

/// The top of row `row` in points from the top of the first row.
pub fn row_top(row: usize, row_height: f32) -> f64 {
    row as f64 * f64::from(row_height)
}

/// The scroll that brings the band from `start` to `end` into a view `len` long that is now
/// scrolled to `scroll`, moving as little as possible; the band's start wins when it does not fit.
pub fn scroll_to(start: f64, end: f64, len: f64, scroll: f64) -> f64 {
    if end - scroll > len {
        end - len
    } else {
        scroll
    }
    .min(start)
}

/// The point to look under for a drag that began on `from` and whose pointer is at `pointer`,
/// in a grid shown in `view` with the row numbers `number_width` wide and the header row
/// `header_height` high. A drag held beyond the cells counts as at their edge, and the scroll
/// brings the rest; along a header the columns follow the pointer whatever its height, along
/// the row numbers the rows follow it whatever its width. `None` for a drag from elsewhere.
pub fn drag_point(
    from: Hit,
    pointer: Pos2,
    view: Rect,
    number_width: f32,
    header_height: f32,
) -> Option<Pos2> {
    let near = view.min + Vec2::new(number_width, header_height);
    // the far corner is never before the near one, which a clamp would panic on
    let far = pos2(
        (view.max.x - 1.0).max(near.x),
        (view.max.y - 1.0).max(near.y),
    );
    let inside = pointer.clamp(near, far);
    match from {
        Hit::Cell(..) => Some(inside),
        Hit::Header(_) => Some(pos2(inside.x, view.min.y + header_height / 2.0)),
        Hit::Number(_) => Some(pos2(view.min.x + number_width / 2.0, inside.y)),
        Hit::Corner => None,
    }
}

/// How fast a grid scrolls, in points a second, while a drag holds the pointer at `pos` along
/// one axis of the cells' view `low` to `high`: nothing inside, and outward the further the
/// pointer is out (negative before `low`, positive past `high`), up to a top speed.
pub fn edge_speed(pos: f32, low: f32, high: f32) -> f64 {
    let out = if pos < low {
        pos - low
    } else if pos > high {
        pos - high
    } else {
        return 0.0;
    };
    let speed = (60.0 + 12.0 * f64::from(out.abs())).min(2000.0);
    speed.copysign(f64::from(out))
}

/// A scroll kept within the cells: never before the first, never past showing the last.
pub fn clamp_scroll(scroll: f64, content: f64, view: f64) -> f64 {
    scroll.min(content - view).max(0.0)
}

/// Width of a Data View column: room for the name or the format width, within limits.
pub fn column_width(name: &str, format_width: usize, char_width: f32) -> f32 {
    let chars = name.chars().count().max(format_width) as f32;
    (chars * char_width + 16.0).clamp(64.0, 260.0)
}

/// Room beside the text of a column, in points.
const PADDING: f32 = 12.0;

/// Width in points of a column `chars` characters wide: the display width of a variable.
pub fn width_of(chars: u32, char_width: f32) -> f32 {
    chars as f32 * char_width + PADDING
}

/// The display width in characters that a column dragged to `width` points stands for.
pub fn chars_of(width: f32, char_width: f32) -> u32 {
    ((width - PADDING) / char_width).round().max(1.0) as u32
}

/// The syntax that gives a variable the width of a dragged column.
pub fn width_command(name: &str, width: f32, char_width: f32) -> String {
    format!("VARIABLE WIDTH {name} ({}).", chars_of(width, char_width))
}

/// Which row boundary `0..=count` a dragged row would drop before at pointer height `at_y`
/// relative to the grid's top edge.
pub fn drop_row(
    at_y: f32,
    scroll_y: f64,
    header_height: f32,
    row_height: f32,
    count: usize,
) -> usize {
    if count == 0 || row_height <= 0.0 {
        return 0;
    }
    let y = scroll_y + f64::from(at_y - header_height);
    ((y / f64::from(row_height)).round().max(0.0) as usize).min(count)
}

/// Which column boundary `0..=count` a dragged column would drop before at pointer x `at_x`
/// relative to the grid's left edge.
pub fn drop_column(
    at_x: f32,
    scroll_x: f64,
    number_width: f32,
    offsets: &[f64],
    count: usize,
) -> usize {
    if count == 0 || offsets.len() <= count {
        return 0;
    }
    let x = scroll_x + f64::from(at_x - number_width);
    if x <= offsets[0] {
        return 0;
    }
    if x >= offsets[count] {
        return count;
    }
    let c = offsets
        .partition_point(|&o| o <= x)
        .saturating_sub(1)
        .min(count - 1);
    let mid = 0.5 * (offsets[c] + offsets[c + 1]);
    if x < mid { c } else { c + 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_held_beyond_the_cells_counts_as_at_their_edge_along_its_own_axis() {
        let view = Rect::from_min_max(pos2(10.0, 20.0), pos2(410.0, 320.0));
        let (numbers, header) = (50.0, 30.0);
        let point = |from, x, y| drag_point(from, pos2(x, y), view, numbers, header);
        // from a cell: held past the right and below, it is the last visible corner
        assert_eq!(
            point(Hit::Cell(1, 1), 900.0, 900.0),
            Some(pos2(409.0, 319.0))
        );
        // and over the header or the row numbers, the first visible cell
        assert_eq!(point(Hit::Cell(1, 1), 0.0, 0.0), Some(pos2(60.0, 50.0)));
        // from a header: the column follows the pointer sideways, at any height
        assert_eq!(point(Hit::Header(2), 900.0, 900.0), Some(pos2(409.0, 35.0)));
        assert_eq!(point(Hit::Header(2), 200.0, 25.0), Some(pos2(200.0, 35.0)));
        // from a row number: the row follows the pointer up and down, at any width
        assert_eq!(point(Hit::Number(2), 900.0, 900.0), Some(pos2(35.0, 319.0)));
        assert_eq!(point(Hit::Number(2), 12.0, 150.0), Some(pos2(35.0, 150.0)));
        assert_eq!(point(Hit::Corner, 100.0, 100.0), None);
        // a view smaller than the header and the numbers does not panic
        let tiny = Rect::from_min_max(pos2(0.0, 0.0), pos2(20.0, 10.0));
        assert!(drag_point(Hit::Cell(0, 0), pos2(5.0, 5.0), tiny, numbers, header).is_some());
        // and what lies under those points is the column or the row that was meant
        let offsets = offsets(&[40.0; 20]);
        let sizes = (numbers, header, 20.0);
        let under = |p: Pos2| hit(p - view.min, (0.0, 0.0), sizes, &offsets, 100);
        // the last visible column and row, not none
        let along_header = point(Hit::Header(0), 900.0, 900.0).unwrap();
        assert_eq!(under(along_header), Some(Hit::Header(8)));
        let along_numbers = point(Hit::Number(0), 900.0, 900.0).unwrap();
        assert_eq!(under(along_numbers), Some(Hit::Number(13)));
    }

    #[test]
    fn a_drag_inside_the_cells_does_not_scroll_and_one_outside_does_toward_the_pointer() {
        assert_eq!(edge_speed(300.0, 100.0, 500.0), 0.0);
        assert_eq!(edge_speed(100.0, 100.0, 500.0), 0.0);
        assert_eq!(edge_speed(500.0, 100.0, 500.0), 0.0);
        assert!(edge_speed(510.0, 100.0, 500.0) > 0.0);
        assert!(edge_speed(90.0, 100.0, 500.0) < 0.0);
        // further out is faster, the same on both sides, and there is a top speed
        assert!(edge_speed(540.0, 100.0, 500.0) > edge_speed(510.0, 100.0, 500.0));
        assert_eq!(
            edge_speed(560.0, 100.0, 500.0),
            -edge_speed(40.0, 100.0, 500.0)
        );
        assert_eq!(edge_speed(1.0e6, 100.0, 500.0), 2000.0);
        assert_eq!(edge_speed(-1.0e6, 100.0, 500.0), -2000.0);
    }

    #[test]
    fn only_the_rows_in_view_are_visible() {
        assert_eq!(visible_rows(0.0, 100.0, 20.0, 1000), 0..5);
        assert_eq!(visible_rows(30.0, 100.0, 20.0, 1000), 1..5);
        assert_eq!(visible_rows(30.0, 101.0, 20.0, 1000), 1..6);
        assert_eq!(visible_rows(19_990.0, 20_100.0, 20.0, 1000), 999..1000);
        assert_eq!(visible_rows(0.0, 100.0, 20.0, 0), 0..0);
        // 100 000 cases: the view near the end draws a screenful, not the whole column
        let rows = visible_rows(1_999_000.0, 1_999_600.0, 20.0, 100_000);
        assert_eq!(rows, 99_950..99_980);
    }

    #[test]
    fn only_the_columns_in_view_are_visible() {
        let offsets = offsets(&[50.0, 100.0, 50.0, 80.0]);
        assert_eq!(offsets, [0.0, 50.0, 150.0, 200.0, 280.0]);
        assert_eq!(visible_columns(&offsets, 0.0, 50.0), 0..1);
        assert_eq!(visible_columns(&offsets, 49.0, 151.0), 0..3);
        assert_eq!(visible_columns(&offsets, 50.0, 150.0), 1..2);
        assert_eq!(visible_columns(&offsets, 260.0, 900.0), 3..4);
        assert_eq!(visible_columns(&offsets, 300.0, 900.0), 4..4);
        assert_eq!(visible_columns(&[0.0], 0.0, 100.0), 0..0);
        let wide = super::offsets(&[90.0; 500]);
        assert_eq!(visible_columns(&wide, 9_000.0, 10_000.0), 100..112);
    }

    #[test]
    fn keys_move_the_selection_within_the_grid() {
        let size = (100, 5);
        let go = |key, ctrl, shift, at| moved(key, ctrl, shift, at, size, 20);
        assert_eq!(go(Key::ArrowDown, false, false, (3, 2)), (4, 2));
        assert_eq!(go(Key::ArrowUp, false, false, (0, 2)), (0, 2));
        assert_eq!(go(Key::ArrowRight, false, false, (3, 4)), (3, 4));
        assert_eq!(go(Key::ArrowLeft, false, false, (3, 0)), (3, 0));
        assert_eq!(go(Key::PageDown, false, false, (90, 1)), (99, 1));
        assert_eq!(go(Key::PageUp, false, false, (30, 1)), (10, 1));
        assert_eq!(go(Key::Home, false, false, (30, 3)), (30, 0));
        assert_eq!(go(Key::End, false, false, (30, 1)), (30, 4));
        assert_eq!(go(Key::Home, true, false, (30, 3)), (0, 0));
        assert_eq!(go(Key::End, true, false, (30, 1)), (99, 4));
        assert_eq!(go(Key::Tab, false, false, (30, 3)), (30, 4));
        assert_eq!(go(Key::Tab, false, false, (30, 4)), (31, 0));
        assert_eq!(go(Key::Tab, false, false, (99, 4)), (99, 4));
        assert_eq!(go(Key::Tab, false, true, (31, 0)), (30, 4));
        assert_eq!(go(Key::Tab, false, true, (0, 0)), (0, 0));
        // a selection left outside a grid that shrank comes back inside
        assert_eq!(go(Key::ArrowUp, false, false, (500, 9)), (98, 4));
        // Ctrl with an arrow goes to the edge
        assert_eq!(go(Key::ArrowDown, true, false, (3, 2)), (99, 2));
        assert_eq!(go(Key::ArrowUp, true, false, (30, 2)), (0, 2));
        assert_eq!(go(Key::ArrowRight, true, false, (3, 1)), (3, 4));
        assert_eq!(go(Key::ArrowLeft, true, false, (3, 3)), (3, 0));
    }

    #[test]
    fn a_block_grows_from_its_anchor() {
        let mut s = Selection::cell((2, 1));
        assert!(!s.is_wide() && s.contains(2, 1) && !s.contains(2, 2));
        // Shift+arrows or Shift+click: the block between the anchor and the cursor
        s.extend_to((4, 3));
        assert!(s.is_wide());
        assert!(s.contains(3, 2) && s.contains(4, 3) && !s.contains(5, 3) && !s.contains(1, 1));
        assert_eq!(s.span((100, 10)), (vec![2, 3, 4], vec![1, 2, 3]));
        // up and to the left of the anchor too
        s.extend_to((0, 0));
        assert_eq!(s.span((100, 10)), (vec![0, 1, 2], vec![0, 1]));
        // a grid that shrank keeps only what is still there
        assert_eq!(s.span((1, 1)), (vec![0], vec![0]));
    }

    #[test]
    fn row_numbers_and_headers_select_whole_rows_and_columns() {
        let mut s = Selection::cell((5, 2));
        s.click_row(3, false, false);
        assert_eq!(s.rows, BTreeSet::from([3]));
        assert!(s.contains(3, 9) && !s.contains(5, 2));
        assert_eq!(s.cursor, (3, 2));
        // Shift: a range from the row clicked first
        s.click_row(6, true, false);
        assert_eq!(s.rows, BTreeSet::from([3, 4, 5, 6]));
        s.click_row(1, true, false);
        assert_eq!(s.rows, BTreeSet::from([1, 2, 3]));
        // Ctrl: one row more, or one less
        s.click_row(8, false, true);
        s.click_row(2, false, true);
        assert_eq!(s.rows, BTreeSet::from([1, 3, 8]));
        assert_eq!(s.span((5, 3)), (vec![1, 3], vec![0, 1, 2]));
        // a plain click starts again
        s.click_row(0, false, false);
        assert_eq!(s.rows, BTreeSet::from([0]));

        s.click_column(4, false, false);
        assert!(s.rows.is_empty() && s.columns == BTreeSet::from([4]));
        s.click_column(2, true, false);
        assert_eq!(s.columns, BTreeSet::from([2, 3, 4]));
        s.click_column(3, false, true);
        assert_eq!(s.span((2, 9)), (vec![0, 1], vec![2, 4]));
        assert!(s.contains(1, 4) && !s.contains(1, 3));
        // a cell click or Shift+arrow ends the whole rows or columns
        s.extend_to((1, 1));
        assert!(s.columns.is_empty());
    }

    #[test]
    fn a_drag_selects_a_block_columns_or_rows() {
        // across cells: the block from the pressed cell
        let mut s = Selection::cell((2, 1));
        s.drag(Hit::Cell(2, 1), Hit::Cell(5, 3));
        assert_eq!(s.span((100, 10)), (vec![2, 3, 4, 5], vec![1, 2, 3]));
        // back past the start
        s.drag(Hit::Cell(2, 1), Hit::Cell(0, 0));
        assert_eq!(s.span((100, 10)), (vec![0, 1, 2], vec![0, 1]));
        // over a header or a row number the block stays
        s.drag(Hit::Cell(2, 1), Hit::Header(7));
        assert_eq!(s.cursor, (0, 0));

        // across column headers, also with the pointer down in the cells
        let mut s = Selection::default();
        s.click_column(4, false, false);
        s.drag(Hit::Header(4), Hit::Header(6));
        assert_eq!(s.columns, BTreeSet::from([4, 5, 6]));
        s.drag(Hit::Header(4), Hit::Cell(30, 2));
        assert_eq!(s.columns, BTreeSet::from([2, 3, 4]));
        assert!(s.rows.is_empty());

        // across row numbers
        let mut s = Selection::default();
        s.click_row(10, false, false);
        s.drag(Hit::Number(10), Hit::Number(12));
        assert_eq!(s.rows, BTreeSet::from([10, 11, 12]));
        s.drag(Hit::Number(10), Hit::Cell(8, 5));
        assert_eq!(s.rows, BTreeSet::from([8, 9, 10]));
        // a header under the pointer changes nothing
        s.drag(Hit::Number(10), Hit::Header(1));
        assert_eq!(s.rows, BTreeSet::from([8, 9, 10]));
    }

    #[test]
    fn a_click_lands_on_the_header_a_row_number_or_a_cell() {
        // row numbers 50 wide, header 24 high, rows 20 high, three columns of 100
        let sizes = (50.0, 24.0, 20.0);
        let offsets = offsets(&[100.0, 100.0, 100.0]);
        let at = |x, y, scroll| hit(Vec2::new(x, y), scroll, sizes, &offsets, 10);
        let top = (0.0, 0.0);
        assert_eq!(at(10.0, 10.0, top), Some(Hit::Corner));
        assert_eq!(at(60.0, 10.0, top), Some(Hit::Header(0)));
        assert_eq!(at(260.0, 10.0, top), Some(Hit::Header(2)));
        assert_eq!(at(10.0, 30.0, top), Some(Hit::Number(0)));
        assert_eq!(at(10.0, 64.0, top), Some(Hit::Number(2)));
        assert_eq!(at(160.0, 64.0, top), Some(Hit::Cell(2, 1)));
        // past the last column or row there is nothing
        assert_eq!(at(400.0, 10.0, top), None);
        assert_eq!(at(10.0, 260.0, top), None);
        assert_eq!(at(160.0, 260.0, top), None);
        // cells scrolled down by 100 and right by 120: the header and the row numbers stay
        let scrolled = (120.0, 100.0);
        assert_eq!(at(10.0, 10.0, scrolled), Some(Hit::Corner));
        assert_eq!(at(60.0, 10.0, scrolled), Some(Hit::Header(1)));
        assert_eq!(at(10.0, 30.0, scrolled), Some(Hit::Number(5)));
        assert_eq!(at(60.0, 30.0, scrolled), Some(Hit::Cell(5, 1)));
    }

    #[test]
    fn a_huge_grid_keeps_every_row_one_row_height_apart() {
        let (row_height, view) = (20.0_f32, 600.0);
        for rows in [1_000_000, 10_000_000] {
            let content = row_top(rows, row_height);
            // Ctrl+Down: the last row brought into view sits exactly at the bottom
            let last = rows - 1;
            let (start, end) = (row_top(last, row_height), row_top(rows, row_height));
            let scroll = clamp_scroll(scroll_to(start, end, view, 0.0), content, view);
            assert_eq!(scroll, content - view);
            assert_eq!(on_screen(start, scroll), 580.0);
            let visible = visible_rows(scroll, scroll + view, row_height, rows);
            assert_eq!(visible, rows - 30..rows);
            // every drawn row lies exactly one row height below the one before
            for r in visible.clone().skip(1) {
                let gap = on_screen(row_top(r, row_height), scroll)
                    - on_screen(row_top(r - 1, row_height), scroll);
                assert_eq!(gap, row_height, "{rows} rows, row {r}");
            }
            // also at a scroll that is not a whole number of rows, as after the wheel
            assert_eq!(on_screen(row_top(last, row_height), scroll - 7.25), 587.25);
            // a click on the last row's number finds it
            let sizes = (50.0, 24.0, row_height);
            let at = Vec2::new(10.0, 24.0 + 590.0);
            let hit = hit(at, (0.0, scroll), sizes, &[0.0, 90.0], rows);
            assert_eq!(hit, Some(Hit::Number(last)));
        }
        // ten thousand columns of 260 points, the first a fraction wider
        let mut widths = vec![260.0_f32; 10_000];
        widths[0] = 260.25;
        let offsets = offsets(&widths);
        let scroll = offsets[9_990] - 0.5;
        let x = |c: usize| on_screen(offsets[c], scroll);
        assert_eq!(x(9_990), 0.5);
        assert_eq!(x(9_999) - x(9_998), 260.0);
        assert_eq!(
            visible_columns(&offsets, scroll, scroll + 1000.0),
            9_989..9_994
        );
    }

    #[test]
    fn scrolling_to_a_cell_moves_the_view_as_little_as_possible() {
        // a view 100 long now at 500: a band inside it stays put
        assert_eq!(scroll_to(520.0, 540.0, 100.0, 500.0), 500.0);
        // below: the band's end at the bottom; above: its start at the top
        assert_eq!(scroll_to(620.0, 640.0, 100.0, 500.0), 540.0);
        assert_eq!(scroll_to(400.0, 420.0, 100.0, 500.0), 400.0);
        // a band longer than the view shows its start
        assert_eq!(scroll_to(620.0, 900.0, 100.0, 500.0), 620.0);
        assert_eq!(clamp_scroll(-5.0, 1000.0, 100.0), 0.0);
        assert_eq!(clamp_scroll(950.0, 1000.0, 100.0), 900.0);
        // cells that fit in the view never scroll
        assert_eq!(clamp_scroll(30.0, 50.0, 100.0), 0.0);
    }

    #[test]
    fn a_right_click_outside_the_selection_selects_that_column_alone() {
        let mut s = Selection::cell((3, 1));
        s.click_column(1, false, false);
        s.click_column(3, true, false);
        // inside: the selection stays, for a menu over all three
        s.right_click_column(2);
        assert_eq!(s.columns, BTreeSet::from([1, 2, 3]));
        // outside: that column alone
        s.right_click_column(5);
        assert_eq!(s.columns, BTreeSet::from([5]));
        assert_eq!(s.cursor, (3, 5));
        // the same for row numbers, and a right click on a row ends the columns
        s.click_row(2, false, false);
        s.click_row(4, false, true);
        s.right_click_row(4);
        assert_eq!(s.rows, BTreeSet::from([2, 4]));
        s.right_click_row(7);
        assert!(s.rows == BTreeSet::from([7]) && s.columns.is_empty());
    }

    #[test]
    fn a_selection_copies_as_tab_separated_text_with_its_headers() {
        let headers: Vec<String> = ["Name", "Label", "Measure"].map(String::from).to_vec();
        let cell = |r: usize, c: usize| match c {
            1 if r == 1 => "two\twords\nand a line".to_string(),
            _ => format!("r{r}c{c}"),
        };
        let mut s = Selection::cell((0, 0));
        s.extend_to((1, 1));
        assert_eq!(
            copy_text(&headers, &s.span((5, 3)), cell),
            "Name\tLabel\nr0c0\tr0c1\nr1c0\ttwo words and a line\n"
        );
        s.click_column(2, false, false);
        assert_eq!(
            copy_text(&headers, &s.span((2, 3)), cell),
            "Measure\nr0c2\nr1c2\n"
        );
    }

    #[test]
    fn one_cell_copies_alone_and_a_huge_selection_is_refused() {
        let headers: Vec<String> = ["a", "b"].map(String::from).to_vec();
        let cell = |r: usize, c: usize| format!("r{r}\tc{c}");
        let one = Selection::cell((1, 1));
        assert_eq!(copy(&one, (5, 2), &headers, cell).unwrap(), "r1 c1");
        // a case: names, then its values
        let mut case = Selection::cell((1, 1));
        case.click_row(3, false, false);
        assert_eq!(
            copy(&case, (5, 2), &headers, cell).unwrap(),
            "a\tb\nr3 c0\tr3 c1\n"
        );
        // one cell more than the cap is too much, the cap itself is not; the cap is a constant
        assert_eq!(COPY_CAP, 2_000_000);
        let mut column = Selection::cell((0, 0));
        column.click_column(0, false, false);
        let error = copy_up_to(&column, (11, 2), &headers, 10, cell).unwrap_err();
        assert_eq!(
            error,
            "11 cells is too much to copy at once; copy at most 10"
        );
        assert!(copy_up_to(&column, (10, 2), &headers, 10, |_, _| String::new()).is_ok());
    }

    #[test]
    fn find_goes_from_match_to_match_by_name_or_label() {
        let items: Vec<(String, String)> = [
            ("resp_id", "Respondent"),
            ("age", "Age in years"),
            ("q1", "Satisfaction"),
            ("q2", "Recommend to a friend"),
        ]
        .map(|(n, l)| (n.to_string(), l.to_string()))
        .to_vec();
        assert_eq!(find(&items, "AGE", None), Some(1));
        assert_eq!(find(&items, "re", None), Some(0));
        assert_eq!(find(&items, "re", Some(0)), Some(3));
        // past the last match it starts again from the top
        assert_eq!(find(&items, "re", Some(3)), Some(0));
        assert_eq!(find(&items, "satis", Some(2)), Some(2));
        assert_eq!(find(&items, "nothing", None), None);
        assert_eq!(find(&items, "  ", None), None);
    }

    #[test]
    fn a_dragged_column_becomes_a_display_width() {
        assert_eq!(width_of(10, 8.0), 92.0);
        assert_eq!(chars_of(92.0, 8.0), 10);
        assert_eq!(chars_of(95.9, 8.0), 10);
        assert_eq!(chars_of(96.1, 8.0), 11);
        // never narrower than one character
        assert_eq!(chars_of(2.0, 8.0), 1);
        assert_eq!(width_command("q1", 140.0, 8.0), "VARIABLE WIDTH q1 (16).");
    }

    #[test]
    fn column_widths_stay_within_limits() {
        assert_eq!(column_width("a", 1, 8.0), 64.0);
        assert_eq!(column_width("monthly_spend", 8, 8.0), 13.0 * 8.0 + 16.0);
        assert_eq!(column_width("comment", 200, 8.0), 260.0);
    }

    #[test]
    fn drop_slots_pick_the_nearest_row_or_column_boundary() {
        // header 24, row height 20, 5 rows
        assert_eq!(drop_row(0.0, 0.0, 24.0, 20.0, 5), 0);
        assert_eq!(drop_row(30.0, 0.0, 24.0, 20.0, 5), 0); // top half of row 0
        assert_eq!(drop_row(38.0, 0.0, 24.0, 20.0, 5), 1); // bottom half of row 0
        assert_eq!(drop_row(50.0, 40.0, 24.0, 20.0, 5), 3); // scrolled down 2 rows
        assert_eq!(drop_row(500.0, 0.0, 24.0, 20.0, 5), 5); // past the last row

        // number_width 50, three columns of width 100
        let offsets = offsets(&[100.0, 100.0, 100.0]);
        assert_eq!(drop_column(20.0, 0.0, 50.0, &offsets, 3), 0);
        assert_eq!(drop_column(90.0, 0.0, 50.0, &offsets, 3), 0); // left half of col 0
        assert_eq!(drop_column(110.0, 0.0, 50.0, &offsets, 3), 1); // right half of col 0
        assert_eq!(drop_column(210.0, 50.0, 50.0, &offsets, 3), 2); // x=210, col 2 left half
        assert_eq!(drop_column(900.0, 0.0, 50.0, &offsets, 3), 3);
    }
}
