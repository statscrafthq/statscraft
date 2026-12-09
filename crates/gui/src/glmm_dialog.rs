//! The Generalized Linear Mixed Models dialog: GENLINMIXED of one target on fixed effects with
//! random effects of subjects. Options left as they are add nothing to the syntax. Whether a
//! field is a factor or a covariate follows its measurement level, so the dialog has one list.

use crate::advanced_dialogs::{Terms, ci_level, kronecker, spatial};
use crate::dialogs::whole;
use crate::i18n::{t, t_args};
use crate::stats_dialogs::parse;
use crate::syntax_text::{number, quote, value};
use statscraft_data::Dataset;
use statscraft_syntax::{GenlinDistribution as D, GenlinLink as L, link_allowed};

/// The distributions, keyword and label; the first, none written, lets the target decide.
pub const GLMM_DISTRIBUTIONS: [(&str, &str); 8] = [
    ("", "models-glmm-dist-automatic"),
    ("NORMAL", "models-genlin-dist-normal"),
    ("BINOMIAL", "models-genlin-dist-binomial"),
    ("GAMMA", "models-genlin-dist-gamma"),
    ("INVERSE_GAUSSIAN", "models-genlin-dist-inverse-gaussian"),
    ("POISSON", "models-genlin-dist-poisson"),
    ("NEGATIVE_BINOMIAL", "models-genlin-dist-negative-binomial"),
    ("MULTINOMIAL", "models-glmm-dist-multinomial"),
];

/// The links, keyword and label; the first, none written, is the distribution's own.
pub const GLMM_LINKS: [(&str, &str); 10] = [
    ("", "models-glmm-link-default"),
    ("IDENTITY", "models-genlin-link-identity"),
    ("LOG", "models-genlin-link-log"),
    ("LOGIT", "models-genlin-link-logit"),
    ("PROBIT", "models-genlin-link-probit"),
    ("CLOGLOG", "models-genlin-link-cloglog"),
    ("NLOGLOG", "models-genlin-link-nloglog"),
    ("LOGC", "models-genlin-link-logc"),
    ("POWER", "models-genlin-link-power"),
    ("CAUCHIT", "Cauchit"),
];

/// The structures of the random effects of a block; the first is the default.
pub const GLMM_COVARIANCES: [(&str, &str); 10] = [
    ("", "models-glmm-cov-vc"),
    ("IDENTITY", "models-glmm-cov-scaled-identity"),
    ("DIAGONAL", "models-glmm-cov-diagonal"),
    ("UNSTRUCTURED", "models-genlin-unstructured"),
    ("COMPOUND_SYMMETRY", "models-glmm-cov-cs"),
    ("AR1", "models-glmm-cov-ar1"),
    ("ARH1", "models-glmm-cov-arh1"),
    ("ARMA11", "ARMA(1,1)"),
    ("CSH", "models-glmm-cov-csh"),
    ("TOEPLITZ", "Toeplitz"),
];

/// The structures of the residuals of repeated measures; the first, none written, is diagonal.
/// The spatial ones need the fields that place the measurements, the Kronecker ones the fields
/// of their first factor.
pub const GLMM_RESIDUALS: [(&str, &str); 18] = [
    ("", "models-glmm-cov-diagonal"),
    ("IDENTITY", "models-glmm-cov-scaled-identity"),
    ("UNSTRUCTURED", "models-genlin-unstructured"),
    ("COMPOUND_SYMMETRY", "models-glmm-cov-cs"),
    ("AR1", "models-glmm-cov-ar1"),
    ("ARH1", "models-glmm-cov-arh1"),
    ("ARMA11", "ARMA(1,1)"),
    ("CSH", "models-glmm-cov-csh"),
    ("TOEPLITZ", "Toeplitz"),
    ("SP_POWER", "models-adv-cov-sp-power"),
    ("SP_EXPONENTIAL", "models-adv-cov-sp-exponential"),
    ("SP_GAUSSIAN", "models-adv-cov-sp-gaussian"),
    ("SP_LINEAR", "models-adv-cov-sp-linear"),
    ("SP_LINEARLOG", "models-adv-cov-sp-linearlog"),
    ("SP_SPHERICAL", "models-adv-cov-sp-spherical"),
    ("UN_AR1", "models-adv-cov-un-ar1"),
    ("UN_CS", "models-adv-cov-un-cs"),
    ("UN_UN", "models-adv-cov-un-un"),
];

