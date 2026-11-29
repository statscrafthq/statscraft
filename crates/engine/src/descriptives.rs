//! DESCRIPTIVES: summary statistics of numeric variables and their z-scores.

use crate::aggregate::statistic;
use crate::format::{Stat as Kind, formats_of, procedure_format};
use crate::{Cell, Engine, Error, Table};
use statscraft_data::Dataset;
use statscraft_syntax::{AggregateFunction as F, DescriptiveStatistic as Stat, Descriptives};

const MAX_NAME_BYTES: usize = 64;

/// The weight of every case, or None without a weight variable. A missing, zero or negative
/// weight is 0, so the case counts for nothing. For the procedures whose statistics square or
/// multiply weights: their total may not pass 1E200 (my limit, see `planning/README.md`).
pub(crate) fn case_weights(data: &Dataset) -> Result<Option<Vec<f64>>, Error> {
    let weights = summed_weights(data)?;
    // squares and products of weights run past what a number holds from about 1E154 on; a
    // total of 1E200 leaves every statistic that sums them as infinity or NaN
    if let (Some(name), Some((_, total))) = (data.weight_variable(), &weights)
        && *total > MOST_WEIGHT
    {
        return Err(Error(format!(
            "the weights of {name} add up to more than {MOST_WEIGHT:e}, which the statistics cannot sum"
        )));
    }
    Ok(weights.map(|(weights, _)| weights))
}

/// `case_weights` without the limit on their total, for the summary statistics of DESCRIPTIVES,
/// FREQUENCIES and MEANS: each is empty where it passes the range of numbers, and the minimum,
/// maximum and median do not sum weights at all. Only a total beyond the largest number is an
/// error, since not even the count of cases can be shown then.
pub(crate) fn case_weights_any_total(data: &Dataset) -> Result<Option<Vec<f64>>, Error> {
    Ok(summed_weights(data)?.map(|(weights, _)| weights))
}

/// The weights of `case_weights` and their total, which must be a number.
fn summed_weights(data: &Dataset) -> Result<Option<(Vec<f64>, f64)>, Error> {
    let Some(name) = data.weight_variable() else {
        return Ok(None);
    };
    let variable = data.variable(name)?;
    let usable = |v: Option<f64>| v.filter(|v| !variable.is_user_missing(*v));
    let values = variable.numeric()?.iter();
    let weights: Vec<f64> = values.map(|v| usable(v).unwrap_or(0.0).max(0.0)).collect();
    let total: f64 = weights.iter().sum();
    if !total.is_finite() {
        return Err(Error(format!(
            "the weights of {name} add up to more than the largest number"
        )));
    }
    Ok(Some((weights, total)))
}

/// The most the weights of the cases may add up to.
const MOST_WEIGHT: f64 = 1e200;

/// The statistics of one variable from its valid (value, weight) pairs, each None where it is
/// not defined.
pub(crate) struct Summary {
    pub n: f64,
    pub mean: Option<f64>,
    pub sd: Option<f64>,
    pub skewness: Option<f64>,
    pub se_skewness: Option<f64>,
    pub kurtosis: Option<f64>,
    pub se_kurtosis: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub sum: Option<f64>,
}

pub(crate) fn summarize(cells: &[(f64, f64)]) -> Summary {
    let w: f64 = cells.iter().map(|(_, w)| w).sum();
    let mean = statistic(F::Mean, cells);
    let sd = statistic(F::Sd, cells);
    let moment = |power: i32| crate::aggregate::shifted_squares(cells, power);
    // without spread neither skewness nor kurtosis nor their standard errors are computed; the
    // spread of equal values is exactly 0, whatever the size of the values
    let spread = sd.filter(|sd| *sd > 0.0);
    let se_skewness = spread
        .filter(|_| w > 2.0)
        .map(|_| (6.0 * w * (w - 1.0) / ((w - 2.0) * (w + 1.0) * (w + 3.0))).sqrt());
    let se_kurtosis = spread.filter(|_| w > 3.0).map(|_| {
        let se_skewness = se_skewness.unwrap_or(0.0);
        (4.0 * (w * w - 1.0) * se_skewness * se_skewness / ((w - 3.0) * (w + 5.0))).sqrt()
    });
    Summary {
        n: w,
        mean,
        sd,
        skewness: spread
            .filter(|_| w > 2.0)
            .map(|sd| w * moment(3) / ((w - 1.0) * (w - 2.0) * sd.powi(3))),
        se_skewness,
        kurtosis: spread.filter(|_| w > 3.0).map(|sd| {
            let m2 = moment(2);
            (w * (w + 1.0) * moment(4) - 3.0 * m2 * m2 * (w - 1.0))
                / ((w - 1.0) * (w - 2.0) * (w - 3.0) * sd.powi(4))
        }),
        se_kurtosis,
        min: cells.iter().map(|(x, _)| *x).reduce(f64::min),
        max: cells.iter().map(|(x, _)| *x).reduce(f64::max),
        // the sum of no values is 0; a sum beyond the range of numbers is empty
        sum: if cells.is_empty() {
            Some(0.0)
        } else {
            statistic(F::Sum, cells)
        },
    }
}

