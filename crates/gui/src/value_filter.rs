//! The column filter of the Data View: the distinct values of a variable with their counts, a
//! search box and a check box for each, and the filter syntax the checked ones become.

use crate::edits;
use crate::grid_menu::short;
use crate::i18n::t;
use crate::syntax_text::{number, quote};
use statscraft_data::{Dataset, Values};
use statscraft_engine::Currencies;
use std::collections::HashMap;

/// More distinct values than this are not listed: a list that long is searched, not read, and
/// the values of a variable like that are better filtered by a condition.
pub const MOST_VALUES: usize = 2_000;

/// One value of the variable.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// What the list shows: the value, with its label when it has one.
    pub shown: String,
    pub count: usize,
    pub checked: bool,
    /// The value as syntax: a number, or a quoted text.
    literal: String,
}

/// The dialog: the values of one variable and which of them the filter keeps.
#[derive(Clone, Debug, PartialEq)]
pub struct ValueFilter {
    pub variable: String,
    string: bool,
    /// The numeric variable has user-missing values, which ANY only sees through VALUE.
    user_missing: bool,
    pub search: String,
    pub rows: Vec<Row>,
    /// The system-missing values, when the variable has any.
    pub missing: Option<Row>,
    /// The variable has more distinct values than the list holds.
    pub too_many: bool,
}

impl ValueFilter {
    /// The values of the variable at `column`, all checked, in order: numbers by value, text
    /// alphabetically.
    pub fn of(data: &Dataset, column: usize, currencies: &Currencies, comma: bool) -> Self {
        let variable = data.variable_at(column);
        let mut filter = ValueFilter {
            variable: variable.name().to_string(),
            string: variable.is_string(),
            user_missing: false,
            search: String::new(),
            rows: Vec::new(),
            missing: None,
            too_many: false,
        };
        // (count, first case) by value
        let mut found: HashMap<u64, (usize, usize)> = HashMap::new();
        let mut texts: HashMap<&str, (usize, usize)> = HashMap::new();
        let mut sysmis = (0, 0);
        match variable.values() {
            Values::Numeric(values) => {
                for (case, v) in values.iter().enumerate() {
                    match v {
                        None => {
                            sysmis.1 = if sysmis.0 == 0 { case } else { sysmis.1 };
                            sysmis.0 += 1;
                        }
                        Some(v) => {
                            filter.user_missing |= variable.is_user_missing(v);
                            // -0.0 and 0.0 are one value
                            let key = (v + 0.0).to_bits();
                            found.entry(key).or_insert((0, case)).0 += 1;
                            if found.len() > MOST_VALUES {
                                filter.too_many = true;
                                return filter;
                            }
                        }
                    }
                }
            }
            Values::String(values) => {
                for (case, text) in values.iter().enumerate() {
                    texts.entry(text).or_insert((0, case)).0 += 1;
                    if texts.len() > MOST_VALUES {
                        filter.too_many = true;
                        return filter;
                    }
                }
            }
        }
        let shown = |case: usize| {
            let plain = edits::cell_text(&variable, case, false, currencies, comma);
            let label = edits::cell_text(&variable, case, true, currencies, comma);
            let plain = if plain.is_empty() {
                t("data-values-blank").to_string()
            } else {
                plain
            };
            match label != plain && !label.is_empty() {
                true => format!("{plain} ({label})"),
                false => plain,
            }
        };
        let row = |case: usize, count: usize, literal: String| Row {
            shown: shown(case),
            count,
            checked: true,
            literal,
        };
        if filter.string {
            let mut texts: Vec<_> = texts.into_iter().collect();
            texts.sort_by(|a, b| {
                a.0.to_lowercase()
                    .cmp(&b.0.to_lowercase())
                    .then(a.0.cmp(b.0))
            });
            filter.rows = (texts.into_iter())
                .map(|(text, (count, case))| row(case, count, quote(text)))
                .collect();
        } else {
            let mut found: Vec<_> = found.into_iter().collect();
            found.sort_by(|a, b| f64::from_bits(a.0).total_cmp(&f64::from_bits(b.0)));
            filter.rows = (found.into_iter())
                .map(|(bits, (count, case))| row(case, count, number(f64::from_bits(bits))))
                .collect();
        }
        if sysmis.0 > 0 {
            filter.missing = Some(Row {
                shown: t("data-values-missing").to_string(),
                count: sysmis.0,
                checked: true,
                literal: String::new(),
            });
        }
        filter
    }

    /// The search text, trimmed and in lower case.
    fn needle(&self) -> String {
        self.search.trim().to_lowercase()
    }