/// The contrasts of an EMMEANS among the levels of the compared factor; the first is the default.
pub const GLMM_CONTRASTS: [(&str, &str); 4] = [
    ("", "models-glmm-contrast-pairwise"),
    ("DEVIATION", "models-glmm-contrast-deviation"),
    ("SIMPLE", "models-glmm-contrast-simple"),
    ("NONE", "models-glmm-contrast-none"),
];

/// How the p-values of the contrasts are adjusted; the first is the default.
pub const GLMM_ADJUSTMENTS: [(&str, &str); 3] = [
    ("", "models-glmm-adjust-none"),
    ("SEQBONFERRONI", "models-genlin-adjust-seq-bonferroni"),
    ("SEQSIDAK", "models-genlin-adjust-seq-sidak"),
];

/// The fields SAVE can add: keyword and label.
pub const GLMM_SAVES: [(&str, &str); 5] = [
    ("PREDICTED_VALUES", "models-glmm-save-predicted"),
    ("PREDICTED_PROBABILITY", "models-glmm-save-probability"),
    ("CONFIDENCE", "models-glmm-save-confidence"),
    ("CONFIDENCE_INTERVALS", "models-glmm-save-interval"),
    ("PEARSON_RESIDUALS", "models-genlin-save-pearson"),
];

/// How the confidence of the predicted category is measured; the first is the default.
pub const GLMM_CONFIDENCES: [(&str, &str); 2] = [
    ("", "models-glmm-conf-probability"),
    ("PROBABILITYIMPROVEMENT", "models-glmm-conf-improvement"),
];

/// How the denominator degrees of freedom are found; the first is the default.
pub const GLMM_DF_METHODS: [(&str, &str); 3] = [
    ("", "models-glmm-df-residual"),
    ("SATTERTHWAITE", "Satterthwaite"),
    ("KENWARD_ROGER", "Kenward-Roger"),
];

/// The order of the two target values of a binomial target; the first is the default.
pub const GLMM_ORDERS: [(&str, &str); 3] = [
    ("", "models-ascending"),
    ("DESCENDING", "models-descending"),
    ("DATA", "models-genlin-order-data"),
];

/// Not given, a number, or a field: the form of trials and offset.
pub const GLMM_FORMS: [&str; 3] = ["models-none", "models-value", "models-glmm-field"];

/// The convergence limit of the covariance parameters the command starts from.
const PCONVERGE: f64 = 1e-6;

/// One RANDOM block.
#[derive(Clone, PartialEq, Debug)]
pub struct RandomBlock {
    pub intercept: bool,
    pub terms: Terms,
    /// The subjects the effects vary over, a selection of the data structure's.
    pub subjects: Vec<String>,
    /// Index into `GLMM_COVARIANCES`.
    pub covariance: usize,
    /// The fields whose value combinations each get their own parameters (GROUPING).
    pub grouping: Vec<String>,
    /// The predicted random effects of every subject.
    pub solution: bool,
}

impl Default for RandomBlock {
    fn default() -> Self {
        Self {
            intercept: true,
            terms: Terms::default(),
            subjects: Vec::new(),
            covariance: 0,
            grouping: Vec::new(),
            solution: false,
        }
    }
}

/// One EMMEANS: the estimated marginal means of some factors, perhaps compared.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct EmmeansBlock {
    /// The factors, a selection of the fixed effect fields; none is the overall mean.
    pub tables: Vec<String>,
    /// The one of `tables` whose levels are compared; empty for no comparison.
    pub compare: String,
    /// Index into `GLMM_CONTRASTS`.
    pub contrast: usize,
}

