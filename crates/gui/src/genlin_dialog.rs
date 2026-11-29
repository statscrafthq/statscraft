//! The Generalized Linear Models dialog: GENLIN of one response on factors and covariates, with
//! repeated measures of subjects by generalized estimating equations (REPEATED) if you like.
//! Options left as they are add nothing to the syntax, except the distribution and the link,
//! which are always written so the model reads plainly.

use crate::advanced_dialogs::{MeansTable, Terms, covariate_values, full_factorial};
use crate::analyze_dialogs::keywords;
use crate::dialogs::whole;
use crate::i18n::{t, t_args};
use crate::stats_dialogs::{parse, percent};
use crate::syntax_text::{number, value};
use statscraft_data::Dataset;
use statscraft_syntax::{
    GenlinCriteria, GenlinDistribution as D, GenlinLink as L, GenlinMethod, GenlinPrint,
    GenlinRepeated, default_link, distribution_keyword, link_allowed, link_keyword,
};
use std::mem::discriminant;

/// The distributions with their labels; the negative binomial's k comes from the dialog.
pub const GENLIN_DISTRIBUTIONS: [(D, &str); 7] = [
    (D::Normal, "models-genlin-dist-normal"),
    (D::Binomial, "models-genlin-dist-binomial"),
    (D::Gamma, "models-genlin-dist-gamma"),
    (D::InverseGaussian, "models-genlin-dist-inverse-gaussian"),
    (
        D::NegativeBinomial(Some(1.0)),
        "models-genlin-dist-negative-binomial",
    ),
    (D::Poisson, "models-genlin-dist-poisson"),
    (D::Multinomial, "models-genlin-dist-ordinal-multinomial"),
];

/// The links with their labels; the exponent of the power links comes from the dialog.
pub const GENLIN_LINKS: [(L, &str); 15] = [
    (L::Identity, "models-genlin-link-identity"),
    (L::Log, "models-genlin-link-log"),
    (L::Logit, "models-genlin-link-logit"),
    (L::Probit, "models-genlin-link-probit"),
    (L::Cloglog, "models-genlin-link-cloglog"),
    (L::Nloglog, "models-genlin-link-nloglog"),
    (L::Logc, "models-genlin-link-logc"),
    (L::Power(1.0), "models-genlin-link-power"),
    (L::OddsPower(1.0), "models-genlin-link-odds-power"),
    (L::NegativeBinomial, "models-genlin-dist-negative-binomial"),
    (L::CumLogit, "models-genlin-link-cum-logit"),
    (L::CumProbit, "models-genlin-link-cum-probit"),
    (L::CumCloglog, "models-genlin-link-cum-cloglog"),
    (L::CumNloglog, "models-genlin-link-cum-nloglog"),
    (L::CumCauchit, "models-genlin-link-cum-cauchit"),
];

/// The order of the categories of an ordinal dependent; the first is the default.
pub const GENLIN_ORDERS: [(&str, &str); 3] = [
    ("ASCENDING", "models-ascending"),
    ("DESCENDING", "models-descending"),
    ("DATA", "models-genlin-order-data"),
];

/// The models offered.
pub const GENLIN_MODELS: [&str; 3] = [
    "models-main-effects",
    "models-genlin-full-factorial",
    "models-custom",
];

/// The estimation methods; the first, Fisher scoring for some iterations and Newton-Raphson
/// after them, is the default.
pub const GENLIN_METHODS: [(&str, &str); 3] = [
    ("", "models-genlin-method-hybrid"),
    ("FISHER", "models-genlin-method-fisher"),
    ("NEWTON", "models-genlin-method-newton"),
];

/// How the scale parameter is found.
pub const GENLIN_SCALES: [(&str, &str); 4] = [
    ("MLE", "models-genlin-scale-mle"),
    ("DEVIANCE", "models-genlin-scale-deviance"),
    ("PEARSON", "models-genlin-scale-pearson"),
    ("", "models-genlin-scale-fixed"),
];

/// The tests of model effects; the first is the default.
pub const GENLIN_ANALYSES: [(&str, &str); 3] = [
    ("3", "models-genlin-type-3"),
    ("1", "models-genlin-type-1"),
    ("ALL", "models-genlin-type-1-and-3"),
];

/// Keyword and label of every table on /PRINT.
pub const GENLIN_PRINT: [(&str, &str); 12] = [
    ("CPS", "models-genlin-print-cps"),
    ("DESCRIPTIVES", "models-genlin-print-descriptives"),
    ("MODELINFO", "models-genlin-print-modelinfo"),
    ("FIT", "models-genlin-print-fit"),
    ("SUMMARY", "models-genlin-print-summary"),
    ("SOLUTION", "models-parameter-estimates"),
    ("COVB", "models-covariance-of-estimates"),
    ("CORB", "models-correlation-of-estimates"),
    ("LMATRIX", "models-genlin-print-lmatrix"),
    ("GEF", "models-genlin-print-gef"),
    ("HISTORY", "models-iteration-history"),
    ("LAGRANGE", "models-genlin-print-lagrange"),
];

/// The entry HISTORY of `GENLIN_PRINT`.
pub const PRINT_HISTORY: usize = 10;

/// The tables GENLIN shows without /PRINT, in the order of `GENLIN_PRINT`.
fn default_print() -> [bool; 12] {
    let p = GenlinPrint::default();
    [
        p.cps,
        p.descriptives,
        p.modelinfo,
        p.fit,
        p.summary,
        p.solution,
        p.covb,
        p.corb,
        p.lmatrix,
        p.gef,
        p.history.is_some(),
        p.lagrange,
    ]
}

/// How the levels of a compared factor are contrasted; the first is the default.
pub const GENLIN_CONTRASTS: [(&str, &str); 7] = [
    ("PAIRWISE", "models-genlin-contrast-pairwise"),
    ("SIMPLE", "models-genlin-contrast-simple"),
    ("DEVIATION", "models-genlin-contrast-deviation"),
    ("DIFFERENCE", "models-genlin-contrast-difference"),
    ("HELMERT", "models-genlin-contrast-helmert"),
    ("REPEATED", "models-genlin-contrast-repeated"),
    ("POLYNOMIAL", "models-genlin-contrast-polynomial"),
];

/// The adjustments of the p-values of comparisons; the first is the default.
pub const GENLIN_ADJUSTMENTS: [(&str, &str); 5] = [
    ("LSD", "models-genlin-adjust-lsd"),
    ("BONFERRONI", "Bonferroni"),
    ("SEQBONFERRONI", "models-genlin-adjust-seq-bonferroni"),
    ("SIDAK", "Sidak"),
    ("SEQSIDAK", "models-genlin-adjust-seq-sidak"),
];

/// Keyword and label of every saved variable. The first six are the ones the ordinal
/// multinomial distribution saves.
pub const GENLIN_SAVE: [(&str, &str); 14] = [
    ("XBPRED", "models-genlin-save-xbpred"),
    ("XBSTDERROR", "models-genlin-save-xbstderror"),
    ("MEANPRED", "models-genlin-save-meanpred"),
    ("CIMEANPREDL", "models-genlin-save-lower"),
    ("CIMEANPREDU", "models-genlin-save-upper"),
    ("PREDVAL", "models-predicted-category"),
    ("LEVERAGE", "models-genlin-save-leverage"),
    ("RESID", "models-genlin-save-resid"),
    ("PEARSONRESID", "models-genlin-save-pearson"),
    ("DEVIANCERESID", "models-genlin-save-deviance"),
    ("STDPEARSONRESID", "models-genlin-save-std-pearson"),
    ("STDDEVIANCERESID", "models-genlin-save-std-deviance"),
    ("LIKELIHOODRESID", "models-genlin-save-likelihood"),
    ("COOK", "models-genlin-save-cook"),
];

/// The saved variables of the ordinal multinomial distribution.
const MULTINOMIAL_SAVES: usize = 6;

/// The saved variables that generalized estimating equations do not give.
const NOT_WITH_REPEATED: [&str; 6] = [
    "LEVERAGE",
    "DEVIANCERESID",
    "STDPEARSONRESID",
    "STDDEVIANCERESID",
    "LIKELIHOODRESID",
    "COOK",
];

