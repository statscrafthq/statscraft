//! NOMREG: multinomial logistic regression of a nominal dependent variable on factors and
//! covariates, by maximum likelihood on the subpopulations.
//!
//! Rules from the Command Syntax Reference and the Algorithms manual (NOMREG):
//! - A case is used when the dependent, every factor and every covariate is valid and its
//!   weight is above 0; weights are not rounded. The response categories are those of the
//!   cases used, sorted by ORDER; the base category (last by default) has no parameters.
//! - Subpopulations are the distinct combinations of the factors and covariates (or of the
//!   SUBPOP variables); the counts of each response category are summed in each. DELTA is
//!   added to the empty cells of a subpopulation, BIAS to every cell.
//! - Design: as in GLM, one column for the intercept and one per level combination of each
//!   effect's factors, times its covariates. Sweeping the weighted cross-products in column
//!   order finds the redundant columns (SINGULAR); their parameters are 0 in every logit.
//! - Newton-Raphson (the same as Fisher scoring here) with step-halving up to MXSTEP times when
//!   the log likelihood falls. Start: the intercept of logit j is log(N_j / N_base), the rest
//!   0. Stop when the log likelihood changes by less than LCONVERGE, every parameter by less
//!   than PCONVERGE, or the largest gradient element is below the smaller of the two (only
//!   criteria above 0 count); at most MXITER iterations. From iteration CHKSEP on, a fit where
//!   every subpopulation is predicted perfectly stops with a warning (complete separation).
//! - Log likelihood l = sum n_ij log p_ij; the -2 log likelihoods shown add the multinomial
//!   constant sum log(n_i! / prod n_ij!) unless KERNEL. The initial model has p_j = N_j / N
//!   with an intercept, 1 / J without.
//! - Covariance: the inverse information times the SCALE value (Pearson or deviance chi-square
//!   over its df). Wald = (B / SE)^2 with 1 df; the interval of Exp(B) from B +- z SE.
//! - Pseudo R square from the kernel likelihoods: Cox and Snell 1 - (L0 / L)^(2/N), Nagelkerke
//!   that over 1 - L0^(2/N), McFadden 1 - l / l0.
//! - Goodness of fit on the subpopulations with m (J - 1) - p df; likelihood ratio test of an
//!   effect: the model refitted without it, df the difference in non-redundant parameters.
//! - Classification: each subpopulation goes to its most probable category (the first on a
//!   tie); counts use the case weights.
//! - Stepwise (MODEL with `|`): the effects left of `|` and the intercept stay in the model;
//!   the listed effects enter by the smallest p below PIN (likelihood ratio, or the score
//!   statistic U' I^- U at the current estimates with the new parameters at 0) and leave by the
//!   largest p above POUT (likelihood ratio, or Wald b' C^- b of the effect's parameters), each
//!   on the number of parameters that are not redundant; a tie goes to the effect listed first.
//!   FORWARD only enters, BACKWARD starts from all and only removes, FSTEP enters one and then
//!   removes while it can, BSTEP starts from all, removes while it can and then enters one. The
//!   stepping stops when nothing qualifies or a model would come back. RULE: SINGLE lets an
//!   effect in only with every effect of the list made of a part of its variables, SFACTOR
//!   applies that to effects of factors alone, CONTAINMENT only with every effect it contains
//!   (the same covariates, fewer factors), NONE without conditions; an effect that another
//!   needs cannot leave. MAXEFFECT caps entry (FORWARD, FSTEP) and MINEFFECT removal (BACKWARD,
//!   BSTEP), counting effects without the intercept. Entry p values that underflow to 0 are
//!   ranked by the leading term of log p; a test without a number (NaN) never enters, a Wald
//!   test without one counts as p = 1, and no step leads into or out of a model without a
//!   likelihood (a warning says so). SCALE does not change the stepwise tests.

use crate::crosstabs::{Key, categories, distinct_keys};
use crate::descriptives::{case_weights, number};
use crate::dist::{chi_square_p, ln_gamma, normal_quantile};
use crate::format::category_text;
use crate::glm::{Effect, Part, default_terms, effects_of, ginverse_scaled, intercept_term};
use crate::matrix::{Matrix, inverse, lower_inverse, multiply, transpose};
use crate::npar_tests::text;
use crate::regression::{plain, table};
use crate::{Cell, Engine, Error, Table};
use serde_json::json;
use statscraft_data::{Measure, Values, Variable};
use statscraft_syntax::{
    Nomreg, NomregBase, NomregCriteria, NomregOrder, NomregSave, NomregScale, NomregStepwise,
    StepMethod, StepRule, Term, Value,
};
use std::collections::HashMap;

/// The subpopulations: their design rows (every column, redundant or not) and the counts of
/// each response category.
struct Model {
    effects: Vec<Effect>,
    x: Vec<Vec<f64>>,
    n: Vec<Vec<f64>>,
    base: usize,
    /// The categories with parameters, in category order.
    others: Vec<usize>,
}

struct Fit {
    /// The non-redundant columns.
    cols: Vec<usize>,
    /// The parameters, logit by logit: `b[l * cols.len() + s]`.
    b: Vec<f64>,
    info: Matrix,
    /// The inverse of the information matrix, found on centred and scaled columns and mapped
    /// back (None when it is singular, or when the data are separated).
    cov: Option<Matrix>,
    /// Complete or quasi-complete separation was found: the estimates do not exist.
    separated: bool,
    /// The kernel of the log likelihood.
    ll: f64,
    converged: bool,
    iterations: usize,
    /// The kernel log likelihood and the parameters at iteration 0 and after every accepted
    /// iteration.
    history: Vec<(f64, Vec<f64>)>,
}

impl Fit {
    fn parameters(&self) -> usize {
        self.b.len()
    }

    fn likelihood_ratio(
        &self,
        reduced: &Fit,
        effect: &str,
        warnings: &mut Vec<String>,
    ) -> Option<(f64, f64)> {
        // SINGULAR can retain more columns after an effect is omitted.
        let full = self.parameters();
        let reduced_count = reduced.parameters();
        let Some(df) = full.checked_sub(reduced_count) else {
            warnings.push(format!(
                "NOMREG: no likelihood ratio test for {effect}: the reduced model has {reduced_count} parameters and the full model has {full}"
            ));
            return None;
        };
        Some((2.0 * (self.ll - reduced.ll), df as f64))
    }
}

/// log p_j of every category for one design row.
fn log_probs(row: &[f64], cols: &[usize], b: &[f64], base: usize, others: &[usize]) -> Vec<f64> {
    let q = cols.len();
    let eta: Vec<f64> = (0..others.len())
        .map(|l| {
            cols.iter()
                .enumerate()
                .map(|(s, &c)| row[c] * b[l * q + s])
                .sum()
        })
        .collect();
    let top = eta.iter().copied().fold(0.0_f64, f64::max);
    let log_denominator = ((-top).exp() + eta.iter().map(|e| (e - top).exp()).sum::<f64>()).ln();
    let mut out = vec![0.0; others.len() + 1];
    out[base] = -top - log_denominator;
    for (l, &j) in others.iter().enumerate() {
        out[j] = eta[l] - top - log_denominator;
    }
    out
}

/// The columns of a fit centred (when there is an intercept) and scaled to unit spread, so that
/// the information matrix is well conditioned whatever the size of the values: Newton's steps
/// are the same in either parameterisation, only the rounding differs. `back` maps the
/// parameters of the scaled columns to those of the original ones, `forward` the other way.
struct Rescale {
    back: Matrix,
    forward: Matrix,
}

impl Rescale {
    fn new(model: &Model, cols: &[usize], columns: Vec<WorkingColumn>) -> (Rescale, Model) {
        let q = cols.len();
        let mut back = vec![vec![0.0; q]; q];
        let mut x = model.x.clone();
        for (k, column) in columns.into_iter().enumerate() {
            for (row, value) in x.iter_mut().zip(column.values) {
                row[cols[k]] = value;
            }
            for (i, coefficient) in column.raw {
                back[i][k] += coefficient;
            }
        }
        // Each working column uses itself and earlier columns. Solve the
        // triangle directly even when the change of units is large.
        let forward = transpose(&lower_inverse(&transpose(&back)));
        let scaled = Model {
            effects: model.effects.clone(),
            x,
            n: model.n.clone(),
            base: model.base,
            others: model.others.clone(),
        };
        (Rescale { back, forward }, scaled)
    }

    /// Applies `m` (or its transpose) to each of the logits' blocks of `v`.
    fn blocks(m: &Matrix, v: &[f64], transpose: bool) -> Vec<f64> {
        let q = m.len();
        let mut out = Vec::with_capacity(v.len());
        for block in v.chunks(q) {
            out.extend((0..q).map(|r| {
                block
                    .iter()
                    .enumerate()
                    .map(|(c, value)| if transpose { m[c][r] } else { m[r][c] } * value)
                    .sum::<f64>()
            }));
        }
        out
    }

    fn to_raw(&self, beta: &[f64]) -> Vec<f64> {
        Rescale::blocks(&self.back, beta, false)
    }

    fn to_scaled(&self, b: &[f64]) -> Vec<f64> {
        Rescale::blocks(&self.forward, b, false)
    }

    /// The gradient with respect to the raw parameters from that with respect to the scaled.
    fn raw_gradient(&self, g: &[f64]) -> Vec<f64> {
        Rescale::blocks(&self.forward, g, true)
    }

    fn covariance(&self, cov: &Matrix) -> Matrix {
        let q = self.back.len();
        let size = cov.len();
        let blocks = size / q.max(1);
        let mut t = vec![vec![0.0; size]; size];
        for l in 0..blocks {
            for r in 0..q {
                for c in 0..q {
                    t[l * q + r][l * q + c] = self.back[r][c];
                }
            }
        }
        let left = multiply(&t, cov);
        let tt = transpose(&t);
        multiply(&left, &tt)
    }
}

struct Design {
    cols: Vec<usize>,
    columns: Vec<WorkingColumn>,
}

/// The cross-products with earlier columns just before their respective
/// pivots. Keep both directions to retain the sweep's order of operations.
struct Pivot {
    row: Vec<f64>,
    col: Vec<f64>,
    diagonal: f64,
}

impl Pivot {
    /// Extend the ordered sweep by one column. Only its row, column and
    /// diagonal need updating, since later columns cannot change earlier pivots.
    fn next(
        previous: &[Self],
        columns: &[WorkingColumn],
        values: &[f64],
        weights: &[f64],
    ) -> (Self, f64) {
        let mut row = vec![0.0; previous.len()];
        let mut col = vec![0.0; previous.len()];
        let mut original = 0.0;
        for (i, (&x, &w)) in values.iter().zip(weights).enumerate() {
            if x == 0.0 {
                continue;
            }
            original += w * x * x;
            for (j, other) in columns.iter().enumerate() {
                let y = other.values[i];
                row[j] += w * x * y;
                col[j] += w * y * x;
            }
        }
        let mut diagonal = original;
        for (k, pivot) in previous.iter().enumerate() {
            for (j, earlier) in previous[..k].iter().enumerate() {
                row[k] -= row[j] * pivot.col[j] / earlier.diagonal;
                col[k] -= pivot.row[j] * col[j] / earlier.diagonal;
            }
            diagonal -= row[k] * col[k] / pivot.diagonal;
        }
        (Self { row, col, diagonal }, original)
    }
}

struct WorkingColumn {
    values: Vec<f64>,
    raw: Vec<(usize, f64)>,
}

fn column_value(row: &[f64], cols: &[usize], raw: &[(usize, f64)]) -> f64 {
    raw.iter().map(|&(i, v)| row[cols[i]] * v).sum()
}

impl Model {
    fn categories(&self) -> usize {
        self.others.len() + 1
    }

    fn probs(&self, row: &[f64], cols: &[usize], b: &[f64]) -> Vec<f64> {
        log_probs(row, cols, b, self.base, &self.others)
            .into_iter()
            .map(f64::exp)
            .collect()
    }