/// The columns of one statistic: header and value. KURTOSIS and SKEWNESS come with their
/// standard errors.
fn columns(stat: Stat, s: &Summary) -> Vec<(&'static str, Option<f64>)> {
    match stat {
        Stat::Mean => vec![("Mean", s.mean)],
        Stat::SeMean => vec![("S.E. Mean", s.sd.map(|sd| sd / s.n.sqrt()))],
        Stat::StdDev => vec![("Std Dev", s.sd)],
        Stat::Variance => vec![("Variance", s.sd.map(|sd| sd * sd))],
        Stat::Kurtosis => vec![("Kurtosis", s.kurtosis), ("S.E. Kurt", s.se_kurtosis)],
        Stat::Skewness => vec![("Skewness", s.skewness), ("S.E. Skew", s.se_skewness)],
        Stat::Range => vec![("Range", s.max.zip(s.min).map(|(max, min)| max - min))],
        Stat::Min => vec![("Minimum", s.min)],
        Stat::Max => vec![("Maximum", s.max)],
        Stat::Sum => vec![("Sum", s.sum)],
    }
}

/// How the first column of a statistic relates to the values, for its format; None for one
/// without their unit.
fn kind(stat: Stat) -> Option<Kind> {
    match stat {
        Stat::Mean | Stat::Min | Stat::Max => Some(Kind::Value),
        Stat::SeMean | Stat::StdDev | Stat::Range => Some(Kind::Spread),
        Stat::Sum => Some(Kind::Sum),
        Stat::Variance => Some(Kind::Other),
        Stat::Kurtosis | Stat::Skewness => None,
    }
}

pub(crate) fn number(value: Option<f64>) -> Cell {
    value
        .filter(|v| v.is_finite())
        .map_or(Cell::Empty, Cell::Number)
}