/// Entry `i` of `GENLIN_SAVE` is given by generalized estimating equations.
fn given_with_repeated(i: usize) -> bool {
    !NOT_WITH_REPEATED.contains(&GENLIN_SAVE[i].0)
}

/// The working correlation structures of repeated measures; the first is the default.
pub const GENLIN_CORRELATIONS: [(&str, &str); 6] = [
    ("INDEPENDENT", "models-genlin-corr-independent"),
    ("AR(1)", "models-genlin-corr-ar1"),
    ("EXCHANGEABLE", "models-genlin-corr-exchangeable"),
    ("MDEPENDENT", "models-genlin-corr-mdependent"),
    ("UNSTRUCTURED", "models-genlin-unstructured"),
    ("FIXED", "models-genlin-corr-fixed"),
];

/// GENLIN: a generalized linear model of one response.
#[derive(Clone, PartialEq, Debug)]
pub struct GeneralizedLinear {
    /// The response is a number of events out of trials, not one dependent variable.
    pub events: bool,
    /// The dependent variable, or the events variable.
    pub dependent: String,
    /// Index into `NOMREG_BASES`: the reference category of a binary dependent.
    pub reference: usize,
    pub reference_value: String,
    /// Index into `GENLIN_ORDERS`: the order of the categories of an ordinal dependent.
    pub order: usize,
    pub trials_by_variable: bool,
    pub trials_variable: String,
    pub trials: String,
    pub factors: Vec<String>,
    pub covariates: Vec<String>,
    /// Index into `GENLIN_DISTRIBUTIONS`.
    pub distribution: usize,
    /// The negative binomial's k is estimated instead of `k`.
    pub estimate_k: bool,
    pub k: String,
    /// Index into `GENLIN_LINKS`.
    pub link: usize,
    /// The exponent of the power and odds power links.
    pub power: String,
    /// Index into `GENLIN_MODELS`.
    pub model: usize,
    pub terms: Terms,
    pub intercept: bool,
    pub offset: String,
    pub scale_weight: String,
    /// Index into `GENLIN_METHODS`.
    pub method: usize,
    /// The Fisher scoring iterations of the hybrid method.
    pub fisher_iterations: String,
    /// Index into `GENLIN_SCALES`.
    pub scale: usize,
    pub scale_value: String,
    pub robust: bool,
    pub ci_level: String,
    /// Profile likelihood intervals instead of Wald ones (not with repeated measures).
    pub profile: bool,
    /// How closely the limits of a profile likelihood interval are solved.
    pub profile_tolerance: String,
    pub iterations: String,
    pub halvings: String,
    /// The parameter convergence criterion.
    pub convergence: String,
    pub kernel: bool,
    /// Starting values of all parameters, redundant ones included, in the order of the
    /// parameter estimates; apart by spaces. Empty for the computed ones.
    pub initial: String,
    /// Index into `GENLIN_ANALYSES`.
    pub analysis: usize,
    /// Likelihood ratio tests of the effects instead of Wald tests.
    pub likelihood_ratio: bool,
    /// One flag per entry of `GENLIN_PRINT`.
    pub print: [bool; 12],
    /// The iteration history shows every n-th iteration.
    pub history: String,
    pub exponentiated: bool,
    pub means: Vec<MeansTable>,
    /// The values of covariates for the means, by name; empty is the mean.
    pub means_at: Vec<(String, String)>,
    /// The means on the scale of the linear predictor instead of the response.
    pub transformed: bool,
    /// One flag per entry of `GENLIN_SAVE`.
    pub save: [bool; 14],
    /// User-missing values of the factors are valid.
    pub include: bool,
    /// Repeated measures of subjects: generalized estimating equations.
    pub repeated: bool,
    pub subjects: Vec<String>,
    pub within: Vec<String>,
    /// Sort the cases by subject and within-subject values.
    pub sort: bool,
    /// Index into `GENLIN_CORRELATIONS`.
    pub correlation: usize,
    /// m of the m-dependent structure.
    pub m: String,
    /// The fixed correlations below the diagonal, row by row.
    pub fixed: String,
    /// Adjust the correlation estimate by the number of parameters.
    pub adjust: bool,
    /// The robust covariance of the estimating equations, not the model-based one.
    pub gee_robust: bool,
    pub gee_iterations: String,
    /// Update the working correlation every this many iterations; 0 never.
    pub update: String,
    pub gee_convergence: String,
    pub gee_relative: bool,
    /// The Hessian convergence; 0 is not used.
    pub hessian: String,
    /// Print the working correlation matrix, with repeated measures only.
    pub working_corr: bool,
}

impl Default for GeneralizedLinear {
    fn default() -> Self {
        // the fields start at the command's own defaults
        let c = GenlinCriteria::default();
        let r = GenlinRepeated::default();
        Self {
            events: false,
            dependent: String::new(),
            reference: 0,
            reference_value: String::new(),
            order: 0,
            trials_by_variable: true,
            trials_variable: String::new(),
            trials: String::new(),
            factors: Vec::new(),
            covariates: Vec::new(),
            distribution: 0,
            estimate_k: false,
            k: "1".into(),
            link: 0,
            power: "1".into(),
            model: 0,
            terms: Terms::default(),
            intercept: true,
            offset: String::new(),
            scale_weight: String::new(),
            method: 0,
            fisher_iterations: "1".into(),
            scale: 0,
            scale_value: "1".into(),
            robust: false,
            ci_level: number(c.cilevel),
            profile: false,
            profile_tolerance: "0.0001".into(),
            iterations: c.maxiterations.to_string(),
            halvings: c.maxstephalving.to_string(),
            convergence: number(c.pconverge.value),
            kernel: false,
            initial: String::new(),
            analysis: 0,
            likelihood_ratio: false,
            print: default_print(),
            history: "1".into(),
            exponentiated: false,
            means: Vec::new(),
            means_at: Vec::new(),
            transformed: false,
            save: [false; 14],
            include: false,
            repeated: false,
            subjects: Vec::new(),
            within: Vec::new(),
            sort: r.sort,
            correlation: 0,
            m: "1".into(),
            fixed: String::new(),
            adjust: r.adjust,
            gee_robust: r.robust,
            gee_iterations: r.maxiterations.to_string(),
            update: r.updatecorr.to_string(),
            gee_convergence: number(r.pconverge.value),
            gee_relative: r.pconverge.relative,
            hessian: number(r.hconverge),
            working_corr: false,
        }
    }
}

impl GeneralizedLinear {
    pub fn model_variables(&self) -> Vec<String> {
        [&self.factors[..], &self.covariates[..]].concat()
    }

    fn kind(&self) -> D {
        GENLIN_DISTRIBUTIONS[self.distribution].0
    }

    /// Normal, gamma and inverse Gaussian, whose scale is estimated by default.
    fn continuous(&self) -> bool {
        matches!(self.kind(), D::Normal | D::Gamma | D::InverseGaussian)
    }

    /// The dependent is categorical: binary, or ordinal, so it may be a string.
    pub fn categorical(&self) -> bool {
        !self.events && matches!(self.kind(), D::Multinomial | D::Binomial)
    }

    /// The intercept is a choice, except for the ordinal multinomial distribution, whose
    /// thresholds are always fitted.
    pub fn intercept_optional(&self) -> bool {
        self.kind() != D::Multinomial
    }

    /// Profile likelihood intervals are offered: repeated measures and the ordinal multinomial
    /// distribution have Wald intervals only.
    pub fn profile_offered(&self) -> bool {
        !self.repeated && self.kind() != D::Multinomial
    }

    /// The distribution with its k, checked.
    fn distribution_value(&self) -> Result<D, String> {
        match self.kind() {
            D::NegativeBinomial(_) if self.estimate_k => Ok(D::NegativeBinomial(None)),
            D::NegativeBinomial(_) => match parse(&self.k, t("models-genlin-what-k"))? {
                k if k < 0.0 => Err(t("models-genlin-k-negative").into()),
                k => Ok(D::NegativeBinomial(Some(k))),
            },
            other => Ok(other),
        }
    }

    /// The link with its exponent, checked.
    fn link_value(&self) -> Result<L, String> {
        Ok(match GENLIN_LINKS[self.link].0 {
            L::Power(_) => L::Power(parse(&self.power, t("models-genlin-what-exponent"))?),
            L::OddsPower(_) => L::OddsPower(parse(&self.power, t("models-genlin-what-exponent"))?),
            other => other,
        })
    }

