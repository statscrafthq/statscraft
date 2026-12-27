//! AGGREGATE: one value per break group for every target variable.

use crate::variables::{Column, duplicate, new_names, unused_names};
use crate::{Engine, Error};
use statscraft_data::{Dataset, Values, Variable};
use statscraft_syntax::{Aggregate, AggregateFunction as F, Aggregation, Value};
use std::cmp::Ordering;

/// A target variable with one value per group.
struct Target {
    name: String,
    label: Option<String>,
    /// The source variable whose dictionary entry the target takes over (MIN, MAX, FIRST,
    /// LAST), or the format of a computed result.
    like: Result<String, &'static str>,
    column: Column,
}

fn name(function: F) -> &'static str {
    match function {
        F::Sum => "SUM",
        F::Mean => "MEAN",
        F::Sd => "SD",
        F::Median => "MEDIAN",
        F::Min => "MIN",
        F::Max => "MAX",
        F::First => "FIRST",
        F::Last => "LAST",
        F::N => "N",
        F::Nu => "NU",
        F::Nmiss => "NMISS",
        F::Numiss => "NUMISS",
        F::Pgt => "PGT",
        F::Plt => "PLT",
        F::Pin => "PIN",
        F::Pout => "POUT",
        F::Fgt => "FGT",
        F::Flt => "FLT",
        F::Fin => "FIN",
        F::Fout => "FOUT",
        F::Cgt => "CGT",
        F::Clt => "CLT",
        F::Cin => "CIN",
        F::Cout => "COUT",
    }
}

/// Whether a value counts for a range function: above `low`, below it, between `low` and
/// `high` with both included, or outside them with both excluded.
fn in_range<T: PartialOrd>(function: F, x: &T, low: &T, high: &T) -> bool {
    match function {
        F::Pgt | F::Fgt | F::Cgt => x > low,
        F::Plt | F::Flt | F::Clt => x < low,
        F::Pin | F::Fin | F::Cin => low <= x && x <= high,
        _ => x < low || x > high,
    }
}

/// A range function of one group from the weights of the valid values and of those that
/// count: a percentage, a fraction or the count itself.
fn share(function: F, counted: f64, valid: f64) -> Option<f64> {
    match function {
        F::Cgt | F::Clt | F::Cin | F::Cout => Some(counted),
        _ if valid <= 0.0 => None,
        F::Fgt | F::Flt | F::Fin | F::Fout => Some(counted / valid),
        _ => Some(100.0 * counted / valid),
    }
}

/// N, NU, NMISS and NUMISS of one group. `valid` tells whether the source value of a case
/// counts; NU and NUMISS count cases, the other two add up weights.
fn count(
    function: F,
    group: &[usize],
    valid: impl Fn(usize) -> bool,
    weight: impl Fn(usize) -> f64,
) -> f64 {
    let want = matches!(function, F::N | F::Nu);
    let unweighted = matches!(function, F::Nu | F::Numiss);
    let cases = group.iter().filter(|&&case| valid(case) == want);
    // not sum(): that gives -0 for no cases
    cases
        .map(|&case| if unweighted { 1.0 } else { weight(case) })
        .fold(0.0, |total, weight| total + weight)
}

/// MIN, MAX, FIRST and LAST of the valid values of one group. Weights play no part.
fn pick<T: PartialOrd>(function: F, mut values: impl Iterator<Item = T>) -> Option<T> {
    match function {
        F::First => values.next(),
        F::Last => values.last(),
        F::Min => values.reduce(|a, b| if b < a { b } else { a }),
        _ => values.reduce(|a, b| if b > a { b } else { a }),
    }
}