    fn log_likelihood(&self, cols: &[usize], b: &[f64]) -> f64 {
        let mut ll = 0.0;
        for (row, counts) in self.x.iter().zip(&self.n) {
            let lp = log_probs(row, cols, b, self.base, &self.others);
            for (n, l) in counts.iter().zip(lp) {
                if *n > 0.0 {
                    ll += n * l;
                }
            }
        }
        ll
    }

    /// The information matrix and the gradient of the log likelihood.
    fn information(&self, cols: &[usize], b: &[f64]) -> (Matrix, Vec<f64>) {
        let q = cols.len();
        let size = self.others.len() * q;
        let mut info = vec![vec![0.0; size]; size];
        let mut g = vec![0.0; size];
        for (row, counts) in self.x.iter().zip(&self.n) {
            let total: f64 = counts.iter().sum();
            if total <= 0.0 {
                continue;
            }
            let p = self.probs(row, cols, b);
            let xs: Vec<f64> = cols.iter().map(|&c| row[c]).collect();
            for (l, &j) in self.others.iter().enumerate() {
                let r = counts[j] - total * p[j];
                for s in 0..q {
                    g[l * q + s] += xs[s] * r;
                }
                for (k, &h) in self.others.iter().enumerate() {
                    let w = total * p[j] * (f64::from(u8::from(l == k)) - p[h]);
                    for s in 0..q {
                        let ws = w * xs[s];
                        if ws == 0.0 {
                            continue;
                        }
                        for t in 0..q {
                            info[l * q + s][k * q + t] += ws * xs[t];
                        }
                    }
                }
            }
        }
        (info, g)
    }

    /// Adding earlier columns leaves the residual pivot unchanged once the
    /// last column is in the same units on both sides. When an indicator
    /// follows its slope, its coefficient in the candidate is the shift.
    fn prefer_combination(
        &self,
        cols: &[usize],
        weights: &[f64],
        centred: bool,
        candidate: &WorkingColumn,
    ) -> bool {
        let last = cols.len() - 1;
        let coefficient = candidate
            .raw
            .iter()
            .find(|&&(i, _)| i == last)
            .expect("current column")
            .1;
        let rows: Vec<_> = self
            .x
            .iter()
            .zip(weights)
            .zip(&candidate.values)
            .filter(|&((_, &w), _)| w > 0.0)
            .map(|((row, &w), &value)| {
                let original = row[cols[last]] * coefficient;
                ([original, value], w)
            })
            .collect();
        let Some(&(anchor, largest_weight)) = rows.iter().max_by(|a, b| a.1.total_cmp(&b.1)) else {
            return false;
        };
        // Use common units before squaring and center the differences from
        // an observed row so a large offset does not hide a small spread.
        let largest = rows
            .iter()
            .fold(0.0_f64, |m, (v, _)| m.max(v[0].abs()).max(v[1].abs()));
        let scale = crate::matrix_functions::unit_scale(largest);
        let total = rows.iter().map(|(_, w)| w / largest_weight).sum::<f64>();
        let squares = |j: usize| {
            let origin = if centred { anchor[j] * scale } else { 0.0 };
            let offsets = rows
                .iter()
                .map(|(v, w)| (v[j] * scale - origin, w / largest_weight));
            let mean = if centred {
                offsets.clone().map(|(x, w)| w * x).sum::<f64>() / total
            } else {
                0.0
            };
            offsets.map(|(x, w)| w * (x - mean).powi(2)).sum::<f64>()
        };
        squares(1) < squares(0)
    }

    /// Each retained indicator supplies one origin. With an intercept the
    /// remaining groups share an origin, even partway through the block.
    fn group_offsets(
        &self,
        cols: &[usize],
        slope: usize,
        group: &[usize],
        centred: bool,
        weights: &[f64],
    ) -> Option<WorkingColumn> {
        let last = cols.len() - 1;
        if group.is_empty() || (slope != last && !group.contains(&last)) {
            return None;
        }
        let other = group.len();
        let mut origins = vec![0.0_f64; other + 1];
        let mut cells = Vec::with_capacity(self.x.len());
        for (row, &w) in self.x.iter().zip(weights) {
            let cell = group
                .iter()
                .position(|&i| row[cols[i]] != 0.0)
                .unwrap_or(other);
            cells.push(cell);
            let x = row[cols[slope]];
            if w > 0.0 && (centred || cell != other) && x.abs() >= origins[cell].abs() {
                origins[cell] = x;
            }
        }
        let reference = origins[other];
        let mut raw = vec![(slope, 1.0)];
        if centred {
            raw.push((0, -reference));
        }
        for (&i, &origin) in group.iter().zip(&origins) {
            raw.push((i, reference - origin));
        }
        // Subtract once per row. Combining the intercept and indicator
        // coefficients first could give a constant group a spurious spread.
        let values = self
            .x
            .iter()
            .zip(cells)
            .map(|(row, cell)| row[cols[slope]] - origins[cell])
            .collect();
        let candidate = WorkingColumn { values, raw };
        self.prefer_combination(cols, weights, centred, &candidate)
            .then_some(candidate)
    }

    /// The last column is the candidate. Only earlier retained columns
    /// have positions, so no change of basis can restore a rejected term.
    fn basis_column(
        &self,
        cols: &[usize],
        position: &[Option<usize>],
        centred: bool,
        weights: &[f64],
    ) -> WorkingColumn {
        let last = cols.len() - 1;
        let current = cols[last];
        let make_column = |raw: Vec<(usize, f64)>| WorkingColumn {
            values: self
                .x
                .iter()
                .map(|row| column_value(row, cols, &raw))
                .collect(),
            raw,
        };
        let indicators: Vec<_> = self
            .effects
            .iter()
            .filter(|e| !e.is_intercept() && e.covariates.is_empty())
            .collect();
        let constant = if centred {
            None
        } else {
            indicators
                .iter()
                .filter_map(|e| e.range().map(|j| position[j]).collect::<Option<Vec<_>>>())
                .min_by_key(|group| group.iter().max().copied())
        };
        for e in self.effects.iter().filter(|e| !e.covariates.is_empty()) {
            let pair = |slope: usize, group: &[usize], complement: bool| {
                if slope != last && !group.contains(&last) {
                    return None;
                }
                // An observed origin makes a constant slope column exactly
                // zero. Use the largest magnitude so the reverse change of
                // basis also works when the slope precedes the indicator.
                let origin = self
                    .x
                    .iter()
                    .map(|row| row[cols[slope]])
                    .max_by(|a, b| a.abs().total_cmp(&b.abs()))
                    .expect("subpopulations");
                if origin != 0.0 {
                    let mut column = vec![(slope, 1.0)];
                    if complement {
                        column.push((0, -origin));
                        column.extend(group.iter().map(|&k| (k, origin)));
                    } else {
                        column.extend(group.iter().map(|&k| (k, -origin)));
                    }
                    let candidate = make_column(column);
                    if self.prefer_combination(cols, weights, centred, &candidate) {
                        return Some(candidate);
                    }
                }
                None
            };
            if e.factors.is_empty() {
                let Some(k) = position[e.start] else {
                    continue;
                };
                for parent in &indicators {
                    if k != last && !parent.range().contains(&current) {
                        continue;
                    }
                    let group: Vec<_> = parent.range().filter_map(|j| position[j]).collect();
                    if centred && group.len() == parent.cells.len() {
                        // The final indicator already equals the intercept minus the others.
                        continue;
                    }
                    if let Some(column) = self.group_offsets(cols, k, &group, centred, weights) {
                        return column;
                    }
                }
                if let Some(group) = &constant
                    && let Some(column) = pair(k, group, false)
                {
                    return column;
                }
                continue;
            }
            // Match on the observed factor levels, even if written in a different order.
            for parent in &indicators {
                if parent.factors.len() != e.factors.len()
                    || !(e.range().contains(&current) || parent.range().contains(&current))
                {
                    continue;
                }
                let Some(order) = parent
                    .factors
                    .iter()
                    .map(|f| e.factors.iter().position(|v| v == f))
                    .collect::<Option<Vec<_>>>()
                else {
                    continue;
                };
                let present: Vec<_> = parent.range().filter_map(|j| position[j]).collect();
                for (j, cell) in e.cells.iter().enumerate() {
                    let Some(slope) = position[e.start + j] else {
                        continue;
                    };
                    if slope != last && !parent.range().contains(&current) {
                        continue;
                    }
                    let key = order.iter().map(|&i| cell[i]).collect::<Vec<_>>();
                    let i = parent
                        .cells
                        .binary_search(&key)
                        .expect("same factor levels");
                    if let Some(group) = position[parent.start + i] {
                        if let Some(column) = pair(slope, &[group], false) {
                            return column;
                        }
                    } else if centred
                        && present.len() + 1 == parent.cells.len()
                        && present.iter().all(|&k| k < slope)
                        && let Some(column) = pair(slope, &present, true)
                    {
                        // A missing indicator is the intercept minus all other
                        // indicators only if every one of them survived.
                        return column;
                    }
                }
            }
            // Without group intercepts we can only center the sum of all
            // group slopes. Leave the other columns as group contrasts.
            if centred
                && e.range().contains(&current)
                && let Some(group) = e.range().map(|j| position[j]).collect::<Option<Vec<_>>>()
            {
                let sum = make_column(group.into_iter().map(|i| (i, 1.0)).collect());
                if self.prefer_combination(cols, weights, centred, &sum) {
                    return sum;
                }
            }
        }
        make_column(vec![(last, 1.0)])
    }

    fn working_column(
        &self,
        cols: &[usize],
        position: &[Option<usize>],
        intercept: bool,
        weights: &[f64],
        total: f64,
    ) -> WorkingColumn {
        let centred = intercept && cols.first() == Some(&0);
        let WorkingColumn {
            mut values,
            mut raw,
        } = self.basis_column(cols, position, centred, weights);
        if centred && cols.len() == 1 {
            return WorkingColumn { values, raw };
        }
        let first = values
            .iter()
            .zip(weights)
            .find(|(_, w)| **w > 0.0)
            .map_or(0.0, |(v, _)| *v);
        let mean = first
            + values
                .iter()
                .zip(weights)
                .map(|(v, w)| w * (v - first))
                .sum::<f64>()
                / total.max(f64::MIN_POSITIVE);
        let origin = if centred { mean } else { 0.0 };
        let spread = (values
            .iter()
            .zip(weights)
            .map(|(v, w)| w * (v - origin).powi(2))
            .sum::<f64>()
            / total.max(f64::MIN_POSITIVE))
        .sqrt();
        let spread = if spread.is_finite() && spread > 0.0 {
            spread
        } else {
            1.0
        };

        if centred {
            raw.push((0, -origin));
        }
        for (_, v) in &mut raw {
            *v /= spread;
        }
        for v in &mut values {
            *v = (*v - origin) / spread;
        }
        WorkingColumn { values, raw }
    }

    /// Keep a fitted prefix for score tests. Rank each new column against
    /// the retained prefix and pass the actual tested basis to the fit.
    fn design(
        &self,
        prefix: &[usize],
        wanted: impl IntoIterator<Item = usize>,
        intercept: bool,
        singular: f64,
    ) -> Design {
        let weights: Vec<f64> = self.n.iter().map(|r| r.iter().sum()).collect();
        let total = weights.iter().sum();
        let mut position = vec![None; self.x[0].len()];
        let mut cols = Vec::new();
        let mut columns = Vec::new();
        let mut pivots = Vec::new();
        for (i, col) in prefix.iter().copied().chain(wanted).enumerate() {
            position[col] = Some(cols.len());
            cols.push(col);
            let column = self.working_column(&cols, &position, intercept, &weights, total);
            let (pivot, original) = Pivot::next(&pivots, &columns, &column.values, &weights);
            if i < prefix.len() || (original > 0.0 && pivot.diagonal > singular * original) {
                columns.push(column);
                pivots.push(pivot);
            } else {
                position[col] = None;
                cols.pop();
            }
        }
        Design { cols, columns }
    }

