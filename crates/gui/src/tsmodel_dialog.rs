//! The Create Models (TSMODEL) and Apply Models (TSAPPLY) dialogs. Options left as they are
//! add nothing to the syntax, so the command runs with its own defaults. The forecast period
//! is the PREDICT command written before the model command.

use crate::dialogs::whole;
use crate::i18n::{t, t_args};
use crate::stats_dialogs::numeric;
use crate::syntax_text::quote;
use statscraft_data::{Dataset, is_valid_name};

pub const TS_METHODS: [(&str, &str); 3] = [
    ("EXPERT", "more-tsm-expert"),
    ("EXSMOOTH", "more-tsm-exsmooth"),
    ("ARIMA", "ARIMA"),
];

pub const TS_SMOOTHING: [(&str, &str); 7] = [
    ("SIMPLE", "more-tsm-simple"),
    ("SIMPLESEASONAL", "more-tsm-simple-seasonal"),
    ("HOLT", "more-tsm-holt"),
    ("BROWN", "more-tsm-brown"),
    ("DAMPEDTREND", "more-tsm-damped"),
    ("WINTERSADDITIVE", "more-tsm-winters-additive"),
    ("WINTERSMULTIPLICATIVE", "more-tsm-winters-multiplicative"),
];

pub const TS_TRANSFORMS: [(&str, &str); 3] = [
    ("NONE", "more-tsm-transform-none"),
    ("SQRT", "more-tsm-square-root"),
    ("LN", "more-tsm-natural-log"),
];

/// The types of an outlier given by hand.
pub const TS_OUTLIER_TYPES: [(&str, &str); 6] = [
    ("ADDITIVE", "more-tsm-additive"),
    ("LEVELSHIFT", "more-tsm-level-shift"),
    ("INNOVATIONAL", "more-tsm-innovational"),
    ("TRANSIENT", "more-tsm-transient"),
    ("SEASONALADDITIVE", "more-tsm-seasonal-additive"),
    ("LOCALTREND", "more-tsm-local-trend"),
];

/// The types the outlier search can look for: the given ones and the additive patch.
pub const TS_AUTO_OUTLIER_TYPES: [(&str, &str); 7] = [
    TS_OUTLIER_TYPES[0],
    TS_OUTLIER_TYPES[1],
    TS_OUTLIER_TYPES[2],
    TS_OUTLIER_TYPES[3],
    TS_OUTLIER_TYPES[4],
    TS_OUTLIER_TYPES[5],
    ("ADDITIVEPATCH", "more-tsm-additive-patch"),
];

/// The fit measures of MODELSTATISTICS MODELFIT.
pub const TS_FIT: [(&str, &str); 8] = [
    ("SRSQUARE", "more-tsm-srsquare"),
    ("RSQUARE", "more-tsm-rsquare"),
    ("RMSE", "more-tsm-rmse"),
    ("MAPE", "more-tsm-mape"),
    ("MAE", "more-tsm-mae"),
    ("MAXAPE", "more-tsm-maxape"),
    ("MAXAE", "more-tsm-maxae"),
    ("NORMBIC", "more-tsm-normbic"),
];

/// MODELSUMMARY PRINT keywords, the statistics compared across models; the residual
/// autocorrelations need estimation.
pub const TS_SUMMARY: [(&str, &str); 3] = [
    ("MODELFIT", "more-tsm-goodness-of-fit"),
    ("RESIDACF", "more-tsm-residual-acf"),
    ("RESIDPACF", "more-tsm-residual-pacf"),
];

/// The statistics MODELSUMMARY shows without PRINT.
const DEFAULT_SUMMARY: [bool; 3] = [true, false, false];

/// MODELSUMMARY PLOT keywords: a histogram of each fit measure across models and boxplots of the
/// residual autocorrelations by lag, which need estimation.
pub const TS_SUMMARY_PLOTS: [(&str, &str); 10] = [
    TS_FIT[0],
    TS_FIT[1],
    TS_FIT[2],
    TS_FIT[3],
    TS_FIT[4],
    TS_FIT[5],
    TS_FIT[6],
    TS_FIT[7],
    ("RESIDACF", "more-tsm-residual-acf"),
    ("RESIDPACF", "more-tsm-residual-pacf"),
];

