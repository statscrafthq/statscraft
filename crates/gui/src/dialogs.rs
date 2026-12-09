//! The state of every Analyze and Transform dialog and the syntax it builds. A dialog never
//! touches data: OK runs the syntax, Paste puts it in the syntax editor.

use crate::bootstrap_dialog::Bootstrap;
use crate::i18n::{t, t_args};
use crate::syntax_text::{names, number, probability, quote, value};
use statscraft_data::{Dataset, Value};

/// Keyword and label of every statistic Frequencies offers, in the order shown.
pub const FREQUENCIES_STATISTICS: [(&str, &str); 9] = [
    ("MEAN", "core-mean"),
    ("MEDIAN", "core-median"),
    ("MODE", "core-mode"),
    ("STDDEV", "core-std-deviation"),
    ("VARIANCE", "core-variance"),
    ("MINIMUM", "core-minimum"),
    ("MAXIMUM", "core-maximum"),
    ("RANGE", "core-range"),
    ("SUM", "core-sum"),
];

/// Keyword and label of every order of the rows of a frequency table, the default first.
pub const FREQUENCIES_ORDERS: [(&str, &str); 4] = [
    ("AVALUE", "core-ascending-values"),
    ("DVALUE", "core-descending-values"),
    ("AFREQ", "core-ascending-counts"),
    ("DFREQ", "core-descending-counts"),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Frequencies {
    pub variables: Vec<String>,
    /// One flag per entry of `FREQUENCIES_STATISTICS`.
    pub statistics: [bool; 9],
    pub quartiles: bool,
    /// Cut points for this many equal groups (NTILES); empty for none.
    pub ntiles: String,
    /// Percentiles (PERCENTILES), separated by blanks or commas; empty for none.
    pub percentiles: String,
    pub tables: bool,
    /// Index into `FREQUENCIES_ORDERS`.
    pub order: usize,
    /// No table for a variable with more values than this (LIMIT); empty for no limit.
    pub limit: String,
    pub bootstrap: Bootstrap,
}

impl Default for Frequencies {
    fn default() -> Self {
        Self {
            variables: Vec::new(),
            statistics: [false; 9],
            quartiles: false,
            ntiles: String::new(),
            percentiles: String::new(),
            tables: true,
            order: 0,
            limit: String::new(),
            bootstrap: Default::default(),
        }
    }
}

/// A whole number of at least `least` the user typed, or None for an empty field.
pub(crate) fn whole(text: &str, least: u32, what: &str) -> Result<Option<u32>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<u32>() {
        Ok(n) if n >= least => Ok(Some(n)),
        _ => Err(t_args(
            "core-whole-number",
            &[("what", what.into()), ("least", least.into())],
        )),
    }
}

/// The lowest and highest whole labelled value of a numeric variable that is not user-missing,
/// as a range to start from; empty without such labels.
pub fn labelled_range(data: &Dataset, name: &str) -> (String, String) {
    let Ok(var) = data.variable(name) else {
        return Default::default();
    };
    let bounds = var
        .value_labels()
        .iter()
        .filter_map(|(value, _)| match value {
            Value::Number(n) if n.fract() == 0.0 && !var.is_user_missing(*n) => Some(*n),
            _ => None,
        })
        .fold(None, |b: Option<(f64, f64)>, n| {
            Some(b.map_or((n, n), |(lo, hi)| (lo.min(n), hi.max(n))))
        });
    bounds.map_or_else(Default::default, |(lo, hi)| (number(lo), number(hi)))
}