/// GENLINMIXED: a generalized linear mixed model of one target.
#[derive(Clone, PartialEq, Debug)]
pub struct GenlinMixed {
    /// The fields that tell the subjects apart.
    pub subjects: Vec<String>,
    pub target: String,
    /// Index into `GLMM_DISTRIBUTIONS`.
    pub distribution: usize,
    /// Index into `GLMM_LINKS`.
    pub link: usize,
    /// The exponent of the power link.
    pub power: String,
    /// The value of a binomial target the model is not for; empty for the order.
    pub reference: String,
    /// Index into `GLMM_FORMS`: events out of this many trials.
    pub trials_form: usize,
    pub trials: String,
    pub weight: String,
    /// Index into `GLMM_FORMS`.
    pub offset_form: usize,
    pub offset: String,
    /// The fields of the fixed effects.
    pub inputs: Vec<String>,
    /// The fixed terms of `fixed` instead of the main effects.
    pub custom_fixed: bool,
    pub fixed: Terms,
    pub intercept: bool,
    pub random: Vec<RandomBlock>,
    /// Index into `GLMM_ORDERS`.
    pub order: usize,
    pub iterations: String,
    pub ci_level: String,
    /// Index into `GLMM_DF_METHODS`.
    pub df_method: usize,
    pub pconverge: String,
    /// Robust (sandwich) standard errors instead of the model's.
    pub robust: bool,
    /// The fields that order the cases of a subject; they make the residuals correlated.
    pub repeated: Vec<String>,
    /// Index into `GLMM_RESIDUALS`.
    pub residual: usize,
    /// The fields that place the repeated measurements, for a spatial structure.
    pub coordinates: Vec<String>,
    /// The fields of the first factor of a Kronecker structure.
    pub kronecker: Vec<String>,
    /// The fields whose value combinations each get their own residual parameters (GROUPING).
    pub grouping: Vec<String>,
    pub emmeans: Vec<EmmeansBlock>,
    /// Covariates held at a value, as `name=value` separated by spaces; empty: at their mean.
    pub control: String,
    /// The means on the scale of the link instead of the target's.
    pub transformed: bool,
    /// Index into `GLMM_ADJUSTMENTS`.
    pub adjust: usize,
    /// Per entry of `GLMM_SAVES`: saved or not, and the name or root; empty is the default.
    pub save: [bool; 5],
    pub save_names: [String; 5],
    /// Index into `GLMM_CONFIDENCES`.
    pub confidence: usize,
    /// The most categories saved with probabilities.
    pub max_categories: String,
    /// The file the model is written to; empty for none.
    pub outfile: String,
}

impl Default for GenlinMixed {
    fn default() -> Self {
        Self {
            subjects: Vec::new(),
            target: String::new(),
            distribution: 0,
            link: 0,
            power: "1".into(),
            reference: String::new(),
            trials_form: 0,
            trials: String::new(),
            weight: String::new(),
            offset_form: 0,
            offset: String::new(),
            inputs: Vec::new(),
            custom_fixed: false,
            fixed: Terms::default(),
            intercept: true,
            random: vec![RandomBlock::default()],
            order: 0,
            iterations: "100".into(),
            ci_level: "95".into(),
            df_method: 0,
            pconverge: number(PCONVERGE),
            robust: false,
            repeated: Vec::new(),
            residual: 0,
            coordinates: Vec::new(),
            kronecker: Vec::new(),
            grouping: Vec::new(),
            emmeans: Vec::new(),
            control: String::new(),
            transformed: false,
            adjust: 0,
            save: [false; 5],
            save_names: Default::default(),
            confidence: 0,
            max_categories: "25".into(),
            outfile: String::new(),
        }
    }
}

/// The value of TRIALS or OFFSET for a form and its text; None when not given.
fn form_text(
    form: usize,
    text: &str,
    whole_number: bool,
    what: &str,
) -> Result<Option<String>, String> {
    match form {
        0 => Ok(None),
        1 if whole_number => Ok(Some(format!(
            "VALUE({})",
            whole(text, 1, what)?
                .ok_or_else(|| t_args("models-glmm-give", &[("what", what.into())]))?
        ))),
        1 => Ok(Some(format!("VALUE({})", number(parse(text, what)?)))),
        _ => match text.trim() {
            "" => Err(t_args("models-glmm-choose-field", &[("what", what.into())])),
            field => Ok(Some(format!("FIELD({field})"))),
        },
    }
}

impl GenlinMixed {
    /// The distribution chosen, None for automatic.
    fn kind(&self) -> Option<D> {
        match GLMM_DISTRIBUTIONS[self.distribution].0 {
            "NORMAL" => Some(D::Normal),
            "BINOMIAL" => Some(D::Binomial),
            "GAMMA" => Some(D::Gamma),
            "INVERSE_GAUSSIAN" => Some(D::InverseGaussian),
            "POISSON" => Some(D::Poisson),
            "NEGATIVE_BINOMIAL" => Some(D::NegativeBinomial(None)),
            "MULTINOMIAL" => Some(D::Multinomial),
            _ => None,
        }
    }