    /// True when every subpopulation's counts all fall in its most probable category.
    fn perfect(&self, cols: &[usize], b: &[f64]) -> (usize, usize) {
        let mut perfect = 0;
        let mut used = 0;
        for (row, counts) in self.x.iter().zip(&self.n) {
            let total: f64 = counts.iter().sum();
            if total <= 0.0 {
                continue;
            }
            used += 1;
            let p = self.probs(row, cols, b);
            let best = most_probable(&p);
            if counts[best] >= total * (1.0 - 1e-12) {
                perfect += 1;
            }
        }
        (perfect, used)
    }

    fn fit(
        &self,
        design: Design,
        intercept: bool,
        c: &NomregCriteria,
        warnings: &mut Vec<String>,
    ) -> Fit {
        let Design { cols, columns } = design;
        if cols.is_empty() {
            // the null model: every category equally likely, nothing to estimate
            return Fit {
                ll: self.log_likelihood(&cols, &[]),
                cols,
                b: Vec::new(),
                info: Vec::new(),
                cov: Some(Vec::new()),
                separated: false,
                converged: true,
                iterations: 0,
                history: Vec::new(),
            };
        }
        let q = cols.len();
        let l_count = self.others.len();
        let (rescale, scaled) = Rescale::new(self, &cols, columns);
        let model = &scaled;
        let mut raw = vec![0.0; l_count * q];
        if intercept && cols.first() == Some(&0) {
            let totals: Vec<f64> = (0..self.categories())
                .map(|j| self.n.iter().map(|r| r[j]).sum())
                .collect();
            for (l, &j) in self.others.iter().enumerate() {
                if totals[j] > 0.0 && totals[self.base] > 0.0 {
                    raw[l * q] = (totals[j] / totals[self.base]).ln();
                }
            }
        }
        let mut b = rescale.to_scaled(&raw);
        let mut ll = model.log_likelihood(&cols, &b);
        let mut history = vec![(ll, rescale.to_raw(&b))];
        // the gradient criterion is min(LCONVERGE, PCONVERGE), so it is in use only when both
        // are: by default (LCONVERGE 0) the gradient, whose size follows the covariates' units,
        // does not stop the iterations
        let gradient_tolerance =
            (c.lconverge > 0.0 && c.pconverge > 0.0).then(|| c.lconverge.min(c.pconverge));
        let mut converged = false;
        let mut separated = false;
        let mut iterations = 0;
        loop {
            let (info, g) = model.information(&cols, &b);
            if iterations > 0
                && let Some(t) = gradient_tolerance
                && rescale.raw_gradient(&g).iter().all(|v| v.abs() < t)
            {
                converged = true;
                break;
            }
            if iterations >= c.mxiter as usize {
                break;
            }
            let Some((inv, _)) = inverse(&info) else {
                let (perfect, _) = model.perfect(&cols, &b);
                separated = perfect > 0;
                warnings.push(if separated {
                    QUASI_SEPARATION.to_string()
                } else {
                    "NOMREG: the information matrix became singular; the estimates of the last iteration are shown".to_string()
                });
                break;
            };
            let step: Vec<f64> = inv
                .iter()
                .map(|r| r.iter().zip(&g).map(|(a, v)| a * v).sum())
                .collect();
            let mut accepted = None;
            let mut xi = 1.0;
            for _ in 0..c.mxstep.max(1) {
                let candidate: Vec<f64> = b.iter().zip(&step).map(|(v, s)| v + xi * s).collect();
                let lc = model.log_likelihood(&cols, &candidate);
                if lc >= ll - 1e-10 * (1.0 + ll.abs()) {
                    accepted = Some((candidate, lc));
                    break;
                }
                xi /= 2.0;
            }
            iterations += 1;
            let Some((candidate, lc)) = accepted else {
                warnings.push(format!(
                    "NOMREG: the log likelihood did not increase within {} step-halvings at iteration {iterations}; the estimates before it are shown",
                    c.mxstep
                ));
                break;
            };
            let change = rescale
                .to_raw(&b)
                .iter()
                .zip(rescale.to_raw(&candidate))
                .map(|(a, v)| (a - v).abs())
                .fold(0.0_f64, f64::max);
            let ll_change = (lc - ll).abs();
            b = candidate;
            ll = lc;
            history.push((ll, rescale.to_raw(&b)));
            if (c.lconverge > 0.0 && ll_change < c.lconverge)
                || (c.pconverge > 0.0 && change < c.pconverge)
            {
                converged = true;
                break;
            }
            if iterations >= c.chksep as usize {
                let (perfect, used) = model.perfect(&cols, &b);
                if used > 0 && perfect == used {
                    warnings.push(complete_separation(iterations));
                    separated = true;
                    break;
                }
            }
        }
        // the iterations that end on a convergence criterion did not look for separation at
        // their last step (and before CHKSEP not at all): a fit that predicts every
        // subpopulation perfectly has converged only because its likelihood changes less than
        // the criterion, while the estimates grow
        if converged {
            let (perfect, used) = model.perfect(&cols, &b);
            if used > 0 && perfect == used {
                warnings.push(complete_separation(iterations));
                separated = true;
            } else if perfect > 0 && c.lconverge > 0.0 {
                // LCONVERGE can end the iterations while an estimate still runs off to
                // infinity, long before the information matrix turns singular: the iterations
                // without it tell
                let without = NomregCriteria {
                    lconverge: 0.0,
                    ..*c
                };
                if self
                    .fit(
                        self.design(&cols, [], intercept, c.singular),
                        intercept,
                        &without,
                        &mut Vec::new(),
                    )
                    .separated
                {
                    warnings.push(LCONVERGE_SEPARATION.into());
                    separated = true;
                }
            }
        }
        // estimates that do not exist get no standard errors
        let cov = if separated {
            None
        } else {
            let (info_scaled, _) = model.information(&cols, &b);
            inverse(&info_scaled).map(|(inv, _)| rescale.covariance(&inv))
        };
        let (info, _) = self.information(&cols, &rescale.to_raw(&b));
        Fit {
            cols,
            b: rescale.to_raw(&b),
            info,
            cov,
            separated,
            ll,
            converged,
            iterations,
            history,
        }
    }
}

const QUASI_SEPARATION: &str = "NOMREG: quasi-complete separation: some subpopulations are predicted perfectly and the information matrix is singular, so some estimates do not exist; the estimates of the last iteration are shown without standard errors";

const LCONVERGE_SEPARATION: &str = "NOMREG: separation: some subpopulations are predicted perfectly, and when the iterations go on past LCONVERGE their estimates grow without end, so they do not exist; the estimates where LCONVERGE stopped are shown without standard errors";

fn complete_separation(iteration: usize) -> String {
    format!(
        "NOMREG: complete separation at iteration {iteration}: every subpopulation is predicted perfectly, so the estimates do not exist; those of the last iteration are shown without standard errors"
    )
}

/// One step of a stepwise method: the effect entered or removed, the kernel log likelihood
/// of the model after it, and the test that decided.
struct Step {
    entered: bool,
    effect: usize,
    ll: f64,
    chi: f64,
    df: f64,
    p: f64,
}

/// The outcome of a stepwise method: the effects of the starting model and its kernel log
/// likelihood, the steps, and which effects end in the model.
struct Selection {
    start: Vec<usize>,
    start_ll: f64,
    steps: Vec<Step>,
    chosen: Vec<bool>,
}

/// The effects that must be in the model before effect `e` may be, by RULE.
fn required(effects: &[Effect], e: usize, rule: StepRule) -> Vec<usize> {
    let me = &effects[e];
    let sub_multiset = |small: &[usize], big: &[usize]| {
        let mut rest = big.to_vec();
        small
            .iter()
            .all(|x| match rest.iter().position(|y| y == x) {
                Some(at) => {
                    rest.remove(at);
                    true
                }
                None => false,
            })
    };
    (0..effects.len())
        .filter(|&f| f != e && !effects[f].is_intercept())
        .filter(|&f| {
            let other = &effects[f];
            let factors_inside = other.factors.iter().all(|x| me.factors.contains(x));
            let smaller = other.factors.len() + other.covariates.len()
                < me.factors.len() + me.covariates.len();
            match rule {
                StepRule::Single => {
                    factors_inside && sub_multiset(&other.covariates, &me.covariates) && smaller
                }
                StepRule::Sfactor => {
                    me.covariates.is_empty()
                        && other.covariates.is_empty()
                        && factors_inside
                        && smaller
                }
                StepRule::Containment => {
                    other.covariates == me.covariates
                        && me.factors.len() > other.factors.len()
                        && factors_inside
                }
                StepRule::None => false,
            }
        })
        .collect()
}

