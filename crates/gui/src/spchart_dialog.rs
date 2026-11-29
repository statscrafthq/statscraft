//! The Control Charts dialog (SPCHART): X-bar charts with the range or the standard deviation,
//! individuals charts with or without the moving range, the p, np, c and u charts of counts,
//! and the process capability chart. Options left as they are add nothing to the syntax, so the
//! command runs with its own defaults.

use crate::dialogs::whole;
use crate::graph_dialogs::line;
use crate::i18n::{t, t_args};
use crate::stats_dialogs::{numeric, parse};
use crate::syntax_text::{number, value};
use statscraft_data::Dataset;

pub const SPCHART_CHARTS: [(&str, &str); 9] = [
    ("XR", "more-spc-xr"),
    ("XS", "more-spc-xs"),
    ("IR", "more-spc-ir"),
    ("I", "more-spc-i"),
    ("P", "more-spc-p"),
    ("NP", "more-spc-np"),
    ("C", "more-spc-c"),
    ("U", "more-spc-u"),
    ("CPCHART", "more-spc-capability"),
];
pub const XR: usize = 0;
pub const XS: usize = 1;
pub const IR: usize = 2;
pub const I: usize = 3;
pub const P: usize = 4;
pub const NP: usize = 5;
pub const C: usize = 6;
pub const U: usize = 7;
pub const CAPABILITY: usize = 8;

/// How the data of a chart are laid out, as a list of choices per chart.
const VARIABLE_LAYOUTS: [(&str, &str); 2] = [
    ("", "more-spc-layout-units"),
    ("", "more-spc-layout-subgroups"),
];
const CAPABILITY_LAYOUTS: [(&str, &str); 3] = [
    ("", "more-spc-layout-units"),
    ("", "more-spc-layout-subgroups"),
    ("", "more-spc-layout-single"),
];
const ATTRIBUTE_LAYOUTS: [(&str, &str); 2] = [
    ("", "more-spc-layout-units"),
    ("", "more-spc-layout-counts"),
];
const SINGLE_LAYOUT: [(&str, &str); 1] = [("", "more-spc-layout-single")];

/// What a chart's data look like once the layout is chosen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    /// A variable and the variable that gathers the cases into subgroups.
    Units,
    /// One variable per unit of a subgroup, a case being a subgroup.
    Subgroups,
    /// One value per case.
    Single,
    /// A count and a size per case.
    Counts,
}

/// The rules of /RULES, with what each one finds.
pub const SPCHART_RULES: [(&str, &str); 11] = [
    ("UCL", "more-spc-rule-ucl"),
    ("R2UPPER", "more-spc-rule-r2upper"),
    ("R4UPPER", "more-spc-rule-r4upper"),
    ("R8UPPER", "more-spc-rule-r8upper"),
    ("R8LOWER", "more-spc-rule-r8lower"),
    ("R4LOWER", "more-spc-rule-r4lower"),
    ("R2LOWER", "more-spc-rule-r2lower"),
    ("LCL", "more-spc-rule-lcl"),
    ("TRUP", "more-spc-rule-trup"),
    ("TRDOWN", "more-spc-rule-trdown"),
    ("ALTERNATING", "more-spc-rule-alternating"),
];

/// The capability and performance indices and the summary values of /STATISTICS.
pub const SPCHART_STATISTICS: [(&str, &str); 17] = [
    ("CP", "Cp"),
    ("CPL", "more-spc-cpl"),
    ("CPU", "more-spc-cpu"),
    ("CPK", "Cpk"),
    ("CR", "more-spc-cr"),
    ("CPM", "more-spc-cpm"),
    ("PP", "Pp"),
    ("PPL", "more-spc-ppl"),
    ("PPU", "more-spc-ppu"),
    ("PPK", "Ppk"),
    ("PR", "more-spc-pr"),
    ("PPM", "more-spc-ppm"),
    ("N", "more-spc-n"),
    ("MEAN", "more-graph-fn-mean"),
    ("STDDEV", "more-graph-fn-stddev"),
    ("CAPSIGMA", "more-spc-capsigma"),
    ("AZOUT", "more-spc-azout"),
];

/// The estimators of the capability sigma; the first is the chart's own.
pub const SPCHART_CAPSIGMAS: [(&str, &str); 5] = [
    ("", "more-spc-chart-own"),
    ("RBAR", "more-spc-rbar"),
    ("SBAR", "more-spc-sbar"),
    ("MRBAR", "more-spc-mrbar"),
    ("WITHIN", "more-spc-within"),
];