    /// Link `i` of `GLMM_LINKS` goes with the distribution chosen; any does with automatic.
    pub fn link_allowed(&self, i: usize) -> bool {
        // a multinomial target takes the cumulative form of the link, as the parser reads it
        let multinomial = self.kind() == Some(D::Multinomial);
        let link = match (GLMM_LINKS[i].0, multinomial) {
            ("IDENTITY", _) => L::Identity,
            ("LOG", _) => L::Log,
            ("LOGIT", false) => L::Logit,
            ("LOGIT", true) => L::CumLogit,
            ("PROBIT", false) => L::Probit,
            ("PROBIT", true) => L::CumProbit,
            ("CLOGLOG", false) => L::Cloglog,
            ("CLOGLOG", true) => L::CumCloglog,
            ("NLOGLOG", false) => L::Nloglog,
            ("NLOGLOG", true) => L::CumNloglog,
            ("LOGC", _) => L::Logc,
            ("POWER", _) => L::Power(1.0),
            ("CAUCHIT", _) => L::CumCauchit,
            _ => return true,
        };
        self.kind().is_none_or(|d| link_allowed(d, link))
    }

    /// Unchecks the random-effect subjects taken out of Subjects, so the dialog shows what the
    /// syntax uses.
    pub fn forget_old_subjects(&mut self) {
        for b in &mut self.random {
            b.subjects.retain(|s| self.subjects.contains(s));
        }
    }