    /// Whether the search shows the row: its text holds the search text, in any case.
    pub fn matches(&self, row: &Row) -> bool {
        shows(&self.needle(), row)
    }

    /// Checks or unchecks every value the search shows (the missing one too, when it shows).
    pub fn set_shown(&mut self, checked: bool) {
        let needle = self.needle();
        for row in self.rows.iter_mut().chain(self.missing.as_mut()) {
            if shows(&needle, row) {
                row.checked = checked;
            }
        }
    }

    /// The condition that a case holds one of the checked values.
    pub fn condition(&self) -> Result<String, String> {
        if self.too_many {
            return Err(crate::i18n::t_args(
                "data-values-too-many",
                &[("count", MOST_VALUES.into())],
            ));
        }
        let checked: Vec<&Row> = self.rows.iter().filter(|r| r.checked).collect();
        let missing = self.missing.as_ref().is_some_and(|m| m.checked);
        let all =
            checked.len() == self.rows.len() && self.missing.as_ref().is_none_or(|m| m.checked);
        if checked.is_empty() && !missing {
            return Err(t("data-values-none").into());
        }
        if all {
            return Err(t("data-values-all").into());
        }
        let name = &self.variable;
        let mut parts = Vec::new();
        if !checked.is_empty() {
            let list: Vec<&str> = checked.iter().map(|r| r.literal.as_str()).collect();
            // a comparison with a user-missing value is missing, so VALUE reads the stored one
            let subject = match self.user_missing {
                true => format!("VALUE({name})"),
                false => name.clone(),
            };
            parts.push(match list[..] {
                [one] => format!("{subject} = {one}"),
                _ => format!("ANY({subject}, {})", list.join(", ")),
            });
        }
        if missing {
            parts.push(format!("SYSMIS({name})"));
        }
        Ok(parts.join(" OR "))
    }

    /// The syntax that keeps the cases with a checked value: a filter variable, as the cell
    /// menu makes, so no case is deleted. `name` is the filter variable.
    pub fn syntax(&self, name: &str) -> Result<String, String> {
        let condition = self.condition()?;
        let label = format!("{} in {}", self.variable, self.listed());
        Ok(format!(
            "COMPUTE {name} = ({condition}).\nVARIABLE LABELS {name} {}.\nFILTER BY {name}.",
            quote(&short(&label, 120))
        ))
    }

    /// The checked values, as the label of the filter variable says them.
    fn listed(&self) -> String {
        let mut shown: Vec<&str> = (self.rows.iter())
            .filter(|r| r.checked)
            .map(|r| r.shown.as_str())
            .collect();
        if self.missing.as_ref().is_some_and(|m| m.checked) {
            shown.push("missing");
        }
        format!("({})", shown.join(", "))
    }
}