/// MODELDETAILS PLOT keywords: the residual autocorrelations of each model, which need
/// estimation.
pub const TS_DETAIL_PLOTS: [(&str, &str); 2] = [
    ("RESIDACF", "more-tsm-residual-acf"),
    ("RESIDPACF", "more-tsm-residual-pacf"),
];

/// MODELDETAILS PRINT keywords; the last two need estimation, so TSAPPLY without
/// re-estimating cannot show them.
pub const TS_DETAILS: [(&str, &str); 4] = [
    ("PARAMETERS", "more-tsm-parameters"),
    ("FORECASTS", "more-tsm-forecasts"),
    ("RESIDACF", "more-tsm-residual-acf"),
    ("RESIDPACF", "more-tsm-residual-pacf"),
];

/// SERIESPLOT keywords; the fitted values and their limits need estimation too.
pub const TS_SERIES_PLOTS: [(&str, &str); 5] = [
    ("OBSERVED", "more-tsm-observed"),
    ("FORECAST", "more-tsm-forecasts"),
    ("FIT", "more-tsm-fitted"),
    ("FORECASTCI", "more-tsm-forecast-limits"),
    ("FITCI", "more-tsm-fit-limits"),
];

/// SAVE keywords; the noise residuals need estimation too.
pub const TS_SAVES: [(&str, &str); 4] = [
    ("PREDICTED", "more-tsm-predicted"),
    ("LCL", "more-tsm-lcl"),
    ("UCL", "more-tsm-ucl"),
    ("NRESIDUAL", "more-tsm-noise-residuals"),
];

/// What both dialogs show and save.
#[derive(Clone, PartialEq, Debug)]
pub struct TsOutputs {
    pub fit: [bool; 8],
    /// One flag per entry of `TS_SUMMARY`.
    pub summary: [bool; 3],
    /// One flag per entry of `TS_SUMMARY_PLOTS`.
    pub summary_plots: [bool; 10],
    pub details: [bool; 4],
    /// One flag per entry of `TS_DETAIL_PLOTS`.
    pub detail_plots: [bool; 2],
    pub plots: [bool; 5],
    /// A flag and a root of each of `TS_SAVES`; an empty root is the command's own.
    pub saves: [(bool, String); 4],
    /// Empty: 95.
    pub level: String,
    /// Empty: the period of the date variables.
    pub season: String,
    /// The last case to forecast; empty: the forecast period already set.
    pub last: String,
}

impl Default for TsOutputs {
    fn default() -> Self {
        let mut fit = [false; 8];
        fit[0] = true;
        Self {
            fit,
            summary: DEFAULT_SUMMARY,
            summary_plots: [false; 10],
            details: [false; 4],
            detail_plots: [false; 2],
            plots: [false; 5],
            saves: std::array::from_fn(|_| (false, String::new())),
            level: String::new(),
            season: String::new(),
            last: String::new(),
        }
    }
}

fn chosen<const N: usize>(
    table: &[(&'static str, &'static str); N],
    flags: &[bool; N],
) -> Vec<&'static str> {
    table
        .iter()
        .zip(flags)
        .filter(|(_, on)| **on)
        .map(|((k, _), _)| *k)
        .collect()
}