    pub fn syntax(&self, data: &Dataset) -> Result<String, String> {
        let target = self.target.trim();
        if target.is_empty() {
            return Err(t("models-glmm-choose-target").into());
        }
        if self.subjects.is_empty() {
            return Err(t("models-glmm-add-subjects").into());
        }
        let weight = self.weight.trim();
        let trials = form_text(
            self.trials_form,
            &self.trials,
            true,
            t("models-genlin-what-trials"),
        )?;
        let offset = form_text(
            self.offset_form,
            &self.offset,
            false,
            t("models-glmm-what-offset"),
        )?;
        let mut roles = vec![target];
        roles.extend(self.inputs.iter().map(String::as_str));
        roles.extend(Some(weight).filter(|w| !w.is_empty()));
        for (form, text) in [
            (self.trials_form, &self.trials),
            (self.offset_form, &self.offset),
        ] {
            roles.extend(Some(text.trim()).filter(|t| form == 2 && !t.is_empty()));
        }
        if let Some(n) =
            (1..roles.len()).find_map(|i| roles[..i].contains(&roles[i]).then_some(roles[i]))
        {
            return Err(t_args(
                "models-genlin-more-than-one-role",
                &[("name", n.into())],
            ));
        }
        if !self.link_allowed(self.link) {
            return Err(t_args(
                "models-genlin-link-not-with-distribution",
                &[
                    ("link", t(GLMM_LINKS[self.link].1).into()),
                    (
                        "distribution",
                        t(GLMM_DISTRIBUTIONS[self.distribution].1).into(),
                    ),
                ],
            ));
        }
        let mut text = format!(
            "GENLINMIXED\n  /DATA_STRUCTURE SUBJECTS={}",
            self.subjects.join("*")
        );
        if !self.repeated.is_empty() {
            text.push_str(&format!(" REPEATED_MEASURES={}", self.repeated.join("*")));
            if self.residual > 0 {
                let covariance = GLMM_RESIDUALS[self.residual].0;
                text.push_str(&format!(" COVARIANCE_TYPE={covariance}"));
                if spatial(covariance) {
                    if self.coordinates.is_empty() {
                        return Err(t("models-adv-spatial-needs-coordinates").into());
                    }
                    text.push_str(&format!(" SPCOORDS={}", self.coordinates.join(" ")));
                }
                if kronecker(covariance) {
                    if self.kronecker.is_empty() {
                        return Err(t("models-adv-kronecker-needs-variables").into());
                    }
                    text.push_str(&format!(" KRONECKER_MEASURES={}", self.kronecker.join("*")));
                }
            }
            if !self.grouping.is_empty() {
                text.push_str(&format!(" GROUPING={}", self.grouping.join("*")));
            }
        }
        text.push_str(&format!("\n  /FIELDS TARGET={target}"));
        if let Some(t) = trials {
            text.push_str(&format!(" TRIALS={t}"));
        }
        if !weight.is_empty() {
            text.push_str(&format!(" ANALYSIS_WEIGHT={weight}"));
        }
        if let Some(o) = offset {
            text.push_str(&format!(" OFFSET={o}"));
        }

        let mut options = Vec::new();
        if self.distribution > 0 {
            options.push(format!(
                "DISTRIBUTION={}",
                GLMM_DISTRIBUTIONS[self.distribution].0
            ));
        }
        if self.link > 0 {
            options.push(format!("LINK={}", GLMM_LINKS[self.link].0));
            if GLMM_LINKS[self.link].0 == "POWER" {
                options.push(format!(
                    "LINK_PARAMETER={}",
                    number(parse(&self.power, t("models-genlin-what-exponent"))?)
                ));
            }
        }
        // the reference of a nominal multinomial target, or of a binomial one
        let reference = self.reference.trim();
        if !reference.is_empty() {
            let string = data.variable(target).is_ok_and(|v| v.is_string());
            options.push(format!("REFERENCE={}", value(reference, string)?));
        }
        if !options.is_empty() {
            text.push_str(&format!("\n  /TARGET_OPTIONS {}", options.join(" ")));
        }

        let effects = match (self.custom_fixed, self.fixed.terms.is_empty()) {
            (false, _) => self.inputs.join(" "),
            (true, true) => String::new(),
            (true, false) => self
                .fixed
                .syntax(&self.inputs, t("models-glmm-what-fixed"))?,
        };
        if !effects.is_empty() || !self.intercept {
            text.push_str("\n  /FIXED");
            if !effects.is_empty() {
                text.push_str(&format!(" EFFECTS={effects}"));
            }
            if !self.intercept {
                text.push_str(" USE_INTERCEPT=FALSE");
            }
        }

        if self.random.is_empty() && self.repeated.is_empty() {
            return Err(t("models-glmm-add-random").into());
        }
        for (i, b) in self.random.iter().enumerate() {
            let n = i + 1;
            if let Some(s) = b.subjects.iter().find(|s| !self.subjects.contains(s)) {
                return Err(t_args(
                    "models-glmm-random-subject-gone",
                    &[("name", s.as_str().into()), ("block", n.into())],
                ));
            }
            let subjects: Vec<&str> = self
                .subjects
                .iter()
                .filter(|s| b.subjects.contains(s))
                .map(String::as_str)
                .collect();
            if subjects.is_empty() {
                return Err(t_args("models-glmm-tick-subjects", &[("block", n.into())]));
            }
            let mut line = String::from("\n  /RANDOM");
            if !b.terms.terms.is_empty() {
                let what = t_args("models-glmm-what-random", &[("block", n.into())]);
                line.push_str(&format!(
                    " EFFECTS={}",
                    b.terms.syntax(&self.inputs, &what)?
                ));
            } else if !b.intercept {
                return Err(t_args(
                    "models-glmm-random-needs-term",
                    &[("block", n.into())],
                ));
            }
            if b.intercept {
                line.push_str(" USE_INTERCEPT=TRUE");
            }
            line.push_str(&format!(" SUBJECTS={}", subjects.join("*")));
            if !b.grouping.is_empty() {
                line.push_str(&format!(" GROUPING={}", b.grouping.join("*")));
            }
            if b.covariance > 0 {
                line.push_str(&format!(
                    " COVARIANCE_TYPE={}",
                    GLMM_COVARIANCES[b.covariance].0
                ));
            }
            if b.solution {
                line.push_str(" SOLUTION=TRUE");
            }
            text.push_str(&line);
        }

        let mut build = Vec::new();
        if self.order > 0 {
            build.push(format!(
                "TARGET_CATEGORY_ORDER={}",
                GLMM_ORDERS[self.order].0
            ));
        }
        match whole(&self.iterations, 1, t("models-glmm-what-iterations"))? {
            Some(n) if n != 100 => build.push(format!("MAX_ITERATIONS={n}")),
            _ => {}
        }
        let level = ci_level(&self.ci_level)?;
        if level != 95.0 {
            build.push(format!("CONFIDENCE_LEVEL={}", number(level)));
        }
        if self.df_method > 0 {
            build.push(format!("DF_METHOD={}", GLMM_DF_METHODS[self.df_method].0));
        }
        if self.robust {
            build.push("COVB=ROBUST".into());
        }
        let limit = parse(&self.pconverge, t("models-glmm-what-convergence"))?;
        if limit < 0.0 {
            return Err(t("models-glmm-convergence-negative").into());
        }
        if limit != PCONVERGE {
            build.push(format!("PCONVERGE={}", number(limit)));
        }
        if !build.is_empty() {
            text.push_str(&format!("\n  /BUILD_OPTIONS {}", build.join(" ")));
        }
        self.means_syntax(&mut text)?;
        self.save_syntax(&mut text)?;
        let file = self.outfile.trim();
        if !file.is_empty() {
            text.push_str(&format!("\n  /OUTFILE MODEL={}", quote(file)));
        }
        text.push('.');
        Ok(text)
    }