    /// The links that go with the chosen distribution, as indexes into `GENLIN_LINKS`.
    pub fn links(&self) -> Vec<usize> {
        let d = self.distribution_value().unwrap_or(self.kind());
        (0..GENLIN_LINKS.len())
            .filter(|&i| link_allowed(d, GENLIN_LINKS[i].0))
            .collect()
    }

    /// Events out of trials or one dependent; events take the binomial distribution.
    pub fn set_events(&mut self, events: bool) {
        self.events = events;
        // an already binomial model keeps its link and scale
        if events && self.kind() != D::Binomial {
            let binomial = GENLIN_DISTRIBUTIONS
                .iter()
                .position(|(d, _)| *d == D::Binomial)
                .unwrap_or(1);
            self.set_distribution(binomial);
        }
    }

    /// Estimated marginal means exist for every distribution but the ordinal multinomial.
    pub fn means_allowed(&self) -> bool {
        self.kind() != D::Multinomial
    }

    /// Distribution `i` of `GENLIN_DISTRIBUTIONS` goes with the repeated measures setting: the
    /// estimating equations take every distribution but the ordinal multinomial.
    pub fn distribution_allowed(&self, i: usize) -> bool {
        !(self.repeated && GENLIN_DISTRIBUTIONS[i].0 == D::Multinomial)
    }

    /// Which saved variables the response, distribution and repeated measures give, one flag per
    /// `GENLIN_SAVE` entry: the ordinal multinomial gives the first six only, the predicted
    /// category needs a categorical dependent, and the estimating equations give no leverage,
    /// Cook's distance or the residuals that need them.
    pub fn saves_allowed(&self) -> [bool; 14] {
        let multinomial = self.kind() == D::Multinomial;
        std::array::from_fn(|i| {
            let given = match i {
                5 => self.categorical(),
                i => !multinomial || i < MULTINOMIAL_SAVES,
            };
            given && (!self.repeated || given_with_repeated(i))
        })
    }

    /// A new distribution with its own link and scale.
    pub fn set_distribution(&mut self, distribution: usize) {
        self.distribution = distribution;
        let link = default_link(self.kind());
        self.link = GENLIN_LINKS
            .iter()
            .position(|(l, _)| discriminant(l) == discriminant(&link))
            .unwrap_or(0);
        self.power = match link {
            L::Power(p) => number(p),
            _ => "1".into(),
        };
        self.scale = if self.continuous() { 0 } else { 3 };
        self.scale_value = "1".into();
    }

    /// The effects of the model, `a b a*b`; empty for the intercept alone.
    fn effects(&self) -> Result<String, String> {
        Ok(match self.model {
            0 => self.model_variables().join(" "),
            1 => full_factorial(&self.factors, &self.covariates)?
                .iter()
                .map(|term| term.join("*"))
                .collect::<Vec<_>>()
                .join(" "),
            _ if self.terms.terms.is_empty() => String::new(),
            _ => self
                .terms
                .syntax(&self.model_variables(), t("models-adv-the-model"))?,
        })
    }

    /// `quoted`: the dependent is a string or shows dates or times, so a reference value is
    /// quoted.
    pub fn syntax(&self, quoted: bool) -> Result<String, String> {
        let dependent = self.dependent.trim();
        if dependent.is_empty() {
            return Err(match self.events {
                true => t("models-genlin-choose-events").into(),
                false => t("models-choose-dependent").into(),
            });
        }
        let distribution = self.distribution_value()?;
        let mut roles = vec![dependent];
        let mut text = format!("GENLIN {dependent}");
        if self.events {
            if distribution != D::Binomial {
                return Err(t("models-genlin-events-need-binomial").into());
            }
            let trials = if self.trials_by_variable {
                let trials = self.trials_variable.trim();
                if trials.is_empty() {
                    return Err(t("models-genlin-choose-trials").into());
                }
                roles.push(trials);
                trials.to_string()
            } else {
                whole(&self.trials, 1, t("models-genlin-what-trials"))?
                    .ok_or(t("models-genlin-give-trials"))?
                    .to_string()
            };
            text.push_str(&format!(" OF {trials}"));
        } else if distribution == D::Binomial && self.reference > 0 {
            let reference = match self.reference {
                1 => "FIRST".to_string(),
                _ => match self.reference_value.trim() {
                    "" => return Err(t("models-genlin-give-reference").into()),
                    given => value(given, quoted)?,
                },
            };
            text.push_str(&format!(" (REFERENCE={reference})"));
        } else if distribution == D::Multinomial && self.order > 0 {
            text.push_str(&format!(" (ORDER={})", GENLIN_ORDERS[self.order].0));
        }
        let offset = self.offset.trim();
        let scale_weight = self.scale_weight.trim();
        roles.extend(
            self.factors
                .iter()
                .chain(&self.covariates)
                .map(String::as_str),
        );
        roles.extend([offset, scale_weight].into_iter().filter(|n| !n.is_empty()));
        if let Some(n) =
            (1..roles.len()).find_map(|i| roles[..i].contains(&roles[i]).then_some(roles[i]))
        {
            return Err(t_args(
                "models-genlin-more-than-one-role",
                &[("name", n.into())],
            ));
        }
        // the variables in the model that are not factors, for the subjects to stay clear of
        let others: Vec<&str> = roles
            .iter()
            .copied()
            .filter(|n| !self.factors.iter().any(|f| f == n))
            .collect();
        if !self.factors.is_empty() {
            text.push_str(&format!(" BY {}", self.factors.join(" ")));
        }
        if !self.covariates.is_empty() {
            text.push_str(&format!(" WITH {}", self.covariates.join(" ")));
        }

        // no effects and no intercept is a null model, such as counts fitted by an offset alone
        let mut model = Vec::new();
        let effects = self.effects()?;
        if !effects.is_empty() {
            model.push(effects);
        }
        if !self.intercept && self.intercept_optional() {
            model.push("INTERCEPT=NO".into());
        }
        if !offset.is_empty() {
            model.push(format!("OFFSET={offset}"));
        }
        if !scale_weight.is_empty() {
            model.push(format!("SCALEWEIGHT={scale_weight}"));
        }
        let mut written = distribution_keyword(distribution).to_string();
        match distribution {
            D::NegativeBinomial(None) => written.push_str("(MLE)"),
            D::NegativeBinomial(Some(k)) => written.push_str(&format!("({})", number(k))),
            _ => {}
        }
        model.push(format!("DISTRIBUTION={written}"));
        let link = self.link_value()?;
        if !link_allowed(distribution, link) {
            return Err(t_args(
                "models-genlin-link-not-with-distribution",
                &[
                    ("link", t(GENLIN_LINKS[self.link].1).to_lowercase().into()),
                    (
                        "distribution",
                        t(GENLIN_DISTRIBUTIONS[self.distribution].1)
                            .to_lowercase()
                            .into(),
                    ),
                ],
            ));
        }
        let mut written = link_keyword(link).to_string();
        if let L::Power(p) | L::OddsPower(p) = link {
            written.push_str(&format!("({})", number(p)));
        }
        model.push(format!("LINK={written}"));
        text.push_str(&format!("\n  /MODEL {}", model.join(" ")));

        let criteria = self.criteria()?;
        if !criteria.is_empty() {
            text.push_str(&format!("\n  /CRITERIA {}", criteria.join(" ")));
        }
        if self.repeated {
            if distribution == D::Multinomial {
                return Err(t("models-genlin-repeated-not-multinomial").into());
            }
            if self.likelihood_ratio {
                return Err(t("models-genlin-repeated-wald").into());
            }
            if (0..GENLIN_SAVE.len()).any(|i| self.save[i] && !given_with_repeated(i)) {
                return Err(t("models-genlin-repeated-not-saved").into());
            }
            text.push_str(&format!("\n  /REPEATED {}", self.repeated_syntax(&others)?));
        }

        if !self.means.is_empty() && distribution == D::Multinomial {
            return Err(t("models-genlin-multinomial-no-means").into());
        }
        // the values count only for tables of means
        let control: Vec<String> = match self.means.is_empty() {
            true => Vec::new(),
            false => covariate_values(&self.covariates, &self.means_at)?
                .into_iter()
                .map(|(n, v)| format!("{n}({v})"))
                .collect(),
        };
        for (i, table) in self.means.iter().enumerate() {
            let (crossed, compare) = table.checked(&self.factors, i + 1)?;
            let mut parts = Vec::new();
            if !crossed.is_empty() {
                parts.push(format!("TABLES={}", crossed.join("*")));
            }
            if !control.is_empty() {
                parts.push(format!("CONTROL={}", control.join(" ")));
            }
            if self.transformed {
                parts.push("SCALE=TRANSFORMED".into());
            }
            if let Some(c) = compare {
                parts.push(format!("COMPARE={c}"));
                if table.contrast > 0 {
                    parts.push(format!("CONTRAST={}", GENLIN_CONTRASTS[table.contrast].0));
                }
                if table.adjustment > 0 {
                    parts.push(format!(
                        "PADJUST={}",
                        GENLIN_ADJUSTMENTS[table.adjustment].0
                    ));
                }
            }
            text.push_str("\n  /EMMEANS");
            if !parts.is_empty() {
                text.push_str(&format!(" {}", parts.join(" ")));
            }
        }

        if self.include {
            text.push_str("\n  /MISSING CLASSMISSING=INCLUDE");
        }
        let exponentiated = self.exponentiated && self.print[5];
        // the matrix is a table of the estimating equations only
        let working = self.working_corr && self.repeated;
        if self.print != default_print() || exponentiated || working {
            let every = match self.print[PRINT_HISTORY] {
                true => whole(&self.history, 1, t("models-genlin-what-history"))?,
                false => None,
            };
            let mut print: Vec<String> = keywords(&GENLIN_PRINT, &self.print)
                .into_iter()
                .map(|k| match k {
                    "SOLUTION" if exponentiated => "SOLUTION(EXPONENTIATED)".into(),
                    "HISTORY" if every.is_some_and(|n| n != 1) => {
                        format!("HISTORY({})", every.unwrap_or(1))
                    }
                    k => k.into(),
                })
                .collect();
            if working {
                print.push("WORKINGCORR".into());
            }
            let print = match print.is_empty() {
                true => "NONE".to_string(),
                false => print.join(" "),
            };
            text.push_str(&format!("\n  /PRINT {print}"));
        }
        let save = keywords(&GENLIN_SAVE, &self.save);
        if distribution == D::Multinomial && self.save[MULTINOMIAL_SAVES..].contains(&true) {
            return Err(t("models-genlin-multinomial-saves").into());
        }
        if self.save[5] && !self.categorical() {
            return Err(t("models-genlin-predicted-category-needs").into());
        }
        if !save.is_empty() {
            text.push_str(&format!("\n  /SAVE {}", save.join(" ")));
        }
        text.push('.');
        Ok(text)
    }

