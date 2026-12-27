//! Executes parsed commands on a dataset and returns result tables.

mod adp;
mod aggregate;
mod agreement;
mod aim;
mod alscal;
mod anova;
mod areg;
mod arima;
mod autorecode;
mod bayes;
mod binary;
mod bootstrap;
mod catpca;
mod catpca_bootstrap;
mod catreg;
pub mod chart;
mod chart_input;
mod cluster;
mod codebook;
mod compare_datasets;
mod complex_samples;
mod conjoint;
mod contrast;
mod correlations;
mod correspondence;
mod coxreg;
mod crosstabs;
mod crosstabs_exact;
mod crosstabs_measures;
mod ctables;
mod curvefit;
mod data_list;
mod date;
mod date_input;
mod decimal_text;
mod descriptives;
mod detectanomaly;
mod dictionary;
mod discriminant;
mod naivebayes;
// its own crate so that dev builds can optimize it (see the workspace Cargo.toml)
use statscraft_dist as dist;
mod cnlr;
mod dbf;
mod distributions;
mod examine;
pub mod excel;
mod expr;
mod expr_functions;
mod exsmooth;
mod factor;
mod fit;
mod format;
mod frequencies;
mod genlin;
mod genlog;
mod get_data;
mod get_translate;
mod ggraph;
mod glm;
mod glm_random;
mod graph;
mod hiloglinear;
mod html;
mod input;
mod keyed_data_list;
mod km;
mod knn;
mod knn_search;
mod legacy_scaling;
mod life_table;
pub mod live;
mod locale;
mod logistic;
mod loglinear;
mod loops;
mod manova;
mod matrix;
mod matrix_data;
mod matrix_file;
mod matrix_functions;
mod matrix_lang;
mod mconvert;
mod mds;
mod mds_variables;
mod means;
mod merge;
mod mixed;
mod model_names;
mod model_terms;
mod mrsets;
mod mult_response;
mod multiple_correspondence;
mod multiple_imputation;
mod mva;
mod neural;
mod neural_net;
mod nlr;
mod nomreg;
mod nonpar_corr;
mod npar_exact;
mod npar_groups;
mod npar_tests;
mod nptests;
pub mod office;
mod olap_cubes;
mod oms;
mod oneway;
mod optimal_binning;
mod optimal_scaling;
mod orthoplan;
mod output;
mod output_docs;
pub mod output_file;
pub mod output_modify;
mod overals;
mod partial_corr;
mod pass;
pub mod pdf;
pub mod picture;
pub mod plot;
mod pls;
pub mod plugin;
pub mod plugin_template;
mod plum;
mod pooling;
mod portable;
mod power;
mod pplot;
mod prefscal;
mod print;
mod probit;
mod proportions;
mod proximities;
mod proxscal;
mod quantile_regression;
mod quick_cluster;
mod random;
mod rank;
mod ratio_statistics;
mod recode;
mod regression;
mod reliability;
mod report;
mod response_rate;
mod restructure;
mod rmv;
mod roc;
mod roc_analysis;
mod rows;
mod save_codepage;
mod save_translate;
mod selectpred;
pub mod session;
mod session_commands;
mod shift_values;
mod shown;
mod sim_dist;
mod simulation;
mod sort;
mod spchart;
mod spectra;
mod split;
mod star_join;
mod stata;
mod summarize;
mod timeseries;
mod transform;
mod tree;
mod ts_plot;
mod ts_range;
mod tsmodel;
mod ttest;
mod two_stage;
mod twostep;
mod unfolding;
mod validatedata;
mod varcomp;
mod variables;
pub mod vega_lite;
mod verify;
mod waller;
mod wls;
pub mod workbook;
pub mod xlsx;
mod xlsx_append;
mod xport;

pub use chart::Chart;
pub use expr::functions;
pub use format::{
    Currencies, currency_parts, format_value, format_value_decimal, is_date_time_or_currency,
};
pub use get_data::delimited;
pub use html::{
    STYLE as HTML_STYLE, cell_attributes, header_attributes, label_attributes, table_attributes,
    table_html,
};
pub use output_docs::{KeptDocument, KeptOutput, OutputDocument};
pub use random::RandomState;
use serde::{Deserialize, Serialize};
use statscraft_data::{Dataset, Measure, MissingValues, Value, Values};
use statscraft_syntax as syntax;
use statscraft_syntax::{Bound, Command, VarItem};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<statscraft_data::Error> for Error {
    fn from(e: statscraft_data::Error) -> Self {
        Self(e.to_string())
    }
}

/// A result table, the same for every output format. The first `row_headers` columns label the
/// rows; the remaining columns hold results. A column header can have several levels: `columns`
/// holds the innermost label and `column_groups` the labels above it.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Table {
    pub title: String,
    pub row_headers: usize,
    pub columns: Vec<String>,
    /// For every column the labels above it, outermost first. Empty for a one-level header.
    pub column_groups: Vec<Vec<String>>,
    pub rows: Vec<Vec<Cell>>,
    /// The display format of every cell, in the shape of `rows`, such as "PCT40.1"; empty
    /// strings where there is none. Empty when the table sets no formats. Numbers in `rows`
    /// stay raw; `format_value` shows them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub formats: Vec<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// The label in the window's outline when OUTPUT MODIFY gave one; else the title shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline: Option<String>,
    /// Hidden by OUTPUT MODIFY: kept in the document and its file, left out of the window's
    /// pages and of OUTPUT EXPORT with CONTENTS EXPORT=VISIBLE.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// What a plugin needs to judge the cells: their estimates and bases, and which rows and
    /// columns are totals. Only CTABLES fills it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cell_stats: Option<Box<CellStats>>,
    /// Cell colours and comments a plugin gave (docs/plugins.md), sorted by row and column.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decorations: Vec<Decoration>,
    /// The font and the header cell styles a plugin gave.
    #[serde(default, skip_serializing_if = "TableStyle::is_empty")]
    pub style: TableStyle,
    /// The table was made under SET DECIMAL=COMMA: `cell_text` shows a comma where the formats
    /// that take the setting's decimal mark (F, E, N, PCT and the like) would show a period.
    /// The numbers stay raw.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub decimal_comma: bool,
    /// Row and column labels that are string values of the data, not labels: their "\n"
    /// shows as written, not as a line break (`label_lines`). Filled by `Engine::execute`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub as_written: Vec<String>,
}

/// The statistics behind the cells of a table, for plugins. Rows and columns count as in
/// `Table::rows`, the row label columns included.
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct CellStats {
    /// The rows and the columns that hold a total or a subtotal.
    pub total_rows: Vec<usize>,
    pub total_columns: Vec<usize>,
    /// The cells with a statistic, row by row.
    pub cells: Vec<CellStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CellStat {
    pub row: usize,
    pub col: usize,
    /// The summary function as written in syntax, such as COLPCT.COUNT, COUNT or MEAN.
    pub kind: String,
    /// A percentage as a proportion from 0 to 1, any other statistic as shown.
    pub estimate: f64,
    /// The cases the estimate rests on, unweighted: the percentage's base for a percentage,
    /// the cell's valid cases otherwise.
    pub base: f64,
    /// The same base, weighted.
    pub weighted_base: f64,
    /// The same base as (sum of weights)^2 / (sum of squared weights); `base` without weights.
    pub effective_base: f64,
    /// The standard deviation, for a mean.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sd: Option<f64>,
}

/// How a plugin marks one cell: colours as #rrggbb, bold or italic text, coloured borders,
/// the horizontal alignment of its text, its own font and size, and a comment.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Decoration {
    pub row: usize,
    pub col: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<Border>,
    /// "left", "center" or "right"; the exports' own alignment without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    /// The cell's font in the exports, over the table's font.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// The cell's font size in points in the exports, over the table's size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

/// Thin lines on the sides of a cell, each in its colour #rrggbb.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Border {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<String>,
}

/// The look of a cell without its place and comment: cells that look alike share it.
pub type CellLook<'a> = (
    Option<&'a str>,
    Option<&'a str>,
    bool,
    bool,
    Option<&'a Border>,
    Option<&'a str>,
    Option<&'a str>,
    // the size's bits: a float cannot be hashed
    Option<u64>,
);

impl Decoration {
    /// A cleaned style for a caption or a title: no place and no comment.
    fn placeless(mut self) -> Decoration {
        self.clean();
        (self.row, self.col, self.comment) = (0, 0, None);
        self
    }

    pub fn look(&self) -> CellLook<'_> {
        let (fill, text) = (self.fill.as_deref(), self.text.as_deref());
        let align = self.align.as_deref();
        (
            fill,
            text,
            self.bold,
            self.italic,
            self.border.as_ref(),
            align,
            self.font.as_deref(),
            self.size.map(f64::to_bits),
        )
    }

    /// Lays a later plugin's style of the same cell over this one, key by key: what the later
    /// one sets wins (a border side by side), what it leaves out stays, so a fill from one and
    /// bold from the other both show. The later style is cleaned first, so a bad value of it
    /// cannot wipe out a good one.
    pub fn merge(&mut self, mut later: Decoration) {
        later.clean();
        fn over<T>(mine: &mut Option<T>, later: Option<T>) {
            if later.is_some() {
                *mine = later;
            }
        }
        over(&mut self.fill, later.fill);
        over(&mut self.text, later.text);
        self.bold |= later.bold;
        self.italic |= later.italic;
        match (&mut self.border, later.border) {
            (Some(mine), Some(b)) => {
                over(&mut mine.top, b.top);
                over(&mut mine.bottom, b.bottom);
                over(&mut mine.left, b.left);
                over(&mut mine.right, b.right);
            }
            (mine, b) => over(mine, b),
        }
        over(&mut self.align, later.align);
        over(&mut self.font, later.font);
        over(&mut self.size, later.size);
        over(&mut self.comment, later.comment);
    }

    /// Colours that are not #rrggbb left out, a border without a side, an unknown alignment, a
    /// font name that is not plain and a size outside 1 to 409 points.
    fn clean(&mut self) {
        let keep = |c: &mut Option<String>| *c = c.take().filter(|c| parse_colour(c).is_some());
        keep(&mut self.fill);
        keep(&mut self.text);
        if let Some(b) = &mut self.border {
            [&mut b.top, &mut b.bottom, &mut b.left, &mut b.right]
                .into_iter()
                .for_each(keep);
        }
        self.border = self.border.take().filter(|b| *b != Border::default());
        let known = |a: &String| ["left", "center", "right"].contains(&a.as_str());
        self.align = self.align.take().filter(known);
        self.font = self.font.take().filter(|f| plain_font(f));
        self.size = self.size.filter(font_size);
    }
}

/// A plain font name (letters, digits, spaces and hyphens, at most 31 characters), so it cannot
/// break out of the CSS or the workbook's XML.
fn plain_font(font: &str) -> bool {
    let ok = |c: char| c.is_alphanumeric() || c == ' ' || c == '-';
    (1..=31).contains(&font.chars().count()) && font.chars().all(ok)
}

/// A font size Excel takes, in points.
fn font_size(size: &f64) -> bool {
    (1.0..=409.0).contains(size)
}

/// What a plugin gave a table as a whole: the font of its exports, the styles of its header
/// cells (`row` counting the lines of `header_rows` from the top) and the layout of its exports.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TableStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// In points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub header_cells: Vec<Decoration>,
    /// The exports leave out their own borders, header fill and bold header: only the
    /// plugin's styles show.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plain: bool,
    /// "stacked": the exports show each block's outer row label on a row of its own above the
    /// block, see `Table::stacked`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_labels: Option<String>,
    /// Excel column widths, by column as in `rows`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub column_widths: Vec<ColumnWidth>,
    /// Excel: the sheet columns kept in view when scrolling right, counted from the left of
    /// the exported table (after a stacked layout dropped its outer column).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freeze_columns: Option<u16>,
    /// Excel row heights in points of the header lines, by line of `header_rows`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub header_heights: Vec<f64>,
    /// Excel: blank sheet rows above the table and its title, 1 to 10.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows_above: Option<u32>,
    /// The look of the caption below the table in the exports; its place and comment unused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<Decoration>,
    /// The look of the title above the table in the exports; its place and comment unused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<Decoration>,
}

