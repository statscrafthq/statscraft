//! The complex samples General Linear Model (CSGLM) and Logistic Regression (CSLOGISTIC)
//! dialogs: one model of a dependent on factors and covariates, fitted on the design of a plan
//! file. Options left as they are add nothing to the syntax.

use crate::advanced_dialogs::{
    ContrastTest, MeansTable, Terms, ci_level, coefficient, covariate_values, full_factorial,
    main_effects, model_variables, one_form, plan_file, row_part, same_term,
};
use crate::analyze_dialogs::keywords;
use crate::dialogs::whole;
use crate::i18n::{t, t_args};
use crate::stats_dialogs::{numeric, parse};
use crate::survival_dialog::{event, saved};
use crate::syntax_text::{number, quote, value};
use statscraft_data::{Dataset, is_valid_name};

/// INCLUDE of INTERCEPT, keyword and label; the first is the default.
pub const CS_INTERCEPTS: [(&str, &str); 3] = [
    ("YES", "models-cs-include"),
    ("NO", "models-cs-leave-out"),
    ("ONLY", "models-cs-intercept-alone"),
];

/// The statistics of the estimates, keyword and label; the last is for CSLOGISTIC only.
pub const CS_STATISTICS: [(&str, &str); 7] = [
    ("PARAMETER", "models-cs-estimates"),
    ("SE", "models-cs-standard-error"),
    ("TTEST", "models-cs-t-test"),
    ("CINTERVAL", "models-cs-confidence-interval"),
    ("DEFF", "models-cs-design-effect"),
    ("DEFFSQRT", "models-cs-design-effect-root"),
    ("EXP", "models-cs-exponentiated"),
];

/// The statistics each command shows without STATISTICS: the engine's choice for CSGLM, none
/// for CSLOGISTIC.
const GLM_STATISTICS: [bool; 7] = [true, true, true, true, false, false, false];

/// TYPE of TEST; the first is the default.
pub const CS_TESTS: [(&str, &str); 4] = [
    ("F", "models-cs-wald-f"),
    ("ADJF", "models-cs-adjusted-wald-f"),
    ("CHISQUARE", "models-cs-wald-chi-square"),
    ("ADJCHISQUARE", "models-cs-adjusted-wald-chi-square"),
];

/// PADJUST of TEST; the first is the default.
pub const CS_ADJUSTMENTS: [(&str, &str); 5] = [
    ("LSD", "models-cs-lsd"),
    ("BONFERRONI", "Bonferroni"),
    ("SEQBONFERRONI", "models-cs-sequential-bonferroni"),
    ("SIDAK", "Sidak"),
    ("SEQSIDAK", "models-cs-sequential-sidak"),
];

/// CONTRAST of EMMEANS; the first is the default.
pub const CS_CONTRASTS: [(&str, &str); 6] = [
    ("SIMPLE", "models-cs-contrast-simple"),
    ("DEVIATION", "models-cs-contrast-deviation"),
    ("DIFFERENCE", "models-cs-contrast-difference"),
    ("HELMERT", "models-cs-contrast-helmert"),
    ("REPEATED", "models-cs-contrast-repeated"),
    ("POLYNOMIAL", "models-cs-contrast-polynomial"),
];

/// The tables of PRINT, keyword and label; the last two are for CSLOGISTIC only.
pub const CS_PRINT: [(&str, &str); 8] = [
    ("SAMPLEINFO", "models-cs-sample-information"),
    ("VARIABLEINFO", "models-cs-variable-information"),
    ("SUMMARY", "models-cs-model-summary"),
    ("LMATRIX", "models-cs-test-coefficients"),
    ("COVB", "models-covariance-of-estimates"),
    ("CORB", "models-correlation-of-estimates"),
    ("CLASSTABLE", "models-cs-classification-table"),
    ("HISTORY", "models-iteration-history"),
];

/// The tables shown without PRINT.
const DEFAULT_PRINT: [bool; 8] = [true, true, true, false, false, false, false, false];

/// The variables of SAVE, keyword and label, for CSGLM and for CSLOGISTIC.
pub const GLM_SAVE: [(&str, &str); 2] = [
    ("PRED", "models-cs-predicted-values"),
    ("RESID", "models-residuals"),
];
pub const LOGISTIC_SAVE: [(&str, &str); 2] = [
    ("PREDPROB", "models-cs-predicted-probabilities"),
    ("PREDVAL", "models-predicted-category"),
];

/// A category or level: the reference of the logistic dependent and of a factor in an odds
/// ratio, and the level a factor is held at; the first is the default. For a covariate held at
/// a value the first stands for its mean and Lowest is not offered.
pub const CS_LEVELS: [&str; 3] = ["models-cs-highest", "models-cs-lowest", "models-value"];

/// One ODDSRATIOS subcommand: the odds ratios of one factor or covariate.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct OddsRatio {
    pub variable: String,
    /// A factor: index into `CS_LEVELS` for its reference level.
    pub level: usize,
    /// A factor: the reference value when `level` is Value. A covariate: its changes,
    /// separated by spaces (empty: 1).
    pub reference: String,
    /// What the other factors and covariates are held at.
    pub control: Vec<Held>,
    /// The variable was a covariate when its level or changes were given.
    pub covariate: bool,
}

/// A factor or covariate held at a level in an odds ratio.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Held {
    pub name: String,
    /// Index into `CS_LEVELS`: 0 is the highest level of a factor or the mean of a covariate.
    pub level: usize,
    pub value: String,
    /// The variable was a covariate when its level and value were given.
    pub covariate: bool,
}

/// LINK FUNCTION of CSORDINAL, keyword and label; the first is the default.
pub const ORDINAL_LINKS: [(&str, &str); 5] = [
    ("LOGIT", "Logit"),
    ("PROBIT", "Probit"),
    ("CLOGLOG", "models-cs-cloglog"),
    ("NLOGLOG", "models-cs-nloglog"),
    ("CAUCHIT", "Cauchit"),
];

/// The tests and tables NONPARALLEL gives, keyword and label.
pub const ORDINAL_PARALLEL: [(&str, &str); 3] = [
    ("TEST", "models-cs-parallel-test"),
    ("PARAMETER", "models-cs-general-estimates"),
    ("COVB", "models-cs-general-covariance"),
];

/// The variables of SAVE for CSORDINAL, keyword and label; the first two take a root.
pub const ORDINAL_SAVE: [(&str, &str); 5] = [
    ("CUMPROB", "models-cs-cumulative-probabilities"),
    ("PREDPROB", "models-cs-predicted-probabilities"),
    ("PREDVAL", "models-predicted-category"),
    ("PREDVALPROB", "models-cs-predicted-category-probability"),
    ("OBSVALPROB", "models-cs-observed-category-probability"),
];

/// What only CSORDINAL has beyond the other models.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct CsOrdinal {
    /// Index into `ORDINAL_LINKS`.
    pub link: usize,
    /// The categories are ordered from the highest down.
    pub descending: bool,
    /// One flag per entry of `ORDINAL_PARALLEL`.
    pub parallel: [bool; 3],
    /// One flag per entry of `ORDINAL_SAVE`, and the names (a root for the first two).
    pub save: [bool; 5],
    pub save_names: [String; 5],
    /// How many cumulative and category probabilities get a variable (empty: all that exist).
    pub cumulative_count: String,
    pub category_count: String,
}

/// The tables of PRINT for CSCOXREG, keyword and label; the last is the iteration history.
pub const COX_PRINT: [(&str, &str); 8] = [
    ("SAMPLEINFO", "models-cs-sample-information"),
    ("EVENTINFO", "models-cs-event-info"),
    ("RISKINFO", "models-cs-risk-info"),
    ("LMATRIX", "models-cs-test-coefficients"),
    ("COVB", "models-covariance-of-estimates"),
    ("CORB", "models-correlation-of-estimates"),
    ("BASELINE", "models-cs-baseline-functions"),
    ("HISTORY", "models-iteration-history"),
];

/// The tables CSCOXREG shows without PRINT.
const COX_DEFAULT_PRINT: [bool; 8] = [true, true, false, false, false, false, false, false];

/// TIES of CSCOXREG; the first is the default.
pub const COX_TIES: [(&str, &str); 2] = [("EFRON", "Efron"), ("BRESLOW", "Breslow")];

/// BASELINE of SURVIVALMETHOD; the first leaves the choice to the ties method.
pub const COX_BASELINES: [(&str, &str); 4] = [
    ("", "models-cs-as-ties"),
    ("EFRON", "Efron"),
    ("BRESLOW", "Breslow"),
    ("PRODUCTLIMIT", "models-cs-product-limit"),
];

/// CI of SURVIVALMETHOD, the scale of the survival interval; the first is the default.
pub const COX_INTERVALS: [(&str, &str); 3] = [
    ("LOG", "models-cs-log-survival"),
    ("ORIGINAL", "models-cs-survival-itself"),
    ("LML", "models-cs-lml-survival"),
];