/// A stepwise method over the effects from `first` on; the earlier ones (and the intercept)
/// stay in the model.
#[allow(clippy::too_many_arguments)]
fn select(
    model: &Model,
    effects: &[Effect],
    first: usize,
    method: StepMethod,
    rules: &NomregStepwise,
    intercept: bool,
    c: &NomregCriteria,
    warnings: &mut Vec<String>,
) -> Selection {
    let count = |set: &[bool]| {
        set.iter()
            .zip(effects)
            .filter(|(on, e)| **on && !e.is_intercept())
            .count()
    };
    let needs: Vec<Vec<usize>> = (0..effects.len())
        .map(|e| required(effects, e, rules.rule))
        .collect();
    let max_effects = rules
        .maxeffect
        .unwrap_or_else(|| effects.iter().filter(|e| !e.is_intercept()).count());
    let mut troubled = false;
    let mut refit = |set: &[bool]| -> Fit {
        let wanted = effects
            .iter()
            .zip(set)
            .filter(|(_, on)| **on)
            .flat_map(|(e, _)| e.range());
        let design = model.design(&[], wanted, intercept, c.singular);
        let mut quiet = Vec::new();
        let fit = model.fit(design, intercept, c, &mut quiet);
        troubled |= !quiet.is_empty() || !fit.converged;
        fit
    };
    let all_in = matches!(method, StepMethod::Backward | StepMethod::Bstep);
    let mut set: Vec<bool> = (0..effects.len()).map(|e| e < first || all_in).collect();
    let mut fit = refit(&set);
    let start: Vec<usize> = (0..effects.len()).filter(|&e| set[e]).collect();
    let start_ll = fit.ll;
    let mut visited = vec![set.clone()];
    let mut steps = Vec::new();
    let l_count = model.others.len();
    let p_of = |chi: f64, df: f64| {
        if chi.is_nan() {
            f64::NAN
        } else if df <= 0.0 {
            1.0
        } else if chi == f64::INFINITY {
            0.0
        } else {
            chi_square_p(chi.max(0.0), df)
        }
    };
    // the best entry: (effect, chi, df, p) with the smallest p, the first on a tie
    let no_number = std::cell::Cell::new(false);
    let capped = matches!(method, StepMethod::Forward | StepMethod::Fstep);
    let entry = |set: &[bool],
                 fit: &Fit,
                 fit_of: &mut dyn FnMut(&[bool]) -> Fit,
                 warnings: &mut Vec<String>| {
        if (capped && count(set) >= max_effects) || !fit.ll.is_finite() {
            return None;
        }
        let mut best: Option<(usize, f64, f64, f64)> = None;
        for e in first..effects.len() {
            if set[e] || !needs[e].iter().all(|&f| set[f]) {
                continue;
            }
            let (chi, df) = if rules.score_entry {
                let Design { cols, columns } =
                    model.design(&fit.cols, effects[e].range(), intercept, c.singular);
                let (q0, q1) = (fit.cols.len(), cols.len());
                if q1 == q0 {
                    // With no new direction the score test has zero df.
                    (0.0, 0.0)
                } else {
                    let mut b = vec![0.0; l_count * q1];
                    for l in 0..l_count {
                        b[l * q1..l * q1 + q0].copy_from_slice(&fit.b[l * q0..(l + 1) * q0]);
                    }
                    // on centred columns of unit spread: the statistic is the same in any
                    // parameterisation, and a covariate far from 0 or in other units keeps its place
                    let (rescale, scaled) = Rescale::new(model, &cols, columns);
                    let (info, g) = scaled.information(&cols, &rescale.to_scaled(&b));
                    let (inv, _) = ginverse_scaled(&info, 1e-10);
                    let score: f64 = (0..g.len())
                        .map(|i| (0..g.len()).map(|j| g[i] * inv[i][j] * g[j]).sum::<f64>())
                        .sum();
                    (score, ((q1 - q0) * l_count) as f64)
                }
            } else {
                let mut more = set.to_vec();
                more[e] = true;
                let bigger = fit_of(&more);
                let Some(test) = bigger.likelihood_ratio(fit, &effects[e].label, warnings) else {
                    continue;
                };
                test
            };
            let p = p_of(chi, df);
            if p.is_nan() {
                no_number.set(true);
                continue;
            }
            // p can underflow to 0 for several effects: compare the leading term of log p then
            let log_p = |chi: f64, df: f64| {
                if chi == f64::INFINITY {
                    f64::NEG_INFINITY
                } else {
                    (df / 2.0 - 1.0) * (chi / 2.0).ln() - chi / 2.0 - ln_gamma(df / 2.0)
                }
            };
            let better = best.is_none_or(|b| {
                p < b.3 || (p == 0.0 && b.3 == 0.0 && log_p(chi, df) < log_p(b.1, b.2))
            });
            if better {
                best = Some((e, chi, df, p));
            }
        }
        best
    };
    // the best removal: (effect, chi, df, p) with the largest p, the first on a tie
    let removal = |set: &[bool],
                   fit: &Fit,
                   fit_of: &mut dyn FnMut(&[bool]) -> Fit,
                   warnings: &mut Vec<String>| {
        let mut best: Option<(usize, f64, f64, f64)> = None;
        // a model without a likelihood cannot be judged: nothing leaves it
        if !fit.ll.is_finite() || fit.b.iter().any(|b| !b.is_finite()) {
            no_number.set(true);
            return None;
        }
        // the covariance of the fit, found on centred columns of unit spread
        let cov = if rules.wald_removal {
            fit.cov
                .clone()
                .unwrap_or_else(|| ginverse_scaled(&fit.info, 1e-10).0)
        } else {
            Vec::new()
        };
        for e in first..effects.len() {
            let needed = (0..effects.len()).any(|f| set[f] && needs[f].contains(&e));
            if !set[e] || needed {
                continue;
            }
            let (chi, df) = if rules.wald_removal {
                let q = fit.cols.len();
                let at: Vec<usize> = (0..l_count)
                    .flat_map(|l| {
                        fit.cols
                            .iter()
                            .enumerate()
                            .filter(|(_, col)| effects[e].range().contains(col))
                            .map(move |(s, _)| l * q + s)
                    })
                    .collect();
                let sub: Matrix = at
                    .iter()
                    .map(|&i| at.iter().map(|&j| cov[i][j]).collect())
                    .collect();
                let (inv, rank) = ginverse_scaled(&sub, 1e-10);
                let b: Vec<f64> = at.iter().map(|&i| fit.b[i]).collect();
                let wald: f64 = (0..b.len())
                    .map(|i| (0..b.len()).map(|j| b[i] * inv[i][j] * b[j]).sum::<f64>())
                    .sum();
                (wald, rank as f64)
            } else {
                let mut fewer = set.to_vec();
                fewer[e] = false;
                let smaller = fit_of(&fewer);
                let Some(test) = fit.likelihood_ratio(&smaller, &effects[e].label, warnings) else {
                    continue;
                };
                // never step into a model whose fit has no likelihood
                if !smaller.ll.is_finite() {
                    no_number.set(true);
                    continue;
                }
                test
            };
            // a removal test without a number counts as p = 1: nothing shows the effect is needed
            let p = p_of(chi, df);
            if p.is_nan() {
                no_number.set(true);
            }
            let p = if p.is_nan() { 1.0 } else { p };
            if best.is_none_or(|b| p > b.3) {
                best = Some((e, chi, df, p));
            }
        }
        best
    };
    // removals while they qualify; false when a model would come back
    let remove_all = |set: &mut Vec<bool>,
                      fit: &mut Fit,
                      steps: &mut Vec<Step>,
                      visited: &mut Vec<Vec<bool>>,
                      refit: &mut dyn FnMut(&[bool]) -> Fit,
                      warnings: &mut Vec<String>,
                      minimum: bool|
     -> bool {
        loop {
            if minimum && count(set) <= rules.mineffect {
                return true;
            }
            let Some((e, chi, df, p)) = removal(set, fit, refit, warnings) else {
                return true;
            };
            if p <= rules.pout {
                return true;
            }
            set[e] = false;
            if visited.contains(set) {
                set[e] = true;
                return false;
            }
            let next = refit(set);
            // never step into a model whose fit has no likelihood
            if !next.ll.is_finite() {
                set[e] = true;
                no_number.set(true);
                // stop removing, but entry may go on
                return true;
            }
            visited.push(set.clone());
            *fit = next;
            steps.push(Step {
                entered: false,
                effect: e,
                ll: fit.ll,
                chi,
                df,
                p,
            });
        }
    };
    loop {
        if all_in {
            let minimum = true;
            if !remove_all(
                &mut set,
                &mut fit,
                &mut steps,
                &mut visited,
                &mut refit,
                warnings,
                minimum,
            ) || method == StepMethod::Backward
            {
                break;
            }
        }
        let Some((e, chi, df, p)) = entry(&set, &fit, &mut refit, warnings) else {
            break;
        };
        if p >= rules.pin {
            break;
        }
        set[e] = true;
        if visited.contains(&set) {
            set[e] = false;
            break;
        }
        let next = refit(&set);
        if !next.ll.is_finite() {
            set[e] = false;
            no_number.set(true);
            break;
        }
        visited.push(set.clone());
        fit = next;
        steps.push(Step {
            entered: true,
            effect: e,
            ll: fit.ll,
            chi,
            df,
            p,
        });
        if method == StepMethod::Fstep
            && !remove_all(
                &mut set,
                &mut fit,
                &mut steps,
                &mut visited,
                &mut refit,
                warnings,
                false,
            )
        {
            break;
        }
    }
    if no_number.get() {
        warnings.push(
            "NOMREG: a stepwise test or fit had no number (a fit broke down); such an effect does not enter, a Wald test without a number counts as p = 1, and no step leads into a model without a likelihood"
                .into(),
        );
    }
    if troubled {
        warnings.push(
            "NOMREG: a model fitted during the stepwise method did not converge cleanly; its tests are approximate"
                .into(),
        );
    }
    Selection {
        start,
        start_ll,
        steps,
        chosen: set,
    }
}

/// The index of the largest probability, the first on a tie.
fn most_probable(p: &[f64]) -> usize {
    let mut best = 0;
    for (j, v) in p.iter().enumerate() {
        if *v > p[best] {
            best = j;
        }
    }
    best
}

fn key_text(variable: &Variable, key: &Key) -> String {
    match key {
        Key::Number(n) => category_text(*n, variable.format()),
        Key::Text(t) => t.trim_end().to_string(),
    }
}

fn trimmed(key: Key) -> Key {
    match key {
        Key::Text(t) => Key::Text(t.trim_end().to_string()),
        other => other,
    }
}

/// The most parameters a model is fitted with (its Hessian is dense).
const MAX_PARAMETERS: usize = 5000;

/// The design columns of the effects: each effect's level combinations among `levels`.
fn place_effects(effects: &mut [Effect], levels: &[Vec<usize>]) -> usize {
    let mut start = 0;
    for e in effects.iter_mut() {
        let mut cells: Vec<Vec<usize>> = levels
            .iter()
            .map(|l| e.factors.iter().map(|&f| l[f]).collect())
            .collect();
        cells.sort();
        cells.dedup();
        e.cells = cells;
        e.start = start;
        start += e.cells.len();
    }
    start
}

/// The design row of a case or subpopulation; None when an effect's level combination has no
/// column.
fn design_row(effects: &[Effect], p: usize, levels: &[usize], cov: &[f64]) -> Option<Vec<f64>> {
    let mut row = vec![0.0; p];
    for e in effects {
        let mine: Vec<usize> = e.factors.iter().map(|&f| levels[f]).collect();
        let at = e.cells.iter().position(|c| *c == mine)?;
        row[e.start + at] = e.covariates.iter().map(|&c| cov[c]).product();
    }
    Some(row)
}

