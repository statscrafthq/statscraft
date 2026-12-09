//! CTABLES: custom tables of counts, percentages and statistics.
//!
//! An axis expression is first multiplied out into terms: `(a + b) > c` becomes the stacked
//! terms `a > c` and `b > c`. Every pair of a row term and a column term is a section of the
//! table; its cells are the combinations of the categories of its categorical variables. A
//! case belongs to a section when every categorical variable of the section has one of its
//! categories, and it adds to every cell it falls in, total categories included. A multiple
//! response set can give a case several categories or none (see `mrsets`).
//!
//! A case whose value of a categorical variable is missing (system-missing, or user-missing and
//! not shown) still counts in TOTALN and the .TOTALN percentages: in the totals of that
//! variable and in every area the variable does not decide. A case whose valid value is left
//! out by an explicit category list is not in the table at all.
//!
//! Layers, the third axis after a second BY, are a dimension of the sections like the rows and
//! the columns. Our result table has two dimensions, so every layer entry (a combination of the
//! categories of a layer term, and a summary with SLABELS POSITION=LAYER) becomes a table of its
//! own whose title names the layer, followed by its tests; the manual's pivot table shows one
//! layer at a time in the same way. A layer variable decides every percentage area except the
//! table's, so TABLEPCT spans all layers and LAYERPCT is the table percentage of one layer.

mod interval;
mod mrsets;
mod pcompute;
pub(crate) mod sigtest;

use crate::format::{Stat, format_value, statistic_format};
use crate::shown::{Show, Shown};
use crate::{Cell, CellStat, CellStats, Engine, Error, Table};
use statscraft_data::{Dataset, Measure, Value as DataValue, Values, Variable};
use statscraft_syntax::{
    AxisExpr, AxisVariable, Bound, Categories, CategoryItem, CategoryOrder, Ctables, CtablesTable,
    EmptyCells, Estimate, LabelsMoved, PercentBase, PercentOf, Statistic, Summary, SummaryFunction,
    Value as SyntaxValue, VlabelsDisplay,
};
use std::collections::{HashMap, HashSet};

/// A map with a fast hash for the cell keys, small vectors of category numbers that are added
/// to once or more per case. The standard hash resists keys chosen to collide, which these
/// keys cannot be, and costs most of the time of a large table.
pub(crate) type FastMap<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<FastHash>>;

/// A multiply-and-rotate word hash.
#[derive(Default)]
pub(crate) struct FastHash(u64);

impl FastHash {
    fn add(&mut self, word: u64) {
        self.0 = self
            .0
            .wrapping_add(word)
            .wrapping_mul(0xf135_7aea_2e62_a9c5);
    }
}

impl std::hash::Hasher for FastHash {
    fn finish(&self) -> u64 {
        // the multiplication leaves the low bits weakest; the table picks buckets with them
        self.0.rotate_left(26)
    }

    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        words.iter().for_each(|w| self.add(u64::from_le_bytes(*w)));
        rest.iter().for_each(|b| self.add(u64::from(*b)));
    }

    fn write_u64(&mut self, n: u64) {
        self.add(n);
    }

    fn write_usize(&mut self, n: usize) {
        self.add(n as u64);
    }
}

/// A category value: a number or a right-trimmed string.
#[derive(Clone, Debug, PartialEq)]
enum Key {
    Number(f64),
    Text(String),
}

impl Key {
    fn compare(&self, other: &Key) -> std::cmp::Ordering {
        match (self, other) {
            (Key::Number(a), Key::Number(b)) => a.total_cmp(b),
            (Key::Text(a), Key::Text(b)) => a.cmp(b),
            (Key::Number(_), Key::Text(_)) => std::cmp::Ordering::Less,
            (Key::Text(_), Key::Number(_)) => std::cmp::Ordering::Greater,
        }
    }

    fn of(value: &DataValue) -> Key {
        match value {
            DataValue::Number(n) => Key::Number(*n),
            DataValue::String(s) => Key::Text(s.trim_end().to_string()),
        }
    }
}

#[derive(Default)]
struct Category {
    /// None for the total, a subtotal and a computed category.
    key: Option<Key>,
    label: String,
    /// A user-missing value, listed because of MISSING=INCLUDE or an explicit list.
    missing: bool,
    /// A category computed by /PCOMPUTE.
    computed: Option<pcompute::Computed>,
    /// Not shown: a source of a computed category with HIDESOURCECATS=YES, or a category that
    /// an HSUBTOTAL sums.
    hidden: bool,
    /// A subtotal of the categories before it (after it with POSITION=BEFORE).
    subtotal: Option<Subtotal>,
    /// The position of the subtotal that sums this category.
    within: Option<usize>,
    /// Put in the list by OTHERNM.
    other: bool,
}

#[derive(Clone, Copy, Debug)]
struct Subtotal {
    /// HSUBTOTAL: the categories it sums are hidden.
    hides: bool,
}

/// The categories of one categorical variable, in display order.
#[derive(Default)]
struct CategoryList {
    categories: Vec<Category>,
    numbers: HashMap<u64, usize>,
    texts: HashMap<String, usize>,
    /// The explicit list has MISSING and OTHERNM, which computed categories may name.
    listed_missing: bool,
    listed_other: bool,
}

impl CategoryList {
    fn find(&self, variable: &Variable, case: usize) -> Option<usize> {
        match variable.values() {
            Values::Numeric(values) => {
                let v = values.get(case)?;
                self.numbers.get(&(v + 0.0).to_bits()).copied()
            }
            Values::String(values) => self.texts.get(values.get(case)).copied(),
        }
    }

    fn total(&self) -> Option<usize> {
        self.categories
            .iter()
            .position(|c| c.key.is_none() && c.computed.is_none() && c.subtotal.is_none())
    }

    /// The categories a case in category `c` adds to: `c` itself and the subtotal that sums it.
    fn with_subtotal(&self, c: usize) -> impl Iterator<Item = usize> {
        std::iter::once(c).chain(self.categories[c].within)
    }

    /// Whether a case in category `c` counts in the cell of category `target`.
    fn covers(&self, target: usize, c: usize) -> bool {
        target == c || self.categories[c].within == Some(target)
    }
}

/// One variable of a term, resolved against the dictionary.
struct TermVar<'a> {
    /// For a multiple response set its first variable.
    variable: Variable<'a>,
    syntax: &'a AxisVariable,
    scale: bool,
    /// The header label, None for VLABELS DISPLAY=NONE.
    label: Option<String>,
    set: Option<mrsets::Set<'a>>,
}

impl TermVar<'_> {
    /// The variable or set name.
    fn name(&self) -> &str {
        self.set
            .as_ref()
            .map_or(self.variable.name(), |set| set.name)
    }

    /// The name that identifies the variable or set in a table.
    fn key(&self) -> String {
        self.name().to_lowercase()
    }
}

type Term<'a> = Vec<TermVar<'a>>;

/// A summary as it is listed in the table: function, percentile and label. Summaries of
/// stacked terms that agree on these share a row or column.
#[derive(Clone, PartialEq)]
struct Slot {
    function: SummaryFunction,
    percentile: Option<f64>,
    label: String,
}

fn expand(expr: &AxisExpr) -> Vec<Vec<&AxisVariable>> {
    match expr {
        AxisExpr::Variable(v) => vec![vec![v]],
        AxisExpr::Stack(a, b) => {
            let mut terms = expand(a);
            terms.extend(expand(b));
            terms
        }
        AxisExpr::Nest(a, b) => {
            let inner = expand(b);
            let mut terms = Vec::new();
            for outer in expand(a) {
                for tail in &inner {
                    terms.push(outer.iter().chain(tail).copied().collect());
                }
            }
            terms
        }
    }
}

fn percent_label(base: PercentBase, of: PercentOf) -> String {
    let base = match base {
        PercentBase::Row => "Row",
        PercentBase::Column => "Column",
        PercentBase::Table => "Table",
        PercentBase::Subtable => "Subtable",
        PercentBase::Layer => "Layer",
        PercentBase::LayerRow => "Layer Row",
        PercentBase::LayerColumn => "Layer Column",
    };
    match of {
        PercentOf::Count => format!("{base} %"),
        PercentOf::Validn => format!("{base} Valid N %"),
        PercentOf::Totaln => format!("{base} Total N %"),
        PercentOf::Sum => format!("{base} Sum %"),
        PercentOf::Responses => format!("{base} Responses %"),
        PercentOf::ResponsesCount => format!("{base} Responses % (Base: Count)"),
        PercentOf::CountResponses => format!("{base} Count % (Base: Responses)"),
    }
}

fn default_label(function: SummaryFunction, percentile: Option<f64>) -> String {
    let label = match function.statistic {
        Statistic::Count => "Count".into(),
        Statistic::Percent(base, of) => percent_label(base, of),
        Statistic::Mean => "Mean".into(),
        Statistic::Median => "Median".into(),
        Statistic::Mode => "Mode".into(),
        Statistic::Minimum => "Minimum".into(),
        Statistic::Maximum => "Maximum".into(),
        Statistic::Range => "Range".into(),
        Statistic::Sum => "Sum".into(),
        Statistic::Stddev => "Std Deviation".into(),
        Statistic::Variance => "Variance".into(),
        Statistic::Semean => "Std Error of Mean".into(),
        Statistic::Ptile => format!("Percentile {}", percentile.unwrap_or(50.0)),
        Statistic::Validn => "Valid N".into(),
        Statistic::Totaln => "Total N".into(),
        Statistic::Missing => "Missing".into(),
        Statistic::Responses => "Responses".into(),
        Statistic::Ecount => "Adjusted Count".into(),
        Statistic::Evalidn => "Adjusted Valid N".into(),
        Statistic::Etotaln => "Adjusted Total N".into(),
    };
    let label = match function.estimate {
        Estimate::Value => label,
        Estimate::Lower => format!("{label} Lower CL"),
        Estimate::Upper => format!("{label} Upper CL"),
        Estimate::StdError => format!("{label} Standard Error"),
    };
    if function.unweighted {
        format!("Unweighted {label}")
    } else {
        label
    }
}

/// Functions that need the values of a scale variable.
fn scale_only(function: SummaryFunction) -> bool {
    !matches!(
        function.statistic,
        Statistic::Count
            | Statistic::Ecount
            | Statistic::Percent(_, PercentOf::Count | PercentOf::Validn | PercentOf::Totaln)
    )
}

fn default_format(summary: &Summary, variable: &Variable) -> String {
    if let Some(f) = &summary.format {
        return f.clone();
    }
    match summary.function.statistic {
        Statistic::Count
        | Statistic::Validn
        | Statistic::Totaln
        | Statistic::Responses
        | Statistic::Ecount
        | Statistic::Evalidn
        | Statistic::Etotaln => "F40.0".into(),
        Statistic::Percent(..) => "PCT40.1".into(),
        statistic => {
            let stat = match (statistic, summary.function.estimate) {
                (_, Estimate::StdError)
                | (Statistic::Stddev | Statistic::Semean | Statistic::Range, _) => Stat::Spread,
                (Statistic::Sum, _) => Stat::Sum,
                (Statistic::Variance | Statistic::Missing, _) => Stat::Other,
                _ => Stat::Value,
            };
            statistic_format(variable.format(), stat)
        }
    }
}

fn slot(summary: &Summary) -> Slot {
    Slot {
        function: summary.function,
        percentile: summary.percentile,
        label: summary
            .label
            .clone()
            .unwrap_or_else(|| default_label(summary.function, summary.percentile)),
    }
}

/// What a cell or a percentage area has gathered. `values` holds the valid (value, weight)
/// pairs of the summary variable when it is a scale variable.
#[derive(Default)]
struct Tally {
    cases: f64,
    count: f64,
    valid_cases: f64,
    valid: f64,
    sum: f64,
    unweighted_sum: f64,
    values: Vec<(f64, f64)>,
    responses: f64,
    unweighted_responses: f64,
    /// Cases without a response in a multiple response set: they count in TOTALN only.
    total_only: f64,
    total_only_cases: f64,
    /// The sums of the squared weights of `count`, `valid` and `total_only`, for the effective
    /// base: (sum of weights)^2 / (sum of squared weights).
    squares: f64,
    valid_squares: f64,
    total_only_squares: f64,
}

