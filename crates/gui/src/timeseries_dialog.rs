//! The time series dialogs: Autocorrelations (ACF or PACF), Cross-Correlations (CCF), Seasonal
//! Decomposition (SEASON), Create Time Series (CREATE), the time series options (TSET), Define
//! Dates (DATE), Exponential Smoothing (EXSMOOTH), ARIMA, the historical and forecast periods
//! (USE and PREDICT) and the sequence and case charts (TSPLOT and CASEPLOT). Options left as
//! they are add nothing to the syntax, so the command runs with its own defaults and the
//! session's TSET settings.

use crate::dialogs::whole;
use crate::forecast_more_dialog::{Areg, Spectra, TwoSls};
use crate::i18n::{t, t_args};
use crate::stats_dialogs::{numeric, parse, percent};
use crate::syntax_text::number;
use crate::tsmodel_dialog::{Tsapply, Tsmodel};
use statscraft_data::{Dataset, is_valid_name};
use statscraft_syntax::DateUnit;

/// One dialog of this module.
#[derive(Clone, PartialEq, Debug)]
pub enum TimeSeries {
    Correlogram(Correlogram),
    Season(Season),
    Create(CreateSeries),
    Options(SeriesOptions),
    Dates(Dates),
    Smoothing(ExpSmoothing),
    Arima(ArimaModel),
    Range(TimeRange),
    Chart(SeriesChart),
    Spectra(Spectra),
    Areg(Areg),
    TwoSls(TwoSls),
    Tsmodel(Tsmodel),
    Tsapply(Tsapply),
}

/// The Analyze > Forecasting menu, in order.
pub fn forecasting_menu() -> [(&'static str, TimeSeries); 12] {
    [
        (
            t("menu-exponential-smoothing"),
            TimeSeries::Smoothing(Default::default()),
        ),
        (t("menu-arima"), TimeSeries::Arima(Default::default())),
        (
            t("menu-autocorrelations"),
            TimeSeries::Correlogram(Default::default()),
        ),
        (
            t("menu-cross-correlations"),
            TimeSeries::Correlogram(Correlogram::new(true)),
        ),
        (
            t("menu-seasonal-decomposition"),
            TimeSeries::Season(Default::default()),
        ),
        (
            t("menu-sequence-charts"),
            TimeSeries::Chart(SeriesChart::new(false)),
        ),
        (
            t("menu-forecast-period"),
            TimeSeries::Range(TimeRange::new(true)),
        ),
        (
            t("menu-spectral-analysis"),
            TimeSeries::Spectra(Default::default()),
        ),
        (
            t("menu-autoregression"),
            TimeSeries::Areg(Default::default()),
        ),
        (
            t("menu-create-models-tsmodel"),
            TimeSeries::Tsmodel(Default::default()),
        ),
        (
            t("menu-apply-models-tsapply"),
            TimeSeries::Tsapply(Default::default()),
        ),
        (t("menu-options"), TimeSeries::Options(Default::default())),
    ]
}

impl TimeSeries {
    pub fn title(&self) -> &'static str {
        match self {
            TimeSeries::Correlogram(d) if d.cross => t("more-ts-title-cross"),
            TimeSeries::Correlogram(_) => t("more-ts-title-auto"),
            TimeSeries::Season(_) => t("more-ts-title-season"),
            TimeSeries::Create(_) => t("more-ts-title-create"),
            TimeSeries::Options(_) => t("more-ts-title-options"),
            TimeSeries::Dates(_) => t("more-ts-title-dates"),
            TimeSeries::Smoothing(_) => t("more-ts-title-smoothing"),
            TimeSeries::Arima(_) => "ARIMA",
            TimeSeries::Range(d) if d.predict => t("more-ts-title-forecast"),
            TimeSeries::Range(_) => t("more-ts-title-range"),
            TimeSeries::Chart(d) if d.casewise => t("more-ts-title-case-plots"),
            TimeSeries::Chart(_) => t("more-ts-title-sequence"),
            TimeSeries::Spectra(_) => t("more-ts-title-spectra"),
            TimeSeries::Areg(_) => t("more-ts-title-areg"),
            TimeSeries::TwoSls(_) => t("more-ts-title-2sls"),
            TimeSeries::Tsmodel(_) => t("more-ts-title-tsmodel"),
            TimeSeries::Tsapply(_) => t("more-ts-title-tsapply"),
        }
    }

    /// The same dialog with its defaults.
    pub fn reset(&self) -> Self {
        match self {
            TimeSeries::Correlogram(d) => TimeSeries::Correlogram(Correlogram::new(d.cross)),
            TimeSeries::Season(_) => TimeSeries::Season(Default::default()),
            TimeSeries::Create(_) => TimeSeries::Create(Default::default()),
            TimeSeries::Options(_) => TimeSeries::Options(Default::default()),
            TimeSeries::Dates(_) => TimeSeries::Dates(Default::default()),
            TimeSeries::Smoothing(_) => TimeSeries::Smoothing(Default::default()),
            TimeSeries::Arima(_) => TimeSeries::Arima(Default::default()),
            TimeSeries::Range(d) => TimeSeries::Range(TimeRange::new(d.predict)),
            TimeSeries::Chart(d) => TimeSeries::Chart(SeriesChart::new(d.casewise)),
            TimeSeries::Spectra(_) => TimeSeries::Spectra(Default::default()),
            TimeSeries::Areg(_) => TimeSeries::Areg(Default::default()),
            TimeSeries::TwoSls(_) => TimeSeries::TwoSls(Default::default()),
            TimeSeries::Tsmodel(_) => TimeSeries::Tsmodel(Default::default()),
            TimeSeries::Tsapply(_) => TimeSeries::Tsapply(Default::default()),
        }
    }

    pub fn syntax(&self, data: &Dataset) -> Result<String, String> {
        match self {
            TimeSeries::Correlogram(d) => d.syntax(data),
            TimeSeries::Season(d) => d.syntax(data),
            TimeSeries::Create(d) => d.syntax(data),
            TimeSeries::Options(d) => d.syntax(),
            TimeSeries::Dates(d) => d.syntax(),
            TimeSeries::Smoothing(d) => d.syntax(data),
            TimeSeries::Arima(d) => d.syntax(data),
            TimeSeries::Range(d) => d.syntax(data),
            TimeSeries::Chart(d) => d.syntax(data),
            TimeSeries::Spectra(d) => d.syntax(data),
            TimeSeries::Areg(d) => d.syntax(data),
            TimeSeries::TwoSls(d) => d.syntax(data),
            TimeSeries::Tsmodel(d) => d.syntax(data),
            TimeSeries::Tsapply(d) => d.syntax(),
        }
    }
}

/// What the Autocorrelations dialog shows; the second runs PACF instead of ACF.
pub const CORRELOGRAM_DISPLAY: [&str; 3] = [
    "more-ts-autocorrelations",
    "more-ts-partial",
    "more-ts-both",
];

/// ACF, PACF or (`cross`) CCF, on series that may be logged and differenced first.
#[derive(Clone, PartialEq, Debug)]
pub struct Correlogram {
    pub cross: bool,
    pub variables: Vec<String>,
    /// LN: the natural log before any differencing.
    pub ln: bool,
    pub diff: bool,
    pub diff_order: String,
    pub sdiff: bool,
    pub sdiff_order: String,
    /// Empty: the TSET or DATE period. Read only with `sdiff`.
    pub period: String,
    /// MXAUTO or MXCROSS; empty: the TSET setting.
    pub max_lag: String,
    /// Index into `CORRELOGRAM_DISPLAY` (ACF only).
    pub display: usize,
    /// SERROR=MA, Bartlett's standard errors (ACF only, not with partials alone).
    pub ma_errors: bool,
}

impl Default for Correlogram {
    fn default() -> Self {
        Self::new(false)
    }
}