impl Frequencies {
    pub fn syntax(&self) -> Result<String, String> {
        let mut text = format!(
            "FREQUENCIES VARIABLES={}",
            names(&self.variables, t("core-variables"))?
        );
        let mut format = Vec::new();
        if !self.tables {
            format.push("NOTABLE".to_string());
        } else {
            if let Some(n) = whole(&self.limit, 1, t("core-most-values"))? {
                format.push(format!("LIMIT({n})"));
            }
            if self.order > 0 {
                format.push(FREQUENCIES_ORDERS[self.order].0.to_string());
            }
        }
        if !format.is_empty() {
            text.push_str(&format!("\n  /FORMAT={}", format.join(" ")));
        }
        let statistics: Vec<&str> = FREQUENCIES_STATISTICS
            .iter()
            .zip(self.statistics)
            .filter_map(|((keyword, _), on)| on.then_some(*keyword))
            .collect();
        if !statistics.is_empty() {
            text.push_str(&format!("\n  /STATISTICS={}", statistics.join(" ")));
        }
        if self.quartiles {
            text.push_str("\n  /NTILES=4");
        }
        if let Some(n) = whole(&self.ntiles, 2, t("core-number-equal-groups"))? {
            text.push_str(&format!("\n  /NTILES={n}"));
        }
        let percentiles = self
            .percentiles
            .split([' ', ',', ';'])
            .filter(|p| !p.trim().is_empty())
            .map(|p| {
                p.trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|p| (0.0..=100.0).contains(p))
                    .map(number)
                    .ok_or_else(|| {
                        t_args("core-bad-percentile", &[("value", format!("{p:?}").into())])
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if !percentiles.is_empty() {
            text.push_str(&format!("\n  /PERCENTILES={}", percentiles.join(" ")));
        }
        text.push('.');
        Ok(text)
    }
}

/// Keyword and label of every statistic Descriptives offers, in the order shown.
pub const DESCRIPTIVES_STATISTICS: [(&str, &str); 10] = [
    ("MEAN", "core-mean"),
    ("STDDEV", "core-std-deviation"),
    ("MINIMUM", "core-minimum"),
    ("MAXIMUM", "core-maximum"),
    ("SEMEAN", "core-se-mean"),
    ("VARIANCE", "core-variance"),
    ("RANGE", "core-range"),
    ("SUM", "core-sum"),
    ("SKEWNESS", "core-skewness"),
    ("KURTOSIS", "core-kurtosis"),
];

/// The /SORT of each display order of Descriptives, and its label; the first keeps the list order.
pub const DESCRIPTIVES_ORDERS: [(&str, &str); 4] = [
    ("", "core-variable-list"),
    ("NAME (A)", "core-alphabetic"),
    ("MEAN (A)", "core-ascending-means"),
    ("MEAN (D)", "core-descending-means"),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Descriptives {
    pub variables: Vec<String>,
    /// One flag per entry of `DESCRIPTIVES_STATISTICS`.
    pub statistics: [bool; 10],
    /// Index into `DESCRIPTIVES_ORDERS`.
    pub order: usize,
    pub save_z_scores: bool,
    pub listwise: bool,
    pub bootstrap: Bootstrap,
}

impl Default for Descriptives {
    fn default() -> Self {
        Self {
            variables: Vec::new(),
            statistics: [
                true, true, true, true, false, false, false, false, false, false,
            ],
            order: 0,
            save_z_scores: false,
            listwise: false,
            bootstrap: Default::default(),
        }
    }
}

impl Descriptives {
    pub fn syntax(&self) -> Result<String, String> {
        let mut text = format!(
            "DESCRIPTIVES VARIABLES={}",
            names(&self.variables, t("core-variables"))?
        );
        let statistics: Vec<&str> = DESCRIPTIVES_STATISTICS
            .iter()
            .zip(self.statistics)
            .filter_map(|((keyword, _), on)| on.then_some(*keyword))
            .collect();
        if statistics.is_empty() {
            return Err(t("core-choose-statistic").into());
        }
        text.push_str(&format!("\n  /STATISTICS={}", statistics.join(" ")));
        if self.order > 0 {
            text.push_str(&format!("\n  /SORT={}", DESCRIPTIVES_ORDERS[self.order].0));
        }
        if self.listwise {
            text.push_str("\n  /MISSING=LISTWISE");
        }
        if self.save_z_scores {
            text.push_str("\n  /SAVE");
        }
        text.push('.');
        Ok(text)
    }
}

/// Keyword and label of every cell statistic Crosstabs offers, in the order shown.
pub const CROSSTABS_CELLS: [(&str, &str); 10] = [
    ("COUNT", "core-observed-count"),
    ("ROW", "core-row-percentage"),
    ("COLUMN", "core-column-percentage"),
    ("TOTAL", "core-total-percentage"),
    ("EXPECTED", "core-expected-count"),
    ("RESID", "core-residual"),
    ("SRESID", "core-std-residual"),
    ("ASRESID", "core-adj-std-residual"),
    ("PROP", "core-compare-column-props"),
    ("BPROP", "core-compare-column-props-bonferroni"),
];

pub const CROSSTABS_STATISTICS: [(&str, &str); 15] = [
    ("CHISQ", "core-chi-square-tests"),
    ("CORR", "core-correlations"),
    ("PHI", "core-phi-cramer"),
    ("CC", "core-contingency"),
    ("LAMBDA", "Lambda"),
    ("UC", "core-uncertainty"),
    ("GAMMA", "Gamma"),
    ("D", "core-somers-d"),
    ("BTAU", "core-kendall-tau-b"),
    ("CTAU", "core-kendall-tau-c"),
    ("ETA", "Eta"),
    ("KAPPA", "Kappa"),
    ("RISK", "core-risk"),
    ("MCNEMAR", "McNemar"),
    ("CMH", "core-cmh"),
];

/// The place of CMH in `CROSSTABS_STATISTICS`: the last, which `syntax` relies on.
pub const CROSSTABS_CMH: usize = CROSSTABS_STATISTICS.len() - 1;

#[derive(Clone, PartialEq, Debug)]
pub struct Crosstabs {
    pub rows: Vec<String>,
    pub columns: Vec<String>,
    pub layers: Vec<String>,
    /// One flag per entry of `CROSSTABS_CELLS`.
    pub cells: [bool; 10],
    /// One flag per entry of `CROSSTABS_STATISTICS`.
    pub statistics: [bool; 15],
    /// The common odds ratio CMH tests against.
    pub cmh_odds: String,
    pub bootstrap: Bootstrap,
    /// How the significance of the tests is found: asymptotic only, Monte Carlo or exact.
    pub method: CrosstabsMethod,
    /// Monte Carlo: the confidence level in percent and the number of samples.
    pub mc_level: String,
    pub mc_samples: String,
    /// Exact: the most minutes per table, 0 for no limit.
    pub exact_minutes: String,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum CrosstabsMethod {
    #[default]
    Asymptotic,
    MonteCarlo,
    Exact,
}

impl Default for Crosstabs {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            columns: Vec::new(),
            layers: Vec::new(),
            cells: [
                true, false, false, false, false, false, false, false, false, false,
            ],
            statistics: [false; 15],
            cmh_odds: "1".into(),
            bootstrap: Default::default(),
            method: CrosstabsMethod::Asymptotic,
            mc_level: "99".into(),
            mc_samples: "10000".into(),
            exact_minutes: "5".into(),
        }
    }
}

impl Crosstabs {
    pub fn syntax(&self) -> Result<String, String> {
        let mut text = format!(
            "CROSSTABS /TABLES={} BY {}",
            names(&self.rows, t("core-rows"))?,
            names(&self.columns, t("core-columns"))?
        );
        if !self.layers.is_empty() {
            text.push_str(&format!(" BY {}", self.layers.join(" ")));
        }
        let cells: Vec<&str> = CROSSTABS_CELLS
            .iter()
            .zip(self.cells)
            .filter_map(|((keyword, _), on)| on.then_some(*keyword))
            .collect();
        let cells = if cells.is_empty() {
            "NONE".to_string()
        } else {
            cells.join(" ")
        };
        text.push_str(&format!("\n  /CELLS={cells}"));
        let mut statistics: Vec<String> = CROSSTABS_STATISTICS
            .iter()
            .zip(self.statistics)
            .filter(|(_, on)| *on)
            .map(|((keyword, _), _)| keyword.to_string())
            .collect();
        if self.statistics[CROSSTABS_CMH] {
            let odds = self.cmh_odds.trim().parse::<f64>().ok();
            match odds.filter(|n| n.is_finite() && *n > 0.0) {
                Some(1.0) => {}
                Some(n) => *statistics.last_mut().unwrap() = format!("CMH({})", number(n)),
                None => return Err(t("core-odds-above-zero").into()),
            }
        }
        if !statistics.is_empty() {
            text.push_str(&format!("\n  /STATISTICS={}", statistics.join(" ")));
        }
        match self.method {
            CrosstabsMethod::Asymptotic => {}
            CrosstabsMethod::MonteCarlo => {
                text.push_str("\n  /METHOD=MC");
                let level = self.mc_level.trim().parse::<f64>().ok();
                match level.filter(|l| *l > 0.0 && *l < 100.0) {
                    Some(99.0) => {}
                    Some(l) => text.push_str(&format!(" CIN({})", number(l))),
                    None => {
                        return Err(t("core-confidence-range").into());
                    }
                }
                match whole(&self.mc_samples, 1, t("core-number-of-samples"))? {
                    None | Some(10000) => {}
                    Some(n) => text.push_str(&format!(" SAMPLES({n})")),
                }
            }
            CrosstabsMethod::Exact => {
                text.push_str("\n  /METHOD=EXACT");
                match whole(&self.exact_minutes, 0, t("core-time-limit"))? {
                    None | Some(5) => {}
                    Some(n) => text.push_str(&format!(" TIMER({n})")),
                }
            }
        }
        text.push('.');
        Ok(text)
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Adjust {
    #[default]
    Bonferroni,
    BenjaminiHochberg,
    None,
}

impl Adjust {
    pub const ALL: [Adjust; 3] = [Adjust::Bonferroni, Adjust::BenjaminiHochberg, Adjust::None];

    pub fn keyword(self) -> &'static str {
        match self {
            Adjust::Bonferroni => "BONFERRONI",
            Adjust::BenjaminiHochberg => "BH",
            Adjust::None => "NONE",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Adjust::Bonferroni => "Bonferroni",
            Adjust::BenjaminiHochberg => "Benjamini-Hochberg",
            Adjust::None => t("core-no-adjustment"),
        }
    }
}

/// Where the column comparison tests of Custom Tables put their letters.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Letters {
    #[default]
    Separate,
    /// In the main table, letters that columns share unless they differ.
    Apa,
    /// In the main table, the keys of the columns that differ.
    Simple,
}

impl Letters {
    pub const ALL: [Letters; 3] = [Letters::Separate, Letters::Apa, Letters::Simple];

    fn options(self) -> &'static str {
        match self {
            Letters::Separate => "",
            Letters::Apa => " MERGE=YES",
            Letters::Simple => " MERGE=YES STYLE=SIMPLE",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Letters::Separate => t("core-letters-separate"),
            Letters::Apa => t("core-letters-apa"),
            Letters::Simple => t("core-letters-simple"),
        }
    }
}

/// A subtotal over some categories of a variable, which are given as syntax literals.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Subtotal {
    pub label: String,
    pub values: Vec<String>,
}

/// The categories of one variable in Custom Tables: their order, totals and subtotals.
#[derive(Clone, PartialEq, Debug)]
pub struct Categories {
    pub variable: String,
    pub descending: bool,
    /// What the categories are sorted by: empty for their values, LABEL, COUNT or MEAN(var).
    /// Not with subtotals, which list the categories in their own order.
    pub key: String,
    pub total: bool,
    pub total_label: String,
    /// Totals and subtotals before the categories they sum instead of after.
    pub before: bool,
    pub subtotals: Vec<Subtotal>,
    /// Show the subtotals in place of the categories they sum.
    pub hide_sources: bool,
    /// Show the user-missing values as categories.
    pub missing: bool,
    /// With subtotals: show the categories that no subtotal names.
    pub other: bool,
}

impl Categories {
    pub fn new(variable: &str, total: bool) -> Self {
        Self {
            variable: variable.to_string(),
            descending: false,
            key: String::new(),
            total,
            total_label: String::new(),
            before: false,
            subtotals: Vec::new(),
            hide_sources: false,
            missing: false,
            other: true,
        }
    }