impl TsOutputs {
    /// The PREDICT command (or nothing) and the global subcommands.
    fn parts(&self, reestimate: bool) -> Result<(String, Vec<String>), String> {
        let predict = match whole(&self.last, 1, t("more-tsm-what-last-case"))? {
            Some(n) => format!("PREDICT THRU {n}.\n"),
            None => String::new(),
        };
        let mut lines = Vec::new();
        let mut summary = Vec::new();
        if self.summary != DEFAULT_SUMMARY {
            let print = chosen(&TS_SUMMARY, &self.summary);
            summary.push(match print.is_empty() {
                true => "PRINT=NONE".to_string(),
                false => format!("PRINT=[{}]", print.join(" ")),
            });
        }
        let summary_plots = chosen(&TS_SUMMARY_PLOTS, &self.summary_plots);
        if !summary_plots.is_empty() {
            summary.push(format!("PLOT=[{}]", summary_plots.join(" ")));
        }
        if !summary.is_empty() {
            lines.push(format!("/MODELSUMMARY {}", summary.join(" ")));
        }
        let fit = chosen(&TS_FIT, &self.fit);
        if fit.is_empty() {
            lines.push("/MODELSTATISTICS DISPLAY=NO".into());
        } else if fit != ["SRSQUARE"] {
            lines.push(format!("/MODELSTATISTICS MODELFIT=[{}]", fit.join(" ")));
        }
        let mut details = Vec::new();
        let print = chosen(&TS_DETAILS, &self.details);
        if !print.is_empty() {
            details.push(format!("PRINT=[{}]", print.join(" ")));
        }
        let plot = chosen(&TS_DETAIL_PLOTS, &self.detail_plots);
        if !plot.is_empty() {
            details.push(format!("PLOT=[{}]", plot.join(" ")));
        }
        if !details.is_empty() {
            lines.push(format!("/MODELDETAILS {}", details.join(" ")));
        }
        let plots = chosen(&TS_SERIES_PLOTS, &self.plots);
        if !plots.is_empty() {
            lines.push(format!("/SERIESPLOT {}", plots.join(" ")));
        }
        let mut saves = Vec::new();
        for ((keyword, label), (on, root)) in TS_SAVES.iter().zip(&self.saves) {
            if !on {
                continue;
            }
            let root = root.trim();
            if root.is_empty() {
                saves.push((*keyword).to_string());
            } else if is_valid_name(root) {
                saves.push(format!("{keyword}({root})"));
            } else {
                return Err(t_args("more-tsm-bad-root", &[("label", t(label).into())]));
            }
        }
        if !saves.is_empty() {
            lines.push(format!("/SAVE {}", saves.join(" ")));
        }
        let mut auxiliary = Vec::new();
        if reestimate {
            auxiliary.push("REESTIMATE=YES".to_string());
        }
        let level = self.level.trim();
        if !level.is_empty() {
            match level.parse::<f64>() {
                Ok(v) if v > 0.0 && v < 100.0 => auxiliary.push(format!("CILEVEL={level}")),
                _ => return Err(t("more-tsm-level-range").into()),
            }
        }
        if let Some(n) = whole(&self.season, 1, t("more-tsm-what-season"))? {
            auxiliary.push(format!("SEASONLENGTH={n}"));
        }
        if !auxiliary.is_empty() {
            lines.push(format!("/AUXILIARY {}", auxiliary.join(" ")));
        }
        Ok((predict, lines))
    }
}

/// A list of lags as TSMODEL reads it: empty is order 0, one value an order.
/// One number in a box is an order, several are the lags; the syntax names lags, so an order
/// of 2 or more is written as the list of its lags.
fn lags(text: &str, what: &str) -> Result<String, String> {
    let mut list = Vec::new();
    for word in text.split([' ', ',']).filter(|w| !w.is_empty()) {
        list.push(whole(word, 0, what)?.unwrap_or(0));
    }
    if let [order] = list[..]
        && order >= 2
    {
        list = (1..=order).collect();
    }
    let words: Vec<String> = list.iter().map(u32::to_string).collect();
    Ok(match words.len() {
        0 => "0".into(),
        1 => words[0].clone(),
        _ => format!("[{}]", words.join(" ")),
    })
}

/// How one predictor enters a custom ARIMA model; empty boxes are the command's defaults.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct TsTransfer {
    pub variable: String,
    /// Orders or lags, as in the ARIMA boxes.
    pub num: String,
    pub den: String,
    pub num_seasonal: String,
    pub den_seasonal: String,
    pub diff: String,
    pub diff_seasonal: String,
    pub delay: String,
    /// Index into `TS_TRANSFORMS`.
    pub transform: usize,
}

/// An outlier at a known place.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct TsOutlier {
    /// A case number, or DATE words such as `YEAR=2 MONTH=3`.
    pub location: String,
    /// Index into `TS_OUTLIER_TYPES`.
    pub kind: usize,
}