// A product in units of 2^(2 * UNIT) needs at most 106 significand bits.
// Divide before rounding so the sum and the mean can each stand on their own.
fn wide_sum_and_mean(cells: &[(f64, f64)]) -> (Option<f64>, Option<f64>) {
    use crate::binary::{UNIT, parts, ratio};
    use num_bigint::BigInt;

    let mut sum = BigInt::ZERO;
    let mut total = BigInt::ZERO;
    for &(x, w) in cells {
        if !x.is_finite() || !w.is_finite() {
            return (None, None);
        }
        let (value, i) = parts(x);
        let (weight, j) = parts(w);
        sum += BigInt::from(value * weight) << (i + j);
        total += BigInt::from(weight) << j;
    }
    let report = |denominator: &BigInt, shift| {
        let v = ratio(sum.clone(), denominator, shift);
        (v.is_finite() && (v != 0.0 || sum == BigInt::ZERO)).then_some(v)
    };
    let mean = if total > BigInt::ZERO {
        report(&total, UNIT)
    } else {
        None
    };
    (report(&BigInt::from(1), 2 * UNIT), mean)
}

pub(crate) fn sum_and_mean(cells: &[(f64, f64)]) -> (Option<f64>, Option<f64>) {
    if cells.is_empty() {
        return (None, None);
    }
    let (mut sum, mut total) = (-0.0, 0.0);
    let mut smallest_weight = f64::INFINITY;
    let (mut smallest, mut magnitude) = (f64::INFINITY, 0.0_f64);
    for &(x, w) in cells {
        let product = x * w;
        sum += product;
        total += w;
        if w > 0.0 {
            smallest_weight = smallest_weight.min(w);
        }
        if x != 0.0 && w != 0.0 {
            smallest = smallest.min(product.abs());
            magnitude += product.abs();
        }
    }
    let mean = (total > 0.0).then(|| {
        if cells.len() == 1 {
            cells[0].0
        } else {
            sum / total
        }
    });
    // A small term lost before larger terms cancel can be the whole result.
    if magnitude >= f64::MAX / 2.0
        || !sum.is_finite()
        || !total.is_finite()
        || smallest < f64::MIN_POSITIVE
        || smallest_weight < total * f64::EPSILON
        || smallest < magnitude * f64::EPSILON
        || sum.abs() < magnitude * f64::EPSILON.sqrt()
        || mean.is_some_and(|v| !v.is_finite() || (sum != 0.0 && v.abs() < f64::MIN_POSITIVE))
    {
        return wide_sum_and_mean(cells);
    }
    (Some(sum), mean)
}

/// SUM, MEAN, SD and MEDIAN of the valid (value, weight) pairs of one group. A result too
/// large for a number is system-missing.
pub(crate) fn statistic(function: F, cells: &[(f64, f64)]) -> Option<f64> {
    let result = match function {
        F::Sum => sum_and_mean(cells).0,
        F::Mean => sum_and_mean(cells).1,
        F::Sd => {
            let total: f64 = cells.iter().map(|(_, w)| w).sum();
            (total > 1.0).then(|| (shifted_squares(cells, 2) / (total - 1.0)).sqrt())
        }
        _ => median(cells),
    };
    result.filter(|value| value.is_finite())
}

/// The sum of w (x - mean)^power of the valid pairs, with the deviations taken from the first
/// value and then from the mean of those: values far from 0 and close together (1000000000.25
/// and the like) keep every digit, equal values give exactly 0, and the mean is never rounded
/// at the size of the values.
pub(crate) fn shifted_squares(cells: &[(f64, f64)], power: i32) -> f64 {
    let kept = || cells.iter().filter(|(_, w)| *w > 0.0);
    let Some(&(shift, _)) = kept().next() else {
        return 0.0;
    };
    let total: f64 = kept().map(|(_, w)| w).sum();
    let mean = kept().map(|(x, w)| w * (x - shift)).sum::<f64>() / total;
    kept()
        .map(|(x, w)| w * ((x - shift) - mean).powi(power))
        .sum()
}