/// The width of a column in Excel, in characters.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ColumnWidth {
    pub col: usize,
    pub width: f64,
}

impl TableStyle {
    pub fn is_empty(&self) -> bool {
        *self == TableStyle::default()
    }

    /// Lays a later plugin's table style over this one, key by key: what the later one sets
    /// wins, what it leaves out stays. Header cells, the caption and the title merge as cells
    /// do (`Decoration::merge`), column widths column by column and header heights line by
    /// line.
    pub fn merge(&mut self, later: TableStyle) {
        if let Some(font) = later.font.filter(|f| plain_font(f)) {
            self.font = Some(font);
        }
        if let Some(size) = later.font_size.filter(font_size) {
            self.font_size = Some(size);
        }
        merge_decorations(&mut self.header_cells, later.header_cells);
        self.plain |= later.plain;
        if let Some(labels) = later.row_labels.filter(|r| r == "stacked") {
            self.row_labels = Some(labels);
        }
        for width in later.column_widths {
            match self.column_widths.iter_mut().find(|w| w.col == width.col) {
                Some(w) => *w = width,
                None => self.column_widths.push(width),
            }
        }
        if later.freeze_columns.is_some() {
            self.freeze_columns = later.freeze_columns;
        }
        for (line, height) in later.header_heights.into_iter().enumerate() {
            match self.header_heights.get_mut(line) {
                Some(h) => *h = height,
                None => self.header_heights.push(height),
            }
        }
        if later.rows_above.is_some() {
            self.rows_above = later.rows_above;
        }
        for (mine, later) in [
            (&mut self.caption, later.caption),
            (&mut self.title, later.title),
        ] {
            match (mine, later) {
                (Some(mine), Some(later)) => mine.merge(later),
                (mine, later) => *mine = later.or(mine.take()),
            }
        }
    }
}

/// Lays a later plugin's cell styles over earlier ones, cell by cell (`Decoration::merge`); a
/// cell only the later one styles is added. As on the table, the first style a plugin gives a
/// cell counts and a second one for the same cell is dropped.
pub fn merge_decorations(cells: &mut Vec<Decoration>, later: Vec<Decoration>) {
    let mut at = std::collections::HashMap::new();
    for (i, d) in cells.iter().enumerate() {
        at.entry((d.row, d.col)).or_insert(i);
    }
    let mut seen = std::collections::HashSet::new();
    for d in later {
        if !seen.insert((d.row, d.col)) {
            continue;
        }
        match at.get(&(d.row, d.col)) {
            Some(&i) => cells[i].merge(d),
            None => cells.push(d),
        }
    }
}