/// Cases that add to a tally alike: how many there are, and their summed weights and squared
/// weights.
#[derive(Clone, Copy)]
struct Mass {
    cases: f64,
    weight: f64,
    squares: f64,
}

impl Mass {
    fn one(weight: f64) -> Self {
        Mass {
            cases: 1.0,
            weight,
            squares: weight * weight,
        }
    }

    fn add(&mut self, weight: f64) {
        self.cases += 1.0;
        self.weight += weight;
        self.squares += weight * weight;
    }
}

impl Tally {
    fn add(&mut self, mass: Mass, valid: bool, value: Option<f64>, keep_values: bool) {
        self.cases += mass.cases;
        self.count += mass.weight;
        self.squares += mass.squares;
        if valid {
            self.valid_cases += mass.cases;
            self.valid += mass.weight;
            self.valid_squares += mass.squares;
        }
        if let Some(x) = value {
            self.sum += mass.weight * x;
            self.unweighted_sum += mass.cases * x;
            if keep_values {
                self.values.push((x, mass.weight));
            }
        }
    }

    /// The numerator or denominator of a percentage.
    fn base(&self, of: PercentOf, unweighted: bool) -> f64 {
        match (of, unweighted) {
            (PercentOf::Count, false) => self.count,
            (PercentOf::Count, true) => self.cases,
            (PercentOf::Totaln, false) => self.count + self.total_only,
            (PercentOf::Totaln, true) => self.cases + self.total_only_cases,
            (PercentOf::Validn, false) => self.valid,
            (PercentOf::Validn, true) => self.valid_cases,
            (PercentOf::Sum, false) => self.sum,
            (PercentOf::Sum, true) => self.unweighted_sum,
            (PercentOf::Responses, false) => self.responses,
            (PercentOf::Responses, true) => self.unweighted_responses,
            (PercentOf::ResponsesCount | PercentOf::CountResponses, _) => {
                unreachable!("mrsets::parts splits these")
            }
        }
    }
}

/// Sorted distinct values with their summed weights, leaving out values that weigh nothing.
fn distinct(values: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut cells: Vec<(f64, f64)> = values.iter().copied().filter(|(_, w)| *w > 0.0).collect();
    cells.sort_by(|a, b| a.0.total_cmp(&b.0));
    cells.dedup_by(|next, kept| {
        let same = next.0 == kept.0;
        if same {
            kept.1 += next.1;
        }
        same
    });
    cells
}

/// The percentile by the averaged empirical distribution: the first value whose cumulated
/// weight passes W * p / 100, or the mean of two neighbouring values when the cumulated weight
/// below the second one equals W * p / 100 exactly. With weight 1 for every case the median is
/// the middle value or the mean of the two middle values.
fn percentile(values: &[(f64, f64)], p: f64) -> Option<f64> {
    let cells = distinct(values);
    let total: f64 = cells.iter().map(|(_, w)| w).sum();
    let target = total * p / 100.0;
    // cumulated weights carry rounding error, so "equal" allows for it
    let slack = total * 1e-12;
    let mut below = 0.0;
    let mut previous: Option<f64> = None;
    for &(value, weight) in &cells {
        if target + slack < below + weight {
            return Some(match previous {
                Some(previous) if (target - below).abs() <= slack => (previous + value) / 2.0,
                _ => value,
            });
        }
        below += weight;
        previous = Some(value);
    }
    previous
}

/// The effective base of a sum of weights and the sum of their squares; 0 without weight.
fn effective_base(weights: f64, squares: f64) -> f64 {
    if squares > 0.0 {
        weights * weights / squares
    } else {
        0.0
    }
}

/// The value of a summary in a cell. `effective`: the weights are effective base weights
/// (/WEIGHT), which the E functions and SEMEAN take into account.
fn statistic(summary: &Summary, tally: &Tally, effective: bool) -> Option<f64> {
    let unweighted = summary.function.unweighted;
    let values: Vec<(f64, f64)> = tally
        .values
        .iter()
        .map(|&(x, w)| (x, if unweighted { 1.0 } else { w }))
        .collect();
    // The mean is updated case by case, as the reference program does: the last digit of a
    // mean that sits on a rounding half depends on it.
    let (mut total, mut running, mut squares) = (0.0, 0.0, 0.0);
    for &(x, w) in values.iter().filter(|(_, w)| *w > 0.0) {
        total += w;
        let delta = x - running;
        running += delta * (w / total);
        squares += w * delta * (x - running);
    }
    let mean = (total > 0.0).then_some(running);
    let variance = || (total > 1.0).then(|| squares / (total - 1.0));
    let counted = || values.iter().filter(|(_, w)| *w > 0.0).map(|(x, _)| *x);
    let count = tally.base(PercentOf::Count, unweighted);
    let valid = tally.base(PercentOf::Validn, unweighted);
    let result = match summary.function.statistic {
        Statistic::Count => Some(count),
        Statistic::Totaln => Some(tally.base(PercentOf::Totaln, unweighted)),
        Statistic::Responses => Some(tally.base(PercentOf::Responses, unweighted)),
        Statistic::Validn => Some(valid),
        Statistic::Missing => Some(count - valid),
        Statistic::Mean => mean,
        Statistic::Sum => (!values.is_empty()).then(|| values.iter().map(|(x, w)| x * w).sum()),
        Statistic::Minimum => counted().reduce(f64::min),
        Statistic::Maximum => counted().reduce(f64::max),
        Statistic::Range => Some(counted().reduce(f64::max)? - counted().reduce(f64::min)?),
        Statistic::Variance => variance(),
        Statistic::Stddev => variance().map(f64::sqrt),
        // with effective base weights: the variance adjusted to the effective base e, over e
        Statistic::Semean if effective && !unweighted => {
            let q: f64 = values.iter().map(|(_, w)| w * w).sum();
            let e = effective_base(total, q);
            (e > 1.0).then(|| (squares / (total - total / e) / e).sqrt())
        }
        // a standard error: the cell's weight rounded to a whole number, as MEAN.SE does
        Statistic::Semean => variance().map(|v| (v / total.round()).sqrt()),
        // without effective base weights the E functions are the plain ones
        Statistic::Ecount if effective => Some(effective_base(tally.count, tally.squares)),
        Statistic::Evalidn if effective => Some(effective_base(tally.valid, tally.valid_squares)),
        Statistic::Etotaln if effective => Some(effective_base(
            tally.count + tally.total_only,
            tally.squares + tally.total_only_squares,
        )),
        Statistic::Ecount => Some(count),
        Statistic::Evalidn => Some(valid),
        Statistic::Etotaln => Some(tally.base(PercentOf::Totaln, unweighted)),
        Statistic::Median => percentile(&values, 50.0),
        Statistic::Ptile => percentile(&values, summary.percentile.unwrap_or(50.0)),
        Statistic::Mode => {
            let cells = distinct(&values);
            let most = cells.iter().map(|(_, w)| *w).fold(0.0, f64::max);
            cells.iter().find(|(_, w)| *w == most).map(|(x, _)| *x)
        }
        Statistic::Percent(..) => unreachable!("percentages need their area"),
    };
    result.filter(|v| v.is_finite())
}

/// The cell that shows `value` of `summary`: the MISSING text or an empty cell for no value, and
/// `<n` for a summary in the count format (weighted or not) below the HIDESMALLCOUNTS cutoff, in
/// the categories of the data and in computed ones alike.
fn displayed(value: Option<f64>, summary: &Summary, command: &Ctables) -> Cell {
    let count_format = summary.function.estimate == Estimate::Value
        && matches!(
            summary.function.statistic,
            Statistic::Count
                | Statistic::Validn
                | Statistic::Totaln
                | Statistic::Responses
                | Statistic::Ecount
                | Statistic::Evalidn
                | Statistic::Etotaln
        );
    match (value, &command.missing, command.hide_small_counts) {
        // by size: a computed difference of -40 is no small count
        (Some(v), _, Some(n)) if count_format && v.abs() < f64::from(n) => {
            Cell::Text(format!("<{n}"))
        }
        (Some(v), ..) => Cell::Number(v),
        (None, Some(text), _) => Cell::Text(text.clone()),
        (None, None, _) => Cell::Empty,
    }
}

/// The case weights; a missing or negative weight counts as zero. Fractional survey weights are
/// used as they are, as in FREQUENCIES and CROSSTABS; only standard errors, confidence limits
/// and tests round the weight of a cell or category (Weights and Rounding). GNU PSPP rounds
/// every case weight in this procedure, which would drop cases weighted below 0.5.
/// The effective base weight of /WEIGHT takes the place of the WEIGHT command's variable.
fn weights(data: &Dataset, command: &Ctables) -> Result<Option<Vec<f64>>, Error> {
    let Some(name) = command.weight.as_deref().or(data.weight_variable()) else {
        return Ok(None);
    };
    let variable = data
        .variable(name)
        .map_err(|_| Error(format!("/WEIGHT: unknown variable {name}")))?;
    if variable.is_string() {
        return Err(Error(format!(
            "/WEIGHT: {name} is a string variable; the effective base weight must be numeric"
        )));
    }
    let values = variable.numeric()?;
    let usable = |v: Option<f64>| v.filter(|v| !variable.is_user_missing(*v));
    Ok(Some(
        values
            .iter()
            .map(|v| usable(v).unwrap_or(0.0).max(0.0))
            .collect(),
    ))
}

/// Whether a variable whose level is unknown counts as scale, by the default rules for the
/// measurement level, taken in order: a currency or a date or time format (but not MONTH or
/// WKDAY) is scale; no valid value is categorical; a fraction or a negative value is scale;
/// 24 or more distinct valid values, or none below 10, are scale; anything else is categorical.
/// (The rule "none below 10000" is part of "none below 10".)
fn guess_scale(variable: &Variable) -> bool {
    let Values::Numeric(values) = variable.values() else {
        return false;
    };
    let format = variable.format().to_ascii_uppercase();
    let kind = format.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    const SCALE_FORMATS: &[&str] = &[
        "DOLLAR", "CCA", "CCB", "CCC", "CCD", "CCE", "DATE", "ADATE", "EDATE", "JDATE", "SDATE",
        "QYR", "MOYR", "WKYR", "DATETIME", "YMDHMS", "TIME", "DTIME", "MTIME",
    ];
    if SCALE_FORMATS.contains(&kind) {
        return true;
    }
    let valid: Vec<f64> = values
        .iter()
        .flatten()
        .filter(|v| !variable.is_user_missing(*v))
        .collect();
    if valid.is_empty() {
        return false;
    }
    if valid.iter().any(|v| *v < 0.0 || v.fract() != 0.0) {
        return true;
    }
    let mut distinct = valid;
    distinct.sort_by(f64::total_cmp);
    distinct.dedup();
    distinct.len() >= 24 || distinct[0] >= 10.0
}

/// The value of `key` as SET TNUMBERS shows it, with the value label of the first variable
/// that has one and the value in the format of the first variable.
fn category_label(variables: &[Variable], key: &Key, shown: &Shown) -> String {
    let label = variables
        .iter()
        .flat_map(|variable| variable.value_labels())
        .find(|(v, _)| Key::of(v) == *key)
        .map(|(_, l)| l.as_str());
    let value = match key {
        Key::Number(n) => format_value(*n, &shown.currencies.resolve(variables[0].format()), false),
        Key::Text(s) => s.clone(),
    };
    shown.values.join(&value, label)
}

/// The date or time format of a numeric variable, which reads its quoted values.
fn date_format(variable: &Variable) -> Option<statscraft_syntax::Format> {
    use statscraft_syntax::FormatType;
    let spec = variable.format().to_uppercase();
    let name = spec.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    let kind = match name {
        "DATE" => FormatType::Date,
        "ADATE" => FormatType::Adate,
        "EDATE" => FormatType::Edate,
        "SDATE" => FormatType::Sdate,
        "JDATE" => FormatType::Jdate,
        "QYR" => FormatType::Qyr,
        "MOYR" => FormatType::Moyr,
        "WKYR" => FormatType::Wkyr,
        "DATETIME" => FormatType::Datetime,
        "YMDHMS" => FormatType::Ymdhms,
        "TIME" => FormatType::Time,
        "MTIME" => FormatType::Mtime,
        _ => return None,
    };
    let width = spec[name.len()..]
        .split('.')
        .next()
        .and_then(|w| w.parse().ok())
        .unwrap_or(0);
    Some(statscraft_syntax::Format {
        kind,
        width,
        decimals: 0,
    })
}