impl Correlogram {
    pub fn new(cross: bool) -> Self {
        Self {
            cross,
            variables: Vec::new(),
            ln: false,
            diff: false,
            diff_order: "1".into(),
            sdiff: false,
            sdiff_order: "1".into(),
            period: String::new(),
            max_lag: String::new(),
            display: 0,
            ma_errors: false,
        }
    }

    pub fn syntax(&self, data: &Dataset) -> Result<String, String> {
        if self.cross && self.variables.len() < 2 {
            return Err(t("more-ts-two-series").into());
        }
        if self.variables.is_empty() {
            return Err(t("more-add-series").into());
        }
        numeric(data, &self.variables)?;
        let command = match (self.cross, self.display) {
            (true, _) => "CCF",
            (false, 1) => "PACF",
            _ => "ACF",
        };
        let mut text = format!("{command} VARIABLES={}", self.variables.join(" "));
        transforms(
            &mut text,
            self.ln,
            self.diff.then_some(&self.diff_order),
            self.sdiff.then_some(&self.sdiff_order),
            &self.period,
        )?;
        if let Some(n) = whole(&self.max_lag, 1, t("more-ts-what-max-lag"))? {
            let keyword = if self.cross { "MXCROSS" } else { "MXAUTO" };
            text.push_str(&format!("\n  /{keyword}={n}"));
        }
        if command == "ACF" {
            if self.ma_errors {
                text.push_str("\n  /SERROR=MA");
            }
            if self.display == 2 {
                text.push_str("\n  /PACF");
            }
        }
        text.push('.');
        Ok(text)
    }
}

/// LN, DIFF, SDIFF and PERIOD of the correlograms and the charts, added to `text`. The order of
/// a transform left off (None) is not checked, nor the period without SDIFF.
fn transforms(
    text: &mut String,
    ln: bool,
    diff: Option<&String>,
    sdiff: Option<&String>,
    period: &str,
) -> Result<(), String> {
    if ln {
        text.push_str("\n  /LN");
    }
    if let Some(order) = diff {
        let n = whole(order, 1, t("more-ts-what-diff"))?.unwrap_or(1);
        text.push_str(&format!("\n  /DIFF={n}"));
    }
    if let Some(order) = sdiff {
        let n = whole(order, 1, t("more-ts-what-sdiff"))?.unwrap_or(1);
        text.push_str(&format!("\n  /SDIFF={n}"));
        if let Some(p) = whole(period, 2, t("more-ts-what-period"))? {
            text.push_str(&format!("\n  /PERIOD={p}"));
        }
    }
    Ok(())
}

/// SEASON: seasonal factors, adjusted series, trend-cycle and irregular parts.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Season {
    pub variables: Vec<String>,
    pub additive: bool,
    /// MA=EQUAL: every case of the span weighs the same, also for an even period.
    pub equal: bool,
    /// Empty: the TSET or DATE period.
    pub period: String,
}

impl Season {
    pub fn syntax(&self, data: &Dataset) -> Result<String, String> {
        if self.variables.is_empty() {
            return Err(t("more-add-series").into());
        }
        numeric(data, &self.variables)?;
        let mut text = format!("SEASON VARIABLES={}", self.variables.join(" "));
        if self.additive {
            text.push_str("\n  /MODEL=ADDITIVE");
        }
        if self.equal {
            text.push_str("\n  /MA=EQUAL");
        }
        if let Some(p) = whole(&self.period, 2, t("more-ts-what-period"))? {
            text.push_str(&format!("\n  /PERIOD={p}"));
        }
        text.push('.');
        Ok(text)
    }
}

/// A function of CREATE: keyword, label, the label of its first and second number (empty for
/// none; the second is optional) and the first number a new row starts with.
pub struct SeriesFunction {
    pub keyword: &'static str,
    pub label: &'static str,
    pub first: &'static str,
    pub second: &'static str,
    pub start: &'static str,
}

const fn function(
    keyword: &'static str,
    label: &'static str,
    first: &'static str,
    second: &'static str,
    start: &'static str,
) -> SeriesFunction {
    SeriesFunction {
        keyword,
        label,
        first,
        second,
        start,
    }
}

pub const SERIES_FUNCTIONS: [SeriesFunction; 11] = [
    function("CSUM", "more-ts-fn-csum", "", "", ""),
    function("DIFF", "more-ts-fn-diff", "more-ts-order", "", "1"),
    function(
        "SDIFF",
        "more-ts-fn-sdiff",
        "more-ts-order",
        "more-ts-period",
        "1",
    ),
    function(
        "LAG",
        "more-ts-fn-lag",
        "more-ts-order",
        "more-ts-last-order",
        "1",
    ),
    function(
        "LEAD",
        "more-ts-fn-lead",
        "more-ts-order",
        "more-ts-last-order",
        "1",
    ),
    function(
        "MA",
        "more-ts-fn-ma",
        "more-ts-span",
        "more-ts-min-span",
        "3",
    ),
    function(
        "RMED",
        "more-ts-fn-rmed",
        "more-ts-span",
        "more-ts-min-span",
        "3",
    ),
    function("PMA", "more-ts-fn-pma", "more-ts-span", "", "3"),
    function("T4253H", "more-ts-fn-t4253h", "", "", ""),
    function("FFT", "more-ts-fn-fft", "", "", ""),
    function("IFFT", "more-ts-fn-ifft", "", "", ""),
];

/// The index of IFFT, which reads a real and an imaginary series.
pub const IFFT: usize = 10;

/// One equation of CREATE: new names = FUNCTION(sources, numbers).
#[derive(Clone, PartialEq, Debug)]
pub struct CreateRow {
    /// Separated by blanks or commas.
    pub names: String,
    /// Index into `SERIES_FUNCTIONS`.
    pub function: usize,
    /// One series; IFFT a real and an imaginary part.
    pub sources: Vec<String>,
    pub first: String,
    pub second: String,
}

impl CreateRow {
    /// A row for `sources`, named after the first: sales_lag; FFT names its two parts.
    pub fn new(function: usize, sources: Vec<String>) -> Self {
        let f = &SERIES_FUNCTIONS[function];
        let root = &sources[0];
        let names = match f.keyword {
            "FFT" => format!("{root}_re {root}_im"),
            k => format!("{root}_{}", k.to_lowercase()),
        };
        Self {
            names,
            function,
            sources,
            first: f.start.into(),
            second: String::new(),
        }
    }

    /// The equation, checked; `taken` gathers the new names of the rows before.
    fn equation(&self, data: &Dataset, taken: &mut Vec<String>) -> Result<String, String> {
        let f = &SERIES_FUNCTIONS[self.function];
        numeric(data, &self.sources)?;
        let mut numbers = Vec::new();
        let mut made = 1;
        if !f.first.is_empty() {
            let lag = matches!(f.keyword, "LAG" | "LEAD");
            let part = |label| {
                t_args(
                    "more-ts-what-fn-part",
                    &[
                        ("part", t(label).to_lowercase().into()),
                        ("function", f.keyword.into()),
                    ],
                )
            };
            let what = part(f.first);
            let first = whole(&self.first, u32::from(!lag), &what)?
                .ok_or_else(|| t_args("more-ts-type-what", &[("what", what.as_str().into())]))?;
            numbers.push(first);
            let what = part(f.second);
            if let Some(second) = whole(&self.second, u32::from(!lag), &what)? {
                if lag && second < first {
                    return Err(t_args(
                        "more-ts-at-least-order",
                        &[("what", what.as_str().into())],
                    ));
                }
                if matches!(f.keyword, "MA" | "RMED") && second > first {
                    return Err(t_args(
                        "more-ts-at-most-span",
                        &[("what", what.as_str().into())],
                    ));
                }
                if lag {
                    made = second - first + 1;
                }
                numbers.push(second);
            }
        } else if f.keyword == "FFT" {
            made = 2;
        }
        let names: Vec<&str> = self
            .names
            .split([' ', ','])
            .filter(|n| !n.is_empty())
            .collect();
        if names.len() as u32 != made {
            return Err(t_args(
                "more-ts-give-names",
                &[
                    ("function", f.keyword.into()),
                    ("series", self.sources[0].as_str().into()),
                    ("count", made.into()),
                ],
            ));
        }
        for name in &names {
            // the command makes no scratch or system variables
            if !is_valid_name(name) || name.starts_with(['#', '$']) {
                return Err(t_args("more-ts-cannot-name", &[("name", (*name).into())]));
            }
            if data.variable(name).is_ok() {
                return Err(t_args(
                    "more-ts-already-variable",
                    &[("name", (*name).into())],
                ));
            }
            if taken.iter().any(|t| t.eq_ignore_ascii_case(name)) {
                return Err(t_args("more-ts-given-twice", &[("name", (*name).into())]));
            }
            taken.push(name.to_string());
        }
        let arguments: Vec<String> = self
            .sources
            .iter()
            .cloned()
            .chain(numbers.iter().map(u32::to_string))
            .collect();
        Ok(format!(
            "{} = {}({})",
            names.join(" "),
            f.keyword,
            arguments.join(", ")
        ))
    }
}