impl Engine {
    pub(crate) fn nomreg(&mut self, command: &Nomreg) -> Result<Vec<Table>, Error> {
        let data = self.active()?;
        let shown = self.shown();
        let c = command.criteria;
        let mut warnings = Vec::new();
        let dependent = data.variable(&command.dependent)?;
        let factor_names = self.expand(&command.factors)?;
        let covariate_names = self.expand(&command.covariates)?;
        let mut seen: Vec<&str> = vec![dependent.name()];
        for n in factor_names.iter().chain(&covariate_names) {
            if seen.iter().any(|s| s.eq_ignore_ascii_case(n)) {
                return Err(Error(format!(
                    "{n} appears more than once among the dependent variable, factors and covariates"
                )));
            }
            seen.push(n);
        }
        let factor_vars: Vec<Variable> = factor_names
            .iter()
            .map(|n| data.variable(n))
            .collect::<Result<_, _>>()?;
        let cov_vars: Vec<Variable> = covariate_names
            .iter()
            .map(|n| data.variable(n))
            .collect::<Result<_, _>>()?;
        if let Some(v) = cov_vars.iter().find(|v| v.is_string()) {
            return Err(Error(format!(
                "NOMREG covariates are numeric, but {} is a string variable",
                v.name()
            )));
        }
        // the subpopulation variables: by default every factor and covariate
        let (sub_factors, sub_covariates): (Vec<usize>, Vec<usize>) = match &command.subpop {
            None => (
                (0..factor_vars.len()).collect(),
                (0..cov_vars.len()).collect(),
            ),
            Some(items) => {
                let mut f = Vec::new();
                let mut cv = Vec::new();
                for name in self.expand(items)? {
                    if let Some(i) = factor_names
                        .iter()
                        .position(|n| n.eq_ignore_ascii_case(&name))
                    {
                        f.push(i);
                    } else if let Some(i) = covariate_names
                        .iter()
                        .position(|n| n.eq_ignore_ascii_case(&name))
                    {
                        cv.push(i);
                    } else {
                        return Err(Error(format!(
                            "SUBPOP names {name}, which is neither a factor nor a covariate of NOMREG"
                        )));
                    }
                }
                (f, cv)
            }
        };
        // the model
        let terms: Vec<Term> = match &command.model {
            // with a stepwise method the left side is the starting model, even when empty
            Some(terms) if !terms.is_empty() || command.stepwise.is_some() => {
                let mut terms = terms.clone();
                if command.intercept {
                    terms.insert(0, intercept_term());
                }
                terms
            }
            _ if command.fullfactorial => {
                default_terms(&factor_names, &covariate_names, command.intercept)
            }
            _ => {
                let mut terms = Vec::new();
                if command.intercept {
                    terms.push(intercept_term());
                }
                for name in covariate_names.iter().chain(&factor_names) {
                    terms.push(Term {
                        variables: vec![name.clone()],
                        label: name.clone(),
                    });
                }
                terms
            }
        };
        let first = effects_of(&terms, &factor_names, &covariate_names)?.len();
        let mut terms = terms;
        if let Some((_, stepped)) = &command.stepwise {
            terms.extend(stepped.iter().cloned());
        }
        let mut effects = effects_of(&terms, &factor_names, &covariate_names)?;
        if let Some((_, stepped)) = &command.stepwise
            && effects.len() - first < stepped.len()
        {
            return Err(Error(
                "NOMREG: an effect of the stepwise method repeats an effect of the model or of its list"
                    .into(),
            ));
        }
        if effects.is_empty() {
            return Err(Error(
                "NOMREG: the model has no effects and no intercept".into(),
            ));
        }
        for e in &effects {
            for &part in &e.parts {
                let inside = match part {
                    Part::Factor(f) => sub_factors.contains(&f),
                    Part::Covariate(v) => sub_covariates.contains(&v),
                };
                if !inside {
                    return Err(Error(format!(
                        "the NOMREG effect {} uses a variable that is not on SUBPOP",
                        e.label
                    )));
                }
            }
        }
        // the cases
        let cases = data.case_count();
        let weights = case_weights(data)?;
        let weight = |k: usize| weights.as_ref().map_or(1.0, |w| w[k]);
        let dep_keys: Vec<Option<Key>> = categories(&dependent, command.include)
            .into_iter()
            .map(|k| k.map(trimmed))
            .collect();
        let factor_keys: Vec<Vec<Option<Key>>> = factor_vars
            .iter()
            .map(|v| {
                categories(v, command.include)
                    .into_iter()
                    .map(|k| k.map(trimmed))
                    .collect()
            })
            .collect();
        let cov_values: Vec<Vec<Option<f64>>> = cov_vars
            .iter()
            .map(|v| {
                let values = match v.values() {
                    Values::Numeric(values) => values,
                    Values::String(_) => unreachable!("checked above"),
                };
                (0..cases)
                    .map(|k| {
                        values
                            .get(k)
                            .filter(|x| command.include || !v.is_user_missing(*x))
                    })
                    .collect()
            })
            .collect();
        let predictors_valid = |k: usize| {
            factor_keys.iter().all(|col| col[k].is_some())
                && cov_values.iter().all(|col| col[k].is_some())
        };
        let mut rows: Vec<usize> = Vec::new();
        let mut missing = 0.0;
        for (k, dep) in dep_keys.iter().enumerate() {
            if weight(k) <= 0.0 {
                continue;
            }
            if dep.is_some() && predictors_valid(k) {
                rows.push(k);
            } else {
                missing += weight(k);
            }
        }
        if rows.is_empty() {
            return Err(Error(
                "NOMREG: no case has valid values on every variable".into(),
            ));
        }
        // the response categories in ORDER
        let mut cats: Vec<Key> =
            distinct_keys(rows.iter().map(|&k| dep_keys[k].as_ref().expect("valid")));
        match command.order {
            NomregOrder::Ascending => cats.sort_by(|a, b| a.compare(b)),
            NomregOrder::Descending => cats.sort_by(|a, b| b.compare(a)),
            NomregOrder::Data => {}
        }
        let j_count = cats.len();
        if j_count < 2 {
            return Err(Error(format!(
                "NOMREG needs at least two categories of {} among the cases used",
                dependent.name()
            )));
        }
        let base = match &command.base {
            NomregBase::First => 0,
            NomregBase::Last => j_count - 1,
            NomregBase::Value(v) => cats
                .iter()
                .position(|key| match (v, key) {
                    (Value::Number(a), Key::Number(b)) => a == b,
                    (Value::String(a), Key::Text(b)) => a.trim_end() == b,
                    (Value::String(a), Key::Number(b)) => {
                        a.trim().parse::<f64>().ok() == Some(*b)
                            || category_text(*b, dependent.format()).trim() == a.trim()
                    }
                    _ => false,
                })
                .ok_or_else(|| {
                    let shown_value = match v {
                        Value::Number(n) => n.to_string(),
                        Value::String(s) => format!("'{s}'"),
                    };
                    Error(format!(
                        "the BASE value {shown_value} is not a category of {} among the cases used",
                        dependent.name()
                    ))
                })?,
        };
        let others: Vec<usize> = (0..j_count).filter(|&j| j != base).collect();
        let category_of = |k: usize| -> Option<usize> {
            let key = dep_keys[k].as_ref()?;
            cats.iter().position(|c| c.compare(key).is_eq())
        };
        // the levels of each factor, ascending
        let mut levels: Vec<Vec<Key>> = Vec::new();
        for col in &factor_keys {
            let mut found: Vec<Key> =
                distinct_keys(rows.iter().map(|&k| col[k].as_ref().expect("valid")));
            found.sort_by(|a, b| a.compare(b));
            levels.push(found);
        }
        let level_of = |f: usize, k: usize| -> Option<usize> {
            let key = factor_keys[f][k].as_ref()?;
            levels[f].binary_search_by(|l| l.compare(key)).ok()
        };
        // the subpopulations
        let mut index: HashMap<Vec<u64>, usize> = HashMap::new();
        let mut members: Vec<usize> = Vec::new();
        let mut subpop_of: Vec<usize> = Vec::with_capacity(rows.len());
        for &k in &rows {
            let key: Vec<u64> = sub_factors
                .iter()
                .map(|&f| level_of(f, k).expect("valid") as u64)
                .chain(
                    sub_covariates
                        .iter()
                        .map(|&v| crate::number_key(cov_values[v][k].expect("valid"))),
                )
                .collect();
            let next = members.len();
            let i = *index.entry(key).or_insert(next);
            if i == next {
                members.push(k);
            }
            subpop_of.push(i);
        }
        let m = members.len();
        let case_levels = |k: usize| -> Option<Vec<usize>> {
            (0..factor_vars.len()).map(|f| level_of(f, k)).collect()
        };
        let case_covs = |k: usize| -> Option<Vec<f64>> {
            (0..cov_vars.len()).map(|v| cov_values[v][k]).collect()
        };
        let subpop_levels: Vec<Vec<usize>> = members
            .iter()
            .map(|&k| case_levels(k).expect("valid"))
            .collect();
        let mut p = place_effects(&mut effects, &subpop_levels);
        // the Hessian holds the square of the parameters: 1,800,000 of them need terabytes
        let parameters = p.saturating_mul(j_count.saturating_sub(1));
        if parameters > MAX_PARAMETERS {
            return Err(Error(format!(
                "NOMREG: the model has {parameters} parameters, more than the {MAX_PARAMETERS} it fits; use fewer levels or fewer effects"
            )));
        }
        let x: Vec<Vec<f64>> = members
            .iter()
            .zip(&subpop_levels)
            .map(|(&k, l)| {
                design_row(&effects, p, l, &case_covs(k).expect("valid")).expect("a column")
            })
            .collect();
        let mut raw = vec![vec![0.0; j_count]; m];
        for (&k, &i) in rows.iter().zip(&subpop_of) {
            raw[i][category_of(k).expect("a category")] += weight(k);
        }
        let n: Vec<Vec<f64>> = raw
            .iter()
            .map(|r| {
                let total: f64 = r.iter().sum();
                r.iter()
                    .map(|&v| {
                        // an empty cell of a subpopulation with cases gets DELTA, every cell BIAS
                        let empty = v == 0.0 && total > 0.0;
                        v + c.bias + if empty { c.delta } else { 0.0 }
                    })
                    .collect()
            })
            .collect();
        let mut model = Model {
            effects: effects.clone(),
            x,
            n,
            base,
            others: others.clone(),
        };
        let effect_label = |e: &Effect| -> String {
            if e.label.contains('(') {
                return e.label.clone();
            }
            e.parts
                .iter()
                .map(|part| match part {
                    Part::Factor(f) => shown.variable(&factor_vars[*f]),
                    Part::Covariate(v) => shown.variable(&cov_vars[*v]),
                })
                .collect::<Vec<_>>()
                .join(" * ")
        };
        let mut selection = None;
        if let Some((method, _)) = &command.stepwise {
            let chosen = select(
                &model,
                &effects,
                first,
                *method,
                &command.step_criteria,
                command.intercept,
                &c,
                &mut warnings,
            );
            let labels: Vec<String> = effects
                .iter()
                .map(|e| {
                    if e.is_intercept() {
                        "Intercept".to_string()
                    } else {
                        effect_label(e)
                    }
                })
                .collect();
            let mut at = 0;
            effects.retain(|_| {
                at += 1;
                chosen.chosen[at - 1]
            });
            p = place_effects(&mut effects, &subpop_levels);
            model.effects.clone_from(&effects);
            model.x = members
                .iter()
                .zip(&subpop_levels)
                .map(|(&k, l)| {
                    design_row(&effects, p, l, &case_covs(k).expect("valid")).expect("a column")
                })
                .collect();
            selection = Some((*method, chosen, labels));
        }
        let l_count = others.len() as f64;
        // the fit
        let all: Vec<usize> = (0..p).collect();
        let design = model.design(&[], all.iter().copied(), command.intercept, c.singular);
        let fit = model.fit(design, command.intercept, &c, &mut warnings);
        if !fit.converged && fit.iterations >= c.mxiter as usize {
            warnings.push(format!(
                "NOMREG: no convergence after {} iterations; the estimates of the last iteration are shown",
                fit.iterations
            ));
        }
        let totals: Vec<f64> = (0..j_count)
            .map(|j| model.n.iter().map(|r| r[j]).sum())
            .collect();
        let big_n: f64 = totals.iter().sum();
        let constant: f64 = model
            .n
            .iter()
            .map(|r| {
                ln_gamma(r.iter().sum::<f64>() + 1.0)
                    - r.iter().map(|v| ln_gamma(v + 1.0)).sum::<f64>()
            })
            .sum();
        let shown_m2ll = |ll: f64| {
            if command.print.kernel {
                -2.0 * ll
            } else {
                -2.0 * (ll + constant)
            }
        };
        let ll0 = if command.intercept {
            totals
                .iter()
                .filter(|&&t| t > 0.0)
                .map(|t| t * (t / big_n).ln())
                .sum::<f64>()
        } else {
            big_n * (1.0 / j_count as f64).ln()
        };
        let parameters = fit.parameters() as f64;
        // goodness of fit
        let mut pearson = 0.0;
        let mut deviance = 0.0;
        for (row, counts) in model.x.iter().zip(&model.n) {
            let total: f64 = counts.iter().sum();
            let prob = model.probs(row, &fit.cols, &fit.b);
            for (o, pr) in counts.iter().zip(&prob) {
                let e = total * pr;
                if e > 0.0 {
                    pearson += (o - e).powi(2) / e;
                }
                if *o > 0.0 {
                    deviance += 2.0 * o * (o / e).ln();
                }
            }
        }
        let fit_df = m as f64 * l_count - parameters;
        let kappa = match command.scale {
            NomregScale::Value(v) => v,
            NomregScale::Pearson if fit_df > 0.0 => pearson / fit_df,
            NomregScale::Deviance if fit_df > 0.0 => deviance / fit_df,
            _ => {
                warnings
                    .push("NOMREG: the goodness-of-fit df are not above 0, so SCALE uses 1".into());
                1.0
            }
        };
        let cov: Option<Matrix> = fit.cov.as_ref().map(|inv| {
            inv.iter()
                .map(|r| r.iter().map(|v| v * kappa).collect())
                .collect()
        });
        if cov.is_none() && !fit.separated {
            warnings.push(
                "NOMREG: the information matrix is singular, so the standard errors are not shown"
                    .into(),
            );
        }
        // texts
        let dep_text = shown.variable(&dependent);
        let cat_label = |j: usize| shown.value(&dependent, &cats[j]);
        let col_name = |col: usize| -> String {
            let e = effects
                .iter()
                .find(|e| e.range().contains(&col))
                .expect("an effect");
            if e.is_intercept() {
                return "Intercept".into();
            }
            let cell = &e.cells[col - e.start];
            let mut f_at = 0;
            e.parts
                .iter()
                .map(|part| match part {
                    Part::Factor(f) => {
                        let level = cell[f_at];
                        f_at += 1;
                        format!(
                            "[{}={}]",
                            factor_vars[*f].name(),
                            key_text(&factor_vars[*f], &levels[*f][level])
                        )
                    }
                    Part::Covariate(v) => cov_vars[*v].name().to_string(),
                })
                .collect::<Vec<_>>()
                .join(" * ")
        };
        let print = command.print;
        let mut tables = Vec::new();
        if print.cps {
            tables.push(case_summary(
                &dep_text,
                &dependent,
                &cats,
                &factor_vars,
                &levels,
                &rows,
                &weight,
                &category_of,
                &level_of,
                missing,
                &raw,
                &shown,
            ));
        }
        let kernel_note = if print.kernel {
            " The -2 log likelihoods are the kernel, without the multinomial constant."
        } else {
            ""
        };
        if let Some((method, chosen, labels)) = &selection
            && print.step
        {
            let mut columns = plain(&["Model", "Action", "Effect(s)"]);
            columns.push(("Model Fitting Criteria".into(), "-2 Log Likelihood".into()));
            for name in ["Chi-Square", "df", "Sig."] {
                columns.push(("Effect Selection Tests".into(), name.into()));
            }
            let start: Vec<&str> = chosen.start.iter().map(|&e| labels[e].as_str()).collect();
            let mut rows = vec![vec![
                Cell::Number(0.0),
                text("Entered"),
                text(if start.is_empty() {
                    "(none)".to_string()
                } else {
                    start.join(", ")
                }),
                number(Some(shown_m2ll(chosen.start_ll))),
                Cell::Empty,
                Cell::Empty,
                Cell::Empty,
            ]];
            for (k, step) in chosen.steps.iter().enumerate() {
                rows.push(vec![
                    Cell::Number((k + 1) as f64),
                    text(if step.entered { "Entered" } else { "Removed" }),
                    text(labels[step.effect].clone()),
                    number(Some(shown_m2ll(step.ll))),
                    number(Some(step.chi)),
                    Cell::Number(step.df),
                    number(Some(step.p)),
                ]);
            }
            let rules = &command.step_criteria;
            let name = match method {
                StepMethod::Backward => "Backward Entry",
                StepMethod::Forward => "Forward Entry",
                StepMethod::Bstep => "Backward Stepwise",
                StepMethod::Fstep => "Forward Stepwise",
            };
            let entry = if rules.score_entry {
                "the score statistic"
            } else {
                "the likelihood ratio"
            };
            let removal = if rules.wald_removal {
                "the Wald statistic"
            } else {
                "the likelihood ratio"
            };
            tables.push(table(
                "Step Summary",
                1,
                columns,
                rows,
                Some(format!(
                    "Stepwise method: {name}. An effect enters by {entry} (p below {}) and leaves by {removal} (p above {}).{kernel_note}",
                    rules.pin, rules.pout
                )),
            ));
        }
        let ic_columns = |rows_aic: bool| -> Vec<(String, String)> {
            let group = "Model Fitting Criteria".to_string();
            let mut cols = Vec::new();
            if print.ic {
                let suffix = if rows_aic { " of Reduced Model" } else { "" };
                cols.push((group.clone(), format!("AIC{suffix}")));
                cols.push((group.clone(), format!("BIC{suffix}")));
            }
            cols.push((
                group,
                format!(
                    "-2 Log Likelihood{}",
                    if rows_aic { " of Reduced Model" } else { "" }
                ),
            ));
            for name in ["Chi-Square", "df", "Sig."] {
                cols.push(("Likelihood Ratio Tests".into(), name.into()));
            }
            cols
        };
        let criteria_cells = |m2ll: f64, k: f64| -> Vec<Cell> {
            let mut out = Vec::new();
            if print.ic {
                out.push(number(Some(m2ll + 2.0 * k)));
                out.push(number(Some(m2ll + k * big_n.ln())));
            }
            out.push(number(Some(m2ll)));
            out
        };
        if let Some(every) = print.history {
            // iteration 0, every n-th one and always the last, for the final model
            let q = fit.cols.len();
            let mut columns = plain(&["Iteration", "-2 Log Likelihood"]);
            for &j in &others {
                for &col in &fit.cols {
                    columns.push((cat_label(j), col_name(col)));
                }
            }
            let last = fit.history.len().saturating_sub(1);
            let rows: Vec<Vec<Cell>> = fit
                .history
                .iter()
                .enumerate()
                .filter(|&(i, _)| i % every as usize == 0 || i == last)
                .map(|(i, (ll, b))| {
                    let mut row = vec![Cell::Number(i as f64), number(Some(shown_m2ll(*ll)))];
                    row.extend((0..others.len() * q).map(|at| number(b.get(at).copied())));
                    row
                })
                .collect();
            let note = if fit.converged {
                "The iterations stopped because a convergence criterion was met."
            } else {
                "The iterations stopped before a convergence criterion was met."
            };
            tables.push(table(
                "Iteration History",
                1,
                columns,
                rows,
                Some(format!(
                    "The parameters are those of the final model. {note}{kernel_note}"
                )),
            ));
        }
        // IC needs a table for the AIC and BIC of the final model: this one, even without MFI
        if print.mfi || print.ic {
            let mut columns = plain(&["Model"]);
            columns.extend(ic_columns(false));
            let initial_k = if command.intercept { l_count } else { 0.0 };
            let mut first = vec![text(if command.intercept {
                "Intercept Only"
            } else {
                "Null"
            })];
            first.extend(criteria_cells(shown_m2ll(ll0), initial_k));
            first.extend([Cell::Empty, Cell::Empty, Cell::Empty]);
            let chi = 2.0 * (fit.ll - ll0);
            let df = parameters - initial_k;
            let mut last = vec![text("Final")];
            last.extend(criteria_cells(shown_m2ll(fit.ll), parameters));
            last.push(number(Some(chi)));
            last.push(Cell::Number(df));
            last.push(number((df > 0.0).then(|| chi_square_p(chi.max(0.0), df))));
            tables.push(table(
                "Model Fitting Information",
                1,
                columns,
                vec![first, last],
                Some(kernel_note.trim().to_string()).filter(|s| !s.is_empty()),
            ));
        }
        if print.fit {
            let row = |name: &str, v: f64| {
                vec![
                    text(name),
                    number(Some(v)),
                    Cell::Number(fit_df),
                    number((fit_df > 0.0).then(|| chi_square_p(v, fit_df))),
                ]
            };
            tables.push(table(
                "Goodness-of-Fit",
                1,
                plain(&["", "Chi-Square", "df", "Sig."]),
                vec![row("Pearson", pearson), row("Deviance", deviance)],
                None,
            ));
        }
        if print.summary {
            let cox_snell = 1.0 - (2.0 * (ll0 - fit.ll) / big_n).exp();
            let nagelkerke = cox_snell / (1.0 - (2.0 * ll0 / big_n).exp());
            let mcfadden = 1.0 - fit.ll / ll0;
            tables.push(table(
                "Pseudo R-Square",
                1,
                plain(&["", "Value"]),
                vec![
                    vec![text("Cox and Snell"), number(Some(cox_snell))],
                    vec![text("Nagelkerke"), number(Some(nagelkerke))],
                    vec![text("McFadden"), number(Some(mcfadden))],
                ],
                None,
            ));
        }
        if print.lrt {
            let mut columns = plain(&["Effect"]);
            columns.extend(ic_columns(true));
            let mut out = Vec::new();
            for e in effects.iter().filter(|e| !e.is_intercept()) {
                let wanted = all.iter().copied().filter(|c| !e.range().contains(c));
                let design = model.design(&[], wanted, command.intercept, c.singular);
                let mut sub_warnings = Vec::new();
                let reduced = model.fit(design, command.intercept, &c, &mut sub_warnings);
                let label = effect_label(e);
                let test = fit.likelihood_ratio(&reduced, &label, &mut warnings);
                let mut row = vec![text(label.clone())];
                row.extend(criteria_cells(
                    shown_m2ll(reduced.ll),
                    reduced.parameters() as f64,
                ));
                if let Some((chi, df)) = test {
                    row.push(number(Some(chi)));
                    row.push(Cell::Number(df));
                    row.push(number((df > 0.0).then(|| chi_square_p(chi.max(0.0), df))));
                } else {
                    row.extend([Cell::Empty, Cell::Empty, Cell::Empty]);
                }
                out.push(row);
                if !sub_warnings.is_empty() || !reduced.converged {
                    let note = if test.is_some() {
                        "; its likelihood ratio test is approximate"
                    } else {
                        ""
                    };
                    warnings.push(format!(
                        "NOMREG: the model without {label} did not converge cleanly{note}"
                    ));
                }
            }
            tables.push(table(
                "Likelihood Ratio Tests",
                1,
                columns,
                out,
                Some(format!(
                    "The chi-square is the -2 log likelihood of the reduced model minus that of the final model. The reduced model leaves the effect out; the test asks whether all its parameters are 0.{kernel_note}"
                )),
            ));
        }
        // what pooling over imputations needs: each estimated parameter and its variance
        let mut pool = Vec::new();
        for (l, &j) in others.iter().enumerate() {
            for (s, &col) in fit.cols.iter().enumerate() {
                let at = l * fit.cols.len() + s;
                pool.push(crate::pooling::PoolItem::Estimate {
                    title: "Pooled Parameter Estimates".into(),
                    heads: vec![dep_text.clone(), String::new()],
                    label: vec![text(cat_label(j)), text(col_name(col))],
                    // like the main table, the intercept has no Exp(B)
                    kind: if effects[0].is_intercept() && col == 0 {
                        crate::pooling::Kind::TestExpHidden { name: "B" }
                    } else {
                        crate::pooling::Kind::Test {
                            name: "B",
                            exp: true,
                        }
                    },
                    q: fit.b[at],
                    u: cov.as_ref().map_or(f64::NAN, |v| v[at][at]),
                });
            }
        }
        if print.parameter {
            let z = normal_quantile(0.5 + c.cin / 200.0);
            let interval = format!("{}% Confidence Interval for Exp(B)", trim_number(c.cin));
            let mut columns = plain(&[&dep_text, ""]);
            columns.extend(plain(&["B", "Std. Error", "Wald", "df", "Sig.", "Exp(B)"]));
            columns.push((interval.clone(), "Lower Bound".into()));
            columns.push((interval, "Upper Bound".into()));
            let q = fit.cols.len();
            let mut out = Vec::new();
            let mut any_redundant = false;
            for (l, &j) in others.iter().enumerate() {
                for col in 0..p {
                    let header = if col == 0 {
                        text(cat_label(j))
                    } else {
                        Cell::Empty
                    };
                    let name = col_name(col);
                    let Some(s) = fit.cols.iter().position(|&cc| cc == col) else {
                        any_redundant = true;
                        out.push(vec![
                            header,
                            text(name),
                            Cell::Number(0.0),
                            Cell::Empty,
                            Cell::Empty,
                            Cell::Number(0.0),
                            Cell::Empty,
                            Cell::Empty,
                            Cell::Empty,
                            Cell::Empty,
                        ]);
                        continue;
                    };
                    let at = l * q + s;
                    let b = fit.b[at];
                    let se = cov.as_ref().map(|v| v[at][at].sqrt());
                    let wald = se.map(|se| (b / se).powi(2));
                    let intercept = effects[0].is_intercept() && col == 0;
                    out.push(vec![
                        header,
                        text(name),
                        number(Some(b)),
                        number(se),
                        number(wald),
                        Cell::Number(1.0),
                        number(wald.map(|w| chi_square_p(w, 1.0))),
                        number((!intercept).then(|| b.exp())),
                        number(se.filter(|_| !intercept).map(|se| (b - z * se).exp())),
                        number(se.filter(|_| !intercept).map(|se| (b + z * se).exp())),
                    ]);
                }
            }
            let mut caption = format!("The reference category is: {}.", cat_label(base));
            if any_redundant {
                caption.push_str(" A parameter of 0 with df 0 is redundant and set to 0.");
            }
            tables.push(table("Parameter Estimates", 2, columns, out, Some(caption)));
        }
        // TEST: linear combinations of the parameters, tested for each logit and for all together.
        // The manual has TEST ignored with a stepwise method (the two exclude each other): the
        // effects it names may not be in the model the method ends with.
        let tests = if command.stepwise.is_some() {
            if !command.tests.is_empty() {
                warnings.push(
                    "NOMREG: TEST is ignored, as it is with a stepwise method on MODEL".into(),
                );
            }
            &[][..]
        } else {
            &command.tests[..]
        };
        for (n, test) in tests.iter().enumerate() {
            let title = test
                .label
                .clone()
                .unwrap_or_else(|| format!("Custom Hypothesis Test {}", n + 1));
            let Some(cov) = &cov else {
                warnings.push(if fit.separated {
                    format!(
                        "NOMREG: TEST {title} is not run: the data are separated, so the estimates have no covariance matrix"
                    )
                } else {
                    format!(
                        "NOMREG: TEST {title} needs the covariance matrix, which is singular, and is not run"
                    )
                });
                continue;
            };
            // each row over every column of the model, redundant ones included
            let mut rows: Vec<Vec<f64>> = Vec::new();
            for row in &test.rows {
                let mut l = vec![0.0; p];
                for (effect, values) in row {
                    let range = match effect {
                        None => 0..p,
                        Some(term) if term.variables.is_empty() => {
                            match effects.iter().find(|e| e.is_intercept()) {
                                Some(e) => e.range(),
                                None => {
                                    return Err(Error(
                                        "NOMREG: TEST names INTERCEPT, but the model has none"
                                            .into(),
                                    ));
                                }
                            }
                        }
                        Some(term) => {
                            let wanted = effects_of(
                                std::slice::from_ref(term),
                                &factor_names,
                                &covariate_names,
                            )?;
                            let target = &wanted[0];
                            let mut want = target.factors.clone();
                            want.sort_unstable();
                            let found = effects.iter().find(|e| {
                                let mut have = e.factors.clone();
                                have.sort_unstable();
                                have == want && e.covariates == target.covariates
                            });
                            match found {
                                Some(e) => e.range(),
                                None => {
                                    return Err(Error(format!(
                                        "NOMREG: TEST names {}, which is not an effect of the model",
                                        term.label
                                    )));
                                }
                            }
                        }
                    };
                    if values.len() != range.len() {
                        return Err(Error(format!(
                            "NOMREG: TEST gives {} coefficients where {} parameters are expected",
                            values.len(),
                            range.len()
                        )));
                    }
                    for (j, v) in range.zip(values) {
                        l[j] += v;
                    }
                }
                rows.push(l);
            }
            // shortcut: coefficients on redundant parameters are dropped (they are fixed at 0)
            // with no estimability check; check estimability if users test those parameters.
            let q = fit.cols.len();
            let logits = others.len();
            // L restricted to the parameters that are estimated, for one logit
            let restricted: Vec<Vec<f64>> = rows
                .iter()
                .map(|r| fit.cols.iter().map(|&col| r[col]).collect())
                .collect();
            if restricted.iter().any(|r| r.iter().all(|v| *v == 0.0)) {
                warnings.push(format!(
                    "NOMREG: a row of TEST {title} has no coefficient on an estimated parameter and is not tested"
                ));
            }
            let constants: Vec<f64> = (0..rows.len())
                .map(|r| test.constants.get(r).copied().unwrap_or(0.0))
                .collect();
            // the Wald chi-square of a stack of rows over the parameters of some logits
            let wald = |logit_set: &[usize]| -> (f64, usize) {
                let width = logit_set.len() * q;
                let l: Vec<Vec<f64>> = (0..rows.len() * logit_set.len())
                    .map(|i| {
                        let (slot, r) = (i / rows.len(), i % rows.len());
                        let mut line = vec![0.0; width];
                        line[slot * q..slot * q + q].copy_from_slice(&restricted[r]);
                        line
                    })
                    .collect();
                let index = |i: usize| logit_set[i / q] * q + i % q;
                let d: Vec<f64> = l
                    .iter()
                    .enumerate()
                    .map(|(i, line)| {
                        let est: f64 = (0..width).map(|j| line[j] * fit.b[index(j)]).sum();
                        est - constants[i % rows.len()]
                    })
                    .collect();
                let lc: Matrix = l
                    .iter()
                    .map(|line| {
                        (0..width)
                            .map(|j| (0..width).map(|a| line[a] * cov[index(a)][index(j)]).sum())
                            .collect()
                    })
                    .collect();
                let lcl: Matrix = lc
                    .iter()
                    .map(|x: &Vec<f64>| {
                        l.iter()
                            .map(|y| x.iter().zip(y).map(|(a, b)| a * b).sum())
                            .collect()
                    })
                    .collect();
                let (inv, rank) = ginverse_scaled(&lcl, 1e-10);
                let statistic: f64 = (0..d.len())
                    .map(|i| (0..d.len()).map(|j| d[i] * inv[i][j] * d[j]).sum::<f64>())
                    .sum();
                (statistic, rank)
            };
            let mut body = Vec::new();
            for (slot, &j) in others.iter().enumerate() {
                let (statistic, df) = wald(&[slot]);
                body.push(vec![
                    text(cat_label(j)),
                    number(Some(statistic)),
                    Cell::Number(df as f64),
                    number((df > 0).then(|| chi_square_p(statistic.max(0.0), df as f64))),
                ]);
            }
            let all: Vec<usize> = (0..logits).collect();
            let (statistic, df) = wald(&all);
            body.push(vec![
                text("All logits"),
                number(Some(statistic)),
                Cell::Number(df as f64),
                number((df > 0).then(|| chi_square_p(statistic.max(0.0), df as f64))),
            ]);
            tables.push(table(
                &title,
                1,
                plain(&[&dep_text, "Wald", "df", "Sig."]),
                body,
                Some(format!(
                    "{} linear combination(s) of the parameters tested for each logit and for all logits together; the reference category is {}.",
                    rows.len(),
                    cat_label(base)
                )),
            ));
        }
        let names: Vec<String> = others
            .iter()
            .flat_map(|&j| fit.cols.iter().map(move |&col| (j, col)))
            .map(|(j, col)| format!("{}: {}", cat_label(j), col_name(col)))
            .collect();
        for (wanted, title, correlation) in [
            (print.covb, "Asymptotic Covariance Matrix", false),
            (print.corb, "Asymptotic Correlation Matrix", true),
        ] {
            if !wanted {
                continue;
            }
            let Some(v) = &cov else { continue };
            let mut columns = plain(&[""]);
            columns.extend(names.iter().map(|n| (String::new(), n.clone())));
            let out = (0..names.len())
                .map(|a| {
                    let mut row = vec![text(names[a].clone())];
                    row.extend((0..names.len()).map(|b| {
                        let value = if correlation {
                            v[a][b] / (v[a][a] * v[b][b]).sqrt()
                        } else {
                            v[a][b]
                        };
                        number(Some(value))
                    }));
                    row
                })
                .collect();
            tables.push(table(title, 1, columns, out, None));
        }
        let predicted: Vec<usize> = model
            .x
            .iter()
            .map(|row| most_probable(&model.probs(row, &fit.cols, &fit.b)))
            .collect();
        if print.classtable {
            let mut counts = vec![vec![0.0; j_count]; j_count];
            for (i, r) in raw.iter().enumerate() {
                for (j, v) in r.iter().enumerate() {
                    counts[j][predicted[i]] += v;
                }
            }
            let total: f64 = counts.iter().flatten().sum();
            let mut columns = plain(&["Observed"]);
            for j in 0..j_count {
                columns.push(("Predicted".into(), cat_label(j)));
            }
            columns.push(("Predicted".into(), "Percent Correct".into()));
            let mut out = Vec::new();
            for (j, row_counts) in counts.iter().enumerate() {
                let row_total: f64 = row_counts.iter().sum();
                let mut row = vec![text(cat_label(j))];
                row.extend(row_counts.iter().map(|&v| Cell::Number(v)));
                row.push(number(
                    (row_total > 0.0).then(|| 100.0 * row_counts[j] / row_total),
                ));
                out.push(row);
            }
            let correct: f64 = (0..j_count).map(|j| counts[j][j]).sum();
            let mut row = vec![text("Overall Percentage")];
            row.extend((0..j_count).map(|j| {
                let column: f64 = counts.iter().map(|r| r[j]).sum();
                number((total > 0.0).then(|| 100.0 * column / total))
            }));
            row.push(number((total > 0.0).then(|| 100.0 * correct / total)));
            out.push(row);
            tables.push(table("Classification", 1, columns, out, None));
        }
        if print.cellprob {
            // per subpopulation and response category: the observed and predicted count and
            // proportion, the raw and the standardized residual of the Algorithms manual
            let mut columns = plain(&["Subpopulation", "Response"]);
            for (group, name) in [
                ("Frequency", "Observed"),
                ("Frequency", "Predicted"),
                ("Proportion", "Observed"),
                ("Proportion", "Predicted"),
                ("Residual", "Raw"),
                ("Residual", "Standardized"),
            ] {
                columns.push((group.into(), name.into()));
            }
            let mut out = Vec::new();
            for (i, &k) in members.iter().enumerate() {
                let probs = model.probs(&model.x[i], &fit.cols, &fit.b);
                let total: f64 = raw[i].iter().sum();
                let mut label: Vec<String> = Vec::new();
                for &f in &sub_factors {
                    let level = subpop_levels[i][f];
                    label.push(format!(
                        "{}={}",
                        factor_vars[f].name(),
                        key_text(&factor_vars[f], &levels[f][level])
                    ));
                }
                for &v in &sub_covariates {
                    let value = cov_values[v][k].expect("valid");
                    label.push(format!(
                        "{}={}",
                        cov_vars[v].name(),
                        category_text(value, cov_vars[v].format())
                    ));
                }
                let label = label.join(", ");
                for (j, &pi) in probs.iter().enumerate() {
                    let observed = raw[i][j];
                    let predicted = total * pi;
                    let spread = (total * pi * (1.0 - pi)).sqrt();
                    out.push(vec![
                        if j == 0 {
                            text(label.clone())
                        } else {
                            Cell::Empty
                        },
                        text(cat_label(j)),
                        Cell::Number(observed),
                        number(Some(predicted)),
                        number((total > 0.0).then(|| observed / total)),
                        number(Some(pi)),
                        number(Some(observed - predicted)),
                        number((spread > 0.0).then(|| (observed - predicted) / spread)),
                    ]);
                }
            }
            tables.push(table(
                "Observed and Predicted Frequencies",
                2,
                columns,
                out,
                None,
            ));
        }
        if print.association {
            if j_count != 2 {
                warnings.push(format!(
                    "NOMREG: ASSOCIATION needs a dependent variable with two categories; {dep_text} has {j_count}"
                ));
            } else {
                // s is the predicted probability of the category that is not the base, cut to
                // 1/500; a pair is made of one case of each category
                let other = others[0];
                let score: Vec<f64> = model
                    .x
                    .iter()
                    .map(|row| (500.0 * model.probs(row, &fit.cols, &fit.b)[other]).floor() / 500.0)
                    .collect();
                let (mut concordant, mut discordant, mut tied) = (0.0, 0.0, 0.0);
                for (a, ra) in raw.iter().enumerate() {
                    for (b, rb) in raw.iter().enumerate() {
                        let pairs = ra[base] * rb[other];
                        match score[a].total_cmp(&score[b]) {
                            std::cmp::Ordering::Less => concordant += pairs,
                            std::cmp::Ordering::Greater => discordant += pairs,
                            std::cmp::Ordering::Equal => tied += pairs,
                        }
                    }
                }
                let total_pairs = concordant + discordant + tied;
                let n: f64 = raw.iter().flatten().sum();
                let share = |v: f64| number((total_pairs > 0.0).then(|| 100.0 * v / total_pairs));
                let ratio = |top: f64, bottom: f64| number((bottom > 0.0).then(|| top / bottom));
                let rows = vec![
                    vec![
                        text("Concordant Pairs"),
                        Cell::Number(concordant),
                        share(concordant),
                    ],
                    vec![
                        text("Discordant Pairs"),
                        Cell::Number(discordant),
                        share(discordant),
                    ],
                    vec![text("Tied Pairs"), Cell::Number(tied), share(tied)],
                    vec![
                        text("Total Pairs"),
                        Cell::Number(total_pairs),
                        share(total_pairs),
                    ],
                    vec![
                        text("Somers' D"),
                        ratio(concordant - discordant, total_pairs),
                        Cell::Empty,
                    ],
                    vec![
                        text("Goodman and Kruskal's Gamma"),
                        ratio(concordant - discordant, concordant + discordant),
                        Cell::Empty,
                    ],
                    vec![
                        text("Kendall's Tau-a"),
                        ratio(2.0 * (concordant - discordant), n * (n - 1.0)),
                        Cell::Empty,
                    ],
                    vec![
                        text("Concordance Index C"),
                        ratio(
                            concordant + (total_pairs - concordant - discordant) / 2.0,
                            total_pairs,
                        ),
                        Cell::Empty,
                    ],
                ];
                tables.push(table(
                    "Measures of Monotone Association",
                    1,
                    plain(&["", "Value", "Percent"]),
                    rows,
                    Some(format!(
                        "Pairs of cases with different observed categories; a pair is concordant when the case of {} has the higher predicted probability of it. Probabilities are cut to 1/500 first.",
                        cat_label(other)
                    )),
                ));
            }
        }
        let save_plan = SavePlan {
            command,
            effects: &effects,
            p,
            fit: &fit,
            model: &model,
            cats: &cats,
            dependent: &dependent,
            case_levels: &case_levels,
            case_covs: &case_covs,
            category_of: &category_of,
            cases,
            dep_text: &dep_text,
        };
        // OUTFILE: our own JSON model file, the estimates of each logit against the reference
        // category in table order (a redundant one 0), and for MODEL the covariance matrix of
        // the estimated ones, logit by logit
        let mut model_files: Vec<(String, serde_json::Value)> = Vec::new();
        let requested = [
            (&command.model_file, true),
            (&command.parameter_file, false),
        ];
        if requested.iter().any(|(file, _)| file.is_some()) && self.split_group.is_some() {
            warnings.push("NOMREG: OUTFILE is not written under SPLIT FILE".into());
        } else {
            for (file, with_covariance) in requested {
                let Some(file) = file else { continue };
                let q = fit.cols.len();
                let logits: Vec<serde_json::Value> = others
                    .iter()
                    .enumerate()
                    .map(|(l, &j)| {
                        let parameters: Vec<serde_json::Value> = (0..p)
                            .map(|col| {
                                let at = fit.cols.iter().position(|&cc| cc == col);
                                json!({
                                    "name": col_name(col),
                                    "estimate": at.map_or(0.0, |s| fit.b[l * q + s]),
                                    "redundant": at.is_none(),
                                })
                            })
                            .collect();
                        json!({
                            "category": key_text(&dependent, &cats[j]),
                            "parameters": parameters,
                        })
                    })
                    .collect();
                let mut model = json!({
                    "format": "statscraft-nomreg-model",
                    "version": 1,
                    "dependent": dependent.name(),
                    "factors": factor_names,
                    "covariates": covariate_names,
                    "intercept": command.intercept,
                    "reference": key_text(&dependent, &cats[base]),
                    "logits": logits,
                });
                if with_covariance {
                    model["covariance"] = json!(cov);
                }
                model_files.push((file.clone(), model));
            }
        }
        let save = if command.save.is_empty() {
            None
        } else {
            Some(save_plan.columns())
        };
        for w in warnings {
            self.warn(w);
        }
        for (file, model) in &model_files {
            self.write_json("NOMREG", file, "model", model)?;
        }
        if let Some(items) = self.pool_items.as_mut() {
            items.extend(pool);
        }
        if let Some(columns) = save {
            self.save_nomreg(columns)?;
        }
        Ok(tables)
    }