/// A colour written #rrggbb, as red, green and blue.
pub fn parse_colour(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#').filter(|h| h.len() == 6)?;
    let n = u32::from_str_radix(hex, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

impl Table {
    /// The decoration of a cell, if a plugin gave one.
    pub fn decoration(&self, row: usize, col: usize) -> Option<&Decoration> {
        let found = self
            .decorations
            .binary_search_by(|d| (d.row, d.col).cmp(&(row, col)));
        found.ok().map(|i| &self.decorations[i])
    }

    /// The style a plugin gave a header cell, `line` counting the lines of `header_rows`.
    pub fn header_decoration(&self, line: usize, col: usize) -> Option<&Decoration> {
        let cells = &self.style.header_cells;
        let found = cells.binary_search_by(|d| (d.row, d.col).cmp(&(line, col)));
        found.ok().map(|i| &cells[i])
    }

    /// Whether the exports show the table's row labels stacked: the outer row label column
    /// (column 0) leaves the table, and each run of rows that share its label gets a row of its
    /// own above it holding that label in the first column. Only with two row label columns
    /// or more.
    pub fn stacked(&self) -> bool {
        self.row_headers >= 2 && self.style.row_labels.as_deref() == Some("stacked")
    }

    /// With stacked row labels, the rows that start a block and get a label row above them:
    /// each row whose outer label is not empty and differs from the label of the row above,
    /// unless it is one of `inline_starts`. Empty when the labels are not stacked.
    pub fn block_starts(&self) -> Vec<usize> {
        self.starts(false)
    }

    /// With stacked row labels, the block starts whose other row labels are all empty, such as
    /// the mean row of a table of means: the block label is shown in that row itself, in the
    /// first column, and no label row comes above it.
    pub fn inline_starts(&self) -> Vec<usize> {
        self.starts(true)
    }

    fn starts(&self, inline: bool) -> Vec<usize> {
        if !self.stacked() {
            return Vec::new();
        }
        let label = |r: usize| cell_text(self, r, 0);
        let bare =
            |r: usize| (1..self.row_headers).all(|c| cell_text(self, r, c).trim().is_empty());
        let starts = (0..self.rows.len()).filter(|&r| {
            let text = label(r);
            !text.is_empty() && (r == 0 || label(r - 1) != text) && bare(r) == inline
        });
        starts.collect()
    }

    /// Puts a plugin's decorations and table style on the table: cells outside the body or the
    /// header, colours that are not #rrggbb, a font name that is not plain (letters, digits,
    /// spaces and hyphens, at most 31 characters), a size outside 1 to 409 points, row labels
    /// other than "stacked", widths of columns off the table and heights of header lines the
    /// table does not have are left out; a width is kept within 1 to 255 characters, a header
    /// height within 1 to 409 points and the rows above within 10.
    pub fn set_decorations(&mut self, decorations: Vec<Decoration>, style: TableStyle) {
        let columns = self.columns.len();
        // a stacked layout shows one column fewer on the sheet
        let stacked = style.row_labels.as_deref() == Some("stacked") && self.row_headers >= 2;
        let tidy = |mut cells: Vec<Decoration>, rows: usize| {
            cells.retain(|d| d.row < rows && d.col < columns);
            cells.iter_mut().for_each(Decoration::clean);
            cells.sort_by_key(|d| (d.row, d.col));
            cells.dedup_by_key(|d| (d.row, d.col));
            cells
        };
        self.decorations = tidy(decorations, self.rows.len());
        let lines = header_rows(self).len();
        let mut header_cells = tidy(style.header_cells, lines);
        header_cells.iter_mut().for_each(|d| d.comment = None);
        let mut header_heights = style.header_heights;
        header_heights.truncate(lines);
        header_heights
            .iter_mut()
            .for_each(|h| *h = h.clamp(1.0, 409.0));
        self.style = TableStyle {
            font: style.font.filter(|f| plain_font(f)),
            font_size: style.font_size.filter(font_size),
            header_cells,
            plain: style.plain,
            row_labels: style.row_labels.filter(|r| r == "stacked"),
            column_widths: {
                let mut widths = style.column_widths;
                widths.retain(|w| w.col < columns && w.width.is_finite());
                widths
                    .iter_mut()
                    .for_each(|w| w.width = w.width.clamp(1.0, 255.0));
                widths.sort_by_key(|w| w.col);
                widths.dedup_by_key(|w| w.col);
                widths
            },
            freeze_columns: style
                .freeze_columns
                .filter(|&n| usize::from(n) <= columns - usize::from(stacked)),
            header_heights,
            rows_above: style.rows_above.map(|n| n.min(10)).filter(|&n| n > 0),
            caption: style.caption.map(Decoration::placeless),
            title: style.title.map(Decoration::placeless),
        };
    }

    /// The full header of every column, levels joined with " / ".
    pub fn column_titles(&self) -> Vec<String> {
        self.columns
            .iter()
            .enumerate()
            .map(|(i, leaf)| {
                let mut path = self.column_groups.get(i).cloned().unwrap_or_default();
                path.push(leaf.clone());
                path.retain(|level| !level.is_empty());
                path.join(" / ")
            })
            .collect()
    }
}

/// One header cell spanning `span` columns from `first`.
#[derive(Debug, Clone, PartialEq)]
pub struct HeaderCell {
    pub first: usize,
    pub span: usize,
    pub label: String,
}

/// The header rows of a table, outermost first. Every level covers all columns; neighbouring
/// columns that share a label and everything above it are merged into one cell.
pub fn header_rows(table: &Table) -> Vec<Vec<HeaderCell>> {
    let depth = 1 + table.column_groups.iter().map(Vec::len).max().unwrap_or(0);
    let label = |column: usize, level: usize| -> &str {
        let groups = table
            .column_groups
            .get(column)
            .map_or(&[][..], Vec::as_slice);
        if level == depth - 1 {
            &table.columns[column]
        } else {
            groups.get(level).map_or("", String::as_str)
        }
    };
    let path = |column: usize, level: usize| (0..=level).map(move |l| label(column, l));
    (0..depth)
        .map(|level| {
            let mut cells: Vec<HeaderCell> = Vec::new();
            for column in 0..table.columns.len() {
                match cells.last_mut() {
                    Some(cell)
                        if column >= table.row_headers
                            && cell.first >= table.row_headers
                            && path(cell.first, level).eq(path(column, level)) =>
                    {
                        cell.span += 1
                    }
                    _ => cells.push(HeaderCell {
                        first: column,
                        span: 1,
                        label: header_text(table, label(column, level)),
                    }),
                }
            }
            cells
        })
        .collect()
}

/// A header or row label as shown: a label with its line breaks, a data value as written.
pub(crate) fn header_text(table: &Table, text: &str) -> String {
    if table.as_written.iter().any(|w| w == text) {
        text.to_string()
    } else {
        label_lines(text)
    }
}

/// A label as shown in a header or row label cell: the manual lets a variable or value label
/// hold "\n" (the two characters) where it breaks in tables, so each one becomes a line break
/// and the spaces around it go. Body cells, the data and JSON keep the text as written; a table
/// title shows the break as a space (`title_line`).
pub fn label_lines(text: &str) -> String {
    broken(text, "\n")
}

/// A table title built from labels: titles stay one line, so each "\n" of a label is a space.
pub fn title_line(text: &str) -> String {
    broken(text, " ")
}

/// `text` with each "\n" (the two characters) and the spaces around it replaced by `with`.
fn broken(text: &str, with: &str) -> String {
    if !text.contains("\\n") {
        return text.to_string();
    }
    let parts: Vec<&str> = text.split("\\n").collect();
    let last = parts.len() - 1;
    let lines: Vec<&str> = (parts.iter().enumerate())
        .map(|(i, part)| match (i > 0, i < last) {
            (true, true) => part.trim(),
            (true, false) => part.trim_start(),
            (false, true) => part.trim_end(),
            (false, false) => *part,
        })
        .collect();
    lines.join(with)
}

/// A cell as text with its labels as written (no line breaks): for what edits tables and
/// matches their labels, such as OUTPUT MODIFY.
pub(crate) fn written_text(table: &Table, row: usize, column: usize) -> String {
    match &table.rows[row][column] {
        Cell::Text(t) => t.clone(),
        _ => cell_text(table, row, column),
    }
}

/// Significance values show three decimals where the table gives them no format of its own, in
/// the text and in the Excel export alike, so 0.048 never shows as 0.05 beside a mark of
/// significance at the 0.05 level (the manuals leave the decimals of output tables open). A
/// significance is a number in a column whose header, or a label above it, holds "Sig.", or in
/// a row whose label does (the Sig. rows of a correlation matrix).
fn significance_formats(table: &mut Table) {
    let sig = |text: &str| text.contains("Sig.");
    let h = table.row_headers;
    let columns: Vec<bool> = (0..table.columns.len())
        .map(|c| {
            c >= h
                && (sig(&table.columns[c])
                    || table
                        .column_groups
                        .get(c)
                        .is_some_and(|labels| labels.iter().any(|l| sig(l))))
        })
        .collect();
    let mut cells: Vec<(usize, usize)> = Vec::new();
    for (r, row) in table.rows.iter().enumerate() {
        let sig_row = row[..h.min(row.len())]
            .iter()
            .any(|cell| matches!(cell, Cell::Text(t) if sig(t)));
        for (c, cell) in row.iter().enumerate().skip(h) {
            let wanted = sig_row || columns.get(c).copied().unwrap_or(false);
            if wanted && matches!(cell, Cell::Number(_)) {
                cells.push((r, c));
            }
        }
    }
    if cells.is_empty() {
        return;
    }
    // the formats take the shape of the rows once one is set
    table
        .formats
        .resize(table.rows.len().max(table.formats.len()), Vec::new());
    for (formats, row) in table.formats.iter_mut().zip(&table.rows) {
        if formats.len() < row.len() {
            formats.resize(row.len(), String::new());
        }
    }
    for (r, c) in cells {
        if table.formats[r][c].is_empty() {
            table.formats[r][c] = "F5.3".to_string();
        }
    }
}

/// A result cell as text, in its display format. The same rules as the command line output.
/// A row label (a cell of the first `row_headers` columns) shows its line breaks.
pub fn cell_text(table: &Table, row: usize, column: usize) -> String {
    let format = table
        .formats
        .get(row)
        .and_then(|f| f.get(column))
        .filter(|f| !f.is_empty());
    match (&table.rows[row][column], format) {
        (Cell::Text(t), _) if column < table.row_headers => header_text(table, t),
        (Cell::Text(t), _) => t.clone(),
        (Cell::Number(n), Some(format)) => {
            format_value_decimal(*n, format, true, table.decimal_comma)
        }
        (Cell::Number(n), None) if table.decimal_comma => format::plain_text(*n).replace('.', ","),
        (Cell::Number(n), None) => format::plain_text(*n),
        (Cell::Empty, _) => String::new(),
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Cell {
    Text(String),
    Number(f64),
    #[default]
    Empty,
}

/// What a run changed in the dataset, so a caller need not diff dictionaries itself.
#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Changes {
    pub cases_before: Option<usize>,
    pub cases_after: Option<usize>,
    pub variables_added: Vec<String>,
    pub variables_removed: Vec<String>,
    pub variables_changed: Vec<String>,
}

impl Changes {
    /// A variable counts as changed when its dictionary entry or any of its values differ, in
    /// case order, so COMPUTE and SORT CASES show up even when the summary stays the same.
    pub fn between(before: Option<&Dataset>, after: Option<&Dataset>) -> Self {
        let mut changes = Changes {
            cases_before: before.map(Dataset::case_count),
            cases_after: after.map(Dataset::case_count),
            ..Changes::default()
        };
        // by name, so 10 000 variables cost no 100 million comparisons
        let previous: std::collections::HashMap<&str, _> = before
            .into_iter()
            .flat_map(Dataset::variables)
            .map(|v| (v.name(), v))
            .collect();
        let now: std::collections::HashSet<&str> = after
            .into_iter()
            .flat_map(Dataset::variable_names)
            .collect();
        for variable in after.into_iter().flat_map(Dataset::variables) {
            let name = variable.name();
            match previous.get(name) {
                None => changes.variables_added.push(name.to_string()),
                Some(previous) if *previous != variable => {
                    changes.variables_changed.push(name.to_string())
                }
                Some(_) => {}
            }
        }
        for name in before.into_iter().flat_map(Dataset::variable_names) {
            if !now.contains(name) {
                changes.variables_removed.push(name.to_string());
            }
        }
        changes
    }

    pub fn is_empty(&self) -> bool {
        self.cases_before == self.cases_after
            && self.variables_added.is_empty()
            && self.variables_removed.is_empty()
            && self.variables_changed.is_empty()
    }
}

fn case_from_map(cases: Option<&[usize]>, case: usize, kind: &str) -> Result<usize, Error> {
    let Some(cases) = cases else {
        return Ok(case);
    };
    cases.get(case).copied().ok_or_else(|| {
        Error(format!(
            "the {kind} case map has no entry for index {case} (length {})",
            cases.len()
        ))
    })
}

#[derive(Clone, Default)]
struct DomainErrors {
    /// Nested commands contribute to the warning of the command that called them.
    depth: usize,
    affected: RefCell<BTreeMap<String, BTreeSet<usize>>>,
    /// Original positions after a deferred pass or nested selection removes cases.
    source_cases: Option<Vec<usize>>,
}

impl DomainErrors {
    /// A child engine contributes its cases to its caller's warning.
    fn nested() -> Self {
        Self {
            depth: 1,
            ..Self::default()
        }
    }

    fn source_case(&self, case: usize) -> Result<usize, Error> {
        case_from_map(self.source_cases.as_deref(), case, "diagnostic")
    }

    fn remap(&mut self, order: impl Iterator<Item = usize>) -> Result<(), Error> {
        self.source_cases = Some(
            order
                .map(|case| self.source_case(case))
                .collect::<Result<_, _>>()?,
        );
        Ok(())
    }
}

/// The state commands run against: at most one active dataset.
#[derive(Default, Clone)]
pub struct Engine {
    dataset: Option<Dataset>,
    /// When set, commands that write files are checked but not carried out.
    pub dry_run: bool,
    /// The open DO IF blocks, innermost last. See `Engine::active_cases`.
    blocks: Vec<transform::Block>,
    /// What the last command did differently from what was asked, without failing.
    warnings: Vec<String>,
    domain: DomainErrors,
    /// The charts of the last command.
    charts: Vec<Chart>,
    /// A DATA LIST without FILE or an input program, waiting for its BEGIN DATA, and the
    /// commands that came in between, to run after the data.
    pending_data: Option<data_list::Pending>,
    queued: Vec<Command>,
    /// A GGRAPH waiting for the BEGIN GPL blocks of its chart programs.
    ggraph: Option<statscraft_syntax::Ggraph>,
    /// An INPUT PROGRAM or FILE TYPE whose commands are being collected.
    collecting_input: Option<input::Program>,
    /// Set in the engine that builds the cases of an input program.
    input: Option<Box<input::InputState>>,
    /// LEAVE: the variables (lower case) that keep their value from case to case in this pass.
    leave: std::collections::HashSet<String>,
    /// The dataset and case limit TEMPORARY puts back when the following data pass is over.
    temporary: Option<Box<split::Saved>>,
    /// N OF CASES, waiting for the next data pass.
    case_limit: Option<usize>,
    /// BOOTSTRAP, waiting for the next procedure.
    bootstrap: Option<Box<syntax::Bootstrap>>,
    /// The BOOTSTRAP of the running procedure.
    bootstrap_run: Option<Box<syntax::Bootstrap>>,
    /// The random number generators; expressions draw from them through a shared reference.
    random: std::cell::RefCell<random::Random>,
    /// While a procedure runs on a split group or the filtered cases: the case number in the
    /// whole dataset (0-based) of each case it sees.
    case_numbers: Option<Vec<usize>>,
    /// In a TIME PROGRAM, the source case's zero-based position for each expanded row.
    program_cases: Option<Vec<usize>>,
    /// Per scratch variable (lower case): the cases that gave it a value in this pass.
    scratch_assigned: std::collections::HashMap<String, Vec<bool>>,
    /// The transformations kept to run case by case at the end of the pass, and how many
    /// DO IF blocks are open after them.
    pending: Option<Vec<Command>>,
    /// The name and line of each command of `pending`, for its errors.
    pending_places: Vec<Option<(String, u32)>>,
    pending_depth: usize,
    /// Set in an engine that runs one case of a case-by-case pass.
    row: Option<Box<rows::Row>>,
    /// Tables of the case-by-case pass, shown with the command that ended it.
    flushed: Vec<Table>,
    /// Completed tables from the failed command in a session run.
    stopped_tables: Vec<Table>,
    /// The successful data file commits of a session run, in order.
    saved_data_files: Option<Vec<String>>,
    /// A LOOP whose commands are being collected.
    collecting: Option<loops::Collecting>,
    /// How many loops are running.
    loop_depth: usize,
    /// How many DO REPEAT structures run inside one another.
    repeat_depth: usize,
    /// Warnings an expression gives while it runs on the shared engine (an index outside its
    /// vector); `execute` moves them to the warnings of the command.
    pub(crate) notes: std::cell::RefCell<Vec<String>>,
    /// TIME PROGRAM: the transformations that define time-dependent covariates for COXREG.
    time_program: Option<coxreg::TimeProgram>,
    /// The syntax of the command a session runs now, which a time program keeps.
    pub(crate) command_text: Option<String>,
    /// MODEL PROGRAM: the parameters, the model program and the derivatives program for NLR.
    model_program: Option<nlr::ModelProgram>,
    /// The time program the running COXREG took up.
    running_program: Option<coxreg::TimeProgram>,
    /// The running COXREG failed for a fault in its time program.
    program_fault: std::cell::Cell<bool>,
    /// The vectors by lower-case name, with their variables.
    vectors: std::collections::HashMap<String, std::sync::Arc<Vec<String>>>,
    /// The folder of the syntax file: INSERT and CD start from it. None: the current folder.
    pub base_dir: Option<std::path::PathBuf>,
    /// The folder of the window's caller: relative names start from it while no CD is in
    /// force (see `Session::set_work_dir`). None: the process's folder.
    pub work_dir: Option<std::path::PathBuf>,
    /// Settings, named datasets and the CD folder (see `session_commands`).
    session: session_commands::State,
    /// What PRINT, WRITE and XSAVE gave in the case-by-case pass, in order.
    case_outputs: Vec<print::CaseOutput>,
    /// What CLEAR TRANSFORMATIONS returns to; None when nothing changed since the last pass.
    clean: Option<Box<output::Clean>>,
    /// The output documents and the workbooks OUTPUT EXPORT wrote.
    documents: output_docs::Documents,
    /// The OMS requests in force and the OMS log.
    oms: oms::State,
    /// See `error_position`.
    error_at: Option<(u32, u32)>,
    /// The name and first line of the command being run, as the session gives them
    /// (`set_command_place`): a LOOP keeps them with the commands it collects.
    place: Option<(String, u32)>,
    /// See `error_command`.
    error_command: Option<(String, u32)>,
    /// The file named by PROCEDURE OUTPUT, for the procedures that write their results.
    procedure_output: Option<std::path::PathBuf>,
    /// While a procedure runs on a split group: its number from 1, else 0.
    group_number: usize,
    /// While a procedure runs on a split group: each split variable with the group's value.
    split_group: Option<Vec<(String, Option<crosstabs::Key>)>>,
    /// PROXIMITIES /MATRIX=OUT: the split variables and the matrix of every split group.
    matrix_parts: (Option<statscraft_data::SplitFile>, Vec<Dataset>),
    /// PLS /OUTDATASET: the part every split group left for each dataset name, in order.
    named_parts: Vec<(String, Dataset)>,
    /// MATRIX=OUT(*) of the older optimal scaling commands: the matrix that replaces the
    /// active dataset when the procedure is done.
    replacement: Option<Dataset>,
    /// CONJOINT /UTILITY: the rows of every split group.
    conjoint_out: Vec<Dataset>,
    /// MULTIPLE IMPUTATION: per split group, the stacked imputations (original data first)
    /// and the FCS iteration history.
    imputed: Vec<(Vec<Dataset>, Option<Dataset>)>,
    /// MVA OUTFILE under SPLIT FILE: per group and file, the group's cases and the values of
    /// each variable filled in them.
    mva_filled: Vec<mva::Filled>,
    /// While a procedure runs on one imputation of data split by Imputation_: what it gives
    /// for the pooled results.
    pool_items: Option<Vec<pooling::PoolItem>>,
    /// The specifications of the last PPLOT, for PPLOT APPLY.
    pplot_model: Option<Box<statscraft_syntax::Pplot>>,
    /// TSET: the settings of the time series procedures.
    tset: statscraft_syntax::TimeSettings,
    /// The last ACF, PACF, CCF, SEASON, EXSMOOTH and ARIMA, for APPLY.
    ts_models: timeseries::Models,
    /// The last ERR_n a procedure saved and the series it came from, for FIT without names.
    last_error: Option<(String, Option<String>)>,
    /// The MOD_n names of those models, for APPLY 'name'.
    model_names: model_names::ModelNames,
    /// USE: the historical period of the time series procedures.
    ts_use: Option<statscraft_syntax::UseRange>,
    /// PREDICT: the forecast period.
    ts_predict: Option<statscraft_syntax::UseRange>,
    /// The last DATE, to date the cases PREDICT adds.
    date_spec: Option<statscraft_syntax::DateSpec>,
    /// While EXSMOOTH or ARIMA runs: the cases PREDICT added at the end of the file, which
    /// are not part of the series.
    ts_added: usize,
    /// SIMPLAN, SIMRUN and BEGIN EXPR: an open block and the files kept in memory.
    simulation: simulation::State,
}

/// The compression SAVE or XSAVE asks for; none given chooses by the file's extension.
pub(crate) fn sav_compression(
    compression: Option<syntax::Compression>,
) -> Option<statscraft_data::SavCompression> {
    use statscraft_data::SavCompression as C;
    compression.map(|c| match c {
        syntax::Compression::Compressed => C::Bytecode,
        syntax::Compression::Uncompressed => C::None,
        syntax::Compression::ZCompressed => C::Zlib,
    })
}

impl Engine {
    pub fn with_dataset(dataset: Option<Dataset>) -> Self {
        Self {
            dataset,
            ..Self::default()
        }
    }

    pub fn dataset(&self) -> Option<&Dataset> {
        self.dataset.as_ref()
    }

    /// Adds the columns of the active and the named datasets to `out`, by identity (see
    /// `Dataset::column_memory`), so columns shared between engines are counted once.
    pub(crate) fn column_memory(&self, out: &mut std::collections::HashMap<usize, usize>) {
        let (named, _) = self.named_datasets();
        let named = named.iter().filter_map(|(_, d)| d.as_ref());
        for data in self.dataset.iter().chain(named) {
            out.extend(data.column_memory());
        }
    }

    /// The warnings of the last `execute`, such as a variable a procedure skipped. A command
    /// with warnings still succeeded.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub(crate) fn warn(&mut self, message: impl Into<String>) {
        self.warnings.push(message.into());
    }

    /// Copies the active data for a file writer, applying the current selection on request.
    fn data_for_export(&self, delete_unselected: bool) -> Result<Dataset, Error> {
        let mut data = self.active()?.clone();
        if !delete_unselected {
            return Ok(data);
        }
        let range = self.use_bounds(&data, None)?;
        let filter = data
            .filter_variable()
            .map(|name| data.variable(name))
            .transpose()?;
        if range.is_some() || filter.is_some() {
            let keep: Vec<_> = (0..data.case_count())
                .map(|case| {
                    range.is_none_or(|(first, last)| (first..=last).contains(&case))
                        && filter.as_ref().is_none_or(|variable| variable.keeps(case))
                })
                .collect();
            data.select_cases(&keep)?;
        }
        Ok(data)
    }

    pub(crate) fn write_sav_file(
        &mut self,
        data: &Dataset,
        path: &std::path::Path,
        compression: Option<statscraft_data::SavCompression>,
    ) -> Result<(), Error> {
        self.warn_sav(path, data.write_sav_as_with_warning(path, compression)?);
        self.record_data_file(path);
        Ok(())
    }

    fn data_output_path(&self, file: &str) -> Result<std::path::PathBuf, Error> {
        let path = self.path(file);
        if self.saved_data_files.is_some() {
            return Self::absolute_output_path(path);
        }
        Ok(path)
    }

    // Path equality ignores a final slash or dot. Check the original spelling before cache lookup.
    fn requires_directory(path: &std::path::Path) -> bool {
        let raw = path.as_os_str().as_encoded_bytes();
        path.file_name().is_none()
            || raw.ends_with(b"/")
            || raw.ends_with(b"/.")
            || (cfg!(windows) && (raw.ends_with(b"\\") || raw.ends_with(b"\\.")))
    }

    fn absolute_output_path(path: std::path::PathBuf) -> Result<std::path::PathBuf, Error> {
        #[cfg(windows)]
        if Self::requires_directory(&path) {
            return Err(Error(format!("{} requires a directory", path.display())));
        }
        if path.is_relative() {
            // On Unix a final /. requires a directory. Normalizing it can replace a regular file.
            #[cfg(unix)]
            let resolved = std::env::current_dir().map(|dir| dir.join(&path));
            #[cfg(not(unix))]
            let resolved = std::path::absolute(&path);
            return resolved.map_err(|e| {
                Error(format!(
                    "cannot resolve the output path {}: {e}",
                    path.display()
                ))
            });
        }
        Ok(path)
    }

    fn record_data_file(&mut self, path: &std::path::Path) {
        if let Some(files) = &mut self.saved_data_files {
            files.push(
                print::output_entry(path.to_path_buf())
                    .display()
                    .to_string(),
            );
        }
    }

    fn warn_sav(&mut self, path: &std::path::Path, warning: Option<&str>) {
        if let Some(warning) = warning {
            self.warn(format!("{}: {warning}", path.display()));
        }
    }

    /// The charts of the last `execute`, taken out of the engine.
    pub fn take_charts(&mut self) -> Vec<Chart> {
        std::mem::take(&mut self.charts)
    }

    fn active(&self) -> Result<&Dataset, Error> {
        self.dataset
            .as_ref()
            .ok_or_else(|| Error("no active dataset: load one with GET FILE first".into()))
    }

    fn active_mut(&mut self) -> Result<&mut Dataset, Error> {
        self.dataset
            .as_mut()
            .ok_or_else(|| Error("no active dataset: load one with GET FILE first".into()))
    }

    /// Variable names in dictionary order and spelling for a syntax variable list.
    fn expand(&self, items: &[VarItem]) -> Result<Vec<String>, Error> {
        expand_in(self.active()?, items)
    }

    /// Where a failed `execute` went wrong inside its command, as (line, column), when the
    /// command knows: a statement of a MATRIX program.
    pub fn error_position(&mut self) -> Option<(u32, u32)> {
        self.error_at.take()
    }

    /// Tells the engine the name and first line of the command it runs next, so that a command
    /// run later, inside a LOOP, can be named where it fails.
    pub fn set_command_place(&mut self, name: &str, line: u32) {
        self.place = Some((name.to_string(), line));
    }

    /// The command a failed `execute` went wrong in, as (name, first line), when it is another
    /// command than the one executed: a command inside a LOOP, which runs at its END LOOP.
    pub fn error_command(&mut self) -> Option<(String, u32)> {
        self.error_command.take()
    }
}

/// Variable names of `data` in dictionary order and spelling for a syntax variable list.
/// The bits of a number for use as a grouping key, with -0 taken for 0: the two compare equal
/// and print the same, so they must fall in one group.
pub(crate) fn number_key(x: f64) -> u64 {
    (x + 0.0).to_bits()
}

pub(crate) fn expand_in(data: &Dataset, items: &[VarItem]) -> Result<Vec<String>, Error> {
    let index = |name: &str| {
        data.variable_index(name)
            .ok_or_else(|| Error(format!("unknown variable {name}")))
    };
    let mut names = Vec::new();
    for item in items {
        let (first, last) = match item {
            VarItem::All => (0, data.variable_count().saturating_sub(1)),
            VarItem::Name(name) => (index(name)?, index(name)?),
            VarItem::Range(a, b) => (index(a)?, index(b)?),
        };
        if first > last {
            return Err(Error(format!(
                "in a TO list the first variable must come before the second in the file ({} TO {})",
                data.variable_at(first).name(),
                data.variable_at(last).name()
            )));
        }
        let in_range = (first..=last).map(|i| data.variable_at(i).name());
        let scratch = in_range.clone().filter(|n| rows::is_scratch(n)).count();
        match item {
            VarItem::All => names.extend(
                in_range
                    .filter(|n| !rows::is_scratch(n))
                    .map(str::to_string),
            ),
            _ if scratch > 0 && scratch <= last - first => {
                return Err(Error(format!(
                    "a TO list cannot hold scratch and other variables at once ({} TO {})",
                    data.variable_at(first).name(),
                    data.variable_at(last).name()
                )));
            }
            _ => names.extend(in_range.map(str::to_string)),
        }
    }
    Ok(names)
}

/// The commands that run case by case on the data as they come.
fn is_transformation(command: &Command) -> bool {
    matches!(
        command,
        Command::Compute { .. }
            | Command::If { .. }
            | Command::SelectIf(_)
            | Command::Recode(_)
            | Command::Count(_)
            | Command::String(_)
            | Command::Numeric(_)
            | Command::DoIf(_)
            | Command::ElseIf(_)
            | Command::Else
            | Command::EndIf
            | Command::Break
            | Command::Vector(_)
            | Command::VectorAssign { .. }
            | Command::DoRepeat(_)
            | Command::Print(_)
            | Command::PrintSpace(_)
            | Command::Xsave(_)
    )
}

impl Engine {
    pub fn execute(&mut self, command: &Command) -> Result<Vec<Table>, Error> {
        self.domain.depth += 1;
        let result = self.execute_inner(command);
        self.domain.depth -= 1;
        for note in self.notes.take() {
            if !self.warnings.contains(&note) {
                self.warnings.push(note);
            }
        }
        if self.domain.depth == 0 {
            self.finish_domain_warning(result.is_ok());
        }
        let mut tables = match result {
            Ok(tables) => tables,
            Err(error) => {
                if self.domain.depth == 0 && self.saved_data_files.is_some() {
                    let mut tables = std::mem::take(&mut self.flushed);
                    self.prepare_tables(command, &mut tables);
                    self.stopped_tables = tables;
                }
                return Err(error);
            }
        };
        self.prepare_tables(command, &mut tables);
        Ok(tables)
    }

    fn prepare_tables(&mut self, command: &Command, tables: &mut [Table]) {
        for table in tables.iter_mut() {
            table.title = title_line(&table.title);
            self.mark_written_values(table);
        }
        if let Some(data) = &self.dataset {
            for chart in &mut self.charts {
                chart.as_written = Self::written_values(data, chart.label_candidates());
            }
        }
        if !tables.is_empty() {
            self.warn_extreme_values(command);
        }
        // a sum over no cases is -0.0 in floating point; it shows as 0
        for cell in tables.iter_mut().flat_map(|t| t.rows.iter_mut().flatten()) {
            if let Cell::Number(n) = cell
                && *n == 0.0
            {
                *n = 0.0;
            }
        }
        tables.iter_mut().for_each(significance_formats);
    }

    fn finish_domain_warning(&mut self, completed: bool) {
        let affected = std::mem::take(self.domain.affected.get_mut());
        self.domain.source_cases = None;
        if completed && !affected.is_empty() {
            let operations: Vec<_> = affected
                .iter()
                .map(|(operation, cases)| {
                    let count = cases.len();
                    let noun = if count == 1 { "case" } else { "cases" };
                    format!("{operation} in {count} {noun}")
                })
                .collect();
            self.warn(format!(
                "Numeric domain errors produced system-missing results for {}.",
                operations.join(", ")
            ));
        }
    }

    fn take_domain_errors(&self, child: &mut Self) -> Result<(), Error> {
        let affected = std::mem::take(child.domain.affected.get_mut());
        if !affected.is_empty() {
            let mut merged = self.domain.affected.borrow_mut();
            for (operation, cases) in affected {
                let merged_cases = merged.entry(operation).or_default();
                for case in cases {
                    merged_cases.insert(self.domain.source_case(case)?);
                }
            }
        }
        Ok(())
    }

    /// The row and column labels of `table` that hold "\n" and are a string value of the data
    /// that no variable or value label reads: a category shown by its value, so its "\n" stays
    /// as written (`Table::as_written`). The labels themselves break there.
    fn mark_written_values(&self, table: &mut Table) {
        let Some(data) = self.dataset.as_ref() else {
            return;
        };
        let rows = table
            .rows
            .iter()
            .flat_map(|r| r.iter().take(table.row_headers));
        let texts = rows
            .filter_map(|cell| match cell {
                Cell::Text(t) => Some(t),
                _ => None,
            })
            .chain(table.columns.iter())
            .chain(table.column_groups.iter().flatten())
            .filter(|t| t.contains("\\n"))
            .cloned()
            .collect();
        table.as_written = Self::written_values(data, texts);
    }

    fn written_values(data: &Dataset, mut texts: Vec<String>) -> Vec<String> {
        if texts.is_empty() {
            return texts;
        }
        texts.sort();
        texts.dedup();
        let mut candidates: std::collections::HashSet<&str> =
            texts.iter().map(|t| t.trim_end()).collect();
        let mut values = std::collections::HashSet::new();
        let mut labels = std::collections::HashSet::new();
        for v in data.variables() {
            labels.extend(
                v.label()
                    .into_iter()
                    .chain(v.value_labels().iter().map(|(_, label)| label.as_str()))
                    .filter(|s| s.contains("\\n")),
            );
            if let Values::String(strings) = v.values() {
                for s in strings.iter() {
                    if candidates.is_empty() {
                        break;
                    }
                    if candidates.remove(s.trim_end()) {
                        values.insert(s.trim_end());
                    }
                }
            }
        }
        texts.retain(|s| !labels.contains(s.as_str()) && values.contains(s.trim_end()));
        texts
    }

    /// Sums of squares of values beyond about 1e100 overflow, and below about 1e-100 vanish, so
    /// a statistic over such a variable can be empty or lose its digits. Every case of the
    /// variables the command names, and of the weight variable, is looked at.
    fn warn_extreme_values(&mut self, command: &Command) {
        let Some(dataset) = self.dataset.as_ref() else {
            return;
        };
        let extreme = |v: f64| v.is_finite() && v != 0.0 && !(1e-100..=1e100).contains(&v.abs());
        let names: Vec<String> = named_variables(command, dataset)
            .into_iter()
            .map(|index| dataset.variable_at(index))
            .filter(|v| {
                v.numeric()
                    .is_ok_and(|values| values.iter().flatten().any(extreme))
            })
            .map(|v| v.name().to_string())
            .take(3)
            .collect();
        if !names.is_empty() {
            self.warn(format!(
                "{} {} values beyond 1E100 or below 1E-100 in size: sums of squares can overflow or vanish there, so statistics may be empty or inexact; rescale the variable",
                names.join(", "),
                if names.len() == 1 { "has" } else { "have" }
            ));
        }
    }

    fn execute_inner(&mut self, command: &Command) -> Result<Vec<Table>, Error> {
        self.warnings.clear();
        self.charts.clear();
        self.error_at = None;
        self.error_command = None;
        match self.gpl_step(command)? {
            ggraph::GplStep::Pass => {}
            ggraph::GplStep::Wait => return Ok(Vec::new()),
            ggraph::GplStep::Run(joined) => return self.execute_inner(&joined),
        }
        if let Some(result) = self.collect_expr(command) {
            return result;
        }
        if let Some(result) = self.collect_input(command) {
            let tables = result?;
            let mut out = std::mem::take(&mut self.flushed);
            out.extend(tables);
            return Ok(out);
        }
        // transformations between DATA LIST or an input program and its BEGIN DATA run after it
        if self.pending_data.is_some()
            && !matches!(command, Command::BeginData(_))
            && output::stage(command) != output::Stage::Pass
        {
            self.queued.push(command.clone());
            return Ok(Vec::new());
        }
        // the transformations after MODEL PROGRAM and DERIVATIVES wait for NLR
        if let Some(program) = self
            .model_program
            .as_mut()
            .filter(|p| p.section != nlr::Section::Closed)
        {
            // a label and the formats of the predicted values belong to the program too
            if !matches!(
                command,
                Command::Derivatives | Command::ConstrainedFunctions
            ) && (is_transformation(command)
                || matches!(
                    command,
                    Command::Loop(_)
                        | Command::EndLoop(_)
                        | Command::Formats(_)
                        | Command::PrintFormats(_)
                        | Command::WriteFormats(_)
                        | Command::VariableLabels(_)
                ))
            {
                match program.section {
                    nlr::Section::Derivatives => program.derivatives.push(command.clone()),
                    nlr::Section::Constraints => program.constraints.push(command.clone()),
                    _ => program.model.push(command.clone()),
                }
                return Ok(Vec::new());
            }
            if !matches!(
                command,
                Command::Derivatives | Command::ConstrainedFunctions
            ) {
                program.section = nlr::Section::Closed;
            }
        }
        // the transformations after TIME PROGRAM, loops among them, wait for COXREG
        if let Some(program) = self.time_program.as_mut().filter(|p| p.collecting) {
            if is_transformation(command)
                || matches!(command, Command::Loop(_) | Command::EndLoop(_))
            {
                program.commands.push(command.clone());
                match (&mut program.texts, &self.command_text) {
                    (Some(texts), Some(text)) => texts.push(text.clone()),
                    _ => program.texts = None,
                }
                return Ok(Vec::new());
            }
            program.collecting = false;
        }
        // the following data pass uses a time program up (begin_pass drops it);
        // only COXREG and CSCOXREG run it
        let runs_program = matches!(command, Command::Coxreg(_) | Command::CsCox(_));
        if !runs_program && output::stage(command) == output::Stage::Pass {
            self.time_program = None;
        }
        self.track_clean(command);
        // the condition of a block does not apply to a command that takes effect at once
        let unconditional = transform::unconditional_in_block(command);
        if unconditional && (self.block_open() || self.collecting.is_some()) {
            self.warn(
                "inside DO IF or LOOP this command takes effect at once and for every case, \
                 whatever the condition",
            );
        }
        if let Some(result) = self.collect_loop(command) {
            let tables = result?;
            let mut out = std::mem::take(&mut self.flushed);
            out.extend(tables);
            return Ok(out);
        }
        self.check_block(command)?;
        // neither runs the transformations that wait for the data pass
        if matches!(command, Command::ClearTransformations | Command::NewFile) {
            self.drop_pending();
            self.time_program = None;
            self.model_program = None;
        }
        // LEAVE runs the waiting transformations again itself
        if let Command::Leave(items) = command
            && self.input.is_none()
        {
            self.leave(items)?;
            return Ok(std::mem::take(&mut self.flushed));
        }
        if self.row.is_none() && self.loop_depth == 0 {
            let transformation = is_transformation(command);
            if self.pending.is_none() && transformation && self.needs_rows(command)? {
                self.pending = Some(Vec::new());
                self.pending_places.clear();
                self.pending_depth = self.blocks.len();
            }
            if self.pending.is_some() {
                if transformation {
                    match command {
                        Command::DoIf(_) => self.pending_depth += 1,
                        Command::EndIf if self.pending_depth == 0 => {
                            return Err(Error("END IF without DO IF".into()));
                        }
                        Command::EndIf => self.pending_depth -= 1,
                        _ => {}
                    }
                    let kept = self.pinned(command)?;
                    self.pending.as_mut().expect("checked").push(kept);
                    self.pending_places.push(self.place.clone());
                    return Ok(Vec::new());
                }
                // one that takes effect at once leaves the waiting transformations, an open DO IF
                // among them too, for the data pass, so that CLEAR TRANSFORMATIONS still drops them
                let keeps = self.keeps_pending(command);
                // inside a DO IF that waits, the variables the waiting commands make exist for a
                // command that takes effect at once, as they would outside a block
                if self.pending_depth > 0 && unconditional && transform::names_variables(command) {
                    let waiting = self.pending.clone().unwrap_or_default();
                    self.declare_made(&waiting)?;
                }
                if self.pending_depth > 0 && !unconditional && !keeps {
                    return Err(Error(
                        "this command cannot follow, inside DO IF, a transformation that runs case \
                         by case (LAG, or a scratch variable carried from case to case)"
                            .into(),
                    ));
                }
                if self.pending_depth == 0 && !keeps {
                    self.flush()?;
                }
            }
        }
        if runs_program {
            // the vectors go along: the data pass of COXREG clears them before it runs the program
            // the vectors in force now, over those a program a failed COXREG kept had then
            self.running_program = self.time_program.take().map(|mut program| {
                program.vectors.extend(self.vectors.clone());
                program
            });
        }
        self.program_fault.set(false);
        let mut renamed = self.named_apply(command)?;
        let command = renamed.as_ref().map_or(command, |r| &r.command);
        let tables = self.execute_command(command);
        if tables.is_ok() {
            self.name_model(command);
        } else if let Some(r) = renamed.take() {
            self.undo_named_apply(r.before);
        }
        if runs_program {
            let program = self.running_program.take();
            // a COXREG that fails leaves its time program for the corrected one, unless the fault
            // is in the program itself
            if tables.is_err() && !self.program_fault.get() {
                self.time_program = program;
            }
        }
        let tables = tables?;
        let mut out = std::mem::take(&mut self.flushed);
        out.extend(tables);
        Ok(out)
    }

    fn execute_command(&mut self, command: &Command) -> Result<Vec<Table>, Error> {
        if self.pending_data.is_some() && !matches!(command, Command::BeginData(_)) {
            return Err(Error(
                "the DATA LIST before this command has no data yet: put BEGIN DATA, the data \
                 lines and END DATA right after it"
                    .into(),
            ));
        }
        match command {
            Command::Get {
                file,
                options,
                lock,
                password,
            } => {
                let path = self.path(file);
                let read = Dataset::read_sav(&path)?;
                if *lock {
                    self.warn("GET ignores LOCK for a local data file");
                }
                if *password {
                    self.warn("GET ignored PASSWORD because the data file is unencrypted");
                }
                // /MAP: the names in the file next to those the options leave
                let names: Vec<String> = read.variable_names().map(str::to_string).collect();
                let maps = self.map_tables(&read, &names, options, false, None)?;
                let mut data = self.file_options(read, options, false)?;
                data.set_file(Some(std::path::absolute(&path).unwrap_or(path)));
                self.park_active();
                self.dataset = Some(data);
                self.scratch_assigned.clear();
                self.temporary = None;
                self.case_limit = None;
                return Ok(maps);
            }
            Command::Save {
                outfile,
                compression,
                options,
                delete_unselected,
                read_only,
            } => {
                self.begin_pass()?;
                let active = self.data_for_export(*delete_unselected)?;
                // /MAP: the names in the file next to those in the active dataset
                let names: Vec<String> = active.variable_names().map(str::to_string).collect();
                let same = |names: Vec<&str>| names.into_iter().map(str::to_string).collect();
                let maps = self.map_tables(&active, &names, options, false, Some(&same))?;
                let data = self.file_options(active, options, false)?;
                if !self.dry_run {
                    let path = self.data_output_path(outfile)?;
                    let compression = sav_compression(*compression);
                    if read_only.is_some() {
                        self.warn_sav(
                            &path,
                            data.write_sav_atomically_with_warning(&path, compression, *read_only)?,
                        );
                        self.record_data_file(&path);
                    } else {
                        self.write_sav_file(&data, &path, compression)?;
                    }
                    let path = std::path::absolute(&path).unwrap_or(path);
                    self.active_mut()?.set_file(Some(path));
                }
                let before = self.dataset.clone();
                self.end_pass(before.as_ref());
                return Ok(maps);
            }
            Command::Export(command) => return self.export_portable(command),
            Command::Import(command) => return self.import_portable(command),
            Command::GetTranslate(command) => return self.get_translate(command),
            Command::GetStata(command) => return self.get_stata(command),
            Command::SaveCodepage(command) => {
                self.begin_pass()?;
                self.save_codepage(command)?;
                let before = self.dataset.clone();
                self.end_pass(before.as_ref());
                return Ok(Vec::new());
            }
            Command::SaveTranslate(command) => {
                self.begin_pass()?;
                let tables = self.save_translate(command)?;
                let before = self.dataset.clone();
                self.end_pass(before.as_ref());
                return Ok(tables);
            }
            Command::VariableLabels(pairs) => {
                no_scratch(pairs.iter().map(|(n, _)| n), "VARIABLE LABELS")?;
                for (name, label) in pairs {
                    self.active_mut()?.set_variable_label(name, Some(label))?;
                }
            }
            Command::ValueLabels(groups) => {
                for group in groups {
                    no_scratch(&self.expand(&group.vars)?, "VALUE LABELS")?;
                    for name in self.expand(&group.vars)? {
                        let labels = self.dictionary_labels(&name, &group.labels)?;
                        self.active_mut()?.set_value_labels(&name, labels)?;
                    }
                }
            }
            Command::MissingValues(groups) => {
                for (vars, values) in groups {
                    no_scratch(&self.expand(vars)?, "MISSING VALUES")?;
                    for name in self.expand(vars)? {
                        let values = missing(values, |value| self.dictionary_value(&name, value))?;
                        self.active_mut()?.set_missing_values(&name, values)?;
                    }
                }
            }
            Command::VariableLevel(groups) => {
                for (vars, level) in groups {
                    let measure = match level {
                        syntax::Level::Scale => Measure::Scale,
                        syntax::Level::Ordinal => Measure::Ordinal,
                        syntax::Level::Nominal => Measure::Nominal,
                    };
                    for name in self.expand(vars)? {
                        self.active_mut()?.set_measure(&name, measure)?;
                    }
                }
            }
            Command::VariableWidth(groups) => {
                for (vars, width) in groups {
                    no_scratch(&self.expand(vars)?, "VARIABLE WIDTH")?;
                    for name in self.expand(vars)? {
                        let data = self.active_mut()?;
                        let v = data.variable(&name)?;
                        let (alignment, role) = (v.alignment(), v.role());
                        data.set_display(&name, Some(*width), alignment, role)?;
                    }
                }
            }
            Command::Formats(groups) => {
                for (vars, format) in groups {
                    let mut text = format!("{}{}", format.kind.name(), format.width);
                    if format.decimals > 0 {
                        text.push_str(&format!(".{}", format.decimals));
                    }
                    for name in self.expand(vars)? {
                        self.active_mut()?.set_format(&name, &text)?;
                    }
                }
            }
            Command::Tset(items) => self.tset_command(items),
            Command::Tshow => return Ok(self.tshow()),
            Command::Verify(_) => return self.procedure(command),
            Command::Create(equations) => return self.create(equations),
            Command::Rmv(equations) => return self.rmv(equations),
            Command::ShiftValues(specs) => return self.shift_values(specs),
            Command::Mconvert(command) => return self.mconvert(command),
            Command::Correlogram(spec) => {
                let spec = self.correlogram_spec(spec)?;
                return self.procedure(&Command::Correlogram(Box::new(spec)));
            }
            Command::Season(spec) => {
                let spec = Command::Season(Box::new(self.season_spec(spec)?));
                return self.with_current_names(&spec);
            }
            Command::Exsmooth(spec) => {
                let spec = Command::Exsmooth(Box::new(self.exsmooth_spec(spec)?));
                return self.with_current_names(&spec);
            }
            Command::Arima(spec) => {
                let spec = Command::Arima(Box::new(self.arima_spec(spec)?));
                return self.with_current_names(&spec);
            }
            Command::Areg(spec) => {
                let spec = Command::Areg(Box::new(self.areg_spec(spec)?));
                return self.with_current_names(&spec);
            }
            Command::TwoStage(spec) => {
                let spec = Command::TwoStage(Box::new(self.two_stage_spec(spec)?));
                return self.with_current_names(&spec);
            }
            Command::Spectra(spec) => {
                let spec = self.spectra_spec(spec)?;
                return self.procedure(&Command::Spectra(Box::new(spec)));
            }
            Command::Predict(range) => self.ts_predict = Some(range.clone()),
            Command::SeriesPlot(spec) => {
                let spec = self.series_plot_spec(spec)?;
                let from = self.charts.len();
                let split = self.active().is_ok_and(|d| d.split_file().is_some());
                let tables = self.procedure(&Command::SeriesPlot(Box::new(spec.clone())))?;
                // only the charts of split groups share an axis; several charts of one group
                // (one per series) keep their own
                if split {
                    self.uniform_split(&spec, from);
                }
                return Ok(tables);
            }
            Command::Curvefit(spec) => {
                let resolved = self.curvefit_spec(spec)?;
                let tables =
                    self.with_current_names(&Command::Curvefit(Box::new(resolved.clone())))?;
                self.ts_models.curvefit = Some(Box::new(resolved));
                return Ok(tables);
            }
            Command::Wls(spec) => {
                let resolved = self.wls_spec(spec)?;
                let tables = self.with_current_names(&Command::Wls(Box::new(resolved.clone())))?;
                self.ts_models.wls = Some(Box::new(resolved));
                return Ok(tables);
            }
            Command::Tsmodel(_) | Command::Tsapply(_) => return self.with_current_names(command),
            Command::Mva(c)
                if c.em
                    .iter()
                    .chain(&c.regression)
                    .any(|e| e.outfile.is_some()) =>
            {
                self.mva_filled.clear();
                let tables = self.procedure(command)?;
                self.write_mva_files()?;
                return Ok(tables);
            }
            Command::Regression(c) if c.outfile.is_some() && c.matrix.output.is_none() => {
                let target = Some(c.outfile.clone().expect("checked").target);
                return self.procedure_with_matrix_out(command, &target);
            }
            Command::Regression(c) if c.matrix.output.is_some() => {
                let target = c.matrix.output.clone().expect("checked");
                return self.procedure_with_matrix_out(command, &target);
            }
            Command::Manova(c) if c.matrix.output.is_some() => {
                let target = c.matrix.output.clone().expect("checked");
                return self.procedure_with_matrix_out(command, &target);
            }
            Command::Oneway(c) if c.matrix.output.is_some() => {
                let target = c.matrix.output.clone().expect("checked");
                return self.procedure_with_matrix_out(command, &target);
            }
            Command::Reliability(c) if c.matrix.output.is_some() => {
                let target = c.matrix.output.clone().expect("checked");
                return self.procedure_with_matrix_out(command, &target);
            }
            Command::Correlations(c) if c.matrix.output.is_some() => {
                let target = c.matrix.output.clone().expect("checked");
                return self.procedure_with_matrix_out(command, &target);
            }
            Command::NonparCorr(c) if c.matrix.output.is_some() => {
                let target = c.matrix.output.clone().expect("checked");
                return self.procedure_with_matrix_out(command, &target);
            }
            Command::Cnlr(c) => {
                let tables = match &c.outfile {
                    Some(file) => {
                        let target = Some(file.clone());
                        self.procedure_with_matrix_out(command, &target)
                    }
                    None => self.procedure(command),
                };
                if tables.is_ok() {
                    self.model_program = None;
                }
                return tables;
            }
            Command::Nlr(c) => {
                // the programs are used up by an NLR that succeeds
                let tables = match &c.outfile {
                    Some(file) => {
                        let target = Some(file.clone());
                        self.procedure_with_matrix_out(command, &target)
                    }
                    None => self.procedure(command),
                };
                if tables.is_ok() {
                    self.model_program = None;
                }
                return tables;
            }
            Command::Genlin(c) if c.outfile.is_some() => {
                let target = Some(c.outfile.clone().expect("checked").target);
                return self.procedure_with_matrix_out(command, &target);
            }
            Command::Factor(c) if c.matrix_out.is_some() => {
                let target = c.matrix_out.clone().expect("checked").1;
                return self.procedure_with_matrix_out(command, &target);
            }
            Command::Cluster(c) if c.matrix_out.is_some() => {
                let target = c.matrix_out.clone().expect("checked");
                return self.procedure_with_matrix_out(command, &target);
            }
            Command::Discriminant(c) if c.matrix.output.is_some() => {
                let target = c.matrix.output.clone().expect("checked");
                return self.procedure_with_matrix_out(command, &target);
            }
            Command::PartialCorr(c) if c.matrix.output.is_some() => {
                let target = c.matrix.output.clone().expect("checked");
                return self.procedure_with_matrix_out(command, &target);
            }
            Command::Glm(_) | Command::RatioStatistics(_) => {
                let data = self.active()?;
                if let Command::RatioStatistics(c) = command {
                    ratio_statistics::check_split_outfile_names(data, c)?;
                }
                let split = data.split_file().cloned();
                self.matrix_parts = (split, Vec::new());
                self.named_parts.clear();
                let tables = self.procedure(command);
                self.matrix_parts = (None, Vec::new());
                let parts = std::mem::take(&mut self.named_parts);
                let tables = tables?;
                self.write_named_parts(parts)?;
                return Ok(tables);
            }
            Command::Pls(_) => {
                let split = self.active()?.split_file().cloned();
                self.matrix_parts = (split, Vec::new());
                self.named_parts.clear();
                let tables = self.procedure(command);
                self.matrix_parts = (None, Vec::new());
                let parts = std::mem::take(&mut self.named_parts);
                let tables = tables?;
                self.store_named_parts(parts)?;
                return Ok(tables);
            }
            Command::Twostep(c) => {
                if (c.model_file.is_some() || c.state_file.is_some())
                    && self.active()?.split_file().is_some()
                {
                    self.warn("TWOSTEP CLUSTER: OUTFILE is skipped under SPLIT FILE");
                }
                return self.procedure(command);
            }
            Command::Ggraph(command) if command.specs.iter().any(|spec| spec.file.is_some()) => {
                let ready = self.load_gpl_files(command, |path| std::fs::read_to_string(path))?;
                return self.procedure(&Command::Ggraph(Box::new(ready)));
            }
            Command::Frequencies(_)
            | Command::Descriptives(_)
            | Command::Crosstabs(_)
            | Command::MultResponse(_)
            | Command::Ctables(_)
            | Command::Means(_)
            | Command::TTest(_)
            | Command::Oneway(_)
            | Command::Correlations(_)
            | Command::NonparCorr(_)
            | Command::NparTests(_)
            | Command::Nptests(_)
            | Command::PartialCorr(_)
            | Command::Examine(_)
            | Command::Regression(_)
            | Command::Reliability(_)
            | Command::WeightedKappa(_)
            | Command::FleissKappa(_)
            | Command::Proportions(_)
            | Command::Bayes(_)
            | Command::Factor(_)
            | Command::QuickCluster(_)
            | Command::Knn(_)
            | Command::Aim(_)
            | Command::ResponseRate(_)
            | Command::Logistic(_)
            | Command::Coxreg(_)
            | Command::Nomreg(_)
            | Command::Neural(_)
            | Command::Mva(_)
            | Command::Hiloglinear(_)
            | Command::Loglinear(_)
            | Command::Manova(_)
            | Command::Genlog(_)
            | Command::Probit(_)
            | Command::Plum(_)
            | Command::QuantileRegression(_)
            | Command::Correspondence(_)
            | Command::MultipleCorrespondence(_)
            | Command::Catpca(_)
            | Command::Catreg(_)
            | Command::Genlin(_)
            | Command::Pplot(_)
            | Command::Fit(_)
            | Command::Roc(_)
            | Command::RocAnalysis(_)
            | Command::Spchart(_)
            | Command::Km(_)
            | Command::Survival(_)
            | Command::Mixed(_)
            | Command::Varcomp(_)
            | Command::Csdescriptives(_)
            | Command::Cstabulate(_)
            | Command::CsModel(_)
            | Command::CsCox(_)
            | Command::Cluster(_)
            | Command::Proxscal(_)
            | Command::Prefscal(_)
            | Command::Alscal(_)
            | Command::Discriminant(_)
            | Command::Anova(_)
            | Command::Tree(_)
            | Command::Graph(_)
            | Command::Ggraph(_)
            | Command::Igraph(_)
            | Command::Xgraph(_)
            | Command::Report(_)
            | Command::Summarize(_)
            | Command::OlapCubes(_)
            | Command::Validatedata(_)
            | Command::Rank(_)
            | Command::Aggregate(_) => return self.procedure(command),
            Command::GenLinMixed(_) => {
                if self.active()?.split_file().is_some() {
                    self.warn(
                        "GENLINMIXED does not use SPLIT FILE: it analyzes all cases together",
                    );
                }
                return self.procedure(command);
            }
            // gpl_step joins the block to its GGRAPH before this
            Command::BeginGpl(_) => {}
            Command::Detectanomaly(_) => {
                if self.active()?.split_file().is_some() {
                    self.warn(
                        "DETECTANOMALY does not use SPLIT FILE: it analyzes all cases together",
                    );
                }
                return self.procedure(command);
            }
            Command::Adp(_) => {
                if self.active()?.split_file().is_some() {
                    self.warn("ADP does not use SPLIT FILE: it prepares all cases together");
                }
                return self.procedure(command);
            }
            Command::OptimalBinning(_) => {
                if self.active()?.split_file().is_some() {
                    self.warn(
                        "OPTIMAL BINNING does not use SPLIT FILE: it bins all cases together",
                    );
                }
                return self.procedure(command);
            }
            Command::Naivebayes(_) => {
                if self.active()?.split_file().is_some() {
                    self.warn("NAIVEBAYES does not use SPLIT FILE: it analyzes all cases together");
                }
                return self.procedure(command);
            }
            Command::Selectpred(_) => {
                if self.active()?.split_file().is_some() {
                    self.warn("SELECTPRED does not use SPLIT FILE: it analyzes all cases together");
                }
                return self.procedure(command);
            }
            Command::Csselect(c) => {
                self.csselect_names(c)?;
                return self.procedure(command);
            }
            Command::Codebook(command) => return self.codebook(command),
            Command::CompareDatasets(command) => {
                self.begin_pass()?;
                let before = self.dataset.clone();
                let tables = self.compare_datasets(command);
                self.end_pass(before.as_ref());
                return tables;
            }
            Command::Power(command) => return self.power(command),
            Command::Orthoplan(command) => return self.orthoplan(command),
            Command::Plancards(command) => return self.plancards(command),
            Command::Conjoint(command) => return self.conjoint(command),
            Command::Simplan(c) if !c.view && self.dataset.is_some() => {
                return self.procedure(command);
            }
            Command::Simplan(c) => return self.simplan(c),
            Command::Simrun(c) => return self.simrun(c),
            Command::TimeProgram => {
                self.time_program = Some(coxreg::TimeProgram {
                    collecting: true,
                    texts: Some(Vec::new()),
                    ..Default::default()
                });
            }
            Command::ClearTimeProgram => self.time_program = None,
            Command::ModelProgram(parameters) => self.begin_model_program(parameters),
            Command::Derivatives => self.begin_derivatives()?,
            Command::ConstrainedFunctions => self.begin_constraints()?,
            Command::ClearModelPrograms => self.model_program = None,
            Command::MultipleImputation(imputation) => {
                self.imputed.clear();
                let split = self.active()?.split_file().cloned();
                let tables = self.procedure(command)?;
                self.write_imputations(imputation, split)?;
                return Ok(tables);
            }
            Command::Homals(_)
            | Command::Princals(_)
            | Command::Overals(_)
            | Command::Anacor(_) => {
                let tables = self.procedure(command);
                if let Some(out) = self.replacement.take() {
                    self.dataset = Some(out);
                }
                return tables;
            }
            Command::Proximities(proximities) => {
                let split = self.active()?.split_file().cloned();
                self.matrix_parts = (split, Vec::new());
                let tables = self.procedure(command)?;
                self.proximities_out(proximities)?;
                return Ok(tables);
            }
            Command::Execute => {
                self.begin_pass()?;
                let before = self.dataset.clone();
                self.end_pass(before.as_ref());
            }
            Command::Recode(groups) => {
                let inputs = groups
                    .iter()
                    .flat_map(|g| &g.mappings)
                    .flat_map(|m| &m.inputs);
                self.warn_reversed(inputs);
                self.all_or_nothing(|engine| engine.recode(groups))?
            }
            Command::Count(counts) => {
                let inputs = counts.iter().flat_map(|c| &c.criteria).flat_map(|(_, i)| i);
                self.warn_reversed(inputs);
                self.all_or_nothing(|engine| engine.count(counts))?
            }
            Command::SortCases {
                keys,
                outfile,
                unused_index_options,
            } => {
                self.not_temporary("SORT CASES")?;
                self.begin_pass()?;
                let was_split = self.active()?.split_file().is_some();
                let sort = |engine: &mut Self| -> Result<(), Error> {
                    engine.sort_cases(keys)?;
                    if was_split {
                        engine.active_mut()?.set_split_file(None)?;
                    }
                    Ok(())
                };
                let written = if let Some(outfile) = outfile
                    && !self.dry_run
                {
                    let path = self.data_output_path(outfile)?;
                    let mut warning = None;
                    self.all_or_nothing(|engine| {
                        sort(engine)?;
                        warning = engine
                            .active()?
                            .write_sav_atomically_with_warning(&path, None, None)?;
                        Ok(())
                    })?;
                    Some((path, warning))
                } else {
                    sort(self)?;
                    None
                };
                self.ts_use = None;
                if was_split {
                    self.warn("SORT CASES turns SPLIT FILE off; give SPLIT FILE again to split");
                }
                if !unused_index_options.is_empty() {
                    let options = unused_index_options.join(" and ");
                    self.warn(format!(
                        "SORT CASES writes the file without an index and ignores {options}"
                    ));
                }
                if let Some((path, warning)) = written {
                    self.warn_sav(&path, warning);
                    self.record_data_file(&path);
                }
            }
            Command::RenameVariables(groups) => {
                self.all_or_nothing(|engine| engine.rename_variables(groups))?
            }
            Command::DeleteVariables(vars) => {
                let names = self.expand(vars)?;
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                self.active_mut()?.delete_variables(&names)?;
            }
            Command::Weight(variable) => {
                no_scratch(variable, "WEIGHT")?;
                self.active_mut()?
                    .set_weight_variable(variable.as_deref())?;
            }
            Command::Compute { target, expr } => self.assign(target, expr, None)?,
            Command::If {
                condition,
                target,
                expr,
            } => self.assign(target, expr, Some(condition))?,
            Command::SelectIf(condition) => self.select_if(condition)?,
            Command::String(groups) => {
                self.declare(groups.iter().map(|(names, f)| (&names[..], Some(f))))?
            }
            Command::Numeric(groups) => {
                self.declare(groups.iter().map(|(names, f)| (&names[..], f.as_ref())))?
            }
            Command::DoIf(condition) => self.do_if(condition)?,
            Command::ElseIf(condition) => self.next_branch(Some(condition))?,
            Command::Else => self.next_branch(None)?,
            Command::EndIf => self.end_if()?,
            Command::Mrsets(subcommands) => return self.mrsets(subcommands),
            Command::Csplan(command) => return self.csplan(command),
            Command::AddFiles(merge) => {
                self.not_temporary("ADD FILES")?;
                self.begin_pass()?;
                return self.merge_files(merge, true);
            }
            Command::MatchFiles(merge) => {
                self.not_temporary("MATCH FILES")?;
                self.begin_pass()?;
                return self.merge_files(merge, false);
            }
            Command::StarJoin(join) => {
                self.not_temporary("STAR JOIN")?;
                self.begin_pass()?;
                self.star_join(join)?
            }
            Command::Update(merge) => {
                if merge.inputs.iter().any(|i| i.file.is_none()) {
                    self.not_temporary("UPDATE with FILE=*")?;
                }
                self.begin_pass()?;
                self.temporary = None;
                return self.update_files(merge);
            }
            Command::SortVariables { key, descending } => self.sort_variables(key, *descending)?,
            Command::Flip(flip) => return self.flip(flip),
            Command::VarsToCases(command) => self.vars_to_cases(command)?,
            Command::CasesToVars(command) => self.cases_to_vars(command)?,
            Command::KeyedDataList(command) => self.keyed_data_list(command)?,
            Command::DataList(list) if self.input.is_some() => self.program_data_list(list)?,
            Command::DataList(list) => {
                self.leave.clear();
                self.park_active();
                self.scratch_assigned.clear();
                self.temporary = None;
                self.case_limit = None;
                self.data_list(list)?
            }
            Command::MatrixData(_) if self.input.is_some() => {
                return Err(Error(
                    "MATRIX DATA defines a dataset of its own and cannot stand inside an input \
                     program"
                        .into(),
                ));
            }
            Command::MatrixData(matrix) => {
                self.leave.clear();
                self.park_active();
                self.scratch_assigned.clear();
                self.temporary = None;
                self.case_limit = None;
                match &matrix.file {
                    None => self.pending_data = Some(data_list::Pending::Matrix(matrix.clone())),
                    Some(file) => {
                        let records = self.file_records(file, None)?;
                        self.read_matrix(matrix, records)?;
                    }
                }
            }
            Command::BeginData(lines) => return self.begin_data(lines),
            Command::BeginChart(lines) => {
                let chart = chart_input::read(lines).map_err(Error)?;
                self.charts.push(chart);
            }
            Command::Output(output) => return self.output_command(output),
            Command::Oms(spec) => return self.oms(spec),
            Command::Omsend(end) => return self.omsend(end),
            Command::Omsinfo => return Ok(self.omsinfo()),
            Command::Omslog(log) => return self.omslog(log),
            Command::Finish => {}
            Command::EndCase => self.end_case()?,
            Command::EndFile => self.end_file()?,
            Command::Reread { file, column } => self.reread(file.as_deref(), column.as_ref())?,
            Command::RepeatingData(repeating) => self.repeating_data(repeating)?,
            Command::Leave(items) => self.leave(items)?,
            Command::InputProgram
            | Command::EndInputProgram
            | Command::FileType(_)
            | Command::RecordType(_)
            | Command::EndFileType => {
                return Err(Error(
                    "this command belongs to an INPUT PROGRAM or FILE TYPE block of its own".into(),
                ));
            }
            Command::SplitFile(split) => {
                let split = match split {
                    Some(split) => {
                        let variables = self.expand(&split.variables)?;
                        no_scratch(&variables, "SPLIT FILE")?;
                        if variables.len() > 8 {
                            return Err(Error("SPLIT FILE takes at most eight variables".into()));
                        }
                        Some(statscraft_data::SplitFile {
                            variables,
                            layered: !split.separate,
                        })
                    }
                    None => None,
                };
                self.active_mut()?.set_split_file(split)?;
            }
            Command::Filter { variable, bare } => {
                if *bare {
                    self.warn("FILTER without BY or OFF turns the filter off");
                }
                no_scratch(variable, "FILTER")?;
                self.active_mut()?
                    .set_filter_variable(variable.as_deref())?;
                // FILTER and USE exclude each other
                self.ts_use = None;
            }
            Command::Temporary => {
                self.drop_scratch()?;
                self.temporary()
            }
            Command::NOfCases(n) => {
                let n = usize::try_from(*n).unwrap_or(usize::MAX);
                self.case_limit = Some(self.case_limit.map_or(n, |limit| limit.min(n)));
            }
            Command::Sample(sample) => self.sample(sample)?,
            Command::Bootstrap(spec) => self.bootstrap = Some(spec.clone()),
            Command::DoRepeat(repeat) => return self.do_repeat(repeat),
            Command::Matrix(program) => return self.matrix(program),
            Command::Loop(_) => unreachable!("collect_loop takes LOOP"),
            Command::EndLoop(_) => return Err(Error("END LOOP without LOOP".into())),
            Command::Break => self.break_loop()?,
            Command::Vector(specs) => self.vector(specs)?,
            Command::Autorecode(command) => {
                self.begin_pass()?;
                let before = self.dataset.clone();
                let tables = self.autorecode(command);
                self.end_pass(before.as_ref());
                return tables;
            }
            Command::VectorAssign {
                condition,
                vector,
                index,
                expr,
            } => self.vector_assign(condition.as_ref(), vector, index, expr)?,
            _ => return self.execute_session(command),
        }
        Ok(Vec::new())
    }

    /// The procedures, on the dataset as it is now.
    fn run_procedure(&mut self, command: &Command) -> Result<Vec<Table>, Error> {
        if let Some(spec) = self.bootstrap_run.take() {
            let tables = self.bootstrapped(command, &spec);
            self.bootstrap_run = Some(spec);
            return tables;
        }
        let mut tables = match command {
            Command::Frequencies(command) => self.frequencies(command),
            Command::Ctables(command) => {
                if !command.ignored.is_empty() {
                    let (list, verb) = match command.ignored.len() {
                        1 => (command.ignored[0].clone(), "does"),
                        _ => (command.ignored.join(", "), "do"),
                    };
                    self.warn(format!(
                        "CTABLES /FORMAT: {list} {verb} not change the output; columns are as wide as their contents"
                    ));
                }
                self.ctables(command)
            }
            Command::Descriptives(command) => self.descriptives(command),
            Command::Crosstabs(command) => self.crosstabs(command),
            Command::MultResponse(command) => self.mult_response(command),
            Command::Means(command) => self.means(command),
            Command::TTest(command) => self.t_test(command),
            Command::Oneway(command) => self.oneway(command),
            Command::Correlations(command) => self.correlations(command),
            Command::NonparCorr(command) => self.nonpar_corr(command),
            Command::NparTests(command) => self.npar_tests(command),
            Command::Nptests(command) => self.nptests(command),
            Command::PartialCorr(command) => self.partial_corr(command),
            Command::Examine(command) => self.examine(command),
            Command::Regression(command) => self.regression(command),
            Command::Reliability(command) => self.reliability(command),
            Command::WeightedKappa(command) => self.weighted_kappa(command),
            Command::FleissKappa(command) => self.fleiss_kappa(command),
            Command::RatioStatistics(command) => self.ratio_statistics(command),
            Command::Proportions(command) => self.proportions(command),
            Command::Bayes(command) => self.bayes(command),
            Command::Factor(command) => self.factor(command),
            Command::QuickCluster(command) => self.quick_cluster(command),
            Command::Twostep(command) => self.twostep(command),
            Command::Knn(command) => self.knn(command),
            Command::Detectanomaly(command) => self.detectanomaly(command),
            Command::OptimalBinning(command) => self.optimal_binning(command),
            Command::Naivebayes(command) => self.naivebayes(command),
            Command::Aim(command) => self.aim(command),
            Command::Selectpred(command) => self.selectpred(command),
            Command::ResponseRate(command) => self.response_rate(command),
            Command::Simplan(command) => self.simplan(command),
            Command::Adp(command) => self.adp(command),
            Command::Logistic(command) => self.logistic(command),
            Command::Coxreg(command) => self.coxreg(command),
            Command::Nomreg(command) => self.nomreg(command),
            Command::Neural(command) => self.neural(command),
            Command::Mva(command) => self.mva(command),
            Command::Hiloglinear(command) => self.hiloglinear(command),
            Command::Loglinear(command) => self.loglinear(command),
            Command::Manova(command) => self.manova(command),
            Command::Genlog(command) => self.genlog(command),
            Command::Probit(command) => self.probit(command),
            Command::Curvefit(command) => self.curvefit(command),
            Command::Wls(command) => self.wls(command),
            Command::Nlr(command) => self.nlr(command),
            Command::Cnlr(command) => self.cnlr(command),
            Command::Correlogram(command) => self.correlogram(command),
            Command::Season(command) => self.season(command),
            Command::Verify(series) => self.verify(series.as_deref()),
            Command::Exsmooth(command) => self.exsmooth(command),
            Command::Arima(command) => self.arima(command),
            Command::Areg(command) => self.areg(command),
            Command::TwoStage(command) => self.two_stage(command),
            Command::Spectra(command) => self.spectra(command),
            Command::Tsmodel(command) => self.tsmodel(command),
            Command::Tsapply(command) => self.tsapply(command),
            Command::SeriesPlot(command) => self.series_plot(command),
            Command::MultipleImputation(command) => self.multiple_imputation(command),
            Command::Plum(command) => self.plum(command),
            Command::QuantileRegression(command) => self.quantile_regression(command),
            Command::Pls(command) => self.pls(command),
            Command::Correspondence(command) => self.correspondence(command),
            Command::MultipleCorrespondence(command) => self.multiple_correspondence(command),
            Command::Catpca(command) => self.catpca(command),
            Command::Catreg(command) => self.catreg(command),
            Command::Homals(command) => self.homals(command),
            Command::Princals(command) => self.princals(command),
            Command::Anacor(command) => self.anacor(command),
            Command::Overals(command) => self.overals(command),
            Command::Genlin(command) => self.genlin(command),
            Command::Pplot(command) => self.pplot(command),
            Command::Fit(command) => self.fit(command),
            Command::Roc(command) => self.roc(command),
            Command::RocAnalysis(command) => self.roc_analysis(command),
            Command::Spchart(command) => self.spchart(command),
            Command::Km(command) => self.km(command),
            Command::Survival(command) => self.life_tables(command),
            Command::Glm(command) => self.glm(command),
            Command::Mixed(command) => self.mixed_model(command),
            Command::Varcomp(command) => self.varcomp(command),
            Command::GenLinMixed(command) => self.genlinmixed(command),
            Command::Csdescriptives(command) => self.csdescriptives(command),
            Command::Csselect(command) => self.csselect(command),
            Command::Cstabulate(command) => self.cstabulate(command),
            Command::CsModel(command) => self.cs_model(command),
            Command::CsCox(command) => self.cs_cox(command),
            Command::Cluster(command) => self.cluster(command),
            Command::Proximities(command) => self.proximities(command),
            Command::Proxscal(command) => self.proxscal(command),
            Command::Prefscal(command) => self.prefscal(command),
            Command::Alscal(command) => self.alscal(command),
            Command::Discriminant(command) => self.discriminant(command),
            Command::Anova(command) => self.anova(command),
            Command::Tree(command) => self.tree(command),
            Command::Graph(command) => self.graph(command),
            Command::Ggraph(command) => self.ggraph(command),
            Command::Igraph(command) => self.igraph(command),
            Command::Xgraph(command) => self.xgraph(command),
            Command::Report(command) => self.report(command),
            Command::Summarize(command) => self.summarize(command),
            Command::OlapCubes(command) => self.olap_cubes(command),
            Command::Validatedata(command) => self.validatedata(command),
            Command::Rank(command) => self.rank(command),
            Command::Aggregate(command) => self.aggregate(command).map(|()| Vec::new()),
            Command::List(list) => self.list(list),
            Command::Plancards(command) => self.plan_list(command),
            Command::Conjoint(command) => self.conjoint_group(command),
            _ => unreachable!("only procedures come here"),
        }?;
        for format in tables.iter_mut().flat_map(|t| &mut t.formats).flatten() {
            *format = self.currency_format(format);
        }
        Ok(tables)
    }

    /// A procedure that saves variables under TSET NEWVAR: under CURRENT the variables of the
    /// names it will use are dropped first; all comes back when it fails.
    fn with_current_names(&mut self, command: &Command) -> Result<Vec<Table>, Error> {
        self.begin_pass()?;
        let names = self.current_names(command)?;
        let before = self.dataset.clone();
        let temporary = self.in_temporary();
        self.replace_current(&names)?;
        let result = self
            .extend_for_predict(command)
            .and_then(|()| self.procedure(command));
        self.ts_added = 0;
        // after TEMPORARY the procedure already went back to the dataset before it
        if result.is_err() && !temporary {
            self.dataset = before;
        }
        result
    }

    fn not_temporary(&self, command: &str) -> Result<(), Error> {
        if self.in_temporary() {
            return Err(Error(format!(
                "{command} cannot follow TEMPORARY: run a procedure or EXECUTE first"
            )));
        }
        Ok(())
    }
}

/// The variables `command` names, in dictionary order: each quoted name in its description that
/// is a variable of `data`, every variable from one end of `a TO b` to the other, all of them
/// after ALL, and the weight variable. A word that only looks like a name (a title, another
/// keyword ALL) adds variables, never leaves one out.
fn named_variables(command: &Command, data: &Dataset) -> Vec<usize> {
    let text = format!("{command:?}");
    let mut named = vec![false; data.variable_count()];
    let whole_word = |at: usize, len: usize| {
        let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        !part(text[..at].chars().next_back()) && !part(text[at + len..].chars().next())
    };
    if text
        .match_indices("All")
        .any(|(at, word)| whole_word(at, word.len()))
    {
        named.fill(true);
    }
    let mut range_start: Option<usize> = None;
    let mut chars = text.char_indices();
    while let Some((at, c)) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut word = String::new();
        while let Some((_, c)) = chars.next() {
            match c {
                '\\' => word.extend(chars.next().map(|(_, c)| c)),
                '"' => break,
                _ => word.push(c),
            }
        }
        let index = data.variable_index(&word);
        if let Some(index) = index {
            named[index] = true;
        }
        // `Range("a", "b")`: the first name opens the range, the next one closes it
        if let (Some(first), Some(last)) = (range_start.take(), index) {
            for flag in named.iter_mut().take(last + 1).skip(first) {
                *flag = true;
            }
        } else if text[..at].ends_with("Range(") {
            range_start = index;
        }
    }
    if let Some(index) = data.weight_variable().and_then(|w| data.variable_index(w)) {
        named[index] = true;
    }
    (0..named.len()).filter(|&i| named[i]).collect()
}

/// Scratch variables have no dictionary entries of their own and no part in procedures.
fn no_scratch<'a>(names: impl IntoIterator<Item = &'a String>, command: &str) -> Result<(), Error> {
    match names.into_iter().find(|n| rows::is_scratch(n)) {
        Some(name) => Err(Error(format!(
            "{command} cannot name the scratch variable {name}"
        ))),
        None => Ok(()),
    }
}