/// A quoted value of a category list or a computed category as a key of `variable`: the text
/// for a string variable, for a numeric one the date or time it reads as in the variable's
/// format (None when the format is no date or time format, or the text does not read in it).
fn quoted_key(variable: &Variable, text: &str, epoch: Option<f64>) -> Option<Key> {
    if variable.is_string() {
        return Some(Key::Text(text.trim_end().to_string()));
    }
    match crate::get_data::number(text, date_format(variable)?, false, epoch) {
        Ok(Some(v)) => Some(Key::Number(v + 0.0)),
        _ => None,
    }
}

/// The ends of a range with quoted bounds as keys of `variable` (None for LO and HI), or the
/// error that names the bound that does not read; `what` begins the message.
fn quoted_bounds(
    variable: &Variable,
    low: &Option<String>,
    high: &Option<String>,
    epoch: Option<f64>,
    what: &str,
) -> Result<(Option<Key>, Option<Key>), Error> {
    let read = |b: &Option<String>| -> Result<Option<Key>, Error> {
        match b {
            None => Ok(None),
            Some(text) => quoted_key(variable, text, epoch)
                .map(Some)
                .ok_or_else(|| Error(not_quoted(variable, text, what))),
        }
    };
    Ok((read(low)?, read(high)?))
}

/// The error of a quoted value that a numeric variable cannot read; `what` begins it.
fn not_quoted(variable: &Variable, text: &str, what: &str) -> String {
    let name = variable.name();
    match date_format(variable) {
        Some(_) => format!(
            "{what}: '{text}' is not a value in the {} format of {name}",
            variable.format()
        ),
        None => format!(
            "{what}: {name} is numeric, so its values are numbers, not quoted strings (quoted \
             values are for string variables and dates or times)"
        ),
    }
}

/// Whether `key` lies from `low` to `high` (None: open), both ends included.
fn in_quoted_range(key: &Key, low: &Option<Key>, high: &Option<Key>) -> bool {
    use std::cmp::Ordering::{Greater, Less};
    let same_kind = |b: &Key| {
        matches!(
            (key, b),
            (Key::Number(_), Key::Number(_)) | (Key::Text(_), Key::Text(_))
        )
    };
    low.as_ref()
        .is_none_or(|l| same_kind(l) && key.compare(l) != Less)
        && high
            .as_ref()
            .is_none_or(|h| same_kind(h) && key.compare(h) != Greater)
}

fn in_range(key: &Key, low: &Bound, high: &Bound) -> bool {
    let Key::Number(v) = key else {
        return false;
    };
    let above = match low {
        Bound::Lowest => true,
        Bound::Highest => false,
        Bound::Number(n) => v >= n,
    };
    let below = match high {
        Bound::Highest => true,
        Bound::Lowest => false,
        Bound::Number(n) => v <= n,
    };
    above && below
}

/// An item of a category list: a value (true when OTHERNM put it there), a computed category
/// by name, or a subtotal.
enum Wanted {
    Value(Key, bool),
    Computed(String),
    Subtotal(String, bool),
}

impl Wanted {
    /// The same value or the same computed category; subtotals are all different.
    fn same(&self, other: &Wanted) -> bool {
        match (self, other) {
            (Wanted::Value(a, _), Wanted::Value(b, _)) => a == b,
            (Wanted::Computed(a), Wanted::Computed(b)) => a == b,
            _ => false,
        }
    }
}

/// The categories of a variable, or of the values of the variables of a category set together.
/// `command` holds the computed categories; None for a set, which has none.
fn categories(
    name: &str,
    variables: &[Variable],
    spec: Option<&Categories>,
    command: Option<&Ctables>,
    shown: &Shown,
    weights: Option<&[f64]>,
    epoch: Option<f64>,
) -> Result<CategoryList, Error> {
    let variable = &variables[0];
    let mut seen: Vec<Key> = Vec::new();
    let mut found: HashSet<String> = HashSet::new();
    let id = |key: &Key| format!("{key:?}");
    let mut note = |key: Key, seen: &mut Vec<Key>| {
        if found.insert(id(&key)) {
            seen.push(key);
        }
    };
    // a case that weighs nothing, or has a negative or missing weight, is invisible to the
    // procedure (WEIGHT): its value is not in the data, so it is listed only as a labelled or
    // named category
    let live = |case: usize| weights.is_none_or(|w| w[case] > 0.0);
    for variable in variables {
        match variable.values() {
            Values::Numeric(values) => {
                for (case, v) in values.iter().enumerate() {
                    if let Some(v) = v.filter(|_| live(case)) {
                        note(Key::Number(v + 0.0), &mut seen);
                    }
                }
            }
            Values::String(values) => {
                for (case, v) in values.iter().enumerate() {
                    if live(case) {
                        note(Key::Text(v.to_string()), &mut seen);
                    }
                }
            }
        }
    }
    let in_data = seen.len();
    for (value, _) in variables.iter().flat_map(|v| v.value_labels()) {
        let key = Key::of(value);
        if !seen.contains(&key) {
            seen.push(key);
        }
    }
    // a value that is user-missing for any variable of a set is a missing category
    let is_missing = |key: &Key| {
        variables.iter().any(|variable| match key {
            Key::Number(n) => variable.is_user_missing(*n),
            Key::Text(s) => variable.is_user_missing_str(s),
        })
    };
    let exclude_empty = spec.is_some_and(|s| s.exclude_empty);

    let (mut listed_missing, mut listed_other) = (false, false);
    let keys: Vec<Wanted> = match spec.and_then(|s| s.values.as_ref()) {
        Some(items) => {
            let what = format!("/CATEGORIES for {name}");
            // a quoted value of a numeric variable is a date or time in its format
            let key = |v: &SyntaxValue| match (v, variable.is_string()) {
                (SyntaxValue::Number(n), false) => Ok(Key::Number(*n + 0.0)),
                (SyntaxValue::String(s), _) => quoted_key(variable, s, epoch)
                    .ok_or_else(|| Error(not_quoted(variable, s, &what))),
                (_, true) => Err(Error(format!(
                    "{what}: {name} is a string variable, so its values are written in quotes"
                ))),
            };
            let ranges: Vec<Option<(Option<Key>, Option<Key>)>> = items
                .iter()
                .map(|item| match item {
                    CategoryItem::TextRange(low, high) => {
                        quoted_bounds(variable, low, high, epoch, &what).map(Some)
                    }
                    _ => Ok(None),
                })
                .collect::<Result<_, _>>()?;
            // the values the list names, alone or in a range, which OTHERNM leaves out
            let named = |k: &Key| {
                items
                    .iter()
                    .zip(&ranges)
                    .any(|(item, range)| match (item, range) {
                        (CategoryItem::Value(v), _) => key(v).is_ok_and(|v| v == *k),
                        (CategoryItem::Range(low, high), _) => in_range(k, low, high),
                        (_, Some((low, high))) => in_quoted_range(k, low, high),
                        _ => false,
                    })
            };
            let ascending = |keep: &dyn Fn(&Key) -> bool| {
                let mut found: Vec<Key> = seen.iter().filter(|k| keep(k)).cloned().collect();
                found.sort_by(Key::compare);
                found
            };
            let mut wanted: Vec<Wanted> = Vec::new();
            for (item, range) in items.iter().zip(&ranges) {
                match item {
                    CategoryItem::Value(v) => wanted.push(Wanted::Value(key(v)?, false)),
                    CategoryItem::Missing => {
                        listed_missing = true;
                        let found = ascending(&|k| is_missing(k));
                        wanted.extend(found.into_iter().map(|k| Wanted::Value(k, false)));
                    }
                    CategoryItem::OtherNm => {
                        listed_other = true;
                        let found = ascending(&|k| !is_missing(k) && !named(k));
                        wanted.extend(found.into_iter().map(|k| Wanted::Value(k, true)));
                    }
                    CategoryItem::Computed(n) if command.is_none() => {
                        return Err(Error(format!(
                            "/CATEGORIES for {name}: &{n} is a computed category, and those work for categorical variables, not multiple response sets"
                        )));
                    }
                    CategoryItem::Computed(n) => wanted.push(Wanted::Computed(n.clone())),
                    CategoryItem::Subtotal { label, hide } => wanted.push(Wanted::Subtotal(
                        label.clone().unwrap_or_else(|| "Subtotal".into()),
                        *hide,
                    )),
                    CategoryItem::Name(n) => {
                        return Err(Error(format!(
                            "/CATEGORIES for {name}: {n} is a name, but only a multiple dichotomy set lists its categories by name"
                        )));
                    }
                    CategoryItem::Range(low, high) => {
                        if variable.is_string() {
                            return Err(Error(format!(
                                "/CATEGORIES for {name}: {name} is a string variable, so the ends of a range are written in quotes, such as 'a' THRU 'm'"
                            )));
                        }
                        let found = ascending(&|k| in_range(k, low, high));
                        wanted.extend(found.into_iter().map(|k| Wanted::Value(k, false)));
                    }
                    CategoryItem::TextRange(..) => {
                        let (low, high) = range.as_ref().expect("read above");
                        let found = ascending(&|k| in_quoted_range(k, low, high));
                        wanted.extend(found.into_iter().map(|k| Wanted::Value(k, false)));
                    }
                }
            }
            // a value named twice, alone or in a range, takes the place of its last mention
            let mut last: Vec<Wanted> = Vec::new();
            for key in wanted.into_iter().rev() {
                if !last.iter().any(|known| known.same(&key)) {
                    last.push(key);
                }
            }
            last.reverse();
            last
        }
        None => {
            let include_missing = spec.is_some_and(|s| s.include_missing);
            let mut keys: Vec<Key> = seen
                .iter()
                .enumerate()
                .filter(|(i, k)| {
                    (*i < in_data || !exclude_empty) && (include_missing || !is_missing(k))
                })
                .map(|(_, k)| k.clone())
                .collect();
            let descending = spec.is_some_and(|s| s.descending);
            if spec.is_some_and(|s| s.key == CategoryOrder::Label) {
                // KEY=LABEL sorts by the value labels, whatever the table shows; values without
                // a label follow the labelled ones in either order, in the order of their values
                let labels = Shown::labels(shown.currencies.clone());
                let has_label = |k: &Key| {
                    variables
                        .iter()
                        .flat_map(|variable| variable.value_labels())
                        .any(|(v, _)| Key::of(v) == *k)
                };
                let (mut labelled, mut plain): (Vec<Key>, Vec<Key>) =
                    keys.into_iter().partition(has_label);
                labelled.sort_by_cached_key(|k| category_label(variables, k, &labels));
                plain.sort_by(Key::compare);
                if descending {
                    labelled.reverse();
                    plain.reverse();
                }
                keys = labelled;
                keys.extend(plain);
            } else {
                keys.sort_by(Key::compare);
                if descending {
                    keys.reverse();
                }
            }
            keys.into_iter().map(|k| Wanted::Value(k, false)).collect()
        }
    };

    let mut list = CategoryList {
        listed_missing,
        listed_other,
        ..Default::default()
    };
    let mut computed = Vec::new();
    for wanted in keys {
        let (key, other) = match wanted {
            Wanted::Value(key, other) => (key, other),
            Wanted::Computed(n) => {
                list.categories.push(pcompute::placeholder());
                computed.push(n);
                continue;
            }
            Wanted::Subtotal(label, hides) => {
                list.categories.push(Category {
                    label,
                    subtotal: Some(Subtotal { hides }),
                    ..Default::default()
                });
                continue;
            }
        };
        if exclude_empty && !found.contains(&id(&key)) {
            continue;
        }
        let index = list.categories.len();
        let duplicate = match &key {
            Key::Number(n) => list.numbers.insert(n.to_bits(), index).is_some(),
            Key::Text(s) => list.texts.insert(s.clone(), index).is_some(),
        };
        if duplicate {
            return Err(Error(format!(
                "/CATEGORIES for {name}: the value {} is listed twice",
                category_label(variables, &key, shown)
            )));
        }
        list.categories.push(Category {
            label: category_label(variables, &key, shown),
            missing: is_missing(&key),
            key: Some(key),
            other,
            ..Default::default()
        });
    }
    add_total(&mut list, spec);
    add_subtotals(&mut list, spec);
    if let Some(command) = command.filter(|_| !computed.is_empty()) {
        let written = spec.and_then(|s| s.values.as_deref()).unwrap_or_default();
        let item_labels: Vec<String> = written
            .iter()
            .map(|item| item_label(variables, item, shown))
            .collect();
        pcompute::resolve(
            name,
            variable,
            epoch,
            &mut list,
            &computed,
            command,
            &item_labels,
        )?;
    }
    Ok(list)
}