    fn save_nomreg(&mut self, columns: Vec<SaveColumn>) -> Result<(), Error> {
        self.all_or_nothing(|engine| {
            let data = engine.active_mut()?;
            for column in columns {
                let name = match column.name {
                    Some(name) => name,
                    None => {
                        let mut n = 1;
                        while data
                            .variable_index(&format!("{}_{n}", column.root))
                            .is_some()
                        {
                            n += 1;
                        }
                        format!("{}_{n}", column.root)
                    }
                };
                if data.variable_index(&name).is_some() {
                    return Err(Error(format!(
                        "NOMREG /SAVE: variable {name} already exists"
                    )));
                }
                match column.values {
                    SaveValues::Numbers(values, format, measure) => {
                        data.set_numeric_values(&name, values)?;
                        data.set_format(&name, format)?;
                        data.set_measure(&name, measure)?;
                    }
                    SaveValues::Texts(values) => {
                        let width = values.iter().map(String::len).max().unwrap_or(1).max(1);
                        data.set_string_values(&name, width, values)?;
                    }
                }
                data.set_variable_label(&name, Some(&column.label))?;
            }
            Ok(())
        })
    }
}

/// A number such as 95 or 97.5 without trailing zeros.
fn trim_number(v: f64) -> String {
    let s = format!("{v}");
    s.trim_end_matches(".0").to_string()
}