/// CREATE: new series, one row each.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct CreateSeries {
    pub rows: Vec<CreateRow>,
    /// The function of the next rows, an index into `SERIES_FUNCTIONS`.
    pub function: usize,
}

impl CreateSeries {
    pub fn syntax(&self, data: &Dataset) -> Result<String, String> {
        if self.rows.is_empty() {
            return Err(t("more-ts-one-new-series").into());
        }
        let mut taken = Vec::new();
        let equations = self
            .rows
            .iter()
            .map(|row| row.equation(data, &mut taken))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(format!("CREATE {}.", equations.join("\n  /")))
    }
}

/// NEWVAR choices, the starting one first.
pub const TSET_NEWVAR: [(&str, &str); 3] = [
    ("CURRENT", "more-ts-newvar-current"),
    ("NONE", "more-ts-newvar-none"),
    ("ALL", "more-ts-newvar-all"),
];

/// PRINT choices, the starting one first.
pub const TSET_PRINT: [(&str, &str); 3] = [
    ("DEFAULT", "more-ts-print-default"),
    ("BRIEF", "more-ts-print-brief"),
    ("DETAILED", "more-ts-print-detailed"),
];

/// TSET: the settings the time series procedures read. The session does not show its current
/// values, so the dialog starts from the starting values and writes only what differs.
#[derive(Clone, PartialEq, Debug)]
pub struct SeriesOptions {
    /// DEFAULT first: every other setting goes back to its starting value.
    pub reset: bool,
    /// Index into `TSET_NEWVAR`.
    pub newvar: usize,
    pub mxnewvars: String,
    pub mxauto: String,
    pub mxcross: String,
    /// Empty: none set.
    pub period: String,
    pub cin: String,
    /// MISSING=INCLUDE
    pub include: bool,
    /// ACFSE=MA
    pub acfse_ma: bool,
    /// Index into `TSET_PRINT`.
    pub print: usize,
}

impl Default for SeriesOptions {
    fn default() -> Self {
        Self {
            reset: false,
            newvar: 0,
            mxnewvars: "60".into(),
            mxauto: "16".into(),
            mxcross: "7".into(),
            period: String::new(),
            cin: "95".into(),
            include: false,
            acfse_ma: false,
            print: 0,
        }
    }
}

impl SeriesOptions {
    pub fn syntax(&self) -> Result<String, String> {
        let mut items = Vec::new();
        if self.reset {
            items.push("DEFAULT".to_string());
        }
        if self.newvar > 0 {
            items.push(format!("NEWVAR={}", TSET_NEWVAR[self.newvar].0));
        }
        for (keyword, text, start, what) in [
            ("MXNEWVARS", &self.mxnewvars, 60, t("more-ts-what-most-new")),
            ("MXAUTO", &self.mxauto, 16, t("more-ts-what-most-auto")),
            ("MXCROSS", &self.mxcross, 7, t("more-ts-what-most-cross")),
        ] {
            match whole(text, 1, what)? {
                Some(n) if n != start => items.push(format!("{keyword}={n}")),
                _ => {}
            }
        }
        if let Some(p) = whole(&self.period, 1, t("more-ts-what-period"))? {
            items.push(format!("PERIOD={p}"));
        }
        if !self.cin.trim().is_empty() {
            let level = percent(&self.cin)?;
            if level != 95.0 {
                items.push(format!("CIN={}", number(level)));
            }
        }
        if self.include {
            items.push("MISSING=INCLUDE".into());
        }
        if self.acfse_ma {
            items.push("ACFSE=MA".into());
        }
        if self.print > 0 {
            items.push(format!("PRINT={}", TSET_PRINT[self.print].0));
        }
        if items.is_empty() {
            return Err(t("more-ts-change-setting").into());
        }
        Ok(format!("TSET {}.", items.join(" ")))
    }
}

/// One date variable of a case structure: keyword, the label of its first value (empty: not
/// asked, as QUARTER beside MONTH, which follows the month), the period written after the
/// first value and the period in effect, which bounds the first value.
pub type DatePart = (&'static str, &'static str, Option<u32>, Option<u32>);

const YEAR: DatePart = ("YEAR", "more-ts-year", None, None);
const WEEK: DatePart = ("WEEK", "more-ts-week", None, None);
const DAY: DatePart = ("DAY", "more-ts-day", None, None);
const DAY_OF_WEEK: DatePart = ("DAY", "more-ts-day", None, Some(7));
const WORK_DAY: DatePart = ("DAY", "more-ts-day", Some(5), Some(5));
const HOUR: DatePart = ("HOUR", "more-ts-hour", None, None);
const HOUR_OF_DAY: DatePart = ("HOUR", "more-ts-hour", None, Some(24));
const MINUTE: DatePart = ("MINUTE", "more-ts-minute", None, None);
const MINUTE_OF_HOUR: DatePart = ("MINUTE", "more-ts-minute", None, Some(60));
const SECOND_OF_MINUTE: DatePart = ("SECOND", "more-ts-second", None, Some(60));

/// The case structures Define Dates offers, each a label and its date variables, highest
/// first. The last one has a period of the user's own.
pub const DATE_CASES: [(&str, &[DatePart]); 20] = [
    ("more-ts-cases-years", &[YEAR]),
    (
        "more-ts-cases-years-quarters",
        &[YEAR, ("QUARTER", "more-ts-quarter", None, Some(4))],
    ),
    (
        "more-ts-cases-years-months",
        &[YEAR, ("MONTH", "more-ts-month", None, Some(12))],
    ),
    (
        "more-ts-cases-years-quarters-months",
        &[
            YEAR,
            ("QUARTER", "", None, Some(4)),
            ("MONTH", "more-ts-month", None, Some(12)),
        ],
    ),
    ("more-ts-cases-days", &[DAY]),
    ("more-ts-cases-weeks-days", &[WEEK, DAY_OF_WEEK]),
    ("more-ts-cases-weeks-workdays-5", &[WEEK, WORK_DAY]),
    (
        "more-ts-cases-weeks-workdays-6",
        &[WEEK, ("DAY", "more-ts-day", Some(6), Some(6))],
    ),
    ("more-ts-cases-hours", &[HOUR]),
    ("more-ts-cases-days-hours", &[DAY, HOUR_OF_DAY]),
    (
        "more-ts-cases-days-workhours",
        &[DAY, ("HOUR", "more-ts-hour", Some(8), Some(8))],
    ),
    (
        "more-ts-cases-weeks-days-hours",
        &[WEEK, DAY_OF_WEEK, HOUR_OF_DAY],
    ),
    (
        "more-ts-cases-weeks-workdays-hours",
        &[WEEK, WORK_DAY, ("HOUR", "more-ts-hour", Some(8), Some(8))],
    ),
    ("more-ts-cases-minutes", &[MINUTE]),
    ("more-ts-cases-hours-minutes", &[HOUR, MINUTE_OF_HOUR]),
    (
        "more-ts-cases-days-hours-minutes",
        &[DAY, HOUR_OF_DAY, MINUTE_OF_HOUR],
    ),
    (
        "more-ts-cases-seconds",
        &[("SECOND", "more-ts-second", None, None)],
    ),
    ("more-ts-cases-minutes-seconds", &[MINUTE, SECOND_OF_MINUTE]),
    (
        "more-ts-cases-hours-minutes-seconds",
        &[HOUR, MINUTE_OF_HOUR, SECOND_OF_MINUTE],
    ),
    (
        "more-ts-cases-cycles",
        &[
            ("CYCLE", "more-ts-cycle", None, None),
            ("OBS", "more-ts-observation", None, None),
        ],
    ),
];