/// The label of an item of an explicit category list, for `)LABEL[n]`: a value's label, a range
/// as `low THRU high` with the labels of its ends, a subtotal's label, and the keywords and
/// names as written.
fn item_label(variables: &[Variable], item: &CategoryItem, shown: &Shown) -> String {
    let number = |n: f64| category_label(variables, &Key::Number(n + 0.0), shown);
    let bound = |b: &Bound| match b {
        Bound::Lowest => "LOWEST".to_string(),
        Bound::Highest => "HIGHEST".to_string(),
        Bound::Number(n) => number(*n),
    };
    match item {
        CategoryItem::Value(SyntaxValue::Number(n)) => number(*n),
        CategoryItem::Value(SyntaxValue::String(s)) => {
            category_label(variables, &Key::Text(s.trim_end().to_string()), shown)
        }
        CategoryItem::Range(low, high) => format!("{} THRU {}", bound(low), bound(high)),
        CategoryItem::TextRange(low, high) => statscraft_syntax::quoted_range(low, high),
        CategoryItem::Name(n) => n.clone(),
        CategoryItem::Computed(n) => format!("&{n}"),
        CategoryItem::Subtotal { label, .. } => label.clone().unwrap_or_else(|| "Subtotal".into()),
        CategoryItem::Missing => "MISSING".into(),
        CategoryItem::OtherNm => "OTHERNM".into(),
    }
}

/// The total category that /CATEGORIES asks for.
fn add_total(list: &mut CategoryList, spec: Option<&Categories>) {
    if let Some(spec) = spec.filter(|s| s.total) {
        let total = Category {
            label: spec.total_label.clone().unwrap_or_else(|| "Total".into()),
            ..Default::default()
        };
        if spec.total_before {
            list.categories.insert(0, total);
            list.numbers.values_mut().for_each(|i| *i += 1);
            list.texts.values_mut().for_each(|i| *i += 1);
        } else {
            list.categories.push(total);
        }
    }
}

/// Gives every subtotal its categories: the categories of the list before it, back to the
/// previous subtotal, or with POSITION=BEFORE the ones after it, up to the next subtotal.
/// Computed categories and the total take no part, and an HSUBTOTAL hides its categories.
fn add_subtotals(list: &mut CategoryList, spec: Option<&Categories>) {
    let before = spec.is_some_and(|s| s.total_before);
    let mut order: Vec<usize> = (0..list.categories.len()).collect();
    if before {
        order.reverse();
    }
    let mut pending: Vec<usize> = Vec::new();
    for i in order {
        let category = &list.categories[i];
        if let Some(subtotal) = category.subtotal {
            for &k in &pending {
                list.categories[k].within = Some(i);
                list.categories[k].hidden |= subtotal.hides;
            }
            pending.clear();
        } else if category.key.is_some() {
            pending.push(i);
        }
    }
}

/// Sorts the categories of an implicit list by a summary of each (KEY=function, CATEGORIES
/// subcommand, "Data-Dependent Sorting", page 495). The summary is taken over all cases of a
/// category, whatever their categories of the other variables of the table, and with weights.
/// KEY=function(var) summarizes var, which the scale functions need. A percentage orders the
/// categories as its count or sum does. Categories whose summary cannot be computed come last;
/// ties keep the order of their values. The total keeps its place.
fn sort_by_summary(
    list: &mut CategoryList,
    var: &TermVar,
    data: &Dataset,
    (weights, effective): (Option<&[f64]>, bool),
    spec: &Categories,
    moved: LabelsMoved,
) -> Result<(), Error> {
    let CategoryOrder::Summary {
        function,
        variable,
        percentile,
    } = &spec.key
    else {
        return Ok(());
    };
    let name = var.name();
    if function.estimate != Estimate::Value {
        return Err(Error(format!(
            "/CATEGORIES for {name}: KEY={} is a confidence limit or standard error; sort by the summary itself",
            function.name()
        )));
    }
    if moved != LabelsMoved::No {
        return Err(Error(format!(
            "/CATEGORIES for {name}: sorting by a summary (KEY={}) is not available when /CLABELS moves category labels",
            function.name()
        )));
    }
    let source = match variable {
        Some(key) => {
            let v = data.variable(key).map_err(|_| {
                Error(format!(
                    "/CATEGORIES for {name}: unknown variable {key} in KEY"
                ))
            })?;
            if v.is_string() {
                return Err(Error(format!(
                    "/CATEGORIES for {name}: KEY summarizes {key}, which is a string variable; name a numeric one"
                )));
            }
            Some(v)
        }
        None if scale_only(*function) && !mrsets::counts_responses(*function) => {
            return Err(Error(format!(
                "/CATEGORIES for {name}: KEY={0} needs the variable it summarizes, such as KEY={0}(age)",
                function.name()
            )));
        }
        None => None,
    };
    let counted = match function.statistic {
        Statistic::Percent(_, of) => match mrsets::parts(of).0 {
            PercentOf::Count => Statistic::Count,
            PercentOf::Validn => Statistic::Validn,
            PercentOf::Totaln => Statistic::Totaln,
            PercentOf::Sum => Statistic::Sum,
            _ => Statistic::Responses,
        },
        other => other,
    };
    let summary = Summary {
        function: SummaryFunction {
            statistic: counted,
            unweighted: function.unweighted,
            estimate: Estimate::Value,
        },
        percentile: *percentile,
        label: None,
        format: None,
    };
    let mut tallies: Vec<Tally> = (0..list.categories.len())
        .map(|_| Tally::default())
        .collect();
    for case in 0..data.case_count() {
        let weight = weights.map_or(1.0, |w| w[case]);
        let Some(choice) = mrsets::choice(var, list, case).filter(|_| weight > 0.0) else {
            continue;
        };
        let value = match &source {
            Some(v) => v.numeric()?.get(case).filter(|x| !v.is_user_missing(*x)),
            None => None,
        };
        for (c, responses) in choice {
            let valid = match source {
                Some(_) => value.is_some(),
                None => !list.categories[c].missing,
            };
            tallies[c].add_case(Mass::one(weight), (valid, responses), value, true, false);
        }
    }
    let values: Vec<Option<f64>> = tallies
        .iter()
        .map(|t| statistic(&summary, t, effective))
        .collect();
    let slots: Vec<usize> = (0..list.categories.len())
        .filter(|&i| list.categories[i].key.is_some())
        .collect();
    let mut sorted = slots.clone();
    sorted.sort_by(|&a, &b| match (values[a], values[b]) {
        (Some(x), Some(y)) if spec.descending => y.total_cmp(&x),
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    let mut order: Vec<usize> = (0..list.categories.len()).collect();
    for (slot, from) in slots.iter().zip(sorted) {
        order[*slot] = from;
    }
    let mut old: Vec<Option<Category>> = std::mem::take(&mut list.categories)
        .into_iter()
        .map(Some)
        .collect();
    list.categories = order
        .iter()
        .map(|&i| old[i].take().expect("each category once"))
        .collect();
    list.numbers.clear();
    list.texts.clear();
    for (i, category) in list.categories.iter().enumerate() {
        match &category.key {
            Some(Key::Number(n)) => {
                list.numbers.insert(n.to_bits(), i);
            }
            Some(Key::Text(t)) => {
                list.texts.insert(t.clone(), i);
            }
            None => {}
        }
    }
    Ok(())
}

fn list_of<'l>(lists: &'l HashMap<String, CategoryList>, var: &TermVar) -> &'l CategoryList {
    &lists[&var.key()]
}

/// The categories of every case of a categorical variable or set, worked out once for all the
/// sections of a table: an index into `distinct` per case, None for a case the table leaves out.
struct Choices {
    ids: Vec<Option<u32>>,
    distinct: Vec<mrsets::Choice>,
}

impl Choices {
    fn of(var: &TermVar, list: &CategoryList, cases: usize) -> Choices {
        let mut seen: FastMap<Vec<(usize, u64)>, u32> = FastMap::default();
        let mut distinct = Vec::new();
        let ids = (0..cases)
            .map(|case| {
                let choice = mrsets::choice(var, list, case)?;
                let key = choice.iter().map(|(c, r)| (*c, r.to_bits())).collect();
                Some(*seen.entry(key).or_insert_with(|| {
                    distinct.push(choice);
                    (distinct.len() - 1) as u32
                }))
            })
            .collect();
        Choices { ids, distinct }
    }
}

/// Every combination of the categories of the lists, the first list varying slowest.
fn combinations(lists: &[&CategoryList]) -> Vec<Vec<usize>> {
    let mut combos = vec![Vec::new()];
    for list in lists {
        combos = combos
            .into_iter()
            .flat_map(|combo| {
                (0..list.categories.len()).map(move |i| {
                    let mut next = combo.clone();
                    next.push(i);
                    next
                })
            })
            .collect();
    }
    combos
}

/// One row or one column of the table.
struct Entry {
    term: usize,
    /// A category index for every categorical variable of the term.
    combo: Vec<usize>,
    slot: Option<usize>,
    path: Vec<String>,
    /// Where the label of the innermost category is in `path`.
    inner_at: Option<usize>,
    /// `path` ends with the label of the summary.
    labelled: bool,
}

/// A row or a column as the table shows it. When /CLABELS moves the categories of one axis to
/// the other, a line of the axis they leave stands for one entry per moved category, and a line
/// of the axis they join shows one moved category of an entry.
struct Line {
    path: Vec<String>,
    /// Indices into the entries of the axis: one, or one per moved category (None where the
    /// term lacks that category).
    entries: Vec<Option<usize>>,
    /// The moved category a line of the joined axis shows.
    moved: Option<usize>,
}

impl Line {
    /// The lines of entries whose labels stay where they are.
    fn plain(entries: &[Entry]) -> Vec<Line> {
        (0..entries.len())
            .map(|i| Line {
                path: entries[i].path.clone(),
                entries: vec![Some(i)],
                moved: None,
            })
            .collect()
    }

    /// The entry this line shows beside a line of the other axis.
    fn entry(&self, other: &Line) -> Option<usize> {
        match other.moved {
            Some(k) => self.entries[k],
            None => self.entries[0],
        }
    }
}