/// The weighted median: the value at position (W + 1) / 2 of the cumulated weights,
/// interpolated between the two neighbouring values.
pub(crate) fn median(cells: &[(f64, f64)]) -> Option<f64> {
    let mut cells: Vec<(f64, f64)> = cells.iter().copied().filter(|(_, w)| *w > 0.0).collect();
    cells.sort_by(|a, b| a.0.total_cmp(&b.0));
    cells.dedup_by(|next, kept| {
        let same = next.0 == kept.0;
        if same {
            kept.1 += next.1;
        }
        same
    });
    let total: f64 = cells.iter().map(|(_, w)| w).sum();
    let position = (total + 1.0) / 2.0;
    let mut below = 0.0;
    let mut previous = None;
    for (value, weight) in cells {
        if position < below + weight {
            let Some(previous) = previous else {
                return Some(value);
            };
            let step = position - below;
            let share = if step >= 1.0 {
                1.0
            } else if weight >= 1.0 {
                step
            } else {
                step / weight
            };
            return Some((1.0 - share) * previous + share * value);
        }
        below += weight;
        previous = Some(value);
    }
    previous
}

/// The values of one aggregation for every group, and what the target takes its format from.
fn aggregated(
    function: F,
    source: Option<&Variable>,
    groups: &[Vec<usize>],
    weights: Option<&[f64]>,
    columnwise: bool,
    bounds: &[Value],
    include_missing: bool,
) -> Result<(Column, Result<String, &'static str>), Error> {
    let weight = |case: usize| weights.map_or(1.0, |w| w[case]);
    let counting = matches!(function, F::N | F::Nu | F::Nmiss | F::Numiss);
    let picking = matches!(function, F::Min | F::Max | F::First | F::Last);
    let ranging = !bounds.is_empty();
    let like = match source {
        // a string median is one of the values, like MIN and MAX
        Some(source) if picking || (source.is_string() && matches!(function, F::Median)) => {
            Ok(source.name().to_string())
        }
        _ if matches!(function, F::Pgt | F::Plt | F::Pin | F::Pout) => Err("F5.1"),
        _ if matches!(function, F::Fgt | F::Flt | F::Fin | F::Fout) => Err("F5.3"),
        _ if ranging && weights.is_some() => Err("F8.2"),
        _ if ranging => Err("F7.0"),
        _ if !counting => Err("F8.2"),
        _ if weights.is_some() && matches!(function, F::N | F::Nmiss) => Err("F8.2"),
        _ => Err("F7.0"),
    };
    let numbers = |value: &dyn Fn(&[usize]) -> Option<f64>| {
        Column::Numeric(groups.iter().map(|group| value(group)).collect())
    };
    let column = match source.map(|source| (source, source.values())) {
        None => numbers(&|group| Some(count(function, group, |_| true, weight))),
        Some((source, Values::Numeric(_)))
            if bounds.iter().any(|b| matches!(b, Value::String(_))) =>
        {
            return Err(Error(format!(
                "{} of the numeric variable {} needs numbers, not quoted values",
                name(function),
                source.name()
            )));
        }
        Some((source, Values::Numeric(values))) => {
            let valid = |case: usize| {
                values
                    .get(case)
                    .filter(|v| include_missing || !source.is_user_missing(*v))
            };
            numbers(&|group| {
                // MISSING=COLUMNWISE: one missing value leaves the group without a result
                if columnwise && !counting && group.iter().any(|&case| valid(case).is_none()) {
                    None
                } else if ranging {
                    let number = |i: usize| match bounds.get(i).or(bounds.first()) {
                        Some(Value::Number(n)) => Some(*n),
                        _ => None,
                    };
                    let (low, high) = (number(0)?, number(1)?);
                    let (low, high) = (low.min(high), low.max(high));
                    let (mut counted, mut total) = (0.0, 0.0);
                    for &case in group {
                        if let Some(x) = valid(case) {
                            total += weight(case);
                            if in_range(function, &x, &low, &high) {
                                counted += weight(case);
                            }
                        }
                    }
                    share(function, counted, total)
                } else if counting {
                    Some(count(function, group, |case| valid(case).is_some(), weight))
                } else if picking {
                    pick(function, group.iter().filter_map(|&case| valid(case)))
                } else {
                    let cells: Vec<(f64, f64)> = group
                        .iter()
                        .filter_map(|&case| Some((valid(case)?, weight(case))))
                        .collect();
                    statistic(function, &cells)
                }
            })
        }
        Some((source, Values::String(values))) => {
            let valid = |case: usize| {
                Some(values.get(case)).filter(|v| include_missing || !source.is_user_missing_str(v))
            };
            if ranging {
                let text = |i: usize| match bounds.get(i).or(bounds.first()) {
                    Some(Value::String(s)) => Ok(s.trim_end().to_string()),
                    _ => Err(Error(format!(
                        "{} of the string variable {} needs quoted values",
                        name(function),
                        source.name()
                    ))),
                };
                let (a, b) = (text(0)?, text(1)?);
                let (low, high) = if a <= b { (a, b) } else { (b, a) };
                numbers(&|group| {
                    if columnwise && group.iter().any(|&case| valid(case).is_none()) {
                        return None;
                    }
                    let (mut counted, mut total) = (0.0, 0.0);
                    for &case in group {
                        if let Some(x) = valid(case) {
                            total += weight(case);
                            if in_range(function, &x.trim_end(), &low.as_str(), &high.as_str()) {
                                counted += weight(case);
                            }
                        }
                    }
                    share(function, counted, total)
                })
            } else if counting {
                numbers(&|group| Some(count(function, group, |case| valid(case).is_some(), weight)))
            } else if picking {
                let picked = |group: &Vec<usize>| {
                    if columnwise && group.iter().any(|&case| valid(case).is_none()) {
                        return String::new();
                    }
                    let valid_values = group.iter().filter_map(|&case| valid(case));
                    pick(function, valid_values).unwrap_or("").to_string()
                };
                let width = source.string_width().unwrap_or(1);
                Column::String(width, groups.iter().map(picked).collect())
            } else if matches!(function, F::Median) {
                // the manual lets MEDIAN take a string: the middle value in sort order, with no
                // interpolation (the first whose cumulated weight reaches half the total, so
                // the lower of the two middle values when the weights split evenly)
                let middle = |group: &Vec<usize>| {
                    if columnwise && group.iter().any(|&case| valid(case).is_none()) {
                        return String::new();
                    }
                    let mut cells: Vec<(&str, f64)> = group
                        .iter()
                        .filter_map(|&case| Some((valid(case)?, weight(case))))
                        .filter(|(_, w)| *w > 0.0)
                        .collect();
                    cells.sort_by(|a, b| a.0.cmp(b.0));
                    let half = cells.iter().map(|(_, w)| w).sum::<f64>() / 2.0;
                    let mut below = 0.0;
                    for (value, w) in cells {
                        below += w;
                        if below >= half {
                            return value.to_string();
                        }
                    }
                    String::new()
                };
                let width = source.string_width().unwrap_or(1);
                Column::String(width, groups.iter().map(middle).collect())
            } else {
                return Err(Error(format!(
                    "{} needs a numeric variable, {} is a string variable",
                    name(function),
                    source.name()
                )));
            }
        }
    };
    Ok((column, like))
}