/// DATE: date variables that count the cases from a first case.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Dates {
    /// Index into `DATE_CASES`.
    pub case: usize,
    /// The first value of each date variable; empty: its starting value.
    pub starts: [String; 3],
    /// The period of OBS.
    pub period: String,
}

impl Dates {
    pub fn syntax(&self) -> Result<String, String> {
        let mut words = Vec::new();
        for (i, &(keyword, label, written, effect)) in DATE_CASES[self.case].1.iter().enumerate() {
            let (written, effect) = if keyword == "OBS" {
                let p = whole(&self.period, 1, t("more-ts-what-cycle-period"))?
                    .ok_or(t("more-ts-type-cycle-period"))?;
                (Some(p), Some(p))
            } else {
                (written, effect)
            };
            let what = t_args(
                "more-ts-what-first",
                &[("part", t(label).to_lowercase().into())],
            );
            let start = match label {
                "" => None,
                _ => whole(&self.starts[i], 0, &what)?,
            };
            let base = u32::from(!matches!(keyword, "HOUR" | "MINUTE" | "SECOND"));
            if let (Some(s), Some(p)) = (start, effect)
                && (s < base || s > base + p - 1)
            {
                return Err(t_args(
                    "more-ts-from-to",
                    &[
                        ("what", what.as_str().into()),
                        ("low", base.into()),
                        ("high", (base + p - 1).into()),
                    ],
                ));
            }
            words.push(keyword.to_string());
            // a period follows a first value
            match (start, written) {
                (s, Some(p)) => words.push(format!("{} {p}", s.unwrap_or(base))),
                (Some(s), None) => words.push(s.to_string()),
                (None, None) => {}
            }
        }
        Ok(format!("DATE {}.", words.join(" ")))
    }
}

/// The date variables DATE made in the data, highest first.
pub fn date_units(data: &Dataset) -> Vec<DateUnit> {
    let mut units = DateUnit::ALL;
    units.sort();
    units
        .into_iter()
        .filter(|u| data.variable(&format!("{}_", u.name())).is_ok())
        .collect()
}

/// The period of a seasonal model; empty takes TSET PERIOD or the date variables. The window
/// cannot see TSET, so without date variables the period has to be typed.
fn seasonal_period(data: &Dataset, period: &str) -> Result<Option<u32>, String> {
    let p = whole(period, 2, t("more-ts-what-period"))?;
    if p.is_none() && date_units(data).is_empty() {
        return Err(t("more-ts-needs-period").into());
    }
    Ok(p)
}

/// Subcommands after a command and its variables, one per line.
fn command(head: String, subcommands: Vec<String>) -> String {
    let mut text = head;
    for s in subcommands {
        text.push_str(&format!("\n  /{s}"));
    }
    text.push('.');
    text
}

/// EXSMOOTH models, keyword and label. The trend is the index divided by 3 (none, linear,
/// exponential, damped), the season the rest (none, additive, multiplicative).
pub const SMOOTHING_MODELS: [(&str, &str); 12] = [
    ("NN", "more-ts-model-nn"),
    ("NA", "more-ts-model-na"),
    ("NM", "more-ts-model-nm"),
    ("LN", "more-ts-model-ln"),
    ("LA", "more-ts-model-la"),
    ("LM", "more-ts-model-lm"),
    ("EN", "more-ts-model-en"),
    ("EA", "more-ts-model-ea"),
    ("EM", "more-ts-model-em"),
    ("DN", "more-ts-model-dn"),
    ("DA", "more-ts-model-da"),
    ("DM", "more-ts-model-dm"),
];

/// The index of EM, whose ALPHA cannot be 0 alone.
const EM: usize = 8;

/// The smoothing parameters: keyword and what each one smooths.
pub const SMOOTHING_PARAMETERS: [(&str, &str); 4] = [
    ("ALPHA", "more-ts-level"),
    ("GAMMA", "more-ts-trend"),
    ("DELTA", "more-ts-season"),
    ("PHI", "more-ts-trend-damping"),
];

/// One smoothing parameter: a value, or a grid of values to try.
#[derive(Clone, PartialEq, Debug)]
pub struct Parameter {
    pub grid: bool,
    /// 0.1 or empty writes nothing.
    pub value: String,
    /// All three empty: the parameter's own grid.
    pub from: String,
    pub to: String,
    pub step: String,
}

impl Default for Parameter {
    fn default() -> Self {
        Self {
            grid: false,
            value: "0.1".into(),
            from: String::new(),
            to: String::new(),
            step: String::new(),
        }
    }
}

impl Parameter {
    /// `NAME=value` or `NAME=GRID...`; None at the default 0.1. PHI lies strictly between 0
    /// and 1, the others from 0 to 1.
    fn syntax(&self, name: &str) -> Result<Option<String>, String> {
        let open = name == "PHI";
        let inside = |v: f64| {
            if open {
                v > 0.0 && v < 1.0
            } else {
                (0.0..=1.0).contains(&v)
            }
        };
        if !self.grid {
            if self.value.trim().is_empty() {
                return Ok(None);
            }
            let v = parse(&self.value, name)?;
            if !inside(v) {
                let key = match open {
                    true => "more-ts-param-open",
                    false => "more-ts-param-closed",
                };
                return Err(t_args(key, &[("name", name.into())]));
            }
            return Ok((v != 0.1).then(|| format!("{name}={}", number(v))));
        }
        let fields = [&self.from, &self.to, &self.step];
        if fields.iter().all(|f| f.trim().is_empty()) {
            return Ok(Some(format!("{name}=GRID")));
        }
        let what = t_args("more-ts-what-grid", &[("name", name.into())]);
        let with_what = |key| t_args(key, &[("what", what.as_str().into())]);
        if fields.iter().any(|f| f.trim().is_empty()) {
            return Err(with_what("more-ts-grid-all-or-none"));
        }
        let from = parse(&self.from, &with_what("more-ts-what-grid-start"))?;
        let to = parse(&self.to, &with_what("more-ts-what-grid-end"))?;
        let step = parse(&self.step, &with_what("more-ts-what-grid-step"))?;
        if !inside(from) || !inside(to) {
            return Err(match open {
                true => with_what("more-ts-grid-open"),
                false => with_what("more-ts-grid-closed"),
            });
        }
        if to < from {
            return Err(with_what("more-ts-grid-order"));
        }
        if step <= 0.0 || (to > from && step > to - from) {
            return Err(with_what("more-ts-grid-step"));
        }
        Ok(Some(format!(
            "{name}=GRID({} {} {})",
            number(from),
            number(to),
            number(step)
        )))
    }