enum SaveValues {
    Numbers(Vec<Option<f64>>, &'static str, Measure),
    Texts(Vec<String>),
}

struct SaveColumn {
    /// The name given, or None for `root_n` with the first free n.
    name: Option<String>,
    root: String,
    label: String,
    values: SaveValues,
}

struct SavePlan<'a> {
    command: &'a Nomreg,
    effects: &'a [Effect],
    p: usize,
    fit: &'a Fit,
    model: &'a Model,
    cats: &'a [Key],
    dependent: &'a Variable<'a>,
    case_levels: &'a dyn Fn(usize) -> Option<Vec<usize>>,
    case_covs: &'a dyn Fn(usize) -> Option<Vec<f64>>,
    category_of: &'a dyn Fn(usize) -> Option<usize>,
    cases: usize,
    dep_text: &'a str,
}

impl SavePlan<'_> {
    fn columns(&self) -> Vec<SaveColumn> {
        // the probabilities of every case whose factors and covariates are valid and known
        let probs: Vec<Option<Vec<f64>>> = (0..self.cases)
            .map(|k| {
                let levels = (self.case_levels)(k)?;
                let covs = (self.case_covs)(k)?;
                let row = design_row(self.effects, self.p, &levels, &covs)?;
                Some(self.model.probs(&row, &self.fit.cols, &self.fit.b))
            })
            .collect();
        let cat_text = |j: usize| key_text(self.dependent, &self.cats[j]);
        let probability =
            |values: Vec<Option<f64>>| SaveValues::Numbers(values, "F8.2", Measure::Scale);
        let mut out = Vec::new();
        for item in &self.command.save {
            match item {
                NomregSave::Estprob { root, count } => {
                    for j in 0..self.cats.len().min(*count as usize) {
                        let (name, default_root) = match root {
                            Some(r) => (Some(format!("{r}{}", j + 1)), String::new()),
                            None => (None, format!("EST{}", j + 1)),
                        };
                        out.push(SaveColumn {
                            name,
                            root: default_root,
                            label: format!(
                                "Estimated probability of {} = {}",
                                self.dep_text,
                                cat_text(j)
                            ),
                            values: probability(
                                probs.iter().map(|p| p.as_ref().map(|p| p[j])).collect(),
                            ),
                        });
                    }
                }
                NomregSave::Predcat(name) => {
                    let best: Vec<Option<usize>> = probs
                        .iter()
                        .map(|p| p.as_ref().map(|p| most_probable(p)))
                        .collect();
                    let values = match self.cats[0] {
                        Key::Number(_) => SaveValues::Numbers(
                            best.iter()
                                .map(|b| {
                                    b.and_then(|j| match self.cats[j] {
                                        Key::Number(n) => Some(n),
                                        Key::Text(_) => None,
                                    })
                                })
                                .collect(),
                            "F8.0",
                            Measure::Nominal,
                        ),
                        Key::Text(_) => SaveValues::Texts(
                            best.iter()
                                .map(|b| b.map(cat_text).unwrap_or_default())
                                .collect(),
                        ),
                    };
                    out.push(SaveColumn {
                        name: name.clone(),
                        root: "PRE".into(),
                        label: "Predicted response category".into(),
                        values,
                    });
                }
                NomregSave::Pcprob(name) => out.push(SaveColumn {
                    name: name.clone(),
                    root: "PCP".into(),
                    label: "Probability of the predicted category".into(),
                    values: probability(
                        probs
                            .iter()
                            .map(|p| p.as_ref().map(|p| p[most_probable(p)]))
                            .collect(),
                    ),
                }),
                NomregSave::Acprob(name) => out.push(SaveColumn {
                    name: name.clone(),
                    root: "ACP".into(),
                    label: "Probability of the observed category".into(),
                    values: probability(
                        (0..self.cases)
                            .map(|k| {
                                let p = probs[k].as_ref()?;
                                Some(p[(self.category_of)(k)?])
                            })
                            .collect(),
                    ),
                }),
            }
        }
        out
    }
}