    /// The EMMEANS subcommands and their options.
    fn means_syntax(&self, text: &mut String) -> Result<(), String> {
        for (i, e) in self.emmeans.iter().enumerate() {
            let n = i + 1;
            if let Some(f) = e.tables.iter().find(|f| !self.inputs.contains(f)) {
                return Err(t_args(
                    "models-glmm-means-field-gone",
                    &[("name", f.as_str().into()), ("block", n.into())],
                ));
            }
            text.push_str("\n  /EMMEANS");
            let tables: Vec<&str> = self
                .inputs
                .iter()
                .filter(|f| e.tables.contains(f))
                .map(String::as_str)
                .collect();
            if !tables.is_empty() {
                text.push_str(&format!(" TABLES={}", tables.join("*")));
            }
            let compare = e.compare.trim();
            if compare.is_empty() {
                continue;
            }
            if !tables.contains(&compare) {
                return Err(t_args(
                    "models-glmm-compare-not-factor",
                    &[("name", compare.into()), ("block", n.into())],
                ));
            }
            text.push_str(&format!(" COMPARE={compare}"));
            if e.contrast > 0 {
                text.push_str(&format!(" CONTRAST={}", GLMM_CONTRASTS[e.contrast].0));
            }
        }
        let mut held = Vec::new();
        for pair in self.control.split_whitespace() {
            let (name, x) = pair
                .split_once('=')
                .ok_or_else(|| t_args("models-glmm-name-value", &[("pair", pair.into())]))?;
            held.push(format!(
                "{name}({})",
                number(parse(x, t("models-glmm-what-covariate-value"))?)
            ));
        }
        let mut options = Vec::new();
        if !held.is_empty() {
            options.push(format!("CONTROL={}", held.join(" ")));
        }
        if self.transformed {
            options.push("SCALE=TRANSFORMED".into());
        }
        if self.adjust > 0 {
            options.push(format!("PADJUST={}", GLMM_ADJUSTMENTS[self.adjust].0));
        }
        if !options.is_empty() && !self.emmeans.is_empty() {
            text.push_str(&format!("\n  /EMMEANS_OPTIONS {}", options.join(" ")));
        }
        Ok(())
    }