    /// The settings of REPEATED that differ from the defaults, checked; `others` are the
    /// variables in the model that are not factors.
    fn repeated_syntax(&self, others: &[&str]) -> Result<String, String> {
        let r = GenlinRepeated::default();
        if self.subjects.is_empty() {
            return Err(t("models-genlin-choose-subjects").into());
        }
        for n in self.subjects.iter().chain(&self.within) {
            if self.covariates.contains(n) {
                return Err(t_args(
                    "models-genlin-covariate-not-subject",
                    &[("name", n.as_str().into())],
                ));
            }
            if others.contains(&n.as_str()) {
                return Err(t_args(
                    "models-genlin-more-than-one-role",
                    &[("name", n.as_str().into())],
                ));
            }
        }
        if let Some(n) = self.within.iter().find(|n| self.subjects.contains(n)) {
            return Err(t_args(
                "models-genlin-subject-and-within",
                &[("name", n.as_str().into())],
            ));
        }
        let mut out = vec![format!("SUBJECT={}", self.subjects.join("*"))];
        if !self.within.is_empty() {
            out.push(format!("WITHINSUBJECT={}", self.within.join("*")));
        }
        if !self.sort {
            out.push("SORT=NO".into());
        }
        match GENLIN_CORRELATIONS[self.correlation].0 {
            "INDEPENDENT" => {}
            "MDEPENDENT" => {
                let m = whole(&self.m, 0, t("models-genlin-what-m"))?
                    .ok_or(t("models-genlin-give-m"))?;
                out.push(format!("CORRTYPE=MDEPENDENT({m})"));
            }
            "FIXED" => out.push(format!(
                "CORRTYPE=FIXED({})",
                fixed_correlations(&self.fixed)?.join(" ")
            )),
            k => out.push(format!("CORRTYPE={k}")),
        }
        if self.adjust != r.adjust {
            out.push("ADJUSTCORR=NO".into());
        }
        if self.gee_robust != r.robust {
            out.push("COVB=MODEL".into());
        }
        let hessian = match self.hessian.trim() {
            "" => r.hconverge,
            given => parse(given, t("models-genlin-what-hessian"))?,
        };
        if hessian < 0.0 {
            return Err(t("models-genlin-hessian-negative").into());
        }
        if hessian != r.hconverge {
            out.push(format!("HCONVERGE={}", number(hessian)));
        }
        let iterations = whole(
            &self.gee_iterations,
            0,
            t("models-genlin-what-gee-iterations"),
        )?
        .unwrap_or(r.maxiterations);
        if iterations != r.maxiterations {
            out.push(format!("MAXITERATIONS={iterations}"));
        }
        let convergence = match self.gee_convergence.trim() {
            "" => r.pconverge.value,
            given => parse(given, t("models-genlin-what-gee-convergence"))?,
        };
        if convergence < 0.0 {
            return Err(t("models-genlin-gee-convergence-negative").into());
        }
        if convergence == 0.0 && hessian == 0.0 {
            return Err(t("models-genlin-gee-both-zero").into());
        }
        if convergence != r.pconverge.value || self.gee_relative != r.pconverge.relative {
            let kind = if self.gee_relative {
                "RELATIVE"
            } else {
                "ABSOLUTE"
            };
            out.push(format!("PCONVERGE={}({kind})", number(convergence)));
        }
        let update =
            whole(&self.update, 0, t("models-genlin-what-update"))?.unwrap_or(r.updatecorr);
        if update != r.updatecorr {
            if update > iterations {
                return Err(t_args(
                    "models-genlin-update-too-rare",
                    &[("update", update.into()), ("iterations", iterations.into())],
                ));
            }
            out.push(format!("UPDATECORR={update}"));
        }
        Ok(out.join(" "))
    }

    /// The CRITERIA settings that differ from the defaults.
    fn criteria(&self) -> Result<Vec<String>, String> {
        let c = GenlinCriteria::default();
        let mut out = Vec::new();
        if self.analysis > 0 || self.likelihood_ratio {
            let lr = if self.likelihood_ratio { "(LR)" } else { "" };
            out.push(format!(
                "ANALYSISTYPE={}{lr}",
                GENLIN_ANALYSES[self.analysis].0
            ));
        }
        // an empty field means the default, as in the other dialogs
        let level = match self.ci_level.trim() {
            "" => c.cilevel,
            given => percent(given)?,
        };
        if level != c.cilevel {
            out.push(format!("CILEVEL={}", number(level)));
        }
        if self.profile && self.profile_offered() {
            let tolerance = match self.profile_tolerance.trim() {
                "" => 1e-4,
                given => parse(given, t("models-genlin-what-tolerance"))?,
            };
            if tolerance <= 0.0 {
                return Err(t("models-genlin-tolerance-positive").into());
            }
            out.push(match tolerance == 1e-4 {
                true => "CITYPE=PROFILE".into(),
                false => format!("CITYPE=PROFILE({})", number(tolerance)),
            });
        }
        // under repeated measures the covariance is chosen there
        if self.robust && !self.repeated {
            out.push("COVB=ROBUST".into());
        }
        if self.kernel {
            out.push("LIKELIHOOD=KERNEL".into());
        }
        match whole(&self.iterations, 0, t("models-the-maximum-iterations"))? {
            Some(n) if n != c.maxiterations => out.push(format!("MAXITERATIONS={n}")),
            _ => {}
        }
        match whole(&self.halvings, 1, t("models-genlin-what-halving"))? {
            Some(n) if n != c.maxstephalving => out.push(format!("MAXSTEPHALVING={n}")),
            _ => {}
        }
        match self.method {
            0 => match whole(&self.fisher_iterations, 1, t("models-genlin-what-fisher"))? {
                Some(n) if GenlinMethod::Fisher(n) != c.method => {
                    out.push(format!("METHOD=FISHER({n})"))
                }
                _ => {}
            },
            m => out.push(format!("METHOD={}", GENLIN_METHODS[m].0)),
        }
        let convergence = match self.convergence.trim() {
            "" => c.pconverge.value,
            given => parse(given, t("models-genlin-what-convergence"))?,
        };
        if convergence <= 0.0 {
            return Err(t("models-genlin-convergence-positive").into());
        }
        if convergence != c.pconverge.value {
            out.push(format!("PCONVERGE={}", number(convergence)));
        }
        match self.scale {
            0 if !self.continuous() => {
                return Err(t("models-genlin-mle-scale").into());
            }
            0 => {}
            3 => {
                let v = parse(&self.scale_value, t("models-genlin-what-scale"))?;
                if v <= 0.0 {
                    return Err(t("models-genlin-scale-positive").into());
                }
                if self.continuous() || v != 1.0 {
                    out.push(format!("SCALE={}", number(v)));
                }
            }
            s => out.push(format!("SCALE={}", GENLIN_SCALES[s].0)),
        }
        // apart by spaces only, so a decimal comma is refused rather than read as two values
        let initial = self
            .initial
            .split_whitespace()
            .map(|v| parse(v, t("models-genlin-what-initial")).map(number))
            .collect::<Result<Vec<_>, _>>()?;
        if !initial.is_empty() {
            out.push(format!("INITIAL={}", initial.join(" ")));
        }
        Ok(out)
    }
}