/// Adds the target to `out` under `name`: one value per group, or one per case when
/// `group_of` gives the group of every case.
fn add(
    out: &mut Dataset,
    name: &str,
    target: &Target,
    group_of: Option<&[usize]>,
    original: &Dataset,
) -> Result<(), Error> {
    fn spread<T: Clone>(values: &[T], group_of: Option<&[usize]>) -> Vec<T> {
        match group_of {
            Some(group_of) => group_of.iter().map(|&g| values[g].clone()).collect(),
            None => values.to_vec(),
        }
    }
    match &target.column {
        Column::Numeric(values) => out.set_numeric_values(name, spread(values, group_of))?,
        Column::String(width, values) => {
            out.set_string_values(name, *width, spread(values, group_of))?
        }
    }
    match &target.like {
        Ok(source) => {
            let source = original.variable(source)?;
            out.set_variable_label(name, source.label())?;
            if !source.is_string() {
                out.set_format(name, source.format())?;
            }
            out.set_value_labels(name, source.value_labels().to_vec())?;
            out.set_missing_values(name, source.missing_values().clone())?;
            out.set_measure(name, source.measure())?;
        }
        Err(format) => out.set_format(name, format)?,
    }
    if let Some(label) = &target.label {
        out.set_variable_label(name, Some(label))?;
    }
    Ok(())
}