/// Moves the categories of the innermost categorical variable of every term of `from` to `to`
/// (/CLABELS ROWLABELS=OPPOSITE or COLLABELS=OPPOSITE). Each moved category goes inside the
/// categories of a `to` line, just outside its summary label. Every term of `from` must have a
/// categorical variable, and their innermost ones the same categories with the same labels.
fn move_labels(
    from: &[Entry],
    to: &[Entry],
    terms: &[Term],
    lists: &HashMap<String, CategoryList>,
) -> Result<(Vec<Line>, Vec<Line>), Error> {
    let mut labels: Option<(String, Vec<String>)> = None;
    for term in terms {
        let Some(inner) = term.iter().rfind(|v| !v.scale) else {
            return Err(Error(
                "/CLABELS: every variable whose category labels move must be categorical".into(),
            ));
        };
        let these: Vec<String> = list_of(lists, inner)
            .categories
            .iter()
            .filter(|c| !c.hidden)
            .map(|c| c.label.clone())
            .collect();
        match &labels {
            None => labels = Some((inner.name().to_string(), these)),
            Some((first, known)) if *known != these => {
                return Err(Error(format!(
                    "/CLABELS: {first} and {} have different categories; moving category labels needs the same categories with the same labels in every variable",
                    inner.name()
                )));
            }
            Some(_) => {}
        }
    }
    let labels = labels.map(|(_, l)| l).unwrap_or_default();

    let mut lines: Vec<Line> = Vec::new();
    let mut keys: Vec<(usize, Vec<usize>, Option<usize>)> = Vec::new();
    for (i, entry) in from.iter().enumerate() {
        let at = entry.inner_at.expect("a categorical variable");
        let inner = entry.combo.len() - 1;
        let key = (entry.term, entry.combo[..inner].to_vec(), entry.slot);
        let line = match keys.iter().position(|k| *k == key) {
            Some(line) => line,
            None => {
                let mut path = entry.path.clone();
                path.remove(at);
                keys.push(key);
                lines.push(Line {
                    path,
                    entries: vec![None; labels.len()],
                    moved: None,
                });
                lines.len() - 1
            }
        };
        // the position among the shown categories
        let list = list_of(
            lists,
            terms[entry.term]
                .iter()
                .rfind(|v| !v.scale)
                .expect("checked"),
        );
        let shown = list.categories[..entry.combo[inner]]
            .iter()
            .filter(|c| !c.hidden)
            .count();
        lines[line].entries[shown] = Some(i);
    }

    let mut joined = Vec::new();
    let mut start = 0;
    while start < to.len() {
        let same = |e: &Entry| e.term == to[start].term && e.combo == to[start].combo;
        let end = start + to[start..].iter().take_while(|e| same(e)).count();
        for (k, label) in labels.iter().enumerate() {
            for (i, entry) in to.iter().enumerate().take(end).skip(start) {
                let mut path = entry.path.clone();
                let at = path.len() - usize::from(entry.labelled);
                path.insert(at, label.clone());
                joined.push(Line {
                    path,
                    entries: vec![Some(i)],
                    moved: Some(k),
                });
            }
        }
        start = end;
    }
    Ok((lines, joined))
}

#[derive(Clone, Copy, PartialEq)]
enum Axis {
    Rows,
    Columns,
    Layers,
}

struct Layout<'a> {
    rows: Vec<Term<'a>>,
    columns: Vec<Term<'a>>,
    /// One empty term when the table has no layers.
    layers: Vec<Term<'a>>,
}

impl<'a> Layout<'a> {
    fn terms(&self, axis: Axis) -> &[Term<'a>] {
        match axis {
            Axis::Rows => &self.rows,
            Axis::Columns => &self.columns,
            Axis::Layers => &self.layers,
        }
    }

    /// The summaries of a term on the summary axis, those of its totals and subtotals when
    /// TOTALS gives them, and the variable they summarize.
    fn summaries<'t>(
        &self,
        term: &'t Term<'a>,
    ) -> (Vec<Summary>, Option<Vec<Summary>>, &'t TermVar<'a>) {
        let default = |statistic| {
            vec![Summary {
                function: SummaryFunction {
                    statistic,
                    unweighted: false,
                    estimate: Estimate::Value,
                },
                percentile: None,
                label: None,
                format: None,
            }]
        };
        if let Some(scale) = term.iter().find(|v| v.scale) {
            let list = scale.syntax.summaries.clone();
            return (
                list.unwrap_or_else(|| default(Statistic::Mean)),
                None,
                scale,
            );
        }
        let innermost = term.last().expect("a term has a variable");
        let source = mrsets::summary_set(term).unwrap_or(innermost);
        let list = source.syntax.summaries.clone();
        let totals = source.syntax.total_summaries.clone();
        (
            list.unwrap_or_else(|| default(Statistic::Count)),
            totals,
            source,
        )
    }
}

impl Engine {
    pub(crate) fn ctables(&self, command: &Ctables) -> Result<Vec<Table>, Error> {
        let data = self.active()?;
        let weights = weights(data, command)?;
        let many = command.tables.len() > 1;
        command
            .tables
            .iter()
            .enumerate()
            .map(|(i, table)| {
                self.ctable(data, command, table, weights.as_deref())
                    .map_err(|Error(message)| {
                        Error(if many {
                            format!("table {}: {message}", i + 1)
                        } else {
                            message
                        })
                    })
            })
            .collect::<Result<Vec<Vec<Table>>, Error>>()
            .map(|tables| tables.into_iter().flatten().collect())
    }

    /// The header of a variable or set: /VLABELS, else SET TVARS (DISPLAY=DEFAULT).
    fn vlabel(&self, display: VlabelsDisplay, name: &str, label: Option<&str>) -> Option<String> {
        let show = match display {
            VlabelsDisplay::None => return None,
            VlabelsDisplay::Default => self.shown().variables,
            VlabelsDisplay::Name => Show::Plain,
            VlabelsDisplay::Label => Show::Labels,
            VlabelsDisplay::Both => Show::Both,
        };
        Some(show.join(name, label))
    }

