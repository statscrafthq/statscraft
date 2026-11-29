//! The Naive Bayes (NAIVEBAYES) dialog. Options left as they are add nothing to the syntax, so
//! the command runs with its own defaults.

use crate::dialogs::whole;
use crate::i18n::{t, t_args};
use crate::stats_dialogs::{numeric, percent};
use crate::syntax_text::quote;
use statscraft_data::{Dataset, is_valid_name};

/// How the predictors are chosen.
pub const NB_SELECTION: [&str; 4] = [
    "more-nb-select-auto",
    "more-nb-select-up-to",
    "more-nb-select-exactly",
    "more-nb-select-all",
];

/// What picks the best of the subsets passed; the first is the command's own rule.
pub const NB_BEST: [&str; 3] = [
    "more-nb-best-command",
    "more-nb-best-bic",
    "more-nb-best-test",
];

pub const NB_PARTITIONS: [&str; 3] = [
    "more-nb-train-all",
    "more-nb-train-random",
    "more-nb-train-variable",
];

pub const NB_PRINT: [(&str, &str); 5] = [
    ("CPS", "more-case-processing-summary"),
    ("EXCLUDED", "more-nb-excluded"),
    ("SUMMARY", "more-nb-selection-summary"),
    ("SELECTED", "more-nb-selected"),
    ("CLASSIFICATION", "more-nb-classification"),
];

#[derive(Clone, PartialEq, Debug)]
pub struct NaiveBayes {
    pub target: String,
    pub factors: Vec<String>,
    pub covariates: Vec<String>,
    /// Index into `NB_SELECTION`.
    pub selection: usize,
    /// The largest or exact number of predictors.
    pub size: String,
    /// Index into `NB_BEST`.
    pub best: usize,
    /// Intervals for a scale predictor; empty: 10.
    pub bins: String,
    /// Index into `NB_PARTITIONS`.
    pub partition: usize,
    pub percent: String,
    pub partition_variable: String,
    pub include_missing: bool,
    pub print: [bool; 5],
    pub save_value: bool,
    pub value_name: String,
    pub save_probability: bool,
    pub probability_root: String,
    /// How many categories get a probability variable; empty: the command's own.
    pub probability_count: String,
    pub model_file: String,
}

impl Default for NaiveBayes {
    fn default() -> Self {
        Self {
            target: String::new(),
            factors: Vec::new(),
            covariates: Vec::new(),
            selection: 0,
            size: String::new(),
            best: 0,
            bins: String::new(),
            partition: 0,
            percent: "70".into(),
            partition_variable: String::new(),
            include_missing: false,
            print: [true; 5],
            save_value: false,
            value_name: String::new(),
            save_probability: false,
            probability_root: String::new(),
            probability_count: String::new(),
            model_file: String::new(),
        }
    }
}

/// A name for a new variable, or None for an empty field.
fn new_variable(text: &str, what: &str) -> Result<Option<String>, String> {
    let t = text.trim();
    match (t.is_empty(), is_valid_name(t)) {
        (true, _) => Ok(None),
        (false, true) => Ok(Some(t.to_string())),
        _ => Err(t_args("more-not-valid-name", &[("what", what.into())])),
    }
}