/// The variables of SAVE for CSCOXREG, keyword and label; the first three take a root.
pub const COX_SAVE: [(&str, &str); 13] = [
    ("SCHOENFELD", "models-cs-schoenfeld"),
    ("SCORE", "models-cs-score-residuals"),
    ("DFBETA", "DfBeta"),
    ("MARTINGALE", "models-cs-martingale"),
    ("DEVIANCE", "models-cs-deviance-residuals"),
    ("COXSNELL", "models-cs-cox-snell"),
    ("XBETA", "models-cs-linear-predictor"),
    ("SURVIVAL", "models-survival"),
    ("LCL_SURVIVAL", "models-cs-survival-lower"),
    ("UCL_SURVIVAL", "models-cs-survival-upper"),
    ("CUMHAZARD", "models-cumulative-hazard"),
    ("LCL_CUMHAZARD", "models-cs-hazard-lower"),
    ("UCL_CUMHAZARD", "models-cs-hazard-upper"),
];

/// The functions PLOT draws, keyword and label.
pub const COX_PLOTS: [(&str, &str); 4] = [
    ("SURVIVAL", "models-survival"),
    ("CUMHAZARD", "models-cumulative-hazard"),
    ("LML", "models-cs-lml-survival"),
    ("OMS", "models-one-minus-survival"),
];

/// What only CSCOXREG has beyond the other models. The end time is the model's `dependent`.
#[derive(Clone, PartialEq, Debug)]
pub struct CsCox {
    /// The start time; empty when every record is at risk from the beginning.
    pub start: String,
    pub status: String,
    /// The event is a range of values rather than a list.
    pub event_range: bool,
    pub event_values: String,
    pub event_from: String,
    pub event_to: String,
    /// Each value of this variable has its own baseline hazard; may be empty.
    pub strata: String,
    /// Index into `COX_TIES`.
    pub ties: usize,
    /// Index into `COX_BASELINES` and `COX_INTERVALS`.
    pub baseline: usize,
    pub interval: usize,
    /// One flag per entry of `COX_PRINT`, and every n-th iteration in the history.
    pub print: [bool; 8],
    pub history: String,
    /// One flag per entry of `COX_SAVE`, and the names (a root for the first three).
    pub save: [bool; 13],
    pub save_names: [String; 13],
    /// One flag per entry of `COX_PLOTS`, and whether the plots carry intervals.
    pub plots: [bool; 4],
    pub plot_ci: bool,
    /// One line per model variable held at a value: `name value`; may be empty.
    pub pattern: String,
    /// A factor that gets one line per level; may be empty.
    pub pattern_by: String,
}

impl Default for CsCox {
    fn default() -> Self {
        Self {
            start: String::new(),
            status: String::new(),
            event_range: false,
            event_values: String::new(),
            event_from: String::new(),
            event_to: String::new(),
            strata: String::new(),
            ties: 0,
            baseline: 0,
            interval: 0,
            print: COX_DEFAULT_PRINT,
            history: "1".into(),
            save: Default::default(),
            save_names: Default::default(),
            plots: [false; 4],
            plot_ci: false,
            pattern: String::new(),
            pattern_by: String::new(),
        }
    }
}

/// CSGLM, CSLOGISTIC, CSORDINAL (`ordinal` is set, and `logistic` too) or CSCOXREG (`cox` is
/// set, and `dependent` is its end time).
#[derive(Clone, PartialEq, Debug)]
pub struct SampleModel {
    pub logistic: bool,
    pub ordinal: Option<CsOrdinal>,
    pub cox: Option<CsCox>,
    pub plan: String,
    pub dependent: String,
    /// CSLOGISTIC: index into `CS_LEVELS`.
    pub reference: usize,
    pub reference_value: String,
    pub factors: Vec<String>,
    pub covariates: Vec<String>,
    /// Index into `GENLIN_MODELS`: main effects, full factorial or custom terms.
    pub model: usize,
    pub terms: Terms,
    /// Index into `CS_INTERCEPTS`.
    pub intercept: usize,
    pub show_intercept: bool,
    /// One flag per entry of `CS_STATISTICS`.
    pub statistics: [bool; 7],
    /// Index into `CS_TESTS`.
    pub test_type: usize,
    /// Index into `CS_ADJUSTMENTS`.
    pub adjustment: usize,
    /// Custom tests; a row may end with `= value`, its hypothesized value.
    pub tests: Vec<ContrastTest>,
    /// CSGLM: tables of estimated marginal means and the values the covariates are held at.
    pub means: Vec<MeansTable>,
    pub means_at: Vec<(String, String)>,
    /// CSLOGISTIC.
    pub odds: Vec<OddsRatio>,
    pub ci_level: String,
    /// Empty: the design's own degrees of freedom.
    pub df: String,
    /// CSLOGISTIC: MXITER, MXSTEP, PCONVERGE, LCONVERGE and CHKSEP.
    pub iterations: String,
    pub halvings: String,
    pub pconverge: String,
    pub lconverge: String,
    pub separation: String,
    /// The subpopulation: a variable and its value.
    pub domain: String,
    pub domain_value: String,
    /// User-missing values of factors and design variables are valid.
    pub include: bool,
    /// One flag per entry of `CS_PRINT`.
    pub print: [bool; 8],
    /// CSLOGISTIC: every n-th iteration in the history.
    pub history: String,
    /// One flag per entry of `GLM_SAVE` or `LOGISTIC_SAVE`, and the names (a root for
    /// PREDPROB); empty: the command's own.
    pub save: [bool; 2],
    pub save_names: [String; 2],
    /// CSLOGISTIC: how many categories get a predicted probability.
    pub probabilities: String,
}

impl Default for SampleModel {
    fn default() -> Self {
        Self::new(false)
    }
}

impl SampleModel {
    pub fn new(logistic: bool) -> Self {
        Self {
            logistic,
            ordinal: None,
            cox: None,
            plan: String::new(),
            dependent: String::new(),
            reference: 0,
            reference_value: String::new(),
            factors: Vec::new(),
            covariates: Vec::new(),
            model: 0,
            terms: Terms::default(),
            intercept: 0,
            show_intercept: true,
            statistics: if logistic { [false; 7] } else { GLM_STATISTICS },
            test_type: 0,
            adjustment: 0,
            tests: Vec::new(),
            means: Vec::new(),
            means_at: Vec::new(),
            odds: Vec::new(),
            ci_level: "95".into(),
            df: String::new(),
            iterations: "100".into(),
            halvings: "5".into(),
            pconverge: "0.000001".into(),
            lconverge: "0".into(),
            separation: "20".into(),
            domain: String::new(),
            domain_value: String::new(),
            include: false,
            print: DEFAULT_PRINT,
            history: "1".into(),
            save: [false; 2],
            save_names: Default::default(),
            probabilities: "25".into(),
        }
    }

    pub fn new_ordinal() -> Self {
        Self {
            ordinal: Some(CsOrdinal::default()),
            ..Self::new(true)
        }
    }

    pub fn new_cox() -> Self {
        Self {
            cox: Some(CsCox::default()),
            statistics: [false; 7],
            ..Self::new(false)
        }
    }

    /// The statistics and tables this command offers: CSGLM has neither EXP nor the last two
    /// tables.
    pub fn offered(&self) -> (usize, usize) {
        if self.logistic || self.cox.is_some() {
            (7, 8)
        } else {
            (6, 6)
        }
    }

    /// Drops the odds ratios and held values of variables taken out of Factors and Covariates,
    /// and starts over the level and value of one that moved between the two lists, so a
    /// factor's value is never read as a covariate's change.
    pub fn forget_old_odds(&mut self) {
        let (factors, covariates) = (&self.factors, &self.covariates);
        // Some(true) for a covariate, Some(false) for a factor
        let role = |n: &str| {
            if factors.iter().any(|f| f == n) {
                Some(false)
            } else {
                covariates.iter().any(|c| c == n).then_some(true)
            }
        };
        self.odds
            .retain(|o| o.variable.is_empty() || role(&o.variable).is_some());
        for o in &mut self.odds {
            if let Some(covariate) = role(&o.variable)
                && covariate != o.covariate
            {
                o.covariate = covariate;
                o.level = 0;
                o.reference.clear();
            }
            o.control.retain(|h| role(&h.name).is_some());
            for h in &mut o.control {
                let covariate = role(&h.name) == Some(true);
                if covariate != h.covariate {
                    h.covariate = covariate;
                    h.level = 0;
                    h.value.clear();
                }
            }
        }
    }

    pub fn model_variables(&self) -> Vec<String> {
        [&self.factors[..], &self.covariates[..]].concat()
    }