/// The fixed correlations typed below the diagonal, row by row, checked: each from 0 to 1, and
/// as many as the lower triangle of a matrix holds. Whether the matrix has a row for each
/// measurement of a subject is checked when the command runs. Values are apart by spaces only,
/// so a decimal comma is refused rather than read as two values.
fn fixed_correlations(text: &str) -> Result<Vec<String>, String> {
    let values = text
        .split_whitespace()
        .map(|t| match t.contains(',') {
            true => Err(t_args(
                "models-genlin-decimal-point",
                &[("value", t.into())],
            )),
            false => parse(t, crate::i18n::t("models-genlin-what-fixed")),
        })
        .collect::<Result<Vec<f64>, _>>()?;
    if values.is_empty() {
        return Err(t("models-genlin-give-fixed").into());
    }
    if let Some(v) = values.iter().find(|v| !(0.0..=1.0).contains(*v)) {
        return Err(t_args(
            "models-genlin-fixed-range",
            &[("value", number(*v).into())],
        ));
    }
    let n = values.len();
    let mut rows = 2;
    while rows * (rows - 1) / 2 < n {
        rows += 1;
    }
    if rows * (rows - 1) / 2 != n {
        return Err(t_args(
            "models-genlin-fixed-triangle",
            &[
                ("count", n.into()),
                ("fewer", (rows - 1).into()),
                ("fewertake", ((rows - 1) * (rows - 2) / 2).into()),
                ("rows", rows.into()),
                ("take", (rows * (rows - 1) / 2).into()),
            ],
        ));
    }
    Ok(values.into_iter().map(number).collect())
}