    /// The SAVE subcommand: the fields ticked, each with its name or root when given.
    fn save_syntax(&self, text: &mut String) -> Result<(), String> {
        let mut items = Vec::new();
        for (i, (keyword, label)) in GLMM_SAVES.iter().enumerate() {
            if !self.save[i] {
                continue;
            }
            let name = self.save_names[i].trim();
            if name.contains(|c: char| c.is_whitespace() || "()'\"".contains(c)) {
                return Err(t_args(
                    "models-glmm-save-name",
                    &[("what", t(label).into())],
                ));
            }
            items.push(match name {
                "" => keyword.to_string(),
                name => format!("{keyword}({name})"),
            });
        }
        if items.is_empty() {
            return Ok(());
        }
        if self.confidence > 0 && self.save[2] {
            items.push(format!(
                "CONFIDENCE_METHOD({})",
                GLMM_CONFIDENCES[self.confidence].0
            ));
        }
        match whole(&self.max_categories, 1, t("models-glmm-what-categories"))? {
            Some(n) if n != 25 => items.push(format!("MAX_CATEGORIES({n})")),
            _ => {}
        }
        text.push_str(&format!("\n  /SAVE {}", items.join(" ")));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> GenlinMixed {
        GenlinMixed {
            subjects: vec!["clinic".into()],
            target: "cured".into(),
            inputs: vec!["dose".into(), "age".into()],
            random: vec![RandomBlock {
                subjects: vec!["clinic".into()],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn syntax(d: &GenlinMixed) -> Result<String, String> {
        d.syntax(&Dataset::new(0))
    }

    #[test]
    fn the_plainest_model_writes_the_required_parts_only() {
        assert_eq!(
            syntax(&model()).unwrap(),
            "GENLINMIXED\n  /DATA_STRUCTURE SUBJECTS=clinic\n  /FIELDS TARGET=cured\n  \
             /FIXED EFFECTS=dose age\n  /RANDOM USE_INTERCEPT=TRUE SUBJECTS=clinic."
        );
    }

    #[test]
    fn every_option_is_written() {
        let mut d = model();
        d.subjects = vec!["clinic".into(), "ward".into()];
        d.distribution = 2;
        d.link = 4;
        d.reference = "1".into();
        d.trials_form = 2;
        d.trials = "n".into();
        d.weight = "w".into();
        d.offset_form = 1;
        d.offset = "0.5".into();
        d.custom_fixed = true;
        d.fixed.terms = vec![vec!["dose".into()], vec!["dose".into(), "age".into()]];
        d.intercept = false;
        d.random[0].subjects = vec!["clinic".into(), "ward".into()];
        d.random[0].terms.terms = vec![vec!["age".into()]];
        d.random[0].covariance = 3;
        d.random[0].solution = true;
        d.random.push(RandomBlock {
            subjects: vec!["ward".into()],
            ..Default::default()
        });
        d.order = 1;
        d.iterations = "40".into();
        d.ci_level = "90".into();
        d.df_method = 1;
        d.pconverge = "0.0001".into();
        d.robust = true;
        d.repeated = vec!["visit".into()];
        d.residual = 4;
        d.emmeans = vec![
            EmmeansBlock::default(),
            EmmeansBlock {
                tables: vec!["age".into(), "dose".into()],
                compare: "dose".into(),
                contrast: 1,
            },
        ];
        d.control = "age=40".into();
        d.transformed = true;
        d.adjust = 2;
        d.save = [true, false, true, false, true];
        d.save_names[0] = "fit".into();
        d.confidence = 1;
        d.max_categories = "5".into();
        d.outfile = "it's.json".into();
        assert_eq!(
            syntax(&d).unwrap(),
            "GENLINMIXED\n  /DATA_STRUCTURE SUBJECTS=clinic*ward \
             REPEATED_MEASURES=visit COVARIANCE_TYPE=AR1\n  \
             /FIELDS TARGET=cured TRIALS=FIELD(n) ANALYSIS_WEIGHT=w OFFSET=VALUE(0.5)\n  \
             /TARGET_OPTIONS DISTRIBUTION=BINOMIAL LINK=PROBIT REFERENCE=1\n  \
             /FIXED EFFECTS=dose dose*age USE_INTERCEPT=FALSE\n  \
             /RANDOM EFFECTS=age USE_INTERCEPT=TRUE SUBJECTS=clinic*ward \
             COVARIANCE_TYPE=UNSTRUCTURED SOLUTION=TRUE\n  \
             /RANDOM USE_INTERCEPT=TRUE SUBJECTS=ward\n  \
             /BUILD_OPTIONS TARGET_CATEGORY_ORDER=DESCENDING MAX_ITERATIONS=40 \
             CONFIDENCE_LEVEL=90 DF_METHOD=SATTERTHWAITE COVB=ROBUST PCONVERGE=0.0001\n  \
             /EMMEANS\n  /EMMEANS TABLES=dose*age COMPARE=dose CONTRAST=DEVIATION\n  \
             /EMMEANS_OPTIONS CONTROL=age(40) SCALE=TRANSFORMED PADJUST=SEQSIDAK\n  \
             /SAVE PREDICTED_VALUES(fit) CONFIDENCE PEARSON_RESIDUALS \
             CONFIDENCE_METHOD(PROBABILITYIMPROVEMENT) MAX_CATEGORIES(5)\n  \
             /OUTFILE MODEL='it''s.json'."
        );
    }

    #[test]
    fn grouping_fields_go_to_the_residuals_and_the_random_blocks() {
        let mut d = model();
        d.repeated = vec!["visit".into()];
        d.residual = 4;
        d.grouping = vec!["ward".into(), "shift".into()];
        d.random[0].grouping = vec!["ward".into()];
        let text = syntax(&d).unwrap();
        assert!(
            text.contains("REPEATED_MEASURES=visit COVARIANCE_TYPE=AR1 GROUPING=ward*shift\n"),
            "{text}"
        );
        assert!(
            text.contains("/RANDOM USE_INTERCEPT=TRUE SUBJECTS=clinic GROUPING=ward."),
            "{text}"
        );
        // without repeated fields the residual grouping has nothing to group
        d.repeated.clear();
        assert!(!syntax(&d).unwrap().contains("ward*shift"));
    }

    #[test]
    fn the_power_link_carries_its_exponent() {
        let mut d = model();
        d.distribution = 3;
        d.link = 8;
        d.power = "-1".into();
        assert!(
            syntax(&d)
                .unwrap()
                .contains("DISTRIBUTION=GAMMA LINK=POWER LINK_PARAMETER=-1")
        );
    }

    #[test]
    fn repeated_measures_need_no_random_block() {
        let mut d = model();
        d.random.clear();
        assert!(syntax(&d).is_err());
        d.repeated = vec!["visit".into()];
        d.distribution = 6;
        assert_eq!(
            syntax(&d).unwrap(),
            "GENLINMIXED\n  /DATA_STRUCTURE SUBJECTS=clinic REPEATED_MEASURES=visit\n  \
             /FIELDS TARGET=cured\n  /TARGET_OPTIONS DISTRIBUTION=NEGATIVE_BINOMIAL\n  \
             /FIXED EFFECTS=dose age."
        );
        // a spatial structure needs the fields that place the visits
        d.residual = GLMM_RESIDUALS
            .iter()
            .position(|(k, _)| *k == "SP_GAUSSIAN")
            .unwrap();
        assert_eq!(
            syntax(&d).unwrap_err(),
            "a spatial covariance type needs the coordinate variables"
        );
        d.coordinates = vec!["east".into(), "north".into()];
        assert!(
            syntax(&d).unwrap().contains(
                "REPEATED_MEASURES=visit COVARIANCE_TYPE=SP_GAUSSIAN SPCOORDS=east north\n"
            )
        );
        // a Kronecker structure needs the fields of its first factor
        d.residual = GLMM_RESIDUALS
            .iter()
            .position(|(k, _)| *k == "UN_CS")
            .unwrap();
        assert_eq!(
            syntax(&d).unwrap_err(),
            "a Kronecker covariance type needs the variables of its first factor"
        );
        d.kronecker = vec!["trait".into(), "side".into()];
        assert!(syntax(&d).unwrap().contains(
            "REPEATED_MEASURES=visit COVARIANCE_TYPE=UN_CS KRONECKER_MEASURES=trait*side\n"
        ));
    }

    #[test]
    fn a_multinomial_target_takes_the_cumulative_links_and_a_reference() {
        let mut d = model();
        d.distribution = 7;
        d.link = 9;
        d.reference = "2".into();
        assert!(
            syntax(&d)
                .unwrap()
                .contains("/TARGET_OPTIONS DISTRIBUTION=MULTINOMIAL LINK=CAUCHIT REFERENCE=2")
        );
        let allowed: Vec<&str> = (0..GLMM_LINKS.len())
            .filter(|&i| d.link_allowed(i))
            .map(|i| GLMM_LINKS[i].0)
            .collect();
        assert_eq!(
            allowed,
            ["", "LOGIT", "PROBIT", "CLOGLOG", "NLOGLOG", "CAUCHIT"]
        );
        // the other distributions never take the Cauchit link
        d.distribution = 2;
        assert!(syntax(&d).unwrap_err().contains("does not go with"));
        d.distribution = 7;
        d.link = 2;
        assert!(syntax(&d).unwrap_err().contains("does not go with"));
    }

    #[test]
    fn mistakes_are_named() {
        let mut d = model();
        d.emmeans = vec![EmmeansBlock {
            tables: vec!["dose".into()],
            compare: "age".into(),
            contrast: 0,
        }];
        assert!(syntax(&d).unwrap_err().contains("not among the factors"));
        let mut d = model();
        d.control = "age".into();
        d.emmeans = vec![EmmeansBlock::default()];
        assert!(syntax(&d).unwrap_err().contains("name=value"));
        let mut d = model();
        d.save = [true; 5];
        d.save_names[0] = "a b".into();
        assert!(syntax(&d).unwrap_err().contains("no spaces"));
        let mut d = model();
        d.random[0].subjects.clear();
        assert!(
            syntax(&d)
                .unwrap_err()
                .contains("subjects of random block 1")
        );
        let mut d = model();
        d.inputs.push("cured".into());
        assert!(syntax(&d).unwrap_err().contains("more than one role"));
        let mut d = model();
        d.distribution = 5;
        d.link = 3;
        assert!(syntax(&d).unwrap_err().contains("does not go with"));
        let mut d = model();
        d.random.clear();
        assert!(syntax(&d).is_err());
    }
}