    pub fn syntax(&self, data: &Dataset) -> Result<String, String> {
        if let Some(c) = &self.cox {
            return self.cox_syntax(c, data);
        }
        let command = match (&self.ordinal, self.logistic) {
            (Some(_), _) => "CSORDINAL",
            (None, true) => "CSLOGISTIC",
            (None, false) => "CSGLM",
        };
        let plan = plan_file(&self.plan)?;
        let variables = model_variables(&self.dependent, &self.factors, &self.covariates)?;
        let dependent = self.dependent.trim();
        let mut numbers: Vec<&String> = self.covariates.iter().collect();
        if !self.logistic {
            numbers.push(&self.dependent);
        }
        numeric(data, numbers)?;
        // values are quoted for strings and for dates and times
        let quoted = |name: &str| match data.variable(name) {
            Ok(v) => Ok(v.is_string() || crate::edits::shows_date(v.format())),
            Err(_) => Err(t_args(
                "models-surv-no-longer-variable",
                &[("name", name.into())],
            )),
        };

        let mut text = format!("{command} {dependent}");
        if self.ordinal.as_ref().is_some_and(|o| o.descending) {
            text.push_str("(DESCENDING)");
        } else if self.logistic && self.ordinal.is_none() && self.reference > 0 {
            let reference = match self.reference {
                1 => "LOW".to_string(),
                _ => match self.reference_value.trim() {
                    "" => return Err(t("models-cs-give-reference").into()),
                    given => value(given, quoted(dependent)?)?,
                },
            };
            text.push_str(&format!("({reference})"));
        }
        text.push_str(&variables[dependent.len()..]);
        text.push_str(&plan);

        let model = self.model_variables();
        // CSORDINAL has thresholds instead of an intercept
        let thresholds = self.ordinal.is_some();
        let only = self.intercept == 2 && !thresholds;
        let intercept = self.intercept != 1 || thresholds;
        if !intercept && model.is_empty() {
            return Err(t("models-cs-no-intercept-needs").into());
        }
        let main = main_effects(&model);
        let terms = match self.model {
            _ if only => Vec::new(),
            0 => main.clone(),
            1 => full_factorial(&self.factors, &self.covariates)?,
            _ => {
                self.terms.syntax(&model, t("models-adv-the-model"))?;
                self.terms.terms.clone()
            }
        };
        if !only && terms != main {
            let written: Vec<String> = terms.iter().map(|t| t.join("*")).collect();
            text.push_str(&format!("\n  /MODEL {}", written.join(" ")));
        }
        let mut parts = Vec::new();
        if thresholds {
            // no INTERCEPT subcommand
        } else if self.intercept > 0 {
            parts.push(format!("INCLUDE={}", CS_INTERCEPTS[self.intercept].0));
        } else if !self.show_intercept {
            parts.push("SHOW=NO".into());
        }
        if !parts.is_empty() {
            text.push_str(&format!("\n  /INTERCEPT {}", parts.join(" ")));
        }
        for (i, test) in self.tests.iter().enumerate().filter(|_| !thresholds) {
            text.push_str(&custom(test, &terms, intercept, i + 1)?);
        }
        // a variable the terms leave out has no means or odds ratios
        let in_model = |name: &str| terms.iter().any(|t| t.iter().any(|v| v == name));
        if !self.logistic {
            text.push_str(&self.means_syntax(&in_model)?);
        } else {
            for (i, o) in self.odds.iter().enumerate() {
                text.push_str(&self.odds_syntax(o, i + 1, &quoted, &in_model)?);
            }
        }

        if let Some(o) = &self.ordinal
            && o.link > 0
        {
            text.push_str(&format!("\n  /LINK FUNCTION={}", ORDINAL_LINKS[o.link].0));
            if self.statistics[6] || !self.odds.is_empty() {
                return Err(t("models-cs-exp-needs-logit").into());
            }
        }
        let criteria = self.criteria()?;
        if !criteria.is_empty() {
            text.push_str(&format!("\n  /CRITERIA {}", criteria.join(" ")));
        }
        let (statistics, tables) = self.offered();
        let flags = &self.statistics[..statistics];
        let defaults = if self.logistic {
            &[false; 7][..statistics]
        } else {
            &GLM_STATISTICS[..statistics]
        };
        if flags != defaults {
            let chosen = keywords(&CS_STATISTICS, flags);
            if chosen.is_empty() {
                return Err(t("models-cs-choose-statistic").into());
            }
            text.push_str(&format!("\n  /STATISTICS {}", chosen.join(" ")));
        }
        text.push_str(&self.test_syntax());
        text.push_str(&self.domain_syntax(&[dependent], &quoted)?);
        if self.include {
            text.push_str("\n  /MISSING CLASSMISSING=INCLUDE");
        }
        let print = &self.print[..tables];
        if print != &DEFAULT_PRINT[..tables] {
            let every = match self.logistic && print.last() == Some(&true) {
                true => whole(&self.history, 1, t("models-cs-the-history-step"))?,
                false => None,
            };
            let print: Vec<String> = keywords(&CS_PRINT, print)
                .into_iter()
                .map(|k| match every {
                    Some(n) if k == "HISTORY" && n != 1 => format!("HISTORY({n})"),
                    _ => k.to_string(),
                })
                .collect();
            let print = match print.is_empty() {
                true => "NONE".to_string(),
                false => print.join(" "),
            };
            text.push_str(&format!("\n  /PRINT {print}"));
        }
        if let Some(o) = &self.ordinal {
            let chosen = keywords(&ORDINAL_PARALLEL, &o.parallel);
            if !chosen.is_empty() {
                text.push_str(&format!("\n  /NONPARALLEL {}", chosen.join(" ")));
            }
            text.push_str(&Self::ordinal_save(o, data)?);
        } else {
            text.push_str(&self.save_syntax(data)?);
        }
        text.push('.');
        Ok(text)
    }

    /// `/TEST` when the type or the adjustment is not the default.
    fn test_syntax(&self) -> String {
        let mut parts = Vec::new();
        if self.test_type > 0 {
            parts.push(format!("TYPE={}", CS_TESTS[self.test_type].0));
        }
        if self.adjustment > 0 {
            parts.push(format!("PADJUST={}", CS_ADJUSTMENTS[self.adjustment].0));
        }
        match parts.is_empty() {
            true => String::new(),
            false => format!("\n  /TEST {}", parts.join(" ")),
        }
    }

    /// `/DOMAIN`: the variable is none of `others` and not in the model.
    fn domain_syntax(
        &self,
        others: &[&str],
        quoted: &dyn Fn(&str) -> Result<bool, String>,
    ) -> Result<String, String> {
        let domain = self.domain.trim();
        if domain.is_empty() {
            return Ok(String::new());
        }
        if others.contains(&domain) || self.model_variables().iter().any(|n| n == domain) {
            return Err(t_args(
                "models-cs-domain-in-model",
                &[("name", domain.into())],
            ));
        }
        let given = match self.domain_value.trim() {
            "" => {
                return Err(t_args(
                    "models-cs-give-domain-value",
                    &[("name", domain.into())],
                ));
            }
            given => value(given, quoted(domain)?)?,
        };
        Ok(format!("\n  /DOMAIN VARIABLE={domain}({given})"))
    }

    /// One `/EMMEANS` per table.
    fn means_syntax(&self, in_model: &dyn Fn(&str) -> bool) -> Result<String, String> {
        let mut text = String::new();
        // the values count only for tables of means
        let mut other = Vec::new();
        if !self.means.is_empty() {
            for (n, v) in covariate_values(&self.covariates, &self.means_at)? {
                if !in_model(n) {
                    return Err(t_args("models-cs-means-hold", &[("name", n.into())]));
                }
                other.push(format!("{n}({v})"));
            }
        }
        for (i, table) in self.means.iter().enumerate() {
            let (crossed, compare) = table.checked(&self.factors, i + 1)?;
            if let Some(f) = crossed.iter().find(|f| !in_model(f)) {
                return Err(t_args(
                    "models-cs-means-not-in-model",
                    &[("name", (*f).into()), ("n", (i + 1).into())],
                ));
            }
            let mut parts = Vec::new();
            if !crossed.is_empty() {
                parts.push(format!("TABLES={}", crossed.join("*")));
            }
            if !other.is_empty() {
                parts.push(format!("OTHER=[{}]", other.join(" ")));
            }
            if let Some(c) = compare {
                parts.push(format!("COMPARE={c}"));
                if table.contrast > 0 {
                    parts.push(format!("CONTRAST={}", CS_CONTRASTS[table.contrast].0));
                }
            }
            text.push_str("\n  /EMMEANS");
            if !parts.is_empty() {
                text.push_str(&format!(" {}", parts.join(" ")));
            }
        }
        Ok(text)
    }