    /// The highest value tried; None when it cannot be read (refused by `syntax`).
    fn highest(&self) -> Option<f64> {
        let (text, empty) = match self.grid {
            true => (&self.to, 1.0),
            false => (&self.value, 0.1),
        };
        match text.trim() {
            "" => Some(empty),
            t => t.parse().ok(),
        }
    }
}

/// EXSMOOTH: exponential smoothing of one or more series.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ExpSmoothing {
    pub variables: Vec<String>,
    /// Index into `SMOOTHING_MODELS`.
    pub model: usize,
    /// Seasonal models only; empty: TSET PERIOD or the date variables.
    pub period: String,
    /// The initial seasonal factors, one number per case of the period or the name of a
    /// variable holding them; empty: computed. Seasonal models only.
    pub factors: String,
    /// In the order of `SMOOTHING_PARAMETERS`.
    pub parameters: [Parameter; 4],
    /// INITIAL: the start level and trend given.
    pub initial: bool,
    pub start: String,
    pub trend: String,
    /// APPLY: the previous EXSMOOTH, with what is set here replacing its settings.
    pub apply: bool,
}

impl ExpSmoothing {
    pub fn seasonal(&self) -> bool {
        !self.model.is_multiple_of(3)
    }

    /// Which of ALPHA, GAMMA, DELTA and PHI the model uses: GAMMA with a trend, except a
    /// damped one with a season, DELTA with a season, PHI with a damped trend.
    pub fn uses(&self) -> [bool; 4] {
        let (trend, season) = (self.model / 3, self.model % 3);
        [
            true,
            trend > 0 && !(trend == 3 && season > 0),
            season > 0,
            trend == 3,
        ]
    }

    pub fn syntax(&self, data: &Dataset) -> Result<String, String> {
        if self.variables.is_empty() && !self.apply {
            return Err(t("more-add-series").into());
        }
        numeric(data, &self.variables)?;
        let mut subs = Vec::new();
        if self.model > 0 {
            subs.push(format!("MODEL={}", SMOOTHING_MODELS[self.model].0));
        }
        if self.seasonal() {
            let period = seasonal_period(data, &self.period)?;
            if let Some(p) = period {
                subs.push(format!("PERIOD={p}"));
            }
            if let Some(f) = self.seasonal_factors(data, period)? {
                subs.push(f);
            }
        }
        for (((name, _), p), used) in SMOOTHING_PARAMETERS
            .iter()
            .zip(&self.parameters)
            .zip(self.uses())
        {
            if used && let Some(s) = p.syntax(name)? {
                subs.push(s);
            }
        }
        if self.model == EM && self.parameters[0].highest() == Some(0.0) {
            return Err(t("more-ts-alpha-em").into());
        }
        if self.initial {
            let start = parse(&self.start, t("more-ts-what-start-level"))?;
            let trend = parse(&self.trend, t("more-ts-what-start-trend"))?;
            subs.push(format!("INITIAL=({}, {})", number(start), number(trend)));
        }
        if self.apply {
            subs.push("APPLY".into());
        }
        let mut head = "EXSMOOTH".to_string();
        if !self.variables.is_empty() {
            head.push_str(&format!(" VARIABLES={}", self.variables.join(" ")));
        }
        Ok(command(head, subs))
    }

    /// SEASFACT: a list as long as the period (when typed), above 0 for a multiplicative
    /// season, or one numeric variable.
    fn seasonal_factors(
        &self,
        data: &Dataset,
        period: Option<u32>,
    ) -> Result<Option<String>, String> {
        let words: Vec<&str> = self
            .factors
            .split([' ', ','])
            .filter(|w| !w.is_empty())
            .collect();
        if words.is_empty() {
            return Ok(None);
        }
        let values: Option<Vec<f64>> = words
            .iter()
            .map(|w| w.parse::<f64>().ok().filter(|v| v.is_finite()))
            .collect();
        if let Some(values) = values {
            if let Some(p) = period
                && values.len() != p as usize
            {
                return Err(t_args("more-ts-factor-count", &[("period", p.into())]));
            }
            if self.model % 3 == 2 && values.iter().any(|v| *v <= 0.0) {
                return Err(t("more-ts-factors-positive").into());
            }
            let list: Vec<String> = values.into_iter().map(number).collect();
            return Ok(Some(format!("SEASFACT=({})", list.join(" "))));
        }
        let [name] = words[..] else {
            return Err(t("more-ts-factors-form").into());
        };
        if data.variable(name).is_err() {
            return Err(t_args("more-ts-not-variable", &[("name", name.into())]));
        }
        numeric(data, [&name.to_string()])?;
        Ok(Some(format!("SEASFACT={name}")))
    }
}

/// CONSTANT on MODEL; the first writes nothing.
pub const ARIMA_CONSTANT: [(&str, &str); 3] = [
    ("", "more-ts-constant-tset"),
    ("CONSTANT", "more-ts-constant-in"),
    ("NOCONSTANT", "more-ts-constant-out"),
];

/// The log transformation on MODEL; the first writes nothing.
pub const ARIMA_LOG: [(&str, &str); 3] = [
    ("NOLOG", "more-ts-log-none"),
    ("LG10", "more-ts-log-10"),
    ("LN", "more-ts-log-natural"),
];

/// FORECAST; the first writes nothing.
pub const ARIMA_FORECAST: [(&str, &str); 3] = [
    ("EXACT", "more-ts-forecast-exact"),
    ("CLS", "more-ts-forecast-cls"),
    ("AUTOINIT", "more-ts-forecast-autoinit"),
];

/// APPLY and what it takes from the previous ARIMA; the first writes nothing.
pub const ARIMA_APPLY: [(&str, &str); 4] = [
    ("", "more-ts-apply-no"),
    ("", "more-ts-apply-model"),
    ("INITIAL", "more-ts-apply-initial"),
    ("FIT", "more-ts-apply-fit"),
];

/// The lag lists: keyword and label.
pub const ARIMA_LAGS: [(&str, &str); 4] = [
    ("P", "more-ts-autoregressive"),
    ("Q", "more-ts-moving-average"),
    ("SP", "more-ts-seasonal-autoregressive"),
    ("SQ", "more-ts-seasonal-moving-average"),
];

/// ARIMA: one dependent series, with regressors.
#[derive(Clone, PartialEq, Debug)]
pub struct ArimaModel {
    pub dependent: String,
    pub regressors: Vec<String>,
    /// p, d and q of MODEL.
    pub orders: [String; 3],
    /// sp, sd and sq of MODEL.
    pub seasonal: [String; 3],
    /// Read only for a seasonal model; empty: TSET PERIOD or the date variables.
    pub period: String,
    /// Index into `ARIMA_CONSTANT`.
    pub constant: usize,
    /// Index into `ARIMA_LOG`.
    pub log: usize,
    /// P, Q, SP and SQ: only these lags, separated by blanks; empty: 1 to the order.
    pub lags: [String; 4],
    pub mxiter: String,
    pub mxlamb: String,
    pub ssqpct: String,
    /// Empty: the TSET setting.
    pub pareps: String,
    /// Empty: the TSET setting.
    pub cinpct: String,
    /// Index into `ARIMA_FORECAST`.
    pub forecast: usize,
    /// Index into `ARIMA_APPLY`.
    pub apply: usize,
}

impl Default for ArimaModel {
    fn default() -> Self {
        let zeros = || ["0".to_string(), "0".to_string(), "0".to_string()];
        Self {
            dependent: String::new(),
            regressors: Vec::new(),
            orders: zeros(),
            seasonal: zeros(),
            period: String::new(),
            constant: 0,
            log: 0,
            lags: Default::default(),
            mxiter: "10".into(),
            mxlamb: "1000000000".into(),
            ssqpct: "0.001".into(),
            pareps: String::new(),
            cinpct: String::new(),
            forecast: 0,
            apply: 0,
        }
    }
}