#[allow(clippy::too_many_arguments)]
fn case_summary(
    dep_text: &str,
    dependent: &Variable,
    cats: &[Key],
    factor_vars: &[Variable],
    levels: &[Vec<Key>],
    rows: &[usize],
    weight: &dyn Fn(usize) -> f64,
    category_of: &dyn Fn(usize) -> Option<usize>,
    level_of: &dyn Fn(usize, usize) -> Option<usize>,
    missing: f64,
    raw: &[Vec<f64>],
    shown: &crate::shown::Shown,
) -> Table {
    let valid: f64 = rows.iter().map(|&k| weight(k)).sum();
    let percent = |v: f64| number((valid > 0.0).then(|| 100.0 * v / valid));
    let mut out = Vec::new();
    let mut dep_counts = vec![0.0; cats.len()];
    for &k in rows {
        dep_counts[category_of(k).expect("a category")] += weight(k);
    }
    for (j, v) in dep_counts.iter().enumerate() {
        out.push(vec![
            if j == 0 { text(dep_text) } else { Cell::Empty },
            text(shown.value(dependent, &cats[j])),
            Cell::Number(*v),
            percent(*v),
        ]);
    }
    for (f, var) in factor_vars.iter().enumerate() {
        let mut counts = vec![0.0; levels[f].len()];
        for &k in rows {
            counts[level_of(f, k).expect("a level")] += weight(k);
        }
        for (l, v) in counts.iter().enumerate() {
            out.push(vec![
                if l == 0 {
                    text(shown.variable(var))
                } else {
                    Cell::Empty
                },
                text(shown.value(var, &levels[f][l])),
                Cell::Number(*v),
                percent(*v),
            ]);
        }
    }
    out.push(vec![
        text("Valid"),
        Cell::Empty,
        Cell::Number(valid),
        Cell::Empty,
    ]);
    out.push(vec![
        text("Missing"),
        Cell::Empty,
        Cell::Number(missing),
        Cell::Empty,
    ]);
    out.push(vec![
        text("Total"),
        Cell::Empty,
        Cell::Number(valid + missing),
        Cell::Empty,
    ]);
    out.push(vec![
        text("Subpopulation"),
        Cell::Empty,
        Cell::Number(raw.len() as f64),
        Cell::Empty,
    ]);
    let single = raw
        .iter()
        .filter(|r| r.iter().filter(|&&v| v > 0.0).count() == 1)
        .count();
    let caption = (single > 0).then(|| {
        format!(
            "{} has only one observed value in {single} ({:.1}%) of the subpopulations.",
            dep_text,
            100.0 * single as f64 / raw.len() as f64
        )
    });
    table(
        "Case Processing Summary",
        2,
        plain(&["", "", "N", "Marginal Percentage"]),
        out,
        caption,
    )
}