    /// `/ODDSRATIOS FACTOR=[...]` or `COVARIATE=[...]`, with `CONTROL=[...]` when the others are
    /// held at given values.
    fn odds_syntax(
        &self,
        o: &OddsRatio,
        n: usize,
        quoted: &dyn Fn(&str) -> Result<bool, String>,
        in_model: &dyn Fn(&str) -> bool,
    ) -> Result<String, String> {
        let variable = o.variable.trim();
        // the level of a factor: nothing for the highest (the default), LOW, or a value typed,
        // always quoted for strings and formatted values, so a category "Low" stays a value
        let level = |name: &str, level: usize, given: &str| -> Result<Option<String>, String> {
            match level {
                0 => Ok(None),
                1 => Ok(Some("LOW".into())),
                _ => match given.trim() {
                    "" => Err(t_args(
                        "models-cs-give-odds-value",
                        &[("name", name.into()), ("n", n.into())],
                    )),
                    given => value(given, quoted(name)?).map(Some),
                },
            }
        };
        let listed = |name: &str| {
            self.factors
                .iter()
                .chain(&self.covariates)
                .any(|m| m == name)
        };
        if listed(variable) && !in_model(variable) {
            return Err(t_args(
                "models-cs-odds-not-in-model",
                &[("name", variable.into()), ("n", n.into())],
            ));
        }
        let mut text = if self.factors.iter().any(|f| f == variable) {
            match level(variable, o.level, &o.reference)? {
                None => format!("FACTOR=[{variable}]"),
                Some(at) => format!("FACTOR=[{variable}({at})]"),
            }
        } else if self.covariates.iter().any(|c| c == variable) {
            let mut changes = Vec::new();
            for change in o.reference.split_whitespace() {
                let c = parse(
                    change,
                    &t_args(
                        "models-cs-the-change",
                        &[("name", variable.into()), ("n", n.into())],
                    ),
                )?;
                if c == 0.0 {
                    return Err(t_args(
                        "models-cs-change-zero",
                        &[("name", variable.into()), ("n", n.into())],
                    ));
                }
                changes.push(number(c));
            }
            match changes.is_empty() {
                true => format!("COVARIATE=[{variable}]"),
                false => format!("COVARIATE=[{variable}({})]", changes.join(" ")),
            }
        } else if variable.is_empty() {
            return Err(t_args("models-cs-choose-odds-variable", &[("n", n.into())]));
        } else {
            return Err(t_args(
                "models-cs-odds-gone",
                &[("name", variable.into()), ("n", n.into())],
            ));
        };
        let mut control = Vec::new();
        for name in self.model_variables().iter().filter(|m| *m != variable) {
            let Some(held) = o.control.iter().find(|h| &h.name == name) else {
                continue;
            };
            let written = if self.factors.contains(name) {
                level(name, held.level, &held.value)?
            } else if held.level == 1 {
                return Err(t_args(
                    "models-cs-odds-covariate-held",
                    &[("name", name.into()), ("n", n.into())],
                ));
            } else if held.level == 2 {
                Some(number(parse(
                    &held.value,
                    &t_args(
                        "models-cs-the-held-value",
                        &[("name", name.into()), ("n", n.into())],
                    ),
                )?))
            } else {
                None
            };
            let Some(written) = written else {
                continue;
            };
            if !in_model(name) {
                return Err(t_args(
                    "models-cs-odds-holds",
                    &[("name", name.into()), ("n", n.into())],
                ));
            }
            control.push(format!("{name}({written})"));
        }
        if !control.is_empty() {
            text.push_str(&format!(" CONTROL=[{}]", control.join(" ")));
        }
        Ok(format!("\n  /ODDSRATIOS {text}"))
    }