impl Engine {
    pub(crate) fn descriptives(&mut self, command: &Descriptives) -> Result<Vec<Table>, Error> {
        let data = self.active()?;
        let mut variables: Vec<(String, Option<String>)> = Vec::new();
        for (item, z) in &command.variables {
            let names = self.expand(std::slice::from_ref(item))?;
            variables.extend(names.into_iter().map(|name| (name, z.clone())));
        }
        // a string variable gets no statistics, and a warning says so
        let mut strings = Vec::new();
        let mut columns_of = Vec::new();
        variables.retain(|(name, _)| match data.variable(name) {
            Ok(variable) if variable.is_string() => {
                strings.push(name.clone());
                false
            }
            _ => true,
        });
        for (name, _) in &variables {
            columns_of.push(data.variable(name)?);
        }
        if variables.is_empty() {
            let (names, verb) = match &strings[..] {
                [one] => (one.clone(), "is a string variable"),
                many => (many.join(" "), "are string variables"),
            };
            return Err(Error(format!(
                "DESCRIPTIVES needs a numeric variable, but {names} {verb}"
            )));
        }
        let weights = case_weights_any_total(data)?;
        let weight = |case: usize| weights.as_ref().map_or(1.0, |w| w[case]);
        let numbers: Vec<_> = columns_of.iter().map(|v| v.numeric().ok()).collect();
        let valid = |index: usize, case: usize| {
            let variable = &columns_of[index];
            let value = numbers[index]?.get(case)?;
            (command.include || !variable.is_user_missing(value)).then_some(value)
        };
        // variable by variable: each column is read in one pass
        let mut complete = vec![true; data.case_count()];
        for index in 0..variables.len() {
            for (case, complete) in complete.iter_mut().enumerate() {
                *complete = *complete && valid(index, case).is_some();
            }
        }
        let counted = |case: usize| !command.listwise || complete[case];

        let total: f64 = (0..data.case_count()).map(weight).sum();
        let listwise: f64 = (0..data.case_count())
            .filter(|&case| complete[case])
            .map(weight)
            .sum();
        let summaries: Vec<Summary> = (0..variables.len())
            .map(|index| {
                let cells: Vec<(f64, f64)> = (0..data.case_count())
                    .filter(|&case| counted(case) && weight(case) > 0.0)
                    .filter_map(|case| Some((valid(index, case)?, weight(case))))
                    .collect();
                summarize(&cells)
            })
            .collect();

        // what pooling over imputations needs: each mean and its squared standard error
        let pool: Vec<crate::pooling::PoolItem> = variables
            .iter()
            .zip(&summaries)
            .map(|((name, _), s)| crate::pooling::PoolItem::Estimate {
                title: "Pooled Descriptive Statistics".into(),
                heads: vec!["Variable".into()],
                label: vec![Cell::Text(name.clone())],
                kind: crate::pooling::Kind::Mean,
                // a variable without a mean in one imputation is pooled from the others
                q: s.mean.unwrap_or(f64::NAN),
                u: s.sd.map_or(f64::NAN, |sd| sd * sd / s.n),
            })
            .collect();
        let mut headers = vec!["Variable", "Label", "N"];
        let mut rows = Vec::new();
        // the format of every column after N, the same for all variables but its own
        let mut kinds: Vec<Option<Kind>> = Vec::new();
        for &stat in &command.statistics {
            let count = columns(stat, &summaries[0]).len();
            kinds.push(kind(stat));
            kinds.extend(std::iter::repeat_n(None, count - 1));
        }
        // the table lists the variables in this order; the z-scores keep the order written
        let mut order: Vec<usize> = (0..variables.len()).collect();
        if let Some(sort) = command.sort {
            let key = |index: usize| {
                sort.by
                    .and_then(|stat| columns(stat, &summaries[index])[0].1)
                    .filter(|v| !v.is_nan())
            };
            order.sort_by(|&a, &b| {
                let by = match sort.by {
                    Some(_) => match (key(a), key(b)) {
                        // a variable without the statistic goes last, whichever way it sorts
                        (None, None) => std::cmp::Ordering::Equal,
                        (None, _) => return std::cmp::Ordering::Greater,
                        (_, None) => return std::cmp::Ordering::Less,
                        (Some(x), Some(y)) => x.total_cmp(&y),
                    },
                    None => variables[a]
                        .0
                        .to_lowercase()
                        .cmp(&variables[b].0.to_lowercase()),
                };
                if sort.descending { by.reverse() } else { by }
            });
        }
        for &index in &order {
            let (name, _) = &variables[index];
            let summary = &summaries[index];
            let label = data.variable(name)?.label();
            let mut row = vec![
                Cell::Text(name.clone()),
                label.map_or(Cell::Empty, |l| Cell::Text(l.to_string())),
                Cell::Number(summary.n),
            ];
            for &stat in &command.statistics {
                row.extend(columns(stat, summary).into_iter().map(|(_, v)| number(v)));
            }
            rows.push(row);
        }
        let empty = Summary {
            n: 0.0,
            ..summarize(&[])
        };
        for stat in &command.statistics {
            headers.extend(columns(*stat, &empty).into_iter().map(|(header, _)| header));
        }
        // the complete cases, whichever way the statistics treat missing values
        for (title, n) in [
            ("Valid N (listwise)", listwise),
            ("Missing N (listwise)", total - listwise),
        ] {
            let mut row = vec![Cell::Text(title.into()), Cell::Empty, Cell::Number(n)];
            row.resize_with(headers.len(), || Cell::Empty);
            rows.push(row);
        }
        let formats = formats_of(&rows, |r, c| {
            let kind = c.checked_sub(3).and_then(|i| kinds[i]);
            match (order.get(r), kind) {
                (Some(&index), Some(kind)) => procedure_format(columns_of[index].format(), kind),
                _ => String::new(),
            }
        });
        let mut table = Table {
            title: "Descriptive Statistics".into(),
            formats,
            row_headers: 2,
            column_groups: vec![Vec::new(); headers.len()],
            columns: headers.into_iter().map(String::from).collect(),
            rows,
            ..Table::default()
        };
        // the name and the label have columns of their own; SET TVARS=NAMES leaves out the label
        if self.shown().variables == crate::shown::Show::Plain {
            crate::shown::drop_label_column(&mut table, 1);
        }

        // SAVE gives every variable a z-score; without it only those with a name in parentheses
        let scored: Vec<usize> = (0..variables.len())
            .filter(|&index| command.save || variables[index].1.is_some())
            .collect();
        if !scored.is_empty() {
            let chosen: Vec<(String, Option<String>)> =
                scored.iter().map(|&i| variables[i].clone()).collect();
            let names = self.z_names(&chosen)?;
            let zs: Vec<Vec<Option<f64>>> = scored
                .iter()
                .map(|&index| {
                    let summary = &summaries[index];
                    let spread = summary.sd.filter(|sd| *sd > 0.0);
                    // a z-score is missing only where the value is (Algorithms manual); a case
                    // that LISTWISE leaves out of the statistics still gets one
                    (0..data.case_count())
                        .map(|case| Some((valid(index, case)? - summary.mean?) / spread?))
                        .collect()
                })
                .collect();
            let labels: Vec<String> = chosen
                .iter()
                .zip(&names)
                .map(|((name, given), z)| {
                    let label = data.variable(name)?.label();
                    let natural = given.is_some() || *z == format!("Z{name}");
                    Ok(match label {
                        Some(label) if natural => format!("Zscore: {label}"),
                        Some(label) => format!("Zscore({name}) {label}"),
                        None => format!("Zscore({name})"),
                    })
                })
                .collect::<Result<_, Error>>()?;
            self.all_or_nothing(|engine| {
                let data = engine.active_mut()?;
                for ((name, values), label) in names.iter().zip(zs).zip(&labels) {
                    data.set_numeric_values(name, values)?;
                    data.set_variable_label(name, Some(label))?;
                }
                Ok(())
            })?;
        }
        if !strings.is_empty() {
            self.warn(format!(
                "no statistics for string variables: {}",
                strings.join(" ")
            ));
        }
        if let Some(items) = self.pool_items.as_mut() {
            items.extend(pool);
        }
        Ok(vec![table])
    }