impl TsTransfer {
    /// The subcommand, or None when every box is as the command has it.
    fn syntax(&self) -> Result<Option<String>, String> {
        let mut text = format!("/TRANSFERFUNCTION VARIABLES={}", self.variable);
        let before = text.len();
        for (keyword, value, what) in [
            ("NUM", &self.num, t("more-tsm-what-num-lag")),
            (
                "NUMSEASONAL",
                &self.num_seasonal,
                t("more-tsm-what-seasonal-num-lag"),
            ),
            ("DENOM", &self.den, t("more-tsm-what-den-lag")),
            (
                "DENOMSEASONAL",
                &self.den_seasonal,
                t("more-tsm-what-seasonal-den-lag"),
            ),
        ] {
            if !value.trim().is_empty() {
                text.push_str(&format!(" {keyword}={}", lags(value, what)?));
            }
        }
        for (keyword, value, what) in [
            ("DIFF", &self.diff, t("more-tsm-what-predictor-diff")),
            (
                "DIFFSEASONAL",
                &self.diff_seasonal,
                t("more-tsm-what-predictor-seasonal-diff"),
            ),
            ("DELAY", &self.delay, t("more-tsm-what-delay")),
        ] {
            if let Some(n) = whole(value, 0, what)? {
                text.push_str(&format!(" {keyword}={n}"));
            }
        }
        if self.transform > 0 {
            text.push_str(&format!(" TRANSFORM={}", TS_TRANSFORMS[self.transform].0));
        }
        Ok((text.len() > before).then_some(text))
    }
}

impl TsOutlier {
    fn syntax(&self) -> Result<String, String> {
        let at = self.location.trim();
        if at.is_empty() {
            return Err(t("more-tsm-outlier-location").into());
        }
        if at.chars().all(|c| c.is_ascii_digit()) {
            whole(at, 1, t("more-tsm-what-outlier-case"))?;
        }
        Ok(format!(
            "/OUTLIER LOCATION=[{at}] TYPE={}",
            TS_OUTLIER_TYPES[self.kind].0
        ))
    }
}

/// TSMODEL: one model for each dependent series.
#[derive(Clone, PartialEq, Debug)]
pub struct Tsmodel {
    pub dependents: Vec<String>,
    pub independents: Vec<String>,
    /// Index into `TS_METHODS`.
    pub method: usize,
    pub expert_arima: bool,
    pub expert_smoothing: bool,
    pub seasonal: bool,
    /// Index into `TS_SMOOTHING`.
    pub smoothing: usize,
    /// Index into `TS_TRANSFORMS`, for the smoothing and ARIMA methods.
    pub transform: usize,
    /// ARIMA: the order or the lags of each part; empty is none.
    pub ar: String,
    pub ma: String,
    pub ar_seasonal: String,
    pub ma_seasonal: String,
    pub diff: String,
    pub diff_seasonal: String,
    pub constant: bool,
    /// ARIMA: one row for each predictor that needs more than lag 0.
    pub transfers: Vec<TsTransfer>,
    /// ARIMA: outliers known beforehand.
    pub outliers: Vec<TsOutlier>,
    /// ARIMA and the expert modeler: search for outliers, of the types in `auto_types`.
    pub auto_outliers: bool,
    /// Flags of `TS_AUTO_OUTLIER_TYPES`; additive and level shift are the command's own.
    pub auto_types: [bool; 7],
    pub outputs: TsOutputs,
    /// The model file to write; empty: none.
    pub file: String,
    /// Empty: Model.
    pub prefix: String,
}

impl Default for Tsmodel {
    fn default() -> Self {
        Self {
            dependents: Vec::new(),
            independents: Vec::new(),
            method: 0,
            expert_arima: true,
            expert_smoothing: true,
            seasonal: true,
            smoothing: 2,
            transform: 0,
            ar: String::new(),
            ma: String::new(),
            ar_seasonal: String::new(),
            ma_seasonal: String::new(),
            diff: String::new(),
            diff_seasonal: String::new(),
            constant: true,
            transfers: Vec::new(),
            outliers: Vec::new(),
            auto_outliers: false,
            auto_types: [true, true, false, false, false, false, false],
            outputs: TsOutputs::default(),
            file: String::new(),
            prefix: String::new(),
        }
    }
}