impl ArimaModel {
    pub fn syntax(&self, data: &Dataset) -> Result<String, String> {
        if self.dependent.is_empty() {
            if self.apply == 0 {
                return Err(t("more-ts-set-dependent").into());
            }
            if !self.regressors.is_empty() {
                return Err(t("more-ts-set-dependent-regressors").into());
            }
        }
        numeric(
            data,
            std::iter::once(&self.dependent).chain(&self.regressors),
        )?;
        if self.regressors.contains(&self.dependent) {
            return Err(t_args(
                "more-ts-dependent-and-regressor",
                &[("name", self.dependent.as_str().into())],
            ));
        }
        let orders = |texts: &[String; 3], names: [&str; 3]| -> Result<[u32; 3], String> {
            let mut out = [0; 3];
            for ((slot, text), what) in out.iter_mut().zip(texts).zip(names) {
                *slot = whole(text, 0, what)?.unwrap_or(0);
                if *slot > 1000 {
                    return Err(t_args("more-ts-at-most-1000", &[("what", what.into())]));
                }
            }
            Ok(out)
        };
        let o = orders(
            &self.orders,
            [
                t("more-ts-what-ar"),
                t("more-ts-what-diff"),
                t("more-ts-what-ma"),
            ],
        )?;
        let s = orders(
            &self.seasonal,
            [
                t("more-ts-what-sar"),
                t("more-ts-what-sdiff"),
                t("more-ts-what-sma"),
            ],
        )?;
        let mut lags = Vec::new();
        for ((keyword, _), text) in ARIMA_LAGS.iter().zip(&self.lags) {
            let mut list = Vec::new();
            for word in text.split([' ', ',']).filter(|w| !w.is_empty()) {
                match word.parse::<u32>() {
                    Ok(n) if (1..=1000).contains(&n) => list.push(n.to_string()),
                    _ => {
                        return Err(t_args(
                            "more-ts-lags-range",
                            &[("keyword", (*keyword).into())],
                        ));
                    }
                }
            }
            lags.push((*keyword, list));
        }
        let seasonal = s.iter().any(|n| *n > 0) || lags[2..].iter().any(|(_, l)| !l.is_empty());
        let mut model = Vec::new();
        if seasonal || o.iter().any(|n| *n > 0) {
            model.push(format!("({},{},{})", o[0], o[1], o[2]));
        }
        if seasonal {
            model.push(format!("({},{},{})", s[0], s[1], s[2]));
            if let Some(p) = seasonal_period(data, &self.period)? {
                model.push(p.to_string());
            }
        }
        if self.constant > 0 {
            model.push(ARIMA_CONSTANT[self.constant].0.into());
        }
        if self.log > 0 {
            model.push(ARIMA_LOG[self.log].0.into());
        }
        let mut subs = Vec::new();
        if !model.is_empty() {
            subs.push(format!("MODEL={}", model.join(" ")));
        }
        for (keyword, list) in lags {
            if !list.is_empty() {
                subs.push(format!("{keyword}=({})", list.join(", ")));
            }
        }
        if let Some(n) = whole(&self.mxiter, 0, t("more-what-most-iterations"))?
            && n != 10
        {
            subs.push(format!("MXITER={n}"));
        }
        // the limits: above 0 and at most the bound, and the value that writes nothing
        let limits = [
            (
                "MXLAMB",
                &self.mxlamb,
                t("more-ts-what-marquardt"),
                None,
                Some(1e9),
            ),
            (
                "SSQPCT",
                &self.ssqpct,
                t("more-ts-what-ssq"),
                Some(100.0),
                Some(0.001),
            ),
            (
                "PAREPS",
                &self.pareps,
                t("more-ts-what-pareps"),
                None,
                None,
            ),
        ];
        for (keyword, text, what, most, default) in limits {
            if text.trim().is_empty() {
                continue;
            }
            let v = parse(text, what)?;
            match most {
                Some(m) if v <= 0.0 || v > m => {
                    return Err(t_args(
                        "more-ts-above-0-at-most",
                        &[("what", what.into()), ("most", m.to_string().into())],
                    ));
                }
                None if v <= 0.0 => {
                    return Err(t_args("more-ts-above-0", &[("what", what.into())]));
                }
                _ => {}
            }
            if Some(v) != default {
                subs.push(format!("{keyword}={}", number(v)));
            }
        }
        if !self.cinpct.trim().is_empty() {
            subs.push(format!("CINPCT={}", number(percent(&self.cinpct)?)));
        }
        if self.forecast > 0 {
            subs.push(format!("FORECAST={}", ARIMA_FORECAST[self.forecast].0));
        }
        match self.apply {
            0 => {}
            1 => subs.push("APPLY".into()),
            n => subs.push(format!("APPLY {}", ARIMA_APPLY[n].0)),
        }
        let mut head = "ARIMA".to_string();
        if !self.dependent.is_empty() {
            head.push_str(&format!(" VARIABLES={}", self.dependent));
            if !self.regressors.is_empty() {
                head.push_str(&format!(" WITH {}", self.regressors.join(" ")));
            }
        }
        Ok(command(head, subs))
    }
}

/// A date unit in words, lower case, for messages.
fn unit_word(unit: DateUnit) -> String {
    t(match unit {
        DateUnit::Cycle => "more-ts-cycle",
        DateUnit::Year => "more-ts-year",
        DateUnit::Quarter => "more-ts-quarter",
        DateUnit::Month => "more-ts-month",
        DateUnit::Week => "more-ts-week",
        DateUnit::Day => "more-ts-day",
        DateUnit::Hour => "more-ts-hour",
        DateUnit::Minute => "more-ts-minute",
        DateUnit::Second => "more-ts-second",
        DateUnit::Obs => "more-ts-observation",
    })
    .to_lowercase()
}

/// USE (the historical period) or, with `predict`, PREDICT (the forecast period): from a
/// start through an end, both case numbers or both dates; an empty end is open.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct TimeRange {
    pub predict: bool,
    pub by_date: bool,
    pub start: String,
    pub end: String,
    /// The values of the date variables of the start and the end, highest first, as
    /// `date_units` lists them; empty: not given.
    pub start_date: [String; 4],
    pub end_date: [String; 4],
    /// USE /PERMANENT: delete the cases outside the range.
    pub permanent: bool,
}

impl TimeRange {
    pub fn new(predict: bool) -> Self {
        Self {
            predict,
            ..Default::default()
        }
    }

    /// A start or end as DATE keywords and values, and the values for comparing.
    fn date(
        units: &[DateUnit],
        texts: &[String; 4],
        end: bool,
    ) -> Result<Option<(String, Vec<u32>)>, String> {
        let mut words = Vec::new();
        let mut values = Vec::new();
        for (unit, text) in units.iter().zip(texts) {
            let word = unit_word(*unit);
            let what = match end {
                false => t_args("more-ts-what-start-unit", &[("unit", word.into())]),
                true => t_args("more-ts-what-end-unit", &[("unit", word.into())]),
            };
            if let Some(v) = whole(text, 0, &what)? {
                words.push(format!("{} {v}", unit.name()));
                values.push(v);
            }
        }
        if words.is_empty() {
            return Ok(None);
        }
        // lower parts may be left out, the highest not
        if texts[0].trim().is_empty() {
            let unit = [("unit", unit_word(units[0]).into())];
            return Err(match end {
                false => t_args("more-ts-start-needs", &unit),
                true => t_args("more-ts-end-needs", &unit),
            });
        }
        Ok(Some((words.join(" "), values)))
    }