    /// The name of each z-score: the one written after the variable, else Z plus the name of
    /// the variable, else the first free name of ZSC001 to ZSC099, STDZ01 to STDZ09, ZZZZ01 to
    /// ZZZZ09 and ZQZQ01 to ZQZQ09.
    fn z_names(&self, variables: &[(String, Option<String>)]) -> Result<Vec<String>, Error> {
        let data = self.active()?;
        let mut taken: Vec<String> = Vec::new();
        let free = |name: &str, taken: &[String]| {
            data.variable_index(name).is_none()
                && !taken.iter().any(|t| t.eq_ignore_ascii_case(name))
        };
        for (_, z) in variables {
            if let Some(z) = z {
                if !free(z, &taken) {
                    return Err(Error(format!(
                        "the z-score name {z} is already in use; choose another name"
                    )));
                }
                taken.push(z.clone());
            }
        }
        let mut names = Vec::new();
        for (name, z) in variables {
            let chosen = match z {
                Some(z) => z.clone(),
                None => {
                    let natural = format!("Z{name}");
                    let numbered = (1..100).map(|i| format!("ZSC{i:03}")).chain(
                        ["STDZ", "ZZZZ", "ZQZQ"]
                            .into_iter()
                            .flat_map(|stem| (1..10).map(move |i| format!("{stem}{i:02}"))),
                    );
                    let fits = natural.len() <= MAX_NAME_BYTES && free(&natural, &taken);
                    let mut candidates = std::iter::once(natural).filter(|_| fits).chain(numbered);
                    candidates
                        .find(|c| free(c, &taken))
                        .ok_or_else(|| Error(format!("no free name for the z-score of {name}")))?
                }
            };
            taken.push(chosen.clone());
            names.push(chosen);
        }
        Ok(names)
    }
}

#[cfg(test)]
mod bootstrap_tests {
    /// A variable in units of 1E300 has statistics beyond the largest number: under BOOTSTRAP
    /// their bias, error and interval were infinity; they are empty cells, with the warning
    /// about the size of the values.
    #[test]
    fn bootstrap_of_values_beyond_the_largest_square_has_no_infinity() {
        let source = "DATA LIST FREE /y.\nBEGIN DATA\n4.5\n6.1\n5.2\n7.7\n3.1\n9.4\nEND DATA.\n\
                      COMPUTE y = y * 1E300.\nBOOTSTRAP /CRITERIA NSAMPLES=20.\nDESCRIPTIVES y /STATISTICS=ALL.";
        let result = crate::session::Session::default()
            .run(source, None)
            .unwrap();
        let last = result.commands.last().unwrap();
        let (mut numbers, mut empty) = (0, 0);
        for t in &last.tables {
            for row in &t.rows {
                for cell in row {
                    match cell {
                        crate::Cell::Number(n) => {
                            assert!(n.is_finite(), "{}: {row:?}", t.title);
                            numbers += 1;
                        }
                        crate::Cell::Empty => empty += 1,
                        crate::Cell::Text(_) => {}
                    }
                }
            }
        }
        assert!(numbers > 0 && empty > 0, "{numbers} numbers, {empty} empty");
        assert!(last.warnings.iter().any(|w| w.contains("beyond 1E100")));
    }
}