impl Tsmodel {
    pub fn syntax(&self, data: &Dataset) -> Result<String, String> {
        if self.dependents.is_empty() {
            return Err(t("more-tsm-add-dependent").into());
        }
        numeric(data, self.dependents.iter().chain(&self.independents))?;
        if self.method == 1 && !self.independents.is_empty() {
            return Err(t("more-tsm-smoothing-no-predictors").into());
        }
        let (predict, mut lines) = self.outputs.parts(false)?;
        let mut model = format!("/MODEL DEPENDENT={}", self.dependents.join(" "));
        if !self.independents.is_empty() {
            model.push_str(&format!(" INDEPENDENT={}", self.independents.join(" ")));
        }
        if !self.file.trim().is_empty() {
            model.push_str(&format!(" OUTFILE={}", quote(self.file.trim())));
        }
        if !self.prefix.trim().is_empty() {
            model.push_str(&format!(" PREFIX={}", quote(self.prefix.trim())));
        }
        lines.push(model);
        let transform = match TS_TRANSFORMS[self.transform].0 {
            "NONE" => String::new(),
            t => format!(" TRANSFORM={t}"),
        };
        match self.method {
            0 => {
                let types: Vec<&str> = [
                    (self.expert_arima, "ARIMA"),
                    (self.expert_smoothing, "EXSMOOTH"),
                ]
                .iter()
                .filter(|(on, _)| *on)
                .map(|(_, k)| *k)
                .collect();
                if types.is_empty() {
                    return Err(t("more-tsm-expert-needs").into());
                }
                if types.len() < 2 || !self.seasonal {
                    let mut text = "/EXPERTMODELER".to_string();
                    if types.len() < 2 {
                        text.push_str(&format!(" TYPE={}", types[0]));
                    }
                    if !self.seasonal {
                        text.push_str(" TRYSEASONAL=NO");
                    }
                    lines.push(text);
                }
            }
            1 => lines.push(format!(
                "/EXSMOOTH TYPE={}{transform}",
                TS_SMOOTHING[self.smoothing].0
            )),
            _ => {
                let mut text = format!(
                    "/ARIMA AR={} MA={}",
                    lags(&self.ar, t("more-tsm-what-ar-lag"))?,
                    lags(&self.ma, t("more-tsm-what-ma-lag"))?
                );
                for (keyword, value, what) in [
                    (
                        "ARSEASONAL",
                        &self.ar_seasonal,
                        t("more-tsm-what-seasonal-ar-lag"),
                    ),
                    (
                        "MASEASONAL",
                        &self.ma_seasonal,
                        t("more-tsm-what-seasonal-ma-lag"),
                    ),
                ] {
                    if !value.trim().is_empty() {
                        text.push_str(&format!(" {keyword}={}", lags(value, what)?));
                    }
                }
                for (keyword, value, what) in [
                    ("DIFF", &self.diff, t("more-tsm-what-diff")),
                    (
                        "DIFFSEASONAL",
                        &self.diff_seasonal,
                        t("more-tsm-what-seasonal-diff"),
                    ),
                ] {
                    if let Some(n) = whole(value, 0, what)? {
                        text.push_str(&format!(" {keyword}={n}"));
                    }
                }
                if !self.constant {
                    text.push_str(" CONSTANT=NO");
                }
                text.push_str(&transform);
                lines.push(text);
                for name in &self.independents {
                    if let Some(row) = self.transfers.iter().find(|r| &r.variable == name) {
                        lines.extend(row.syntax()?);
                    }
                }
                for outlier in &self.outliers {
                    lines.push(outlier.syntax()?);
                }
            }
        }
        if self.auto_outliers && (self.method == 2 || (self.method == 0 && self.expert_arima)) {
            let types = chosen(&TS_AUTO_OUTLIER_TYPES, &self.auto_types);
            if types.is_empty() {
                return Err(t("more-tsm-tick-outlier-type").into());
            }
            let mut text = "/AUTOOUTLIER DETECT=ON".to_string();
            if types != ["ADDITIVE", "LEVELSHIFT"] {
                text.push_str(&format!(" TYPE=[{}]", types.join(" ")));
            }
            lines.push(text);
        }
        Ok(format!("{predict}TSMODEL {}.", lines.join("\n  ")))
    }
}