    pub fn syntax(&self, data: &Dataset) -> Result<String, String> {
        let (start, end) = if self.by_date {
            let units = date_units(data);
            if units.is_empty() {
                return Err(t("more-ts-no-dates").into());
            }
            let start = Self::date(&units, &self.start_date, false)?;
            let end = Self::date(&units, &self.end_date, true)?;
            // dates naming the same parts compare part by part, the highest first
            let same_parts = |a: &[String; 4], b: &[String; 4]| {
                a.iter()
                    .zip(b)
                    .all(|(x, y)| x.trim().is_empty() == y.trim().is_empty())
            };
            if let (Some((_, a)), Some((_, b))) = (&start, &end)
                && same_parts(&self.start_date, &self.end_date)
                && b < a
            {
                return Err(t("more-ts-end-before-start").into());
            }
            (start.map(|s| s.0), end.map(|e| e.0))
        } else {
            let start = whole(&self.start, 1, t("more-ts-what-first-case"))?;
            let end = whole(&self.end, 1, t("more-ts-what-last-case"))?;
            if let (Some(a), Some(b)) = (start, end)
                && b < a
            {
                return Err(t("more-ts-last-before-first").into());
            }
            let cases = data.case_count();
            if !self.predict
                && let Some(a) = start
                && a as usize > cases
            {
                return Err(t_args("more-ts-first-at-most", &[("cases", cases.into())]));
            }
            (start.map(|n| n.to_string()), end.map(|n| n.to_string()))
        };
        if self.predict {
            return Ok(match (start, end) {
                (Some(s), Some(e)) => format!("PREDICT {s} THRU {e}."),
                (Some(s), None) => format!("PREDICT {s}."),
                (None, Some(e)) => format!("PREDICT THRU {e}."),
                (None, None) => "PREDICT THRU.".into(),
            });
        }
        if start.is_none() && end.is_none() {
            return Ok("USE ALL.".into());
        }
        let mut text = format!(
            "USE {} THRU {}",
            start.as_deref().unwrap_or("FIRST"),
            end.as_deref().unwrap_or("LAST")
        );
        if self.permanent {
            text.push_str("\n  /PERMANENT");
        }
        text.push('.');
        Ok(text)
    }
}

/// How several series are drawn: FORMAT keyword and label; the first writes nothing.
pub const CHART_JOIN: [(&str, &str); 3] = [
    ("NOJOIN", "more-ts-join-none"),
    ("JOIN", "more-ts-join"),
    ("HILO", "more-ts-hilo"),
];

/// TSPLOT or, `casewise`, CASEPLOT: series over the cases, which may be logged and
/// differenced first.
#[derive(Clone, PartialEq, Debug)]
pub struct SeriesChart {
    pub casewise: bool,
    pub variables: Vec<String>,
    pub ln: bool,
    pub diff: bool,
    pub diff_order: String,
    pub sdiff: bool,
    pub sdiff_order: String,
    /// Empty: the TSET or DATE period. Read only with `sdiff`.
    pub period: String,
    /// Labels the cases; empty: TSET ID, the date or the case number.
    pub id: String,
    /// A line where this variable changes value.
    pub mark: String,
    /// One series: fill the area under (TSPLOT) or beside (CASEPLOT) the line.
    pub fill: bool,
    /// One series: 0 no reference line, 1 at the mean, 2 at `reference_value`.
    pub reference: usize,
    pub reference_value: String,
    /// Several series: index into `CHART_JOIN`.
    pub join: usize,
    /// APPLY: the previous chart of this kind, with what is set here replacing its settings.
    pub apply: bool,
}

impl SeriesChart {
    pub fn new(casewise: bool) -> Self {
        Self {
            casewise,
            variables: Vec::new(),
            ln: false,
            diff: false,
            diff_order: "1".into(),
            sdiff: false,
            sdiff_order: "1".into(),
            period: String::new(),
            id: String::new(),
            mark: String::new(),
            fill: false,
            reference: 0,
            reference_value: String::new(),
            join: 0,
            apply: false,
        }
    }

    pub fn syntax(&self, data: &Dataset) -> Result<String, String> {
        if self.variables.is_empty() && !self.apply {
            return Err(t("more-add-series").into());
        }
        numeric(
            data,
            self.variables
                .iter()
                .chain(Some(&self.mark).filter(|m| !m.is_empty())),
        )?;
        let name = if self.casewise { "CASEPLOT" } else { "TSPLOT" };
        let mut text = name.to_string();
        if !self.variables.is_empty() {
            text.push_str(&format!(" VARIABLES={}", self.variables.join(" ")));
        }
        transforms(
            &mut text,
            self.ln,
            self.diff.then_some(&self.diff_order),
            self.sdiff.then_some(&self.sdiff_order),
            &self.period,
        )?;
        let mut subs = Vec::new();
        if !self.id.is_empty() {
            subs.push(format!("ID={}", self.id));
        }
        if !self.mark.is_empty() {
            subs.push(format!("MARK={}", self.mark));
        }
        let mut format = Vec::new();
        match self.variables.len() {
            1 => {
                if self.fill {
                    format.push(if self.casewise { "LEFT" } else { "BOTTOM" }.to_string());
                }
                match self.reference {
                    1 => format.push("REFERENCE".into()),
                    2 => {
                        let v = parse(&self.reference_value, t("more-ts-what-reference"))?;
                        format.push(format!("REFERENCE({})", number(v)));
                    }
                    _ => {}
                }
            }
            n if n > 1 && self.join > 0 => {
                if self.join == 2 && n > 3 {
                    return Err(t("more-ts-hilo-count").into());
                }
                format.push(CHART_JOIN[self.join].0.into());
            }
            _ => {}
        }
        if !format.is_empty() {
            subs.push(format!("FORMAT={}", format.join(" ")));
        }
        if self.apply {
            subs.push("APPLY".into());
        }
        Ok(command(text, subs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::testing::{open, v};

    fn data() -> Dataset {
        open("survey_basic.sav").dataset().unwrap().clone()
    }

    #[test]
    fn correlograms_write_only_what_changed_and_check_their_fields() {
        let data = data();
        let mut d = Correlogram {
            variables: v(&["age"]),
            ..Default::default()
        };
        assert_eq!(d.syntax(&data).unwrap(), "ACF VARIABLES=age.");
        // the settings of a transform left off are not checked
        d.diff_order = "x".into();
        d.sdiff_order = "x".into();
        d.period = "1".into();
        assert_eq!(d.syntax(&data).unwrap(), "ACF VARIABLES=age.");
        d.sdiff = true;
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "the degree of seasonal differencing must be a whole number of at least 1"
        );
        d.sdiff_order = "".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "the period must be a whole number of at least 2"
        );
        d.period = "".into();
        assert_eq!(d.syntax(&data).unwrap(), "ACF VARIABLES=age\n  /SDIFF=1.");
        // partial autocorrelations alone run PACF, which has no standard error choice
        d.display = 1;
        d.ma_errors = true;
        assert_eq!(d.syntax(&data).unwrap(), "PACF VARIABLES=age\n  /SDIFF=1.");
        d.variables.push("plan".into());
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "plan is a string; the command needs numbers"
        );
        let mut c = Correlogram {
            variables: v(&["age"]),
            ..Correlogram::new(true)
        };
        assert_eq!(c.syntax(&data).unwrap_err(), "add at least two series");
        c.variables.push("monthly_spend".into());
        c.max_lag = "0".into();
        assert_eq!(
            c.syntax(&data).unwrap_err(),
            "the maximum lag must be a whole number of at least 1"
        );
    }