fn value(v: &syntax::Value) -> Value {
    match v {
        syntax::Value::Number(n) => Value::Number(*n),
        syntax::Value::String(s) => Value::String(s.clone()),
    }
}

fn missing(
    values: &[syntax::MissingValue],
    read: impl Fn(&syntax::Value) -> Result<Value, Error>,
) -> Result<MissingValues, Error> {
    let bound = |b: &Bound| match b {
        Bound::Lowest => f64::MIN,
        Bound::Highest => f64::MAX,
        Bound::Number(n) => *n,
    };
    let (mut numbers, mut strings, mut range) = (Vec::new(), Vec::new(), None);
    let read_end = |value: &Option<syntax::Value>, default| match value {
        None => Ok(default),
        Some(value) => match read(value)? {
            Value::Number(number) => Ok(number),
            Value::String(_) => Err(Error(
                "quoted range ends require a date or time variable".into(),
            )),
        },
    };
    for v in values {
        match v {
            syntax::MissingValue::Value(value) => match read(value)? {
                Value::Number(number) => numbers.push(number),
                Value::String(text) => strings.push(text),
            },
            syntax::MissingValue::Range(low, high) => range = Some((bound(low), bound(high))),
            syntax::MissingValue::QuotedRange(low, high) => {
                range = Some((read_end(low, f64::MIN)?, read_end(high, f64::MAX)?));
            }
        }
    }
    Ok(match (range, numbers.as_slice(), strings.is_empty()) {
        (None, [], true) => MissingValues::None,
        (None, _, true) => MissingValues::Numbers(numbers),
        (None, [], false) => MissingValues::Strings(strings),
        (Some((low, high)), extra, true) if extra.len() <= 1 => MissingValues::Range {
            low,
            high,
            extra: extra.first().copied(),
        },
        _ => return Err(Error("unsupported combination of missing values".into())),
    })
}