/// TSAPPLY: the models of a model file, as saved or estimated again.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Tsapply {
    pub file: String,
    pub reestimate: bool,
    /// Model identifiers (such as Model_1), separated by spaces; empty: every model.
    pub models: String,
    /// False: use only `models`; true: use all but `models`.
    pub drop: bool,
    pub outputs: TsOutputs,
    /// The model file to write; empty: none.
    pub out_file: String,
}

impl Tsapply {
    pub fn syntax(&self) -> Result<String, String> {
        if self.file.trim().is_empty() {
            return Err(t("more-tsm-choose-model-file").into());
        }
        let mut outputs = self.outputs.clone();
        if !self.reestimate {
            // residuals, fitted values and their limits need the data estimated again
            outputs.details[2] = false;
            outputs.details[3] = false;
            outputs.summary[1] = false;
            outputs.summary[2] = false;
            outputs.summary_plots[8] = false;
            outputs.summary_plots[9] = false;
            outputs.detail_plots = [false; 2];
            outputs.plots[2] = false;
            outputs.plots[4] = false;
            outputs.saves[3].0 = false;
        }
        let (predict, mut lines) = outputs.parts(self.reestimate)?;
        let mut model = format!("/MODEL FILE={}", quote(self.file.trim()));
        let ids: Vec<String> = self
            .models
            .split([' ', ','])
            .filter(|w| !w.is_empty())
            .map(quote)
            .collect();
        if !ids.is_empty() {
            let word = if self.drop { "DROP" } else { "KEEP" };
            model.push_str(&format!(" {word}=[{}]", ids.join(" ")));
        }
        if !self.out_file.trim().is_empty() {
            model.push_str(&format!(" OUTFILE={}", quote(self.out_file.trim())));
        }
        lines.push(model);
        Ok(format!("{predict}TSAPPLY {}.", lines.join("\n  ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data() -> Dataset {
        let mut s = statscraft_engine::session::Session::default();
        s.run(
            "DATA LIST LIST /a b.\nBEGIN DATA\n1 2\n2 3\nEND DATA.",
            None,
        )
        .unwrap();
        s.dataset().unwrap().clone()
    }

    #[test]
    fn tsmodel_text() {
        let d = Tsmodel {
            dependents: vec!["a".into()],
            ..Default::default()
        };
        assert_eq!(d.syntax(&data()).unwrap(), "TSMODEL /MODEL DEPENDENT=a.");
        let d = Tsmodel {
            dependents: vec!["a".into()],
            independents: vec!["b".into()],
            method: 2,
            ar: "1".into(),
            ma: "1 3".into(),
            diff: "1".into(),
            constant: false,
            transform: 2,
            file: "it's.json".into(),
            outputs: TsOutputs {
                last: "60".into(),
                details: [true, true, false, false],
                saves: [
                    (true, "fc".into()),
                    (false, String::new()),
                    (false, String::new()),
                    (true, String::new()),
                ],
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(
            d.syntax(&data()).unwrap(),
            "PREDICT THRU 60.\nTSMODEL /MODELDETAILS PRINT=[PARAMETERS FORECASTS]\n  \
             /SAVE PREDICTED(fc) NRESIDUAL\n  \
             /MODEL DEPENDENT=a INDEPENDENT=b OUTFILE='it''s.json'\n  \
             /ARIMA AR=1 MA=[1 3] DIFF=1 CONSTANT=NO TRANSFORM=LN."
        );
        assert!(Tsmodel::default().syntax(&data()).is_err());
    }

    #[test]
    fn one_number_is_an_order_written_as_its_lags() {
        assert_eq!(lags("", "lag").unwrap(), "0");
        assert_eq!(lags("1", "lag").unwrap(), "1");
        assert_eq!(lags("3", "lag").unwrap(), "[1 2 3]");
        assert_eq!(lags("2, 4", "lag").unwrap(), "[2 4]");
    }

    #[test]
    fn tsmodel_transfers_and_outliers() {
        let mut d = Tsmodel {
            dependents: vec!["a".into()],
            independents: vec!["b".into()],
            method: 2,
            ar: "1".into(),
            transfers: vec![
                // not a predictor now: left out
                TsTransfer {
                    variable: "z".into(),
                    num: "2".into(),
                    ..Default::default()
                },
                TsTransfer {
                    variable: "b".into(),
                    num: "1 3".into(),
                    den: "1".into(),
                    num_seasonal: "1".into(),
                    den_seasonal: "2 4".into(),
                    diff: "1".into(),
                    diff_seasonal: "1".into(),
                    delay: "2".into(),
                    transform: 1,
                },
            ],
            outliers: vec![
                TsOutlier {
                    location: "12".into(),
                    kind: 1,
                },
                TsOutlier {
                    location: " YEAR=2 MONTH=3 ".into(),
                    kind: 0,
                },
            ],
            auto_outliers: true,
            auto_types: [true, false, true, false, false, false, true],
            ..Default::default()
        };
        assert_eq!(
            d.syntax(&data()).unwrap(),
            "TSMODEL /MODEL DEPENDENT=a INDEPENDENT=b\n  /ARIMA AR=1 MA=0\n  \
             /TRANSFERFUNCTION VARIABLES=b NUM=[1 3] NUMSEASONAL=1 DENOM=1 DENOMSEASONAL=[2 4] \
             DIFF=1 DIFFSEASONAL=1 DELAY=2 TRANSFORM=SQRT\n  \
             /OUTLIER LOCATION=[12] TYPE=LEVELSHIFT\n  \
             /OUTLIER LOCATION=[YEAR=2 MONTH=3] TYPE=ADDITIVE\n  \
             /AUTOOUTLIER DETECT=ON TYPE=[ADDITIVE INNOVATIONAL ADDITIVEPATCH]."
        );
        // an untouched row and the default types write nothing but the switch
        d.transfers[1] = TsTransfer {
            variable: "b".into(),
            ..Default::default()
        };
        d.outliers.clear();
        d.auto_types = Tsmodel::default().auto_types;
        let text = d.syntax(&data()).unwrap();
        assert!(
            text.ends_with("/ARIMA AR=1 MA=0\n  /AUTOOUTLIER DETECT=ON."),
            "{text}"
        );
        // the expert modeler takes the search, but only when it tries ARIMA
        d.method = 0;
        assert!(
            d.syntax(&data())
                .unwrap()
                .ends_with("INDEPENDENT=b\n  /AUTOOUTLIER DETECT=ON.")
        );
        d.expert_arima = false;
        assert!(!d.syntax(&data()).unwrap().contains("AUTOOUTLIER"));
        d.method = 2;
        d.outliers = vec![TsOutlier::default()];
        assert!(d.syntax(&data()).is_err());
        d.outliers[0].location = "0".into();
        assert!(d.syntax(&data()).is_err());
        d.outliers.clear();
        d.auto_types = [false; 7];
        assert!(d.syntax(&data()).is_err());
    }

    #[test]
    fn tsapply_text() {
        let d = Tsapply {
            file: "m.json".into(),
            reestimate: true,
            models: "Model_1 Model_2".into(),
            drop: true,
            outputs: TsOutputs {
                details: [false, true, true, false],
                summary: [false, true, false],
                summary_plots: std::array::from_fn(|i| i == 2 || i == 9),
                detail_plots: [false, true],
                level: "90".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(
            d.syntax().unwrap(),
            "TSAPPLY /MODELSUMMARY PRINT=[RESIDACF] PLOT=[RMSE RESIDPACF]\n  \
             /MODELDETAILS PRINT=[FORECASTS RESIDACF] PLOT=[RESIDPACF]\n  \
             /AUXILIARY REESTIMATE=YES CILEVEL=90\n  \
             /MODEL FILE='m.json' DROP=['Model_1' 'Model_2']."
        );
        // residual autocorrelations need re-estimation
        let d = Tsapply {
            reestimate: false,
            ..d
        };
        let syntax = d.syntax().unwrap();
        assert!(!syntax.contains("RESIDACF"), "{syntax}");
        // no statistic left to compare models by hides the table
        assert!(
            syntax.starts_with("TSAPPLY /MODELSUMMARY PRINT=NONE PLOT=[RMSE]\n"),
            "{syntax}"
        );
        let (_, errors) = statscraft_syntax::parse(&syntax);
        assert!(errors.is_empty(), "{syntax}\n{errors:?}");
        assert!(Tsapply::default().syntax().is_err());
    }
}