impl Engine {
    pub(crate) fn aggregate(&mut self, command: &Aggregate) -> Result<(), Error> {
        let result = self.aggregate_dataset(command)?;
        match &command.outfile {
            None => self.dataset = Some(result),
            Some(file) => self.write_data_file(file, result)?,
        }
        Ok(())
    }

    fn targets(
        &self,
        aggregation: &Aggregation,
        groups: &[Vec<usize>],
        weights: Option<&[f64]>,
        columnwise: bool,
    ) -> Result<Vec<Target>, Error> {
        let data = self.active()?;
        let function = aggregation.function;
        let mut names = Vec::new();
        for (item, label) in &aggregation.targets {
            let mut expanded = new_names(std::slice::from_ref(item))?;
            let last = expanded.pop();
            names.extend(expanded.into_iter().map(|name| (name, None)));
            names.extend(last.map(|name| (name, label.clone())));
        }
        let sources = self.expand(&aggregation.sources)?;
        if !aggregation.sources.is_empty() && sources.len() != names.len() {
            let targets: Vec<&str> = names.iter().map(|(name, _)| name.as_str()).collect();
            return Err(Error(format!(
                "{} target variables ({}) but {} source variables in {}({}); give one target per source",
                names.len(),
                targets.join(" "),
                sources.len(),
                name(function),
                sources.join(" ")
            )));
        }
        let mut targets = Vec::new();
        for (i, (name, label)) in names.into_iter().enumerate() {
            let source = sources.get(i).map(|s| data.variable(s)).transpose()?;
            let (column, like) = aggregated(
                function,
                source.as_ref(),
                groups,
                weights,
                columnwise,
                &aggregation.values,
                aggregation.include_missing,
            )?;
            targets.push(Target {
                name,
                label,
                like,
                column,
            });
        }
        Ok(targets)
    }