    /// The /CATEGORIES subcommand, or nothing when every choice is the default.
    pub fn syntax(&self) -> Result<String, String> {
        let mut text = String::new();
        if self.subtotals.is_empty() {
            if self.descending {
                text.push_str(" ORDER=D");
            }
            if !self.key.is_empty() {
                text.push_str(&format!(" KEY={}", self.key));
            }
            if self.missing {
                text.push_str(" MISSING=INCLUDE");
            }
        } else {
            let keyword = if self.hide_sources {
                "HSUBTOTAL"
            } else {
                "SUBTOTAL"
            };
            // the categories no subtotal names stay outside every subtotal: after the last one,
            // or before the first when a subtotal sums the categories after it
            let rest: Vec<String> = [(self.other, "OTHERNM"), (self.missing, "MISSING")]
                .into_iter()
                .filter(|(on, _)| *on)
                .map(|(_, item)| item.to_string())
                .collect();
            let mut items = Vec::new();
            if self.before {
                items.extend(rest.iter().cloned());
            }
            for subtotal in &self.subtotals {
                if subtotal.values.is_empty() {
                    return Err(t("core-subtotal-empty").into());
                }
                let label = match subtotal.label.trim() {
                    "" => "Subtotal",
                    label => label,
                };
                let item = format!("{keyword}={}", quote(label));
                if self.before {
                    items.push(item);
                    items.extend(subtotal.values.iter().cloned());
                } else {
                    items.extend(subtotal.values.iter().cloned());
                    items.push(item);
                }
            }
            if !self.before {
                items.extend(rest);
            }
            text.push_str(&format!(" [{}]", items.join(", ")));
        }
        if self.total {
            text.push_str(" TOTAL=YES");
            let label = self.total_label.trim();
            if !label.is_empty() && label != "Total" {
                text.push_str(&format!(" LABEL={}", quote(label)));
            }
        }
        if self.before && (self.total || !self.subtotals.is_empty()) {
            text.push_str(" POSITION=BEFORE");
        }
        Ok(if text.is_empty() {
            text
        } else {
            format!("\n  /CATEGORIES VARIABLES={}{text}", self.variable)
        })
    }
}

/// A simple custom table: categorical variables and multiple response sets ($name) stacked in
/// the rows and the columns, scale variables whose means are shown in the rows, and stacked
/// layer variables that give a table for each of their categories.
#[derive(Clone, PartialEq, Debug)]
pub struct CustomTables {
    pub rows: Vec<String>,
    pub columns: Vec<String>,
    pub scale_rows: Vec<String>,
    pub layers: Vec<String>,
    pub count: bool,
    /// The effective base (ECOUNT), which differs from the count with an effective base weight.
    pub effective_count: bool,
    /// The weight variable of the effective base (/WEIGHT VARIABLE); empty for none.
    pub effective_weight: String,
    /// The categories of the variables that have their own settings; the others follow `totals`.
    pub categories: Vec<Categories>,
    pub column_percent: bool,
    pub row_percent: bool,
    pub mean: bool,
    pub totals: bool,
    pub chi_square: bool,
    pub compare_proportions: bool,
    pub compare_means: bool,
    pub alpha: String,
    pub adjust: Adjust,
    pub letters: Letters,
    pub hide_small_counts: bool,
    pub small_count: String,
}

impl Default for CustomTables {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            columns: Vec::new(),
            scale_rows: Vec::new(),
            layers: Vec::new(),
            count: true,
            effective_count: false,
            effective_weight: String::new(),
            categories: Vec::new(),
            column_percent: false,
            row_percent: false,
            mean: true,
            totals: false,
            chi_square: false,
            compare_proportions: false,
            compare_means: false,
            alpha: "0.05".into(),
            adjust: Adjust::Bonferroni,
            letters: Letters::Separate,
            hide_small_counts: false,
            small_count: "5".into(),
        }
    }
}

impl CustomTables {
    pub fn syntax(&self) -> Result<String, String> {
        if self.rows.is_empty() && self.scale_rows.is_empty() {
            return Err(t("core-ctables-empty").into());
        }
        let mut summaries = Vec::new();
        for (on, function) in [
            (self.count, "COUNT"),
            (self.effective_count, "ECOUNT"),
            (self.column_percent, "COLPCT.COUNT PCT40.1"),
            (self.row_percent, "ROWPCT.COUNT PCT40.1"),
        ] {
            if on {
                summaries.push(function);
            }
        }
        if !self.rows.is_empty() && summaries.is_empty() {
            return Err(t("core-ctables-no-summary").into());
        }
        if !self.scale_rows.is_empty() && !self.mean {
            return Err(t("core-ctables-need-mean").into());
        }
        if self.scale_rows.iter().any(|name| is_set(name)) {
            return Err(t("core-ctables-set-mean").into());
        }
        let summary = summaries.join(", ");
        let mut rows: Vec<String> = self
            .rows
            .iter()
            .map(|name| format!("{} [{summary}]", categorical(name)))
            .collect();
        rows.extend(
            self.scale_rows
                .iter()
                .map(|name| format!("{name} [S] [MEAN]")),
        );
        let mut text = String::from("CTABLES");
        if self.hide_small_counts {
            let below = self
                .small_count
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|n| *n >= 2)
                .ok_or(t("core-ctables-hide-below"))?;
            text.push_str("\n  /HIDESMALLCOUNTS");
            if below != 5 {
                text.push_str(&format!(" COUNT={below}"));
            }
        }
        let weight = self.effective_weight.trim();
        if !weight.is_empty() {
            text.push_str(&format!("\n  /WEIGHT VARIABLE={weight}"));
        }
        text.push_str(&format!("\n  /TABLE {}", rows.join(" + ")));
        let stack = |names: &[String]| {
            names
                .iter()
                .map(|n| categorical(n))
                .collect::<Vec<_>>()
                .join(" + ")
        };
        if !self.columns.is_empty() || !self.layers.is_empty() {
            text.push_str(" BY");
            if !self.columns.is_empty() {
                text.push_str(&format!(" {}", stack(&self.columns)));
            }
        }
        if !self.layers.is_empty() {
            text.push_str(&format!(" BY {}", stack(&self.layers)));
        }
        let own = |name: &str| self.categories.iter().any(|c| c.variable == name);
        let categorical: Vec<&str> = self
            .rows
            .iter()
            .chain(&self.columns)
            .map(String::as_str)
            .filter(|name| !own(name))
            .collect();
        if self.totals && !categorical.is_empty() {
            text.push_str(&format!(
                "\n  /CATEGORIES VARIABLES={} TOTAL=YES",
                categorical.join(" ")
            ));
        }
        for categories in &self.categories {
            // settings of a variable taken out of the table again are left out
            let name = categories.variable.as_str();
            if self
                .rows
                .iter()
                .chain(&self.columns)
                .chain(&self.layers)
                .any(|n| n == name)
            {
                text.push_str(&categories.syntax()?);
            }
        }
        let tests = self.chi_square || self.compare_proportions || self.compare_means;
        if tests {
            if self.columns.is_empty() {
                return Err(t("core-ctables-tests-columns").into());
            }
            let alpha = probability(&self.alpha)?;
            let adjust = self.adjust.keyword();
            let letters = self.letters.options();
            if (self.chi_square || self.compare_proportions) && self.rows.is_empty() {
                return Err(t("core-ctables-tests-rows").into());
            }
            if self.chi_square {
                text.push_str(&format!("\n  /SIGTEST TYPE=CHISQUARE ALPHA={alpha}"));
            }
            if self.compare_proportions {
                text.push_str(&format!(
                    "\n  /COMPARETEST TYPE=PROP ALPHA={alpha} ADJUST={adjust}{letters}"
                ));
            }
            if self.compare_means {
                if self.scale_rows.is_empty() {
                    return Err(t("core-ctables-test-means").into());
                }
                text.push_str(&format!(
                    "\n  /COMPARETEST TYPE=MEAN ALPHA={alpha} ADJUST={adjust}{letters}"
                ));
            }
        }
        text.push('.');
        Ok(text)
    }
}

/// A multiple response set: its name starts with $.
pub fn is_set(name: &str) -> bool {
    name.starts_with('$')
}

/// A variable forced to be categorical in CTABLES; a set is categorical already.
fn categorical(name: &str) -> String {
    if is_set(name) {
        name.to_string()
    } else {
        format!("{name} [C]")
    }
}

/// COMPUTE, or IF when a condition is given.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Compute {
    pub target: String,
    pub expression: String,
    pub condition: String,
}

/// User text that goes into a command as it is: trimmed, without a closing period that would
/// end the command early.
pub fn clause(text: &str) -> &str {
    let text = text.trim();
    text.strip_suffix('.').unwrap_or(text).trim_end()
}

impl Compute {
    pub fn syntax(&self) -> Result<String, String> {
        let target = self.target.trim();
        if target.is_empty() {
            return Err(t("core-give-target").into());
        }
        let expression = clause(&self.expression);
        if expression.is_empty() {
            return Err(t("core-give-expression").into());
        }
        Ok(match clause(&self.condition) {
            "" => format!("COMPUTE {target} = {expression}."),
            condition => format!("IF ({condition}) {target} = {expression}."),
        })
    }
}

/// The old values of one recode rule.
#[derive(Clone, PartialEq, Debug)]
pub enum OldValue {
    Value(String),
    Range(String, String),
    LowestThru(String),
    ThruHighest(String),
    Missing,
    SystemMissing,
    Else,
}

impl OldValue {
    /// Names for the choice in the dialog, in the order of `OldValue::from_choice`.
    pub const CHOICES: [&str; 7] = [
        "core-value",
        "core-range",
        "core-lowest-through",
        "core-through-highest",
        "core-any-missing",
        "core-system-missing",
        "core-all-other-values",
    ];

    pub fn from_choice(choice: usize, a: &str, b: &str) -> Self {
        let (a, b) = (a.to_string(), b.to_string());
        match choice {
            0 => OldValue::Value(a),
            1 => OldValue::Range(a, b),
            2 => OldValue::LowestThru(a),
            3 => OldValue::ThruHighest(a),
            4 => OldValue::Missing,
            5 => OldValue::SystemMissing,
            _ => OldValue::Else,
        }
    }