fn shows(needle: &str, row: &Row) -> bool {
    needle.is_empty() || row.shown.to_lowercase().contains(needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::testing::{open, run_in};
    use statscraft_engine::session::Session;

    fn filter(session: &Session, name: &str) -> ValueFilter {
        let data = session.dataset().unwrap();
        let column = data.variable_index(name).unwrap();
        ValueFilter::of(data, column, &Currencies::default(), false)
    }

    /// Runs the filter's syntax and returns, per case, whether the filter keeps it.
    fn kept(session: &mut Session, filter: &ValueFilter) -> Vec<bool> {
        let syntax = filter.syntax("filter_$").unwrap();
        run_in(session, &syntax);
        let data = session.dataset().unwrap();
        assert_eq!(data.filter_variable(), Some("filter_$"));
        let values = data.variable("filter_$").unwrap().numeric().unwrap();
        values.iter().map(|v| v == Some(1.0)).collect()
    }

    /// The number each case has in `name`: None for system-missing.
    fn numbers(session: &Session, name: &str) -> Vec<Option<f64>> {
        let data = session.dataset().unwrap();
        data.variable(name)
            .unwrap()
            .numeric()
            .unwrap()
            .iter()
            .collect()
    }

    #[test]
    fn the_values_come_with_their_counts_in_order_and_all_checked() {
        let session = open("survey_basic.sav");
        let f = filter(&session, "q1_satisfaction");
        let counts: usize = f.rows.iter().map(|r| r.count).sum::<usize>()
            + f.missing.as_ref().map_or(0, |m| m.count);
        assert_eq!(counts, 200);
        assert!(f.rows.iter().all(|r| r.checked));
        let numbers = numbers(&session, "q1_satisfaction");
        let distinct: std::collections::BTreeSet<u64> =
            numbers.iter().flatten().map(|v| v.to_bits()).collect();
        assert_eq!(f.rows.len(), distinct.len());
        // a value with a label shows it
        assert!(f.rows.iter().any(|r| r.shown.contains('(')), "{:?}", f.rows);
        // monthly_spend has system-missing values and says how many
        let spend = filter(&session, "monthly_spend");
        assert_eq!(spend.missing.as_ref().map(|m| m.count), Some(19));
    }

    #[test]
    fn the_cases_kept_are_those_with_a_checked_value_missing_ones_too() {
        for name in ["q1_satisfaction", "monthly_spend", "age"] {
            for missing_checked in [true, false] {
                let mut session = open("survey_basic.sav");
                let mut f = filter(&session, name);
                for (i, row) in f.rows.iter_mut().enumerate() {
                    row.checked = i % 2 == 0;
                }
                if let Some(m) = f.missing.as_mut() {
                    m.checked = missing_checked;
                }
                let checked: Vec<f64> = (f.rows.iter())
                    .filter(|r| r.checked)
                    .map(|r| r.literal.parse().unwrap())
                    .collect();
                let keeps: Vec<bool> = numbers(&session, name)
                    .iter()
                    .map(|v| match v {
                        Some(v) => checked.contains(v),
                        None => missing_checked,
                    })
                    .collect();
                assert_eq!(kept(&mut session, &f), keeps, "{name} {missing_checked}");
            }
        }
    }

    #[test]
    fn text_values_are_quoted_and_blank_ones_are_a_value() {
        let mut session = Session::default();
        run_in(
            &mut session,
            "DATA LIST LIST /s (A6).\nBEGIN DATA\n\"it's\"\n'a b'\n' '\n'a b'\nz\nEND DATA.",
        );
        let mut f = filter(&session, "s");
        let shown: Vec<&str> = f.rows.iter().map(|r| r.shown.as_str()).collect();
        assert_eq!(shown, ["(blank)", "a b", "it's", "z"]);
        let counts: Vec<usize> = f.rows.iter().map(|r| r.count).collect();
        assert_eq!(counts, [1, 2, 1, 1]);
        for row in &mut f.rows {
            row.checked = row.shown == "a b" || row.shown == "it's";
        }
        assert_eq!(f.condition().unwrap(), "ANY(s, 'a b', 'it''s')");
        assert_eq!(kept(&mut session, &f), [true, true, false, true, false]);
        // one checked value is a plain comparison
        for row in &mut f.rows {
            row.checked = row.shown == "z";
        }
        assert_eq!(f.condition().unwrap(), "s = 'z'");
    }

    #[test]
    fn a_user_missing_value_is_read_through_value_and_nothing_checked_is_refused() {
        let session = open("survey_basic.sav");
        let mut f = filter(&session, "q1_satisfaction");
        for row in &mut f.rows {
            row.checked = row.literal == "99" || row.literal == "4";
        }
        let condition = f.condition().unwrap();
        assert!(
            condition.starts_with("ANY(VALUE(q1_satisfaction), "),
            "{condition}"
        );
        // none or all checked make no filter
        for row in &mut f.rows {
            row.checked = false;
        }
        f.missing.iter_mut().for_each(|m| m.checked = false);
        assert!(f.condition().is_err());
        for row in &mut f.rows {
            row.checked = true;
        }
        f.missing.iter_mut().for_each(|m| m.checked = true);
        assert!(f.condition().is_err());
    }

    #[test]
    fn the_search_shows_some_values_and_checking_acts_on_those() {
        let session = open("survey_basic.sav");
        let mut f = filter(&session, "age");
        f.search = "4".into();
        let shown = f.rows.iter().filter(|r| f.matches(r)).count();
        assert!(shown > 0 && shown < f.rows.len());
        f.set_shown(false);
        for row in &f.rows {
            assert_eq!(row.checked, !f.matches(row), "{}", row.shown);
        }
        f.search.clear();
        f.set_shown(true);
        assert!(f.rows.iter().all(|r| r.checked));
    }

    #[test]
    fn a_variable_with_too_many_values_is_not_listed() {
        let mut session = Session::default();
        run_in(
            &mut session,
            "INPUT PROGRAM.\nLOOP #i = 1 TO 2500.\nCOMPUTE x = #i.\nEND CASE.\nEND LOOP.\nEND FILE.\nEND INPUT PROGRAM.\nEXECUTE.",
        );
        let f = filter(&session, "x");
        assert!(f.too_many && f.rows.is_empty());
        assert!(f.condition().unwrap_err().contains("2000"));
    }
}