    /// The dataset the command produces: the active one with the targets added, or one case
    /// per break group.
    fn aggregate_dataset(&self, command: &Aggregate) -> Result<Dataset, Error> {
        let data = self.active()?;
        if command.add_variables && command.outfile.is_some() {
            return Err(Error(
                "MODE=ADDVARIABLES adds to the active dataset, so it needs OUTFILE=* instead of a file".into(),
            ));
        }
        if command.overwrite && command.outfile.is_some() {
            return Err(Error(
                "OVERWRITE replaces variables of the active dataset, so it needs OUTFILE=* instead of a file".into(),
            ));
        }
        let keys = self.sort_keys(&command.breaks)?;
        // PRESORTED: the cases stay in file order and a group is a run of equal break values
        let order = if command.presorted {
            (0..data.case_count()).collect()
        } else {
            keys.order(data.case_count())
        };
        // groups in break order, the cases of a group in file order
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut starts_group = Vec::with_capacity(order.len());
        for (i, &case) in order.iter().enumerate() {
            let starts = i == 0 || keys.compare(order[i - 1], case) != Ordering::Equal;
            match groups.last_mut() {
                Some(group) if !starts => group.push(case),
                _ => groups.push(vec![case]),
            }
            starts_group.push(starts);
        }

        // a case whose weight is missing, zero or negative weighs nothing
        let weights = match data.weight_variable() {
            Some(name) => {
                let variable = data.variable(name)?;
                let usable = |v: Option<f64>| v.filter(|v| !variable.is_user_missing(*v));
                let values = variable.numeric()?.iter();
                Some(
                    values
                        .map(|v| usable(v).unwrap_or(0.0).max(0.0))
                        .collect::<Vec<f64>>(),
                )
            }
            None => None,
        };

        let mut targets = Vec::new();
        for aggregation in &command.aggregations {
            targets.extend(self.targets(
                aggregation,
                &groups,
                weights.as_deref(),
                command.columnwise,
            )?);
        }
        let names: Vec<String> = targets.iter().map(|t| t.name.clone()).collect();
        if let Some(name) = duplicate(&names) {
            return Err(Error(format!("the target name {name} is used twice")));
        }
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        if let Some(name) = names
            .iter()
            .find(|name| keys.names.iter().any(|key| same(key, name)))
        {
            return Err(Error(format!(
                "the target {name} has the name of a break variable; choose another name"
            )));
        }

        let mut out = data.clone();
        if command.add_variables {
            let exists = |name: &String| data.variable_index(name).is_some();
            if let Some(name) = names
                .iter()
                .find(|n| exists(n))
                .filter(|_| !command.overwrite)
            {
                return Err(Error(format!(
                    "the target {name} already exists in the dataset; choose a new name, delete the variable first or add OVERWRITE=YES"
                )));
            }
            let mut group_of = vec![0; data.case_count()];
            for (number, group) in groups.iter().enumerate() {
                for &case in group {
                    group_of[case] = number;
                }
            }
            if !names.iter().any(exists) {
                for target in &targets {
                    add(&mut out, &target.name, target, Some(&group_of), data)?;
                }
                return Ok(out);
            }
            // OVERWRITE=YES: a target is added under an unused name, takes the place of the
            // variable of its name (values and dictionary), and then gets that name
            let parked = unused_names(&out, &names, "aggregating", targets.len());
            for (target, parked) in targets.iter().zip(&parked) {
                add(&mut out, parked, target, Some(&group_of), data)?;
            }
            let replacing = |v: &str| names.iter().position(|n| same(n, v));
            let mut order: Vec<&str> = data
                .variable_names()
                .map(|v| replacing(v).map_or(v, |i| parked[i].as_str()))
                .collect();
            order.extend(
                names
                    .iter()
                    .zip(&parked)
                    .filter(|(n, _)| !exists(n))
                    .map(|(_, p)| p.as_str()),
            );
            // the weight, filter and split stay on their names when a target replaces them
            let weight = data.weight_variable().map(str::to_string);
            let filter = data.filter_variable().map(str::to_string);
            let split = data.split_file().cloned();
            out.keep_variables(&order)?;
            for (parked, name) in parked.iter().zip(&names) {
                out.rename_variable(parked, name)?;
            }
            out.set_weight_variable(weight.as_deref())?;
            out.set_filter_variable(filter.as_deref())?;
            out.set_split_file(split)?;
            return Ok(out);
        }

        out.reorder_cases(&order)?;
        out.select_cases(&starts_group)?;
        // a new aggregated file keeps the document lines only with /DOCUMENT
        if !command.document {
            out.set_documents(Vec::new());
        }
        // A target may take the name of a variable that is about to go, so the targets are
        // added under names nothing else uses and renamed once the other variables are gone.
        let parked = unused_names(&out, &names, "aggregating", targets.len());
        for (target, parked) in targets.iter().zip(&parked) {
            add(&mut out, parked, target, None, data)?;
        }
        let kept: Vec<&str> = keys
            .names
            .iter()
            .chain(&parked)
            .map(String::as_str)
            .collect();
        out.keep_variables(&kept)?;
        for (parked, name) in parked.iter().zip(&names) {
            out.rename_variable(parked, name)?;
        }
        Ok(out)
    }
}