pub const SPCHART_NORMALS: [(&str, &str); 4] = [
    ("CAPABILITY", "more-spc-capsigma"),
    ("PERFORMANCE", "more-spc-performance"),
    ("BOTH", "more-spc-both"),
    ("NONE", "more-spc-none-curve"),
];

pub const SPCHART_REFERENCES: [(&str, &str); 4] = [
    ("", "more-spc-ref-limits-target"),
    ("SL SIGMAS", "more-spc-ref-limits-sigmas"),
    ("SIGMAS", "more-spc-ref-sigmas"),
    ("NONE", "more-spc-ref-none"),
];

/// SPCHART: a control chart of a process, or its capability chart.
#[derive(Clone, PartialEq, Debug)]
pub struct ControlCharts {
    /// Index into `SPCHART_CHARTS`, and into the layouts of that chart.
    pub chart: usize,
    pub layout: usize,
    /// The process variable (the status variable of p and np, the defects of c and u).
    pub process: String,
    /// The variable that gathers cases into subgroups.
    pub group: String,
    /// The variables of a subgroup, one per unit.
    pub variables: Vec<String>,
    /// Names the points instead of numbering them by case.
    pub label: String,
    pub count: String,
    /// The size of a subgroup: a variable or one whole number.
    pub size_variable: bool,
    pub size: String,
    pub size_name: String,
    /// The value of the status variable that is nonconforming (true) or conforming (false).
    pub nonconforming: bool,
    pub status_value: String,
    pub xbar_only: bool,
    pub sigmas: String,
    pub minsample: String,
    pub span: String,
    pub rules: [bool; 11],
    /// Names the points in the table of broken rules.
    pub id: String,
    pub statistics: [bool; 17],
    /// Index into `SPCHART_CAPSIGMAS`.
    pub capsigma: usize,
    pub lsl: String,
    pub usl: String,
    pub target: String,
    pub report: bool,
    pub include: bool,
    /// Indices into `SPCHART_NORMALS` and `SPCHART_REFERENCES`.
    pub normal: usize,
    pub reference: usize,
    pub title: String,
    pub subtitle: String,
    pub footnote: String,
}

impl Default for ControlCharts {
    fn default() -> Self {
        Self {
            chart: XR,
            layout: 0,
            process: String::new(),
            group: String::new(),
            variables: Vec::new(),
            label: String::new(),
            count: String::new(),
            size_variable: true,
            size: String::new(),
            size_name: String::new(),
            nonconforming: true,
            status_value: String::new(),
            xbar_only: false,
            sigmas: "3".into(),
            minsample: "2".into(),
            span: "2".into(),
            rules: [false; 11],
            id: String::new(),
            statistics: [false; 17],
            capsigma: 0,
            lsl: String::new(),
            usl: String::new(),
            target: String::new(),
            report: false,
            include: false,
            normal: 0,
            reference: 0,
            title: String::new(),
            subtitle: String::new(),
            footnote: String::new(),
        }
    }
}

/// The statistics that need both limits, and the one-sided ones that need either.
const ONE_LIMIT: [&str; 2] = ["CPK", "PPK"];
const NO_LIMIT: [&str; 6] = ["N", "MEAN", "STDDEV", "CAPSIGMA", "LSL", "USL"];