/// The checks that need the data: numbers where the command needs them, and no role for the
/// frequency weight. True when a reference value is quoted: the dependent is a string or shows
/// dates or times.
pub fn data_checks(d: &GeneralizedLinear, data: &Dataset) -> Result<bool, String> {
    // only the fields the syntax uses
    let trials = (d.events && d.trials_by_variable).then_some(&d.trials_variable);
    let mut numeric: Vec<&String> = d.covariates.iter().collect();
    numeric.extend([&d.offset, &d.scale_weight].into_iter().chain(trials));
    if !d.categorical() {
        numeric.push(&d.dependent);
    }
    crate::stats_dialogs::numeric(data, numeric)?;
    if let Some(w) = data.weight_variable()
        && let Some(n) = d
            .model_variables()
            .iter()
            .chain(
                [&d.dependent, &d.offset, &d.scale_weight]
                    .into_iter()
                    .chain(trials),
            )
            .find(|n| n.trim() == w)
    {
        return Err(t_args(
            "models-genlin-weight-in-model",
            &[("name", n.as_str().into())],
        ));
    }
    if d.repeated
        && let Some(n) = d
            .subjects
            .iter()
            .chain(&d.within)
            .find(|n| data.variable(n).is_err())
    {
        return Err(t_args(
            "models-genlin-no-longer-variable",
            &[("name", n.as_str().into())],
        ));
    }
    let dependent = d.dependent.trim();
    match data.variable(dependent) {
        Ok(v) => Ok(v.is_string() || crate::edits::shows_date(v.format())),
        Err(_) if dependent.is_empty() => Ok(false),
        Err(_) => Err(t_args(
            "models-genlin-no-longer-variable",
            &[("name", dependent.into())],
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::testing::{open, run_in, runs, v, waves};

    fn terms(list: &[&[&str]]) -> Terms {
        Terms {
            terms: list.iter().map(|t| v(t)).collect(),
            building: Vec::new(),
        }
    }

    #[test]
    fn a_normal_model_with_its_defaults() {
        let mut d = GeneralizedLinear::default();
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "choose the dependent variable"
        );
        d.dependent = "monthly_spend".into();
        let syntax = d.syntax(false).unwrap();
        assert_eq!(
            syntax,
            "GENLIN monthly_spend\n  /MODEL DISTRIBUTION=NORMAL LINK=IDENTITY."
        );
        assert!(runs(&syntax) >= 3);
        d.factors = v(&["gender", "region"]);
        d.covariates = v(&["age"]);
        d.model = 1;
        assert_eq!(
            d.syntax(false).unwrap(),
            "GENLIN monthly_spend BY gender region WITH age\n  \
             /MODEL gender region gender*region age DISTRIBUTION=NORMAL LINK=IDENTITY."
        );
    }

    #[test]
    fn a_binary_dependent_with_every_option() {
        let mut d = GeneralizedLinear {
            dependent: "q5_1".into(),
            factors: v(&["gender", "region"]),
            covariates: v(&["age"]),
            ..Default::default()
        };
        d.set_distribution(1);
        assert_eq!(GENLIN_LINKS[d.link].1, "models-genlin-link-logit");
        assert_eq!(d.scale, 3);
        d.link = 3;
        d.reference = 1;
        d.model = 2;
        d.terms = terms(&[&["gender"], &["age"], &["gender", "age"]]);
        d.method = 2;
        d.robust = true;
        d.ci_level = "90".into();
        d.profile = true;
        d.profile_tolerance = "0.001".into();
        d.iterations = "50".into();
        d.halvings = "10".into();
        d.convergence = "0.0001".into();
        d.kernel = true;
        d.initial = "0.1 0 0 -0.2 0.01 0 0 0".into();
        d.analysis = 2;
        d.likelihood_ratio = true;
        d.scale = 2;
        d.print = [true; 12];
        d.history = "2".into();
        d.exponentiated = true;
        d.means = vec![
            MeansTable::default(),
            MeansTable {
                factors: v(&["region", "gender"]),
                compare: "gender".into(),
                contrast: 1,
                adjustment: 3,
            },
        ];
        d.means_at = vec![("age".into(), "40".into())];
        d.transformed = true;
        d.save = [true; 14];
        d.include = true;
        let syntax = d.syntax(false).unwrap();
        assert_eq!(
            syntax,
            "GENLIN q5_1 (REFERENCE=FIRST) BY gender region WITH age\n  \
             /MODEL gender age gender*age DISTRIBUTION=BINOMIAL LINK=PROBIT\n  \
             /CRITERIA ANALYSISTYPE=ALL(LR) CILEVEL=90 CITYPE=PROFILE(0.001) COVB=ROBUST LIKELIHOOD=KERNEL \
             MAXITERATIONS=50 MAXSTEPHALVING=10 METHOD=NEWTON PCONVERGE=0.0001 SCALE=PEARSON \
             INITIAL=0.1 0 0 -0.2 0.01 0 0 0\n  \
             /EMMEANS CONTROL=age(40) SCALE=TRANSFORMED\n  \
             /EMMEANS TABLES=gender*region CONTROL=age(40) SCALE=TRANSFORMED COMPARE=gender \
             CONTRAST=SIMPLE PADJUST=SIDAK\n  \
             /MISSING CLASSMISSING=INCLUDE\n  \
             /PRINT CPS DESCRIPTIVES MODELINFO FIT SUMMARY SOLUTION(EXPONENTIATED) COVB CORB LMATRIX \
             GEF HISTORY(2) LAGRANGE\n  \
             /SAVE XBPRED XBSTDERROR MEANPRED CIMEANPREDL CIMEANPREDU PREDVAL LEVERAGE RESID \
             PEARSONRESID DEVIANCERESID STDPEARSONRESID STDDEVIANCERESID LIKELIHOODRESID COOK."
        );
        let mut session = open("survey_basic.sav");
        assert!(run_in(&mut session, &syntax) >= 8);
        let data = session.dataset().unwrap();
        assert!(data.variable("CooksDistance").is_ok());
        // a decimal comma is refused, not read as two values
        let mut comma = d.clone();
        comma.initial = "0,1 0".into();
        assert_eq!(
            comma.syntax(false).unwrap_err(),
            "each initial value must be a number"
        );

        // a custom reference value, quoted for a string dependent
        d.reference = 2;
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "give the value of the reference category"
        );
        d.reference_value = "1".into();
        assert!(
            d.syntax(false)
                .unwrap()
                .starts_with("GENLIN q5_1 (REFERENCE=1) BY")
        );
        assert!(
            d.syntax(true)
                .unwrap()
                .starts_with("GENLIN q5_1 (REFERENCE='1') BY")
        );
        d.means[1].compare = "age".into();
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "estimated marginal means table 2 compares age, which is not in the table"
        );
    }

    #[test]
    fn events_out_of_trials() {
        let mut d = GeneralizedLinear {
            events: true,
            dependent: "q5_1".into(),
            trials_by_variable: false,
            trials: "2".into(),
            factors: v(&["gender"]),
            ..Default::default()
        };
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "events out of trials need the binomial distribution"
        );
        d.set_distribution(1);
        d.link = 4;
        // the reference category belongs to a binary dependent, not to events
        d.reference = 1;
        let syntax = d.syntax(false).unwrap();
        assert_eq!(
            syntax,
            "GENLIN q5_1 OF 2 BY gender\n  /MODEL gender DISTRIBUTION=BINOMIAL LINK=CLOGLOG."
        );
        assert!(runs(&syntax) >= 3);
        d.trials = "0".into();
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "the number of trials must be a whole number of at least 1"
        );
        d.trials_by_variable = true;
        assert_eq!(d.syntax(false).unwrap_err(), "choose the trials variable");
        d.trials_variable = "gender".into();
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "gender has more than one role in the model"
        );
        d.save[5] = true;
        d.trials_variable = "q2_recommend".into();
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "the predicted category needs a binary dependent with the binomial distribution, or the ordinal multinomial one"
        );
    }

    #[test]
    fn counts_and_ordinal_responses() {
        // a negative binomial with k estimated, an offset and a power link
        let mut d = GeneralizedLinear {
            dependent: "q2_recommend".into(),
            covariates: v(&["age"]),
            offset: "q5_2".into(),
            ..Default::default()
        };
        d.set_distribution(4);
        assert_eq!(GENLIN_LINKS[d.link].1, "models-genlin-link-log");
        d.estimate_k = true;
        d.link = 7;
        d.power = "0.5".into();
        let syntax = d.syntax(false).unwrap();
        assert_eq!(
            syntax,
            "GENLIN q2_recommend WITH age\n  \
             /MODEL age OFFSET=q5_2 DISTRIBUTION=NEGBIN(MLE) LINK=POWER(0.5)."
        );
        let (_, errors) = statscraft_syntax::parse(&syntax);
        assert!(errors.is_empty(), "{errors:?}");
        // k fixed at 0 takes no negative binomial link
        d.estimate_k = false;
        d.k = "0".into();
        d.link = 9;
        assert!(!d.links().contains(&9));
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "the negative binomial link does not go with the negative binomial distribution"
        );
        d.set_distribution(5);
        d.scale = 0;
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "the maximum likelihood scale is for the normal, gamma and inverse Gaussian distributions"
        );
        d.scale = 3;
        d.scale_value = "2".into();
        d.offset.clear();
        let syntax = d.syntax(false).unwrap();
        assert!(syntax.ends_with("/CRITERIA SCALE=2."), "{syntax}");
        assert!(runs(&syntax) >= 3);

        // an ordinal dependent: only cumulative links, the category order, no means
        let mut d = GeneralizedLinear {
            dependent: "q1_satisfaction".into(),
            factors: v(&["gender"]),
            order: 1,
            ..Default::default()
        };
        d.set_distribution(6);
        assert_eq!(GENLIN_LINKS[d.link].1, "models-genlin-link-cum-logit");
        assert!(d.links().iter().all(|&l| GENLIN_LINKS[l].0.is_cumulative()));
        d.save[0] = true;
        d.save[5] = true;
        let syntax = d.syntax(false).unwrap();
        assert_eq!(
            syntax,
            "GENLIN q1_satisfaction (ORDER=DESCENDING) BY gender\n  \
             /MODEL gender DISTRIBUTION=MULTINOMIAL LINK=CUMLOGIT\n  /SAVE XBPRED PREDVAL."
        );
        assert!(runs(&syntax) >= 3);
        d.save[7] = true;
        assert!(d.syntax(false).is_err());
        d.save[7] = false;
        d.means.push(MeansTable::default());
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "the ordinal multinomial distribution has no estimated marginal means"
        );
    }

    #[test]
    fn the_intercept_alone_or_nothing() {
        let mut d = GeneralizedLinear {
            dependent: "monthly_spend".into(),
            factors: v(&["gender"]),
            model: 2,
            ..Default::default()
        };
        assert_eq!(
            d.syntax(false).unwrap(),
            "GENLIN monthly_spend BY gender\n  /MODEL DISTRIBUTION=NORMAL LINK=IDENTITY."
        );
        d.intercept = false;
        assert_eq!(
            d.syntax(false).unwrap(),
            "GENLIN monthly_spend BY gender\n  /MODEL INTERCEPT=NO DISTRIBUTION=NORMAL LINK=IDENTITY."
        );
        d.model = 0;
        d.method = 0;
        d.fisher_iterations = "3".into();
        d.convergence = "0".into();
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "the parameter convergence must be above 0"
        );
        d.convergence = "1E-6".into();
        assert_eq!(
            d.syntax(false).unwrap(),
            "GENLIN monthly_spend BY gender\n  \
             /MODEL gender INTERCEPT=NO DISTRIBUTION=NORMAL LINK=IDENTITY\n  \
             /CRITERIA METHOD=FISHER(3)."
        );
    }

    #[test]
    fn a_null_model_with_an_offset_runs() {
        let mut d = GeneralizedLinear {
            dependent: "q2_recommend".into(),
            model: 2,
            intercept: false,
            offset: "q5_2".into(),
            ..Default::default()
        };
        d.set_distribution(5);
        let syntax = d.syntax(false).unwrap();
        assert_eq!(
            syntax,
            "GENLIN q2_recommend\n  /MODEL INTERCEPT=NO OFFSET=q5_2 DISTRIBUTION=POISSON LINK=LOG."
        );
        assert!(runs(&syntax) >= 3);
    }

    #[test]
    fn a_reference_value_of_a_date_is_quoted() {
        let session = open("survey_basic.sav");
        let data = session.dataset().unwrap();
        let mut d = GeneralizedLinear {
            dependent: "signup_date".into(),
            reference: 2,
            reference_value: "01-JAN-2024".into(),
            ..Default::default()
        };
        d.set_distribution(1);
        let quoted = data_checks(&d, data).unwrap();
        assert!(quoted);
        assert!(
            d.syntax(quoted)
                .unwrap()
                .starts_with("GENLIN signup_date (REFERENCE='01-JAN-2024')")
        );
    }

    #[test]
    fn events_take_the_binomial_distribution() {
        let mut d = GeneralizedLinear::default();
        d.set_events(true);
        assert_eq!(GENLIN_DISTRIBUTIONS[d.distribution].0, D::Binomial);
        assert_eq!(GENLIN_LINKS[d.link].1, "models-genlin-link-logit");
        assert_eq!(d.scale, 3);
        d.set_events(false);
        assert!(!d.events);
        assert_eq!(GENLIN_DISTRIBUTIONS[d.distribution].0, D::Binomial);
    }

    #[test]
    fn events_keep_a_binomial_link_and_scale() {
        let mut d = GeneralizedLinear::default();
        d.set_distribution(1);
        d.link = 3;
        d.scale = 2;
        d.set_events(true);
        assert_eq!(GENLIN_LINKS[d.link].1, "models-genlin-link-probit");
        assert_eq!(d.scale, 2);
    }

    #[test]
    fn the_dialog_offers_only_what_the_model_gives() {
        let mut d = GeneralizedLinear::default();
        assert!(d.means_allowed());
        // a normal response has no predicted category
        assert_eq!(d.saves_allowed().iter().filter(|a| !**a).count(), 1);
        assert!(!d.saves_allowed()[5]);
        d.set_distribution(6);
        assert!(!d.means_allowed());
        assert_eq!(d.saves_allowed(), std::array::from_fn(|i| i < 6));
        d.set_distribution(1);
        assert_eq!(d.saves_allowed(), [true; 14]);
        d.set_events(true);
        assert!(!d.saves_allowed()[5]);
    }

    #[test]
    fn the_ordinal_multinomial_always_has_its_thresholds() {
        let mut d = GeneralizedLinear {
            dependent: "q1_satisfaction".into(),
            factors: v(&["gender"]),
            model: 2,
            intercept: false,
            ..Default::default()
        };
        d.set_distribution(6);
        assert!(!d.intercept_optional());
        // the ordinal model has Wald intervals only, so a profile choice left on writes nothing
        d.profile = true;
        assert!(!d.profile_offered());
        let syntax = d.syntax(false).unwrap();
        assert_eq!(
            syntax,
            "GENLIN q1_satisfaction BY gender\n  /MODEL DISTRIBUTION=MULTINOMIAL LINK=CUMLOGIT."
        );
        assert!(runs(&syntax) >= 3);
    }

    #[test]
    fn an_events_response_is_never_categorical() {
        let mut d = GeneralizedLinear {
            events: true,
            dependent: "plan".into(),
            trials_by_variable: false,
            trials: "3".into(),
            ..Default::default()
        };
        d.set_distribution(6);
        assert!(!d.categorical());
        assert!(!d.saves_allowed()[5]);
        let session = open("survey_basic.sav");
        assert_eq!(
            data_checks(&d, session.dataset().unwrap()).unwrap_err(),
            "plan is a string; the command needs numbers"
        );
    }

    #[test]
    fn covariate_values_count_only_with_tables_of_means() {
        let mut d = GeneralizedLinear {
            dependent: "monthly_spend".into(),
            covariates: v(&["age"]),
            means_at: vec![("age".into(), "x".into())],
            ..Default::default()
        };
        assert!(d.syntax(false).is_ok());
        d.means.push(MeansTable::default());
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "the value of age for the means must be a number"
        );
    }

    #[test]
    fn unused_fields_are_not_checked() {
        let mut session = open("survey_basic.sav");
        session.run("WEIGHT BY weight.", None).unwrap();
        let data = session.dataset().unwrap();
        // a trials variable left over from events out of trials
        let mut d = GeneralizedLinear {
            dependent: "monthly_spend".into(),
            trials_variable: "weight".into(),
            ..Default::default()
        };
        assert_eq!(data_checks(&d, data), Ok(false));
        d.trials_variable = "plan".into();
        assert_eq!(data_checks(&d, data), Ok(false));
        d.dependent = "q5_1".into();
        d.set_events(true);
        d.trials_by_variable = false;
        assert_eq!(data_checks(&d, data), Ok(false));
        d.trials_by_variable = true;
        assert_eq!(
            data_checks(&d, data).unwrap_err(),
            "plan is a string; the command needs numbers"
        );
    }

    #[test]
    fn the_defaults_are_the_command_s_own() {
        let d = GeneralizedLinear {
            dependent: "monthly_spend".into(),
            ..Default::default()
        };
        assert_eq!(d.ci_level, "95");
        assert_eq!(d.convergence, "0.000001");
        assert!(!d.syntax(false).unwrap().contains("CRITERIA"));
        assert_eq!(
            &d.print[..8],
            [true, true, true, true, true, true, false, false]
        );
        assert!(!d.print[8..].contains(&true));
    }

    /// The tables of the run, by title.
    fn titles(session: &mut statscraft_engine::session::Session, syntax: &str) -> Vec<String> {
        let result = session
            .run(syntax, None)
            .unwrap_or_else(|e| panic!("{syntax}\n{e:?}"));
        result
            .commands
            .iter()
            .flat_map(|c| c.tables.iter().map(|t| t.title.clone()))
            .collect()
    }

    #[test]
    fn spending_clustered_by_region_runs_on_the_survey() {
        let mut d = GeneralizedLinear {
            dependent: "monthly_spend".into(),
            factors: v(&["gender"]),
            repeated: true,
            ..Default::default()
        };
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "choose the subject variables of the repeated measures"
        );
        d.subjects = v(&["region"]);
        d.correlation = 2;
        // the matrix is written only with repeated measures on
        d.working_corr = true;
        let syntax = d.syntax(false).unwrap();
        assert_eq!(
            syntax,
            "GENLIN monthly_spend BY gender\n  \
             /MODEL gender DISTRIBUTION=NORMAL LINK=IDENTITY\n  \
             /REPEATED SUBJECT=region CORRTYPE=EXCHANGEABLE\n  \
             /PRINT CPS DESCRIPTIVES MODELINFO FIT SUMMARY SOLUTION WORKINGCORR."
        );
        let tables = titles(&mut open("survey_basic.sav"), &syntax);
        assert!(
            tables.iter().any(|t| t == "Correlated Data Summary"),
            "{tables:?}"
        );
        assert!(
            tables.iter().any(|t| t == "Working Correlation Matrix"),
            "{tables:?}"
        );
        d.repeated = false;
        assert_eq!(
            d.syntax(false).unwrap(),
            "GENLIN monthly_spend BY gender\n  /MODEL gender DISTRIBUTION=NORMAL LINK=IDENTITY."
        );
    }

    #[test]
    fn repeated_measures_with_every_setting() {
        let mut d = GeneralizedLinear {
            dependent: "level".into(),
            factors: v(&["arm"]),
            covariates: v(&["dose"]),
            repeated: true,
            subjects: v(&["person"]),
            within: v(&["wave"]),
            correlation: 4,
            adjust: false,
            gee_robust: false,
            gee_iterations: "50".into(),
            update: "2".into(),
            gee_convergence: "1E-8".into(),
            gee_relative: true,
            hessian: "0.0001".into(),
            working_corr: true,
            ..Default::default()
        };
        d.print = [false; 12];
        d.print[5] = true;
        let syntax = d.syntax(false).unwrap();
        assert_eq!(
            syntax,
            "GENLIN level BY arm WITH dose\n  \
             /MODEL arm dose DISTRIBUTION=NORMAL LINK=IDENTITY\n  \
             /REPEATED SUBJECT=person WITHINSUBJECT=wave CORRTYPE=UNSTRUCTURED ADJUSTCORR=NO \
             COVB=MODEL HCONVERGE=0.0001 MAXITERATIONS=50 PCONVERGE=0.00000001(RELATIVE) \
             UPDATECORR=2\n  \
             /PRINT SOLUTION WORKINGCORR."
        );
        let (_, errors) = statscraft_syntax::parse(&syntax);
        assert!(errors.is_empty(), "{errors:?}");
        let mut session = waves();
        assert_eq!(
            titles(&mut session, &syntax),
            ["Parameter Estimates", "Working Correlation Matrix"]
        );

        // four waves: a fixed matrix takes six correlations
        d.correlation = 5;
        d.fixed = "0.5 0.3 0.5 0.2 0.3 0.5".into();
        let syntax = d.syntax(false).unwrap();
        assert!(
            syntax.contains("CORRTYPE=FIXED(0.5 0.3 0.5 0.2 0.3 0.5) ADJUSTCORR=NO"),
            "{syntax}"
        );
        assert!(titles(&mut session, &syntax).len() == 2);
        // m-dependent, and a Poisson count of the same people
        d.correlation = 3;
        d.m = "2".into();
        d.dependent = "wave".into();
        d.within.clear();
        d.set_distribution(5);
        d.sort = false;
        let syntax = d.syntax(false).unwrap();
        assert!(
            syntax.contains(
                "/MODEL arm dose DISTRIBUTION=POISSON LINK=LOG\n  \
                 /REPEATED SUBJECT=person SORT=NO CORRTYPE=MDEPENDENT(2) ADJUSTCORR=NO"
            ),
            "{syntax}"
        );
        assert!(titles(&mut session, &syntax).len() == 2);
    }

    #[test]
    fn repeated_settings_are_checked_before_the_run() {
        let mut d = GeneralizedLinear {
            dependent: "level".into(),
            factors: v(&["arm"]),
            covariates: v(&["dose"]),
            repeated: true,
            subjects: v(&["person"]),
            within: v(&["dose"]),
            ..Default::default()
        };
        let error = |d: &GeneralizedLinear| d.syntax(false).unwrap_err();
        assert_eq!(
            error(&d),
            "dose is a covariate, so it cannot be a subject or within-subject variable"
        );
        d.within = v(&["level"]);
        assert_eq!(error(&d), "level has more than one role in the model");
        d.within = v(&["person"]);
        assert_eq!(
            error(&d),
            "person is both a subject and a within-subject variable"
        );
        // a factor of the model may set the positions
        d.within = v(&["arm"]);
        assert!(d.syntax(false).is_ok());

        // without sorting the within-subject variables still decide which cases are complete,
        // so they are written and checked
        d.within = v(&["dose"]);
        d.sort = false;
        assert_eq!(
            error(&d),
            "dose is a covariate, so it cannot be a subject or within-subject variable"
        );
        d.within = v(&["wave"]);
        assert!(
            d.syntax(false)
                .unwrap()
                .ends_with("/REPEATED SUBJECT=person WITHINSUBJECT=wave SORT=NO.")
        );
        d.sort = true;
        // the covariance of the estimating equations is chosen in their section only
        d.robust = true;
        assert!(!d.syntax(false).unwrap().contains("COVB=ROBUST"));
        d.robust = false;

        d.correlation = 3;
        d.m = "-1".into();
        assert_eq!(
            error(&d),
            "m of the m-dependent structure must be a whole number of at least 0"
        );
        d.m = String::new();
        assert_eq!(error(&d), "give m of the m-dependent structure");
        d.m = "0".into();
        assert!(d.syntax(false).unwrap().contains("CORRTYPE=MDEPENDENT(0)"));

        d.correlation = 5;
        assert_eq!(
            error(&d),
            "give the fixed correlations below the diagonal, row by row"
        );
        d.fixed = "0.5 -0.2 0.1".into();
        assert_eq!(error(&d), "the fixed correlation -0.2 is not from 0 to 1");
        d.fixed = "0.5 0.2 0.1 0.3".into();
        assert_eq!(
            error(&d),
            "4 fixed correlations do not fill the lower triangle of a matrix: 3 rows take 3, 4 rows take 6"
        );
        // a decimal comma would otherwise read as two values
        d.fixed = "0,5".into();
        assert_eq!(error(&d), "use a point for decimals: 0,5");
        d.fixed = "0.5, 0.3 0.2".into();
        assert_eq!(error(&d), "use a point for decimals: 0.5,");
        d.fixed = "0.5 x".into();
        assert_eq!(error(&d), "each fixed correlation must be a number");
        d.fixed = "0.4".into();
        assert!(d.syntax(false).unwrap().contains("CORRTYPE=FIXED(0.4)"));

        d.gee_convergence = "0".into();
        assert_eq!(
            error(&d),
            "the parameter and the Hessian convergence of the repeated measures cannot both be 0"
        );
        d.hessian = "-1".into();
        assert_eq!(error(&d), "the Hessian convergence must be 0 or more");
        d.hessian = "0.001".into();
        assert!(
            d.syntax(false)
                .unwrap()
                .contains("HCONVERGE=0.001 PCONVERGE=0(ABSOLUTE)")
        );
        d.gee_iterations = "3".into();
        d.update = "4".into();
        assert_eq!(
            error(&d),
            "the matrix cannot be updated every 4 iterations with at most 3 iterations"
        );
        d.update = "0".into();
        assert!(d.syntax(false).unwrap().ends_with("UPDATECORR=0."));
    }

    #[test]
    fn subjects_taken_out_of_the_data_are_reported() {
        let session = open("survey_basic.sav");
        let data = session.dataset().unwrap();
        let mut d = GeneralizedLinear {
            dependent: "monthly_spend".into(),
            subjects: v(&["region"]),
            within: v(&["gone"]),
            ..Default::default()
        };
        // only the variables the syntax uses
        assert_eq!(data_checks(&d, data), Ok(false));
        d.repeated = true;
        assert_eq!(
            data_checks(&d, data).unwrap_err(),
            "gone is no longer a variable"
        );
        // also without sorting, as they still decide which cases are complete
        d.sort = false;
        assert!(data_checks(&d, data).is_err());
        d.within.clear();
        d.subjects = v(&["lost"]);
        assert_eq!(
            data_checks(&d, data).unwrap_err(),
            "lost is no longer a variable"
        );
    }

    #[test]
    fn repeated_measures_leave_out_what_they_do_not_give() {
        let mut d = GeneralizedLinear {
            dependent: "q5_1".into(),
            subjects: v(&["region"]),
            ..Default::default()
        };
        d.set_distribution(6);
        d.repeated = true;
        assert!(!d.distribution_allowed(6));
        assert!((0..6).all(|i| d.distribution_allowed(i)));
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "repeated measures do not go with the ordinal multinomial distribution"
        );
        d.set_distribution(1);
        d.likelihood_ratio = true;
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "with repeated measures the tests of effects are Wald tests, not likelihood ratio tests"
        );
        d.likelihood_ratio = false;
        // every keyword of the list is a saved variable
        assert_eq!(
            (0..14)
                .filter(|&i| !given_with_repeated(i))
                .collect::<Vec<_>>(),
            [6, 9, 10, 11, 12, 13]
        );
        assert_eq!(d.saves_allowed(), std::array::from_fn(given_with_repeated));
        d.save[13] = true;
        assert_eq!(
            d.syntax(false).unwrap_err(),
            "with repeated measures leverage, Cook's distance and the deviance, standardized and likelihood residuals are not saved"
        );
        d.save = std::array::from_fn(given_with_repeated);
        let syntax = d.syntax(false).unwrap();
        assert!(
            syntax.ends_with(
                "/REPEATED SUBJECT=region\n  \
                 /SAVE XBPRED XBSTDERROR MEANPRED CIMEANPREDL CIMEANPREDU PREDVAL RESID PEARSONRESID."
            ),
            "{syntax}"
        );
        assert!(runs(&syntax) >= 3);
        // without repeated measures every choice comes back
        d.repeated = false;
        assert!(d.distribution_allowed(6));
        assert_eq!(d.saves_allowed(), [true; 14]);
    }

    #[test]
    fn a_dependent_taken_out_of_the_data_is_reported() {
        let session = open("survey_basic.sav");
        let mut d = GeneralizedLinear {
            dependent: "gone".into(),
            ..Default::default()
        };
        d.set_distribution(1);
        assert_eq!(
            data_checks(&d, session.dataset().unwrap()).unwrap_err(),
            "gone is no longer a variable"
        );
    }

    #[test]
    fn variables_are_checked_against_the_data() {
        let session = open("survey_basic.sav");
        let data = session.dataset().unwrap();
        let mut d = GeneralizedLinear {
            dependent: "plan".into(),
            ..Default::default()
        };
        assert_eq!(
            data_checks(&d, data).unwrap_err(),
            "plan is a string; the command needs numbers"
        );
        d.set_distribution(1);
        assert_eq!(data_checks(&d, data), Ok(true));
        d.covariates = v(&["q3_comment"]);
        assert!(data_checks(&d, data).is_err());
        let mut session = open("survey_basic.sav");
        session.run("WEIGHT BY weight.", None).unwrap();
        d.covariates = v(&["weight"]);
        assert_eq!(
            data_checks(&d, session.dataset().unwrap()).unwrap_err(),
            "weight weights the cases, so it cannot be in the model as well"
        );
    }
}