    fn display(&self, command: &Ctables, name: &str) -> Result<VlabelsDisplay, Error> {
        let mut display = VlabelsDisplay::Default;
        for (vars, choice) in &command.vlabels {
            let names = self
                .names_with_sets(vars)
                .map_err(|Error(m)| Error(format!("/VLABELS: {m}")))?;
            if names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                display = *choice;
            }
        }
        Ok(display)
    }

    fn resolve<'a>(
        &self,
        data: &'a Dataset,
        command: &Ctables,
        expr: &'a AxisExpr,
    ) -> Result<Vec<Term<'a>>, Error> {
        expand(expr)
            .into_iter()
            .map(|term| {
                let resolved = term
                    .into_iter()
                    .map(|syntax| {
                        if syntax.name.starts_with('$') {
                            return self.set_term(data, command, syntax);
                        }
                        let variable = data.variable(&syntax.name).map_err(|_| {
                            Error(format!("/TABLE: unknown variable {}", syntax.name))
                        })?;
                        let scale = syntax.scale.unwrap_or_else(|| match variable.measure() {
                            Measure::Scale => true,
                            Measure::Unknown => guess_scale(&variable),
                            _ => false,
                        });
                        if scale && variable.is_string() {
                            return Err(Error(format!(
                                "/TABLE: {} is a string variable, so it cannot be a scale variable; remove [S]",
                                variable.name()
                            )));
                        }
                        let display = self.display(command, variable.name())?;
                        let label = self.vlabel(display, variable.name(), variable.label());
                        Ok(TermVar {
                            variable,
                            syntax,
                            scale,
                            label,
                            set: None,
                        })
                    })
                    .collect::<Result<Term, Error>>()?;
                Ok(resolved)
            })
            .collect()
    }

    fn ctable(
        &self,
        data: &Dataset,
        command: &Ctables,
        table: &CtablesTable,
        weights: Option<&[f64]>,
    ) -> Result<Vec<Table>, Error> {
        let rows = match &table.rows {
            Some(expr) => self.resolve(data, command, expr)?,
            None => vec![Vec::new()],
        };
        let columns = match &table.columns {
            Some(expr) => self.resolve(data, command, expr)?,
            None => vec![Vec::new()],
        };
        let layers = match &table.layers {
            Some(expr) => self.resolve(data, command, expr)?,
            None => vec![Vec::new()],
        };
        let summary_axis = check_summaries([&rows, &columns, &layers])?;
        let layout = Layout {
            rows,
            columns,
            layers,
        };

        // categories of every categorical variable, by name
        let shown = self.shown();
        let mut lists: HashMap<String, CategoryList> = HashMap::new();
        let all_terms = layout
            .rows
            .iter()
            .chain(&layout.columns)
            .chain(&layout.layers);
        for var in all_terms.flatten() {
            let name = var.key();
            if var.scale || lists.contains_key(&name) {
                continue;
            }
            let mut spec = None;
            for categories in &table.categories {
                let names = self
                    .names_with_sets(&categories.vars)
                    .map_err(|Error(m)| Error(format!("/CATEGORIES: {m}")))?;
                if names.iter().any(|n| n.to_lowercase() == name) {
                    spec = Some(categories);
                }
            }
            let epoch = self.reading().epoch;
            let mut list = match &var.set {
                Some(set) => mrsets::set_categories(set, spec, &shown, weights, epoch)?,
                None => categories(
                    var.variable.name(),
                    &[var.variable],
                    spec,
                    Some(command),
                    &shown,
                    weights,
                    epoch,
                )?,
            };
            if let Some(spec) = spec.filter(|s| s.values.is_none()) {
                let effective = command.weight.is_some();
                sort_by_summary(
                    &mut list,
                    var,
                    data,
                    (weights, effective),
                    spec,
                    table.labels_moved,
                )?;
            }
            lists.insert(name, list);
        }
        let list_of = |var: &TermVar| list_of(&lists, var);

        // the summaries of each term on the summary axis, and the slots they fill
        let summary_terms = layout.terms(summary_axis);
        let mut slots: Vec<Slot> = Vec::new();
        let mut term_summaries = Vec::new();
        for term in summary_terms {
            let (list, totals, variable) = layout.summaries(term);
            let mut index = |list: Vec<Summary>| -> Vec<Indexed> {
                let mut indexed: Vec<Indexed> = Vec::new();
                for summary in list {
                    let s = slot(&summary);
                    // a summary repeated in one list gets a column of its own, the nth repeat
                    // the nth such column of the table
                    let nth = indexed.iter().filter(|(i, ..)| slots[*i] == s).count();
                    let found = (0..slots.len()).filter(|i| slots[*i] == s).nth(nth);
                    let index = found.unwrap_or_else(|| {
                        slots.push(s);
                        slots.len() - 1
                    });
                    let format = default_format(&summary, &variable.variable);
                    indexed.push((index, summary, format));
                }
                indexed
            };
            let indexed = index(list);
            let totals = totals.map(&mut index);
            term_summaries.push((indexed, totals, variable));
        }

        let label_axis = if table.summaries_in_layers {
            Axis::Layers
        } else if table.summaries_in_rows {
            Axis::Rows
        } else {
            Axis::Columns
        };
        let entries = |axis: Axis| -> Vec<Entry> {
            let mut out = Vec::new();
            for (t, term) in layout.terms(axis).iter().enumerate() {
                let cats: Vec<&CategoryList> =
                    term.iter().filter(|v| !v.scale).map(list_of).collect();
                let term_slots: Vec<Option<usize>> = if axis != label_axis {
                    vec![None]
                } else if axis == summary_axis {
                    // the categories' summaries, then those only the totals have
                    let (list, totals, _) = &term_summaries[t];
                    let mut found: Vec<Option<usize>> = Vec::new();
                    for (i, ..) in list.iter().chain(totals.iter().flatten()) {
                        if !found.contains(&Some(*i)) {
                            found.push(Some(*i));
                        }
                    }
                    found
                } else {
                    (0..slots.len()).map(Some).collect()
                };
                for combo in combinations(&cats) {
                    if combo
                        .iter()
                        .zip(&cats)
                        .any(|(&k, l)| l.categories[k].hidden)
                    {
                        continue;
                    }
                    let mut path = Vec::new();
                    let mut c = 0;
                    let mut inner_at = None;
                    for var in term {
                        path.extend(var.label.clone());
                        if !var.scale {
                            inner_at = Some(path.len());
                            path.push(cats[c].categories[combo[c]].label.clone());
                            c += 1;
                        }
                    }
                    for slot in &term_slots {
                        let mut path = path.clone();
                        let labelled = slot.is_some() && table.summary_labels;
                        if let (Some(s), true) = (slot, labelled) {
                            path.push(slots[*s].label.clone());
                        }
                        out.push(Entry {
                            term: t,
                            combo: combo.clone(),
                            slot: *slot,
                            path,
                            inner_at,
                            labelled,
                        });
                    }
                }
            }
            out
        };
        let row_entries = entries(Axis::Rows);
        let column_entries = entries(Axis::Columns);
        let layer_entries = entries(Axis::Layers);

        // SMISSING LISTWISE: the scale variables of the sections with the same categorical
        // variables, a case missing on one of them is missing on all
        let mut listwise: HashMap<Vec<String>, Vec<Variable>> = HashMap::new();
        let categorical = |terms: &[&[TermVar]; 3]| -> Vec<String> {
            terms
                .iter()
                .flat_map(|t| t.iter())
                .filter(|v| !v.scale)
                .map(TermVar::key)
                .collect()
        };
        if command.listwise {
            for row in &layout.rows {
                for column in &layout.columns {
                    for layer in &layout.layers {
                        let terms = [&row[..], &column[..], &layer[..]];
                        let scale = terms.iter().flat_map(|t| t.iter()).find(|v| v.scale);
                        let group = listwise.entry(categorical(&terms)).or_default();
                        if let Some(v) = scale
                            && !group.iter().any(|g| g.name() == v.variable.name())
                        {
                            group.push(v.variable);
                        }
                    }
                }
            }
        }

        // gather the cases of every section
        let mut choices: HashMap<String, Choices> = HashMap::new();
        let all_terms = layout
            .rows
            .iter()
            .chain(&layout.columns)
            .chain(&layout.layers);
        for var in all_terms.flatten().filter(|v| !v.scale) {
            let list = list_of(var);
            choices
                .entry(var.key())
                .or_insert_with(|| Choices::of(var, list, data.case_count()));
        }
        let mut sections: HashMap<(usize, usize, usize), Section> = HashMap::new();
        let tested = table.sigtest.is_some() || !table.comparetests.is_empty();
        for (r, row_term) in layout.rows.iter().enumerate() {
            for (c, column_term) in layout.columns.iter().enumerate() {
                for (l, layer_term) in layout.layers.iter().enumerate() {
                    let summary_term = match summary_axis {
                        Axis::Rows => r,
                        Axis::Columns => c,
                        Axis::Layers => l,
                    };
                    let (summaries, totals, variable) = &term_summaries[summary_term];
                    let terms = [&row_term[..], &column_term[..], &layer_term[..]];
                    let group = listwise
                        .get(&categorical(&terms))
                        .map_or(&[][..], |g| &g[..]);
                    let section = Section::gather(
                        data,
                        weights,
                        [row_term, column_term, layer_term],
                        (&lists, &choices),
                        (summaries, totals.as_deref()),
                        variable,
                        (tested, table.labels_moved, command.weight.is_some(), group),
                    )?;
                    let mut section = section;
                    section.level = table.cilevel;
                    sections.insert((r, c, l), section);
                }
            }
        }

        // the rows and columns as shown, with category labels moved by /CLABELS; labels moved
        // to the layers make a layer of every moved category, named here
        let mut moved_layers: Vec<String> = Vec::new();
        let (row_lines, column_lines) = match table.labels_moved {
            LabelsMoved::No => (Line::plain(&row_entries), Line::plain(&column_entries)),
            LabelsMoved::RowsToColumns => {
                move_labels(&row_entries, &column_entries, &layout.rows, &lists)?
            }
            LabelsMoved::ColumnsToRows => {
                let (columns, rows) =
                    move_labels(&column_entries, &row_entries, &layout.columns, &lists)?;
                (rows, columns)
            }
            LabelsMoved::RowsToLayers => {
                let (rows, _) = move_labels(&row_entries, &[], &layout.rows, &lists)?;
                moved_layers = moved_names(&layout.rows, &lists);
                (rows, Line::plain(&column_entries))
            }
            LabelsMoved::ColumnsToLayers => {
                let (columns, _) = move_labels(&column_entries, &[], &layout.columns, &lists)?;
                moved_layers = moved_names(&layout.columns, &lists);
                (Line::plain(&row_entries), columns)
            }
        };
        if table.labels_moved != LabelsMoved::No && tested {
            return Err(Error(
                "/CLABELS: significance tests are not available when category labels are moved; leave out CLABELS or the tests".into(),
            ));
        }
        // categories an HSUBTOTAL hides are tested through their subtotal
        let hides = lists.values().any(|l| {
            l.categories.iter().any(|c| {
                let collapsed = c
                    .within
                    .is_some_and(|s| l.categories[s].subtotal.is_some_and(|t| t.hides));
                c.hidden && !collapsed
            })
        });
        if hides && tested {
            return Err(Error(
                "/PPROPERTIES: HIDESOURCECATS=YES cannot go with significance tests; leave out one of them".into(),
            ));
        }

        // without row labels (/TABLE BY columns) there is no row header column, unless the
        // corner needs one
        let row_headers = row_lines
            .iter()
            .map(|e| e.path.len())
            .max()
            .unwrap_or(0)
            .max(usize::from(table.corner.is_some()));
        let levels = column_lines
            .iter()
            .map(|e| e.path.len())
            .max()
            .unwrap_or(0)
            .max(1);
        let level = |path: &[String], i: usize| path.get(i).cloned().unwrap_or_default();
        let mut columns = vec![String::new(); row_headers];
        let mut column_groups = vec![vec![String::new(); levels - 1]; row_headers];
        for line in &column_lines {
            columns.push(level(&line.path, levels - 1));
            column_groups.push((0..levels - 1).map(|i| level(&line.path, i)).collect());
        }
        let now = chrono::Local::now();
        let (date, time) = (now.format("%Y-%m-%d"), now.format("%H:%M:%S"));
        let expression = table_words(data, table);
        let symbols = |text: &str| {
            text.replace(")DATE", &date.to_string())
                .replace(")TIME", &time.to_string())
                .replace(")TABLE", &expression)
        };
        if let Some(corner) = &table.corner {
            match column_groups[0].first_mut() {
                Some(top) => *top = symbols(corner),
                None => columns[0] = symbols(corner),
            }
        }

        // one table for every layer, each followed by its tests
        let title = symbols(table.title.as_deref().unwrap_or("Custom Tables"));
        let caption = table.caption.as_deref().map(symbols);
        let mut out = Vec::new();
        let mut tested_layers: Vec<(usize, &[usize])> = Vec::new();
        let layers = layer_entries.iter().flat_map(|layer| {
            let moved: Vec<Option<usize>> = match moved_layers.len() {
                0 => vec![None],
                n => (0..n).map(Some).collect(),
            };
            moved.into_iter().map(move |k| (layer, k))
        });
        // the lines of totals and subtotals, for plugins; shortcut: a category moved by
        // /CLABELS does not count, which only matters when that category is a total
        let entry_total = |axis: Axis, entry: &Entry| {
            let vars = layout.terms(axis)[entry.term].iter().filter(|v| !v.scale);
            vars.zip(&entry.combo).any(|(var, &k)| {
                let category = &list_of(var).categories[k];
                category.key.is_none() && category.computed.is_none()
            })
        };
        let totals = |lines: &[Line], axis: Axis, entries: &[Entry], first: usize| {
            let total = |line: &Line| {
                let mut shown = line.entries.iter().flatten().peekable();
                shown.peek().is_some() && shown.all(|&e| entry_total(axis, &entries[e]))
            };
            let found = lines.iter().enumerate().filter(|(_, line)| total(line));
            found.map(|(i, _)| first + i).collect::<Vec<usize>>()
        };
        let total_rows = totals(&row_lines, Axis::Rows, &row_entries, 0);
        let total_columns = totals(&column_lines, Axis::Columns, &column_entries, row_headers);
        for (layer, moved) in layers {
            let mut out_rows = Vec::new();
            let mut formats = Vec::new();
            let mut stats = Vec::new();
            for (ri, row_line) in row_lines.iter().enumerate() {
                let mut cells: Vec<Cell> = (0..row_headers)
                    .map(|i| match row_line.path.get(i) {
                        Some(text) => Cell::Text(text.clone()),
                        None => Cell::Empty,
                    })
                    .collect();
                let mut cell_formats = vec![String::new(); row_headers];
                for (ci, column_line) in column_lines.iter().enumerate() {
                    let (r, c) = (row_line.entry(column_line), column_line.entry(row_line));
                    let picked = match (table.labels_moved, moved) {
                        (LabelsMoved::RowsToLayers, Some(k)) => row_line.entries[k].zip(c),
                        (LabelsMoved::ColumnsToLayers, Some(k)) => r.zip(column_line.entries[k]),
                        _ => r.zip(c),
                    };
                    let Some((r, c)) = picked else {
                        cells.push(Cell::Empty);
                        cell_formats.push(String::new());
                        continue;
                    };
                    let (row, column) = (&row_entries[r], &column_entries[c]);
                    let section = &sections[&(row.term, column.term, layer.term)];
                    let slot = row.slot.or(column.slot).or(layer.slot).unwrap_or(0);
                    let key = [&row.combo[..], &column.combo, &layer.combo].concat();
                    let (cell, format) = section.cell(&key, slot, command);
                    // a hidden small count shows as text, and stays hidden from plugins too
                    let stat = match cell {
                        Cell::Number(value) => section.stat(&key, slot, value),
                        _ => None,
                    };
                    if let Some(stat) = stat {
                        let (row, col) = (ri, row_headers + ci);
                        stats.push(CellStat { row, col, ..stat });
                    }
                    cells.push(cell);
                    cell_formats.push(format);
                }
                out_rows.push(cells);
                formats.push(cell_formats);
            }
            let name = layer_name(
                &layout.layers[layer.term],
                &lists,
                layer,
                &slots,
                table.summary_labels,
            );
            let parts: Vec<String> = name
                .into_iter()
                .chain(moved.map(|k| moved_layers[k].clone()))
                .collect();
            let layer_title = |title: &str| match parts.is_empty() {
                true => title.to_string(),
                false => format!("{title} ({})", parts.join(", ")),
            };
            let mut main = Table {
                title: layer_title(&title),
                row_headers,
                columns: columns.clone(),
                column_groups: column_groups.clone(),
                rows: out_rows,
                formats,
                caption: caption.clone(),
                outline: None,
                hidden: false,
                cell_stats: (!stats.is_empty()).then(|| {
                    Box::new(CellStats {
                        total_rows: total_rows.clone(),
                        total_columns: total_columns.clone(),
                        cells: stats,
                    })
                }),
                decorations: Vec::new(),
                style: Default::default(),
                decimal_comma: false,
                as_written: Vec::new(),
            };
            // the tests do not depend on the summary of a layer, so they run once per category
            let tests = if tested_layers.contains(&(layer.term, &layer.combo[..])) {
                Vec::new()
            } else {
                tested_layers.push((layer.term, &layer.combo));
                let in_layer: HashMap<(usize, usize), &Section> = sections
                    .iter()
                    .filter(|((_, _, l), _)| *l == layer.term)
                    .map(|((r, c, _), section)| ((*r, *c), section))
                    .collect();
                let (tests, merged) =
                    sigtest::tables(table, &layout, &lists, &in_layer, &layer.combo)?;
                // the category of each column, kept up to date as letter columns come in
                let mut owners: Vec<usize> = (0..column_entries.len()).collect();
                for (spec, found) in &merged {
                    sigtest::merge(
                        &mut main,
                        spec,
                        found,
                        &row_entries,
                        &column_entries,
                        &mut owners,
                        &slots,
                    );
                }
                tests
            };
            out.push(main);
            out.extend(tests.into_iter().map(|mut test| {
                test.title = layer_title(&test.title);
                test
            }));
        }
        Ok(out)
    }
}

/// The table expression for )TABLE in titles: `rows BY columns BY layers` without levels and
/// summaries, variable and set labels in place of names, parentheses where a stack is nested.
fn table_words(data: &Dataset, table: &CtablesTable) -> String {
    fn words(data: &Dataset, expr: &AxisExpr, nested: bool) -> String {
        match expr {
            AxisExpr::Variable(v) => {
                let set = data
                    .multiple_response_sets()
                    .iter()
                    .find(|set| set.name.eq_ignore_ascii_case(&v.name));
                let label = match set {
                    Some(set) => Some(set.label.as_str()).filter(|l| !l.is_empty()),
                    None => data.variable(&v.name).ok().and_then(|v| v.label()),
                };
                label.unwrap_or(&v.name).to_string()
            }
            AxisExpr::Stack(a, b) => {
                let stack = format!("{} + {}", words(data, a, false), words(data, b, false));
                if nested { format!("({stack})") } else { stack }
            }
            AxisExpr::Nest(a, b) => format!("{} > {}", words(data, a, true), words(data, b, true)),
        }
    }
    let axis = |expr: &Option<AxisExpr>| expr.as_ref().map(|e| words(data, e, false));
    let mut parts = vec![axis(&table.rows)];
    if table.columns.is_some() || table.layers.is_some() {
        parts.extend([Some("BY".into()), axis(&table.columns)]);
    }
    if table.layers.is_some() {
        parts.extend([Some("BY".into()), axis(&table.layers)]);
    }
    parts.into_iter().flatten().collect::<Vec<_>>().join(" ")
}