    #[test]
    fn create_checks_names_numbers_and_counts() {
        let data = data();
        let row = |function: usize| CreateRow::new(function, v(&["age"]));
        let e = |rows: Vec<CreateRow>| {
            CreateSeries { rows, function: 0 }
                .syntax(&data)
                .unwrap_err()
        };
        assert_eq!(e(vec![]), "add at least one new series");
        assert_eq!(row(9).names, "age_re age_im");
        let mut lag = row(3);
        lag.second = "3".into();
        assert_eq!(
            e(vec![lag.clone()]),
            "LAG of age makes 3 series: give 3 new names"
        );
        lag.names = "a1 a2 a3".into();
        lag.first = "4".into();
        assert_eq!(
            e(vec![lag.clone()]),
            "the last order of LAG must be at least the order"
        );
        let mut ma = row(5);
        ma.second = "4".into();
        assert_eq!(
            e(vec![ma]),
            "the minimum span of MA must be at most the span"
        );
        let mut diff = row(1);
        diff.first = "".into();
        assert_eq!(e(vec![diff]), "type the order of DIFF");
        let mut taken = row(0);
        taken.names = "age".into();
        assert_eq!(e(vec![taken]), "age is already a variable");
        let mut scratch = row(0);
        scratch.names = "#t".into();
        assert_eq!(e(vec![scratch]), "#t cannot name a variable");
        assert_eq!(e(vec![row(0), row(0)]), "age_csum is given twice");
        // a lag of 0 orders is a copy, which the command takes
        lag.first = "0".into();
        lag.second = "2".into();
        let mut d = CreateSeries {
            rows: vec![lag, row(IFFT)],
            function: 0,
        };
        d.rows[1].sources = v(&["age", "monthly_spend"]);
        assert_eq!(
            d.syntax(&data).unwrap(),
            "CREATE a1 a2 a3 = LAG(age, 0, 2)\n  /age_ifft = IFFT(age, monthly_spend)."
        );
    }

    #[test]
    fn options_write_only_changed_settings() {
        let mut d = SeriesOptions::default();
        assert_eq!(
            d.syntax().unwrap_err(),
            "change a setting, or start from the defaults"
        );
        d.reset = true;
        assert_eq!(d.syntax().unwrap(), "TSET DEFAULT.");
        d.cin = "100".into();
        assert!(d.syntax().is_err());
        d.cin = "".into();
        d.mxauto = "0".into();
        assert_eq!(
            d.syntax().unwrap_err(),
            "the most autocorrelation lags must be a whole number of at least 1"
        );
    }

    #[test]
    fn smoothing_checks_its_parameters_and_season() {
        let data = data();
        let mut d = ExpSmoothing {
            variables: v(&["age"]),
            model: 4,
            ..Default::default()
        };
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "a seasonal model needs a period: type it, or define dates first"
        );
        d.period = "4".into();
        d.factors = "1 2 3".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "give 4 seasonal factors, one for each case of the period"
        );
        d.factors = "age".into();
        d.parameters[2] = Parameter {
            grid: true,
            from: "0.5".into(),
            ..Default::default()
        };
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "give the start, end and step of the DELTA grid, or none of them"
        );
        d.parameters[2].to = "0.2".into();
        d.parameters[2].step = "0.1".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "the DELTA grid must end at or above its start"
        );
        d.parameters[2].to = "0.6".into();
        d.parameters[2].step = "0.2".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "the step of the DELTA grid must be above 0 and at most its end less its start"
        );
        // a parameter the model does not use is neither checked nor written
        d.parameters[3].value = "1".into();
        d.parameters[2] = Parameter::default();
        assert_eq!(
            d.syntax(&data).unwrap(),
            "EXSMOOTH VARIABLES=age\n  /MODEL=LA\n  /PERIOD=4\n  /SEASFACT=age."
        );
        d.model = 9;
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "PHI must be above 0 and below 1"
        );
        d.model = EM;
        d.parameters[0].value = "0".into();
        d.factors = "1 1 -1 1".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "multiplicative seasonal factors must be above 0"
        );
        d.factors.clear();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "ALPHA must go above 0 in the exponential multiplicative model"
        );
    }

    #[test]
    fn arima_checks_orders_lags_and_roles() {
        let data = data();
        let mut d = ArimaModel::default();
        assert_eq!(d.syntax(&data).unwrap_err(), "set the dependent series");
        d.apply = 3;
        assert_eq!(d.syntax(&data).unwrap(), "ARIMA\n  /APPLY FIT.");
        d.dependent = "age".into();
        d.regressors = v(&["age"]);
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "age is both the dependent series and a regressor"
        );
        d.regressors.clear();
        d.orders[0] = "1001".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "the autoregressive order must be at most 1000"
        );
        d.orders[0] = "1".into();
        d.lags[3] = "0".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "the lags of SQ must be whole numbers from 1 to 1000"
        );
        // seasonal lags alone make the model seasonal, which needs a period here
        d.lags[3] = "4".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "a seasonal model needs a period: type it, or define dates first"
        );
        d.period = "4".into();
        d.ssqpct = "0".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "the change in the sum of squares (%) must be above 0 and at most 100"
        );
        d.ssqpct = "".into();
        assert_eq!(
            d.syntax(&data).unwrap(),
            "ARIMA VARIABLES=age\n  /MODEL=(1,0,0) (0,0,0) 4\n  /SQ=(4)\n  /APPLY FIT."
        );
    }

    #[test]
    fn ranges_check_their_ends() {
        let data = data();
        let mut d = TimeRange::new(false);
        assert_eq!(d.syntax(&data).unwrap(), "USE ALL.");
        d.start = "5".into();
        d.end = "3".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "the last case comes before the first"
        );
        d.start = "100000".into();
        d.end.clear();
        assert!(
            d.syntax(&data)
                .unwrap_err()
                .starts_with("the first case must be at most")
        );
        // a forecast may start past the end of the file
        d.predict = true;
        assert_eq!(d.syntax(&data).unwrap(), "PREDICT 100000.");
        d.by_date = true;
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "the data has no date variables: define dates first"
        );
        let units = [DateUnit::Year, DateUnit::Month];
        let date = |texts: [&str; 4]| TimeRange::date(&units, &texts.map(String::from), "start");
        assert_eq!(
            date(["", "3", "", ""]).unwrap_err(),
            "the start needs the year"
        );
        assert_eq!(
            date(["2020", "", "", ""]).unwrap(),
            Some(("YEAR 2020".to_string(), vec![2020]))
        );
    }

    #[test]
    fn charts_write_formats_that_fit_the_series() {
        let data = data();
        let mut d = SeriesChart {
            variables: v(&["age"]),
            fill: true,
            reference: 2,
            join: 2,
            ..SeriesChart::new(true)
        };
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "the reference value must be a number"
        );
        d.reference = 1;
        assert_eq!(
            d.syntax(&data).unwrap(),
            "CASEPLOT VARIABLES=age\n  /FORMAT=LEFT REFERENCE."
        );
        // with several series the fill and reference line do not apply
        d.variables = v(&["age", "monthly_spend"]);
        assert_eq!(
            d.syntax(&data).unwrap(),
            "CASEPLOT VARIABLES=age monthly_spend\n  /FORMAT=HILO."
        );
        d.mark = "plan".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "plan is a string; the command needs numbers"
        );
    }

    #[test]
    fn dates_check_the_first_values() {
        let d = |case: usize, starts: [&str; 3]| Dates {
            case,
            starts: starts.map(String::from),
            period: String::new(),
        };
        assert_eq!(d(0, ["", "", ""]).syntax().unwrap(), "DATE YEAR.");
        assert_eq!(
            d(2, ["2019", "13", ""]).syntax().unwrap_err(),
            "the first month must be from 1 to 12"
        );
        assert_eq!(
            d(3, ["2019", "", "5"]).syntax().unwrap(),
            "DATE YEAR 2019 QUARTER MONTH 5."
        );
        assert_eq!(
            d(10, ["3", "", ""]).syntax().unwrap(),
            "DATE DAY 3 HOUR 0 8."
        );
        assert_eq!(
            d(10, ["", "8", ""]).syntax().unwrap_err(),
            "the first hour must be from 0 to 7"
        );
        assert_eq!(
            d(19, ["", "", ""]).syntax().unwrap_err(),
            "type the period of the cycle"
        );
    }
}