    /// The criteria that differ from their defaults.
    fn criteria(&self) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        let level = ci_level(&self.ci_level)?;
        if level != 95.0 {
            out.push(format!("CILEVEL={}", number(level)));
        }
        if !self.df.trim().is_empty() {
            let df = parse(&self.df, t("models-cs-the-df"))?;
            if df <= 0.0 {
                return Err(t("models-cs-df-positive").into());
            }
            out.push(format!("DF={}", number(df)));
        }
        if !self.logistic && self.cox.is_none() {
            return Ok(out);
        }
        if self.cox.as_ref().is_some_and(|c| c.ties > 0) {
            out.push("TIES=BRESLOW".into());
        }
        let numbers = [
            (
                "CHKSEP",
                &self.separation,
                0,
                20,
                t("models-cs-the-separation"),
            ),
            (
                "MXITER",
                &self.iterations,
                0,
                100,
                t("models-the-maximum-iterations"),
            ),
            (
                "MXSTEP",
                &self.halvings,
                1,
                5,
                t("models-cs-the-step-halving"),
            ),
        ];
        for (keyword, text, least, default, what) in numbers {
            // a time-to-event model has no separation check
            if keyword == "CHKSEP" && self.cox.is_some() {
                continue;
            }
            match whole(text, least, what)? {
                Some(n) if n != default => out.push(format!("{keyword}={n}")),
                _ => {}
            }
        }
        for (keyword, text, default, what) in [
            (
                "LCONVERGE",
                &self.lconverge,
                0.0,
                t("models-cs-the-lconverge"),
            ),
            (
                "PCONVERGE",
                &self.pconverge,
                1e-6,
                t("models-cs-the-pconverge"),
            ),
        ] {
            if text.trim().is_empty() {
                continue;
            }
            let v = parse(text, what)?;
            if v < 0.0 {
                return Err(t_args("models-cs-at-least-zero", &[("what", what.into())]));
            }
            if v != default {
                out.push(format!("{keyword}=[{}]", number(v)));
            }
        }
        Ok(out)
    }

    /// CSCOXREG: the time and status variables first, then the sections of the dialog. There is
    /// no intercept, so the model needs at least one factor or covariate.
    fn cox_syntax(&self, c: &CsCox, data: &Dataset) -> Result<String, String> {
        let plan = plan_file(&self.plan)?;
        let (start, end) = (c.start.trim(), self.dependent.trim());
        let (status, strata) = (c.status.trim(), c.strata.trim());
        if end.is_empty() {
            return Err(t("models-cs-choose-end-time").into());
        }
        if status.is_empty() {
            return Err(t("models-choose-status").into());
        }
        let model = self.model_variables();
        if model.is_empty() {
            return Err(t("models-cs-add-factor-or-covariate").into());
        }
        let roles = [
            (start, t("models-cs-role-start")),
            (end, t("models-cs-role-end")),
            (status, t("models-cs-role-status")),
            (strata, t("models-cs-role-strata")),
        ];
        for (i, (name, role)) in roles.iter().enumerate() {
            if name.is_empty() {
                continue;
            }
            if model.iter().any(|m| m.eq_ignore_ascii_case(name)) {
                return Err(t_args(
                    "models-cs-is-role",
                    &[("name", (*name).into()), ("role", (*role).into())],
                ));
            }
            if let Some((_, other)) = roles[..i]
                .iter()
                .find(|(b, _)| b.eq_ignore_ascii_case(name))
            {
                return Err(t_args(
                    "models-cs-both-roles",
                    &[
                        ("name", (*name).into()),
                        ("other", (*other).into()),
                        ("role", (*role).into()),
                    ],
                ));
            }
        }
        let variables = model_variables(end, &self.factors, &self.covariates)?;
        let times = [&c.start, &self.dependent];
        numeric(data, times.into_iter().filter(|t| !t.trim().is_empty()))?;
        numeric(data, &self.covariates)?;
        let quoted = |name: &str| match data.variable(name) {
            Ok(v) => Ok(v.is_string() || crate::edits::shows_date(v.format())),
            Err(_) => Err(t_args(
                "models-surv-no-longer-variable",
                &[("name", name.into())],
            )),
        };
        let (events, _) = event(
            data,
            status,
            c.event_range,
            &c.event_values,
            &c.event_from,
            &c.event_to,
        )?;
        let mut text = String::from("CSCOXREG ");
        if !start.is_empty() {
            text.push_str(&format!("{start} "));
        }
        text.push_str(&variables);
        text.push_str(&format!("\n  /VARIABLES STATUS={status}({events})"));
        if !strata.is_empty() {
            text.push_str(&format!(" BASELINESTRATA={strata}"));
        }
        text.push_str(&plan);

        let main = main_effects(&model);
        let terms = match self.model {
            0 => main.clone(),
            1 => full_factorial(&self.factors, &self.covariates)?,
            _ => {
                self.terms.syntax(&model, t("models-adv-the-model"))?;
                self.terms.terms.clone()
            }
        };
        if terms != main {
            let written: Vec<String> = terms.iter().map(|t| t.join("*")).collect();
            text.push_str(&format!("\n  /MODEL {}", written.join(" ")));
        }
        for (i, test) in self.tests.iter().enumerate() {
            text.push_str(&custom(test, &terms, false, i + 1)?);
        }
        let criteria = self.criteria()?;
        if !criteria.is_empty() {
            text.push_str(&format!("\n  /CRITERIA {}", criteria.join(" ")));
        }
        let chosen = keywords(&CS_STATISTICS, &self.statistics);
        if !chosen.is_empty() {
            text.push_str(&format!("\n  /STATISTICS {}", chosen.join(" ")));
        }
        text.push_str(&self.test_syntax());
        text.push_str(&self.domain_syntax(&[start, end, status, strata], &quoted)?);
        if self.include {
            text.push_str("\n  /MISSING CLASSMISSING=INCLUDE");
        }
        if c.print != COX_DEFAULT_PRINT {
            let every = match c.print[7] {
                true => whole(&c.history, 1, t("models-cs-the-history-step"))?.filter(|n| *n != 1),
                false => None,
            };
            let print: Vec<String> = keywords(&COX_PRINT, &c.print)
                .into_iter()
                .map(|k| match every {
                    Some(n) if k == "HISTORY" => format!("HISTORY({n})"),
                    _ => k.to_string(),
                })
                .collect();
            let print = match print.is_empty() {
                true => "NONE".to_string(),
                false => print.join(" "),
            };
            text.push_str(&format!("\n  /PRINT {print}"));
        }
        let mut parts = Vec::new();
        if c.baseline > 0 {
            parts.push(format!("BASELINE={}", COX_BASELINES[c.baseline].0));
        }
        if c.interval > 0 {
            parts.push(format!("CI={}", COX_INTERVALS[c.interval].0));
        }
        if !parts.is_empty() {
            text.push_str(&format!("\n  /SURVIVALMETHOD {}", parts.join(" ")));
        }
        let save = saved(data, &COX_SAVE, &c.save, &c.save_names)?;
        if !save.is_empty() {
            text.push_str(&format!("\n  /SAVE {}", save.join(" ")));
        }
        let plots = keywords(&COX_PLOTS, &c.plots);
        if !plots.is_empty() {
            let ci = if c.plot_ci { " CI=YES" } else { "" };
            text.push_str(&format!("\n  /PLOT {}{ci}", plots.join(" ")));
        }
        text.push_str(&self.pattern_syntax(c, &quoted)?);
        text.push('.');
        Ok(text)
    }

    /// `/PATTERN`: each line of the dialog is a model variable and the value it is held at; a
    /// factor after BY gets a line per level. The curves need PLOT.
    fn pattern_syntax(
        &self,
        c: &CsCox,
        quoted: &dyn Fn(&str) -> Result<bool, String>,
    ) -> Result<String, String> {
        let model = self.model_variables();
        let mut parts: Vec<String> = Vec::new();
        for line in c.pattern.lines().filter(|l| !l.trim().is_empty()) {
            let Some((name, given)) = line.trim().split_once(char::is_whitespace) else {
                return Err(t_args("models-cs-pattern-line", &[("line", line.into())]));
            };
            if !model.iter().any(|m| m == name) {
                return Err(t_args(
                    "models-cs-pattern-not-model",
                    &[("name", name.into())],
                ));
            }
            if parts.iter().any(|p| p.starts_with(&format!("{name}("))) {
                return Err(t_args("models-cs-pattern-twice", &[("name", name.into())]));
            }
            parts.push(format!("{name}({})", value(given.trim(), quoted(name)?)?));
        }
        let by = c.pattern_by.trim();
        if !by.is_empty() {
            if !self.factors.iter().any(|f| f == by) {
                return Err(t_args("models-cs-by-not-factor", &[("name", by.into())]));
            }
            if parts.iter().any(|p| p.starts_with(&format!("{by}("))) {
                return Err(t_args(
                    "models-cox-separate-no-value",
                    &[("name", by.into())],
                ));
            }
            parts.push(format!("BY {by}"));
        }
        Ok(match parts.is_empty() {
            true => String::new(),
            false => format!("\n  /PATTERN {}", parts.join(" ")),
        })
    }

    /// `/SAVE` of CSORDINAL: names valid, free and not given twice; the first two take a root
    /// and a count, and the engine suffixes a root's variables that are taken.
    fn ordinal_save(o: &CsOrdinal, data: &Dataset) -> Result<String, String> {
        let mut out = Vec::new();
        let mut given: Vec<String> = Vec::new();
        for (i, (keyword, label)) in ORDINAL_SAVE.iter().enumerate() {
            if !o.save[i] {
                continue;
            }
            let name = o.save_names[i].trim();
            if !name.is_empty() && !is_valid_name(name) {
                return Err(t_args("models-surv-not-a-name", &[("name", name.into())]));
            }
            let count = match i {
                0 | 1 => {
                    let text = if i == 0 {
                        &o.cumulative_count
                    } else {
                        &o.category_count
                    };
                    whole(
                        text,
                        1,
                        &t_args(
                            "models-cs-the-number-of",
                            &[("what", t(label).to_lowercase().into())],
                        ),
                    )?
                }
                _ => None,
            };
            if !name.is_empty() && i > 1 {
                if data.variable(name).is_ok() {
                    return Err(t_args(
                        "models-surv-already-variable",
                        &[("name", name.into())],
                    ));
                }
                if given.iter().any(|g| g.eq_ignore_ascii_case(name)) {
                    return Err(t_args("models-surv-name-twice", &[("name", name.into())]));
                }
                given.push(name.to_string());
            }
            out.push(match (name, count) {
                ("", None) => keyword.to_string(),
                (name, None) => format!("{keyword}({name})"),
                ("", Some(n)) => format!("{keyword}(:{n})"),
                (name, Some(n)) => format!("{keyword}({name}:{n})"),
            });
        }
        Ok(match out.is_empty() {
            true => String::new(),
            false => format!("\n  /SAVE {}", out.join(" ")),
        })
    }

    /// `/SAVE` with the names given, checked: valid, not taken and not given twice.
    fn save_syntax(&self, data: &Dataset) -> Result<String, String> {
        let keywords = if self.logistic {
            LOGISTIC_SAVE
        } else {
            GLM_SAVE
        };
        let mut out = Vec::new();
        let mut given: Vec<String> = Vec::new();
        for (i, (keyword, label)) in keywords.iter().enumerate() {
            if !self.save[i] {
                continue;
            }
            let name = self.save_names[i].trim();
            if !name.is_empty() && !is_valid_name(name) {
                return Err(t_args("models-surv-not-a-name", &[("name", name.into())]));
            }
            let root = *keyword == "PREDPROB";
            // a root gets suffixes, so only full names must be free
            if !name.is_empty() && !root {
                if data.variable(name).is_ok() {
                    return Err(t_args(
                        "models-surv-already-variable",
                        &[("name", name.into())],
                    ));
                }
                if given.iter().any(|g| g.eq_ignore_ascii_case(name)) {
                    return Err(t_args("models-surv-name-twice", &[("name", name.into())]));
                }
                given.push(name.to_string());
            }
            let count = match root {
                true => whole(
                    &self.probabilities,
                    1,
                    &t_args(
                        "models-cs-the-number-of",
                        &[("what", t(label).to_lowercase().into())],
                    ),
                )?
                .filter(|n| *n != 25),
                false => None,
            };
            if root && !name.is_empty() {
                // the command names the variables root_1, root_2, ... up to the count
                let most = count.unwrap_or(25);
                if !is_valid_name(&format!("{name}_{most}")) {
                    return Err(t_args(
                        "models-cs-root-too-long",
                        &[("name", name.into()), ("most", most.into())],
                    ));
                }
                let prefix = format!("{}_", name.to_uppercase());
                let derived = |n: &str| {
                    n.to_uppercase()
                        .strip_prefix(&prefix)
                        .and_then(|k| k.parse::<u32>().ok().filter(|v| v.to_string() == k))
                        .is_some_and(|k| (1..=most).contains(&k))
                };
                let other = self.save_names[1].trim();
                let taken = data
                    .variable_names()
                    .find(|n| derived(n))
                    .or((self.save[1] && derived(other)).then_some(other));
                if let Some(n) = taken {
                    return Err(t_args(
                        "models-cs-root-taken",
                        &[("name", name.into()), ("taken", n.into())],
                    ));
                }
            }
            out.push(match (name, count) {
                ("", None) => keyword.to_string(),
                (name, None) => format!("{keyword}({name})"),
                (name, Some(n)) => format!("{keyword}({name}:{n})"),
            });
        }
        Ok(match out.is_empty() {
            true => String::new(),
            false => format!("\n  /SAVE {}", out.join(" ")),
        })
    }
}