/// The names of the layers that /CLABELS ROWLABELS=LAYER or COLLABELS=LAYER makes of the shown
/// categories of the innermost categorical variables of `terms` (which `move_labels` has found
/// alike): "Gender: Male" for one variable, the category alone for stacked ones.
fn moved_names(terms: &[Term], lists: &HashMap<String, CategoryList>) -> Vec<String> {
    let Some(inner) = terms.first().and_then(|t| t.iter().rfind(|v| !v.scale)) else {
        return Vec::new();
    };
    let label = inner.label.as_ref().filter(|_| terms.len() == 1);
    list_of(lists, inner)
        .categories
        .iter()
        .filter(|c| !c.hidden)
        .map(|c| match label {
            Some(label) => format!("{label}: {}", c.label),
            None => c.label.clone(),
        })
        .collect()
}

/// The layer of a table in words, such as "Gender: Male, Region: North", for its title; None
/// when the table has no layers.
fn layer_name(
    term: &Term,
    lists: &HashMap<String, CategoryList>,
    layer: &Entry,
    slots: &[Slot],
    summary_labels: bool,
) -> Option<String> {
    let mut parts = Vec::new();
    let mut c = 0;
    for var in term {
        if var.scale {
            parts.extend(var.label.clone());
            continue;
        }
        let category = &list_of(lists, var).categories[layer.combo[c]].label;
        c += 1;
        parts.push(match &var.label {
            Some(label) => format!("{label}: {category}"),
            None => category.clone(),
        });
    }
    if let (Some(s), true) = (layer.slot, summary_labels) {
        parts.push(slots[s].label.clone());
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// Which axis carries the summaries: the one with a scale variable or with summaries written
/// in the syntax. Also checks where summaries may appear.
fn check_summaries(axes: [&[Term]; 3]) -> Result<Axis, Error> {
    let mut found: [Option<String>; 3] = [None, None, None];
    for (axis, terms) in axes.iter().enumerate() {
        for term in terms.iter() {
            let scales: Vec<&TermVar> = term.iter().filter(|v| v.scale).collect();
            if scales.len() > 1 {
                return Err(Error(format!(
                    "/TABLE: {} and {} are both scale variables in one nesting; a cell summarizes one scale variable, so stack them with + instead",
                    scales[0].name(),
                    scales[1].name()
                )));
            }
            let innermost = term.iter().rposition(|v| !v.scale);
            for (i, var) in term.iter().enumerate() {
                let name = var.name();
                if var.scale {
                    found[axis] = Some(name.to_string());
                }
                if let Some(totals) = &var.syntax.total_summaries {
                    if var.scale {
                        return Err(Error(format!(
                            "/TABLE: TOTALS gives the summaries of the totals and subtotals of a categorical variable, and {name} is a scale variable"
                        )));
                    }
                    mrsets::check_functions(var, totals, true)?;
                    let measured = totals.iter().find(|s| scale_only(s.function));
                    if let Some(s) = measured.filter(|_| var.variable.is_string()) {
                        return Err(Error(format!(
                            "/TABLE: TOTALS [{}] needs the numbers of {name}, which is a string variable",
                            s.function.name()
                        )));
                    }
                }
                if var.syntax.summaries.is_none() && var.syntax.total_summaries.is_none() {
                    continue;
                }
                let summaries = var.syntax.summaries.as_deref().unwrap_or_default();
                found[axis] = Some(name.to_string());
                mrsets::check_functions(var, summaries, false)?;
                if var.scale {
                    continue;
                }
                if !scales.is_empty() {
                    return Err(Error(format!(
                        "/TABLE: {name} has summaries, but the scale variable {} in the same nesting is the one summarized; move the summaries to it",
                        scales[0].name()
                    )));
                }
                let set_carries = mrsets::summary_set(term).is_some_and(|s| std::ptr::eq(s, var));
                if Some(i) != innermost && !set_carries {
                    return Err(Error(format!(
                        "/TABLE: summaries may follow only the innermost categorical variable of a nesting, or a multiple response set with no other set or summaries inside it, and {name} is an outer one"
                    )));
                }
                if let Some(s) = summaries
                    .iter()
                    .find(|s| scale_only(s.function) && !mrsets::counts_responses(s.function))
                {
                    return Err(Error(format!(
                        "/TABLE: summary function {} applies only to scale variables, and {name} is categorical; write {name} [S] to treat it as scale",
                        s.function.name()
                    )));
                }
            }
        }
    }
    const NAMES: [&str; 3] = ["rows", "columns", "layers"];
    let with: Vec<(usize, &String)> = (0..3)
        .filter_map(|a| found[a].as_ref().map(|name| (a, name)))
        .collect();
    match with[..] {
        [(a, first), (b, second), ..] => Err(Error(format!(
            "/TABLE: summaries may appear on one axis only, but the {} have {first} and the {} have {second} (a scale variable always has a summary)",
            NAMES[a], NAMES[b]
        ))),
        [(1, _)] => Ok(Axis::Columns),
        [(2, _)] => Ok(Axis::Layers),
        [(0, _)] => Ok(Axis::Rows),
        // the first axis with a variable: /TABLE BY columns has none in the rows
        _ => Ok(
            match axes.map(|terms| terms.iter().any(|t| !t.is_empty())) {
                [true, ..] => Axis::Rows,
                [false, true, _] => Axis::Columns,
                _ => Axis::Layers,
            },
        ),
    }
}

/// The gathered cases of one row term crossed with one column term and one layer term. A key
/// lists the categories of the rows, then the columns, then the layers.
struct Section {
    /// For every categorical variable: true when its category of a cell decides the area of
    /// each kind of percentage. Index by `area`.
    areas: [Vec<bool>; 7],
    /// The total category of each categorical variable.
    totals: Vec<Option<usize>>,
    /// The computed categories of each categorical variable, by category index.
    computed: Vec<Vec<(usize, pcompute::Computed)>>,
    /// The cells by category index, totals included. For the significance tests the innermost
    /// row and column variables also have the index MARGIN: every case of the other
    /// categories once, whatever its categories of that variable.
    cells: FastMap<Vec<usize>, Tally>,
    denominators: [FastMap<Vec<usize>, Tally>; 7],
    /// For the tests, when the innermost column variable is a set: the cases two of its
    /// categories share, by the categories of the other variables (rows, outer columns,
    /// layers) and then the two categories.
    pairs: FastMap<Vec<usize>, Tally>,
    summaries: Vec<Indexed>,
    /// TOTALS: the summaries of the totals and subtotals of the summary variable, with its
    /// position among the categorical variables and which of its categories they are.
    total_summaries: Option<(Vec<Indexed>, usize, Vec<bool>)>,
    has_scale: bool,
    /// The weights are effective base weights (/WEIGHT).
    effective: bool,
    /// The cases are weighted (WEIGHT BY or /WEIGHT).
    weighted: bool,
    /// The confidence level of .LCL and .UCL, in percent.
    level: f64,
}

/// A summary with the slot it fills and its display format.
type Indexed = (usize, Summary, String);

/// The category index of a margin cell, see `Section::cells`.
const MARGIN: usize = usize::MAX;

fn area(base: PercentBase) -> usize {
    base as usize
}

impl Section {
    fn gather<'a>(
        data: &Dataset,
        weights: Option<&[f64]>,
        terms: [&[TermVar<'a>]; 3],
        (lists, choices): (&HashMap<String, CategoryList>, &HashMap<String, Choices>),
        (summaries, total_summaries): (&[Indexed], Option<&[Indexed]>),
        summary_variable: &TermVar<'a>,
        (margins, moved, effective, listwise): (bool, LabelsMoved, bool, &[Variable]),
    ) -> Result<Section, Error> {
        let [nr, nc, _] = terms.map(|term| term.iter().filter(|v| !v.scale).count());
        // the categorical variables of the rows, then the columns, then the layers
        let cats: Vec<&TermVar> = terms
            .iter()
            .flat_map(|t| t.iter())
            .filter(|v| !v.scale)
            .collect();
        let lists: Vec<&CategoryList> = cats.iter().map(|v| list_of(lists, v)).collect();
        let scale = terms.iter().flat_map(|t| t.iter()).find(|v| v.scale);

        // the axis of every variable and whether it is the innermost of its axis; a variable
        // whose labels /CLABELS moves counts as the innermost of the axis it joins
        let mut axis: Vec<Axis> = (0..cats.len())
            .map(|i| match i {
                i if i < nr => Axis::Rows,
                i if i < nr + nc => Axis::Columns,
                _ => Axis::Layers,
            })
            .collect();
        let (from, to) = match moved {
            LabelsMoved::RowsToColumns => (nr.checked_sub(1), Axis::Columns),
            LabelsMoved::ColumnsToRows => ((nc > 0).then(|| nr + nc - 1), Axis::Rows),
            LabelsMoved::RowsToLayers => (nr.checked_sub(1), Axis::Layers),
            LabelsMoved::ColumnsToLayers => ((nc > 0).then(|| nr + nc - 1), Axis::Layers),
            LabelsMoved::No => (None, Axis::Rows),
        };
        if let Some(m) = from {
            axis[m] = to;
        }
        let innermost = |i: usize| {
            let last = (0..cats.len()).rfind(|&j| axis[j] == axis[i] && Some(j) != from);
            match (from, axis[i]) {
                // a layer variable, also one moved there, is an outer one
                (_, Axis::Layers) => false,
                (Some(m), a) if a == to => i == m,
                _ => Some(i) == last,
            }
        };
        // which variables decide each area, in PercentBase order; a layer variable decides
        // every area but the table's, as an outer variable does
        let is_row = |i: usize| axis[i] == Axis::Rows;
        let is_column = |i: usize| axis[i] == Axis::Columns;
        let is_layer = |i: usize| axis[i] == Axis::Layers;
        let outer = |i: usize| !innermost(i);
        let decides = |f: &dyn Fn(usize) -> bool| (0..cats.len()).map(f).collect::<Vec<bool>>();
        let areas = [
            decides(&|i| is_row(i) || outer(i)),
            decides(&|i| is_column(i) || outer(i)),
            decides(&|_| false),
            decides(&outer),
            decides(&is_layer),
            decides(&|i| is_row(i) || is_layer(i)),
            decides(&|i| is_column(i) || is_layer(i)),
        ];

        let summary_list = summary_variable_list(&cats, &lists, summary_variable);
        let mut section = Section {
            areas,
            totals: lists.iter().map(|l| l.total()).collect(),
            computed: lists
                .iter()
                .map(|l| {
                    let found = l.categories.iter().enumerate();
                    found
                        .filter_map(|(i, c)| c.computed.clone().map(|c| (i, c)))
                        .collect()
                })
                .collect(),
            cells: FastMap::default(),
            denominators: Default::default(),
            pairs: FastMap::default(),
            summaries: summaries.to_vec(),
            total_summaries: total_summaries.zip(summary_list).map(|(t, (i, list))| {
                let total = list.total();
                let marks = (0..list.categories.len())
                    .map(|k| list.categories[k].subtotal.is_some() || Some(k) == total)
                    .collect();
                (t.to_vec(), i, marks)
            }),
            has_scale: scale.is_some(),
            effective,
            weighted: weights.is_some(),
            level: 95.0,
        };
        // TOTALS may ask for a mean or median of a categorical variable's own values
        let own_values = scale.is_none()
            && summary_variable.set.is_none()
            && total_summaries.is_some_and(|t| t.iter().any(|(_, s, _)| scale_only(s.function)));
        let keep_values = scale.is_some() || own_values;
        let measured = scale.or(own_values.then_some(summary_variable));
        let tables: Vec<&Choices> = cats.iter().map(|v| &choices[&v.key()]).collect();
        // without a measured value, cases with the same categories add alike: they are added
        // once, as a group, which keeps large tables fast
        let mut groups: Vec<(Vec<u32>, Mass, Option<f64>)> = Vec::new();
        let mut group_of: FastMap<Vec<u32>, usize> = FastMap::default();
        let mut ids: Vec<u32> = Vec::with_capacity(cats.len());
        'cases: for case in 0..data.case_count() {
            // the categories of the case: one per variable, any number for a set
            ids.clear();
            for table in &tables {
                match table.ids[case] {
                    Some(id) => ids.push(id),
                    None => continue 'cases,
                }
            }
            let weight = weights.map_or(1.0, |w| w[case]);
            // a case that weighs nothing is left out, also from the unweighted counts
            if weight <= 0.0 {
                continue;
            }
            let Some(measured) = measured else {
                match group_of.get(&ids[..]) {
                    Some(&g) => groups[g].1.add(weight),
                    None => {
                        group_of.insert(ids.clone(), groups.len());
                        groups.push((ids.clone(), Mass::one(weight), None));
                    }
                }
                continue;
            };
            let mut value = measured
                .variable
                .numeric()?
                .get(case)
                .filter(|v| !measured.variable.is_user_missing(*v));
            for other in listwise {
                if other
                    .numeric()?
                    .get(case)
                    .is_none_or(|v| other.is_user_missing(v))
                {
                    value = None;
                }
            }
            groups.push((ids.clone(), Mass::one(weight), value));
        }
        for (ids, mass, value) in groups {
            let choices: Vec<&mrsets::Choice> = (ids.iter().zip(&tables))
                .map(|(id, table)| &table.distinct[*id as usize])
                .collect();
            // whether the case is valid, and its responses, in one category of the summary
            // variable, or in all of them for None
            let judge = |of: Option<usize>| match (scale, summary_list) {
                (Some(_), _) => (value.is_some(), 1.0),
                (None, Some((i, list))) => choices[i]
                    .iter()
                    .filter(|(c, _)| of.is_none_or(|of| list.covers(of, *c)))
                    .fold((false, 0.0), |(valid, sum), (c, responses)| {
                        (valid || !list.categories[*c].missing, sum + responses)
                    }),
                (None, None) => (true, 1.0),
            };
            let total_only = choices.iter().any(|c| c.is_empty());
            // the cells of every variable the case adds to: its categories, the subtotals that
            // sum them and the total, each once
            let expanded: Vec<Vec<usize>> = choices
                .iter()
                .zip(&lists)
                .zip(&section.totals)
                .map(|((choice, list), total)| {
                    let mut part: Vec<usize> = Vec::new();
                    for k in choice.iter().flat_map(|(c, _)| list.with_subtotal(*c)) {
                        if !part.contains(&k) {
                            part.push(k);
                        }
                    }
                    part.extend(*total);
                    part
                })
                .collect();
            // every area of the case once; the total or a subtotal of a deciding variable is an
            // area too, the one of a total or subtotal row or column
            for (a, decides) in section.areas.iter().enumerate() {
                let parts: Vec<Vec<usize>> = expanded
                    .iter()
                    .zip(decides)
                    .filter(|(_, d)| **d)
                    .map(|(part, _)| part.clone())
                    .collect();
                let at = summary_list
                    .filter(|(i, _)| decides[*i])
                    .map(|(i, _)| (i, decides[..i].iter().filter(|d| **d).count()));
                for area_key in mrsets::product(&parts) {
                    let of = at.and_then(|(i, at)| {
                        (section.totals[i] != Some(area_key[at])).then_some(area_key[at])
                    });
                    let stats = judge(of);
                    section.denominators[a]
                        .entry(area_key)
                        .or_default()
                        .add_case(mass, stats, value, false, total_only);
                }
            }
            // the cells of the categories, and of the totals and subtotals in their place
            let mut parts = expanded;
            if margins {
                for i in [nr.checked_sub(1), (nc > 0).then(|| nr + nc - 1)]
                    .into_iter()
                    .flatten()
                {
                    parts[i].push(MARGIN);
                }
            }
            for target in mrsets::product(&parts) {
                let of = summary_list.and_then(|(i, _)| {
                    (target[i] != MARGIN && section.totals[i] != Some(target[i]))
                        .then_some(target[i])
                });
                section.cells.entry(target).or_default().add_case(
                    mass,
                    judge(of),
                    value,
                    keep_values,
                    total_only,
                );
            }
            // the cases two categories of a set in the innermost column share, by the
            // categories of the other variables
            let inner_set = nc > 0 && cats[nr + nc - 1].set.is_some();
            if margins && inner_set && !total_only {
                let total = section.totals[nr + nc - 1];
                let inner: Vec<usize> = parts[nr + nc - 1]
                    .iter()
                    .copied()
                    .filter(|&k| k != MARGIN && Some(k) != total)
                    .collect();
                let mut others = parts.clone();
                others.remove(nr + nc - 1);
                let shared: Vec<Vec<usize>> = mrsets::product(&others);
                for (n, &a) in inner.iter().enumerate() {
                    for &b in &inner[n + 1..] {
                        let pair = [a.min(b), a.max(b)];
                        for prefix in &shared {
                            let key = [&prefix[..], &pair[..]].concat();
                            section.pairs.entry(key).or_default().add_case(
                                mass,
                                (value.is_some(), 1.0),
                                value,
                                false,
                                false,
                            );
                        }
                    }
                }
            }
        }
        Ok(section)
    }

    /// The first computed category of a key, by position in the key.
    fn computed_at(&self, key: &[usize]) -> Option<(usize, &pcompute::Computed)> {
        key.iter().enumerate().find_map(|(i, k)| {
            self.computed[i]
                .iter()
                .find(|(c, _)| c == k)
                .map(|(_, computed)| (i, computed))
        })
    }

    /// The tally of a cell; for a cell without cases an empty one where a count is 0 (EMPTY
    /// decides how it shows), as is a percentage beside categorical variables only. Other
    /// statistics have no value there.
    fn tally<'t>(
        &'t self,
        key: &[usize],
        summary: &Summary,
        empty: &'t Tally,
    ) -> Option<&'t Tally> {
        let counting = matches!(
            summary.function.statistic,
            Statistic::Count
                | Statistic::Validn
                | Statistic::Totaln
                | Statistic::Missing
                | Statistic::Responses
                | Statistic::Ecount
                | Statistic::Evalidn
                | Statistic::Etotaln
        );
        match self.cells.get(key) {
            Some(tally) => Some(tally),
            None if counting || !self.has_scale => Some(empty),
            None => None,
        }
    }

    /// The cell at `key` for the summary in `slot`, with its display format.
    fn cell(&self, key: &[usize], slot: usize, command: &Ctables) -> (Cell, String) {
        let list = match &self.total_summaries {
            Some((totals, i, marks)) if key.get(*i).is_some_and(|&k| k != MARGIN && marks[k]) => {
                totals
            }
            _ => &self.summaries,
        };
        let Some((_, summary, format)) = list.iter().find(|(s, ..)| *s == slot) else {
            return (Cell::Empty, String::new());
        };
        if let Some((_, computed)) = self.computed_at(key) {
            let format = computed
                .formats
                .iter()
                .find(|(f, _)| *f == summary.function)
                .map_or_else(|| format.clone(), |(_, f)| f.clone());
            // a computed count is a count shown, so HIDESMALLCOUNTS hides it too
            return (
                displayed(self.value(key, summary), summary, command),
                format,
            );
        }
        let empty = Tally::default();
        let Some(tally) = self.tally(key, summary, &empty) else {
            return (Cell::Empty, format.clone());
        };
        // TOTALN and the percentages of it also count the cases without a response in a set
        let totals = matches!(
            summary.function.statistic,
            Statistic::Totaln | Statistic::Etotaln | Statistic::Percent(_, PercentOf::Totaln)
        );
        let cases = if totals {
            tally.cases + tally.total_only_cases
        } else {
            tally.cases
        };
        if cases == 0.0 {
            match &command.empty {
                EmptyCells::Zero => {}
                EmptyCells::Blank => return (Cell::Empty, format.clone()),
                EmptyCells::Text(text) => return (Cell::Text(text.clone()), format.clone()),
            }
        }
        (
            displayed(self.value(key, summary), summary, command),
            format.clone(),
        )
    }

    /// The statistic behind the cell at `key` in `slot` that shows `value`, for plugins: none
    /// for a computed category, a confidence limit or a standard error.
    fn stat(&self, key: &[usize], slot: usize, value: f64) -> Option<CellStat> {
        let list = match &self.total_summaries {
            Some((totals, i, marks)) if key.get(*i).is_some_and(|&k| k != MARGIN && marks[k]) => {
                totals
            }
            _ => &self.summaries,
        };
        let (_, summary, _) = list.iter().find(|(s, ..)| *s == slot)?;
        if self.computed_at(key).is_some() || summary.function.estimate != Estimate::Value {
            return None;
        }
        let empty = Tally::default();
        let tally = self.tally(key, summary, &empty)?;
        // (base, weighted base, effective base) of a tally's count, valid or total cases
        let bases = |t: &Tally, of: PercentOf| match of {
            PercentOf::Validn => (
                t.valid_cases,
                t.valid,
                effective_base(t.valid, t.valid_squares),
            ),
            PercentOf::Totaln => (
                t.cases + t.total_only_cases,
                t.count + t.total_only,
                effective_base(t.count + t.total_only, t.squares + t.total_only_squares),
            ),
            _ => (t.cases, t.count, effective_base(t.count, t.squares)),
        };
        let (estimate, (base, weighted, effective), sd) = match summary.function.statistic {
            Statistic::Percent(area, of) => {
                let (_, denominator) = mrsets::parts(of);
                let whole = self.area_tally(key, area)?;
                (value / 100.0, bases(whole, denominator), None)
            }
            Statistic::Count | Statistic::Totaln | Statistic::Responses | Statistic::Missing => {
                (value, bases(tally, PercentOf::Count), None)
            }
            Statistic::Mean => {
                let mut sd = summary.clone();
                sd.function.statistic = Statistic::Stddev;
                let sd = statistic(&sd, tally, self.effective);
                (value, bases(tally, PercentOf::Validn), sd)
            }
            _ => (value, bases(tally, PercentOf::Validn), None),
        };
        // every case counts once in the U functions
        let (weighted, effective) = match summary.function.unweighted {
            true => (base, base),
            false => (weighted, effective),
        };
        Some(CellStat {
            row: 0,
            col: 0,
            kind: summary.function.name(),
            estimate,
            base,
            weighted_base: weighted,
            effective_base: effective,
            sd,
        })
    }

    /// The tally of the percentage area of a cell; a total of a deciding variable is the area of
    /// all its categories.
    fn area_tally(&self, key: &[usize], base: PercentBase) -> Option<&Tally> {
        let area_key: Vec<usize> = key
            .iter()
            .zip(&self.areas[area(base)])
            .filter(|(_, d)| **d)
            .map(|(k, _)| *k)
            .collect();
        self.denominators[area(base)].get(&area_key)
    }

    /// The value of a summary in a cell. A computed category takes it from the same summary in
    /// the categories its expression uses.
    fn value(&self, key: &[usize], summary: &Summary) -> Option<f64> {
        if let Some((i, computed)) = self.computed_at(key) {
            return computed.calc.eval(&|k| {
                let mut at = key.to_vec();
                at[i] = k;
                self.value(&at, summary)
            });
        }
        let empty = Tally::default();
        let tally = self.tally(key, summary, &empty)?;
        if summary.function.estimate != Estimate::Value {
            // a value that cannot be computed is no value, never a NaN in a cell
            return self.interval(key, summary, tally).filter(|v| v.is_finite());
        }
        match summary.function.statistic {
            Statistic::Percent(base, of) => {
                let unweighted = summary.function.unweighted;
                let (numerator, denominator) = mrsets::parts(of);
                let whole = self
                    .area_tally(key, base)
                    .map_or(0.0, |t| t.base(denominator, unweighted));
                let part = tally.base(numerator, unweighted);
                (whole != 0.0).then(|| 100.0 * part / whole)
            }
            _ => statistic(summary, tally, self.effective),
        }
    }
}

/// The position and categories of the categorical summary variable among the section's
/// categorical variables, for telling valid cases from cases with a missing category.
fn summary_variable_list<'l>(
    cats: &[&TermVar],
    lists: &[&'l CategoryList],
    summary_variable: &TermVar,
) -> Option<(usize, &'l CategoryList)> {
    cats.iter()
        .position(|v| v.key() == summary_variable.key())
        .map(|i| (i, lists[i]))
}