impl NaiveBayes {
    pub fn syntax(&self, data: &Dataset) -> Result<String, String> {
        let target = self.target.trim();
        if target.is_empty() {
            return Err(t("more-nb-choose-target").into());
        }
        numeric(data, &self.covariates)?;
        let mut text = format!("NAIVEBAYES {target}");
        if !self.factors.is_empty() {
            text.push_str(&format!(" BY {}", self.factors.join(" ")));
        }
        if !self.covariates.is_empty() {
            text.push_str(&format!(" WITH {}", self.covariates.join(" ")));
        }
        match self.partition {
            1 => {
                let p = percent(&self.percent).map_err(|_| t("more-nb-percent-range"))?;
                text.push_str(&format!("\n  /TRAININGSAMPLE PERCENT={p}"));
            }
            2 => {
                let v = self.partition_variable.trim();
                if v.is_empty() {
                    return Err(t("more-nb-choose-partition").into());
                }
                numeric(data, [&self.partition_variable])?;
                text.push_str(&format!("\n  /TRAININGSAMPLE VARIABLE={v}"));
            }
            _ => {}
        }
        let best = match self.best {
            1 => " (BESTSUBSET=PSEUDOBIC)",
            // the best subset only applies when the number of predictors is chosen
            2 if self.partition == 0 && self.selection < 2 => {
                return Err(t("more-nb-need-partition").into());
            }
            2 => " (BESTSUBSET=TESTDATA)",
            _ => "",
        };
        let size = whole(&self.size, 1, t("more-nb-what-number"))?;
        match (self.selection, size) {
            (1 | 2, None) => return Err(t("more-nb-give-number").into()),
            (1, Some(n)) => text.push_str(&format!("\n  /SUBSET MAXSIZE={n}{best}")),
            (2, Some(n)) => text.push_str(&format!("\n  /SUBSET EXACTSIZE={n}")),
            (3, _) => text.push_str("\n  /SUBSET NOSELECTION"),
            _ if !best.is_empty() => text.push_str(&format!("\n  /SUBSET MAXSIZE=AUTO{best}")),
            _ => {}
        }
        if let Some(bins) = whole(&self.bins, 2, t("more-nb-what-intervals"))? {
            text.push_str(&format!("\n  /CRITERIA BINS={bins}"));
        }
        if self.include_missing {
            text.push_str("\n  /MISSING USERMISSING=INCLUDE");
        }
        // the keywords named replace the defaults, which are all five on
        if self.print != [true; 5] {
            let named: Vec<&str> = NB_PRINT
                .iter()
                .zip(self.print)
                .filter_map(|((k, _), on)| on.then_some(*k))
                .collect();
            match named.is_empty() {
                true => text.push_str("\n  /PRINT NONE"),
                false => text.push_str(&format!("\n  /PRINT {}", named.join(" "))),
            }
        }
        let mut saves = Vec::new();
        if self.save_value {
            saves.push(
                match new_variable(&self.value_name, t("more-nb-what-value-name"))? {
                    Some(n) => format!("PREDVAL({n})"),
                    None => "PREDVAL".into(),
                },
            );
        }
        if self.save_probability {
            let root = new_variable(&self.probability_root, t("more-nb-what-root"))?;
            let count = whole(&self.probability_count, 1, t("more-nb-what-probabilities"))?;
            saves.push(match (root, count) {
                (None, None) => "PREDPROB".into(),
                (Some(root), None) => format!("PREDPROB({root})"),
                (Some(root), Some(n)) => format!("PREDPROB({root}:{n})"),
                (None, Some(_)) => {
                    return Err(t("more-nb-give-root").into());
                }
            });
        }
        if !saves.is_empty() {
            text.push_str(&format!("\n  /SAVE {}", saves.join(" ")));
        }
        let file = self.model_file.trim();
        if !file.is_empty() {
            text.push_str(&format!("\n  /OUTFILE MODEL={}", quote(file)));
        }
        text.push('.');
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::testing::v;

    fn base() -> NaiveBayes {
        NaiveBayes {
            target: "churn".into(),
            factors: v(&["region", "plan"]),
            covariates: v(&["tenure"]),
            ..Default::default()
        }
    }

    #[test]
    fn defaults_add_nothing() {
        assert_eq!(
            base().syntax(&Dataset::new(0)).unwrap(),
            "NAIVEBAYES churn BY region plan WITH tenure."
        );
    }

    #[test]
    fn every_option_is_written() {
        let d = NaiveBayes {
            selection: 1,
            size: "3".into(),
            best: 2,
            bins: "5".into(),
            partition: 1,
            percent: "70".into(),
            include_missing: true,
            print: [true, false, true, false, false],
            save_value: true,
            save_probability: true,
            probability_root: "prob".into(),
            probability_count: "2".into(),
            model_file: "nb.json".into(),
            ..base()
        };
        assert_eq!(
            d.syntax(&Dataset::new(0)).unwrap(),
            "NAIVEBAYES churn BY region plan WITH tenure\n  /TRAININGSAMPLE PERCENT=70\n  \
             /SUBSET MAXSIZE=3 (BESTSUBSET=TESTDATA)\n  /CRITERIA BINS=5\n  \
             /MISSING USERMISSING=INCLUDE\n  /PRINT CPS SUMMARY\n  \
             /SAVE PREDVAL PREDPROB(prob:2)\n  /OUTFILE MODEL='nb.json'."
        );
    }

    #[test]
    fn mistakes_are_named() {
        let data = Dataset::new(0);
        let err = |change: &dyn Fn(&mut NaiveBayes)| {
            let mut d = base();
            change(&mut d);
            d.syntax(&data).unwrap_err()
        };
        assert_eq!(err(&|d| d.target.clear()), "choose the target variable");
        assert_eq!(err(&|d| d.selection = 2), "give the number of predictors");
        assert_eq!(
            err(&|d| d.best = 2),
            "the test cases come from a training partition; choose one"
        );
        assert!(err(&|d| d.bins = "1".into()).contains("at least 2"));
        assert!(
            err(&|d| {
                d.partition = 1;
                d.percent = "100".into();
            })
            .contains("above 0")
        );
    }

    /// Option tables hold catalog keys that `t()` reads at drawing time, which the catalog test
    /// of i18n.rs does not see: every "more-..." string in the source must be an English key.
    #[test]
    fn every_more_key_in_the_source_is_in_the_catalog() {
        // the shared messages and the parts of the dialogs
        let catalog = [
            include_str!("../i18n/en/dialogs-more.ftl"),
            include_str!("../i18n/en/dialogs-more-ts.ftl"),
            include_str!("../i18n/en/dialogs-more-mds.ftl"),
            include_str!("../i18n/en/dialogs-more-graph.ftl"),
            include_str!("../i18n/en/dialogs-more-mining.ftl"),
            include_str!("../i18n/en/dialogs-more-conj.ftl"),
        ];
        let keys: std::collections::HashSet<&str> = catalog
            .iter()
            .flat_map(|part| part.lines())
            .filter_map(|l| l.split_once(" =").map(|(k, _)| k))
            .collect();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = 0;
        let mut files = vec![];
        let mut dirs = vec![dir];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    files.push(path);
                }
            }
        }
        for path in files {
            let source = std::fs::read_to_string(&path).unwrap();
            for (at, _) in source.match_indices("\"more-") {
                let rest = &source[at + 1..];
                let key = &rest[..rest.find('"').unwrap()];
                let is_key = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
                // not the pattern of this test itself
                if key != "more-" && key.chars().all(is_key) {
                    found += 1;
                    assert!(keys.contains(key), "{}: {key}", path.display());
                }
            }
        }
        assert!(found > 20, "only {found} keys found");
    }
}