impl ControlCharts {
    pub fn layouts(&self) -> &'static [(&'static str, &'static str)] {
        match self.chart {
            XR | XS => &VARIABLE_LAYOUTS,
            IR | I => &SINGLE_LAYOUT,
            CAPABILITY => &CAPABILITY_LAYOUTS,
            _ => &ATTRIBUTE_LAYOUTS,
        }
    }

    pub fn shape(&self) -> Shape {
        let layout = self.layout.min(self.layouts().len() - 1);
        match (self.chart, layout) {
            (IR | I, _) | (CAPABILITY, 2) => Shape::Single,
            (CAPABILITY | XR | XS, 1) => Shape::Subgroups,
            (P..=U, 1) => Shape::Counts,
            _ => Shape::Units,
        }
    }

    /// The statuses of p and np are told apart by a value.
    pub fn status(&self) -> bool {
        matches!(self.chart, P | NP) && self.shape() == Shape::Units
    }

    /// Whether points can be named by a variable: not in the capability chart.
    pub fn labelled(&self) -> bool {
        match self.shape() {
            Shape::Units => false,
            Shape::Subgroups | Shape::Single => self.chart != CAPABILITY,
            Shape::Counts => true,
        }
    }

    /// The charts of values have limits, statistics and a capability sigma.
    pub fn of_values(&self) -> bool {
        matches!(self.chart, XR | XS | IR | I | CAPABILITY)
    }

    /// The control charts check rules and draw limits at some number of sigmas.
    pub fn controls(&self) -> bool {
        self.chart != CAPABILITY
    }

    /// The indices into `SPCHART_CAPSIGMAS` that fit the data.
    pub fn capsigmas(&self) -> Vec<usize> {
        match self.shape() {
            Shape::Single => vec![0, 3],
            _ => vec![0, 1, 2, 4],
        }
    }

    pub fn syntax(&self, data: &Dataset) -> Result<String, String> {
        let chart = self.chart;
        let key = SPCHART_CHARTS[chart].0;
        let shape = self.shape();
        let need = |slot: &str, what: &str| match slot.trim() {
            "" => Err(t_args("more-graph-set", &[("what", what.into())])),
            name => Ok(name.to_string()),
        };
        let mut measured: Vec<String> = Vec::new();
        let mut spec = match shape {
            Shape::Units => {
                let what = match chart {
                    P | NP => t("more-spc-what-status"),
                    C | U => t("more-spc-what-defects"),
                    _ => t("more-spc-what-process"),
                };
                let process = need(&self.process, what)?;
                // the status of p and np may be a string
                if !matches!(chart, P | NP) {
                    measured.push(process.clone());
                }
                format!(
                    "{process} BY {}",
                    need(&self.group, t("more-spc-what-subgroup"))?
                )
            }
            Shape::Subgroups => {
                if self.variables.len() < 2 {
                    return Err(t("more-spc-two-variables").into());
                }
                measured.extend(self.variables.iter().cloned());
                self.variables.join(" ")
            }
            Shape::Single => {
                let process = need(&self.process, t("more-spc-what-process"))?;
                measured.push(process.clone());
                process
            }
            Shape::Counts => {
                let count = need(&self.count, t("more-spc-what-count"))?;
                measured.push(count.clone());
                let size = match self.size_variable {
                    true => {
                        let name = need(&self.size_name, t("more-spc-what-size-variable"))?;
                        measured.push(name.clone());
                        name
                    }
                    false => whole(&self.size, 1, t("more-spc-what-size"))?
                        .ok_or(t("more-spc-give-size"))?
                        .to_string(),
                };
                format!("COUNT({count}) N({size})")
            }
        };
        numeric(data, &measured)?;
        if self.labelled() && !self.label.trim().is_empty() {
            spec.push_str(&format!(" BY {}", self.label.trim()));
        }
        if self.xbar_only && matches!(chart, XR | XS) {
            spec.push_str(" (XBARONLY)");
        }
        let mut text = format!("SPCHART /{key}={spec}");
        if self.status() {
            let status = self.process.trim();
            let string = data.variable(status).is_ok_and(|v| v.is_string());
            let given = match string {
                true => self.status_value.trim_end(),
                false => self.status_value.trim(),
            };
            if given.is_empty() {
                return Err(t("more-spc-give-status").into());
            }
            let word = if self.nonconforming {
                "NONCONFORM"
            } else {
                "CONFORM"
            };
            text.push_str(&format!("\n  /{word}={}", value(given, string)?));
        }
        if self.controls() {
            let sigmas = parse(&self.sigmas, t("more-spc-what-sigmas"))?;
            if !(sigmas > 1.0 && sigmas <= 10.0) {
                return Err(t("more-spc-sigmas-range").into());
            }
            if sigmas != 3.0 {
                text.push_str(&format!("\n  /SIGMAS={}", number(sigmas)));
            }
            let chosen: Vec<&str> = SPCHART_RULES
                .iter()
                .zip(self.rules)
                .filter(|(_, on)| *on)
                .map(|((k, _), _)| *k)
                .collect();
            if chosen.len() == SPCHART_RULES.len() {
                text.push_str("\n  /RULES=ALL");
            } else if !chosen.is_empty() {
                text.push_str(&format!("\n  /RULES={}", chosen.join(" ")));
            }
            if !chosen.is_empty() && !self.id.trim().is_empty() {
                text.push_str(&format!("\n  /ID={}", self.id.trim()));
            }
        }
        if matches!(shape, Shape::Subgroups | Shape::Units) && self.of_values() {
            let least = whole(&self.minsample, 2, t("more-spc-what-minsample"))?.unwrap_or(2);
            if least > 100 {
                return Err(t("more-spc-minsample-max").into());
            }
            if least != 2 {
                text.push_str(&format!("\n  /MINSAMPLE={least}"));
            }
        }
        if shape == Shape::Single {
            let span = whole(&self.span, 2, t("more-spc-what-span"))?.unwrap_or(2);
            if span > 100 {
                return Err(t("more-spc-span-max").into());
            }
            if span != 2 {
                text.push_str(&format!("\n  /SPAN={span}"));
            }
        }
        if self.of_values() {
            text.push_str(&self.capability_syntax(chart)?);
        }
        text.push_str(&self.missing_syntax());
        self.finish(text)
    }

    /// /MISSING when it differs from the default: REPORT keeps subgroups of missing labels, and
    /// INCLUDE counts user-missing values.
    fn missing_syntax(&self) -> String {
        let mut words = Vec::new();
        if self.report {
            words.push("REPORT");
        }
        if self.include {
            words.push("INCLUDE");
        }
        match words.is_empty() {
            true => String::new(),
            false => format!("\n  /MISSING={}", words.join(" ")),
        }
    }

    /// The limits, the statistics, the capability sigma and the options of the capability chart.
    fn capability_syntax(&self, chart: usize) -> Result<String, String> {
        let mut text = String::new();
        let limit = |slot: &str, what: &str| match slot.trim() {
            "" => Ok(None),
            t => parse(t, what).map(Some),
        };
        let (lsl, usl, target) = (
            limit(&self.lsl, t("more-spc-what-lsl"))?,
            limit(&self.usl, t("more-spc-what-usl"))?,
            limit(&self.target, t("more-spc-what-target"))?,
        );
        if chart == CAPABILITY && (lsl.is_none() || usl.is_none()) {
            return Err(t("more-spc-capability-limits").into());
        }
        if let (Some(l), Some(u)) = (lsl, usl)
            && l >= u
        {
            return Err(t("more-spc-lower-below-upper").into());
        }
        let both = lsl.is_some() && usl.is_some();
        for ((k, label), on) in SPCHART_STATISTICS.iter().zip(self.statistics) {
            if !on {
                continue;
            }
            let fits = if NO_LIMIT.contains(k) {
                true
            } else if ONE_LIMIT.contains(k) {
                lsl.is_some() || usl.is_some()
            } else {
                both
            };
            if !fits {
                return Err(t_args(
                    "more-spc-needs-limits",
                    &[("label", t(label).into())],
                ));
            }
            if matches!(*k, "CPM" | "PPM") {
                match (target, lsl, usl) {
                    (None, ..) => {
                        return Err(t_args(
                            "more-spc-needs-target",
                            &[("label", t(label).into())],
                        ));
                    }
                    (Some(goal), Some(l), Some(u)) if goal < l || goal > u => {
                        return Err(t("more-spc-target-between").into());
                    }
                    _ => {}
                }
            }
        }
        if let Some(l) = lsl {
            text.push_str(&format!("\n  /LSL={}", number(l)));
        }
        if let Some(u) = usl {
            text.push_str(&format!("\n  /USL={}", number(u)));
        }
        if let Some(t) = target {
            text.push_str(&format!("\n  /TARGET={}", number(t)));
        }
        let chosen: Vec<&str> = SPCHART_STATISTICS
            .iter()
            .zip(self.statistics)
            .filter(|(_, on)| *on)
            .map(|((k, _), _)| *k)
            .collect();
        if !chosen.is_empty() {
            text.push_str(&format!("\n  /STATISTICS={}", chosen.join(" ")));
        }
        if self.capsigmas().contains(&self.capsigma) && self.capsigma > 0 {
            text.push_str(&format!(
                "\n  /CAPSIGMA={}",
                SPCHART_CAPSIGMAS[self.capsigma].0
            ));
        }
        if chart == CAPABILITY {
            if self.normal > 0 {
                text.push_str(&format!("\n  /NORMAL={}", SPCHART_NORMALS[self.normal].0));
            }
            if self.reference > 0 {
                text.push_str(&format!(
                    "\n  /REFERENCE={}",
                    SPCHART_REFERENCES[self.reference].0
                ));
            }
        }
        Ok(text)
    }

    /// The titles, then the final stop.
    fn finish(&self, mut text: String) -> Result<String, String> {
        for (keyword, slot, what) in [
            ("TITLE", &self.title, t("more-graph-what-title")),
            ("SUBTITLE", &self.subtitle, t("more-graph-what-subtitle")),
            ("FOOTNOTE", &self.footnote, t("more-graph-what-footnote")),
        ] {
            if let Some(quoted) = line(slot, what)? {
                text.push_str(&format!("\n  /{keyword}={quoted}"));
            }
        }
        text.push('.');
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::testing::{open, v};

    fn data() -> Dataset {
        open("survey_basic.sav").dataset().unwrap().clone()
    }

    fn xr() -> ControlCharts {
        ControlCharts {
            process: "age".into(),
            group: "region".into(),
            ..Default::default()
        }
    }

    #[test]
    fn variable_charts_write_their_data_options_and_limits() {
        let data = data();
        assert_eq!(xr().syntax(&data).unwrap(), "SPCHART /XR=age BY region.");
        let d = ControlCharts {
            chart: XS,
            xbar_only: true,
            sigmas: "2.5".into(),
            minsample: "3".into(),
            rules: [true; 11],
            id: "resp_id".into(),
            statistics: {
                let mut s = [false; 17];
                s[0] = true;
                s[3] = true;
                s[13] = true;
                s
            },
            capsigma: 4,
            lsl: "10".into(),
            usl: "90".into(),
            target: "50".into(),
            report: true,
            include: true,
            title: "Ages".into(),
            ..xr()
        };
        assert_eq!(
            d.syntax(&data).unwrap(),
            "SPCHART /XS=age BY region (XBARONLY)\n  /SIGMAS=2.5\n  /RULES=ALL\n  /ID=resp_id\n  \
             /MINSAMPLE=3\n  /LSL=10\n  /USL=90\n  /TARGET=50\n  /STATISTICS=CP CPK MEAN\n  \
             /CAPSIGMA=WITHIN\n  /MISSING=REPORT INCLUDE\n  /TITLE='Ages'."
        );
        let subgroups = ControlCharts {
            layout: 1,
            variables: v(&["q1_satisfaction", "q2_recommend"]),
            label: "resp_id".into(),
            rules: {
                let mut r = [false; 11];
                r[0] = true;
                r[7] = true;
                r
            },
            ..Default::default()
        };
        assert_eq!(
            subgroups.syntax(&data).unwrap(),
            "SPCHART /XR=q1_satisfaction q2_recommend BY resp_id\n  /RULES=UCL LCL."
        );
    }

    #[test]
    fn individuals_and_attribute_charts_write_what_they_need() {
        let data = data();
        let single = ControlCharts {
            chart: IR,
            process: "age".into(),
            span: "3".into(),
            capsigma: 3,
            ..Default::default()
        };
        assert_eq!(
            single.syntax(&data).unwrap(),
            "SPCHART /IR=age\n  /SPAN=3\n  /CAPSIGMA=MRBAR."
        );
        let p = ControlCharts {
            chart: P,
            process: "q5_1".into(),
            group: "region".into(),
            status_value: "0".into(),
            ..Default::default()
        };
        assert_eq!(
            p.syntax(&data).unwrap(),
            "SPCHART /P=q5_1 BY region\n  /NONCONFORM=0."
        );
        assert!(
            ControlCharts {
                status_value: String::new(),
                ..p.clone()
            }
            .syntax(&data)
            .is_err()
        );
        let counts = ControlCharts {
            chart: NP,
            layout: 1,
            count: "q1_satisfaction".into(),
            size_variable: false,
            size: "5".into(),
            label: "resp_id".into(),
            ..Default::default()
        };
        assert_eq!(
            counts.syntax(&data).unwrap(),
            "SPCHART /NP=COUNT(q1_satisfaction) N(5) BY resp_id."
        );
    }

    #[test]
    fn the_capability_chart_needs_limits_and_checks_its_statistics() {
        let data = data();
        let cap = ControlCharts {
            chart: CAPABILITY,
            process: "age".into(),
            layout: 2,
            ..Default::default()
        };
        assert!(
            cap.syntax(&data)
                .unwrap_err()
                .contains("both specification")
        );
        let d = ControlCharts {
            lsl: "10".into(),
            usl: "90".into(),
            normal: 2,
            reference: 1,
            ..cap.clone()
        };
        assert_eq!(
            d.syntax(&data).unwrap(),
            "SPCHART /CPCHART=age\n  /LSL=10\n  /USL=90\n  /NORMAL=BOTH\n  /REFERENCE=SL SIGMAS."
        );
        let mut statistics = [false; 17];
        statistics[5] = true;
        let cpm = ControlCharts {
            statistics,
            ..d.clone()
        };
        assert!(cpm.syntax(&data).unwrap_err().contains("needs a target"));
        let backwards = ControlCharts {
            lsl: "95".into(),
            ..d
        };
        assert!(backwards.syntax(&data).is_err());
    }
}