    pub fn syntax(&self, string: bool) -> Result<String, String> {
        let range = |text: &str| {
            if string {
                Err(t("core-ranges-numeric").to_string())
            } else {
                value(text, false)
            }
        };
        Ok(match self {
            OldValue::Value(v) => value(v, string)?,
            OldValue::Range(low, high) => format!("{} THRU {}", range(low)?, range(high)?),
            OldValue::LowestThru(high) => format!("LOWEST THRU {}", range(high)?),
            OldValue::ThruHighest(low) => format!("{} THRU HIGHEST", range(low)?),
            OldValue::Missing => "MISSING".into(),
            OldValue::SystemMissing => "SYSMIS".into(),
            OldValue::Else => "ELSE".into(),
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum NewValue {
    Value(String),
    SystemMissing,
    Copy,
}

impl NewValue {
    pub const CHOICES: [&str; 3] = ["core-value", "core-system-missing", "core-copy-old-value"];

    pub fn from_choice(choice: usize, a: &str) -> Self {
        match choice {
            0 => NewValue::Value(a.to_string()),
            1 => NewValue::SystemMissing,
            _ => NewValue::Copy,
        }
    }

    fn syntax(&self, string: bool) -> Result<String, String> {
        Ok(match self {
            NewValue::Value(v) => value(v, string)?,
            NewValue::SystemMissing => "SYSMIS".into(),
            NewValue::Copy => "COPY".into(),
        })
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct RecodeRule {
    pub old: OldValue,
    pub new: NewValue,
}

impl RecodeRule {
    /// The rule as the dialog lists it, which is also its syntax.
    pub fn syntax(&self, string: bool) -> Result<String, String> {
        Ok(format!(
            "({} = {})",
            self.old.syntax(string)?,
            self.new.syntax(string)?
        ))
    }
}

/// RECODE in place, or INTO new variables when `into` names them.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Recode {
    pub variables: Vec<String>,
    /// Target names separated by spaces, one per variable; empty to recode in place.
    pub into: String,
    pub rules: Vec<RecodeRule>,
}

impl Recode {
    /// `string` tells whether the variables are string variables, so values get quotes.
    pub fn syntax(&self, string: bool) -> Result<String, String> {
        let variables = names(&self.variables, t("core-variables"))?;
        if self.rules.is_empty() {
            return Err(t("core-add-a-rule").into());
        }
        let rules = self
            .rules
            .iter()
            .map(|rule| rule.syntax(string))
            .collect::<Result<Vec<_>, _>>()?;
        let mut text = format!("RECODE {variables} {}", rules.join(" "));
        let into: Vec<&str> = self.into.split_whitespace().collect();
        if !into.is_empty() {
            if into.len() != self.variables.len() {
                return Err(t_args(
                    "core-one-name-each",
                    &[
                        ("variables", self.variables.len().into()),
                        ("names", into.len().into()),
                    ],
                ));
            }
            text.push_str(&format!(" INTO {}", into.join(" ")));
        }
        text.push('.');
        Ok(text)
    }
}

/// COUNT: how many of the variables hold one of the values, per case, into a new variable.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Count {
    pub target: String,
    pub variables: Vec<String>,
    /// Any old value of Recode except "all other values".
    pub values: Vec<OldValue>,
}

impl Count {
    /// `string` tells whether the variables are string variables, so values get quotes.
    pub fn syntax(&self, string: bool) -> Result<String, String> {
        let target = self.target.trim();
        if target.is_empty() {
            return Err(t("core-give-target").into());
        }
        let variables = names(&self.variables, t("core-variables"))?;
        if self.values.is_empty() {
            return Err(t("core-add-a-value").into());
        }
        let values = self
            .values
            .iter()
            .map(|v| match v {
                OldValue::Else => Err(t("core-else-not-counted").to_string()),
                v => v.syntax(string),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(format!(
            "COUNT {target} = {variables} ({}).",
            values.join(" ")
        ))
    }
}

/// Keyword and label of every RANK function but NTILES, in the order shown.
pub const RANK_FUNCTIONS: [(&str, &str); 7] = [
    ("RANK", "core-rank"),
    ("RFRACTION", "core-fractional-rank"),
    ("PERCENT", "core-fractional-rank-pct"),
    ("PROPORTION", "core-proportion-estimate"),
    ("N", "core-sum-case-weights"),
    ("SAVAGE", "core-savage-score"),
    ("NORMAL", "core-normal-score"),
];

/// Keyword and label of every way RANK handles ties, the default first.
pub const RANK_TIES: [(&str, &str); 4] = [
    ("MEAN", "core-mean-rank"),
    ("LOW", "core-lowest-rank"),
    ("HIGH", "core-highest-rank"),
    ("CONDENSE", "core-consecutive-ranks"),
];

/// Keyword and label of every proportion formula, the default first.
pub const RANK_FRACTIONS: [(&str, &str); 4] = [
    ("BLOM", "Blom"),
    ("TUKEY", "Tukey"),
    ("RANKIT", "Rankit"),
    ("VW", "Van der Waerden"),
];

/// RANK: ranks and related scores of numeric variables, as new variables.
#[derive(Clone, PartialEq, Debug)]
pub struct Rank {
    pub variables: Vec<String>,
    /// Rank 1 goes to the largest value (D) instead of the smallest.
    pub descending: bool,
    /// Ranks within the groups of these variables.
    pub by: Vec<String>,
    /// One flag per entry of `RANK_FUNCTIONS`.
    pub functions: [bool; 7],
    /// Percentile groups (NTILES), with their number.
    pub ntiles: bool,
    pub groups: String,
    /// New names per function, `RANK_FUNCTIONS` and then NTILES, separated by blanks; empty
    /// for the default names.
    pub into: [String; 8],
    /// Index into `RANK_TIES`.
    pub ties: usize,
    /// Index into `RANK_FRACTIONS`.
    pub fraction: usize,
    /// The summary table of the new variables.
    pub print: bool,
    /// User-missing values are ranked too.
    pub include_missing: bool,
}

impl Default for Rank {
    fn default() -> Self {
        Self {
            variables: Vec::new(),
            descending: false,
            by: Vec::new(),
            functions: [true, false, false, false, false, false, false],
            ntiles: false,
            groups: "4".into(),
            into: Default::default(),
            ties: 0,
            fraction: 0,
            print: true,
            include_missing: false,
        }
    }
}

impl Rank {
    /// Whether a chosen function uses the proportion formula: PROPORTION or NORMAL.
    pub fn uses_fraction(&self) -> bool {
        self.functions[3] || self.functions[6]
    }

    pub fn syntax(&self) -> Result<String, String> {
        let mut text = format!(
            "RANK VARIABLES={}",
            names(&self.variables, t("core-variables"))?
        );
        if self.descending {
            text.push_str(" (D)");
        }
        if !self.by.is_empty() {
            text.push_str(&format!(" BY {}", self.by.join(" ")));
        }
        let mut functions: Vec<(String, &str, &String)> = RANK_FUNCTIONS
            .iter()
            .zip(self.functions)
            .zip(&self.into)
            .filter(|((_, on), _)| *on)
            .map(|(((keyword, label), _), into)| (keyword.to_string(), *label, into))
            .collect();
        if self.ntiles {
            let groups =
                whole(&self.groups, 2, t("core-number-of-groups"))?.ok_or(t("core-give-ntiles"))?;
            functions.push((
                format!("NTILES({groups})"),
                "core-percentile-groups-label",
                &self.into[7],
            ));
        }
        if functions.is_empty() {
            return Err(t("core-choose-function").into());
        }
        // RANK alone with its default names is what RANK does without a function
        let only_rank = functions.len() == 1 && self.functions[0] && self.into[0].trim().is_empty();
        for (keyword, label, into) in functions.iter().filter(|_| !only_rank) {
            let into: Vec<&str> = into.split_whitespace().collect();
            if into.len() > self.variables.len() {
                return Err(t_args(
                    "core-too-many-names",
                    &[
                        ("function", t(label).into()),
                        ("names", into.len().into()),
                        ("variables", self.variables.len().into()),
                    ],
                ));
            }
            text.push_str(&format!("\n  /{keyword}"));
            if !into.is_empty() {
                text.push_str(&format!(" INTO {}", into.join(" ")));
            }
        }
        if self.ties > 0 {
            text.push_str(&format!("\n  /TIES={}", RANK_TIES[self.ties].0));
        }
        if self.fraction > 0 && self.uses_fraction() {
            text.push_str(&format!(
                "\n  /FRACTION={}",
                RANK_FRACTIONS[self.fraction].0
            ));
        }
        if !self.print {
            text.push_str("\n  /PRINT=NO");
        }
        if self.include_missing {
            text.push_str("\n  /MISSING=INCLUDE");
        }
        text.push('.');
        Ok(text)
    }
}

/// AUTORECODE: the values of each variable as consecutive whole numbers in a new variable,
/// labelled with the old values.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Autorecode {
    pub variables: Vec<String>,
    /// New names separated by blanks, one per variable.
    pub into: String,
    /// The largest value gets 1.
    pub descending: bool,
    /// One scheme for all the variables.
    pub group: bool,
    /// Blank strings become a missing value.
    pub blank_missing: bool,
    /// A table of old and new values.
    pub print: bool,
}

impl Autorecode {
    pub fn syntax(&self) -> Result<String, String> {
        let variables = names(&self.variables, t("core-variables"))?;
        let into: Vec<&str> = self.into.split_whitespace().collect();
        if into.len() != self.variables.len() {
            return Err(t_args(
                "core-one-name-each",
                &[
                    ("variables", self.variables.len().into()),
                    ("names", into.len().into()),
                ],
            ));
        }
        let mut text = format!(
            "AUTORECODE VARIABLES={variables}\n  /INTO {}",
            into.join(" ")
        );
        for (on, subcommand) in [
            (self.blank_missing, "BLANK=MISSING"),
            (self.group, "GROUP"),
            (self.descending, "DESCENDING"),
            (self.print, "PRINT"),
        ] {
            if on {
                text.push_str(&format!("\n  /{subcommand}"));
            }
        }
        text.push('.');
        Ok(text)
    }
}

/// A variable label for a new variable made by Compute or Recode, as its own command.
pub fn label_command(name: &str, label: &str) -> Option<String> {
    let label = label.trim();
    (!label.is_empty()).then(|| format!("VARIABLE LABELS {} {}.", name.trim(), quote(label)))
}

/// What the dialog tests share: every test runs the syntax it builds through the engine, to
/// prove the engine takes it.
#[cfg(test)]
pub(crate) mod testing {
    use crate::syntax_text::quote;
    use statscraft_data::Dataset;
    use statscraft_engine::session::Session;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, OnceLock};

    pub fn v(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    pub fn s(text: &str) -> String {
        text.to_string()
    }

    /// A folder of a test's own in the temporary folder, removed when it is dropped, also when
    /// the test fails. It stands for its path: `join`, `display` and `&dir` where a path is
    /// wanted.
    pub struct TempDir(std::path::PathBuf);

    impl TempDir {
        /// The name holds the tag, the process id and a number, so tests never share a folder.
        pub fn new(tag: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "statscraft-gui-{tag}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl std::ops::Deref for TempDir {
        type Target = std::path::Path;

        fn deref(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The path of a file in tests/fixtures.
    pub fn fixture(name: &str) -> String {
        format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
    }

    /// A session over a dataset read once: every call gets a copy, so no test sees another's
    /// changes, and the file is not read and parsed again for each of hundreds of tests.
    fn cached(key: &str, read: impl FnOnce() -> Dataset) -> Session {
        static CACHE: OnceLock<Mutex<HashMap<String, Dataset>>> = OnceLock::new();
        let mut cache = CACHE
            .get_or_init(Default::default)
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let data = cache.entry(key.to_string()).or_insert_with(read).clone();
        Session::with_dataset(Some(data))
    }

    /// Our synthetic panel: 30 people, each measured in up to four waves.
    pub fn waves() -> Session {
        cached("waves", || {
            let csv = include_str!("../../../tests/fixtures/mixed_waves.csv");
            let rows: Vec<&str> = csv.lines().skip(1).collect();
            let mut session = Session::default();
            session
                .run(
                    &format!(
                        "DATA LIST LIST(\",\") /person arm wave dose level.\nBEGIN DATA\n{}\nEND DATA.",
                        rows.join("\n")
                    ),
                    None,
                )
                .unwrap();
            session.dataset().unwrap().clone()
        })
    }

    /// A session with a fixture open.
    pub fn open(name: &str) -> Session {
        cached(name, || {
            let mut session = Session::default();
            session
                .run(&format!("GET FILE={}.", quote(&fixture(name))), None)
                .unwrap();
            session.dataset().unwrap().clone()
        })
    }

    /// Runs the syntax in the session and returns the number of tables it made.
    pub fn run_in(session: &mut Session, syntax: &str) -> usize {
        let result = session
            .run(syntax, None)
            .unwrap_or_else(|e| panic!("{syntax}\n{e:?}"));
        result.commands.iter().map(|o| o.tables.len()).sum()
    }

    /// Runs the syntax on the survey file and returns the number of tables it made.
    pub fn runs(syntax: &str) -> usize {
        run_in(&mut open("survey_basic.sav"), syntax)
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{open, run_in, runs, v};
    use super::*;

    /// The texts between quotes of Rust code, leaving out comments and the character literal
    /// '"'; an escaped quote does not end a text. (A raw string with a quote in it is not
    /// handled: the dialog files have none.)
    fn string_literals(code: &str) -> Vec<&str> {
        let bytes = code.as_bytes();
        let (mut out, mut i) = (Vec::new(), 0);
        while i < bytes.len() {
            match bytes[i] {
                b'/' if bytes.get(i + 1) == Some(&b'/') => {
                    while i < bytes.len() && bytes[i] != b'\n' {
                        i += 1;
                    }
                }
                b'\'' if bytes.get(i + 1) == Some(&b'"') && bytes.get(i + 2) == Some(&b'\'') => {
                    i += 3;
                }
                b'"' => {
                    let start = i + 1;
                    i = start;
                    while i < bytes.len() && bytes[i] != b'"' {
                        i += if bytes[i] == b'\\' { 2 } else { 1 };
                    }
                    out.push(&code[start..i.min(bytes.len())]);
                    i += 1;
                }
                _ => i += 1,
            }
        }
        out
    }

    /// The option tables of the window's own dialogs hold catalog keys where they hold no
    /// ready text; each key is in the English catalog (`t` gives the key back for one that is
    /// not).
    #[test]
    fn every_key_in_the_option_tables_is_in_the_catalog() {
        use crate::{data_dialogs, data_tools_dialog, edits, oms_dialog};
        let pairs = |t: &[(&'static str, &'static str)]| t.iter().map(|p| p.1).collect::<Vec<_>>();
        let lists = [
            pairs(&FREQUENCIES_STATISTICS),
            pairs(&FREQUENCIES_ORDERS),
            pairs(&DESCRIPTIVES_STATISTICS),
            pairs(&DESCRIPTIVES_ORDERS),
            pairs(&CROSSTABS_CELLS),
            pairs(&CROSSTABS_STATISTICS),
            pairs(&RANK_FUNCTIONS),
            pairs(&RANK_TIES),
            pairs(&RANK_FRACTIONS),
            OldValue::CHOICES.to_vec(),
            NewValue::CHOICES.to_vec(),
            pairs(&data_dialogs::AGGREGATE_FUNCTIONS),
            data_dialogs::EXPORT_NAMES.to_vec(),
            pairs(&data_dialogs::SORT_VARIABLES_KEYS),
            pairs(&data_tools_dialog::VALIDATE_SAVE),
            pairs(&data_tools_dialog::COMPARE_PROPERTIES),
            data_tools_dialog::COPY_VARINFO.map(|e| e.1).to_vec(),
            data_tools_dialog::COPY_FILEINFO.map(|e| e.1).to_vec(),
            pairs(&oms_dialog::OMS_KINDS),
            oms_dialog::OMS_FORMATS.map(|e| e.1).to_vec(),
            edits::FORMAT_KINDS.iter().map(|k| k.label).collect(),
            vec!["core-percentile-groups-label"],
        ];
        // a key is lowercase letters, digits and hyphens with a hyphen in it; an entry that holds
        // ready text is not one
        let is_key = |s: &str| {
            s.contains('-')
                && s.starts_with(|c: char| c.is_ascii_lowercase())
                && s.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        };
        let keys: Vec<&str> = lists.concat().into_iter().filter(|s| is_key(s)).collect();
        assert!(keys.len() > 100, "only {} keys", keys.len());
        for key in keys {
            assert_ne!(crate::i18n::t(key), key, "{key} is not in the catalog");
        }
        // the tables of every dialog file, not only the ones listed above: each text of the
        // code of a *dialog*.rs file (before its tests) that is shaped like a key is in the
        // catalog. The files are the ones in the folder, so a new dialog is checked at once.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let (mut files, mut found) = (0, 0);
        let mut missing = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if !name.ends_with(".rs") || !name.contains("dialog") {
                continue;
            }
            let source = std::fs::read_to_string(&path).unwrap();
            let code = source.split("#[cfg(test)]").next().unwrap();
            files += 1;
            for text in string_literals(code).into_iter().filter(|s| is_key(s)) {
                found += 1;
                // `t` wants a key that lives for the whole run
                let key: &'static str = Box::leak(text.to_string().into_boxed_str());
                if crate::i18n::t(key) == key {
                    missing.push(format!("{name}: {text}"));
                }
            }
        }
        assert!(files > 30, "only {files} dialog files");
        assert!(found > 500, "only {found} keys in them");
        assert!(
            missing.is_empty(),
            "not in the catalog:\n{}",
            missing.join("\n")
        );
    }

    #[test]
    fn a_new_variable_starts_from_its_labelled_values_without_missing_codes() {
        let mut session = open("survey_basic.sav");
        session
            .run(
                "MISSING VALUES q1_satisfaction (98, 99).
                 VALUE LABELS age 18 'Youngest' 20.5 'Half' 90 'Oldest'.",
                None,
            )
            .unwrap();
        let data = session.dataset().unwrap();
        let range = |name: &str| {
            let (min, max) = labelled_range(data, name);
            format!("{min}..{max}")
        };
        // 98 and 99 are labelled but user-missing
        assert_eq!(range("q1_satisfaction"), "1..5");
        assert_eq!(range("region"), "1..5");
        // a label of a fraction is no category value
        assert_eq!(range("age"), "18..90");
        assert_eq!(range("monthly_spend"), "..");
        assert_eq!(range("gone"), "..");
    }

    #[test]
    fn frequencies() {
        let mut d = Frequencies::default();
        assert_eq!(
            d.syntax().unwrap_err(),
            "add at least one variable to Variables"
        );
        d.variables = v(&["gender", "region"]);
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "FREQUENCIES VARIABLES=gender region.");
        assert_eq!(runs(&syntax), 2);
        d.statistics[1] = true;
        d.quartiles = true;
        d.tables = false;
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "FREQUENCIES VARIABLES=gender region\n  /FORMAT=NOTABLE\n  /STATISTICS=MEDIAN\n  /NTILES=4."
        );
        assert_eq!(runs(&syntax), 1);

        // the order and the limit apply only with tables
        d.order = 3;
        d.limit = "5".into();
        assert!(d.syntax().unwrap().contains("/FORMAT=NOTABLE\n"));
        d.tables = true;
        d.ntiles = " 10 ".into();
        d.percentiles = "5, 95 2.5".into();
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "FREQUENCIES VARIABLES=gender region\n  /FORMAT=LIMIT(5) DFREQ\n  \
             /STATISTICS=MEDIAN\n  /NTILES=4\n  /NTILES=10\n  /PERCENTILES=5 95 2.5."
        );
        assert_eq!(runs(&syntax), 3);
        d.order = 1;
        d.limit.clear();
        d.quartiles = false;
        d.ntiles.clear();
        d.percentiles.clear();
        d.statistics = [false; 9];
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "FREQUENCIES VARIABLES=gender region\n  /FORMAT=DVALUE."
        );
        assert_eq!(runs(&syntax), 2);

        for (field, text, error) in [
            (
                0,
                "0",
                "the most values of a table must be a whole number of at least 1",
            ),
            (
                1,
                "1",
                "the number of equal groups must be a whole number of at least 2",
            ),
            (
                2,
                "101",
                "the percentile \"101\" is not a number from 0 to 100",
            ),
        ] {
            let mut bad = d.clone();
            *[&mut bad.limit, &mut bad.ntiles, &mut bad.percentiles][field] = text.into();
            assert_eq!(bad.syntax().unwrap_err(), error);
        }
    }

    #[test]
    fn rank() {
        let mut d = Rank::default();
        assert_eq!(
            d.syntax().unwrap_err(),
            "add at least one variable to Variables"
        );
        d.variables = v(&["age"]);
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "RANK VARIABLES=age.");
        let mut session = open("survey_basic.sav");
        assert_eq!(run_in(&mut session, &syntax), 1);
        assert!(session.dataset().unwrap().variable("Rage").is_ok());

        d.variables = v(&["age", "monthly_spend"]);
        d.descending = true;
        d.by = v(&["region"]);
        d.into[0] = "age_rank".into();
        d.functions[6] = true;
        d.ntiles = true;
        d.groups = "5".into();
        d.into[7] = "age_q spend_q".into();
        d.ties = 3;
        d.fraction = 2;
        d.print = false;
        d.include_missing = true;
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "RANK VARIABLES=age monthly_spend (D) BY region\n  /RANK INTO age_rank\n  \
             /NORMAL\n  /NTILES(5) INTO age_q spend_q\n  /TIES=CONDENSE\n  /FRACTION=RANKIT\n  \
             /PRINT=NO\n  /MISSING=INCLUDE."
        );
        assert_eq!(run_in(&mut session, &syntax), 0);
        let data = session.dataset().unwrap();
        for name in ["age_rank", "age_q", "spend_q"] {
            assert!(data.variable(name).is_ok(), "{name}");
        }
        let groups: Vec<f64> = data
            .variable("age_q")
            .unwrap()
            .numeric()
            .unwrap()
            .iter()
            .flatten()
            .collect();
        assert!(groups.iter().all(|g| (1.0..=5.0).contains(g)));

        // the formula only goes with a function that uses it
        let mut plain = Rank {
            variables: v(&["age"]),
            fraction: 1,
            ..Default::default()
        };
        plain.functions[4] = true;
        let syntax = plain.syntax().unwrap();
        assert_eq!(syntax, "RANK VARIABLES=age\n  /RANK\n  /N.");
        runs(&syntax);
        plain.functions[3] = true;
        assert!(plain.syntax().unwrap().ends_with("/FRACTION=TUKEY."));
        runs(&plain.syntax().unwrap());

        d.functions = [false; 7];
        d.ntiles = false;
        assert_eq!(d.syntax().unwrap_err(), "choose at least one function");
        d.ntiles = true;
        d.groups = "1".into();
        assert_eq!(
            d.syntax().unwrap_err(),
            "the number of groups must be a whole number of at least 2"
        );
        d.groups = " ".into();
        assert_eq!(
            d.syntax().unwrap_err(),
            "give the number of percentile groups"
        );
        d.groups = "4".into();
        d.into[7] = "a b c".into();
        assert_eq!(
            d.syntax().unwrap_err(),
            "Percentile groups: 3 new names for 2 variables"
        );
    }

    #[test]
    fn autorecode() {
        let mut d = Autorecode::default();
        assert_eq!(
            d.syntax().unwrap_err(),
            "add at least one variable to Variables"
        );
        d.variables = v(&["plan"]);
        assert_eq!(
            d.syntax().unwrap_err(),
            "give one new name per variable: 1 variables, 0 names"
        );
        d.into = " plan_code ".into();
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "AUTORECODE VARIABLES=plan\n  /INTO plan_code.");
        let mut session = open("survey_basic.sav");
        assert_eq!(run_in(&mut session, &syntax), 0);
        let data = session.dataset().unwrap();
        let code = data.variable("plan_code").unwrap();
        assert!(!code.is_string() && !code.value_labels().is_empty());

        d.variables = v(&["q5_1", "q5_2"]);
        d.into = "c1 c2".into();
        d.blank_missing = true;
        d.group = true;
        d.descending = true;
        d.print = true;
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "AUTORECODE VARIABLES=q5_1 q5_2\n  /INTO c1 c2\n  /BLANK=MISSING\n  /GROUP\n  \
             /DESCENDING\n  /PRINT."
        );
        assert!(run_in(&mut session, &syntax) >= 1);
        assert!(session.dataset().unwrap().variable("c2").is_ok());
    }