/// `/CUSTOM` of test `n`: rows typed as in the other dialogs, an effect then its coefficients,
/// checked against `terms`. INTERCEPT, when the model has one, comes first in a row and is
/// written as its bare coefficient; a row may end with `= value`, the value it is tested
/// against instead of 0.
fn custom(
    t: &ContrastTest,
    terms: &[Vec<String>],
    intercept: bool,
    n: usize,
) -> Result<String, String> {
    let mut rows = Vec::new();
    let mut k = Vec::new();
    // whether the test uses ALL rather than effect names: never both, as in the other dialogs
    let mut all_form = None;
    for line in t.rows.lines() {
        let (l, against) = match line.split_once('=') {
            Some((l, v)) => (l, Some(v)),
            None => (line, None),
        };
        let row = row_part(
            l,
            n,
            false,
            false,
            crate::i18n::t("models-cs-an-effect"),
            &|e| {
                (intercept && e.eq_ignore_ascii_case("INTERCEPT"))
                    || terms.iter().any(|t| same_term(t, e))
            },
        )?;
        if row.is_empty() {
            if against.is_some() {
                return Err(t_args("models-cs-test-equals-row", &[("n", n.into())]));
            }
            continue;
        }
        let tokens: Vec<&str> = row.split_whitespace().collect();
        let names: Vec<usize> = (0..tokens.len())
            .filter(|&i| coefficient(tokens[i]).is_none())
            .collect();
        let is = |i: usize, word: &str| tokens[i].eq_ignore_ascii_case(word);
        if names.iter().any(|&i| i > 0 && is(i, "INTERCEPT")) {
            return Err(t_args("models-cs-test-intercept-first", &[("n", n.into())]));
        }
        if is(0, "INTERCEPT") && names.iter().any(|&i| is(i, "ALL")) {
            return Err(t_args("models-cs-test-all-intercept", &[("n", n.into())]));
        }
        // a leading INTERCEPT is written as a bare number, so it goes with either form
        for &i in names.iter().filter(|&&i| i > 0 || !is(i, "INTERCEPT")) {
            one_form(&mut all_form, is(i, "ALL"), n)?;
        }
        let row = if is(0, "INTERCEPT") {
            if names.get(1).copied().unwrap_or(tokens.len()) != 2 {
                return Err(t_args("models-cs-test-intercept-one", &[("n", n.into())]));
            }
            tokens[1..].join(" ")
        } else {
            row
        };
        k.push(match against {
            None => "0".to_string(),
            Some(v) => coefficient(v.trim())
                .ok_or_else(|| t_args("models-cs-test-value-number", &[("n", n.into())]))?,
        });
        rows.push(row);
    }
    if rows.is_empty() {
        return Err(t_args("models-cs-give-coefficients", &[("n", n.into())]));
    }
    let label = match t.label.trim() {
        "" => String::new(),
        label => format!(" LABEL={}", quote(label)),
    };
    let mut text = format!("\n  /CUSTOM{label} LMATRIX={}", rows.join("; "));
    if k.iter().any(|v| v != "0") {
        text.push_str(&format!(" KMATRIX={}", k.join("; ")));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::testing::{open, run_in, v};
    use statscraft_engine::session::Session;

    /// The model dialogs keep keys in their option tables, which the catalog test of i18n.rs
    /// does not see: every string in the source that starts with models- is a message of the English
    /// catalog, so a typo cannot show a raw key.
    #[test]
    fn every_models_key_in_the_code_is_in_the_english_catalog() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut used = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let source = std::fs::read_to_string(entry.unwrap().path()).unwrap_or_default();
            for (at, _) in source.match_indices("\"models-") {
                let rest = &source[at + 1..];
                let key = &rest[..rest.find('"').unwrap()];
                if key.ends_with('-') {
                    continue;
                }
                used += 1;
                // English, as on every thread but the window's; a missing key comes back as is
                let text = crate::i18n::t_args(key, &[]);
                assert_ne!(text, key, "{key} is not in the English catalog");
            }
        }
        assert!(used > 100, "only {used} keys found");
    }

    /// The survey file with a one-stage plan, stratified by region, written in a folder of its
    /// own; the session, the plan's path and the folder.
    fn survey(name: &str) -> (Session, String, std::path::PathBuf) {
        let dir =
            std::env::temp_dir().join(format!("statscraft-gui-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("plan.json").to_string_lossy().into_owned();
        let mut session = open("survey_basic.sav");
        run_in(
            &mut session,
            &format!(
                "CSPLAN ANALYSIS /PLAN FILE={} /PLANVARS ANALYSISWEIGHT=weight\n  \
                 /DESIGN STRATA=region /ESTIMATOR TYPE=WR.",
                quote(&path)
            ),
        );
        (session, path, dir)
    }

    fn held(name: &str, level: usize, value: &str) -> Held {
        Held {
            name: name.into(),
            level,
            value: value.into(),
            covariate: false,
        }
    }

    fn data(session: &Session) -> Dataset {
        session.dataset().unwrap().clone()
    }

    /// The syntax parses without an error and runs; the number of tables.
    fn runs_in(session: &mut Session, syntax: &str) -> usize {
        let (_, errors) = statscraft_syntax::parse(syntax);
        assert!(errors.is_empty(), "{syntax}\n{errors:?}");
        run_in(session, syntax)
    }

    #[test]
    fn general_linear_model() {
        let (mut session, path, dir) = survey("csglm");
        let data = data(&session);
        let mut d = SampleModel::default();
        assert_eq!(d.syntax(&data).unwrap_err(), "choose the plan file");
        d.plan = path.clone();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "choose the dependent variable"
        );
        d.dependent = "plan".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "plan is a string; the command needs numbers"
        );
        d.dependent = "monthly_spend".into();
        d.factors = v(&["gender", "plan"]);
        d.covariates = v(&["age"]);
        let syntax = d.syntax(&data).unwrap();
        assert_eq!(
            syntax,
            format!(
                "CSGLM monthly_spend BY gender plan WITH age\n  /PLAN FILE={}.",
                quote(&path)
            )
        );
        assert!(runs_in(&mut session, &syntax) >= 4);

        // every option
        d.model = 1;
        d.show_intercept = false;
        d.statistics = [true, true, false, true, true, true, false];
        d.test_type = 1;
        d.adjustment = 2;
        // a contrast of gender alone is not estimable next to gender*plan
        d.tests = vec![ContrastTest {
            label: "Ten years".into(),
            rows: "age 10 = 5".into(),
        }];
        d.means = vec![
            MeansTable::default(),
            MeansTable {
                factors: v(&["plan", "gender"]),
                compare: "gender".into(),
                contrast: 4,
                adjustment: 0,
            },
        ];
        d.means_at = vec![("age".into(), "40".into())];
        d.ci_level = "90".into();
        d.df = "150".into();
        d.domain = "region".into();
        d.domain_value = "2".into();
        d.include = true;
        d.print = [true, false, true, true, true, true, false, false];
        d.save = [true, true];
        d.save_names = ["fitted".into(), String::new()];
        let syntax = d.syntax(&data).unwrap();
        assert!(
            syntax.ends_with(
                "\n  /MODEL gender plan gender*plan age\n  /INTERCEPT SHOW=NO\n  \
                 /CUSTOM LABEL='Ten years' LMATRIX=age 10 KMATRIX=5\n  /EMMEANS OTHER=[age(40)]\n  \
                 /EMMEANS TABLES=gender*plan OTHER=[age(40)] COMPARE=gender CONTRAST=REPEATED\n  \
                 /CRITERIA CILEVEL=90 DF=150\n  \
                 /STATISTICS PARAMETER SE CINTERVAL DEFF DEFFSQRT\n  \
                 /TEST TYPE=ADJF PADJUST=SEQBONFERRONI\n  /DOMAIN VARIABLE=region(2)\n  \
                 /MISSING CLASSMISSING=INCLUDE\n  /PRINT SAMPLEINFO SUMMARY LMATRIX COVB CORB\n  \
                 /SAVE PRED(fitted) RESID."
            ),
            "{syntax}"
        );
        assert!(runs_in(&mut session, &syntax) >= 8);

        // custom terms, the intercept left out or alone, nothing shown
        d.model = 2;
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "add at least one term to the model"
        );
        d.terms = Terms {
            terms: vec![v(&["gender"]), v(&["gender", "age"])],
            building: Vec::new(),
        };
        d.intercept = 1;
        d.tests.clear();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "plan in estimated marginal means table 2 is not in the model"
        );
        d.means.clear();
        d.domain.clear();
        d.domain_value.clear();
        d.print = [false; 8];
        d.save = [false; 2];
        let syntax = d.syntax(&data).unwrap();
        assert!(
            syntax.contains(
                "/MODEL gender gender*age\n  /INTERCEPT INCLUDE=NO\n  /CRITERIA CILEVEL=90 DF=150"
            ),
            "{syntax}"
        );
        assert!(syntax.contains("/PRINT NONE."), "{syntax}");
        runs_in(&mut session, &syntax);
        d.intercept = 2;
        let syntax = d.syntax(&data).unwrap();
        assert!(!syntax.contains("/MODEL"), "{syntax}");
        assert!(syntax.contains("/INTERCEPT INCLUDE=ONLY"), "{syntax}");
        runs_in(&mut session, &syntax);
        d.means = vec![MeansTable::default()];
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "the means hold age at a value, but age is not in the model"
        );
        d.means.clear();

        // the checks
        d.intercept = 1;
        d.factors.clear();
        d.covariates.clear();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "without the intercept the model needs factors or covariates"
        );
        d.intercept = 0;
        d.model = 0;
        d.statistics = [false; 7];
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "choose at least one statistic of the estimates"
        );
        d.statistics = GLM_STATISTICS;
        d.covariates = v(&["age"]);
        d.domain = "age".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "age is in the model, so it cannot define the subpopulation"
        );
        d.domain = "plan".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "give the value of plan for the subpopulation"
        );
        d.domain_value = "BASIC".into();
        d.tests = vec![ContrastTest {
            label: String::new(),
            rows: "INTERCEPT 1 age 40".into(),
        }];
        let syntax = d.syntax(&data).unwrap();
        assert!(syntax.contains("/CUSTOM LMATRIX=1 age 40\n"), "{syntax}");
        assert!(
            syntax.contains("/DOMAIN VARIABLE=plan('BASIC')"),
            "{syntax}"
        );
        runs_in(&mut session, &syntax);
        // a leading INTERCEPT is a bare number, so it goes with rows of ALL
        d.tests[0].rows = "INTERCEPT 1\nALL 0 1".into();
        let syntax = d.syntax(&data).unwrap();
        assert!(syntax.contains("/CUSTOM LMATRIX=1; ALL 0 1\n"), "{syntax}");
        runs_in(&mut session, &syntax);
        // in one row the command refuses them: ALL already covers the intercept
        let raw = d
            .syntax(&data)
            .unwrap()
            .replace("LMATRIX=1; ALL", "LMATRIX=1 ALL");
        assert!(session.run(&raw, None).is_err(), "{raw}");
        d.tests[0].rows = "INTERCEPT 1 ALL 0 1".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "test 1: ALL gives the intercept its coefficient, so INTERCEPT goes in a row of its own"
        );
        d.tests.clear();
        d.save = [true, false];
        d.save_names[0] = "age".into();
        assert_eq!(d.syntax(&data).unwrap_err(), "age is already a variable");
        d.save_names[0] = "2nd".into();
        assert_eq!(d.syntax(&data).unwrap_err(), "2nd cannot name a variable");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn logistic_regression() {
        let (mut session, path, dir) = survey("cslogistic");
        let data = data(&session);
        let mut d = SampleModel {
            plan: path.clone(),
            dependent: "q5_1".into(),
            factors: v(&["gender"]),
            covariates: v(&["age"]),
            ..SampleModel::new(true)
        };
        let syntax = d.syntax(&data).unwrap();
        assert_eq!(
            syntax,
            format!(
                "CSLOGISTIC q5_1 BY gender WITH age\n  /PLAN FILE={}.",
                quote(&path)
            )
        );
        assert!(runs_in(&mut session, &syntax) >= 4);

        d.reference = 1;
        d.statistics = [true, true, true, true, false, false, true];
        d.tests = vec![ContrastTest {
            label: "Age".into(),
            rows: "age 1".into(),
        }];
        d.odds = vec![
            OddsRatio {
                variable: "gender".into(),
                level: 1,
                control: vec![held("age", 2, "40")],
                ..Default::default()
            },
            OddsRatio {
                variable: "age".into(),
                reference: "1 10".into(),
                control: vec![held("gender", 2, "2")],
                ..Default::default()
            },
        ];
        d.iterations = "50".into();
        d.halvings = "10".into();
        d.pconverge = "1e-8".into();
        d.lconverge = "0.0001".into();
        d.separation = "0".into();
        d.print = [true, true, true, false, false, false, true, true];
        d.history = "2".into();
        d.save = [true, true];
        d.save_names = ["prob".into(), "guess".into()];
        d.probabilities = "2".into();
        let syntax = d.syntax(&data).unwrap();
        assert!(
            syntax.starts_with("CSLOGISTIC q5_1(LOW) BY gender WITH age\n"),
            "{syntax}"
        );
        assert!(
            syntax.ends_with(
                "\n  /CUSTOM LABEL='Age' LMATRIX=age 1\n  \
                 /ODDSRATIOS FACTOR=[gender(LOW)] CONTROL=[age(40)]\n  \
                 /ODDSRATIOS COVARIATE=[age(1 10)] CONTROL=[gender(2)]\n  \
                 /CRITERIA CHKSEP=0 MXITER=50 MXSTEP=10 LCONVERGE=[0.0001] PCONVERGE=[0.00000001]\n  \
                 /STATISTICS PARAMETER SE TTEST CINTERVAL EXP\n  \
                 /PRINT SAMPLEINFO VARIABLEINFO SUMMARY CLASSTABLE HISTORY(2)\n  \
                 /SAVE PREDPROB(prob:2) PREDVAL(guess)."
            ),
            "{syntax}"
        );
        assert!(runs_in(&mut session, &syntax) >= 8);

        // the root leaves room for its suffixes, and the names it makes are free
        d.save_names[0] = "r".repeat(63);
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            format!(
                "{0} is too long for a root: {0}_2 cannot name a variable",
                "r".repeat(63)
            )
        );
        d.save_names[0] = "q5".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "the root q5 would name a predicted probability q5_1, which is taken"
        );
        d.save_names = ["p".into(), "P_2".into()];
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "the root p would name a predicted probability P_2, which is taken"
        );
        d.save_names[1] = "p_3".into();
        assert!(
            d.syntax(&data)
                .unwrap()
                .ends_with("PREDPROB(p:2) PREDVAL(p_3).")
        );

        // a covariate is held at its mean or a value, never its lowest level
        d.odds[0].control[0].level = 1;
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "odds ratio 1: age is a covariate, held at its mean or a value"
        );

        // a string dependent with a value as its reference, the factor at a value too
        let mut d = SampleModel {
            plan: path.clone(),
            dependent: "plan".into(),
            reference: 2,
            factors: v(&["gender"]),
            ..SampleModel::new(true)
        };
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "give the value of the reference category"
        );
        d.reference_value = "BASIC".into();
        d.odds = vec![OddsRatio {
            variable: "gender".into(),
            level: 2,
            ..Default::default()
        }];
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "give the value of gender in odds ratio 1"
        );
        d.odds[0].reference = "1".into();
        d.save = [true, false];
        d.probabilities = String::new();
        let syntax = d.syntax(&data).unwrap();
        assert!(
            syntax.starts_with("CSLOGISTIC plan('BASIC') BY gender\n"),
            "{syntax}"
        );
        assert!(
            syntax.ends_with("/ODDSRATIOS FACTOR=[gender(1)]\n  /SAVE PREDPROB."),
            "{syntax}"
        );
        runs_in(&mut session, &syntax);

        // the checks
        d.odds[0].variable = "age".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "age in odds ratio 1 is no longer a factor or covariate"
        );
        d.covariates = v(&["age"]);
        d.odds[0].reference = "0".into();
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "odds ratio 1: a change of age cannot be 0"
        );
        d.odds[0].reference.clear();
        d.intercept = 2;
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "age in odds ratio 1 is not in the model"
        );
        // a category typed as a value stays a value, even one named like a keyword
        d.intercept = 0;
        d.factors = v(&["gender", "q5_2"]);
        d.model = 2;
        d.terms = Terms {
            terms: vec![v(&["gender"]), v(&["age"])],
            building: Vec::new(),
        };
        d.odds = vec![OddsRatio {
            variable: "gender".into(),
            level: 0,
            reference: "Low".into(),
            control: vec![held("q5_2", 1, "")],
            covariate: false,
        }];
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "odds ratio 1 holds q5_2 at a value, but q5_2 is not in the model"
        );
        d.odds[0].control[0].level = 0;
        d.odds[0].level = 2;
        assert_eq!(d.syntax(&data).unwrap_err(), "\"Low\" is not a number");
        d.dependent = "q5_1".into();
        d.reference = 0;
        d.factors = v(&["plan"]);
        d.terms.terms[0] = v(&["plan"]);
        d.odds[0].variable = "plan".into();
        d.odds[0].control.clear();
        let syntax = d.syntax(&data).unwrap();
        assert!(
            syntax.contains("/ODDSRATIOS FACTOR=[plan('Low')]\n"),
            "{syntax}"
        );
        d.odds.clear();
        d.covariates = v(&["q3_comment"]);
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "q3_comment is a string; the command needs numbers"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn cox_regression() {
        let (mut session, path, dir) = survey("cscoxreg");
        let data = data(&session);
        let mut d = SampleModel {
            plan: path.clone(),
            dependent: "age".into(),
            factors: v(&["gender"]),
            covariates: v(&["monthly_spend"]),
            cox: Some(CsCox {
                status: "q5_1".into(),
                event_values: "1".into(),
                ..Default::default()
            }),
            ..SampleModel::new_cox()
        };
        let syntax = d.syntax(&data).unwrap();
        assert_eq!(
            syntax,
            format!(
                "CSCOXREG age BY gender WITH monthly_spend\n  /VARIABLES STATUS=q5_1(1)\n  /PLAN FILE={}.",
                quote(&path)
            )
        );
        assert!(runs_in(&mut session, &syntax) >= 3);

        // every option
        d.statistics = [true, true, false, false, false, false, true];
        d.test_type = 1;
        d.domain = "plan".into();
        d.domain_value = "Basic".into();
        d.include = true;
        d.iterations = "50".into();
        d.cox = Some(CsCox {
            start: "q5_2".into(),
            status: "q5_1".into(),
            event_range: true,
            event_from: "1".into(),
            event_to: "2".into(),
            strata: "region".into(),
            ties: 1,
            baseline: 3,
            interval: 1,
            print: [true, false, true, false, false, false, true, true],
            history: "2".into(),
            save: [
                false, false, true, true, false, false, false, true, false, false, true, false,
                false,
            ],
            save_names: [
                "".into(),
                "".into(),
                "dfb".into(),
                "mart".into(),
                "".into(),
                "".into(),
                "".into(),
                "".into(),
                "".into(),
                "".into(),
                "".into(),
                "".into(),
                "".into(),
            ],
            plots: [true, false, true, false],
            plot_ci: true,
            pattern: "monthly_spend 100".into(),
            pattern_by: "gender".into(),
            ..Default::default()
        });
        d.dependent = "age".into();
        let syntax = d.syntax(&data).unwrap();
        assert_eq!(
            syntax,
            format!(
                "CSCOXREG q5_2 age BY gender WITH monthly_spend\n  \
                 /VARIABLES STATUS=q5_1(1 THRU 2) BASELINESTRATA=region\n  /PLAN FILE={}\n  \
                 /CRITERIA TIES=BRESLOW MXITER=50\n  /STATISTICS PARAMETER SE EXP\n  \
                 /TEST TYPE=ADJF\n  /DOMAIN VARIABLE=plan('Basic')\n  \
                 /MISSING CLASSMISSING=INCLUDE\n  \
                 /PRINT SAMPLEINFO RISKINFO BASELINE HISTORY(2)\n  \
                 /SURVIVALMETHOD BASELINE=PRODUCTLIMIT CI=ORIGINAL\n  \
                 /SAVE DFBETA(dfb) MARTINGALE(mart) SURVIVAL CUMHAZARD\n  \
                 /PLOT SURVIVAL LML CI=YES\n  /PATTERN monthly_spend(100) BY gender.",
                quote(&path)
            )
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn cox_regression_checks_its_input() {
        let (session, path, dir) = survey("cscoxreg-checks");
        let data = data(&session);
        let mut d = SampleModel {
            plan: path,
            dependent: "age".into(),
            covariates: v(&["monthly_spend"]),
            cox: Some(CsCox {
                status: "q5_1".into(),
                event_values: "1".into(),
                ..Default::default()
            }),
            ..SampleModel::new_cox()
        };

        let fails = |d: &SampleModel| d.syntax(&data).unwrap_err();
        assert!(d.syntax(&data).is_ok());
        d.covariates.clear();
        assert_eq!(fails(&d), "add at least one factor or covariate");
        d.covariates = v(&["age"]);
        assert_eq!(fails(&d), "age is the end time variable");
        d.covariates = v(&["monthly_spend"]);
        let mut c = d.cox.clone().unwrap();
        c.status.clear();
        d.cox = Some(c.clone());
        assert_eq!(fails(&d), "choose the status variable");
        c.status = "q5_1".into();
        c.pattern = "gender 1".into();
        d.cox = Some(c.clone());
        assert_eq!(
            fails(&d),
            "gender in the pattern is not a factor or covariate"
        );
        c.pattern = String::new();
        c.pattern_by = "monthly_spend".into();
        d.cox = Some(c);
        assert!(fails(&d).contains("is not a factor"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ordinal_regression() {
        let (mut session, path, dir) = survey("csordinal");
        let data = data(&session);
        let mut d = SampleModel {
            plan: path.clone(),
            dependent: "q5_3".into(),
            factors: v(&["gender"]),
            covariates: v(&["age"]),
            ..SampleModel::new_ordinal()
        };
        let syntax = d.syntax(&data).unwrap();
        assert_eq!(
            syntax,
            format!(
                "CSORDINAL q5_3 BY gender WITH age\n  /PLAN FILE={}.",
                quote(&path)
            )
        );
        assert!(runs_in(&mut session, &syntax) >= 4);

        d.ordinal = Some(CsOrdinal {
            link: 1,
            descending: true,
            parallel: [true, false, true],
            save: [true, true, true, false, true],
            save_names: [
                "cum".into(),
                "cat".into(),
                "guess".into(),
                "".into(),
                "".into(),
            ],
            cumulative_count: "2".into(),
            ..Default::default()
        });
        d.statistics = [true, true, true, false, false, false, false];
        d.intercept = 2;
        d.tests = vec![ContrastTest {
            label: "ignored".into(),
            rows: "nonsense".into(),
        }];
        let syntax = d.syntax(&data).unwrap();
        assert!(
            syntax.starts_with("CSORDINAL q5_3(DESCENDING) BY gender WITH age\n"),
            "{syntax}"
        );
        assert!(
            syntax.ends_with(
                "\n  /LINK FUNCTION=PROBIT\n  /STATISTICS PARAMETER SE TTEST\n  \
                 /NONPARALLEL TEST COVB\n  \
                 /SAVE CUMPROB(cum:2) PREDPROB(cat) PREDVAL(guess) OBSVALPROB."
            ),
            "{syntax}"
        );
        // no INTERCEPT and no CUSTOM: the command has neither
        assert!(!syntax.contains("/INTERCEPT") && !syntax.contains("/CUSTOM"));
        assert!(runs_in(&mut session, &syntax) >= 4);

        // EXP and odds ratios need the logit link
        d.statistics[6] = true;
        assert_eq!(
            d.syntax(&data).unwrap_err(),
            "exponentiated estimates and odds ratios need the logit link"
        );
        d.ordinal.as_mut().unwrap().link = 0;
        d.odds = vec![OddsRatio {
            variable: "gender".into(),
            ..Default::default()
        }];
        // the run before saved guess
        d.ordinal.as_mut().unwrap().save_names[2] = "guess2".into();
        let syntax = d.syntax(&data).unwrap();
        assert!(syntax.contains("/ODDSRATIOS FACTOR=[gender]"), "{syntax}");
        assert!(runs_in(&mut session, &syntax) >= 4);
        d.ordinal.as_mut().unwrap().save_names[2] = "age".into();
        assert_eq!(d.syntax(&data).unwrap_err(), "age is already a variable");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn custom_rows() {
        let terms = vec![v(&["gender"]), v(&["gender", "age"])];
        let test = |rows: &str, intercept: bool| {
            let t = ContrastTest {
                label: String::new(),
                rows: rows.into(),
            };
            custom(&t, &terms, intercept, 1)
        };
        assert_eq!(
            test("INTERCEPT 1/2 age*gender 1 -1\ngender 1 0 -1 = -1/4", true).unwrap(),
            "\n  /CUSTOM LMATRIX=1/2 age*gender 1 -1; gender 1 0 -1 KMATRIX=0; -1/4"
        );
        assert_eq!(
            test("ALL 1 0 0\nALL 0 1 0 = 2", true).unwrap(),
            "\n  /CUSTOM LMATRIX=ALL 1 0 0; ALL 0 1 0 KMATRIX=0; 2"
        );
        assert_eq!(
            test("gender 1 0 -1\nALL 1 0 0", true).unwrap_err(),
            "test 1: ALL and effect names cannot be mixed in one test"
        );
        assert_eq!(
            test("INTERCEPT 1", false).unwrap_err(),
            "test 1: INTERCEPT is not an effect of the model"
        );
        assert_eq!(
            test("ALL 1 0 INTERCEPT 1", true).unwrap_err(),
            "test 1: INTERCEPT comes first in a row"
        );
        assert_eq!(
            test("gender 1 INTERCEPT 1", true).unwrap_err(),
            "test 1: INTERCEPT comes first in a row"
        );
        assert_eq!(
            test("INTERCEPT 1 2 gender 1", true).unwrap_err(),
            "test 1: INTERCEPT takes one coefficient"
        );
        assert_eq!(
            test("ALL 1 gender 1", true).unwrap_err(),
            "test 1: ALL and effect names cannot be mixed in one test"
        );
        assert_eq!(
            test("gender 1 = x", true).unwrap_err(),
            "test 1: the value after = must be a number"
        );
        assert_eq!(
            test("\n", true).unwrap_err(),
            "give the coefficients of test 1"
        );
    }

    #[test]
    fn odds_ratios_forget_variables_taken_out_or_moved() {
        let mut d = SampleModel {
            factors: v(&["gender", "q5_2"]),
            covariates: v(&["age"]),
            odds: vec![
                OddsRatio {
                    variable: "gender".into(),
                    level: 2,
                    reference: "1".into(),
                    control: vec![
                        Held {
                            covariate: true,
                            ..held("age", 2, "40")
                        },
                        held("q5_2", 1, ""),
                    ],
                    covariate: false,
                },
                OddsRatio {
                    variable: "age".into(),
                    reference: "1 10".into(),
                    covariate: true,
                    ..Default::default()
                },
            ],
            ..SampleModel::new(true)
        };
        let before = d.clone();
        d.forget_old_odds();
        assert_eq!(d, before);
        // age leaves the model, q5_2 becomes a covariate
        d.factors = v(&["gender"]);
        d.covariates = v(&["q5_2"]);
        d.forget_old_odds();
        assert_eq!(d.odds.len(), 1);
        assert_eq!(
            d.odds[0].control,
            vec![Held {
                covariate: true,
                ..held("q5_2", 0, "")
            }]
        );
        // gender becomes a covariate: its value is no change
        d.factors.clear();
        d.covariates = v(&["gender", "q5_2"]);
        d.forget_old_odds();
        assert_eq!((d.odds[0].level, d.odds[0].reference.as_str()), (0, ""));
        assert!(d.odds[0].covariate);
    }
}