#[cfg(test)]
mod weight_total_tests {
    use crate::session::Session;

    fn run(weight: &str) -> Result<crate::session::RunResult, Vec<String>> {
        let source = format!(
            "DATA LIST FREE /y g.\nBEGIN DATA\n4.5 1\n6.1 2\n5.2 1\n7.7 2\n3.1 1\n9.4 2\nEND DATA.\n\
             COMPUTE wt = {weight}.\nWEIGHT BY wt.\nDESCRIPTIVES y.\nONEWAY y BY g."
        );
        Session::default()
            .run(&source, None)
            .map_err(|e| e.iter().map(|e| e.text()).collect())
    }

    /// Weights of 1E300 add up past what the sums of squares can hold: an error that says so.
    /// Weights of 1E150 are still used.
    #[test]
    fn weights_that_add_up_to_more_than_1e200_are_an_error() {
        let errors = run("1E300").unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.contains("add up to more than 1e200")),
            "{errors:?}"
        );
        let result = run("1E150").unwrap();
        let mut numbers = 0;
        for table in result.commands.iter().flat_map(|c| &c.tables) {
            for cell in table.rows.iter().flatten() {
                if let crate::Cell::Number(n) = cell {
                    assert!(n.is_finite(), "{}: {n}", table.title);
                    numbers += 1;
                }
            }
        }
        assert!(numbers > 0, "no number in any table");
    }

    /// The minimum, maximum and mean never square a weight: weights of 1E300 give them, with the
    /// warning about the size of the weights.
    #[test]
    fn statistics_that_never_square_a_weight_take_any_total() {
        let source = "DATA LIST FREE /y.\nBEGIN DATA\n4.5\n6.1\n5.2\nEND DATA.\n\
                      COMPUTE wt = 1E300.\nWEIGHT BY wt.\n\
                      DESCRIPTIVES y /STATISTICS=MIN MAX MEAN.\n\
                      FREQUENCIES y /FORMAT=NOTABLE /STATISTICS=MEDIAN.";
        let result = Session::default().run(source, None).unwrap();
        let descriptives = &result.commands[result.commands.len() - 2];
        let row = &descriptives.tables[0].rows[0];
        let numbers: Vec<f64> = row
            .iter()
            .filter_map(|c| match c {
                crate::Cell::Number(n) => Some(*n),
                _ => None,
            })
            .collect();
        // N, then the mean (5.26...), the minimum and the maximum
        assert_eq!(numbers.len(), 4, "{row:?}");
        assert!((numbers[1] - 15.8 / 3.0).abs() < 1e-12, "{numbers:?}");
        assert_eq!(numbers[2..], [4.5, 6.1]);
        assert!(
            descriptives
                .warnings
                .iter()
                .any(|w| w.contains("wt has values beyond 1E100"))
        );
        let frequencies = result.commands.last().unwrap();
        let median = frequencies.tables[0]
            .rows
            .iter()
            .find(|r| r[0] == crate::Cell::Text("Median".into()))
            .unwrap();
        assert_eq!(median.last(), Some(&crate::Cell::Number(5.2)));
    }

    /// The warning about extreme values looks at every case of the variables the command names,
    /// and only at those.
    #[test]
    fn extreme_values_are_found_in_any_case_of_a_named_variable_only() {
        let rows: String = (1..=1200).map(|i| format!("{i}\n")).collect();
        let source = format!(
            "DATA LIST FREE /x.\nBEGIN DATA\n{rows}END DATA.\n\
             COMPUTE y = x.\nIF ($CASENUM = 1100) x = 1E200.\nCOMPUTE z = 1E200.\n\
             DESCRIPTIVES y.\nDESCRIPTIVES x."
        );
        let result = Session::default().run(&source, None).unwrap();
        let n = result.commands.len();
        let warned = |i: usize| result.commands[i].warnings.join(" ");
        assert!(!warned(n - 2).contains("beyond 1E100"), "{}", warned(n - 2));
        assert!(
            warned(n - 1).contains("x has values beyond 1E100"),
            "{}",
            warned(n - 1)
        );
    }
}