    #[test]
    fn descriptives() {
        let mut d = Descriptives {
            variables: v(&["age", "monthly_spend"]),
            ..Default::default()
        };
        assert_eq!(
            d.syntax().unwrap(),
            "DESCRIPTIVES VARIABLES=age monthly_spend\n  /STATISTICS=MEAN STDDEV MINIMUM MAXIMUM."
        );
        d.statistics = [false; 10];
        assert_eq!(d.syntax().unwrap_err(), "choose at least one statistic");
        d.statistics[7] = true;
        d.statistics[9] = true;
        d.listwise = true;
        d.save_z_scores = true;
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "DESCRIPTIVES VARIABLES=age monthly_spend\n  /STATISTICS=SUM KURTOSIS\n  /MISSING=LISTWISE\n  /SAVE."
        );
        assert_eq!(runs(&syntax), 1);
        for (order, sort) in [(1, "NAME (A)"), (2, "MEAN (A)"), (3, "MEAN (D)")] {
            d.order = order;
            let syntax = d.syntax().unwrap();
            assert!(syntax.contains(&format!("KURTOSIS\n  /SORT={sort}\n  /MISSING")));
            assert_eq!(runs(&syntax), 1);
        }
    }

    #[test]
    fn crosstabs() {
        let mut d = Crosstabs {
            rows: v(&["region"]),
            ..Default::default()
        };
        assert_eq!(
            d.syntax().unwrap_err(),
            "add at least one variable to Columns"
        );
        d.columns = v(&["gender"]);
        assert_eq!(
            d.syntax().unwrap(),
            "CROSSTABS /TABLES=region BY gender\n  /CELLS=COUNT."
        );
        d.layers = v(&["plan"]);
        d.cells = [
            true, true, true, false, true, false, false, true, false, false,
        ];
        d.statistics[0] = true;
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "CROSSTABS /TABLES=region BY gender BY plan\n  /CELLS=COUNT ROW COLUMN EXPECTED ASRESID\n  /STATISTICS=CHISQ."
        );
        assert!(runs(&syntax) >= 2);
        // the column proportions tests
        d.cells[9] = true;
        let syntax = d.syntax().unwrap();
        assert!(syntax.contains("/CELLS=COUNT ROW COLUMN EXPECTED ASRESID BPROP\n"));
        assert!(runs(&syntax) >= 2);
        assert_eq!(CROSSTABS_STATISTICS[CROSSTABS_CMH].0, "CMH");
        d.statistics = [true; 15];
        d.cmh_odds = "0".into();
        assert_eq!(
            d.syntax().unwrap_err(),
            "the common odds ratio must be a number above 0"
        );
        d.cmh_odds = "2.5".into();
        // the significance by Monte Carlo or exactly
        d.method = CrosstabsMethod::MonteCarlo;
        d.mc_samples = "500".into();
        assert!(
            d.syntax()
                .unwrap()
                .ends_with("\n  /METHOD=MC SAMPLES(500).")
        );
        d.mc_level = "100".into();
        assert!(d.syntax().is_err());
        d.method = CrosstabsMethod::Exact;
        d.exact_minutes = "0".into();
        assert!(d.syntax().unwrap().ends_with("\n  /METHOD=EXACT TIMER(0)."));
        d.method = CrosstabsMethod::Asymptotic;
        let syntax = d.syntax().unwrap();
        assert!(syntax.ends_with(
            "/STATISTICS=CHISQ CORR PHI CC LAMBDA UC GAMMA D BTAU CTAU ETA KAPPA RISK MCNEMAR CMH(2.5)."
        ));
        assert!(runs(&syntax) >= 2);
        d.cells = [false; 10];
        assert!(d.syntax().unwrap().contains("/CELLS=NONE"));
    }

    #[test]
    fn custom_tables_counts_and_percentages() {
        let mut d = CustomTables::default();
        assert_eq!(
            d.syntax().unwrap_err(),
            "add at least one variable to Rows or Means"
        );
        d.rows = v(&["region"]);
        assert_eq!(d.syntax().unwrap(), "CTABLES\n  /TABLE region [C] [COUNT].");
        d.rows = v(&["region", "q1_satisfaction"]);
        d.columns = v(&["gender"]);
        d.column_percent = true;
        d.row_percent = true;
        d.totals = true;
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "CTABLES\n  /TABLE region [C] [COUNT, COLPCT.COUNT PCT40.1, ROWPCT.COUNT PCT40.1] + \
             q1_satisfaction [C] [COUNT, COLPCT.COUNT PCT40.1, ROWPCT.COUNT PCT40.1] BY gender [C]\n  \
             /CATEGORIES VARIABLES=region q1_satisfaction gender TOTAL=YES."
        );
        assert_eq!(runs(&syntax), 1);
        d.count = false;
        d.column_percent = false;
        d.row_percent = false;
        assert_eq!(
            d.syntax().unwrap_err(),
            "choose count, effective count, column percentage or row percentage for the rows"
        );
    }

    #[test]
    fn custom_tables_means_and_tests() {
        let mut d = CustomTables {
            rows: v(&["region"]),
            scale_rows: v(&["age"]),
            column_percent: true,
            chi_square: true,
            compare_proportions: true,
            compare_means: true,
            ..Default::default()
        };
        assert_eq!(
            d.syntax().unwrap_err(),
            "significance tests need at least one variable in Columns"
        );
        d.columns = v(&["gender"]);
        d.alpha = "0.01".into();
        d.adjust = Adjust::BenjaminiHochberg;
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "CTABLES\n  /TABLE region [C] [COUNT, COLPCT.COUNT PCT40.1] + age [S] [MEAN] BY gender [C]\n  \
             /SIGTEST TYPE=CHISQUARE ALPHA=0.01\n  \
             /COMPARETEST TYPE=PROP ALPHA=0.01 ADJUST=BH\n  \
             /COMPARETEST TYPE=MEAN ALPHA=0.01 ADJUST=BH."
        );
        assert_eq!(runs(&syntax), 4);

        d.alpha = "5%".into();
        assert_eq!(
            d.syntax().unwrap_err(),
            "the significance level must be a number between 0 and 1"
        );
        d.alpha = "0.05".into();
        d.mean = false;
        assert_eq!(
            d.syntax().unwrap_err(),
            "variables under Means need the Mean statistic"
        );
        d.mean = true;
        d.scale_rows.clear();
        assert_eq!(
            d.syntax().unwrap_err(),
            "the test of means needs a variable under Means"
        );
        d.compare_means = false;
        d.rows.clear();
        d.scale_rows = v(&["age"]);
        assert_eq!(
            d.syntax().unwrap_err(),
            "chi-square and proportion tests need a variable in Rows"
        );
        d.chi_square = false;
        d.compare_proportions = false;
        d.compare_means = true;
        d.adjust = Adjust::None;
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "CTABLES\n  /TABLE age [S] [MEAN] BY gender [C]\n  /COMPARETEST TYPE=MEAN ALPHA=0.05 ADJUST=NONE."
        );
        assert_eq!(runs(&syntax), 2);
    }

    #[test]
    fn custom_tables_sets_layers_letters_and_small_counts() {
        let mut d = CustomTables {
            rows: v(&["$q5", "region"]),
            columns: v(&["gender"]),
            layers: v(&["$q6", "plan"]),
            column_percent: true,
            totals: true,
            ..Default::default()
        };
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "CTABLES\n  /TABLE $q5 [COUNT, COLPCT.COUNT PCT40.1] + region [C] [COUNT, COLPCT.COUNT PCT40.1] \
             BY gender [C] BY $q6 + plan [C]\n  \
             /CATEGORIES VARIABLES=$q5 region gender TOTAL=YES."
        );
        let mut session = open("survey_basic_phpwriter.sav");
        assert!(run_in(&mut session, &syntax) >= 2);

        // layers without columns, small counts hidden
        d.columns.clear();
        d.layers = v(&["gender"]);
        d.totals = false;
        d.hide_small_counts = true;
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "CTABLES\n  /HIDESMALLCOUNTS\n  /TABLE $q5 [COUNT, COLPCT.COUNT PCT40.1] + \
             region [C] [COUNT, COLPCT.COUNT PCT40.1] BY BY gender [C]."
        );
        assert!(run_in(&mut session, &syntax) >= 3);
        d.small_count = "1".into();
        assert_eq!(
            d.syntax().unwrap_err(),
            "hide counts below a whole number of 2 or more"
        );
        d.small_count = "10".into();
        assert!(d.syntax().unwrap().contains("/HIDESMALLCOUNTS COUNT=10\n"));

        // letters in the main table
        d.hide_small_counts = false;
        d.layers.clear();
        d.columns = v(&["gender"]);
        d.scale_rows = v(&["age"]);
        d.compare_proportions = true;
        d.compare_means = true;
        d.letters = Letters::Apa;
        let syntax = d.syntax().unwrap();
        assert!(syntax.ends_with(
            "/COMPARETEST TYPE=PROP ALPHA=0.05 ADJUST=BONFERRONI MERGE=YES\n  \
             /COMPARETEST TYPE=MEAN ALPHA=0.05 ADJUST=BONFERRONI MERGE=YES."
        ));
        assert!(run_in(&mut session, &syntax) >= 1);
        d.letters = Letters::Simple;
        let syntax = d.syntax().unwrap();
        assert!(syntax.ends_with("ADJUST=BONFERRONI MERGE=YES STYLE=SIMPLE."));
        assert!(run_in(&mut session, &syntax) >= 1);

        d.scale_rows = v(&["$q6"]);
        assert_eq!(
            d.syntax().unwrap_err(),
            "a multiple response set has no mean; put it in Rows"
        );
    }

    #[test]
    fn custom_tables_category_order_and_totals() {
        let mut d = CustomTables {
            rows: v(&["region"]),
            columns: v(&["gender"]),
            scale_rows: v(&["age"]),
            totals: true,
            ..Default::default()
        };
        // settings left at their defaults add nothing, and take the variable out of TOTAL=YES
        d.categories = vec![Categories::new("region", false)];
        assert_eq!(
            d.syntax().unwrap(),
            "CTABLES\n  /TABLE region [C] [COUNT] + age [S] [MEAN] BY gender [C]\n  \
             /CATEGORIES VARIABLES=gender TOTAL=YES."
        );
        let region = &mut d.categories[0];
        region.descending = true;
        region.key = "COUNT".into();
        region.missing = true;
        region.total = true;
        region.total_label = "All regions".into();
        region.before = true;
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "CTABLES\n  /TABLE region [C] [COUNT] + age [S] [MEAN] BY gender [C]\n  \
             /CATEGORIES VARIABLES=gender TOTAL=YES\n  \
             /CATEGORIES VARIABLES=region ORDER=D KEY=COUNT MISSING=INCLUDE TOTAL=YES \
             LABEL='All regions' POSITION=BEFORE."
        );
        assert_eq!(runs(&syntax), 1);
        d.categories[0].key = "MEAN(age)".into();
        d.categories[0].total_label = "Total".into();
        let syntax = d.syntax().unwrap();
        assert!(syntax.ends_with(
            "/CATEGORIES VARIABLES=region ORDER=D KEY=MEAN(age) MISSING=INCLUDE TOTAL=YES \
             POSITION=BEFORE."
        ));
        assert_eq!(runs(&syntax), 1);
        d.categories[0].key = "LABEL".into();
        assert_eq!(runs(&d.syntax().unwrap()), 1);
        // a variable taken out of the table again keeps its settings but adds nothing
        d.rows = v(&["q1_satisfaction"]);
        assert!(!d.syntax().unwrap().contains("VARIABLES=region"));
    }

    #[test]
    fn custom_tables_subtotals() {
        let subtotal = |label: &str, values: &[&str]| Subtotal {
            label: label.into(),
            values: v(values),
        };
        let mut categories = Categories::new("q1_satisfaction", true);
        categories.subtotals = vec![subtotal("Unhappy", &["1", "2"]), subtotal("", &["4", "5"])];
        let mut d = CustomTables {
            rows: v(&["q1_satisfaction"]),
            columns: v(&["gender"]),
            column_percent: true,
            categories: vec![categories],
            ..Default::default()
        };
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "CTABLES\n  /TABLE q1_satisfaction [C] [COUNT, COLPCT.COUNT PCT40.1] BY gender [C]\n  \
             /CATEGORIES VARIABLES=q1_satisfaction [1, 2, SUBTOTAL='Unhappy', 4, 5, \
             SUBTOTAL='Subtotal', OTHERNM] TOTAL=YES."
        );
        assert_eq!(runs(&syntax), 1);
        // order and sorting do not apply to an explicit list
        let q1 = &mut d.categories[0];
        q1.descending = true;
        q1.key = "COUNT".into();
        q1.hide_sources = true;
        q1.missing = true;
        q1.other = false;
        q1.before = true;
        let syntax = d.syntax().unwrap();
        assert!(syntax.ends_with(
            "/CATEGORIES VARIABLES=q1_satisfaction [MISSING, HSUBTOTAL='Unhappy', 1, 2, \
             HSUBTOTAL='Subtotal', 4, 5] TOTAL=YES POSITION=BEFORE."
        ));
        assert_eq!(runs(&syntax), 1);
        // a test compares the subtotals in place of the categories they hide
        d.compare_proportions = true;
        assert_eq!(runs(&d.syntax().unwrap()), 2);
        d.categories[0].subtotals.push(Subtotal::default());
        assert_eq!(
            d.syntax().unwrap_err(),
            "a subtotal needs at least one category"
        );

        // string values are listed as quoted literals
        let mut plan = Categories::new("plan", false);
        plan.subtotals = vec![subtotal("Paid", &["'PLUS'", "'PREMIUM'"])];
        let d = CustomTables {
            rows: v(&["plan"]),
            categories: vec![plan],
            ..Default::default()
        };
        let syntax = d.syntax().unwrap();
        assert!(syntax.ends_with(
            "/CATEGORIES VARIABLES=plan ['PLUS', 'PREMIUM', SUBTOTAL='Paid', OTHERNM]."
        ));
        assert_eq!(runs(&syntax), 1);
    }

    #[test]
    fn custom_tables_effective_base() {
        let mut d = CustomTables {
            rows: v(&["region"]),
            columns: v(&["gender"]),
            effective_count: true,
            effective_weight: "weight".into(),
            chi_square: true,
            ..Default::default()
        };
        let syntax = d.syntax().unwrap();
        assert_eq!(
            syntax,
            "CTABLES\n  /WEIGHT VARIABLE=weight\n  /TABLE region [C] [COUNT, ECOUNT] BY gender [C]\n  \
             /SIGTEST TYPE=CHISQUARE ALPHA=0.05."
        );
        assert_eq!(runs(&syntax), 2);
        d.count = false;
        d.effective_weight.clear();
        let syntax = d.syntax().unwrap();
        assert!(syntax.starts_with("CTABLES\n  /TABLE region [C] [ECOUNT] BY gender [C]"));
        assert_eq!(runs(&syntax), 2);
    }

    #[test]
    fn count_values() {
        let mut d = Count::default();
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "give the name of the target variable"
        );
        d.target = "channels".into();
        d.variables = v(&["q5_1", "q5_2", "q5_3", "q5_4", "q5_5"]);
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "add at least one value to count"
        );
        d.values = vec![OldValue::Value("1".into())];
        let syntax = d.syntax(false).unwrap();
        assert_eq!(syntax, "COUNT channels = q5_1 q5_2 q5_3 q5_4 q5_5 (1).");
        let mut session = open("survey_basic.sav");
        run_in(&mut session, &syntax);
        let data = session.dataset().unwrap();
        let counts = data.variable("channels").unwrap();
        assert!(
            counts
                .numeric()
                .unwrap()
                .iter()
                .flatten()
                .all(|n| (0.0..=5.0).contains(&n))
        );

        d.target = "extremes".into();
        d.variables = v(&["q1_satisfaction", "q2_recommend"]);
        d.values = vec![
            OldValue::LowestThru("1".into()),
            OldValue::Range("5".into(), "10".into()),
            OldValue::ThruHighest("98".into()),
            OldValue::Missing,
            OldValue::SystemMissing,
        ];
        let syntax = d.syntax(false).unwrap();
        assert_eq!(
            syntax,
            "COUNT extremes = q1_satisfaction q2_recommend \
             (LOWEST THRU 1 5 THRU 10 98 THRU HIGHEST MISSING SYSMIS)."
        );
        assert_eq!(runs(&syntax), 0);
        d.values.push(OldValue::Else);
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "all other values cannot be counted"
        );

        let strings = Count {
            target: "basic".into(),
            variables: v(&["plan"]),
            values: vec![OldValue::Value("BASIC".into())],
        };
        let syntax = strings.syntax(true).unwrap();
        assert_eq!(syntax, "COUNT basic = plan ('BASIC').");
        assert_eq!(runs(&syntax), 0);
        let range = Count {
            values: vec![OldValue::Range("a".into(), "b".into())],
            ..strings
        };
        assert_eq!(
            range.syntax(true).unwrap_err(),
            "ranges work only with numeric variables"
        );
    }

    #[test]
    fn compute_and_if() {
        let mut d = Compute::default();
        assert_eq!(
            d.syntax().unwrap_err(),
            "give the name of the target variable"
        );
        d.target = " older ".into();
        assert_eq!(d.syntax().unwrap_err(), "give an expression");
        d.expression = "age + 10.".into();
        assert_eq!(d.syntax().unwrap(), "COMPUTE older = age + 10.");
        d.condition = "gender = 1".into();
        let syntax = d.syntax().unwrap();
        assert_eq!(syntax, "IF (gender = 1) older = age + 10.");
        assert_eq!(runs(&syntax), 0);
        assert_eq!(
            label_command("older", "Age in ten years").unwrap(),
            "VARIABLE LABELS older 'Age in ten years'."
        );
        assert_eq!(label_command("older", " "), None);
    }

    #[test]
    fn recode_numeric_into_new_variables() {
        let rule = |old: OldValue, new: NewValue| RecodeRule { old, new };
        let mut d = Recode {
            variables: v(&["age"]),
            ..Default::default()
        };
        assert_eq!(d.syntax(false).unwrap_err(), "add at least one rule");
        d.rules = vec![
            rule(
                OldValue::LowestThru("29".into()),
                NewValue::Value("1".into()),
            ),
            rule(
                OldValue::Range("30".into(), "59".into()),
                NewValue::Value("2".into()),
            ),
            rule(
                OldValue::ThruHighest("60".into()),
                NewValue::Value("3".into()),
            ),
            rule(OldValue::Missing, NewValue::SystemMissing),
            rule(OldValue::Else, NewValue::Copy),
        ];
        d.into = "age_group extra".into();
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "give one new name per variable: 1 variables, 2 names"
        );
        d.into = " age_group ".into();
        let syntax = d.syntax(false).unwrap();
        assert_eq!(
            syntax,
            "RECODE age (LOWEST THRU 29 = 1) (30 THRU 59 = 2) (60 THRU HIGHEST = 3) \
             (MISSING = SYSMIS) (ELSE = COPY) INTO age_group."
        );
        assert_eq!(runs(&syntax), 0);
        d.rules
            .push(rule(OldValue::Value("x".into()), NewValue::Copy));
        assert_eq!(d.syntax(false).unwrap_err(), "\"x\" is not a number");
    }

    #[test]
    fn recode_strings_in_place() {
        let d = Recode {
            variables: v(&["plan"]),
            into: String::new(),
            rules: vec![
                RecodeRule {
                    old: OldValue::from_choice(0, "BASIC", ""),
                    new: NewValue::from_choice(0, "Basic's"),
                },
                RecodeRule {
                    old: OldValue::from_choice(6, "", ""),
                    new: NewValue::from_choice(2, ""),
                },
            ],
        };
        let syntax = d.syntax(true).unwrap();
        assert_eq!(syntax, "RECODE plan ('BASIC' = 'Basic''s') (ELSE = COPY).");
        assert_eq!(runs(&syntax), 0);
        let range = Recode {
            rules: vec![RecodeRule {
                old: OldValue::from_choice(1, "a", "b"),
                new: NewValue::Copy,
            }],
            ..d
        };
        assert_eq!(
            range.syntax(true).unwrap_err(),
            "ranges work only with numeric variables"
        );
    }
}
