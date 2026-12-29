//! UNIANOVA and GLM: the general linear model with one dependent variable, and GLM's
//! multivariate and repeated measures models.
//!
//! Rules from the Command Syntax Reference (UNIANOVA, GLM) and the Algorithms manual (GLM, and
//! the appendix Sums of Squares):
//! - A case is used when every dependent, factor and covariate is valid and its weight, rounded
//!   to a whole number, is positive (and REGWGT, when given, is positive). N is the sum of the
//!   rounded weights.
//! - The design matrix has one column for the intercept, one per level combination of the
//!   factors of each effect (the combinations that occur), times the product of the effect's
//!   covariates. Sweeping X'WX in column order gives a g2 generalized inverse; a column whose
//!   pivot falls to EPS times its original diagonal is redundant and its parameter is 0.
//! - Type I sums of squares fit the effects in order; Type II adjusts an effect for the effects
//!   that do not contain it; Type III and IV build their hypothesis matrix from the general form
//!   of the estimable functions as the appendix describes (IV distributes the coefficients of
//!   the effect over the cells of the effects that contain it). F contains E when both have the
//!   same covariates and F has every factor of E and more; the intercept is contained in every
//!   pure factor effect.
//! - Estimated marginal means average the cells of each effect with equal weights over the
//!   levels not fixed by TABLES, with covariates at their means (the mean of a product for a
//!   product) or the WITH values; a mean that is not estimable has no value.
//! - Observed power: noncentrality F times df (|t| for a parameter), power from the noncentral F
//!   (t) at ALPHA.
//! - Multivariate tests of L B M = K: S_H = (LBM - K)' (L G L')^- (LBM - K) against
//!   S_E = M' S M, from the eigenvalues of S_E^-1 S_H; s is the smaller of the hypothesis df and
//!   the rank of S_E. Each statistic's noncentrality is its error df times eta^2 / (1 - eta^2).
//! - Box's M: observed cell means and covariances in the cells of all factors, cells with a
//!   singular matrix left out, F approximation of Box. Bartlett's sphericity test of the
//!   residual SSCP uses the same chi-square expansion as Mauchly's test.

mod partial;

use crate::contrast::contrast_rows;
use crate::correlations::{exponent, scale};
use crate::crosstabs::{Key, categories, distinct_keys};
use crate::descriptives::{case_weights, number};
use crate::dist::{
    chi_square_p, f_p, f_quantile, noncentral_f_cdf, noncentral_t_cdf, t_p, t_quantile,
};
use crate::examine::Distribution;
use crate::format::category_text;
use crate::matrix::{Matrix, Product, geometric_mean, multiply, sweep, transpose};
use crate::npar_tests::text;
use crate::oneway::{Group, group, posthoc_tables};
use crate::regression::{plain, table};
use crate::shown::{Show, Shown};
use crate::{Cell, Chart, Engine, Error, Table};
use num_bigint::{BigInt, Sign};
use statscraft_data::{Dataset, Measure, Values, Variable};
use statscraft_syntax::{
    Adjustment, Contrast, Emmeans, Glm, GlmPlot, GlmTemp, GlmTestError, LRow, PercentileMethod,
    Posthoc, Profile, Term,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Part {
    Factor(usize),
    Covariate(usize),
}

#[derive(Clone)]
pub(crate) struct Effect {
    pub(crate) label: String,
    pub(crate) parts: Vec<Part>,
    /// The factors in the order written.
    pub(crate) factors: Vec<usize>,
    /// The covariates, sorted; one may repeat.
    pub(crate) covariates: Vec<usize>,
    /// The level of each factor of every column.
    pub(crate) cells: Vec<Vec<usize>>,
    pub(crate) start: usize,
}

impl Effect {
    pub(crate) fn range(&self) -> std::ops::Range<usize> {
        self.start..self.start + self.cells.len()
    }

    pub(crate) fn is_intercept(&self) -> bool {
        self.parts.is_empty()
    }

    /// True when `self` contains `inner`.
    fn contains(&self, inner: &Effect) -> bool {
        self.covariates == inner.covariates
            && self.factors.len() > inner.factors.len()
            && inner.factors.iter().all(|f| self.factors.contains(f))
    }
}

/// The cases of the analysis.
#[derive(Clone)]
pub(crate) struct Data {
    /// The names of the factors, the value of each level as text and its label.
    pub(crate) factors: Vec<String>,
    /// The factors as tables show them (SET TVARS).
    pub(crate) factor_texts: Vec<String>,
    pub(crate) values: Vec<Vec<String>>,
    pub(crate) labels: Vec<Vec<String>>,
    pub(crate) labelled: bool,
    pub(crate) covariates: Vec<String>,
    pub(crate) case: Vec<usize>,
    /// The level of every factor of each row.
    pub(crate) level: Vec<Vec<usize>>,
    pub(crate) cov: Vec<Vec<f64>>,
    /// The dependent values of each row (several in the repeated measures model).
    pub(crate) y: Vec<Vec<f64>>,
    /// Frequency (rounded case weight) and regression weight.
    pub(crate) f: Vec<f64>,
    pub(crate) g: Vec<f64>,
}

impl Data {
    pub(crate) fn rows(&self) -> usize {
        self.case.len()
    }

    /// The same cases with the dependent variables in `range` only.
    pub(crate) fn columns(&self, range: std::ops::Range<usize>) -> Data {
        Data {
            y: self
                .y
                .iter()
                .map(|row| row[range.clone()].to_vec())
                .collect(),
            ..self.clone()
        }
    }

    /// The same cases with dependent variable `j` alone.
    pub(crate) fn only(&self, j: usize) -> Data {
        Data {
            y: self.y.iter().map(|row| vec![row[j]]).collect(),
            ..self.clone()
        }
    }

    fn w(&self, i: usize) -> f64 {
        self.f[i] * self.g[i]
    }

    fn n(&self) -> f64 {
        self.f.iter().sum()
    }

    /// The weighted mean of the product of covariates.
    pub(crate) fn covariate_mean(&self, covariates: &[usize]) -> f64 {
        let w: f64 = (0..self.rows()).map(|i| self.w(i)).sum();
        (0..self.rows())
            .map(|i| self.w(i) * covariates.iter().map(|&c| self.cov[i][c]).product::<f64>())
            .sum::<f64>()
            / w
    }
}

/// A generalized inverse of a symmetric matrix by sweeping the pivots that stay above `eps`
/// times their original value, with its rank.
pub(crate) fn ginverse(a: &Matrix, eps: f64) -> (Matrix, usize) {
    let n = a.len();
    let mut m = a.clone();
    let scale = a
        .iter()
        .enumerate()
        .map(|(i, r)| r[i].abs())
        .fold(0.0_f64, f64::max);
    let mut swept = vec![false; n];
    for k in 0..n {
        if m[k][k] > eps * a[k][k].abs().max(1e-300) && m[k][k] > 1e-13 * scale {
            sweep(&mut m, k);
            swept[k] = true;
        }
    }
    let out = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| if swept[i] && swept[j] { m[i][j] } else { 0.0 })
                .collect()
        })
        .collect();
    (out, swept.iter().filter(|&&s| s).count())
}

/// `ginverse` of a symmetric matrix whose rows differ greatly in size, found on the matrix with
/// each row and column divided by the root of its diagonal (a row with a diagonal that is not
/// positive stays out, as there): a pivot is then judged against its own variable, not against the
/// largest element of the matrix.
pub(crate) fn ginverse_scaled(a: &Matrix, eps: f64) -> (Matrix, usize) {
    let d: Vec<f64> = (0..a.len())
        .map(|i| {
            let v = a[i][i].abs().sqrt();
            if v > 0.0 && v.is_finite() { v } else { 1.0 }
        })
        .collect();
    let scaled: Matrix = a
        .iter()
        .enumerate()
        .map(|(i, row)| {
            row.iter()
                .enumerate()
                .map(|(j, v)| v / (d[i] * d[j]))
                .collect()
        })
        .collect();
    let (g, rank) = ginverse(&scaled, eps);
    let out = g
        .iter()
        .enumerate()
        .map(|(i, row)| {
            row.iter()
                .enumerate()
                .map(|(j, v)| v / (d[i] * d[j]))
                .collect()
        })
        .collect();
    (out, rank)
}

/// An error when the design would not fit in memory: a row of every case with a column for each
/// level combination that occurs (the cross-products are as wide as they are long).
pub(crate) fn check_columns(name: &str, data: &Data, effects: &[Effect]) -> Result<(), Error> {
    let columns = column_count(data, effects);
    let doubles = columns.saturating_mul(columns.max(data.rows()));
    if doubles > MOST_NUMBERS {
        return Err(Error(format!(
            "{name}: the model has {columns} parameters for {} cases, more than fit in memory (the design needs {} million numbers, the limit is {} million); use fewer levels or fewer effects",
            data.rows(),
            doubles.div_ceil(1_000_000),
            MOST_NUMBERS / 1_000_000
        )));
    }
    Ok(())
}

/// The most numbers a dense matrix of a model may hold: about 2.4 GB.
const MOST_NUMBERS: usize = 300_000_000;

/// An error when a matrix of `columns` columns for each of `rows` cases (and its cross-products)
/// would not fit in memory.
fn check_dense(what: &str, rows: usize, columns: usize) -> Result<(), Error> {
    let doubles = columns.saturating_mul(columns.max(rows));
    if doubles > MOST_NUMBERS {
        return Err(Error(format!(
            "{what}: {columns} columns for {rows} cases are more than fit in memory ({} million numbers, the limit is {} million); use fewer levels or fewer effects",
            doubles.div_ceil(1_000_000),
            MOST_NUMBERS / 1_000_000
        )));
    }
    Ok(())
}

/// An error when the cross-products of a model that is fitted case by case (GLM, UNIANOVA,
/// ANOVA, VARCOMP) would not fit in memory: they are as wide as they are long, whatever the
/// number of cases.
pub(crate) fn check_cross_products(
    name: &str,
    data: &Data,
    effects: &[Effect],
) -> Result<(), Error> {
    let columns = column_count(data, effects);
    let doubles = columns.saturating_mul(columns);
    if doubles > MOST_NUMBERS {
        return Err(Error(format!(
            "{name}: the model has {columns} parameters, more than fit in memory (their cross-products need {} million numbers, the limit is {} million); use fewer levels or fewer effects",
            doubles.div_ceil(1_000_000),
            MOST_NUMBERS / 1_000_000
        )));
    }
    Ok(())
}

/// The columns of the effects: the level combinations of each that occur.
fn column_count(data: &Data, effects: &[Effect]) -> usize {
    effects.iter().map(|e| cells_of(data, e).len()).sum()
}

/// The level combinations of an effect's factors that occur, sorted.
fn cells_of(data: &Data, e: &Effect) -> Vec<Vec<usize>> {
    let mut cells: Vec<Vec<usize>> = (0..data.rows())
        .map(|i| e.factors.iter().map(|&f| data.level[i][f]).collect())
        .collect();
    cells.sort();
    cells.dedup();
    cells
}

/// Sets the columns of each effect (the level combinations that occur) and returns the design
/// row of every case.
pub(crate) fn design(data: &Data, effects: &mut [Effect]) -> Vec<Vec<f64>> {
    set_columns(data, effects);
    (0..data.rows())
        .map(|i| design_row(data, effects, i))
        .collect()
}

/// Sets the columns of each effect: the level combinations that occur, from `start` on.
fn set_columns(data: &Data, effects: &mut [Effect]) {
    let mut start = 0;
    for e in effects.iter_mut() {
        e.cells = cells_of(data, e);
        e.start = start;
        start += e.cells.len();
    }
}

/// The design row of case i, once the columns of the effects are set.
fn design_row(data: &Data, effects: &[Effect], i: usize) -> Vec<f64> {
    let mut row = vec![0.0; effects.last().map_or(0, |e| e.start + e.cells.len())];
    for e in effects {
        let mine: Vec<usize> = e.factors.iter().map(|&f| data.level[i][f]).collect();
        let at = e.cells.binary_search(&mine).expect("a cell");
        let value: f64 = e.covariates.iter().map(|&c| data.cov[i][c]).product();
        row[e.start + at] = value;
    }
    row
}

pub(crate) struct Fit {
    pub(crate) effects: Vec<Effect>,
    pub(crate) p: usize,
    pub(crate) r: usize,
    /// Z'WZ before sweeping.
    pub(crate) zwz: Matrix,
    pub(crate) ginv: Matrix,
    pub(crate) b: Matrix,
    pub(crate) s: Matrix,
    pub(crate) redundant: Vec<bool>,
    pub(crate) rank: usize,
    pub(crate) n: f64,
    pub(crate) eps: f64,
    /// The fit on centred covariate columns that `b` and `ginv` are mapped back from (see
    /// `Fit::build`); None when no column is centred.
    centred: Option<Centred>,
    /// Each dependent's raw sum of squares, whatever the shift the fit worked with.
    raw_y: Vec<f64>,
    /// What was taken from each dependent before the cross-products (0 for `new`).
    shift: Vec<f64>,
    /// With raw predictors, restoring the response origin can round away the fitted intercept.
    shifted_intercept: Option<Vec<f64>>,
    /// `h()`, worked out the first time it is asked for: a fit is not changed after it is made,
    /// and the product behind it costs seconds when the design has thousands of columns.
    h_kept: std::sync::OnceLock<Matrix>,
}

/// A lost contrast term can matter again after the next multiplication.
fn contrast_product(a: Product, b: Product, lost: &mut bool) -> Product {
    if a.0 == 0.0 || b.0 == 0.0 {
        return Product::default();
    }
    let term = a.times(b);
    *lost |= !term.0.is_normal();
    term
}

impl Fit {
    pub(crate) fn new(data: &Data, effects: Vec<Effect>, y: &[Vec<f64>], eps: f64) -> Fit {
        Fit::build(data, effects, y, eps, false)
    }

    /// As `new`, but with each dependent taken from its weighted mean when there is an
    /// intercept: the cross-products are then of deviations, so dependents far from 0 and close
    /// together keep their digits (a raw sum of squares at 1e18 loses every one of them), and
    /// an outlier in the first case does not move every other case away from the shift. A
    /// constant added to a dependent only moves the intercept, so the intercept's
    /// coefficient gets the shift back and nothing else changes.
    pub(crate) fn new_centered(data: &Data, effects: Vec<Effect>, y: &[Vec<f64>], eps: f64) -> Fit {
        Fit::build(data, effects, y, eps, true)
    }

    fn build(data: &Data, mut effects: Vec<Effect>, y: &[Vec<f64>], eps: f64, center: bool) -> Fit {
        // the rows are made one at a time: only the cross-products are kept, never N x p
        set_columns(data, &mut effects);
        let r = y.first().map_or(0, Vec::len);
        let has_intercept = effects.first().is_some_and(Effect::is_intercept);
        let used = || (0..data.rows()).filter(|&i| data.w(i) > 0.0);
        let total_w: f64 = used().map(|i| data.w(i)).sum();
        let shift: Vec<f64> = (0..r)
            .map(|j| {
                let Some(first) = used().next().filter(|_| center && has_intercept) else {
                    return 0.0;
                };
                // the weighted mean, as the first value plus the mean of the deviations from
                // it, so values far from 0 and close together keep their digits
                let first = y[first][j];
                first + used().map(|i| data.w(i) * (y[i][j] - first)).sum::<f64>() / total_w
            })
            .collect();
        // A covariate column is fitted about its mean where the column of the same cell without
        // the covariate is 1 (x about its mean, x within g about its mean in each group of g), and
        // the estimates are mapped back exactly to the raw columns: the cross-products of x + 1E6
        // keep every digit of what the intercept leaves of x, and nothing printed changes meaning.
        // When a kept column's parent is redundant in a way the mapping cannot follow, or a parent
        // that comes after its column changes which columns are dropped, the intercept is the
        // parent; without an intercept or covariates the columns stay raw.
        for natural in [true, false] {
            let centre = centring(data, &effects, has_intercept, natural);
            if centre.iter().all(Option::is_none) {
                break;
            }
            if let Some(fit) = Fit::fitted(data, &effects, y, &shift, eps, Some(centre)) {
                return fit;
            }
        }
        Fit::fitted(data, &effects, y, &shift, eps, None).expect("raw columns need no mapping")
    }

    /// The fit with the covariate columns centred as `centre` says (None: all raw); None when the
    /// estimates cannot be mapped back to the raw columns (see `map_back`).
    fn fitted(
        data: &Data,
        effects: &[Effect],
        y: &[Vec<f64>],
        shift: &[f64],
        eps: f64,
        centre: Option<Vec<Option<(usize, f64)>>>,
    ) -> Option<Fit> {
        let p = effects.last().map_or(0, |e| e.start + e.cells.len());
        let r = shift.len();
        let has_intercept = effects.first().is_some_and(Effect::is_intercept);
        let mut raw_y = vec![0.0; r];
        let mut zwz = vec![vec![0.0; p + r]; p + r];
        let mut zwz_c = centre.as_ref().map(|_| vec![vec![0.0; p + r]; p + r]);
        for (i, yi) in y.iter().enumerate().take(data.rows()) {
            let w = data.w(i);
            for j in 0..r {
                raw_y[j] += w * yi[j] * yi[j];
            }
            let shifted: Vec<f64> = yi.iter().zip(shift).map(|(v, s)| v - s).collect();
            let z: Vec<f64> = design_row(data, effects, i)
                .into_iter()
                .chain(shifted)
                .collect();
            accumulate(&mut zwz, &z, w);
            if let (Some(m), Some(centre)) = (zwz_c.as_mut(), centre.as_ref()) {
                let zc: Vec<f64> = (0..p + r)
                    .map(|a| match centre.get(a).copied().flatten() {
                        Some((parent, c)) => z[a] - c * z[parent],
                        None => z[a],
                    })
                    .collect();
                accumulate(m, &zc, w);
            }
        }
        let all: Vec<usize> = (0..p).collect();
        let centred_column: Vec<bool> = (0..p)
            .map(|a| centre.as_ref().is_some_and(|c| c[a].is_some()))
            .collect();
        let judged = zwz_c.as_ref().unwrap_or(&zwz);
        let own: Vec<f64> = (0..p).map(|a| judged[a][a]).collect();
        let (m, swept) = sweep_judged(judged, &own, &zwz, &centred_column, &all, eps);
        let redundant: Vec<bool> = swept.iter().take(p).map(|s| !s).collect();
        // A column centred on a parent that comes after it (g * x before g) spans with that parent
        // what the raw column spans with it, but not alone, so the columns dropped could differ
        // from those the raw order drops (x constant within a cell, x before g * x). The fit
        // stands when no such column is dropped and every other column is kept or dropped as
        // among the other columns alone; else the intercept is the parent, as the raw order has.
        if let Some(centre) = &centre {
            let forward = |j: usize| centre[j].is_some_and(|(parent, _)| parent > j);
            if (0..p).any(forward) {
                let others: Vec<usize> = (0..p).filter(|&j| !forward(j)).collect();
                let (_, alone) = sweep_judged(judged, &own, &zwz, &centred_column, &others, eps);
                if (0..p).any(|j| swept[j] != (forward(j) || alone[j])) {
                    return None;
                }
            }
        }
        let g: Matrix = (0..p)
            .map(|i| {
                (0..p)
                    .map(|j| if swept[i] && swept[j] { m[i][j] } else { 0.0 })
                    .collect()
            })
            .collect();
        let b_c: Matrix = (0..p)
            .map(|i| {
                (0..r)
                    .map(|j| if swept[i] { m[p + j][i] } else { 0.0 })
                    .collect()
            })
            .collect();
        let s = (0..r)
            .map(|i| (0..r).map(|j| m[p + i][p + j]).collect())
            .collect();
        let rank = swept.iter().take(p).filter(|&&s| s).count();
        let (ginv, mut b, centred) = match (centre, zwz_c) {
            (Some(centre), Some(zwz_c)) => {
                let t = map_back(&centre, &zwz_c, &g, &redundant)?;
                let b = apply_t(&t, &b_c);
                // T G_c T' as (T (T G_c)')'
                let ginv = transpose(&apply_t(&t, &transpose(&apply_t(&t, &g))));
                let centred = Centred {
                    centre,
                    zwz: zwz_c,
                    b: b_c,
                    ginv: g,
                    t,
                };
                (ginv, b, Some(centred))
            }
            _ => (g, b_c, None),
        };
        let mut shifted_intercept = None;
        if has_intercept && swept.first().copied().unwrap_or(false) {
            if centred.is_none() && shift.iter().any(|&s| s != 0.0) {
                shifted_intercept = Some(b[0].clone());
            }
            for (j, s) in shift.iter().enumerate() {
                b[0][j] += s;
            }
        }
        Some(Fit {
            effects: effects.to_vec(),
            p,
            r,
            zwz,
            ginv,
            b,
            s,
            redundant,
            rank,
            n: data.n(),
            eps,
            centred,
            raw_y,
            shift: shift.to_vec(),
            shifted_intercept,
            h_kept: std::sync::OnceLock::new(),
        })
    }

    /// `z` (Z'WZ or its centred form, the intercept in column 0) with the dependents as given:
    /// the shifted cross-products with the shift put back, for the sums of squares that do not
    /// have the intercept swept out (their size is that of the raw values, so nothing is lost).
    fn unshift(&self, z: &Matrix) -> Matrix {
        let (p, r) = (self.p, self.r);
        let mut m = z.clone();
        if self.shift.iter().all(|s| *s == 0.0) {
            return m;
        }
        for (j, shift) in self.shift.iter().enumerate() {
            let column: Vec<f64> = (0..p).map(|a| z[a][p + j] + shift * z[a][0]).collect();
            for (a, v) in column.into_iter().enumerate() {
                m[a][p + j] = v;
                m[p + j][a] = v;
            }
        }
        for j in 0..r {
            for k in 0..r {
                m[p + j][p + k] = z[p + j][p + k]
                    + self.shift[j] * z[0][p + k]
                    + self.shift[k] * z[p + j][0]
                    + self.shift[j] * self.shift[k] * z[0][0];
            }
        }
        m
    }

    /// The cross-products to sweep `order` on. A covariate column stays centred where its
    /// parent is in `order` and the column is in `order` too, or `outside` allows it otherwise:
    /// the columns swept then span what the raw ones span. Any other centred column is put back
    /// raw.
    fn matrix_for(&self, order: &[usize], outside: bool) -> Matrix {
        let Some(c) = &self.centred else {
            return self.zwz.clone();
        };
        let mut m = c.zwz.clone();
        for (j, centre) in c.centre.iter().enumerate() {
            let Some((parent, value)) = *centre else {
                continue;
            };
            if order.contains(&parent) && (outside || order.contains(&j)) {
                continue;
            }
            // Restore the raw column for the pivot decisions. Partial comparisons use the
            // retained span without forming the nearly dependent raw cross-products again.
            // z_j = z_j^c + value z_parent: the column, then the row (a parent is never centred)
            for row in m.iter_mut() {
                let moved = value * row[parent];
                row[j] += moved;
            }
            let parent_row = m[parent].clone();
            for (v, pv) in m[j].iter_mut().zip(&parent_row) {
                *v += value * pv;
            }
        }
        m
    }

    /// `m` from `matrix_for` swept on `order` (see `sweep_judged`). A covariate column is judged
    /// on its size about its centre whether `m` has it centred or raw, so a column put back raw
    /// is not dropped for the shift it carries (g * x + 1E6 before g lost a slope column so).
    fn sweep_on(&self, m: &Matrix, order: &[usize]) -> (Matrix, Vec<bool>) {
        let (own, centred): (Vec<f64>, Vec<bool>) = match &self.centred {
            Some(c) => (0..self.p)
                .map(|a| (c.zwz[a][a], c.centre[a].is_some()))
                .unzip(),
            None => (0..self.p).map(|a| (m[a][a], false)).unzip(),
        };
        sweep_judged(m, &own, &self.zwz, &centred, order, self.eps)
    }

    /// The design row of case i of `data`, the data the fit was made on.
    pub(crate) fn row(&self, data: &Data, i: usize) -> Vec<f64> {
        design_row(data, &self.effects, i)
    }

    /// Every design row of `data`: N x p numbers, for the callers that need them all at once
    /// (they guard the size with `check_columns`).
    pub(crate) fn design(&self, data: &Data) -> Vec<Vec<f64>> {
        (0..data.rows()).map(|i| self.row(data, i)).collect()
    }

    fn df_error(&self) -> f64 {
        self.n - self.rank as f64
    }

    /// The design's cross-products swept on the columns of `order` that are not redundant among
    /// them, with the dependents as given when the intercept is not in `order`.
    pub(crate) fn sweep(&self, order: &[usize]) -> (Matrix, Vec<bool>) {
        let m = self.matrix_for(order, false);
        let m = if order.contains(&0) {
            m
        } else {
            self.unshift(&m)
        };
        self.sweep_on(&m, order)
    }

    /// The cross-products the fixed columns `order` are swept on, other columns raw: the same
    /// space as the raw columns, so a likelihood on them is unchanged (the centring has
    /// determinant 1).
    pub(crate) fn cross_products(&self, order: &[usize]) -> Matrix {
        self.matrix_for(order, false)
    }

    /// ANOVA always includes the intercept, the parent of all its covariates.
    pub(crate) fn error_after(&self, order: &[usize]) -> (Matrix, usize) {
        let (m, swept) = self.sweep(order);
        let rank = swept.iter().filter(|&&s| s).count();
        let p = self.p;
        let s = (0..self.r)
            .map(|i| (0..self.r).map(|j| m[p + i][p + j]).collect())
            .collect();
        (s, rank)
    }

    /// The scale of each dependent against which rounding noise in a residual variance is
    /// judged: its sum of squares about the weighted mean when the model has an intercept (the
    /// part that can be explained), else the raw sum of squares Y'WY. A dependent at 1E7 with
    /// noise of 1 has a raw sum of squares 1E14 times its variance, so judged against the raw
    /// one a fit with real residuals looked exact.
    fn raw(&self) -> Vec<f64> {
        (0..self.r)
            .map(|j| match self.shift[j] != 0.0 {
                true => self.zwz[self.p + j][self.p + j],
                false => self.raw_y[j],
            })
            .collect()
    }

    /// G X'WX: row j is 1 at j and 0 at the other kept columns, and the coefficients of a
    /// redundant column in the kept ones. The unit entries are set exactly, and a coefficient of
    /// a redundant column is dropped when it is rounding residue in the units of the two columns
    /// (a covariate in hundred-millionths of its unit leaves residue of 1e-7 in the entries of
    /// the other columns, above any fixed tolerance a caller could use).
    pub(crate) fn h(&self) -> Matrix {
        self.h_kept.get_or_init(|| self.work_out_h()).clone()
    }

    fn spread(&self, i: usize) -> f64 {
        match self.zwz[i][i].abs().sqrt() {
            v if v > 0.0 && v.is_finite() => v,
            _ => 1.0,
        }
    }

    fn work_out_h(&self) -> Matrix {
        let mut h = match &self.centred {
            None => {
                let xwx: Matrix = (0..self.p)
                    .map(|i| self.zwz[i][..self.p].to_vec())
                    .collect();
                multiply(&self.ginv, &xwx)
            }
            Some(c) => {
                // T H_c M^-1: H of the centred fit for the raw columns, without the digits a
                // covariate at 1E6 takes from the raw product
                let xwx: Matrix = (0..self.p).map(|i| c.zwz[i][..self.p].to_vec()).collect();
                let mut h = apply_t(&c.t, &multiply(&c.ginv, &xwx));
                for (q, centre) in c.centre.iter().enumerate() {
                    if let Some((parent, value)) = *centre {
                        for row in h.iter_mut() {
                            let moved = value * row[parent];
                            row[q] += moved;
                        }
                    }
                }
                h
            }
        };
        for (r, row) in h
            .iter_mut()
            .enumerate()
            .filter(|(r, _)| !self.redundant[*r])
        {
            for (c, v) in row.iter_mut().enumerate() {
                if !self.redundant[c] {
                    *v = f64::from(u8::from(r == c));
                } else if (*v * self.spread(r) / self.spread(c)).abs() <= 1e-10 {
                    *v = 0.0;
                } else if (*v - v.round()).abs() <= 1e-12 * v.abs() {
                    // a whole number, as the coefficients of a factor column are
                    *v = v.round();
                }
            }
        }
        h
    }

    /// The hypothesis SSCP of L B M = K (M the identity when None) and its degrees of freedom
    /// (the rank of L G L').
    pub(crate) fn hypothesis(
        &self,
        l: &Matrix,
        m: Option<&Matrix>,
        k: Option<&Matrix>,
    ) -> (Matrix, usize) {
        let lgl = multiply(&multiply(l, &self.ginv), &transpose(l));
        self.hypothesis_with_lgl(l, m, k, &lgl)
    }

    pub(crate) fn hypothesis_with_lgl(
        &self,
        l: &Matrix,
        m: Option<&Matrix>,
        k: Option<&Matrix>,
        lgl: &Matrix,
    ) -> (Matrix, usize) {
        let b = m.map_or_else(|| self.b.clone(), |m| multiply(&self.b, m));
        let columns = m.map_or(self.r, |m| m[0].len());
        if l.is_empty() {
            return (vec![vec![0.0; columns]; columns], 0);
        }
        let mut lb = multiply(l, &b);
        if let Some(k) = k {
            for (row, krow) in lb.iter_mut().zip(k) {
                for (v, kv) in row.iter_mut().zip(krow) {
                    *v -= kv;
                }
            }
        }
        Self::hypothesis_sscp(lgl, &lb)
    }

    fn hypothesis_sscp(lgl: &Matrix, difference: &Matrix) -> (Matrix, usize) {
        let (inv, rank) = ginverse_scaled(lgl, 1e-10);
        let ssh = multiply(&multiply(&transpose(difference), &inv), difference);
        (ssh, rank)
    }

    /// Keep coefficients and covariance in the same basis for a test.
    fn working_model(&self) -> (impl Iterator<Item = &[f64]> + Clone, &Matrix) {
        let (b, g) = self
            .centred
            .as_ref()
            .map_or((&self.b, &self.ginv), |c| (&c.b, &c.ginv));
        let coefficients = b.iter().enumerate().map(|(j, row)| {
            if j == 0
                && let Some(intercept) = &self.shifted_intercept
            {
                return intercept.as_slice();
            }
            row.as_slice()
        });
        (coefficients, g)
    }

    /// The contrast is specified and checked for estimability in raw units.
    /// Its products in the fitted coordinates use L T, including aliased parents.
    fn working_contrast(&self, row: &[f64]) -> (Vec<Product>, bool) {
        // Keep the low part of L T through multiplication by the fitted
        // slopes. It can determine the estimate after restoring the origin.
        let mut lost = false;
        let mapped = match &self.centred {
            None => row.iter().copied().map(Product::new).collect(),
            Some(c) => {
                c.t.iter()
                    .map(|column| {
                        column.iter().fold(Product::default(), |sum, &(j, a)| {
                            sum.plus(contrast_product(
                                Product::new(row[j]),
                                Product::new(a),
                                &mut lost,
                            ))
                        })
                    })
                    .collect()
            }
        };
        (mapped, lost)
    }

    fn working_origin(&self, j: usize) -> f64 {
        if self.shifted_intercept.is_some() || self.centred.is_some() && !self.redundant[0] {
            self.shift[j]
        } else {
            0.0
        }
    }

    /// Parameter tables and HCCOVB use the diagonal of T psi T' in raw units.
    fn parameter_variances(&self, psi: &Matrix) -> Vec<f64> {
        let Some(c) = &self.centred else {
            return (0..self.p).map(|j| psi[j][j]).collect();
        };
        let product = apply_t(&c.t, psi);
        let mut variances = vec![0.0; self.p];
        for (j, column) in c.t.iter().enumerate() {
            for &(i, a) in column {
                variances[i] += product[i][j] * a;
            }
        }
        variances
    }

    /// Whether l is estimable: l' H = l'.
    pub(crate) fn estimable(&self, l: &[f64], h: &Matrix) -> bool {
        let scale = l.iter().fold(1.0_f64, |m, v| m.max(v.abs()));
        (0..self.p).all(|j| {
            let lh: f64 = (0..self.p).map(|i| l[i] * h[i][j]).sum();
            (lh - l[j]).abs() <= 1e-6 * scale
        })
    }

    fn automatic_estimable(&self, row: &[f64]) -> bool {
        self.rank == self.p || self.estimable(row, self.h_kept.get_or_init(|| self.work_out_h()))
    }

    /// The hypothesis matrix of Type I for effect `e`: its rows of X'WX after sweeping the
    /// columns of the effects before it, with those columns set to 0. The row of a redundant
    /// column is a combination of the rows before it and is left out.
    pub(crate) fn type1(&self, e: usize) -> Matrix {
        let before: Vec<usize> = self.effects[..e].iter().flat_map(Effect::range).collect();
        self.hypothesis_after(e, &before)
    }

    /// Certify inclusion using selected columns and exact indicator identities.
    /// A complete block supplies its margins and the constant, hence also the
    /// last indicator of any block whose other indicators are present.
    fn type2_spans(&self, kept: &[bool], wanted: &[bool]) -> bool {
        let complete: Vec<_> = self
            .effects
            .iter()
            .filter(|t| t.covariates.is_empty() && t.range().all(|j| kept[j]))
            .collect();
        self.effects.iter().all(|term| {
            term.range().all(|j| !wanted[j] || kept[j])
                || (term.covariates.is_empty()
                    && !complete.is_empty()
                    && (term.range().filter(|&j| !kept[j]).count() == 1
                        || complete.iter().any(|other| other.contains(term))))
        })
    }

    /// The Type II adjustment excludes the effect and the terms containing it.
    /// Without an intercept, raw group slopes far from zero can almost span the
    /// constant, costing a later factor its last indicator at the specified EPS.
    fn type2_before(&self, e: usize) -> Vec<usize> {
        let effect = &self.effects[e];
        let terms: Vec<_> = self
            .effects
            .iter()
            .enumerate()
            .filter(|(j, other)| *j != e && !other.contains(effect))
            .map(|(_, other)| other)
            .collect();
        let before: Vec<_> = terms.iter().flat_map(|term| term.range()).collect();
        if self.effects[0].is_intercept() {
            return before;
        }
        let Some(slope) = terms.iter().position(|term| {
            !term.factors.is_empty()
                && !term.covariates.is_empty()
                && !terms.iter().any(|other| {
                    other.covariates.is_empty()
                        && other.factors.len() == term.factors.len()
                        && term.factors.iter().all(|f| other.factors.contains(f))
                })
        }) else {
            return before;
        };
        // Try each qualifying block in design order. For example, two
        // marginal factors can both follow a block of cell slopes.
        let mut order = before;
        let mut first: usize = terms[..slope].iter().map(|t| t.cells.len()).sum();
        let mut end = first;
        for term in &terms[slope..] {
            end += term.cells.len();
            if term.covariates.is_empty() {
                let mut candidate = order.clone();
                candidate[first..end].rotate_right(term.cells.len());
                if self.type2_extends(effect, &order, &candidate) {
                    first += term.cells.len();
                    order = candidate;
                }
            }
        }
        order
    }

    /// Only change order for a strict extension of the adjustment with
    /// exactly the same space after adding the tested term.
    fn type2_extends(&self, effect: &Effect, order: &[usize], candidate: &[usize]) -> bool {
        let rank = |mask: &[bool]| mask.iter().filter(|&&b| b).count();
        let old = self.sweep(order).1;
        let new = self.sweep(candidate).1;
        if rank(&new) <= rank(&old) || !self.type2_spans(&new, &old) {
            return false;
        }
        let added = |order: &[usize]| {
            let mut augmented = order.to_vec();
            augmented.extend(effect.range());
            self.sweep(&augmented).1
        };
        let old = added(order);
        let new = added(candidate);
        rank(&new) == rank(&old) && self.type2_spans(&new, &old)
    }

    /// Use the actual partial pivots. A full-model alias can be independent
    /// here because the terms containing the tested effect have been removed.
    pub(crate) fn type2(&self, e: usize) -> Matrix {
        let before = self.type2_before(e);
        let mut after = before.clone();
        after.extend(self.effects[e].range());
        let (m, swept) = self.sweep_on(&self.matrix_for(&before, true), &before);
        let added = self.sweep(&after).1;
        if let Some(c) = &self.centred
            && after.iter().any(|&j| {
                (swept[j] || added[j])
                    && c.centre[j].is_some_and(|(parent, _)| !before.contains(&parent))
            })
        {
            drop(m);
            return self.type2_projected(e, c, &before, &swept, &after, &added);
        }
        self.effects[e]
            .range()
            .filter(|&j| added[j])
            .map(|j| {
                (0..self.p)
                    .map(|k| if swept[k] { 0.0 } else { m[j][k] })
                    .collect()
            })
            .collect()
    }

    /// Express each column in orthogonal coordinates. Prefer the actual
    /// augmented pivots. If a parent is still absent, their raw cross-products
    /// can lose the variation within its groups. In that case the centred full
    /// fit supplies coordinates when it contains every selected direction.
    fn type2_coordinates(
        &self,
        c: &Centred,
        swept: &[bool],
        after: &[usize],
        added: &[bool],
    ) -> Matrix {
        let loose = after
            .iter()
            .any(|&j| added[j] && c.centre[j].is_some_and(|(parent, _)| !after.contains(&parent)));
        let full = loose
            && self.type2_spans(
                &self.redundant.iter().map(|&r| !r).collect::<Vec<_>>(),
                added,
            );
        let (mut m, pivots): (_, Vec<_>) = if full {
            (
                c.zwz.clone(),
                (0..self.p).filter(|&j| !self.redundant[j]).collect(),
            )
        } else {
            (
                self.matrix_for(after, true),
                after.iter().copied().filter(|&j| added[j]).collect(),
            )
        };
        let mut columns = vec![Vec::with_capacity(pivots.len()); self.p];
        let mut factored = vec![false; self.p];
        for k in pivots {
            let norm = m[k][k].sqrt();
            for (j, column) in columns.iter_mut().enumerate() {
                column.push(if factored[j] { 0.0 } else { m[j][k] / norm });
            }
            sweep(&mut m, k);
            factored[k] = true;
        }
        drop(m);
        for (j, centre) in c.centre.iter().enumerate() {
            if let Some((parent, mean)) = *centre
                && (full || after.contains(&parent))
                && !swept[parent]
            {
                for i in 0..columns[j].len() {
                    columns[j][i] = mean.mul_add(columns[parent][i], columns[j][i]);
                }
            }
        }
        columns
    }

    /// Project out just the retained adjustment in weighted coordinates.
    /// Forming the products of residuals on both sides preserves small
    /// entries even when the tested column is almost in the adjustment.
    fn type2_projected(
        &self,
        e: usize,
        c: &Centred,
        before: &[usize],
        swept: &[bool],
        after: &[usize],
        added: &[bool],
    ) -> Matrix {
        let rank = |mask: &[bool]| mask.iter().filter(|&&b| b).count();
        let (small, large) = (rank(swept), rank(added));
        if large <= small {
            return Vec::new();
        }
        let mut columns = self.type2_coordinates(c, swept, after, added);
        let mut basis = Vec::new();
        for &j in before.iter().filter(|&&j| swept[j]) {
            let mut v = columns[j].clone();
            remove_projections(&mut v, &basis);
            normalize(&mut v);
            basis.push(v);
        }
        for (j, col) in columns.iter_mut().enumerate() {
            if swept[j] {
                col.fill(0.0);
            } else {
                remove_projections(col, &basis);
            }
        }
        let rows = if before.iter().all(|&j| swept[j] == added[j]) {
            self.effects[e]
                .range()
                .filter(|&j| added[j])
                .map(|j| columns[j].clone())
                .collect()
        } else {
            // Introducing a parent changed the nuisance pivots. Recover the
            // known number of new directions from the augmented space, with
            // the strongest residual first. This does not select rank again.
            let mut residuals: Matrix = after
                .iter()
                .copied()
                .filter(|&j| added[j] && !swept[j])
                .map(|j| columns[j].clone())
                .collect();
            let norm = |v: &[f64]| v.iter().fold(0.0_f64, |n, &x| n.hypot(x));
            let mut rows = Vec::new();
            for _ in small..large {
                let best = (0..residuals.len())
                    .max_by(|&a, &b| norm(&residuals[a]).total_cmp(&norm(&residuals[b])))
                    .unwrap();
                let mut q = residuals.swap_remove(best);
                normalize(&mut q);
                for v in &mut residuals {
                    remove_projections(v, std::slice::from_ref(&q));
                }
                rows.push(q);
            }
            rows
        };
        let mut l = multiply(&rows, &transpose(&columns));
        // Match the common scaling of projected_rows for a tiny factor block.
        let size = l
            .iter()
            .flat_map(|row| &row[self.effects[e].range()])
            .fold(0.0_f64, |m, v| m.max(v.abs()));
        if size > 0.0 && size < 1e-8 {
            for v in l.iter_mut().flatten() {
                *v /= size;
            }
        }
        l
    }

    /// The rows of X'WX of effect `e` after sweeping the columns `before`, with those columns
    /// set to 0, leaving out the rows of redundant columns.
    fn hypothesis_after(&self, e: usize, before: &[usize]) -> Matrix {
        let m = self.matrix_for(before, true);
        let (m, swept) = self.sweep_on(&m, before);
        if let Some(c) = &self.centred {
            let loose = |j: usize| c.centre[j].is_some_and(|(parent, _)| !before.contains(&parent));
            if before.iter().any(|&j| swept[j] && loose(j)) || self.effects[e].range().any(loose) {
                drop(m);
                return self.projected_rows(c, e, before, &swept);
            }
        }
        // no mapping back to the raw columns is needed: a column stays centred only when its
        // parent is swept, and a swept column is set to 0 here, so the raw entry l_q + c_q
        // l_parent is l_q; the row of a centred column swept on its parent is its raw row too
        self.effects[e]
            .range()
            .filter(|&r| !self.redundant[r])
            .map(|r| {
                (0..self.p)
                    .map(|c| if before.contains(&c) { 0.0 } else { m[r][c] })
                    .collect()
            })
            .collect()
    }

    /// Compute X_e' (I - P_before) X in orthogonal coordinates of the weighted design.
    /// Restore the raw slopes as vectors, before projecting out the preceding terms.
    fn projected_rows(&self, c: &Centred, e: usize, before: &[usize], swept: &[bool]) -> Matrix {
        let mut m = c.zwz.clone();
        let mut columns = vec![Vec::with_capacity(self.rank); self.p];
        for k in (0..self.p).filter(|&j| !self.redundant[j]) {
            let norm = m[k][k].sqrt();
            for (j, col) in columns.iter_mut().enumerate() {
                col.push(if j < k && !self.redundant[j] {
                    0.0
                } else {
                    m[j][k] / norm
                });
            }
            sweep(&mut m, k);
        }
        drop(m);
        let raw = |j: usize| {
            let mut v = columns[j].clone();
            if let Some((parent, mean)) = c.centre[j] {
                for (x, &p) in v.iter_mut().zip(&columns[parent]) {
                    *x = mean.mul_add(p, *x);
                }
            }
            v
        };
        let mut basis = Vec::new();
        for &j in before.iter().filter(|&&j| swept[j]) {
            let mut v = raw(j);
            remove_projections(&mut v, &basis);
            normalize(&mut v);
            basis.push(v);
        }
        let mut rows: Matrix = self.effects[e]
            .range()
            .filter(|&j| !self.redundant[j])
            .map(|j| {
                let mut v = raw(j);
                remove_projections(&mut v, &basis);
                v
            })
            .collect();
        // Rotate nearly parallel rows before their small direction disappears in L C L'.
        // An orthogonal change of rows preserves the directions used for Satterthwaite df.
        if rows.len() > 1 {
            let gram = multiply(&rows, &transpose(&rows));
            if ginverse_scaled(&gram, 1e-8).1 < rows.len() {
                let rotation = crate::matrix::symmetric_eigen(&gram)
                    .into_iter()
                    .map(|(_, v)| v)
                    .collect();
                rows = multiply(&rotation, &rows);
            }
        }
        let mut l = multiply(&rows, &transpose(&columns));
        for row in &mut l {
            for (j, centre) in c.centre.iter().enumerate() {
                if let Some((parent, mean)) = *centre {
                    row[j] = mean.mul_add(row[parent], row[j]);
                }
            }
            for &j in before {
                row[j] = 0.0;
            }
        }
        // The group after its slopes can have tiny coefficients throughout its own
        // block. A common rescaling keeps them visible in L and the EMS quadratic term.
        let size = l
            .iter()
            .flat_map(|row| &row[self.effects[e].range()])
            .fold(0.0_f64, |m, v| m.max(v.abs()));
        if size > 0.0 && size < 1e-8 {
            for v in l.iter_mut().flatten() {
                *v /= size;
            }
        }
        l
    }

    /// The change of coordinates for a fit with a slope preceding its centering parent.
    pub(crate) fn forward_map(&self) -> Option<&Centred> {
        let c = self.centred.as_ref()?;
        c.centre
            .iter()
            .enumerate()
            .any(|(j, entry)| !self.redundant[j] && entry.is_some_and(|(parent, _)| parent > j))
            .then_some(c)
    }

    /// Evaluate L G L' before restoring a large offset to the coefficient covariance.
    pub(crate) fn effect_lgl(&self, l: &Matrix, sstype: u8) -> Matrix {
        let map = if sstype <= 2 {
            self.forward_map()
        } else {
            None
        };
        self.lgl_in(l, map)
    }

    /// The direct variance component formula requires every row to be estimable.
    /// For RANDOM the cancellation in raw coordinates occurs in either term order.
    pub(crate) fn random_lgl(&self, l: &Matrix) -> Option<Matrix> {
        let h = self.h_kept.get_or_init(|| self.work_out_h());
        l.iter()
            .all(|row| self.estimable(row, h))
            .then(|| self.lgl_in(l, self.centred.as_ref()))
    }

    fn lgl_in(&self, l: &Matrix, map: Option<&Centred>) -> Matrix {
        if let Some(c) = map {
            let lc: Matrix = l
                .iter()
                .map(|row| (0..self.p).map(|j| c.coordinate(row, j)).collect())
                .collect();
            multiply(&multiply(&lc, &c.ginv), &transpose(&lc))
        } else {
            multiply(&multiply(l, &self.ginv), &transpose(l))
        }
    }

    /// The hypothesis matrix of Type III (or IV) for effect `e`.
    pub(crate) fn type34(&self, e: usize, type4: bool) -> Matrix {
        let p = self.p;
        let h = self.h();
        // Powers of two, so scaling and mapping back lose no bits: a factor-only model gives the
        // same coefficients as without scaling (a whole -1 stays -1, not -0.9999999999999999).
        let spread: Vec<f64> = (0..p)
            .map(|i| 2f64.powi(self.spread(i).log2().round() as i32))
            .collect();
        // Eliminate and zero in column-spread units (D H D^-1) so a covariate on a very large or
        // small scale keeps O(1) entries against factors, then map each surviving row back.
        let mut rows: Matrix = (0..p)
            .map(|r| (0..p).map(|c| h[r][c] * spread[r] / spread[c]).collect())
            .collect();
        let tol: Vec<f64> = (0..p)
            .map(|c| 1e-8 * (0..p).fold(1.0_f64, |m, r| m.max(rows[r][c].abs())))
            .collect();
        let mut alive = vec![true; p];
        let eliminate = |rows: &mut Matrix, r: usize, c: usize| {
            let pivot = rows[r][c];
            for v in rows[r].iter_mut() {
                *v /= pivot;
            }
            let pivot_row = rows[r].clone();
            for (r2, row) in rows.iter_mut().enumerate() {
                if r2 != r && row[c] != 0.0 {
                    let factor = row[c];
                    for (v, pv) in row.iter_mut().zip(&pivot_row) {
                        *v -= factor * pv;
                    }
                }
            }
        };
        let effect = &self.effects[e];
        for (j, other) in self.effects.iter().enumerate() {
            if j == e || other.contains(effect) {
                continue;
            }
            // A redundant covariate column has no parameter to keep out of the hypothesis, and its
            // column of H holds its regression on the kept columns, factor columns of `effect`
            // among them: eliminating on it used up the row of `effect` (UNIANOVA y BY g WITH
            // x + 1E8 tested the intercept under the name of g). Factor columns keep the
            // elimination they always had.
            for c in other
                .range()
                .filter(|&c| !(self.redundant[c] && !other.covariates.is_empty()))
            {
                if let Some(r) = (0..p).find(|&r| alive[r] && rows[r][c].abs() > tol[c]) {
                    eliminate(&mut rows, r, c);
                    rows[r] = vec![0.0; p];
                    alive[r] = false;
                }
            }
        }
        let mut used = vec![false; p];
        for c in effect.range() {
            if let Some(r) = (0..p).find(|&r| alive[r] && !used[r] && rows[r][c].abs() > tol[c]) {
                eliminate(&mut rows, r, c);
                used[r] = true;
            }
        }
        let rows: Matrix = rows
            .into_iter()
            .filter(|row| row.iter().enumerate().any(|(c, v)| v.abs() > 0.1 * tol[c]))
            .map(|row| {
                let mut unscaled: Vec<f64> = row
                    .into_iter()
                    .enumerate()
                    .map(|(c, v)| {
                        if v.abs() <= 0.1 * tol[c] {
                            0.0
                        } else {
                            v * spread[c]
                        }
                    })
                    .collect();
                if let Some(pivot) = unscaled.iter().copied().find(|v| *v != 0.0) {
                    for v in &mut unscaled {
                        *v /= pivot;
                    }
                }
                unscaled
            })
            .collect();
        let containing: Vec<usize> = (0..self.effects.len())
            .filter(|&j| self.effects[j].contains(effect))
            .collect();
        if containing.is_empty() {
            return rows;
        }
        let (g1, g0): (Matrix, Matrix) = rows
            .into_iter()
            .partition(|row| effect.range().any(|c| row[c] != 0.0));
        if type4 {
            return g1
                .into_iter()
                .map(|row| self.distribute(e, &containing, row))
                .collect();
        }
        if g0.is_empty() {
            return g1;
        }
        // G1 orthogonal to G0: G1 - G1 G0' (G0 G0')^- G0
        let g0t = transpose(&g0);
        let (inv, _) = ginverse_scaled(&multiply(&g0, &g0t), 1e-10);
        let projection = multiply(&multiply(&g0t, &inv), &g0);
        let correction = multiply(&g1, &projection);
        g1.iter()
            .zip(&correction)
            .map(|(a, b)| a.iter().zip(b).map(|(x, y)| x - y).collect())
            .collect()
    }

    /// Type IV: the coefficients of effect `e` in `row`, distributed equally over the cells of
    /// each containing effect at the levels of its other factors where every level of `e` with
    /// a coefficient has a cell.
    fn distribute(&self, e: usize, containing: &[usize], mut row: Vec<f64>) -> Vec<f64> {
        let effect = &self.effects[e];
        for &j in containing {
            let outer = &self.effects[j];
            // for every column of the outer effect: the column of `e` and the other levels
            let split: Vec<(Option<usize>, Vec<usize>)> = outer
                .cells
                .iter()
                .map(|cell| {
                    let inner: Vec<usize> = effect
                        .factors
                        .iter()
                        .map(|f| {
                            cell[outer
                                .factors
                                .iter()
                                .position(|g| g == f)
                                .expect("contained")]
                        })
                        .collect();
                    let rest: Vec<usize> = outer
                        .factors
                        .iter()
                        .enumerate()
                        .filter(|(_, f)| !effect.factors.contains(f))
                        .map(|(k, _)| cell[k])
                        .collect();
                    (effect.cells.iter().position(|c| *c == inner), rest)
                })
                .collect();
            let nonzero: Vec<usize> = effect
                .range()
                .filter(|&c| row[c] != 0.0)
                .map(|c| c - effect.start)
                .collect();
            let mut others: Vec<Vec<usize>> = split.iter().map(|(_, o)| o.clone()).collect();
            others.sort();
            others.dedup();
            let common: Vec<&Vec<usize>> = others
                .iter()
                .filter(|o| {
                    nonzero
                        .iter()
                        .all(|&l| split.iter().any(|(c, r)| *c == Some(l) && r == *o))
                })
                .collect();
            for (k, (c, rest)) in split.iter().enumerate() {
                let column = outer.start + k;
                row[column] = match c {
                    Some(l) if row[effect.start + l] != 0.0 && common.contains(&rest) => {
                        row[effect.start + l] / common.len() as f64
                    }
                    _ => 0.0,
                };
            }
        }
        row
    }
}

fn remove_projections(column: &mut [f64], previous: &[Vec<f64>]) {
    for _ in 0..2 {
        for basis in previous {
            let projection: f64 = column.iter().zip(basis).map(|(a, b)| a * b).sum();
            for (v, &q) in column.iter_mut().zip(basis) {
                *v = (-projection).mul_add(q, *v);
            }
        }
    }
}

fn normalize(column: &mut [f64]) -> bool {
    let norm = column.iter().fold(0.0_f64, |norm, &v| norm.hypot(v));
    if norm == 0.0 {
        return false;
    }
    for v in column {
        *v /= norm;
    }
    true
}

/// The fit on centred covariate columns behind a `Fit`.
pub(crate) struct Centred {
    /// For each column: the column it is centred on and the value taken per unit of that one.
    centre: Vec<Option<(usize, f64)>>,
    /// Z'WZ with the centred columns, the dependents as in `Fit::zwz`.
    zwz: Matrix,
    /// Coefficients before restoring either the covariate or response origins.
    b: Matrix,
    /// The generalized inverse of the centred fit.
    ginv: Matrix,
    /// T by columns (row, value): b = T b_c and G = T G_c T' for the raw columns.
    t: Vec<Vec<(usize, f64)>>,
}

impl Centred {
    pub(crate) fn coordinate(&self, row: &[f64], j: usize) -> f64 {
        self.t[j].iter().map(|&(i, a)| row[i] * a).sum()
    }
}

/// Adds w z z' to `m`.
fn accumulate(m: &mut Matrix, z: &[f64], w: f64) {
    for (a, &za) in z.iter().enumerate() {
        if za == 0.0 {
            continue;
        }
        for (v, &zb) in m[a].iter_mut().zip(z) {
            *v += w * za * zb;
        }
    }
}

/// For each design column of an effect with a covariate: the column it is centred on and the
/// value taken per unit of it. That column is the one of the same cell in the effect without the
/// covariate when `natural`, the effect has one covariate and that effect is in the design,
/// before it or after it (the intercept for x, g for x within g); else the intercept, if there is
/// one. The value is the weighted mean of the column where its parent is 1. Factor columns stay
/// as they are.
fn centring(
    data: &Data,
    effects: &[Effect],
    has_intercept: bool,
    natural: bool,
) -> Vec<Option<(usize, f64)>> {
    let p = effects.last().map_or(0, |e| e.start + e.cells.len());
    let mut parent: Vec<Option<usize>> = vec![None; p];
    for e in effects.iter().filter(|e| !e.covariates.is_empty()) {
        let outer = effects.iter().find(|o| {
            natural
                && e.covariates.len() == 1
                && o.covariates.is_empty()
                && o.factors.len() == e.factors.len()
                && e.factors.iter().all(|f| o.factors.contains(f))
        });
        for (k, cell) in e.cells.iter().enumerate() {
            let own = outer.and_then(|o| {
                let levels: Vec<usize> = o
                    .factors
                    .iter()
                    .map(|f| cell[e.factors.iter().position(|g| g == f).expect("same factors")])
                    .collect();
                o.cells.binary_search(&levels).ok().map(|at| o.start + at)
            });
            parent[e.start + k] = own.or(has_intercept.then_some(0));
        }
    }
    if parent.iter().all(Option::is_none) {
        return vec![None; p];
    }
    // the mean as the first value plus the mean of the deviations from it, so values far from 0
    // and close together keep their digits
    let mut first: Vec<Option<f64>> = vec![None; p];
    let mut sums = vec![(0.0, 0.0); p];
    for i in (0..data.rows()).filter(|&i| data.w(i) > 0.0) {
        let row = design_row(data, effects, i);
        for (j, parent) in parent.iter().enumerate() {
            let Some(parent) = *parent else {
                continue;
            };
            let z = row[parent];
            if z == 0.0 {
                continue;
            }
            let f = *first[j].get_or_insert(row[j] / z);
            sums[j].0 += data.w(i) * z * (row[j] - f * z);
            sums[j].1 += data.w(i) * z * z;
        }
    }
    (0..p)
        .map(|j| match (parent[j], first[j]) {
            (Some(parent), Some(f)) if sums[j].1 > 0.0 => {
                let c = f + sums[j].0 / sums[j].1;
                (c != 0.0 && c.is_finite()).then_some((parent, c))
            }
            _ => None,
        })
        .collect()
}

/// T with X_c = X T on the kept columns, so that b = T b_c and G = T G_c T' are the estimates
/// for the raw columns with every redundant one at 0, as a fit on them gives (for any
/// generalized inverse G' of X'WX, H G' H' is the one with the redundant rows at 0). A kept
/// column centred on a redundant parent (x within the last level of g, which the intercept
/// makes redundant) takes that parent as the sum of kept columns the centred fit gives; None
/// when that sum goes through a centred column.
fn map_back(
    centre: &[Option<(usize, f64)>],
    zwz_c: &Matrix,
    g: &Matrix,
    redundant: &[bool],
) -> Option<Vec<Vec<(usize, f64)>>> {
    let p = g.len();
    let spread = |i: usize| match zwz_c[i][i].sqrt() {
        v if v > 0.0 && v.is_finite() => v,
        _ => 1.0,
    };
    let mut t = vec![Vec::new(); p];
    for j in (0..p).filter(|&j| !redundant[j]) {
        t[j].push((j, 1.0));
        let Some((parent, c)) = centre[j] else {
            continue;
        };
        if !redundant[parent] {
            t[j].push((parent, -c));
            continue;
        }
        // the parent's coefficients on the kept columns: its column of G_c Z_c'WZ_c, rounding
        // residue dropped and whole numbers made whole (factor columns sum with coefficients 1, -1)
        for k in (0..p).filter(|&k| !redundant[k]) {
            let mut a: f64 = (0..p).map(|l| g[k][l] * zwz_c[l][parent]).sum();
            if (a * spread(k) / spread(parent)).abs() <= 1e-10 {
                continue;
            }
            if (a - a.round()).abs() <= 1e-12 * a.abs() {
                a = a.round();
            }
            if centre[k].is_some() {
                return None;
            }
            t[j].push((k, -c * a));
        }
    }
    Some(t)
}

/// T A for T by columns as `map_back` gives it.
fn apply_t(t: &[Vec<(usize, f64)>], a: &Matrix) -> Matrix {
    let mut out = vec![vec![0.0; a.first().map_or(0, Vec::len)]; a.len()];
    for (j, column) in t.iter().enumerate() {
        for &(k, v) in column {
            for (o, x) in out[k].iter_mut().zip(&a[j]) {
                *o += v * x;
            }
        }
    }
    out
}

/// Sweeps `m` on the columns of `order` in turn, skipping a column whose pivot falls to `eps` of
/// `own` (its diagonal, about its centre for a covariate column) or, for a centred column, to
/// 1E-14 of its raw sum of squares in `raw`: R's lm leaves a column out at 1E-7 of its norm, so
/// x * 10 + 1.3E10 stays out as lm leaves it out while x + 1E6 stays in.
fn sweep_judged(
    m: &Matrix,
    own: &[f64],
    raw: &Matrix,
    centred: &[bool],
    order: &[usize],
    eps: f64,
) -> (Matrix, Vec<bool>) {
    let mut out = m.clone();
    let mut swept = vec![false; m.len()];
    for &k in order {
        let pivot = out[k][k];
        // a column put back raw can be 0 about its centre (x constant within a cell) and still
        // be a column: it is kept when its raw part is not in what is already swept
        let size = if centred[k] { raw[k][k] } else { own[k] };
        if size > 0.0 && pivot > eps * own[k] && (!centred[k] || pivot > 1e-14 * raw[k][k]) {
            crate::matrix::sweep_with(&mut out, k, |_, _, a, b, pivot| {
                partial::sweep_product(a, b, pivot)
            });
            swept[k] = true;
        }
    }
    (out, swept)
}

/// One source of a univariate test.
struct Source {
    label: String,
    ss: f64,
    df: f64,
    tested: bool,
}

#[derive(Clone)]
struct Flags {
    etasq: bool,
    opower: bool,
    alpha: f64,
    /// ROBUST: the covariance of the coefficients that custom tests use instead of the model's.
    psi: Option<Matrix>,
}

/// The noncentrality F times df1 and the power of the F test at `alpha`.
pub(crate) fn power_f(f: f64, df1: f64, df2: f64, alpha: f64) -> (f64, f64) {
    let lambda = f * df1;
    (lambda, power_lambda(lambda, df1, df2, alpha))
}

/// The power of an F test at `alpha` with noncentrality `lambda`.
pub(crate) fn power_lambda(lambda: f64, df1: f64, df2: f64, alpha: f64) -> f64 {
    1.0 - noncentral_f_cdf(f_quantile(alpha, df1, df2), df1, df2, lambda)
}

/// The noncentrality |t| and the power of the two-sided t test at `alpha`.
pub(crate) fn power_t(t: f64, df: f64, alpha: f64) -> (f64, f64) {
    let (c, crit) = (t.abs(), t_quantile(alpha / 2.0, df));
    (
        c,
        1.0 - noncentral_t_cdf(crit, df, c) + noncentral_t_cdf(-crit, df, c),
    )
}

/// The columns and rows of an F test table: SS, df, MS, F, Sig. and the optional statistics.
fn f_table(
    title: &str,
    sources: &[Source],
    sse: f64,
    dfe: f64,
    flags: &Flags,
    first_header: &str,
    caption: String,
) -> Table {
    let mut columns = vec![
        first_header.to_string(),
        "Sum of Squares".into(),
        "df".into(),
        "Mean Square".into(),
        "F".into(),
        "Sig.".into(),
    ];
    if flags.etasq {
        columns.push("Partial Eta Squared".into());
    }
    if flags.opower {
        columns.push("Noncent. Parameter".into());
        columns.push("Observed Power".into());
    }
    let mse = sse / dfe;
    let rows = sources
        .iter()
        .map(|s| {
            let ms = s.ss / s.df;
            let f = ms / mse;
            let mut row = vec![
                text(s.label.clone()),
                number(Some(s.ss)),
                number(Some(s.df)),
                // the totals have no mean square
                number((s.df > 0.0 && !s.label.ends_with("Total")).then_some(ms)),
            ];
            let tested = s.tested && s.df > 0.0 && dfe > 0.0;
            row.push(number(tested.then_some(f)));
            row.push(number(tested.then(|| f_p(f, s.df, dfe))));
            if flags.etasq {
                row.push(number(tested.then(|| s.ss / (s.ss + sse))));
            }
            if flags.opower {
                let power = tested.then(|| power_f(f, s.df, dfe, flags.alpha));
                row.push(number(power.map(|p| p.0)));
                row.push(number(power.map(|p| p.1)));
            }
            row
        })
        .collect();
    Table {
        title: title.into(),
        row_headers: 1,
        column_groups: vec![Vec::new(); columns.len()],
        columns,
        rows,
        caption: Some(caption),
        ..Table::default()
    }
}

/// min(p, 1) for an adjusted significance that keeps a missing one (NaN) missing: `f64::min`
/// returns 1 for NaN, which reads as "no difference" where there was no test at all.
pub(crate) fn at_most_one(p: f64) -> f64 {
    if p > 1.0 { 1.0 } else { p }
}

pub(crate) fn adjusted(p: f64, m: f64, adjustment: Adjustment) -> f64 {
    match adjustment {
        Adjustment::Lsd => p,
        Adjustment::Bonferroni => at_most_one(p * m),
        Adjustment::Sidak => 1.0 - (1.0 - p).powf(m),
    }
}

/// The t value of a two-sided interval at `alpha`, adjusted for m comparisons.
pub(crate) fn adjusted_t(alpha: f64, m: f64, df: f64, adjustment: Adjustment) -> f64 {
    let level = match adjustment {
        Adjustment::Lsd => alpha,
        Adjustment::Bonferroni => alpha / m,
        Adjustment::Sidak => 1.0 - (1.0 - alpha).powf(1.0 / m),
    };
    t_quantile(level / 2.0, df)
}

pub(crate) fn adjustment_name(a: Adjustment) -> &'static str {
    match a {
        Adjustment::Lsd => "Least Significant Difference (equivalent to no adjustments)",
        Adjustment::Bonferroni => "Bonferroni",
        Adjustment::Sidak => "Sidak",
    }
}

pub(crate) fn percent_title(alpha: f64) -> String {
    let p = 100.0 * (1.0 - alpha);
    if (p - p.round()).abs() < 1e-9 {
        format!("{p:.0}%")
    } else {
        format!("{}%", (p * 1e6).round() / 1e6)
    }
}

/// Every combination of one level from each list, the first outermost.
pub(crate) fn combinations(sizes: &[usize]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![Vec::new()];
    for &n in sizes {
        out = out
            .into_iter()
            .flat_map(|prefix| {
                (0..n).map(move |l| {
                    let mut next = prefix.clone();
                    next.push(l);
                    next
                })
            })
            .collect();
    }
    out
}

/// The design of a model from its terms: each factor and covariate named, factors not repeated
/// within a term, covariates not nested.
pub(crate) fn effects_of(
    terms: &[Term],
    factor_names: &[String],
    covariate_names: &[String],
) -> Result<Vec<Effect>, Error> {
    let mut out: Vec<Effect> = Vec::new();
    for term in terms {
        let mut parts = Vec::new();
        for name in &term.variables {
            if let Some(f) = factor_names
                .iter()
                .position(|n| n.eq_ignore_ascii_case(name))
            {
                if parts.contains(&Part::Factor(f)) {
                    return Err(Error(format!(
                        "{} names the factor {name} twice",
                        term.label
                    )));
                }
                parts.push(Part::Factor(f));
            } else if let Some(c) = covariate_names
                .iter()
                .position(|n| n.eq_ignore_ascii_case(name))
            {
                if term.label.contains('(') && term.label.contains(name.as_str()) {
                    let nested_cov = term
                        .label
                        .find('(')
                        .is_some_and(|at| term.label[at..].contains(name.as_str()));
                    if nested_cov {
                        return Err(Error(format!(
                            "{}: a covariate cannot be nested",
                            term.label
                        )));
                    }
                }
                parts.push(Part::Covariate(c));
            } else {
                return Err(Error(format!(
                    "{name} in the design is neither a factor nor a covariate of the model"
                )));
            }
        }
        let factors: Vec<usize> = parts
            .iter()
            .filter_map(|p| match p {
                Part::Factor(f) => Some(*f),
                Part::Covariate(_) => None,
            })
            .collect();
        let mut covariates: Vec<usize> = parts
            .iter()
            .filter_map(|p| match p {
                Part::Covariate(c) => Some(*c),
                Part::Factor(_) => None,
            })
            .collect();
        covariates.sort_unstable();
        let mut set = factors.clone();
        set.sort_unstable();
        let duplicate = out.iter().any(|e| {
            let mut other = e.factors.clone();
            other.sort_unstable();
            other == set && e.covariates == covariates
        });
        if duplicate {
            continue;
        }
        out.push(Effect {
            label: term.label.clone(),
            parts,
            factors,
            covariates,
            cells: Vec::new(),
            start: 0,
        });
    }
    // the intercept first
    out.sort_by_key(|e| !e.is_intercept());
    Ok(out)
}

pub(crate) fn intercept_term() -> Term {
    Term {
        variables: Vec::new(),
        label: "Intercept".into(),
    }
}

/// The default design: the intercept, the covariates, the full factorial of the factors.
pub(crate) fn default_terms(
    factors: &[String],
    covariates: &[String],
    intercept: bool,
) -> Vec<Term> {
    let mut terms = Vec::new();
    if intercept {
        terms.push(intercept_term());
    }
    for c in covariates {
        terms.push(Term {
            variables: vec![c.clone()],
            label: c.clone(),
        });
    }
    let k = factors.len();
    for size in 1..=k {
        let mut subsets: Vec<Vec<usize>> = Vec::new();
        let mut pick = |set: Vec<usize>| subsets.push(set);
        fn choose(
            start: usize,
            k: usize,
            size: usize,
            current: &mut Vec<usize>,
            out: &mut dyn FnMut(Vec<usize>),
        ) {
            if current.len() == size {
                out(current.clone());
                return;
            }
            for i in start..k {
                current.push(i);
                choose(i + 1, k, size, current, out);
                current.pop();
            }
        }
        choose(0, k, size, &mut Vec::new(), &mut pick);
        for set in subsets {
            let names: Vec<String> = set.iter().map(|&i| factors[i].clone()).collect();
            terms.push(Term {
                label: names.join(" * "),
                variables: names,
            });
        }
    }
    terms
}

pub(crate) fn key_value_text(variable: &Variable, key: &Key) -> String {
    match key {
        Key::Number(n) => category_text(*n, variable.format()),
        Key::Text(t) => t.trim_end().to_string(),
    }
}

/// The cases of a linear model: those whose rounded case weight and regression weight are
/// positive and whose dependents, factors and covariates are all valid, with the levels of
/// the factors sorted. Also returns the level texts as tables show them (SET TNUMBERS).
pub(crate) fn model_data(
    data: &Dataset,
    shown: &Shown,
    dep_vars: &[Variable],
    factor_vars: &[Variable],
    cov_vars: &[Variable],
    regwgt: Option<&Variable>,
    include: bool,
) -> Result<(Data, Vec<Vec<String>>), Error> {
    let cases = data.case_count();
    let weights = case_weights(data)?;
    let numeric = |v: &Variable, k: usize| -> Option<f64> {
        if !crate::means::is_valid(v, k, include) {
            return None;
        }
        match v.values() {
            Values::Numeric(values) => values.get(k),
            Values::String(_) => None,
        }
    };
    let factor_keys: Vec<Vec<Option<Key>>> =
        factor_vars.iter().map(|v| categories(v, include)).collect();
    let mut rows: Vec<usize> = Vec::new();
    for k in 0..cases {
        let f = weights.as_ref().map_or(1.0, |w| w[k].round());
        let g = match &regwgt {
            Some(v) => numeric(v, k).unwrap_or(0.0),
            None => 1.0,
        };
        let valid = f > 0.0
            && g > 0.0
            && dep_vars.iter().all(|v| numeric(v, k).is_some())
            && cov_vars.iter().all(|v| numeric(v, k).is_some())
            && factor_keys.iter().all(|col| col[k].is_some());
        if valid {
            rows.push(k);
        }
    }
    let mut levels: Vec<Vec<Key>> = Vec::new();
    for col in &factor_keys {
        let mut found: Vec<Key> =
            distinct_keys(rows.iter().map(|&k| col[k].as_ref().expect("valid")));
        found.sort_by(|a, b| a.compare(b));
        levels.push(found);
    }
    // the levels as tables show them (SET TNUMBERS)
    let level_texts: Vec<Vec<String>> = factor_vars
        .iter()
        .zip(&levels)
        .map(|(v, ls)| ls.iter().map(|k| shown.value(v, k)).collect())
        .collect();
    let labels = Shown::labels(shown.currencies.clone());
    let d = Data {
        factors: factor_vars.iter().map(|v| v.name().to_string()).collect(),
        factor_texts: factor_vars.iter().map(|v| shown.variable(v)).collect(),
        values: factor_vars
            .iter()
            .zip(&levels)
            .map(|(v, ls)| ls.iter().map(|k| key_value_text(v, k)).collect())
            .collect(),
        labels: factor_vars
            .iter()
            .zip(&levels)
            .map(|(v, ls)| ls.iter().map(|k| labels.value(v, k)).collect())
            .collect(),
        // the Value Label column, which SET TNUMBERS=VALUES leaves out
        labelled: factor_vars.iter().any(|v| !v.value_labels().is_empty())
            && shown.values != Show::Plain,
        covariates: cov_vars.iter().map(|v| v.name().to_string()).collect(),
        level: rows
            .iter()
            .map(|&k| {
                factor_keys
                    .iter()
                    .zip(&levels)
                    .map(|(col, ls)| {
                        let key = col[k].as_ref().expect("valid");
                        ls.binary_search_by(|l| l.compare(key)).expect("a level")
                    })
                    .collect()
            })
            .collect(),
        cov: rows
            .iter()
            .map(|&k| {
                cov_vars
                    .iter()
                    .map(|v| numeric(v, k).expect("valid"))
                    .collect()
            })
            .collect(),
        y: rows
            .iter()
            .map(|&k| {
                dep_vars
                    .iter()
                    .map(|v| numeric(v, k).expect("valid"))
                    .collect()
            })
            .collect(),
        f: rows
            .iter()
            .map(|&k| weights.as_ref().map_or(1.0, |w| w[k].round()))
            .collect(),
        g: rows
            .iter()
            .map(|&k| {
                regwgt
                    .as_ref()
                    .map_or(1.0, |v| numeric(v, k).expect("valid"))
            })
            .collect(),
        case: rows,
    };
    Ok((d, level_texts))
}

impl Engine {
    pub(crate) fn glm(&mut self, command: &Glm) -> Result<Vec<Table>, Error> {
        let data = self.active()?;
        let shown = self.shown();
        let dependents = self.expand(&command.dependents)?;
        let factor_names = self.expand(&command.factors)?;
        let covariate_names = self.expand(&command.covariates)?;
        let name = command.command;
        if name == "UNIANOVA" && dependents.len() > 1 {
            return Err(Error(
                "UNIANOVA takes one dependent variable; GLM analyzes several".into(),
            ));
        }
        let mut seen: Vec<String> = Vec::new();
        for n in dependents
            .iter()
            .chain(&factor_names)
            .chain(&covariate_names)
        {
            if seen.iter().any(|s| s.eq_ignore_ascii_case(n)) {
                return Err(Error(format!(
                    "{n} appears more than once among the dependent variables, factors and covariates"
                )));
            }
            seen.push(n.clone());
        }
        let dep_vars: Vec<Variable> = dependents
            .iter()
            .map(|n| data.variable(n))
            .collect::<Result<_, _>>()?;
        let factor_vars: Vec<Variable> = factor_names
            .iter()
            .map(|n| data.variable(n))
            .collect::<Result<_, _>>()?;
        let cov_vars: Vec<Variable> = covariate_names
            .iter()
            .map(|n| data.variable(n))
            .collect::<Result<_, _>>()?;
        for v in dep_vars.iter().chain(&cov_vars) {
            if v.is_string() {
                return Err(Error(format!(
                    "{name} needs numeric dependent variables and covariates, but {} is a string variable",
                    v.name()
                )));
            }
        }
        let cases = data.case_count();
        let regwgt = match &command.regwgt {
            Some(n) => {
                let v = data.variable(n)?;
                if v.is_string() {
                    return Err(Error(format!(
                        "REGWGT needs a numeric variable, but {n} is a string variable"
                    )));
                }
                Some(v)
            }
            None => None,
        };
        let (d, level_texts) = model_data(
            data,
            &shown,
            &dep_vars,
            &factor_vars,
            &cov_vars,
            regwgt.as_ref(),
            command.include,
        )?;
        if d.rows() == 0 {
            return Err(Error(format!(
                "{name}: no case has valid values on every variable"
            )));
        }
        let terms = match &command.design {
            Some(terms) => {
                let mut terms = terms.clone();
                if command.intercept && !terms.iter().any(|t| t.variables.is_empty()) {
                    terms.insert(0, intercept_term());
                }
                terms
            }
            None => default_terms(&factor_names, &covariate_names, command.intercept),
        };
        let mut effects = effects_of(&terms, &factor_names, &covariate_names)?;
        // an effect that is not nested shows its variables as tables do; a nested one as written
        let covariate_texts: Vec<String> = cov_vars.iter().map(|v| shown.variable(v)).collect();
        for e in effects
            .iter_mut()
            .filter(|e| !e.is_intercept() && !e.label.contains('('))
        {
            let parts = e.parts.iter().map(|p| match p {
                Part::Factor(f) => d.factor_texts[*f].clone(),
                Part::Covariate(c) => covariate_texts[*c].clone(),
            });
            e.label = parts.collect::<Vec<_>>().join(" * ");
        }
        if effects.is_empty() {
            return Err(Error(format!("{name}: the design has no effects")));
        }
        let mut warnings = Vec::new();
        if !command.measures.is_empty() && command.wsfactors.is_empty() {
            return Err(Error(format!(
                "{name}: MEASURE is for a repeated measures model and needs WSFACTOR"
            )));
        }
        if !command.random.is_empty() && !command.wsfactors.is_empty() {
            return Err(Error(format!(
                "{name}: RANDOM cannot be used with WSFACTOR (a model with a within-subjects factor)"
            )));
        }
        if !command.random.is_empty() {
            let uses: Vec<&str> = [
                ("PRINT PARAMETER", command.print.parameter),
                ("EMMEANS", !command.emmeans.is_empty()),
                ("POSTHOC", !command.posthoc.is_empty()),
                ("CONTRAST", !command.contrasts.is_empty()),
                ("LMATRIX", !command.lmatrix.is_empty()),
                ("ROBUST", command.robust.is_some()),
            ]
            .into_iter()
            .filter_map(|(name, given)| given.then_some(name))
            .collect();
            if !uses.is_empty() {
                warnings.push(format!(
                    "{name}: with RANDOM, {} keep the error mean square of the fixed-effects model, not the error terms of the mixed model",
                    uses.join(", ")
                ));
            }
        }
        // RANDOM makes each dependent a univariate model, where ROBUST applies
        if command.robust.is_some()
            && (!command.wsfactors.is_empty()
                || (dependents.len() > 1 && command.random.is_empty()))
        {
            warnings.push(format!(
                "{name}: ROBUST applies to a model with one dependent variable and is ignored"
            ));
        }
        if let Some((_, names)) = command
            .save
            .iter()
            .find(|(_, n)| n.len() > dependents.len())
        {
            return Err(Error(format!(
                "{name} /SAVE: {} new names for {} dependent variables; give one name per dependent variable at most",
                names.len(),
                dependents.len()
            )));
        }
        if command.outfile.is_some()
            && (dependents.len() > 1 || !command.wsfactors.is_empty() || !command.random.is_empty())
        {
            return Err(Error(format!(
                "{name}: OUTFILE is for a model with one dependent variable, without WSFACTOR and RANDOM"
            )));
        }
        // the fit keeps only the cross-products, so the size of the design does not grow with the
        // cases (OUTFILE DESIGN and the heteroskedasticity tests guard what they build)
        check_cross_products(name, &d, &effects)?;
        let label_of = |f: usize, l: usize| level_texts[f][l].clone();
        let dependent_texts: Vec<String> = dep_vars.iter().map(|v| shown.variable(v)).collect();
        let mut tables = Vec::new();
        if !command.wsfactors.is_empty() {
            tables.extend(self.repeated_measures(
                command,
                &d,
                effects.clone(),
                &dependent_texts,
                &mut warnings,
                &label_of,
            )?);
            // each dependent variable is saved on its own, as in the multivariate model
            if !command.save.is_empty() {
                for (j, dependent) in dependents.iter().enumerate() {
                    let dj = d.only(j);
                    let fj = Fit::new_centered(&dj, effects.clone(), &dj.y, command.eps);
                    self.save_glm(command, &dj, &fj, (j, dependent), cases)?;
                }
            }
        } else if !command.random.is_empty() && dependents.len() > 1 {
            // RANDOM is always a univariate mixed-model analysis: the whole univariate output
            // for each dependent
            for (j, text) in dependent_texts.iter().enumerate() {
                let dj = d.only(j);
                let fj = Fit::new_centered(&dj, effects.clone(), &dj.y, command.eps);
                let mut out = univariate(command, &dj, &fj, text, &label_of, &mut warnings)?;
                // the Between-Subjects Factors table is the same for every dependent
                out.retain(|t| j == 0 || t.title != "Between-Subjects Factors");
                tables.extend(out);
                let charts = plots(command, &dj, &fj, text, &label_of)?;
                self.charts.extend(charts);
                if !command.save.is_empty() {
                    self.save_glm(command, &dj, &fj, (j, &dependents[j]), cases)?;
                }
            }
        } else if dependents.len() > 1 {
            tables.extend(self.multivariate_model(
                command,
                &d,
                effects,
                &dependents,
                &dependent_texts,
                cases,
                &label_of,
                &mut warnings,
            )?);
        } else {
            let y: Vec<Vec<f64>> = d.y.clone();
            let fit = Fit::new_centered(&d, effects, &y, command.eps);
            tables.extend(univariate(
                command,
                &d,
                &fit,
                &dependent_texts[0],
                &label_of,
                &mut warnings,
            )?);
            let charts = plots(command, &d, &fit, &dependent_texts[0], &label_of)?;
            self.charts.extend(charts);
            if !command.save.is_empty() {
                self.save_glm(command, &d, &fit, (0, &dependents[0]), cases)?;
            }
            if let Some(out) = &command.outfile {
                self.glm_outfile(command, out, &d, &fit, &dependent_texts[0])?;
            }
        }
        // the dependents of the multivariate model repeat the same warnings
        let mut seen = std::collections::HashSet::new();
        warnings.retain(|w| seen.insert(w.clone()));
        for w in warnings {
            self.warn(w);
        }
        Ok(tables)
    }

    /// OUTFILE: the covariance (COVB) or correlation (CORB) matrix of the parameters, with the
    /// estimates, standard errors, residual degrees of freedom and significances, and the
    /// design matrix (DESIGN, one row per case used and a column DES_k per parameter).
    fn glm_outfile(
        &mut self,
        command: &Glm,
        out: &statscraft_syntax::GlmOutfile,
        d: &Data,
        fit: &Fit,
        dependent: &str,
    ) -> Result<(), Error> {
        let name = command.command;
        let names: Vec<String> = fit
            .effects
            .iter()
            .flat_map(|e| e.cells.iter().map(move |cell| parameter_name(d, e, cell)))
            .collect();
        let size = fit.p;
        let dfe = fit.df_error();
        let mse = fit.s[0][0] / dfe;
        let estimated: Vec<usize> = (0..size).filter(|&j| !fit.redundant[j]).collect();
        let columns: Vec<String> = (1..=size).map(|k| format!("P{k}")).collect();
        let labels: Vec<Option<String>> = names.iter().cloned().map(Some).collect();
        for (target, correlations) in [(&out.covb, false), (&out.corb, true)] {
            let Some(target) = target else {
                continue;
            };
            let mut file = crate::matrix_file::MatrixRows::new(columns.clone(), labels.clone());
            for &j in &estimated {
                let mut row = vec![f64::NAN; size];
                for &l in &estimated {
                    row[l] = if correlations {
                        fit.ginv[j][l] / geometric_mean(fit.ginv[j][j], fit.ginv[l][l])
                    } else {
                        mse * fit.ginv[j][l]
                    };
                }
                file.push(if correlations { "CORR" } else { "COV" }, &names[j], row);
            }
            let mut estimate = vec![f64::NAN; size];
            let mut error = vec![f64::NAN; size];
            let mut freedom = vec![f64::NAN; size];
            let mut significance = vec![f64::NAN; size];
            for j in 0..size {
                if fit.redundant[j] {
                    estimate[j] = 0.0;
                    continue;
                }
                let b = fit.b[j][0];
                let se = (mse * fit.ginv[j][j]).sqrt();
                estimate[j] = b;
                error[j] = se;
                freedom[j] = dfe;
                significance[j] = t_p(b / se, dfe);
            }
            file.push("EST", dependent, estimate);
            file.push("SE", dependent, error);
            file.push("DF", dependent, freedom);
            file.push("SIG", dependent, significance);
            let part = self.matrix_part(name, &file)?;
            self.glm_out(target, part)?;
        }
        if let (Some(target), Some(hc)) = (&out.hccovb, command.robust) {
            // the robust covariance matrix holds its diagonal terms only, as the manual says;
            // then the robust standard errors and the significances of t on the error df
            let variances = fit.parameter_variances(&robust_covariance(d, fit, hc));
            let mut file = crate::matrix_file::MatrixRows::new(columns.clone(), labels.clone());
            for &j in &estimated {
                let mut row = vec![f64::NAN; size];
                row[j] = variances[j];
                file.push("COV", &names[j], row);
            }
            let mut estimate = vec![f64::NAN; size];
            let mut error = vec![f64::NAN; size];
            let mut freedom = vec![f64::NAN; size];
            let mut significance = vec![f64::NAN; size];
            for j in 0..size {
                if fit.redundant[j] {
                    estimate[j] = 0.0;
                    continue;
                }
                let b = fit.b[j][0];
                let se = variances[j].sqrt();
                estimate[j] = b;
                error[j] = se;
                freedom[j] = dfe;
                significance[j] = t_p(b / se, dfe);
            }
            file.push("EST", dependent, estimate);
            file.push("SE", dependent, error);
            file.push("DF", dependent, freedom);
            file.push("SIG", dependent, significance);
            let part = self.matrix_part(name, &file)?;
            self.glm_out(target, part)?;
        }
        if let Some(target) = &out.effect {
            // the Tests of Between-Subjects Effects as numbers: a record for every row of the
            // table, the source in SOURCE_
            // Any comparison warnings have already been issued for the displayed table.
            let sscp = effect_sscp(fit, d, command.sstype, &mut Vec::new());
            let (table, _) = between_subjects(command, d, fit, &flags_of(command), &sscp);
            let mut part = Dataset::new(table.rows.len());
            let sources: Vec<String> = table
                .rows
                .iter()
                .map(|row| match &row[0] {
                    Cell::Text(t) => t.clone(),
                    _ => String::new(),
                })
                .collect();
            let width = sources.iter().map(String::len).max().unwrap_or(1).max(8);
            part.set_string_values("SOURCE_", width, sources)?;
            for (c, column) in table.columns.iter().enumerate().skip(1) {
                let (variable, label) = match column.as_str() {
                    _ if c == 1 => ("SS", "Sum of squares"),
                    "df" => ("DF", "Degrees of freedom"),
                    "Mean Square" => ("MS", "Mean square"),
                    "F" => ("F", "F statistic"),
                    "Sig." => ("SIG", "Significance of F"),
                    "Partial Eta Squared" => ("ETASQ", "Partial eta squared"),
                    "Noncent. Parameter" => ("NONCENT", "Noncentrality parameter"),
                    "Observed Power" => ("POWER", "Observed power"),
                    _ => continue,
                };
                let values = table
                    .rows
                    .iter()
                    .map(|row| match row[c] {
                        Cell::Number(n) => Some(n),
                        _ => None,
                    })
                    .collect();
                part.set_numeric_values(variable, values)?;
                part.set_variable_label(variable, Some(label))?;
            }
            let part = self.with_split_variables(name, "/OUTFILE", "of the file", part)?;
            self.glm_out(target, part)?;
        }
        if let Some(target) = &out.design {
            // the file holds the whole design, a value for every case and parameter
            check_columns(&format!("{name} /OUTFILE DESIGN"), d, &fit.effects)?;
            let x = fit.design(d);
            let mut part = Dataset::new(x.len());
            for k in 0..size {
                let column = x.iter().map(|row| Some(row[k])).collect();
                let variable = format!("DES_{}", k + 1);
                part.set_numeric_values(&variable, column)?;
                part.set_format(&variable, "F10.4")?;
                part.set_variable_label(&variable, Some(&names[k]))?;
            }
            let part = self.with_split_variables(name, "/OUTFILE", "of the file", part)?;
            self.glm_out(target, part)?;
        }
        Ok(())
    }

    /// One OUTFILE file of the running group: written at once, or under SPLIT FILE kept (with
    /// the split variables in front) and joined with the other groups' after the last group.
    fn glm_out(&mut self, target: &str, part: Dataset) -> Result<(), Error> {
        if self.split_group.is_none() {
            return self.write_data_file(target, part);
        }
        self.named_parts.push((target.to_string(), part));
        Ok(())
    }

    fn save_glm(
        &mut self,
        command: &Glm,
        d: &Data,
        fit: &Fit,
        (j, dependent): (usize, &str),
        cases: usize,
    ) -> Result<(), Error> {
        if command.regwgt.is_none()
            && command
                .save
                .iter()
                .any(|(t, _)| matches!(t, GlmTemp::Wpred | GlmTemp::Wresid))
        {
            return Err(Error("SAVE WPRED and WRESID need a REGWGT variable".into()));
        }
        let mse = fit.s[0][0] / fit.df_error();
        let values: Vec<[f64; 10]> = (0..d.rows())
            .map(|i| {
                let x = &fit.row(d, i);
                let pred: f64 = x.iter().zip(&fit.b).map(|(x, b)| x * b[0]).sum();
                let pi: f64 = (0..fit.p)
                    .map(|a| {
                        (0..fit.p)
                            .map(|b| x[a] * fit.ginv[a][b] * x[b])
                            .sum::<f64>()
                    })
                    .sum();
                let w = d.g[i];
                let e = d.y[i][0] - pred;
                let se_e = (mse * (1.0 / w - pi)).sqrt();
                let sresid = e / se_e;
                let fine = w * pi < 1.0;
                [
                    pred,
                    w.sqrt() * pred,
                    e,
                    w.sqrt() * e,
                    if fine { e / (1.0 / w - pi) } else { f64::NAN },
                    e / (mse / w).sqrt(),
                    if fine { sresid } else { f64::NAN },
                    (mse * pi).sqrt(),
                    if fine {
                        sresid * sresid * (pi / (1.0 / w - pi)) / fit.rank as f64
                    } else {
                        f64::NAN
                    },
                    w * pi,
                ]
            })
            .collect();
        let temps = [
            (GlmTemp::Pred, "PRE", "Predicted Value"),
            (GlmTemp::Wpred, "WPR", "Weighted Predicted Value"),
            (GlmTemp::Resid, "RES", "Residual"),
            (GlmTemp::Wresid, "WRE", "Weighted Residual"),
            (GlmTemp::Dresid, "DRE", "Deleted Residual"),
            (GlmTemp::Zresid, "ZRE", "Standardized Residual"),
            (GlmTemp::Sresid, "SRE", "Studentized Residual"),
            (GlmTemp::Sepred, "SEP", "Standard Error of Predicted Value"),
            (GlmTemp::Cook, "COO", "Cook's Distance"),
            (GlmTemp::Lever, "LEV", "Uncentered Leverage Value"),
        ];
        let name = command.command;
        self.all_or_nothing(|engine| {
            let data = engine.active_mut()?;
            for (temp, given) in &command.save {
                let at = temps.iter().position(|t| t.0 == *temp).expect("listed");
                let (_, root, what) = temps[at];
                let var = match given.get(j) {
                    Some(n) => n.clone(),
                    None => {
                        let mut n = 1;
                        while data.variable_index(&format!("{root}_{n}")).is_some() {
                            n += 1;
                        }
                        format!("{root}_{n}")
                    }
                };
                if data.variable_index(&var).is_some() {
                    return Err(Error(format!(
                        "{name} /SAVE: variable {var} already exists"
                    )));
                }
                let mut column = vec![None; cases];
                for (i, &k) in d.case.iter().enumerate() {
                    let v = values[i][at];
                    column[k] = v.is_finite().then_some(v);
                }
                data.set_numeric_values(&var, column)?;
                data.set_variable_label(&var, Some(&format!("{what} for {dependent}")))?;
                data.set_format(&var, "F11.5")?;
                data.set_measure(&var, Measure::Scale)?;
            }
            Ok(())
        })
    }
}

/// The hypothesis SSCP and df of each effect. An unavailable comparison has NaN
/// for both the df and every entry of its matrix, rendered as empty cells.
fn effect_sscp(
    fit: &Fit,
    data: &Data,
    sstype: u8,
    warnings: &mut Vec<String>,
) -> Vec<(Matrix, f64)> {
    effect_tests(fit, data, sstype, false, warnings).sscp
}

#[derive(Default)]
pub(crate) struct EffectTests {
    pub(crate) sscp: Vec<(Matrix, f64)>,
    // When requested, Some for a usable full-model hypothesis, including
    // an empty matrix for a redundant effect. SSCP can be valid on its own.
    pub(crate) automatic: Vec<Option<Matrix>>,
}

fn effect_tests(
    fit: &Fit,
    data: &Data,
    sstype: u8,
    automatic: bool,
    warnings: &mut Vec<String>,
) -> EffectTests {
    use partial::{Comparisons, Selection};
    let comparisons = Comparisons::new(fit, data);
    let mut tests = EffectTests::default();
    let mut partial = |e: usize, before: &Selection, after: &Selection| {
        let effect = &fit.effects[e];
        let (ss, df) = comparisons.test(before, after, effect, warnings);
        tests.sscp.push((ss, df));
        let compatible =
            df == 0.0 || (df.is_finite() && comparisons.compatible(before, after, e, warnings));
        if automatic {
            let l = if !compatible {
                None
            } else if df == 0.0 {
                Some(Vec::new())
            } else {
                Some(comparisons.automatic(before, after, e, sstype, warnings))
            };
            tests.automatic.push(l);
        }
    };
    match sstype {
        1 => {
            let mut order = Vec::new();
            let mut before = Selection::new(fit, &[]);
            for (e, effect) in fit.effects.iter().enumerate() {
                order.extend(effect.range());
                let after = Selection::new(fit, &order);
                partial(e, &before, &after);
                before = after;
            }
        }
        2 => {
            for (e, effect) in fit.effects.iter().enumerate() {
                let mut order = fit.type2_before(e);
                let before = Selection::new(fit, &order);
                order.extend(effect.range());
                let after = Selection::new(fit, &order);
                partial(e, &before, &after);
            }
        }
        _ => {
            for e in 0..fit.effects.len() {
                let l = fit.type34(e, sstype == 4);
                let (ss, df) = fit.hypothesis(&l, None, None);
                tests.sscp.push((ss, df as f64));
                if automatic {
                    tests.automatic.push(Some(l));
                }
            }
        }
    }
    tests
}

fn flags_of(command: &Glm) -> Flags {
    Flags {
        etasq: command.print.etasq,
        opower: command.print.opower,
        alpha: command.alpha,
        psi: None,
    }
}

fn power_note(flags: &Flags) -> String {
    if flags.opower {
        format!(" Computed using alpha = {}.", flags.alpha)
    } else {
        String::new()
    }
}

/// The tables of the univariate model.
fn univariate(
    command: &Glm,
    d: &Data,
    fit: &Fit,
    dependent: &str,
    label_of: &dyn Fn(usize, usize) -> String,
    warnings: &mut Vec<String>,
) -> Result<Vec<Table>, Error> {
    let mut out = Vec::new();
    let flags = flags_of(command);
    out.push(between_factors(d));
    if command.print.descriptive {
        out.push(descriptive_table(d, 0, dependent, label_of));
    }
    if command.print.homogeneity {
        match levene(d, fit) {
            Some(t) => out.push(t),
            None => warnings.push("Levene's test needs at least one factor".into()),
        }
    }
    let automatic = command.print.lmatrix || command.robust.is_some() || !command.random.is_empty();
    let tests = effect_tests(fit, d, command.sstype, automatic, warnings);
    let sscp = &tests.sscp;
    if command.random.is_empty() {
        let (mut table, r2) = between_subjects(command, d, fit, &flags, sscp);
        table.caption = Some(format!(
            "Dependent Variable: {dependent}. Type {} sums of squares. {r2}.{}",
            roman(command.sstype),
            power_note(&flags)
        ));
        out.push(table);
    } else {
        out.extend(crate::glm_random::random_tables(
            command, d, fit, dependent, warnings, &tests,
        )?);
    }
    if command.print.parameter {
        let dfe = fit.df_error();
        out.push(parameter_table(
            command,
            d,
            fit,
            dependent,
            &flags,
            fit.s[0][0] / dfe,
            dfe,
        ));
    }
    let mut robust_flags = None;
    if let Some(hc) = command.robust {
        let psi = robust_covariance(d, fit, hc);
        out.push(robust_parameter_table(command, d, fit, dependent, hc, &psi));
        out.push(robust_effects_table(
            command,
            fit,
            dependent,
            hc,
            &psi,
            &tests.automatic,
        ));
        robust_flags = Some(Flags {
            psi: Some(psi),
            ..flags.clone()
        });
    }
    if command.print.lof {
        out.push(lack_of_fit(d, fit, dependent, &flags));
    }
    out.extend(heteroskedasticity_tests(
        command, d, fit, dependent, warnings,
    )?);
    out.extend(design_matrix_tables(command, d, fit, &tests.automatic));
    for (what, given) in [
        ("MMATRIX", command.mmatrix.is_some()),
        ("PRINT RSSCP", command.print.rsscp),
        ("PRINT TEST(SSCP)", command.print.sscp),
        ("PRINT TEST(MMATRIX)", command.print.mmatrix),
    ] {
        if given {
            warnings.push(format!(
                "{what} applies only to GLM with several dependent variables and no RANDOM, and is ignored"
            ));
        }
    }
    out.extend(custom_hypotheses(
        command,
        d,
        fit,
        (None, None),
        &[dependent.to_string()],
        &flags,
        warnings,
    )?);
    if let Some(robust) = &robust_flags {
        out.extend(custom_hypotheses(
            command,
            d,
            fit,
            (None, None),
            &[dependent.to_string()],
            robust,
            warnings,
        )?);
    }
    out.extend(error_term_tests(command, d, fit, sscp, warnings)?);
    out.extend(means_and_posthoc(
        command, d, fit, dependent, &flags, label_of, warnings,
    )?);
    Ok(out)
}

/// The TEST subcommands: each tests an effect against the mean square of a linear combination
/// of other effects (or a given mean square), with Satterthwaite's degrees of freedom for a
/// combination unless DF gives them.
fn error_term_tests(
    command: &Glm,
    d: &Data,
    fit: &Fit,
    sscp: &[(Matrix, f64)],
    warnings: &mut Vec<String>,
) -> Result<Vec<Table>, Error> {
    if command.tests.is_empty() {
        return Ok(Vec::new());
    }
    // the mean square and the degrees of freedom of an effect of the design
    let of = |term: &Term, what: &str| -> Result<(usize, f64, f64), Error> {
        let found = find_effect(d, &fit.effects, term)?;
        let at = found.and_then(|e| fit.effects.iter().position(|x| std::ptr::eq(x, e)));
        let Some(at) = at else {
            return Err(Error(format!(
                "{what} names {}, which is not an effect of the design",
                term.label
            )));
        };
        let (ss, df) = &sscp[at];
        Ok((at, ss[0][0], *df))
    };
    let mut out = Vec::new();
    for (n, test) in command.tests.iter().enumerate() {
        let what = format!("TEST {}", n + 1);
        let (_, ss_h, df_h) = of(&test.hypothesis, &what)?;
        let ms_h = if df_h > 0.0 { ss_h / df_h } else { f64::NAN };
        let (ms_q, df_q, error_text, approximated) = match &test.error {
            GlmTestError::Value { mean_square, df } => {
                (*mean_square, *df, format!("{mean_square}"), false)
            }
            GlmTestError::Combination { terms, df } => {
                // the coefficients of one effect add up
                let mut combined: Vec<(usize, f64, f64, f64, String)> = Vec::new();
                for (q, term) in terms {
                    let (at, ss, e_df) = of(term, &what)?;
                    match combined.iter_mut().find(|c| c.0 == at) {
                        Some(c) => c.1 += q,
                        None => combined.push((at, *q, ss, e_df, term.label.clone())),
                    }
                }
                if combined
                    .iter()
                    .any(|(_, q, _, df, _)| *q != 0.0 && !df.is_finite())
                {
                    warnings.push(format!(
                        "{what} is unavailable because its error term uses an unavailable comparison."
                    ));
                    continue;
                }
                let ms_q: f64 = combined
                    .iter()
                    .map(|(_, q, ss, e_df, _)| q * if *e_df > 0.0 { ss / e_df } else { 0.0 })
                    .sum();
                if ms_q < 0.0 {
                    return Err(Error(format!(
                        "{what}: the error term is a negative mean square ({ms_q}) and cannot be used"
                    )));
                }
                let text = combined
                    .iter()
                    .map(|(_, q, _, _, label)| format!("{q}*MS({label})"))
                    .collect::<Vec<_>>()
                    .join(" + ")
                    .replace("+ -", "- ");
                match df {
                    Some(df) => (ms_q, *df, text, false),
                    None => {
                        let spread: f64 = combined
                            .iter()
                            .filter(|(_, _, _, e_df, _)| *e_df > 0.0)
                            .map(|(_, q, ss, e_df, _)| (q * ss / e_df).powi(2) / e_df)
                            .sum();
                        let df = if spread > 0.0 {
                            ms_q * ms_q / spread
                        } else {
                            f64::NAN
                        };
                        (ms_q, df, text, true)
                    }
                }
            }
        };
        if !df_h.is_finite() {
            warnings.push(format!(
                "{what} is unavailable because its hypothesis uses an unavailable comparison."
            ));
            continue;
        }
        let f = if ms_q > 0.0 && ms_h >= 0.0 {
            ms_h / ms_q
        } else {
            f64::NAN
        };
        let sig = (df_h > 0.0 && df_q > 0.0 && f.is_finite()).then(|| f_p(f, df_h, df_q));
        let rows = vec![
            vec![
                text("Hypothesis"),
                number(Some(ss_h)),
                number(Some(df_h)),
                number(Some(ms_h)),
                number(Some(f)),
                number(sig),
            ],
            vec![
                text("Error"),
                number(Some(ms_q * df_q)),
                number(Some(df_q)),
                number(Some(ms_q)),
                Cell::Empty,
                Cell::Empty,
            ],
        ];
        let note = if approximated {
            " The degrees of freedom of the error term are Satterthwaite's approximation."
        } else {
            ""
        };
        out.push(table(
            &format!("Tests of Hypothesis {}", n + 1),
            1,
            plain(&["Source", "Sum of Squares", "df", "Mean Square", "F", "Sig."]),
            rows,
            Some(format!(
                "Hypothesis: {}. Error term: {error_text}.{note}",
                test.hypothesis.label
            )),
        ));
    }
    Ok(out)
}

/// Tests of Between-Subjects Effects of one dependent variable, without a caption, and its R
/// squared as text.
fn between_subjects(
    command: &Glm,
    d: &Data,
    fit: &Fit,
    flags: &Flags,
    sscp: &[(Matrix, f64)],
) -> (Table, String) {
    let sse = fit.s[0][0];
    let dfe = fit.df_error();
    let has_intercept = fit.effects.iter().any(Effect::is_intercept);
    let w_total: f64 = (0..d.rows()).map(|i| d.w(i)).sum();
    // Keep the mean in shifted coordinates for the denominator of R squared.
    // The full response origin can round away its fractional part.
    let shifted = |i: usize| d.y[i][0] - fit.shift[0];
    let mean = (0..d.rows()).map(|i| d.w(i) * shifted(i)).sum::<f64>() / w_total;
    let total_ss: f64 = (0..d.rows()).map(|i| d.w(i) * d.y[i][0] * d.y[i][0]).sum();
    let corrected_ss: f64 = (0..d.rows())
        .map(|i| d.w(i) * (shifted(i) - mean).powi(2))
        .sum();
    let mut sources = Vec::new();
    let model_ss = partial::model_ss(fit, d, has_intercept);
    let model_df = if has_intercept {
        fit.rank as f64 - 1.0
    } else {
        fit.rank as f64
    };
    sources.push(Source {
        label: if has_intercept {
            "Corrected Model".into()
        } else {
            "Model".into()
        },
        ss: model_ss,
        df: model_df,
        tested: true,
    });
    for (e, (ss, df)) in fit.effects.iter().zip(sscp) {
        sources.push(Source {
            label: e.label.clone(),
            ss: ss[0][0],
            df: *df,
            tested: true,
        });
    }
    sources.push(Source {
        label: "Error".into(),
        ss: sse,
        df: dfe,
        tested: false,
    });
    sources.push(Source {
        label: "Total".into(),
        ss: total_ss,
        df: fit.n,
        tested: false,
    });
    if has_intercept {
        sources.push(Source {
            label: "Corrected Total".into(),
            ss: corrected_ss,
            df: fit.n - 1.0,
            tested: false,
        });
    }
    let (r2, adj) = if has_intercept {
        let r2 = model_ss / corrected_ss;
        (r2, 1.0 - (1.0 - r2) * (fit.n - 1.0) / dfe)
    } else {
        let r2 = model_ss / total_ss;
        (r2, 1.0 - (1.0 - r2) * fit.n / dfe)
    };
    let mut table = f_table(
        "Tests of Between-Subjects Effects",
        &sources,
        sse,
        dfe,
        flags,
        "Source",
        String::new(),
    );
    table.columns[1] = format!("Type {} Sum of Squares", roman(command.sstype));
    let r2 = format!(
        "R Squared = {} (Adjusted R Squared = {})",
        round3(r2),
        round3(adj)
    );
    (table, r2)
}

type NamedRow = (String, Vec<f64>);

/// An M matrix with the names of its transformed variables.
type Transformation = (Matrix, Vec<String>);

/// The custom hypothesis tests of CONTRAST and LMATRIX (with KMATRIX), and of the intercept
/// when only KMATRIX or MMATRIX is given. `given_m` is the M matrix of MMATRIX with the names
/// of its columns, `default_m` the transformation a repeated measures model uses when MMATRIX
/// gives none (the average); without either, the identity.
fn custom_hypotheses(
    command: &Glm,
    d: &Data,
    fit: &Fit,
    (given_m, default_m): (Option<&Transformation>, Option<&Transformation>),
    dependents: &[String],
    flags: &Flags,
    warnings: &mut Vec<String>,
) -> Result<Vec<Table>, Error> {
    let mut out = Vec::new();
    let h = fit.h();
    let identity: Matrix = (0..fit.r)
        .map(|i| (0..fit.r).map(|j| if i == j { 1.0 } else { 0.0 }).collect())
        .collect();
    for (factor, kind) in &command.contrasts {
        let Some(f) = d
            .factors
            .iter()
            .position(|v| v.eq_ignore_ascii_case(factor))
        else {
            return Err(Error(format!(
                "CONTRAST names {factor}, which is not a factor"
            )));
        };
        let k = d.values[f].len();
        let rows = contrast_rows(kind, k).map_err(|e| Error(format!("CONTRAST({factor}): {e}")))?;
        let level_l: Vec<Vec<f64>> = (0..k).map(|l| emmeans_l(d, fit, &[(f, l)], &[])).collect();
        let l: Vec<(String, Vec<f64>)> = rows
            .into_iter()
            .map(|(name, c)| {
                let row = (0..fit.p)
                    .map(|j| (0..k).map(|lv| c[lv] * level_l[lv][j]).sum())
                    .collect();
                (name, row)
            })
            .collect();
        let kind_name = contrast_name(kind);
        if command.print.lmatrix && flags.psi.is_none() {
            out.push(l_prime_of_rows(
                d,
                fit,
                &format!("{factor} {kind_name} Contrast"),
                &l,
            ));
        }
        out.extend(custom_tests(
            d,
            fit,
            &h,
            &l,
            default_m.map_or((&identity, dependents, false), |(m, n)| {
                (m, n.as_slice(), true)
            }),
            None,
            &format!("{factor} {kind_name} Contrast"),
            flags,
            warnings,
        ));
    }
    let (m, names) = given_m
        .or(default_m)
        .map_or((&identity, dependents), |(m, n)| (m, n.as_slice()));
    // each L matrix: its title and its named rows
    let mut matrices: Vec<(String, Vec<NamedRow>)> = Vec::new();
    for (n, lm) in command.lmatrix.iter().enumerate() {
        let mut l = Vec::new();
        for (r, row) in lm.rows.iter().enumerate() {
            l.push((format!("L{}", r + 1), l_row(d, fit, row, "LMATRIX")?));
        }
        let title = lm
            .label
            .clone()
            .unwrap_or_else(|| format!("LMATRIX {}", n + 1));
        matrices.push((title, l));
    }
    if command.lmatrix.is_empty() && (command.kmatrix.is_some() || given_m.is_some()) {
        // the L matrix of the intercept's Type III test
        match fit.effects.iter().position(Effect::is_intercept) {
            Some(e) if !fit.redundant[fit.effects[e].start] => {
                let l = fit
                    .type34(e, false)
                    .into_iter()
                    .enumerate()
                    .map(|(i, row)| (format!("L{}", i + 1), row))
                    .collect();
                matrices.push(("Intercept".into(), l));
            }
            _ => {
                return Err(Error(
                    "KMATRIX or MMATRIX without LMATRIX tests the intercept, which the model leaves out or makes redundant"
                        .into(),
                ));
            }
        }
    }
    let columns = m[0].len();
    for (title, l) in matrices {
        if command.print.lmatrix && flags.psi.is_none() {
            out.push(l_prime_of_rows(d, fit, &title, &l));
        }
        let k: Option<Matrix> = match &command.kmatrix {
            None => None,
            Some(rows) if columns == 1 => {
                let values = rows.concat();
                if values.len() != l.len() {
                    return Err(Error(format!(
                        "KMATRIX has {} rows and the L matrix {}",
                        values.len(),
                        l.len()
                    )));
                }
                Some(values.into_iter().map(|v| vec![v]).collect())
            }
            Some(rows) => {
                if rows.len() != l.len() || rows.iter().any(|r| r.len() != columns) {
                    return Err(Error(format!(
                        "KMATRIX needs a row for each of the {} rows of the L matrix, each with a value for each of the {columns} columns of the M matrix",
                        l.len()
                    )));
                }
                Some(rows.clone())
            }
        };
        out.extend(custom_tests(
            d,
            fit,
            &h,
            &l,
            (m, names, given_m.is_some() || default_m.is_some()),
            k.as_ref(),
            &title,
            flags,
            warnings,
        ));
    }
    Ok(out)
}

/// The tables of EMMEANS and POSTHOC for one dependent variable.
fn means_and_posthoc(
    command: &Glm,
    d: &Data,
    fit: &Fit,
    dependent: &str,
    flags: &Flags,
    label_of: &dyn Fn(usize, usize) -> String,
    warnings: &mut Vec<String>,
) -> Result<Vec<Table>, Error> {
    let mut out = Vec::new();
    // only the estimated marginal means use it
    let h = if command.emmeans.is_empty() {
        Matrix::new()
    } else {
        fit.h()
    };
    let dfe = fit.df_error();
    let mse = fit.s[0][0] / dfe;
    // the means stay; their standard errors, intervals and tests need the error mean square
    if !command.emmeans.is_empty() && dfe <= 0.0 {
        let w = format!(
            "EMMEANS for {dependent}: the error has no degrees of freedom, so the standard errors, confidence intervals and significances are empty"
        );
        if !warnings.contains(&w) {
            warnings.push(w);
        }
    }
    for e in &command.emmeans {
        out.extend(emmeans_tables(
            command, d, fit, &h, e, dependent, flags, label_of,
        )?);
    }
    let factor_index = |factor: &str| {
        d.factors
            .iter()
            .position(|v| v.eq_ignore_ascii_case(factor))
            .ok_or_else(|| Error(format!("POSTHOC names {factor}, which is not a factor")))
    };
    let comparisons = std::cell::OnceCell::new();
    for (factors, tests, error_term) in &command.posthoc {
        // VS: the mean square of another effect of the design is the error term of the tests
        let (mse, dfe, error_note) = match error_term {
            None => (mse, dfe, None),
            Some(term) => {
                let found = find_effect(d, &fit.effects, term)?;
                let at = found.and_then(|e| fit.effects.iter().position(|x| std::ptr::eq(x, e)));
                let (Some(found), Some(at)) = (found, at) else {
                    return Err(Error(format!(
                        "POSTHOC ... VS names {}, which is not an effect of the design",
                        term.label
                    )));
                };
                let named: Vec<&String> = factors.iter().collect();
                let is_named_main = found.covariates.is_empty()
                    && found.factors.len() == 1
                    && named
                        .iter()
                        .any(|f| d.factors[found.factors[0]].eq_ignore_ascii_case(f));
                if found.is_intercept() || is_named_main {
                    return Err(Error(format!(
                        "POSTHOC ... VS cannot take {} as its error term: it is the intercept or a main effect named on the POSTHOC",
                        term.label
                    )));
                }
                let sscp =
                    comparisons.get_or_init(|| effect_sscp(fit, d, command.sstype, warnings));
                let (ss, df) = &sscp[at];
                if !df.is_finite() {
                    for factor in factors {
                        factor_index(factor)?;
                    }
                    warnings.push(format!(
                        "POSTHOC for {} is unavailable because the error term {} has no valid comparison.",
                        factors.join(", "), term.label
                    ));
                    continue;
                }
                if *df == 0.0 {
                    return Err(Error(format!(
                        "POSTHOC ... VS {} has no degrees of freedom in this design",
                        term.label
                    )));
                }
                let df = *df;
                let note = format!(
                    "The error term is the mean square of {} ({} df).",
                    found.label, df
                );
                (ss[0][0] / df, df, Some(note))
            }
        };
        for factor in factors {
            let f = factor_index(factor)?;
            let in_design = fit
                .effects
                .iter()
                .any(|e| e.factors == [f] && e.covariates.is_empty());
            if !in_design {
                warnings.push(format!(
                    "POSTHOC: {factor} is not a main effect of the design; it is not tested"
                ));
                continue;
            }
            let mut kept: Vec<Posthoc> = Vec::new();
            for &t in tests {
                let separate = matches!(
                    t,
                    Posthoc::GamesHowell | Posthoc::T2 | Posthoc::T3 | Posthoc::C
                );
                if separate && d.factors.len() > 1 {
                    warnings.push(format!(
                        "POSTHOC: {} needs a model with one factor and is not run",
                        test_keyword(t)
                    ));
                } else {
                    kept.push(t);
                }
            }
            let groups: Vec<Group> = (0..d.values[f].len())
                .map(|l| {
                    let pairs: Vec<(f64, f64)> = (0..d.rows())
                        .filter(|&i| d.level[i][f] == l)
                        .map(|i| (d.y[i][0], d.w(i)))
                        .collect();
                    group(&pairs)
                })
                .collect();
            let labels: Vec<String> = (0..d.values[f].len()).map(|l| label_of(f, l)).collect();
            let (comparison, subsets) = posthoc_tables(
                (dependent, dependent),
                d.factor_texts[f].as_str(),
                &labels,
                &groups,
                &kept,
                mse,
                dfe,
                command.alpha,
                warnings,
            );
            for mut table in comparison.into_iter().chain(subsets) {
                if let Some(note) = &error_note {
                    table.caption = Some(match table.caption.take() {
                        Some(old) => format!("{old} {note}"),
                        None => note.clone(),
                    });
                }
                out.push(table);
            }
        }
    }
    Ok(out)
}

fn test_keyword(t: Posthoc) -> &'static str {
    match t {
        Posthoc::GamesHowell => "GH",
        Posthoc::T2 => "T2",
        Posthoc::T3 => "T3",
        _ => "C",
    }
}

/// The name of every parameter of the design, in column order.
fn parameter_labels(d: &Data, fit: &Fit) -> Vec<String> {
    let mut names = vec![String::new(); fit.p];
    for e in &fit.effects {
        for (k, cell) in e.cells.iter().enumerate() {
            names[e.start + k] = parameter_name(d, e, cell);
        }
    }
    names
}

/// A matrix of coefficients with a row per parameter and a column per column name: the
/// transpose of an L matrix whose rows run over the parameters.
pub(crate) fn l_prime_table(
    d: &Data,
    fit: &Fit,
    title: &str,
    caption: String,
    columns: Vec<String>,
    rows: &[Vec<f64>],
) -> Table {
    coefficient_table(d, fit, title, caption, columns, rows, false)
}

fn coefficient_table(
    d: &Data,
    fit: &Fit,
    title: &str,
    caption: String,
    columns: Vec<String>,
    rows: &[Vec<f64>],
    automatic: bool,
) -> Table {
    let snap = |v: f64| {
        let r = (v * 1e12).round() / 1e12;
        if r.abs() < 1e-9 { 0.0 } else { r }
    };
    let names = parameter_labels(d, fit);
    let mut heads = plain(&["Parameter"]);
    heads.extend(columns.into_iter().map(|c| (String::new(), c)));
    let body = (0..fit.p)
        .map(|j| {
            let mut row = vec![text(if fit.redundant[j] {
                format!("{} (redundant)", names[j])
            } else {
                names[j].clone()
            })];
            // Even a small coefficient can change a partial hypothesis.
            row.extend(
                rows.iter()
                    .map(|l| number(Some(if automatic { l[j] } else { snap(l[j]) }))),
            );
            row
        })
        .collect();
    let mut result = table(title, 1, heads, body, Some(caption));
    if automatic {
        // The text copied from the table must reproduce the numeric cells.
        result.formats = crate::format::formats_of(&result.rows, |r, c| {
            let Cell::Number(x) = result.rows[r][c] else {
                return String::new();
            };
            if crate::format::plain_text(x).parse() == Ok(x) {
                return String::new();
            }
            let digits = x.to_string();
            if let Some((_, fraction)) = digits.split_once('.')
                && digits.len() <= 40
            {
                let format = format!("F40.{}", fraction.len());
                if crate::format::format_value(x, &format, true).parse() == Ok(x) {
                    return format;
                }
            }
            "E40.16".into()
        });
    }
    result
}

/// The L' matrix of the named rows of a CONTRAST or an LMATRIX.
fn l_prime_of_rows(d: &Data, fit: &Fit, title: &str, l: &[(String, Vec<f64>)]) -> Table {
    let rows: Vec<Vec<f64>> = l.iter().map(|(_, row)| row.clone()).collect();
    l_prime_table(
        d,
        fit,
        &format!("Contrast Coefficients (L' Matrix): {title}"),
        format!("{title}; each column is a row of L."),
        l.iter().map(|(name, _)| name.clone()).collect(),
        &rows,
    )
}

/// PRINT GEF and TEST(LMATRIX): the general estimable function, and the L' matrix of every
/// effect of the design by the sum of squares type of the analysis.
fn design_matrix_tables(
    command: &Glm,
    d: &Data,
    fit: &Fit,
    automatic: &[Option<Matrix>],
) -> Vec<Table> {
    let mut out = Vec::new();
    if command.print.lmatrix {
        for (e, effect) in fit.effects.iter().enumerate() {
            let Some(l) = &automatic[e] else {
                continue;
            };
            if l.is_empty() {
                continue;
            }
            let columns = (1..=l.len()).map(|i| format!("L{i}")).collect();
            out.push(coefficient_table(
                d,
                fit,
                &format!("Contrast Coefficients (L' Matrix): {}", effect.label),
                format!(
                    "Type {} hypothesis matrix of {}; each column is a row of L.",
                    roman(command.sstype),
                    effect.label
                ),
                columns,
                l,
                command.sstype <= 2,
            ));
        }
    }
    if command.print.gef {
        let basis = gef_basis(&fit.h(), &fit.redundant);
        let columns = (1..=basis.len()).map(|i| format!("L{i}")).collect();
        out.push(l_prime_table(
            d,
            fit,
            "General Estimable Function",
            "Each column is a free coefficient; a parameter's coefficient in any estimable function is the combination of them in its row."
                .into(),
            columns,
            &basis,
        ));
    }
    out
}

pub(crate) fn roman(t: u8) -> &'static str {
    ["I", "II", "III", "IV"][usize::from(t.clamp(1, 4)) - 1]
}

/// The general form of the estimable functions of a model with H = (X'WX)^- X'WX: L b is
/// estimable when L = L H, so every estimable L is a combination of the rows of H. The rows at
/// the columns that are not redundant are a basis: row j is 1 at column j, 0 at the other such
/// columns, and at a redundant column the weight of column j in it. Returns one row over the p
/// parameters per free coefficient L1, L2, ... in column order.
pub(crate) fn gef_basis(h: &Matrix, redundant: &[bool]) -> Matrix {
    // factor columns give whole numbers; rounding residue goes
    let snap = |v: f64| match v.round() {
        r if (v - r).abs() <= 1e-9 => r + 0.0,
        _ => v,
    };
    (0..h.len())
        .filter(|&j| !redundant[j])
        .map(|j| {
            (0..h.len())
                .map(|c| match redundant[c] {
                    false => f64::from(u8::from(c == j)),
                    true => snap(h[j][c]),
                })
                .collect()
        })
        .collect()
}

/// Three decimals, or a period (as for system-missing) when the value cannot be computed.
pub(crate) fn round3(v: f64) -> String {
    match v.is_finite() {
        // a small negative value shows as 0.000, not as a negative zero
        true => format!("{:.3}", v).replace("-0.000", "0.000"),
        false => ".".into(),
    }
}

fn contrast_name(kind: &Contrast) -> &'static str {
    match kind {
        Contrast::Indicator(_) => "Indicator",
        Contrast::Deviation(_) => "Deviation",
        Contrast::Simple(_) => "Simple",
        Contrast::Difference => "Difference",
        Contrast::Helmert => "Helmert",
        Contrast::Repeated => "Repeated",
        Contrast::Polynomial(_) => "Polynomial",
        Contrast::Special(_) => "Special",
    }
}

pub(crate) fn between_factors(d: &Data) -> Table {
    let mut columns = plain(&["", ""]);
    if d.labelled {
        columns.extend(plain(&["Value Label"]));
    }
    columns.extend(plain(&["N"]));
    let mut rows = Vec::new();
    for (f, name) in d.factor_texts.iter().enumerate() {
        for l in 0..d.values[f].len() {
            let n: f64 = (0..d.rows())
                .filter(|&i| d.level[i][f] == l)
                .map(|i| d.f[i])
                .sum();
            let mut row = vec![
                if l == 0 {
                    text(name.clone())
                } else {
                    Cell::Empty
                },
                text(d.values[f][l].clone()),
            ];
            if d.labelled {
                row.push(if d.labels[f][l] == d.values[f][l] {
                    Cell::Empty
                } else {
                    text(d.labels[f][l].clone())
                });
            }
            row.push(Cell::Number(n));
            rows.push(row);
        }
    }
    table("Between-Subjects Factors", 2, columns, rows, None)
}

fn descriptive_table(
    d: &Data,
    col: usize,
    dependent: &str,
    label_of: &dyn Fn(usize, usize) -> String,
) -> Table {
    let k = d.factors.len();
    let mut columns: Vec<(String, String)> = d
        .factor_texts
        .iter()
        .map(|v| (String::new(), v.clone()))
        .collect();
    columns.extend(plain(&["Mean", "Std. Deviation", "N"]));
    // each factor: its levels, then Total (None)
    let sizes: Vec<usize> = d.values.iter().map(|l| l.len() + 1).collect();
    let mut rows = Vec::new();
    let mut previous: Vec<Option<usize>> = Vec::new();
    for combo in combinations(&sizes) {
        let choice: Vec<Option<usize>> = combo
            .iter()
            .zip(&d.values)
            .map(|(&c, l)| (c < l.len()).then_some(c))
            .collect();
        let members: Vec<usize> = (0..d.rows())
            .filter(|&i| {
                choice
                    .iter()
                    .enumerate()
                    .all(|(f, c)| c.is_none_or(|l| d.level[i][f] == l))
            })
            .collect();
        let n: f64 = members.iter().map(|&i| d.f[i]).sum();
        if n == 0.0 {
            continue;
        }
        let mean = members.iter().map(|&i| d.f[i] * d.y[i][col]).sum::<f64>() / n;
        let ss: f64 = members
            .iter()
            .map(|&i| d.f[i] * (d.y[i][col] - mean).powi(2))
            .sum();
        let mut row: Vec<Cell> = Vec::new();
        for f in 0..k {
            let same_prefix = previous.len() == k && previous[..=f] == choice[..=f];
            row.push(if same_prefix {
                Cell::Empty
            } else {
                text(match choice[f] {
                    Some(l) => label_of(f, l),
                    None => "Total".into(),
                })
            });
        }
        row.push(number(Some(mean)));
        row.push(number((n > 1.0).then(|| (ss / (n - 1.0)).sqrt())));
        row.push(Cell::Number(n));
        rows.push(row);
        previous = choice;
    }
    if k == 0 {
        columns.insert(0, (String::new(), String::new()));
        for row in &mut rows {
            row.insert(0, text("Total"));
        }
    }
    table(
        "Descriptive Statistics",
        k.max(1),
        columns,
        rows,
        Some(format!("Dependent Variable: {dependent}.")),
    )
}

/// The Levene statistic of absolute deviations `z` in groups, with the adjusted df of the
/// median version.
pub(crate) fn levene_of(groups: &[Vec<(f64, f64)>]) -> (f64, f64, f64, f64) {
    // the statistic does not depend on the unit of the deviations: in units of the largest one
    // their squares neither overflow (1E150 and more) nor vanish (1E-150 and less)
    let scale = groups
        .iter()
        .flatten()
        .map(|p| p.0.abs())
        .filter(|z| z.is_finite())
        .fold(0.0, f64::max);
    if scale > 0.0 && scale != 1.0 {
        let scaled: Vec<Vec<(f64, f64)>> = groups
            .iter()
            .map(|g| g.iter().map(|&(z, w)| (z / scale, w)).collect())
            .collect();
        return levene_of(&scaled);
    }
    let k = groups.len() as f64;
    let stats: Vec<(f64, f64)> = groups
        .iter()
        .map(|g| {
            let w: f64 = g.iter().map(|p| p.1).sum();
            (w, g.iter().map(|p| p.0 * p.1).sum::<f64>() / w)
        })
        .collect();
    let w: f64 = stats.iter().map(|s| s.0).sum();
    let grand = stats.iter().map(|s| s.0 * s.1).sum::<f64>() / w;
    let between: f64 = stats.iter().map(|s| s.0 * (s.1 - grand).powi(2)).sum();
    let u: Vec<f64> = groups
        .iter()
        .zip(&stats)
        .map(|(g, s)| g.iter().map(|p| p.1 * (p.0 - s.1).powi(2)).sum())
        .collect();
    let within: f64 = u.iter().sum();
    // the weights must exceed the number of groups for the error degrees of freedom to be positive
    let statistic = if w > k {
        (w - k) / (k - 1.0) * between / within
    } else {
        f64::NAN
    };
    // a group of weight 1 or less has no degrees of freedom of its own
    let v = if stats.iter().any(|s| s.0 <= 1.0) {
        f64::NAN
    } else {
        within * within
            / u.iter()
                .zip(&stats)
                .map(|(u, s)| u * u / (s.0 - 1.0))
                .sum::<f64>()
    };
    (statistic, k - 1.0, w - k, v)
}

fn levene(d: &Data, fit: &Fit) -> Option<Table> {
    if d.factors.is_empty() {
        return None;
    }
    // the cells of all factors
    let mut cells: Vec<Vec<usize>> = (0..d.rows()).map(|i| d.level[i].clone()).collect();
    cells.sort();
    cells.dedup();
    let cell_of = |i: usize| cells.iter().position(|c| *c == d.level[i]).expect("a cell");
    let residual = |i: usize| {
        let pred: f64 = fit
            .row(d, i)
            .iter()
            .zip(&fit.b)
            .map(|(x, b)| x * b[0])
            .sum();
        d.y[i][0] - pred
    };
    let by_cell = |value: &dyn Fn(usize) -> f64| -> Vec<Vec<(f64, f64)>> {
        let mut groups = vec![Vec::new(); cells.len()];
        for i in 0..d.rows() {
            groups[cell_of(i)].push((value(i), d.f[i]));
        }
        groups
    };
    let mean_based = by_cell(&|i| residual(i).abs());
    let full_factorial = d.covariates.is_empty()
        && fit.effects.iter().filter(|e| !e.is_intercept()).count() == (1 << d.factors.len()) - 1;
    let mut rows = Vec::new();
    let mut push = |name: &str, (statistic, df1, _, _): (f64, f64, f64, f64), df2_shown: f64| {
        rows.push(vec![
            text(name),
            number(Some(statistic)),
            number(Some(df1)),
            number(Some(df2_shown).filter(|d| *d > 0.0)),
            number(Some(f_p(statistic, df1, df2_shown))),
        ]);
    };
    let l = levene_of(&mean_based);
    push("Based on Mean", l, l.2);
    if full_factorial {
        let ys = by_cell(&|i| d.y[i][0]);
        let centre = |stat: &dyn Fn(&Distribution) -> Option<f64>| -> Vec<Vec<(f64, f64)>> {
            ys.iter()
                .map(|g| {
                    let c = stat(&Distribution::new(g)).unwrap_or(f64::NAN);
                    g.iter().map(|(y, w)| ((y - c).abs(), *w)).collect()
                })
                .collect()
        };
        let median = centre(&|dist| dist.percentile(50.0, PercentileMethod::Haverage));
        let l = levene_of(&median);
        push("Based on Median", l, l.2);
        push("Based on Median and with adjusted df", l, l.3);
        let trimmed = centre(&|dist| dist.trimmed_mean());
        let l = levene_of(&trimmed);
        push("Based on trimmed mean", l, l.2);
    }
    let design = fit
        .effects
        .iter()
        .map(|e| e.label.clone())
        .collect::<Vec<_>>()
        .join(" + ");
    Some(table(
        "Levene's Test of Equality of Error Variances",
        1,
        plain(&["", "Levene Statistic", "df1", "df2", "Sig."]),
        rows,
        Some(format!(
            "Tests the null hypothesis that the error variance of the dependent variable is equal across groups. Design: {design}."
        )),
    ))
}

pub(crate) fn parameter_name(d: &Data, e: &Effect, cell: &[usize]) -> String {
    if e.is_intercept() {
        return "Intercept".into();
    }
    let mut k = 0;
    e.parts
        .iter()
        .map(|p| match p {
            Part::Factor(f) => {
                let level = cell[k];
                k += 1;
                format!("[{}={}]", d.factors[*f], d.values[*f][level])
            }
            Part::Covariate(c) => d.covariates[*c].clone(),
        })
        .collect::<Vec<_>>()
        .join(" * ")
}

fn parameter_table(
    command: &Glm,
    d: &Data,
    fit: &Fit,
    dependent: &str,
    flags: &Flags,
    mse: f64,
    dfe: f64,
) -> Table {
    let level = percent_title(command.alpha);
    let mut columns = plain(&["Parameter", "B", "Std. Error", "t", "Sig."]);
    let group = format!("{level} Confidence Interval");
    columns.push((group.clone(), "Lower Bound".into()));
    columns.push((group, "Upper Bound".into()));
    if flags.etasq {
        columns.extend(plain(&["Partial Eta Squared"]));
    }
    if flags.opower {
        columns.extend(plain(&["Noncent. Parameter", "Observed Power"]));
    }
    let tc = t_quantile(command.alpha / 2.0, dfe);
    let mut rows = Vec::new();
    let mut redundant = false;
    for e in &fit.effects {
        for (k, cell) in e.cells.iter().enumerate() {
            let j = e.start + k;
            let name = parameter_name(d, e, cell);
            if fit.redundant[j] {
                redundant = true;
                let mut row = vec![text(format!("{name} (redundant)")), Cell::Number(0.0)];
                row.extend(std::iter::repeat_n(Cell::Empty, columns.len() - 2));
                rows.push(row);
                continue;
            }
            let b = fit.b[j][0];
            let se = (mse * fit.ginv[j][j]).sqrt();
            let t = b / se;
            let mut row = vec![
                text(name),
                number(Some(b)),
                number(Some(se)),
                number(Some(t)),
                number(Some(t_p(t, dfe))),
                number(Some(b - tc * se)),
                number(Some(b + tc * se)),
            ];
            if flags.etasq {
                row.push(number(Some(t * t / (t * t + dfe))));
            }
            if flags.opower {
                let (c, power) = power_t(t, dfe, flags.alpha);
                row.push(number(Some(c)));
                row.push(number(Some(power)));
            }
            rows.push(row);
        }
    }
    let mut caption = format!("Dependent Variable: {dependent}.");
    if redundant {
        caption.push_str(" A parameter marked redundant is set to zero because it is redundant.");
    }
    if flags.opower {
        caption.push_str(&format!(" Computed using alpha = {}.", flags.alpha));
    }
    table("Parameter Estimates", 1, columns, rows, Some(caption))
}

/// The Parameter Estimates of ROBUST: the standard errors, t tests and intervals come from the
/// heteroskedasticity-consistent covariance, with the error degrees of freedom.
fn robust_parameter_table(
    command: &Glm,
    d: &Data,
    fit: &Fit,
    dependent: &str,
    hc: u8,
    psi: &Matrix,
) -> Table {
    let dfe = fit.df_error();
    let group = format!("{} Confidence Interval", percent_title(command.alpha));
    let variances = fit.parameter_variances(psi);
    let mut columns = plain(&["Parameter", "B", "Robust Std. Error", "t", "Sig."]);
    columns.push((group.clone(), "Lower Bound".into()));
    columns.push((group, "Upper Bound".into()));
    let tc = t_quantile(command.alpha / 2.0, dfe);
    let mut rows = Vec::new();
    for e in &fit.effects {
        for (k, cell) in e.cells.iter().enumerate() {
            let j = e.start + k;
            let name = parameter_name(d, e, cell);
            if fit.redundant[j] {
                let mut row = vec![text(format!("{name} (redundant)")), Cell::Number(0.0)];
                row.extend(std::iter::repeat_n(Cell::Empty, columns.len() - 2));
                rows.push(row);
                continue;
            }
            let b = fit.b[j][0];
            let se = variances[j].sqrt();
            let t = b / se;
            rows.push(vec![
                text(name),
                number(Some(b)),
                number(Some(se)),
                number(Some(t)),
                number(Some(t_p(t, dfe))),
                number(Some(b - tc * se)),
                number(Some(b + tc * se)),
            ]);
        }
    }
    table(
        "Robust Parameter Estimates",
        1,
        columns,
        rows,
        Some(format!(
            "Dependent Variable: {dependent}. Heteroskedasticity-consistent covariance HC{hc}."
        )),
    )
}

/// ROBUST's test of every effect: the Wald F of the rows of L the sum of squares type uses,
/// with the robust covariance, as the Algorithms manual gives it in place of the F of sums of
/// squares.
fn robust_effects_table(
    command: &Glm,
    fit: &Fit,
    dependent: &str,
    hc: u8,
    psi: &Matrix,
    automatic: &[Option<Matrix>],
) -> Table {
    let (b, _) = fit.working_model();
    let origin = Product::new(fit.working_origin(0));
    let groups: Vec<(String, Matrix, Vec<f64>)> = (0..fit.effects.len())
        .filter_map(|e| {
            let l = automatic[e].as_ref()?;
            if l.is_empty() {
                return None;
            }
            let (l, value) =
                l.iter()
                    .map(|row| {
                        let (mapped, mut lost) = fit.working_contrast(row);
                        let shift = contrast_product(origin, Product::new(row[0]), &mut lost);
                        let fitted = mapped.iter().zip(b.clone()).fold(
                            Product::default(),
                            |sum, (&a, coef)| {
                                sum.plus(contrast_product(a, Product::new(coef[0]), &mut lost))
                            },
                        );
                        let mut estimate = fitted.plus(shift).0;
                        if lost || !estimate.is_finite() {
                            let raw = row.iter().zip(&fit.b).filter(|(a, _)| **a != 0.0).fold(
                                Product::default(),
                                |sum, (&a, coef)| {
                                    sum.plus(Product::new(a).times(Product::new(coef[0])))
                                },
                            );
                            if raw.0.is_finite() {
                                estimate = raw.0;
                            }
                        }
                        (mapped.iter().map(|a| a.0).collect(), estimate)
                    })
                    .unzip();
            Some((fit.effects[e].label.clone(), l, value))
        })
        .collect();
    wald_table(
        "Robust Tests of Between-Subjects Effects",
        &groups,
        psi,
        fit.df_error(),
        format!(
            "Dependent Variable: {dependent}. Type {} hypotheses as Wald F tests with the heteroskedasticity-consistent covariance HC{hc}.",
            roman(command.sstype)
        ),
    )
}

fn lack_of_fit(d: &Data, fit: &Fit, dependent: &str, flags: &Flags) -> Table {
    // the unique combinations of the predictors
    let mut keys: Vec<(Vec<usize>, Vec<u64>, usize)> = (0..d.rows())
        .map(|i| {
            (
                d.level[i].clone(),
                d.cov[i].iter().map(|&v| crate::number_key(v)).collect(),
                i,
            )
        })
        .collect();
    keys.sort();
    let mut pure = 0.0;
    let mut unique = 0usize;
    let mut k = 0;
    while k < keys.len() {
        let start = k;
        while k < keys.len() && keys[k].0 == keys[start].0 && keys[k].1 == keys[start].1 {
            k += 1;
        }
        unique += 1;
        let members: Vec<usize> = keys[start..k].iter().map(|x| x.2).collect();
        let w: f64 = members.iter().map(|&i| d.w(i)).sum();
        let mean = members.iter().map(|&i| d.w(i) * d.y[i][0]).sum::<f64>() / w;
        pure += members
            .iter()
            .map(|&i| d.w(i) * (d.y[i][0] - mean).powi(2))
            .sum::<f64>();
    }
    let sse = fit.s[0][0];
    let df_pure = fit.n - unique as f64;
    let df_lack = unique as f64 - fit.rank as f64;
    let sources = [
        Source {
            label: "Lack of Fit".into(),
            ss: sse - pure,
            df: df_lack,
            tested: true,
        },
        Source {
            label: "Pure Error".into(),
            ss: pure,
            df: df_pure,
            tested: false,
        },
    ];
    f_table(
        "Lack of Fit Tests",
        &sources,
        pure,
        df_pure,
        flags,
        "Source",
        format!("Dependent Variable: {dependent}."),
    )
}

/// The l vector of the estimated marginal mean at the fixed levels, covariates at their means
/// or at the values of `with` (by covariate index).
pub(crate) fn emmeans_l(
    d: &Data,
    fit: &Fit,
    fixed: &[(usize, usize)],
    with: &[(usize, f64)],
) -> Vec<f64> {
    let mut l = vec![0.0; fit.p];
    for e in &fit.effects {
        let agree: Vec<usize> = e
            .cells
            .iter()
            .enumerate()
            .filter(|(_, cell)| {
                fixed.iter().all(|&(f, level)| {
                    e.factors
                        .iter()
                        .position(|g| *g == f)
                        .is_none_or(|at| cell[at] == level)
                })
            })
            .map(|(k, _)| k)
            .collect();
        if agree.is_empty() {
            continue;
        }
        let given = e
            .covariates
            .iter()
            .any(|c| with.iter().any(|(w, _)| w == c));
        let value = if given {
            e.covariates
                .iter()
                .map(|c| {
                    with.iter()
                        .find(|(w, _)| w == c)
                        .map_or_else(|| d.covariate_mean(&[*c]), |(_, v)| *v)
                })
                .product::<f64>()
        } else if e.covariates.is_empty() {
            1.0
        } else {
            d.covariate_mean(&e.covariates)
        };
        for k in &agree {
            l[e.start + k] = value / agree.len() as f64;
        }
    }
    l
}

/// One row of an L matrix over every parameter of `fit`, from coefficients given by effect
/// (or for ALL of them); `what` names the subcommand in errors.
pub(crate) fn l_row(d: &Data, fit: &Fit, row: &LRow, what: &str) -> Result<Vec<f64>, Error> {
    let mut coefficients = vec![0.0; fit.p];
    for (effect, values) in row {
        let range = match effect {
            None => 0..fit.p,
            Some(term) => match find_effect(d, &fit.effects, term)? {
                Some(e) => e.range(),
                None => {
                    return Err(Error(format!(
                        "{what} names {}, which is not an effect of the design",
                        term.label
                    )));
                }
            },
        };
        if values.len() != range.len() {
            return Err(Error(format!(
                "{what} gives {} coefficients where the effect has {} parameters",
                values.len(),
                range.len()
            )));
        }
        for (j, v) in range.zip(values) {
            coefficients[j] += v;
        }
    }
    Ok(coefficients)
}

/// The effect of `effects` that `term` names, its factors in any order.
pub(crate) fn find_effect<'e>(
    d: &Data,
    effects: &'e [Effect],
    term: &Term,
) -> Result<Option<&'e Effect>, Error> {
    let wanted = effects_of(std::slice::from_ref(term), &d.factors, &d.covariates)?;
    let target = &wanted[0];
    let mut b = target.factors.clone();
    b.sort_unstable();
    Ok(effects.iter().find(|e| {
        let mut a = e.factors.clone();
        a.sort_unstable();
        a == b && e.covariates == target.covariates
    }))
}

/// The caption note on the values the covariates are held at.
pub(crate) fn covariate_note(d: &Data, with: &[(usize, f64)]) -> String {
    if d.covariates.is_empty() {
        return String::new();
    }
    let values: Vec<String> = d
        .covariates
        .iter()
        .enumerate()
        .map(|(c, n)| {
            let v = with
                .iter()
                .find(|(w, _)| *w == c)
                .map_or_else(|| d.covariate_mean(&[c]), |(_, v)| *v);
            format!("{n} = {}", (v * 1e4).round() / 1e4)
        })
        .collect();
    format!(
        " Covariates appearing in the model are evaluated at the following values: {}.",
        values.join(", ")
    )
}

/// The covariates of WITH by index, with the values given; MEAN ones are left out, so that
/// they stay at their means.
pub(crate) fn covariate_values(
    d: &Data,
    with: &[(String, Option<f64>)],
    what: &str,
) -> Result<Vec<(usize, f64)>, Error> {
    let mut out = Vec::new();
    for (name, value) in with {
        let Some(c) = d
            .covariates
            .iter()
            .position(|n| n.eq_ignore_ascii_case(name))
        else {
            return Err(Error(format!(
                "{what} WITH names {name}, which is not a covariate"
            )));
        };
        if let Some(v) = value {
            out.push((c, *v));
        }
    }
    Ok(out)
}

/// PLOT of the univariate model: profile plots of the estimated marginal means, the
/// spread-versus-level plots of the observed cells and the observed by predicted by
/// standardized residual plot.
fn plots(
    command: &Glm,
    d: &Data,
    fit: &Fit,
    dependent: &str,
    label_of: &dyn Fn(usize, usize) -> String,
) -> Result<Vec<Chart>, Error> {
    let mut charts = Vec::new();
    for plot in &command.plots {
        match plot {
            GlmPlot::Profile(profile) => {
                charts.extend(profile_plots(
                    d,
                    fit,
                    profile,
                    dependent,
                    label_of,
                    command.alpha,
                )?);
            }
            GlmPlot::SpreadLevel => charts.extend(spread_level(d, 0, dependent, label_of)),
            GlmPlot::Residuals => charts.push(residual_plot(d, fit, 0, dependent)),
        }
    }
    Ok(charts)
}

/// The estimated marginal mean l'b with its standard error from the error mean square and
/// l'G l; None when l is not estimable.
fn emmean(fit: &Fit, h: &Matrix, l: &[f64]) -> Option<(f64, f64)> {
    let mse = fit.s[0][0] / fit.df_error();
    fit.estimable(l, h).then(|| {
        let m: f64 = l.iter().zip(&fit.b).map(|(a, b)| a * b[0]).sum();
        let v: f64 = (0..fit.p)
            .map(|i| {
                (0..fit.p)
                    .map(|j| l[i] * fit.ginv[i][j] * l[j])
                    .sum::<f64>()
            })
            .sum();
        (m, (mse * v).sqrt())
    })
}

/// PROFILE: the estimated marginal means along the levels of the first factor, a line for
/// each level of the second and a chart for each level of the third; covariates at their
/// means or the WITH values. A mean that is not estimable has no value. ERRORBAR puts a bar
/// around each mean: the confidence interval at 1 - `alpha` (the t quantile on the error
/// degrees of freedom times the standard error) or a number of standard errors on each side;
/// the grand mean line has none.
fn profile_plots(
    d: &Data,
    fit: &Fit,
    profile: &Profile,
    dependent: &str,
    label_of: &dyn Fn(usize, usize) -> String,
    alpha: f64,
) -> Result<Vec<Chart>, Error> {
    let h = fit.h();
    let mean_of = |l: &[f64]| emmean(fit, &h, l).unwrap_or((f64::NAN, f64::NAN));
    let factors: Vec<usize> = profile
        .factors
        .iter()
        .map(|n| {
            d.factors
                .iter()
                .position(|v| v.eq_ignore_ascii_case(n))
                .ok_or_else(|| Error(format!("PLOT PROFILE names {n}, which is not a factor")))
        })
        .collect::<Result<_, _>>()?;
    if factors.len() > 3 {
        return Err(Error("PLOT PROFILE crosses at most three factors".into()));
    }
    let with = covariate_values(d, &profile.with, "PLOT PROFILE")?;
    let mut notes = vec![format!("Dependent variable: {dependent}")];
    notes.extend(profile_covariate_note(d, &with));
    let grand = profile
        .mean_reference
        .then(|| mean_of(&emmeans_l(d, fit, &[], &with)).0);
    let plot_factors: Vec<PlotFactor> = factors
        .iter()
        .map(|&f| PlotFactor {
            text: d.factor_texts[f].clone(),
            variable: Some(d.factors[f].clone()),
            labels: (0..d.values[f].len()).map(|l| label_of(f, l)).collect(),
            values: d.values[f].clone(),
        })
        .collect();
    let at = |levels: &[usize]| {
        let fixed: Vec<(usize, usize)> = factors
            .iter()
            .copied()
            .zip(levels.iter().copied())
            .collect();
        mean_of(&emmeans_l(d, fit, &fixed, &with))
    };
    Ok(draw_profile(
        profile,
        &plot_factors,
        &at,
        grand,
        notes,
        (dependent, alpha, fit.df_error()),
    ))
}

/// The note on the values the covariates of a profile plot are held at.
fn profile_covariate_note(d: &Data, with: &[(usize, f64)]) -> Option<String> {
    if d.covariates.is_empty() {
        return None;
    }
    let at: Vec<String> = (0..d.covariates.len())
        .map(|c| {
            let v = with
                .iter()
                .find(|w| w.0 == c)
                .map_or_else(|| d.covariate_mean(&[c]), |w| w.1);
            format!("{} = {}", d.covariates[c], round3(v))
        })
        .collect();
    Some(format!("Covariates at {}", at.join(", ")))
}

/// l over the between-subjects parameters and c over the dependents of the estimated mean at the
/// given levels of between-subjects factors (`fixed`: factor, level) and within-subjects factors
/// (`within`: position in WSFACTOR, level); the factors left out are averaged with equal weights.
fn rm_mean_vectors(
    d: &Data,
    fit: &Fit,
    ws: &[statscraft_syntax::WsFactor],
    with: &[(usize, f64)],
    fixed: &[(usize, usize)],
    within: &[(usize, usize)],
) -> (Vec<f64>, Vec<f64>) {
    let cells = combinations(&ws.iter().map(|w| w.levels).collect::<Vec<_>>());
    let l = emmeans_l(d, fit, fixed, with);
    let matches: Vec<bool> = cells
        .iter()
        .map(|cell| within.iter().all(|&(k, lv)| cell[k] == lv))
        .collect();
    let n = matches.iter().filter(|m| **m).count() as f64;
    let c = matches
        .iter()
        .map(|&m| if m { 1.0 / n } else { 0.0 })
        .collect();
    (l, c)
}

/// PLOT=PROFILE of a repeated measures model: the estimated marginal means of the dependent
/// variables (as EMMEANS gives them) along between-subjects and within-subjects factors, the
/// within-subjects levels numbered from 1.
fn rm_profile_plots(
    command: &Glm,
    d: &Data,
    fit: &Fit,
    ws: &[statscraft_syntax::WsFactor],
    label_of: &dyn Fn(usize, usize) -> String,
    measure: &str,
) -> Result<Vec<Chart>, Error> {
    let mut charts = Vec::new();
    let h = fit.h();
    for plot in &command.plots {
        let GlmPlot::Profile(profile) = plot else {
            continue;
        };
        if profile.factors.len() > 3 {
            return Err(Error("PLOT PROFILE crosses at most three factors".into()));
        }
        // (within-subjects?, position)
        let picks: Vec<(bool, usize)> = profile
            .factors
            .iter()
            .map(|n| {
                if let Some(f) = d.factors.iter().position(|v| v.eq_ignore_ascii_case(n)) {
                    Ok((false, f))
                } else if let Some(k) = ws.iter().position(|w| w.name.eq_ignore_ascii_case(n)) {
                    Ok((true, k))
                } else {
                    Err(Error(format!(
                        "PLOT PROFILE names {n}, which is neither a between-subjects nor a within-subjects factor"
                    )))
                }
            })
            .collect::<Result<_, _>>()?;
        let with = covariate_values(d, &profile.with, "PLOT PROFILE")?;
        let plot_factors: Vec<PlotFactor> = picks
            .iter()
            .map(|&(within, k)| {
                if within {
                    let labels: Vec<String> = (1..=ws[k].levels).map(|l| l.to_string()).collect();
                    PlotFactor {
                        text: ws[k].name.clone(),
                        variable: None,
                        values: labels.clone(),
                        labels,
                    }
                } else {
                    PlotFactor {
                        text: d.factor_texts[k].clone(),
                        variable: Some(d.factors[k].clone()),
                        labels: (0..d.values[k].len()).map(|l| label_of(k, l)).collect(),
                        values: d.values[k].clone(),
                    }
                }
            })
            .collect();
        let at = |levels: &[usize]| {
            let fixed: Vec<(usize, usize)> = picks
                .iter()
                .zip(levels)
                .filter(|((within, _), _)| !within)
                .map(|(&(_, k), &l)| (k, l))
                .collect();
            let within: Vec<(usize, usize)> = picks
                .iter()
                .zip(levels)
                .filter(|((within, _), _)| *within)
                .map(|(&(_, k), &l)| (k, l))
                .collect();
            let (l, c) = rm_mean_vectors(d, fit, ws, &with, &fixed, &within);
            combination_value(fit, &h, &vec![(1.0, l, c)]).unwrap_or((f64::NAN, f64::NAN))
        };
        let grand = profile.mean_reference.then(|| {
            let (l, c) = rm_mean_vectors(d, fit, ws, &with, &[], &[]);
            combination_value(fit, &h, &vec![(1.0, l, c)]).map_or(f64::NAN, |m| m.0)
        });
        let mut notes = vec![format!("Dependent variables: {measure}")];
        notes.extend(profile_covariate_note(d, &with));
        charts.extend(draw_profile(
            profile,
            &plot_factors,
            &at,
            grand,
            notes,
            (measure, command.alpha, fit.df_error()),
        ));
    }
    Ok(charts)
}

/// A factor of a profile plot: what the axis, the legend and the series need.
struct PlotFactor {
    text: String,
    /// The variable of a between-subjects factor; None for a within-subjects one.
    variable: Option<String>,
    labels: Vec<String>,
    values: Vec<String>,
}

/// The charts of a profile: the means `mean_at` (mean and standard error at the levels of the
/// factors in order) along the first factor, a line for each level of the second and a chart for
/// each level of the third.
fn draw_profile(
    profile: &Profile,
    factors: &[PlotFactor],
    mean_at: &dyn Fn(&[usize]) -> (f64, f64),
    grand: Option<f64>,
    mut notes: Vec<String>,
    (dependent, alpha, df): (&str, f64, f64),
) -> Vec<Chart> {
    use crate::chart::{Axis, Category, ChartKind, ErrorBars, Series, Statistic};
    use statscraft_syntax::ErrorBar;
    // the bars' label and how many standard errors they reach on each side
    let bars = profile.error_bar.map(|e| match e {
        ErrorBar::Ci => (
            format!("{} CI", percent_title(alpha)),
            t_quantile(alpha / 2.0, df),
        ),
        ErrorBar::Se(times) => (format!("{times} SE"), times),
    });
    if let Some((label, _)) = &bars {
        notes.push(format!("Error bars: {label}"));
    }
    let levels = |k: usize| factors.get(k).map_or(1, |f| f.labels.len());
    let f0 = &factors[0];
    let categories: Vec<Category> = (0..levels(0))
        .map(|l| Category {
            label: f0.labels[l].clone(),
            value: Cell::Text(f0.values[l].clone()),
            missing: false,
            bin: None,
        })
        .collect();
    let mut charts = Vec::new();
    for panel in 0..levels(2) {
        let mut margins = Vec::new();
        let mut series: Vec<Series> = (0..levels(1))
            .map(|line| {
                let (values, se): (Vec<f64>, Vec<f64>) = (0..levels(0))
                    .map(|l| mean_at(&[l, line, panel][..factors.len()]))
                    .unzip();
                if let Some((_, times)) = &bars {
                    margins.push(se.iter().map(|s| times * s).collect());
                }
                match factors.get(1) {
                    Some(f1) => Series {
                        name: f1.labels[line].clone(),
                        statistic: Statistic::Mean,
                        variable: f1.variable.clone(),
                        value: f1
                            .variable
                            .as_ref()
                            .map_or(Cell::Empty, |_| Cell::Text(f1.values[line].clone())),
                        values,
                    },
                    None => Series {
                        name: "Estimated marginal mean".into(),
                        statistic: Statistic::Mean,
                        variable: None,
                        value: Cell::Empty,
                        values,
                    },
                }
            })
            .collect();
        if let Some(g) = grand {
            series.push(Series {
                name: "Grand mean".into(),
                statistic: Statistic::Mean,
                variable: None,
                value: Cell::Empty,
                values: vec![g; levels(0)],
            });
            // a reference line: no bars
            margins.push(Vec::new());
        }
        let mut title = format!("Estimated marginal means of {dependent}");
        if let Some(f2) = factors.get(2) {
            title = format!("{title} at {} = {}", f2.text, f2.labels[panel]);
        }
        let mut chart = Chart::lines(
            title,
            Axis {
                variable: f0.variable.clone(),
                ..Axis::titled(f0.text.clone())
            },
            Axis::titled("Estimated marginal means"),
            categories.clone(),
            series,
        );
        if profile.bar {
            chart.kind = ChartKind::Bar;
        }
        if let Some(f1) = factors.get(1) {
            chart.legend = Some(f1.text.clone());
        }
        chart.error_bars = bars.as_ref().map(|(label, _)| ErrorBars {
            label: label.clone(),
            margins,
            lower: Vec::new(),
        });
        chart.footnote = Some(notes.join(". "));
        charts.push(chart);
    }
    charts
}

/// SPREADLEVEL: every cell of the factors with more than one case, its mean against its
/// standard deviation and against its variance, with the frequency weights of the
/// descriptive statistics.
fn spread_level(
    d: &Data,
    column: usize,
    dependent: &str,
    label_of: &dyn Fn(usize, usize) -> String,
) -> Vec<Chart> {
    use crate::chart::{Axis, ChartKind};
    use crate::plot::{Plot, Point, PointGroup};
    let sizes: Vec<usize> = d.values.iter().map(Vec::len).collect();
    let mut cells: Vec<(String, f64, f64)> = Vec::new();
    for combo in combinations(&sizes) {
        let members: Vec<usize> = (0..d.rows())
            .filter(|&i| combo.iter().enumerate().all(|(f, &l)| d.level[i][f] == l))
            .collect();
        let n: f64 = members.iter().map(|&i| d.f[i]).sum();
        if n <= 1.0 {
            continue;
        }
        let mean = members
            .iter()
            .map(|&i| d.f[i] * d.y[i][column])
            .sum::<f64>()
            / n;
        let ss: f64 = members
            .iter()
            .map(|&i| d.f[i] * (d.y[i][column] - mean).powi(2))
            .sum();
        let label = match combo.is_empty() {
            true => "Total".to_string(),
            false => combo
                .iter()
                .enumerate()
                .map(|(f, &l)| label_of(f, l))
                .collect::<Vec<_>>()
                .join(", "),
        };
        cells.push((label, mean, ss / (n - 1.0)));
    }
    ["standard deviation", "variance"]
        .into_iter()
        .map(|what| {
            let spread = |var: f64| match what {
                "variance" => var,
                _ => var.sqrt(),
            };
            let points = cells
                .iter()
                .map(|(label, mean, var)| Point {
                    x: *mean,
                    y: spread(*var),
                    z: None,
                    label: Some(label.clone()),
                })
                .collect();
            let mut chart = Chart::plot(
                ChartKind::SpreadLevel,
                format!("Spread versus level of {dependent}: {what}"),
                Axis::titled("Level (mean)"),
                Axis::titled(format!("Spread ({what})")),
                Plot::Points {
                    groups: vec![PointGroup {
                        name: what.into(),
                        points,
                    }],
                    lines: Vec::new(),
                    z_axis: None,
                    paths: Vec::new(),
                },
            );
            chart.footnote = Some(format!(
                "Dependent variable: {dependent}. Cells of the factors"
            ));
            chart
        })
        .collect()
}

/// RESIDUALS: every case of the analysis with its predicted value (x), observed value (y)
/// and standardized residual (z), from which the matrix of the three is drawn.
fn residual_plot(d: &Data, fit: &Fit, column: usize, dependent: &str) -> Chart {
    use crate::chart::{Axis, ChartKind};
    use crate::plot::{Plot, Point, PointGroup};
    let mse = fit.s[column][column] / fit.df_error();
    let points = (0..d.rows())
        .map(|i| {
            let pred: f64 = fit
                .row(d, i)
                .iter()
                .zip(&fit.b)
                .map(|(x, b)| x * b[column])
                .sum();
            let observed = d.y[i][column];
            Point {
                x: pred,
                y: observed,
                z: Some((observed - pred) / (mse / d.g[i]).sqrt()),
                label: None,
            }
        })
        .collect();
    let mut chart = Chart::plot(
        ChartKind::Scatter,
        format!("Observed by predicted by standardized residual: {dependent}"),
        Axis::titled("Predicted"),
        Axis::titled("Observed"),
        Plot::Points {
            groups: vec![PointGroup {
                name: dependent.to_string(),
                points,
            }],
            lines: Vec::new(),
            z_axis: Some(Axis::titled("Standardized residual")),
            paths: Vec::new(),
        },
    );
    chart.footnote = Some(format!("Dependent variable: {dependent}"));
    chart
}

#[allow(clippy::too_many_arguments)]
fn emmeans_tables(
    command: &Glm,
    d: &Data,
    fit: &Fit,
    h: &Matrix,
    e: &Emmeans,
    dependent: &str,
    flags: &Flags,
    label_of: &dyn Fn(usize, usize) -> String,
) -> Result<Vec<Table>, Error> {
    let find = |name: &str| -> Result<usize, Error> {
        d.factors
            .iter()
            .position(|v| v.eq_ignore_ascii_case(name))
            .ok_or_else(|| Error(format!("EMMEANS names {name}, which is not a factor")))
    };
    let factors: Vec<usize> = e
        .factors
        .iter()
        .map(|n| find(n))
        .collect::<Result<_, _>>()?;
    let with = covariate_values(d, &e.with, "EMMEANS")?;
    let dfe = fit.df_error();
    let tc = t_quantile(command.alpha / 2.0, dfe);
    let level = percent_title(command.alpha);
    let combos = combinations(
        &factors
            .iter()
            .map(|&f| d.values[f].len())
            .collect::<Vec<_>>(),
    );
    let ls: Vec<Vec<f64>> = combos
        .iter()
        .map(|combo| {
            let fixed: Vec<(usize, usize)> =
                factors.iter().copied().zip(combo.iter().copied()).collect();
            emmeans_l(d, fit, &fixed, &with)
        })
        .collect();
    let mean_of = |l: &[f64]| emmean(fit, h, l);
    let mut columns: Vec<(String, String)> = factors
        .iter()
        .map(|&f| (String::new(), d.factor_texts[f].clone()))
        .collect();
    columns.extend(plain(&["Mean", "Std. Error"]));
    let group = format!("{level} Confidence Interval");
    columns.push((group.clone(), "Lower Bound".into()));
    columns.push((group, "Upper Bound".into()));
    let mut rows = Vec::new();
    let mut not_estimable = false;
    for (combo, l) in combos.iter().zip(&ls) {
        let mut row: Vec<Cell> = factors
            .iter()
            .zip(combo)
            .enumerate()
            .map(|(k, (&f, &lv))| {
                let first = rows.is_empty() || combo[k + 1..].iter().all(|&x| x == 0);
                if first {
                    text(label_of(f, lv))
                } else {
                    Cell::Empty
                }
            })
            .collect();
        match mean_of(l) {
            Some((m, se)) => row.extend([
                number(Some(m)),
                number(Some(se)),
                number(Some(m - tc * se)),
                number(Some(m + tc * se)),
            ]),
            None => {
                not_estimable = true;
                row.extend([Cell::Empty, Cell::Empty, Cell::Empty, Cell::Empty]);
            }
        }
        rows.push(row);
    }
    let covariate_note = covariate_note(d, &with);
    let mut caption = format!("Dependent Variable: {dependent}.{covariate_note}");
    if not_estimable {
        caption.push_str(" A mean without a value is not estimable.");
    }
    let title = if factors.is_empty() {
        "Estimated Marginal Means: Grand Mean".to_string()
    } else {
        format!("Estimated Marginal Means: {}", e.factors.join(" * "))
    };
    let mut out = Vec::new();
    if factors.is_empty() {
        let mut cols = plain(&["Mean", "Std. Error"]);
        let group = format!("{level} Confidence Interval");
        cols.push((group.clone(), "Lower Bound".into()));
        cols.push((group, "Upper Bound".into()));
        out.push(table(&title, 0, cols, rows, Some(caption.clone())));
    } else {
        out.push(table(
            &title,
            factors.len(),
            columns,
            rows,
            Some(caption.clone()),
        ));
    }
    let Some(compare) = &e.compare else {
        return Ok(out);
    };
    let compared = match compare {
        Some(n) => find(n)?,
        None => factors[0],
    };
    let Some(at) = factors.iter().position(|&f| f == compared) else {
        return Err(Error(format!(
            "COMPARE names {}, which is not in TABLES",
            d.factors[compared].as_str()
        )));
    };
    let k = d.values[compared].len();
    let m = (k * (k - 1) / 2) as f64;
    let others: Vec<usize> = (0..factors.len()).filter(|&i| i != at).collect();
    let other_combos = combinations(
        &others
            .iter()
            .map(|&i| d.values[factors[i]].len())
            .collect::<Vec<_>>(),
    );
    let index_of = |other: &[usize], lv: usize| -> usize {
        let mut combo = vec![0; factors.len()];
        for (o, &i) in other.iter().zip(&others) {
            combo[i] = *o;
        }
        combo[at] = lv;
        combos
            .iter()
            .position(|c| *c == combo)
            .expect("a combination")
    };
    let tcrit = adjusted_t(command.alpha, m, dfe, e.adjustment);
    let mut columns: Vec<(String, String)> = others
        .iter()
        .map(|&i| (String::new(), d.factor_texts[factors[i]].clone()))
        .collect();
    let name = d.factor_texts[compared].as_str();
    columns.push((String::new(), format!("(I) {name}")));
    columns.push((String::new(), format!("(J) {name}")));
    columns.extend(plain(&["Mean Difference (I-J)", "Std. Error", "Sig."]));
    let group = format!("{level} Confidence Interval for Difference");
    columns.push((group.clone(), "Lower Bound".into()));
    columns.push((group, "Upper Bound".into()));
    let mut rows = Vec::new();
    let mut tests = Vec::new();
    for other in &other_combos {
        for i in 0..k {
            for j in (0..k).filter(|&j| j != i) {
                let li = &ls[index_of(other, i)];
                let lj = &ls[index_of(other, j)];
                let diff: Vec<f64> = li.iter().zip(lj).map(|(a, b)| a - b).collect();
                let mut row: Vec<Cell> = others
                    .iter()
                    .zip(other)
                    .map(|(&o, &lv)| {
                        if i == 0 && j == 1 {
                            text(label_of(factors[o], lv))
                        } else {
                            Cell::Empty
                        }
                    })
                    .collect();
                row.push(if j == usize::from(i == 0) {
                    text(label_of(compared, i))
                } else {
                    Cell::Empty
                });
                row.push(text(label_of(compared, j)));
                match mean_of(&diff) {
                    Some((md, se)) => {
                        let p = adjusted(t_p(md / se, dfe), m, e.adjustment);
                        row.extend([
                            number(Some(md)),
                            number(Some(se)),
                            number(Some(p)),
                            number(Some(md - tcrit * se)),
                            number(Some(md + tcrit * se)),
                        ]);
                    }
                    None => row.extend(std::iter::repeat_n(Cell::Empty, 5)),
                }
                rows.push(row);
            }
        }
        // the univariate test of the compared factor at these levels: every estimable pairwise
        // difference (the F does not depend on which rows span the hypothesis)
        let l: Matrix = (0..k)
            .flat_map(|i| (i + 1..k).map(move |j| (i, j)))
            .map(|(i, j)| {
                let li = &ls[index_of(other, i)];
                let lj = &ls[index_of(other, j)];
                li.iter().zip(lj).map(|(a, b)| a - b).collect()
            })
            .filter(|row: &Vec<f64>| fit.estimable(row, h))
            .collect();
        let (ssh, df) = fit.hypothesis(&l, None, None);
        let label: Vec<String> = others
            .iter()
            .zip(other)
            .map(|(&o, &lv)| {
                format!(
                    "{} = {}",
                    d.factor_texts[factors[o]].as_str(),
                    label_of(factors[o], lv)
                )
            })
            .collect();
        tests.push((label.join(", "), ssh[0][0], df as f64));
    }
    out.push(table(
        "Pairwise Comparisons",
        others.len() + 2,
        columns,
        rows,
        Some(format!(
            "Dependent Variable: {dependent}. Based on estimated marginal means. Adjustment for multiple comparisons: {}.",
            adjustment_name(e.adjustment)
        )),
    ));
    let sse = fit.s[0][0];
    let mut sources = Vec::new();
    for (label, ss, df) in tests {
        sources.push(Source {
            label: if label.is_empty() {
                "Contrast".into()
            } else {
                format!("{label}: Contrast")
            },
            ss,
            df,
            tested: true,
        });
        sources.push(Source {
            label: if label.is_empty() {
                "Error".into()
            } else {
                format!("{label}: Error")
            },
            ss: sse,
            df: dfe,
            tested: false,
        });
    }
    out.push(f_table(
        "Univariate Tests",
        &sources,
        sse,
        dfe,
        flags,
        "",
        format!(
            "Dependent Variable: {dependent}. The F tests the effect of {name}, based on the linearly independent pairwise comparisons among the estimated marginal means."
        ),
    ));
    Ok(out)
}

/// A linear combination of the cell means of a repeated measures model: terms (coefficient,
/// l over the between-subjects parameters, c over the dependent variables) of l' B c.
type Combination = Vec<(f64, Vec<f64>, Vec<f64>)>;

/// The value of a combination and its standard error: the covariance of vec(B) is G (x)
/// Sigma, so the variance is the sum over pairs of terms of the coefficients times (l G l') (c
/// Sigma c'), Sigma being the error covariance of the dependents. None when an l is not
/// estimable.
fn combination_value(fit: &Fit, h: &Matrix, terms: &Combination) -> Option<(f64, f64)> {
    if !terms.iter().all(|(_, l, _)| fit.estimable(l, h)) {
        return None;
    }
    let dfe = fit.df_error();
    let sigma: Matrix = fit
        .s
        .iter()
        .map(|row| row.iter().map(|v| v / dfe).collect())
        .collect();
    let quad = |a: &[f64], m: &Matrix, b: &[f64]| -> f64 {
        a.iter()
            .enumerate()
            .map(|(i, ai)| ai * m[i].iter().zip(b).map(|(mij, bj)| mij * bj).sum::<f64>())
            .sum()
    };
    let mean: f64 = terms
        .iter()
        .map(|(a, l, c)| {
            a * l
                .iter()
                .enumerate()
                .map(|(i, li)| li * fit.b[i].iter().zip(c).map(|(b, cj)| b * cj).sum::<f64>())
                .sum::<f64>()
        })
        .sum();
    let mut var = 0.0;
    for (a, la, ca) in terms {
        for (b, lb, cb) in terms {
            var += a * b * quad(la, &fit.ginv, lb) * quad(ca, &sigma, cb);
        }
    }
    // a rounding below 0 is 0; a variance with no error df (NaN) stays NaN, where f64::max
    // would make it a standard error of 0
    let var = if var < 0.0 { 0.0 } else { var };
    Some((mean, var.sqrt()))
}

/// EMMEANS of a repeated measures model: the estimated marginal means of the dependent variables
/// for between-subjects and within-subjects factors and their crossings, each averaged with
/// equal weights over the factors not named, and with COMPARE the pairwise comparisons of one
/// factor's levels (the difference of two means has its own variance, since the dependents of a
/// subject are correlated).
#[allow(clippy::too_many_arguments)]
fn rm_emmeans_tables(
    command: &Glm,
    d: &Data,
    fit: &Fit,
    ws: &[statscraft_syntax::WsFactor],
    e: &Emmeans,
    label_of: &dyn Fn(usize, usize) -> String,
) -> Result<Vec<Table>, Error> {
    #[derive(Clone, Copy)]
    enum Which {
        Between(usize),
        Within(usize),
    }
    let find = |name: &str| -> Result<Which, Error> {
        if let Some(f) = d.factors.iter().position(|v| v.eq_ignore_ascii_case(name)) {
            Ok(Which::Between(f))
        } else if let Some(k) = ws.iter().position(|w| w.name.eq_ignore_ascii_case(name)) {
            Ok(Which::Within(k))
        } else {
            Err(Error(format!(
                "EMMEANS names {name}, which is neither a between-subjects nor a within-subjects factor"
            )))
        }
    };
    let which: Vec<Which> = e
        .factors
        .iter()
        .map(|n| find(n))
        .collect::<Result<_, _>>()?;
    let size = |w: &Which| match *w {
        Which::Between(f) => d.values[f].len(),
        Which::Within(k) => ws[k].levels,
    };
    let name_of = |w: &Which| match *w {
        Which::Between(f) => d.factor_texts[f].clone(),
        Which::Within(k) => ws[k].name.clone(),
    };
    let level_of = |w: &Which, lv: usize| match *w {
        Which::Between(f) => label_of(f, lv),
        Which::Within(_) => (lv + 1).to_string(),
    };
    let with = covariate_values(d, &e.with, "EMMEANS")?;
    let h = fit.h();
    let dfe = fit.df_error();
    let tc = t_quantile(command.alpha / 2.0, dfe);
    let level = percent_title(command.alpha);
    // l and c of the mean at the given levels of the factors of TABLES
    let at = |combo: &[usize]| -> (Vec<f64>, Vec<f64>) {
        let mut fixed = Vec::new();
        let mut within = Vec::new();
        for (w, &lv) in which.iter().zip(combo) {
            match *w {
                Which::Between(f) => fixed.push((f, lv)),
                Which::Within(k) => within.push((k, lv)),
            }
        }
        rm_mean_vectors(d, fit, ws, &with, &fixed, &within)
    };
    let combos = combinations(&which.iter().map(size).collect::<Vec<_>>());
    let means: Vec<Combination> = combos
        .iter()
        .map(|combo| {
            let (l, c) = at(combo);
            vec![(1.0, l, c)]
        })
        .collect();
    let mut columns: Vec<(String, String)> =
        which.iter().map(|w| (String::new(), name_of(w))).collect();
    columns.extend(plain(&["Mean", "Std. Error"]));
    let group = format!("{level} Confidence Interval");
    columns.push((group.clone(), "Lower Bound".into()));
    columns.push((group, "Upper Bound".into()));
    let mut rows = Vec::new();
    let mut not_estimable = false;
    for (combo, terms) in combos.iter().zip(&means) {
        let mut row: Vec<Cell> = which
            .iter()
            .zip(combo)
            .enumerate()
            .map(|(k, (w, &lv))| {
                if rows.is_empty() || combo[k + 1..].iter().all(|&x| x == 0) {
                    text(level_of(w, lv))
                } else {
                    Cell::Empty
                }
            })
            .collect();
        match combination_value(fit, &h, terms) {
            Some((m, se)) => row.extend([
                number(Some(m)),
                number(Some(se)),
                number(Some(m - tc * se)),
                number(Some(m + tc * se)),
            ]),
            None => {
                not_estimable = true;
                row.extend(std::iter::repeat_n(Cell::Empty, 4));
            }
        }
        rows.push(row);
    }
    let mut caption = format!(
        "Means of the dependent variables averaged over the cells of the factors not named.{}",
        covariate_note(d, &with)
    );
    if not_estimable {
        caption.push_str(" A mean without a value is not estimable.");
    }
    let mut out = Vec::new();
    if which.is_empty() {
        let mut cols = plain(&["Mean", "Std. Error"]);
        let group = format!("{level} Confidence Interval");
        cols.push((group.clone(), "Lower Bound".into()));
        cols.push((group, "Upper Bound".into()));
        out.push(table(
            "Estimated Marginal Means: Grand Mean",
            0,
            cols,
            rows,
            Some(caption),
        ));
    } else {
        out.push(table(
            &format!("Estimated Marginal Means: {}", e.factors.join(" * ")),
            which.len(),
            columns,
            rows,
            Some(caption),
        ));
    }
    let Some(compare) = &e.compare else {
        return Ok(out);
    };
    let compared = match compare {
        Some(n) => Some(find(n)?),
        None => which.first().copied(),
    };
    let position = compared.and_then(|c| {
        which.iter().position(|w| match (w, &c) {
            (Which::Between(a), Which::Between(b)) | (Which::Within(a), Which::Within(b)) => a == b,
            _ => false,
        })
    });
    let (Some(compared), Some(pos)) = (compared, position) else {
        return Err(Error("COMPARE names a factor that is not in TABLES".into()));
    };
    let k = size(&compared);
    let m = (k * (k - 1) / 2) as f64;
    let others: Vec<usize> = (0..which.len()).filter(|&i| i != pos).collect();
    let other_combos = combinations(&others.iter().map(|&i| size(&which[i])).collect::<Vec<_>>());
    let index_of = |other: &[usize], lv: usize| -> usize {
        let mut combo = vec![0; which.len()];
        for (o, &i) in other.iter().zip(&others) {
            combo[i] = *o;
        }
        combo[pos] = lv;
        combos
            .iter()
            .position(|c| *c == combo)
            .expect("a combination")
    };
    let tcrit = adjusted_t(command.alpha, m, dfe, e.adjustment);
    let mut columns: Vec<(String, String)> = others
        .iter()
        .map(|&i| (String::new(), name_of(&which[i])))
        .collect();
    let name = name_of(&compared);
    columns.push((String::new(), format!("(I) {name}")));
    columns.push((String::new(), format!("(J) {name}")));
    columns.extend(plain(&["Mean Difference (I-J)", "Std. Error", "Sig."]));
    let group = format!("{level} Confidence Interval for Difference");
    columns.push((group.clone(), "Lower Bound".into()));
    columns.push((group, "Upper Bound".into()));
    let mut rows = Vec::new();
    for other in &other_combos {
        for i in 0..k {
            for j in (0..k).filter(|&j| j != i) {
                let mut row: Vec<Cell> = others
                    .iter()
                    .zip(other)
                    .map(|(&o, &lv)| {
                        if i == 0 && j == 1 {
                            text(level_of(&which[o], lv))
                        } else {
                            Cell::Empty
                        }
                    })
                    .collect();
                row.push(if j == usize::from(i == 0) {
                    text(level_of(&compared, i))
                } else {
                    Cell::Empty
                });
                row.push(text(level_of(&compared, j)));
                let mut diff = means[index_of(other, i)].clone();
                diff.extend(
                    means[index_of(other, j)]
                        .iter()
                        .map(|(a, l, c)| (-a, l.clone(), c.clone())),
                );
                match combination_value(fit, &h, &diff) {
                    Some((md, se)) => {
                        let p = adjusted(t_p(md / se, dfe), m, e.adjustment);
                        row.extend([
                            number(Some(md)),
                            number(Some(se)),
                            number(Some(p)),
                            number(Some(md - tcrit * se)),
                            number(Some(md + tcrit * se)),
                        ]);
                    }
                    None => row.extend(std::iter::repeat_n(Cell::Empty, 5)),
                }
                rows.push(row);
            }
        }
    }
    out.push(table(
        "Pairwise Comparisons",
        others.len() + 2,
        columns,
        rows,
        Some(format!(
            "Based on estimated marginal means. Adjustment for multiple comparisons: {}.",
            adjustment_name(e.adjustment)
        )),
    ));
    // the test of the effect of the compared factor at each combination of the others: a
    // between-subjects factor is tested on the dependents' mean over the cells fixed (a
    // univariate test), a within-subjects one by its contrasts of the dependents together (a
    // multivariate test, L of the between-subjects part, M the differences of the cells)
    let flags = flags_of(command);
    let raw = fit.raw();
    let mut mv_rows = Vec::new();
    let mut sources = Vec::new();
    for other in &other_combos {
        let label = others
            .iter()
            .zip(other)
            .map(|(&o, &lv)| format!("{} = {}", name_of(&which[o]), level_of(&which[o], lv)))
            .collect::<Vec<_>>()
            .join(", ");
        let parts: Vec<(Vec<f64>, Vec<f64>)> = (0..k)
            .map(|lv| {
                let mut combo = vec![0; which.len()];
                for (o, &i) in other.iter().zip(&others) {
                    combo[i] = *o;
                }
                combo[pos] = lv;
                at(&combo)
            })
            .collect();
        match compared {
            Which::Between(_) => {
                let c = &parts[0].1;
                let l: Matrix = (1..k)
                    .map(|i| {
                        parts[0]
                            .0
                            .iter()
                            .zip(&parts[i].0)
                            .map(|(a, b)| a - b)
                            .collect()
                    })
                    .filter(|row: &Vec<f64>| fit.estimable(row, &h))
                    .collect();
                if l.is_empty() {
                    continue;
                }
                let m: Matrix = c.iter().map(|v| vec![*v]).collect();
                let (ssh, df) = fit.hypothesis(&l, Some(&m), None);
                let sse = quadratic(&m, &fit.s)[0][0];
                let prefix = if label.is_empty() {
                    String::new()
                } else {
                    format!("{label}: ")
                };
                sources.push(Source {
                    label: format!("{prefix}Contrast"),
                    ss: ssh[0][0],
                    df: df as f64,
                    tested: true,
                });
                sources.push(Source {
                    label: format!("{prefix}Error"),
                    ss: sse,
                    df: dfe,
                    tested: false,
                });
            }
            Which::Within(_) => {
                let l = vec![parts[0].0.clone()];
                if !fit.estimable(&l[0], &h) {
                    continue;
                }
                let m: Matrix = (0..parts[0].1.len())
                    .map(|j| (1..k).map(|i| parts[0].1[j] - parts[i].1[j]).collect())
                    .collect();
                let (ssh, df) = fit.hypothesis(&l, Some(&m), None);
                let se = quadratic(&m, &fit.s);
                let scale = transformed_scale(&m, &raw);
                for (i, mut row) in multivariate_rows(&ssh, &se, &scale, df as f64, dfe, &flags)
                    .into_iter()
                    .enumerate()
                {
                    row.insert(
                        0,
                        if i == 0 {
                            text(label.clone())
                        } else {
                            Cell::Empty
                        },
                    );
                    mv_rows.push(row);
                }
            }
        }
    }
    let name = name_of(&compared);
    if !sources.is_empty() {
        // each combination has the error of its own cells' mean, so each F is its own
        let mut rows = Vec::new();
        for pair in sources.chunks(2) {
            let (hyp, err) = (&pair[0], &pair[1]);
            let f = (hyp.ss / hyp.df) / (err.ss / err.df);
            rows.push(vec![
                text(hyp.label.clone()),
                number(Some(hyp.ss)),
                number(Some(hyp.df)),
                number(Some(hyp.ss / hyp.df)),
                number(Some(f)),
                number(Some(f_p(f, hyp.df, err.df))),
            ]);
            rows.push(vec![
                text(err.label.clone()),
                number(Some(err.ss)),
                number(Some(err.df)),
                number(Some(err.ss / err.df)),
                Cell::Empty,
                Cell::Empty,
            ]);
        }
        out.push(table(
            "Univariate Tests",
            1,
            plain(&["", "Sum of Squares", "df", "Mean Square", "F", "Sig."]),
            rows,
            Some(format!(
                "The F tests the effect of {name}, based on the linearly independent pairwise comparisons among the estimated marginal means."
            )),
        ));
    }
    if !mv_rows.is_empty() {
        out.push(table(
            "Multivariate Tests",
            2,
            multivariate_columns(&flags, true),
            mv_rows,
            Some(format!(
                "The multivariate tests of the effect of {name}, based on the linearly independent pairwise comparisons among the estimated marginal means.{}",
                multivariate_note(&flags)
            )),
        ));
    }
    Ok(out)
}

/// The multivariate tests of EMMEANS COMPARE in the multivariate model: for each combination of
/// the other factors of TABLES, the hypothesis that the compared factor's estimated marginal
/// means are equal for all dependents together, from the independent pairwise comparisons
/// (L B with L the differences of the means' l vectors), against the error SSCP.
fn emmeans_multivariate_tests(
    d: &Data,
    fit: &Fit,
    e: &Emmeans,
    flags: &Flags,
    label_of: &dyn Fn(usize, usize) -> String,
) -> Result<Option<Table>, Error> {
    let Some(compare) = &e.compare else {
        return Ok(None);
    };
    let find = |name: &str| -> Result<usize, Error> {
        d.factors
            .iter()
            .position(|v| v.eq_ignore_ascii_case(name))
            .ok_or_else(|| Error(format!("EMMEANS names {name}, which is not a factor")))
    };
    let factors: Vec<usize> = e
        .factors
        .iter()
        .map(|n| find(n))
        .collect::<Result<_, _>>()?;
    let compared = match compare {
        Some(n) => find(n)?,
        None => *factors
            .first()
            .ok_or_else(|| Error("COMPARE needs a factor in TABLES".into()))?,
    };
    let Some(at) = factors.iter().position(|&f| f == compared) else {
        return Err(Error(format!(
            "COMPARE names {}, which is not in TABLES",
            d.factors[compared].as_str()
        )));
    };
    let with = covariate_values(d, &e.with, "EMMEANS")?;
    let h = fit.h();
    let dfe = fit.df_error();
    let k = d.values[compared].len();
    let others: Vec<usize> = (0..factors.len()).filter(|&i| i != at).collect();
    let other_combos = combinations(
        &others
            .iter()
            .map(|&i| d.values[factors[i]].len())
            .collect::<Vec<_>>(),
    );
    let reference = fit.raw();
    let mut rows = Vec::new();
    for other in &other_combos {
        let level_l = |lv: usize| -> Vec<f64> {
            let mut fixed: Vec<(usize, usize)> = others
                .iter()
                .zip(other)
                .map(|(&i, &o)| (factors[i], o))
                .collect();
            fixed.push((compared, lv));
            emmeans_l(d, fit, &fixed, &with)
        };
        let ls: Vec<Vec<f64>> = (0..k).map(level_l).collect();
        let l: Matrix = (0..k)
            .flat_map(|i| (i + 1..k).map(move |j| (i, j)))
            .map(|(i, j)| ls[i].iter().zip(&ls[j]).map(|(a, b)| a - b).collect())
            .filter(|row: &Vec<f64>| fit.estimable(row, &h))
            .collect();
        if l.is_empty() {
            continue;
        }
        let (ssh, df) = fit.hypothesis(&l, None, None);
        let label = others
            .iter()
            .zip(other)
            .map(|(&i, &o)| {
                format!(
                    "{} = {}",
                    d.factor_texts[factors[i]],
                    label_of(factors[i], o)
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        for (i, mut row) in multivariate_rows(&ssh, &fit.s, &reference, df as f64, dfe, flags)
            .into_iter()
            .enumerate()
        {
            row.insert(
                0,
                if i == 0 {
                    text(label.clone())
                } else {
                    Cell::Empty
                },
            );
            rows.push(row);
        }
    }
    if rows.is_empty() {
        return Ok(None);
    }
    let name = d.factor_texts[compared].as_str();
    Ok(Some(table(
        &format!(
            "Multivariate Tests of Comparisons: {}",
            e.factors.join(" * ")
        ),
        2,
        multivariate_columns(flags, true),
        rows,
        Some(format!(
            "The multivariate tests of the effect of {name} on all the dependent variables, based on the linearly independent pairwise comparisons among the estimated marginal means.{}",
            multivariate_note(flags)
        )),
    )))
}

/// The regression of the squared weighted residuals on the columns `z` (with frequencies as
/// replicated cases): the explained sum of squares u'Z(Z'Z)^-Z'u and the rank of Z.
fn auxiliary_fit(z: &[Vec<f64>], f: &[f64], u: &[f64]) -> (f64, usize) {
    let q = z.first().map_or(0, Vec::len);
    let mut ztz = vec![vec![0.0; q]; q];
    let mut ztu = vec![0.0; q];
    for ((row, &fi), &ui) in z.iter().zip(f).zip(u) {
        for a in 0..q {
            ztu[a] += fi * row[a] * ui;
            if row[a] == 0.0 {
                continue;
            }
            for b in 0..q {
                ztz[a][b] += fi * row[a] * row[b];
            }
        }
    }
    let (g, rank) = ginverse_scaled(&ztz, 1e-10);
    let ssr = (0..q)
        .map(|a| ztu[a] * (0..q).map(|b| g[a][b] * ztu[b]).sum::<f64>())
        .sum();
    (ssr, rank)
}

/// PRINT=MBP BP F WHITE for one dependent variable: the Algorithms manual's tests from the
/// squared weighted residuals u = g e^2 regressed on an auxiliary model Z. With U'U, the mean
/// ubar and the explained sum of squares S: BP = (S - n ubar^2) / (2 ubar^2), the modified test
/// and White's n (S - n ubar^2) / (U'U - n ubar^2) (chi-square, rank Z - 1 df), and F with
/// R^2 = (S - n ubar^2) / (U'U - n ubar^2) on rank Z - 1 and n - rank Z df. The default Z is the
/// constant, the fitted values and their squares; White's is every product of two columns of X.
fn heteroskedasticity_tests(
    command: &Glm,
    d: &Data,
    fit: &Fit,
    dependent: &str,
    warnings: &mut Vec<String>,
) -> Result<Option<Table>, Error> {
    let print = &command.print;
    if !(print.mbp || print.bp || print.f_test || print.white) {
        return Ok(None);
    }
    let p = fit.p;
    let fitted: Vec<f64> = (0..d.rows())
        .map(|i| {
            let x = fit.row(d, i);
            (0..p).map(|j| x[j] * fit.b[j][0]).sum()
        })
        .collect();
    let u: Vec<f64> = (0..d.rows())
        .map(|i| d.g[i] * (d.y[i][0] - fitted[i]).powi(2))
        .collect();
    let n = fit.n;
    let ubar = (0..d.rows()).map(|i| d.f[i] * u[i]).sum::<f64>() / n;
    let uu: f64 = (0..d.rows()).map(|i| d.f[i] * u[i] * u[i]).sum();
    if ubar <= 0.0 || uu - n * ubar * ubar <= 1e-12 * uu {
        warnings.push(format!(
            "The tests for heteroskedasticity need residuals that differ; {dependent} has none"
        ));
        return Ok(None);
    }
    // the auxiliary models hold a row for every case
    let what = format!("{} heteroskedasticity test", command.command);
    let centre = (0..d.rows()).map(|i| d.f[i] * fitted[i]).sum::<f64>() / n;
    let auxiliary = |given: &Option<Vec<Term>>| -> Result<(Vec<Vec<f64>>, String), Error> {
        match given {
            // the fitted values are centred first: the same column space, but 1, y and y^2 of
            // values near 50000 are nearly collinear and lose their digits in the sweep
            None => Ok((
                fitted
                    .iter()
                    .map(|&y| {
                        let c = y - centre;
                        vec![1.0, c, c * c]
                    })
                    .collect(),
                "Intercept + predicted values + squared predicted values".to_string(),
            )),
            // a constant joins the model of DESIGN (a duplicate falls out with the rank)
            Some(terms) if terms.is_empty() => {
                check_dense(&format!("{what} (the model of DESIGN)"), d.rows(), p + 1)?;
                Ok((
                    (0..d.rows())
                        .map(|i| std::iter::once(1.0).chain(fit.row(d, i)).collect())
                        .collect(),
                    "the model of DESIGN".to_string(),
                ))
            }
            Some(terms) => {
                let mut terms = terms.clone();
                if !terms.iter().any(|t| t.variables.is_empty()) {
                    terms.insert(0, intercept_term());
                }
                let mut effects = effects_of(&terms, &d.factors, &d.covariates)?;
                check_columns(&what, d, &effects)?;
                let z = design(d, &mut effects);
                let names: Vec<String> = effects.iter().map(|e| e.label.clone()).collect();
                Ok((z, names.join(" + ")))
            }
        }
    };
    let mut rows = Vec::new();
    let mut notes = Vec::new();
    let mut add =
        |label: &str, statistic: f64, df: f64, error_df: Option<f64>, sig: f64, note: &str| {
            rows.push(vec![
                text(label.to_string()),
                number(Some(statistic)),
                number(Some(df)),
                number(error_df),
                number(Some(sig)),
            ]);
            notes.push(note.to_string());
        };
    let explained = |z: &[Vec<f64>]| -> (f64, usize) {
        let (ssr, rank) = auxiliary_fit(z, &d.f, &u);
        (ssr - n * ubar * ubar, rank)
    };
    if print.mbp {
        let (z, note) = auxiliary(&command.mbp_design)?;
        let (excess, rank) = explained(&z);
        if rank > 1 {
            let t = n * excess / (uu - n * ubar * ubar);
            let df = (rank - 1) as f64;
            add(
                "Modified Breusch-Pagan Test",
                t,
                df,
                None,
                chi_square_p(t, df),
                &format!("MBP: {note}"),
            );
        } else {
            warnings.push(
                "MBPDESIGN: the auxiliary model has only a constant; the test is left out".into(),
            );
        }
    }
    if print.bp {
        let (z, note) = auxiliary(&command.bp_design)?;
        let (excess, rank) = explained(&z);
        if rank > 1 {
            let t = excess / (2.0 * ubar * ubar);
            let df = (rank - 1) as f64;
            add(
                "Breusch-Pagan Test",
                t,
                df,
                None,
                chi_square_p(t, df),
                &format!("BP: {note}"),
            );
        } else {
            warnings.push(
                "BPDESIGN: the auxiliary model has only a constant; the test is left out".into(),
            );
        }
    }
    if print.f_test {
        let (z, note) = auxiliary(&command.f_design)?;
        let (excess, rank) = explained(&z);
        if rank > 1 && n > rank as f64 {
            let r2 = excess / (uu - n * ubar * ubar);
            let (df1, df2) = ((rank - 1) as f64, n - rank as f64);
            let f = (r2 / df1) / ((1.0 - r2) / df2);
            add(
                "F Test",
                f,
                df1,
                Some(df2),
                f_p(f, df1, df2),
                &format!("F: {note}"),
            );
        } else {
            warnings.push("FDESIGN: the auxiliary model has only a constant or as many columns as cases; the test is left out".into());
        }
    }
    if print.white {
        check_dense(
            &format!("{} /PRINT=WHITE", command.command),
            d.rows(),
            1 + p * (p + 1) / 2,
        )?;
        let columns: Vec<Vec<f64>> = (0..d.rows())
            .map(|i| {
                let row = fit.row(d, i);
                // the constant is in Z also when the model has none
                std::iter::once(1.0)
                    .chain(
                        (0..p)
                            .flat_map(|a| (a..p).map(move |b| (a, b)))
                            .map(|(a, b)| row[a] * row[b]),
                    )
                    .collect()
            })
            .collect();
        let (excess, rank) = explained(&columns);
        if rank > 1 {
            let t = n * excess / (uu - n * ubar * ubar);
            let df = (rank - 1) as f64;
            add(
                "White's Test",
                t,
                df,
                None,
                chi_square_p(t, df),
                "White: the levels, squares and cross products of the design columns",
            );
        } else {
            warnings.push(
                "White's test needs a model with more than a constant; it is left out".into(),
            );
        }
    }
    if rows.is_empty() {
        return Ok(None);
    }
    Ok(Some(table(
        "Heteroskedasticity Tests",
        1,
        plain(&["Test", "Statistic", "df", "Error df", "Sig."]),
        rows,
        Some(format!(
            "Dependent Variable: {dependent}. The null hypothesis is that the error variance is the same whatever the independent variables are. The statistics are chi-square, except the F test. Auxiliary models: {}.",
            notes.join("; ")
        )),
    )))
}

/// The heteroskedasticity-consistent covariance of the coefficients, HC0 to HC4 of the
/// Algorithms manual: G X' W^1/2 diag(w) W^1/2 X G with the squared weighted residual of each
/// case divided as the estimator says. The leverage of a case is its regression weight times
/// x G x' (G holds the frequencies too), which is the manual's x G x' when there is no REGWGT.
fn robust_covariance(d: &Data, fit: &Fit, hc: u8) -> Matrix {
    let n = fit.n;
    let rank = fit.rank as f64;
    let p = fit.p;
    let (b, g) = fit.working_model();
    let origin = fit.working_origin(0);
    let mut covariance = vec![vec![0.0; p]; p];
    let mut tiny: Option<Matrix> = None;
    let mut influence = vec![0.0; p];
    for i in 0..d.rows() {
        let mut x = fit.row(d, i);
        if let Some(c) = &fit.centred {
            for (j, centre) in c.centre.iter().enumerate() {
                if let Some((parent, mean)) = *centre {
                    x[j] -= mean * x[parent];
                }
            }
        }
        let fitted: f64 = x.iter().zip(b.clone()).map(|(x, row)| x * row[0]).sum();
        let e = Product::new(d.y[i][0])
            .minus(Product::new(origin))
            .minus(Product::new(fitted))
            .0;
        // Put half of the weight exponent on each copy of x in the
        // leverage. A large weight can otherwise erase G x before it cancels.
        let ew = exponent(d.g[i]);
        let mut shift = ew / 2;
        if shift < 0 && x.iter().any(|&v| v != 0.0 && !scale(v, shift).is_normal()) {
            shift = 0;
        }
        if shift != 0 {
            for v in &mut x {
                *v = scale(*v, shift);
            }
        }
        for (v, row) in influence.iter_mut().zip(g) {
            *v = row.iter().zip(&x).map(|(a, b)| a * b).sum();
        }
        let h =
            scale(d.g[i], -2 * shift) * x.iter().zip(&influence).map(|(a, b)| a * b).sum::<f64>();
        // a case with leverage 1 (alone in its cell) has no residual and adds nothing
        if hc >= 2 && 1.0 - h < 1e-10 {
            continue;
        }
        let adjustment = match hc {
            0 => 1.0,
            1 => (n / (n - rank)).sqrt(),
            2 => 1.0 / (1.0 - h).sqrt(),
            3 => 1.0 / (1.0 - h),
            _ => 1.0 / (1.0 - h).powf(0.5 * (4.0_f64).min(n * h / rank)),
        };
        // A common weight factor cancels between g_i and G x_i. Combine
        // their exponents with the residual's before forming the outer product.
        let er = exponent(e);
        let factor = scale(d.g[i], -ew) * scale(e, -er) * adjustment * d.f[i].sqrt();
        for v in &mut influence {
            let ev = exponent(*v);
            *v = scale(scale(*v, -ev) * factor, ew - shift + er + ev);
        }
        if influence.iter().all(|&v| v == 0.0 || (v * v).is_normal()) {
            accumulate(&mut covariance, &influence, 1.0);
            continue;
        }
        // Several products below the subnormal range can add to a
        // representable variance. Round those terms only after summing.
        for (a, &u) in influence.iter().enumerate() {
            for (b, &v) in influence.iter().enumerate() {
                let product = u * v;
                if u != 0.0 && v != 0.0 && product.abs() < f64::MIN_POSITIVE {
                    let small = tiny.get_or_insert_with(|| vec![vec![0.0; p]; p]);
                    small[a][b] += scale(u, 511) * scale(v, 511);
                } else {
                    covariance[a][b] += product;
                }
            }
        }
    }
    if let Some(tiny) = tiny {
        for (row, extra) in covariance.iter_mut().zip(tiny) {
            for (v, term) in row.iter_mut().zip(extra) {
                *v += scale(term, -1022);
            }
        }
    }
    covariance
}

/// The Wald F tests of L B = 0 for each group of rows in `groups` (rows and their values L b)
/// under the covariance `psi`: F = b' L' (L psi L')^- L b / rank, with the error df.
fn wald_table(
    title: &str,
    groups: &[(String, Matrix, Vec<f64>)],
    psi: &Matrix,
    dfe: f64,
    caption: String,
) -> Table {
    let tests = groups.iter().map(|(label, l, value)| {
        let v = multiply(&multiply(l, psi), &transpose(l));
        let (inv, rank) = ginverse(&v, 1e-10);
        let wald: f64 = (0..value.len())
            .map(|a| {
                (0..value.len())
                    .map(|b| value[a] * inv[a][b] * value[b])
                    .sum::<f64>()
            })
            .sum();
        (label.clone(), rank, Some(wald / rank as f64))
    });
    wald_results(title, tests, dfe, caption)
}

fn wald_results(
    title: &str,
    tests: impl IntoIterator<Item = (String, usize, Option<f64>)>,
    dfe: f64,
    caption: String,
) -> Table {
    let rows = tests
        .into_iter()
        .map(|(label, rank, f)| {
            let f = f.filter(|_| rank > 0 && dfe > 0.0);
            vec![
                text(label),
                number(f),
                number(Some(rank as f64)),
                number(Some(dfe)),
                number(f.map(|f| f_p(f, rank as f64, dfe))),
            ]
        })
        .collect();
    table(
        title,
        1,
        plain(&["Source", "F", "Hypothesis df", "Error df", "Sig."]),
        rows,
        Some(caption),
    )
}

// Use the units of the covariance diagonal too. A large coefficient on a
// constant response must not scale away the variance of another response.
fn contrast_exponent(values: impl Iterator<Item = (f64, f64)>) -> i32 {
    let mut largest = None;
    let mut weighted = None;
    for (x, variance) in values.filter(|(x, _)| *x != 0.0) {
        let e = exponent(x);
        largest = largest.max(Some(e));
        if variance > 0.0 && variance.is_finite() {
            weighted = weighted.max(Some(e + exponent(variance.sqrt())));
        }
    }
    weighted.or(largest).unwrap_or(0)
}

// Each factor in a wide product is an integer times 2^-1074.
const UNIT: i32 = -1074;

fn wide_integer(x: f64) -> Option<BigInt> {
    if !x.is_finite() {
        return None;
    }
    let e = exponent(x) - 52;
    Some(BigInt::from(scale(x, -e) as i64) << (e - UNIT) as usize)
}

fn wide_parts(x: BigInt, mut e: i32) -> (f64, i32) {
    let mut sum = Product::default();
    e -= 32;
    for digit in x.iter_u32_digits() {
        sum = sum
            .times(Product::new(2f64.powi(-32)))
            .plus(Product::new(f64::from(digit)));
        e += 32;
    }
    let value = if x.sign() == Sign::Minus {
        -sum.0
    } else {
        sum.0
    };
    (value, e)
}

fn wide_dot(row: &[f64], weights: &[BigInt]) -> Option<BigInt> {
    let mut sum = BigInt::ZERO;
    for (&x, w) in row.iter().zip(weights) {
        if x != 0.0 && w.sign() != Sign::NoSign {
            sum += wide_integer(x)? * w;
        }
    }
    Some(sum)
}

fn wide_column(m: &Matrix, c: usize) -> Option<Vec<BigInt>> {
    m.iter().map(|row| wide_integer(row[c])).collect()
}

// Keep L T, the fitted coefficients and the response origin separate
// until the entire contrast is in units of four binary factors.
fn wide_estimate(fit: &Fit, l: &[f64], m: &Matrix, c: usize) -> Option<BigInt> {
    let column = wide_column(m, c)?;
    let mut estimate = BigInt::ZERO;
    for (j, row) in fit.working_model().0.enumerate() {
        let a = if let Some(centered) = &fit.centred {
            let mut mapped = BigInt::ZERO;
            for &(i, a) in &centered.t[j] {
                mapped += wide_integer(l[i])? * wide_integer(a)?;
            }
            mapped
        } else {
            wide_integer(l[j])? << (-UNIT) as usize
        };
        if a != BigInt::ZERO {
            estimate += a * wide_dot(row, &column)?;
        }
    }
    if l[0] != 0.0 {
        let origin: Vec<_> = (0..fit.r).map(|j| fit.working_origin(j)).collect();
        estimate += (wide_integer(l[0])? * wide_dot(&origin, &column)?) << (-UNIT) as usize;
    }
    Some(estimate)
}

fn wide_contrast(fit: &Fit, row: &[f64], m: &Matrix, c: usize, k: f64) -> [(f64, i32); 2] {
    let (Some(estimate), Some(target)) = (wide_estimate(fit, row, m, c), wide_integer(k)) else {
        return [(f64::NAN, 0); 2];
    };
    let diff = &estimate - (target << (-3 * UNIT) as usize);
    [estimate, diff].map(|x| wide_parts(x, 4 * UNIT))
}

// Neither a difference of rounded sums of squares nor residuals from
// rounded slopes can distinguish a perfect fit from a tiny error. Use
// the Schur complement on exactly the columns retained by the fit.
fn wide_error(data: &Data, fit: &Fit, m: &Matrix, c: usize) -> Option<(f64, i32)> {
    let column = wide_column(m, c)?;
    let p = fit.rank;
    let mut gram = vec![vec![BigInt::ZERO; p + 1]; p + 1];
    for i in (0..data.rows()).filter(|&i| data.w(i) > 0.0) {
        let mut row = fit
            .row(data, i)
            .into_iter()
            .zip(&fit.redundant)
            .filter(|&(_, &dropped)| !dropped)
            .map(|(x, _)| wide_integer(x))
            .collect::<Option<Vec<_>>>()?;
        row.push(wide_dot(&data.y[i], &column)?);
        let w = wide_integer(data.w(i))?;
        for (r, x) in gram.iter_mut().zip(&row) {
            if x != &BigInt::ZERO {
                let wx = &w * x;
                for (value, y) in r.iter_mut().zip(&row) {
                    *value += &wx * y;
                }
            }
        }
    }
    // Cancel common powers of two before fraction-free elimination.
    // Only the final row's scale survives in the residual sum of squares.
    let mut unit = 5 * UNIT;
    for (i, row) in gram.iter_mut().enumerate() {
        let shift = row
            .iter()
            .filter_map(BigInt::trailing_zeros)
            .min()
            .unwrap_or(0);
        if i == p {
            unit += shift as i32;
        }
        for x in row {
            *x >>= shift as usize;
        }
    }
    let mut previous = BigInt::from(1);
    for k in 0..p {
        let (done, rest) = gram.split_at_mut(k + 1);
        let pivot = &done[k];
        if pivot[k] == BigInt::ZERO {
            return None;
        }
        for row in rest {
            let (left, right) = row.split_at_mut(k + 1);
            for (x, y) in right.iter_mut().zip(&pivot[k + 1..]) {
                *x = (&*x * &pivot[k] - &left[k] * y) / &previous;
            }
        }
        previous = std::mem::take(&mut done[k][k]);
    }
    let (ss, e) = wide_parts(std::mem::take(&mut gram[p][p]), unit);
    let (divisor, d) = wide_parts(previous, 0);
    Some((ss / divisor, e - d))
}

fn normalized_differences(rows: &mut [Vec<(f64, i32)>], inverse: &Matrix) -> (Matrix, Vec<i32>) {
    // Discarded pivots have zero inverse rows. Clear their differences
    // before scaling so they neither set the units nor multiply zero by infinity.
    for (row, inv) in rows.iter_mut().zip(inverse) {
        if inv.iter().all(|&x| x == 0.0) {
            row.fill((0.0, 0));
        }
    }
    let units: Vec<_> = (0..rows[0].len())
        .map(|c| {
            rows.iter()
                .map(|row| row[c])
                .filter(|&(x, _)| x != 0.0)
                .map(|(x, e)| exponent(x) + e)
                .max()
                .unwrap_or(0)
        })
        .collect();
    let values = rows
        .iter()
        .map(|row| {
            row.iter()
                .zip(&units)
                .map(|(&(x, e), &d)| scale(x, e - d))
                .collect()
        })
        .collect();
    (values, units)
}

/// The custom hypothesis test L B M = K of the rows of `l`: the Contrast Results (K Matrix),
/// then for one dependent variable the Test Results, else the Multivariate and the Univariate
/// Test Results of the transformed variables (the columns of M, named `names`).
#[allow(clippy::too_many_arguments)]
fn custom_tests(
    data: &Data,
    fit: &Fit,
    h: &Matrix,
    l: &[(String, Vec<f64>)],
    (m, names, transformed): (&Matrix, &[String], bool),
    k: Option<&Matrix>,
    title: &str,
    flags: &Flags,
    warnings: &mut Vec<String>,
) -> Vec<Table> {
    let dfe = fit.df_error();
    let (b, g) = fit.working_model();
    let robust = flags.psi.is_some();
    let raw = fit.raw();
    let m_units: Vec<_> = (0..names.len())
        .map(|c| {
            if robust {
                0
            } else {
                contrast_exponent(m.iter().zip(&raw).map(|(row, &v)| (row[c], v)))
            }
        })
        .collect();
    // Transform the responses before applying L. A rescaling in M can
    // keep the estimate in range even when L B alone would overflow.
    let component = |values: &[f64], c: usize| {
        let mut sum = Product::default();
        let mut lost = false;
        for (&a, row) in values.iter().zip(m) {
            let coefficient = scale(row[c], -m_units[c]);
            lost |= a != 0.0 && row[c] != 0.0 && !coefficient.is_normal();
            sum = sum.plus(contrast_product(
                Product::new(a),
                Product::new(coefficient),
                &mut lost,
            ));
        }
        (sum, lost)
    };
    let transform =
        |values: &[f64]| -> Vec<_> { (0..names.len()).map(|c| component(values, c)).collect() };
    let bm: Vec<_> = b.map(transform).collect();
    let origin = transform(
        &(0..fit.r)
            .map(|j| fit.working_origin(j))
            .collect::<Vec<_>>(),
    );
    // A constant contributes to the estimate but has no residual or
    // reference products, even if its scaled coefficient overflowed.
    let mut m_cov = m.clone();
    for (row, &v) in m_cov.iter_mut().zip(&raw) {
        for (x, &e) in row.iter_mut().zip(&m_units) {
            *x = if v == 0.0 { 0.0 } else { scale(*x, -e) };
        }
    }
    let mut se_m = quadratic(&m_cov, &fit.s);
    let mut reference = transformed_scale(&m_cov, &raw);
    let mut residual_units = m_units.clone();
    for c in 0..names.len() {
        if robust || has_error_variance(se_m[c][c], reference[c]) {
            continue;
        }
        // A direction too small for multivariate rank can still have a
        // univariate test. Recover its residuals before choosing units.
        if let Some((ss, e)) = wide_error(data, fit, m, c) {
            if ss == 0.0 {
                se_m[c][c] = 0.0;
                continue;
            }
            residual_units[c] = (e + exponent(ss)).div_euclid(2);
            let shift = m_units[c] - residual_units[c];
            reference[c] = scale(reference[c], 2 * shift);
            for x in &mut se_m[c] {
                *x = scale(*x, shift);
            }
            for row in &mut se_m {
                row[c] = scale(row[c], shift);
            }
            se_m[c][c] = scale(ss, e - 2 * residual_units[c]);
        }
    }
    let tc = t_quantile(flags.alpha / 2.0, dfe);
    let level = percent_title(flags.alpha);
    let univariate = fit.r == 1 && names.len() == 1;
    let caption = if univariate {
        format!("{title}. Dependent Variable: {}.", names[0])
    } else {
        format!("{title}.")
    };
    let mut rows = Vec::new();
    let mut kept: Matrix = Vec::new();
    let mut differences = Vec::new();
    let mut l_units = Vec::new();
    let covariance = flags.psi.as_ref().unwrap_or(g);
    // A fitted slope can have zero robust covariance yet contribute to L B.
    // Choose units from the raw terms feeding nonzero columns of L T.
    let varying: Vec<_> = (0..fit.p)
        .map(|j| !robust || (0..fit.p).any(|i| covariance[j][i] != 0.0 || covariance[i][j] != 0.0))
        .collect();
    let mut needed = varying.clone();
    if robust && let Some(centered) = &fit.centred {
        for (column, &active) in centered.t.iter().zip(&varying) {
            if active {
                for &(i, a) in column {
                    needed[i] |= a != 0.0;
                }
            }
        }
    }
    let range_loss = std::cell::Cell::new(false);
    let restore = |x: f64, e: i32| {
        let y = scale(x, e);
        if y.is_infinite() || (x != 0.0 && y == 0.0) {
            range_loss.set(true);
            None
        } else {
            Some(y)
        }
    };
    for (i, (name, row)) in l.iter().enumerate() {
        if !fit.estimable(row, h) {
            warnings.push(format!(
                "{title}: {name} is not estimable and is not tested"
            ));
            continue;
        }
        let largest = row
            .iter()
            .zip(&needed)
            .filter_map(|(&x, &use_term)| use_term.then_some(x.abs()))
            .fold(0.0, f64::max);
        let initial = if largest == 0.0 { 0 } else { exponent(largest) };
        let scaled_row = |e: i32| row.iter().map(|&x| scale(x, -e)).collect::<Vec<_>>();
        let (mapped, _) = fit.working_contrast(&scaled_row(initial));
        let unit = initial
            + contrast_exponent(
                mapped
                    .iter()
                    .enumerate()
                    .map(|(j, x)| (x.0, covariance[j][j])),
            );
        let scaled = scaled_row(unit);
        let (mapped, mapping_loss) = fit.working_contrast(&scaled);
        let mapping_loss = mapping_loss
            || row
                .iter()
                .zip(&scaled)
                .any(|(&a, b)| a != 0.0 && !b.is_normal());
        let intercept = Product::new(scaled[0]);
        let working: Vec<_> = mapped
            .iter()
            .zip(&varying)
            .map(|(a, &active)| if active { a.0 } else { 0.0 })
            .collect();
        let v: f64 = (0..fit.p)
            .map(|a| {
                (0..fit.p)
                    .map(|b| working[a] * covariance[a][b] * working[b])
                    .sum::<f64>()
            })
            .sum();
        l_units.push((unit, v));
        let mut lines: Vec<Vec<Option<f64>>> = vec![Vec::new(); 7];
        let hyps: Vec<f64> = (0..names.len())
            .map(|c| k.map_or(0.0, |k| k[i][c]))
            .collect();
        let mut difference = Vec::new();
        for (c, hyp) in hyps.iter().enumerate() {
            // An excluded term need not be representable after applying M.
            let (value, origin_loss) = origin[c];
            let mut lost = mapping_loss || (intercept.0 != 0.0 && origin_loss);
            let shift = contrast_product(intercept, value, &mut lost);
            let fitted = mapped.iter().zip(&bm).filter(|(a, _)| a.0 != 0.0).fold(
                Product::default(),
                |sum, (&a, coef)| {
                    let (value, component_loss) = coef[c];
                    lost |= component_loss;
                    sum.plus(contrast_product(a, value, &mut lost))
                },
            );
            // L T or B M can lose a term even when the original
            // coefficients cancel the origin before either rescaling.
            let units = unit + m_units[c];
            let transformed = fitted.plus(shift);
            let target = scale(*hyp, -units);
            // Even normal operands can overflow or cancel down to a rounded zero.
            let scaled_diff = transformed.minus(Product::new(target)).0;
            let [(estimate, estimate_units), (diff, diff_units)] = if lost
                || !scaled_diff.is_finite()
                || (*hyp != 0.0 && (!target.is_normal() || !scaled_diff.is_normal()))
            {
                wide_contrast(fit, row, m, c, *hyp)
            } else {
                [(transformed.0, units), (scaled_diff, units)]
            };
            if !estimate.is_finite() || !diff.is_finite() {
                range_loss.set(true);
            }
            let se = if robust {
                v.sqrt()
            } else {
                (se_m[c][c] / dfe).sqrt() * v.sqrt()
            };
            let units = unit + residual_units[c];
            let normalized = scale(diff, diff_units - units);
            let t = normalized / se;
            let significance = if se > 0.0 && (!(t * t).is_finite() || (diff != 0.0 && t == 0.0)) {
                range_loss.set(true);
                None
            } else {
                Some(t_p(t, dfe))
            };
            difference.push((diff, diff_units - units));
            let bound = |width: f64| {
                if width == 0.0 {
                    restore(diff, diff_units)
                } else if normalized.is_finite() {
                    restore(normalized + width, units)
                } else {
                    restore(diff + scale(width, units - diff_units), diff_units)
                }
            };
            for (line, value) in lines.iter_mut().zip([
                restore(estimate, estimate_units),
                Some(*hyp),
                restore(diff, diff_units),
                restore(se, units),
                significance,
                bound(-tc * se),
                bound(tc * se),
            ]) {
                line.push(value);
            }
        }
        let whats = [
            "Contrast Estimate",
            "Hypothesized Value",
            "Difference (Estimate - Hypothesized)",
            "Std. Error",
            "Sig.",
            "Lower Bound",
            "Upper Bound",
        ];
        for (j, (what, values)) in whats.into_iter().zip(lines).enumerate() {
            let what = if j >= 5 {
                format!("{level} Confidence Interval for Difference: {what}")
            } else {
                what.to_string()
            };
            let mut cells = vec![
                if j == 0 {
                    text(name.clone())
                } else {
                    Cell::Empty
                },
                text(what),
            ];
            cells.extend(values.into_iter().map(number));
            rows.push(cells);
        }
        kept.push(working);
        differences.push(difference);
    }
    let mut columns = plain(&["Contrast", ""]);
    columns.extend(names.iter().map(|n| (String::new(), n.clone())));
    let mut out = vec![table(
        if robust {
            "Robust Contrast Results (K Matrix)"
        } else {
            "Contrast Results (K Matrix)"
        },
        2,
        columns,
        rows,
        Some(caption.clone()),
    )];
    let warn = |warnings: &mut Vec<String>| {
        if range_loss.get() {
            warnings.push(format!(
                "{title}: some contrast results are outside the numeric range and are left blank"
            ));
        }
    };
    // the hypothesis is testable only when every row is estimable
    if kept.is_empty() || kept.len() < l.len() {
        warn(warnings);
        if !kept.is_empty() {
            warnings.push(format!(
                "{title}: the joint test needs every row estimable and is left out"
            ));
        }
        return out;
    }
    let wald = flags.psi.as_ref().filter(|_| univariate);
    if wald.is_some() {
        // The Wald sweep compares each pivot with the largest diagonal.
        // Restore the relative sizes of the rows before that comparison.
        let common = l_units
            .iter()
            .filter(|(_, v)| *v > 0.0)
            .map(|&(e, _)| e)
            .max()
            .unwrap_or(0);
        for ((row, diff), (e, v)) in kept.iter_mut().zip(&mut differences).zip(l_units) {
            if v == 0.0 {
                row.fill(0.0);
                diff[0] = (0.0, 0);
                continue;
            }
            for x in row {
                *x = scale(*x, e - common);
            }
            diff[0].1 += e - common;
        }
    }
    let lgl = multiply(&multiply(&kept, wald.unwrap_or(g)), &transpose(&kept));
    let (inv, df) = if wald.is_some() {
        ginverse(&lgl, 1e-10)
    } else {
        ginverse_scaled(&lgl, 1e-10)
    };
    // K can put the differences in quite different units from the errors.
    // Square in their own units first, then align H with E for inference.
    let (differences, d_units) = normalized_differences(&mut differences, &inv);
    let h_scaled = quadratic(&differences, &inv);
    if wald.is_some() {
        let f = restore(h_scaled[0][0] / df as f64, 2 * d_units[0]);
        out.push(wald_results(
            "Robust Test Results",
            [("Contrast".into(), df, f)],
            dfe,
            caption,
        ));
        warn(warnings);
        return out;
    }
    // Keep E near unity, allowing a significand of headroom on either
    // side for H/E. Only the final ratio should round to a subnormal.
    let balance: Vec<_> = d_units
        .iter()
        .enumerate()
        .map(|(i, &d)| {
            if se_m[i][i] > 0.0 {
                let e = exponent(se_m[i][i].sqrt());
                let bits = f64::MANTISSA_DIGITS as i32;
                e + (d - e).clamp(-bits, bits)
            } else {
                0
            }
        })
        .collect();
    let mut error = se_m.clone();
    for (i, row) in error.iter_mut().enumerate() {
        reference[i] = scale(reference[i], -2 * balance[i]);
        for (j, x) in row.iter_mut().enumerate() {
            *x = scale(*x, -balance[i] - balance[j]);
        }
    }
    let marginal = |c: usize| contrast_ratios(h_scaled[c][c], se_m[c][c], 2 * d_units[c]);
    let tests = |c: usize| {
        let h = restore(h_scaled[c][c], 2 * (d_units[c] - balance[c])).unwrap_or(f64::NAN);
        let e = error[c][c];
        let f = (h / df as f64) / (e / dfe);
        let lost = df > 0 && dfe > 0.0 && e > 0.0 && (!f.is_finite() || (f == 0.0 && h != 0.0));
        let sources = [
            Source {
                label: "Contrast".into(),
                ss: h,
                df: df as f64,
                tested: !lost,
            },
            Source {
                label: "Error".into(),
                ss: e,
                df: dfe,
                tested: false,
            },
        ];
        let mut result = f_table(
            "Test Results",
            &sources,
            e,
            dfe,
            flags,
            "Source",
            caption.clone(),
        );
        if lost {
            range_loss.set(true);
        }
        if flags.etasq && df > 0 && dfe > 0.0 && e > 0.0 {
            let (eta, shift) = marginal(c)[0];
            result.rows[0][6] = number(restore(eta, shift));
        }
        for (row, (ss, df, units)) in result.rows.iter_mut().zip([
            (h_scaled[c][c], df as f64, residual_units[c] + d_units[c]),
            (se_m[c][c], dfe, residual_units[c]),
        ]) {
            row[1] = number(restore(ss, 2 * units));
            if df > 0.0 {
                row[3] = number(restore(ss / df, 2 * units));
            }
        }
        result
    };
    if univariate {
        out.push(tests(0));
        warn(warnings);
        return out;
    }
    let tables: Vec<_> = (0..names.len()).map(tests).collect();
    let single = names.len() == 1 && df > 0 && dfe > 0.0 && error[0][0] > 0.0;
    let included = |i: usize| has_error_variance(error[i][i], reference[i]);
    let no_error_rank = single && !included(0);
    // With one root all four tests share F. Recovering it from a
    // rounded Wilks value of one would erase a small positive root.
    let one_root = |[pillai, wilks, root]: [Option<f64>; 3], common: Vec<Cell>| {
        [
            ("Pillai's Trace", pillai),
            ("Wilks' Lambda", wilks),
            ("Hotelling's Trace", root),
            ("Roy's Largest Root", root),
        ]
        .into_iter()
        .map(|(name, value)| {
            let mut row = vec![text(name), number(value)];
            row.extend_from_slice(&common);
            row
        })
        .collect()
    };
    let multi = if single && !no_error_rank {
        let test = &tables[0].rows[0];
        let mut common = vec![test[4].clone(), number(Some(df as f64)), number(Some(dfe))];
        common.extend_from_slice(&test[5..]);
        one_root(marginal(0).map(|(x, shift)| restore(x, shift)), common)
    } else {
        let units: Vec<_> = d_units.iter().zip(&balance).map(|(d, b)| d - b).collect();
        if !no_error_rank
            && let Some(ContrastRoots {
                values: roots,
                lost,
            }) = contrast_roots(&h_scaled, &error, &reference, &units, df)
        {
            let rank = roots.len();
            let (peak, unit) = roots.first().copied().unwrap_or((0.0, 0));
            if df.min(rank) == 1 && dfe >= rank as f64 {
                let df1 = df.max(rank) as f64;
                let df2 = dfe - rank as f64 + 1.0;
                let values = contrast_ratios(peak, 1.0, unit).map(|(x, shift)| restore(x, shift));
                let f = restore(peak * (df2 / df1), unit);
                let p = f.and_then(|f| {
                    if (df1 * f).is_finite() {
                        Some(f_p(f, df1, df2))
                    } else {
                        // Wilks is the beta argument even when df1 * F overflows.
                        values[1].map(|w| crate::dist::beta_i(df2 / 2.0, df1 / 2.0, w))
                    }
                });
                let mut common = vec![number(f), number(Some(df1)), number(Some(df2)), number(p)];
                if flags.etasq {
                    common.push(number(values[0]));
                }
                if flags.opower {
                    let lambda = restore(peak * df2, unit);
                    common.push(number(lambda));
                    common.push(number(
                        lambda.map(|v| power_lambda(v, df1, df2, flags.alpha)),
                    ));
                }
                one_root(values, common)
            } else if df.min(rank) > 1 {
                let (tau, tests) = multivariate_degrees(rank as f64, df as f64, dfe);
                let roots = &roots[..df.min(rank)];
                let stats = contrast_statistics(roots, tau);
                tests
                    .into_iter()
                    .zip(stats)
                    .enumerate()
                    .map(|(i, ((name, df1, df2), (value, odds, effect)))| {
                        let valid = df1 > 0.0 && df2 > 0.0;
                        // Pillai and Wilks need every root, even beside a dominant one.
                        if lost && i < 2 {
                            range_loss.set(true);
                            let mut row = vec![
                                text(name),
                                Cell::Empty,
                                Cell::Empty,
                                number(valid.then_some(df1)),
                                number(valid.then_some(df2)),
                            ];
                            row.resize(multivariate_columns(flags, false).len(), Cell::Empty);
                            return row;
                        }
                        let f = valid
                            .then(|| restore(odds.0 * (df2 / df1), odds.1))
                            .flatten();
                        let p = f.map(|f| {
                            if (df1 * f).is_finite() {
                                f_p(f, df1, df2)
                            } else {
                                let (w, shift) = contrast_ratios(odds.0, 1.0, odds.1)[1];
                                crate::dist::beta_i(df2 / 2.0, df1 / 2.0, scale(w, shift))
                            }
                        });
                        let mut row = vec![
                            text(name),
                            number(restore(value.0, value.1)),
                            number(f),
                            number(valid.then_some(df1)),
                            number(valid.then_some(df2)),
                            number(p),
                        ];
                        if flags.etasq {
                            let (eta, shift) = contrast_ratios(effect.0, 1.0, effect.1)[0];
                            row.push(number(valid.then(|| restore(eta, shift)).flatten()));
                        }
                        if flags.opower {
                            let lambda = valid.then(|| restore(effect.0 * df2, effect.1)).flatten();
                            row.push(number(lambda));
                            row.push(number(
                                lambda.map(|v| power_lambda(v, df1, df2, flags.alpha)),
                            ));
                        }
                        row
                    })
                    .collect()
            } else if restore(peak, unit).is_none() {
                multivariate_rows(&h_scaled, &error, &reference, f64::NAN, dfe, flags)
            } else {
                let roots: Vec<_> = roots.iter().map(|&(x, e)| scale(x, e)).collect();
                let stats = multivariate_statistics(&roots, rank, df as f64, dfe);
                multivariate_stat_rows(stats, df as f64, flags)
            }
        } else {
            if !no_error_rank {
                range_loss.set(true);
            }
            multivariate_rows(&h_scaled, &error, &reference, f64::NAN, dfe, flags)
        }
    };
    out.push(table(
        "Multivariate Test Results",
        1,
        multivariate_columns(flags, false),
        multi,
        Some(format!("{caption}{}", multivariate_note(flags))),
    ));
    let header = if transformed {
        "Transformed Variable"
    } else {
        "Dependent Variable"
    };
    let mut univariate = merge(tables, names, true, header);
    univariate.title = "Univariate Test Results".into();
    univariate.caption = Some(caption);
    out.push(univariate);
    warn(warnings);
    out
}

/// The Kronecker product of the columns of each factor, the first factor's rows changing
/// slowest.
pub(crate) fn kronecker(parts: &[Matrix]) -> Matrix {
    let mut out: Matrix = vec![vec![1.0]];
    for a in parts {
        let rows = out.len() * a.len();
        let cols = out[0].len() * a[0].len();
        let mut next = vec![vec![0.0; cols]; rows];
        for (i, orow) in out.iter().enumerate() {
            for (k, arow) in a.iter().enumerate() {
                for (j, ov) in orow.iter().enumerate() {
                    for (l, av) in arow.iter().enumerate() {
                        next[i * a.len() + k][j * a[0].len() + l] = ov * av;
                    }
                }
            }
        }
        out = next;
    }
    out
}

/// M' A M.
fn quadratic(m: &Matrix, a: &Matrix) -> Matrix {
    multiply(&multiply(&transpose(m), a), m)
}

/// The scale of each column of M' Y M from the raw sums of squares of Y: the square of the sum of
/// |coefficient| times the root of each variable's raw sum of squares, the size of the rounding
/// noise a transformed variable inherits.
fn transformed_scale(m: &Matrix, raw: &[f64]) -> Vec<f64> {
    (0..m.first().map_or(0, Vec::len))
        .map(|c| {
            m.iter()
                .zip(raw)
                .map(|(row, r)| row[c].abs() * r.max(0.0).sqrt())
                .sum::<f64>()
                .powi(2)
        })
        .collect()
}

fn trace(a: &Matrix) -> f64 {
    (0..a.len()).map(|i| a[i][i]).sum()
}

/// The eigenvalues of S_E^-1 S_H, largest first, and the rank of S_E. `reference` is each
/// variable's own scale (see `correlation_form`).
pub(crate) fn relative_eigenvalues(
    sh: &Matrix,
    se: &Matrix,
    reference: &[f64],
) -> (Vec<f64>, usize) {
    // in correlation form, which keeps the eigenvalues and makes the rank independent of the
    // units of the variables; a variable with no error variance drops out
    let scale: Vec<f64> = (0..se.len()).map(|i| se[i][i].max(0.0).sqrt()).collect();
    let (se, kept) = correlation_form(se, reference);
    let sh: Matrix = kept
        .iter()
        .map(|&i| {
            kept.iter()
                .map(|&j| sh[i][j] / (scale[i] * scale[j]))
                .collect()
        })
        .collect();
    let pairs = crate::matrix::symmetric_eigen(&se);
    let n = se.len();
    let mut rank = 0;
    // S_E^-1/2 = V diag(1/sqrt(e)) V'
    let mut root = vec![vec![0.0; n]; n];
    for (value, vector) in &pairs {
        if *value <= RANK_CUT {
            continue;
        }
        rank += 1;
        for i in 0..n {
            for j in 0..n {
                root[i][j] += vector[i] * vector[j] / value.sqrt();
            }
        }
    }
    let middle = multiply(&multiply(&root, &sh), &root);
    let mut values: Vec<f64> = crate::matrix::symmetric_eigen(&middle)
        .into_iter()
        .map(|(v, _)| v.max(0.0))
        .collect();
    values.sort_by(|a, b| b.total_cmp(a));
    (values, rank)
}

/// The four multivariate statistics: name, value, F, hypothesis df, error df, eta squared and
/// the denominator df of the noncentrality.
pub(crate) fn multivariate(
    sh: &Matrix,
    se: &Matrix,
    reference: &[f64],
    l: f64,
    ne: f64,
) -> Vec<(&'static str, f64, f64, f64, f64, f64)> {
    let (lambdas, re) = relative_eigenvalues(sh, se, reference);
    multivariate_statistics(&lambdas, re, l, ne)
}

// Align only the sum. Rounding either fraction first can erase its
// complement, and H itself may exceed the range in the units of E.
fn contrast_ratios(h: f64, e: f64, units: i32) -> [(f64, i32); 3] {
    let (he, ee) = (exponent(h), exponent(e));
    let (h, e) = (scale(h, -he), scale(e, -ee));
    let shift = if h == 0.0 { 0 } else { he + units - ee };
    let total = scale(h, shift.min(0)) + scale(e, (-shift).min(0));
    [
        (h / total, shift.min(0)),
        (e / total, (-shift).min(0)),
        (h / e, shift),
    ]
}

struct ContrastRoots {
    values: Vec<(f64, i32)>,
    lost: bool,
}

// Only exact zeros in both matrices separate independent eigenproblems.
// Keep each block in its own units through whitening and the final tests.
fn contrast_roots(
    h: &Matrix,
    e: &Matrix,
    reference: &[f64],
    units: &[i32],
    df: usize,
) -> Option<ContrastRoots> {
    let mut remaining: Vec<_> = (0..h.len())
        .filter(|&i| has_error_variance(e[i][i], reference[i]))
        .collect();
    let mut values = Vec::new();
    let mut lost = false;
    while let Some(seed) = remaining.pop() {
        let mut block = vec![seed];
        let mut next = 0;
        while next < block.len() {
            let i = block[next];
            remaining.retain(|&j| {
                if df > 1 && h[i][j] == 0.0 && h[j][i] == 0.0 && e[i][j] == 0.0 && e[j][i] == 0.0 {
                    return true;
                }
                block.push(j);
                false
            });
            next += 1;
        }
        block.sort_unstable();
        let mut unit = block
            .iter()
            .copied()
            .filter(|&i| h[i][i] > 0.0)
            .map(|i| exponent(h[i][i]) + 2 * units[i] - exponent(e[i][i]))
            .max()
            .unwrap_or(0);
        if df > 1 && unit > 0 {
            // Reserve room for H before whitening and for its trace divided by RANK_CUT afterwards.
            let bound = block
                .iter()
                .map(|&i| e[i][i])
                .fold(block.len() as f64 / RANK_CUT, f64::max);
            let room = exponent(f64::MAX / bound) - 1;
            unit = (unit - room).max(0);
        }
        let mut block_loss = false;
        let mut sh = Vec::new();
        let mut se = Vec::new();
        for &i in &block {
            let mut row = Vec::new();
            for &j in &block {
                let shift = units[i] + units[j] - unit;
                let x = scale(h[i][j], shift);
                if !x.is_finite() {
                    return None;
                }
                if i == j
                    && unit > 0
                    && h[i][i] > 0.0
                    && (scale(x, -shift) != h[i][i] || !(x / e[i][i]).is_normal())
                {
                    // A small diagonal can still change 1 + root in the original units.
                    let (r, power) = contrast_ratios(h[i][i], e[i][i], 2 * units[i])[2];
                    block_loss |= 1.0 + scale(r, power) != 1.0;
                }
                row.push(x);
            }
            sh.push(row);
            se.push(block.iter().map(|&j| e[i][j]).collect());
        }
        let raw: Vec<_> = block.iter().map(|&i| reference[i]).collect();
        let (roots, rank) = relative_eigenvalues(&sh, &se, &raw);
        lost |= block_loss && rank > 1;
        values.extend(roots.into_iter().take(rank).map(|x| (x, unit)));
    }
    values.sort_by(|&(a, ea), &(b, eb)| {
        if a == 0.0 || b == 0.0 {
            return b.total_cmp(&a);
        }
        let common = ea.max(eb);
        scale(b, eb - common).total_cmp(&scale(a, ea - common))
    });
    Some(ContrastRoots { values, lost })
}

// Each entry holds the statistic, F before the df multiplier and the
// noncentrality before its df multiplier, each in its own binary units.
type ContrastStatistic = ((f64, i32), (f64, i32), (f64, i32));

fn contrast_statistics(roots: &[(f64, i32)], tau: f64) -> [ContrastStatistic; 4] {
    let s = roots.len() as f64;
    let (peak, unit) = roots[0];
    let (smallest, last_unit) = roots[roots.len() - 1];
    let mut trace = 0.0;
    // Sum Pillai and its complement separately, in the units of their largest terms.
    let v_unit = contrast_ratios(peak, 1.0, unit)[0].1;
    let c_unit = contrast_ratios(smallest, 1.0, last_unit)[1].1;
    let mut pillai = 0.0;
    let mut complement = 0.0;
    let mut log_inverse = 0.0;
    for &(x, shift) in roots {
        trace += scale(x, shift - unit);
        let [(v, ev), (c, ec), _] = contrast_ratios(x, 1.0, shift);
        pillai += scale(v, ev - v_unit);
        complement += scale(c, ec - c_unit);
        let r = scale(x, shift);
        log_inverse += if r.is_finite() {
            r.ln_1p()
        } else {
            x.ln() + f64::from(shift) * std::f64::consts::LN_2
        };
    }
    let pillai_odds = (pillai / complement, v_unit - c_unit);
    // Wilks^(-1/d) - 1 without subtracting from a rounded one. For
    // subnormal roots the linear term is exact to working precision.
    let odds = |d: f64| {
        if scale(peak, unit) / d < f64::MIN_POSITIVE {
            return (trace / d, unit);
        }
        let log = log_inverse / d;
        let x = log.exp_m1();
        if x.is_finite() {
            let e = exponent(x);
            (scale(x, -e), e)
        } else {
            let bits = log * std::f64::consts::LOG2_E;
            (bits.fract().exp2(), bits as i32)
        }
    };
    let (x, e) = odds(1.0);
    let wilks = contrast_ratios(x, 1.0, e)[1];
    let mean = (trace / s, unit);
    let roy = (peak, unit);
    [
        ((pillai, v_unit), pillai_odds, pillai_odds),
        (wilks, odds(tau), odds(s)),
        ((trace, unit), mean, mean),
        (roy, roy, roy),
    ]
}

fn multivariate_degrees(re: f64, l: f64, ne: f64) -> (f64, [(&'static str, f64, f64); 4]) {
    let s = l.min(re);
    let m = ((re - l).abs() - 1.0) / 2.0;
    let n = (ne - re - 1.0) / 2.0;
    let (df1, df2) = (s * (2.0 * m + s + 1.0), s * (2.0 * n + s + 1.0));
    let varsigma = ne - (re - l + 1.0) / 2.0;
    let upsilon = (l * re - 2.0) / 4.0;
    let tau = if l * l + re * re - 5.0 > 0.0 {
        ((l * l * re * re - 4.0) / (l * l + re * re - 5.0)).sqrt()
    } else {
        1.0
    };
    let df2w = varsigma * tau - 2.0 * upsilon;
    let df2h = 2.0 * (s * n + 1.0);
    let omega = l.max(re);
    let df2r = ne - omega + l;
    (
        tau,
        [
            ("Pillai's Trace", df1, df2),
            ("Wilks' Lambda", l * re, df2w),
            ("Hotelling's Trace", df1, df2h),
            ("Roy's Largest Root", omega, df2r),
        ],
    )
}

fn multivariate_statistics(
    lambdas: &[f64],
    re: usize,
    l: f64,
    ne: f64,
) -> Vec<(&'static str, f64, f64, f64, f64, f64)> {
    let re = re as f64;
    let s = l.min(re);
    let (tau, [(p, df1, df2), (w, _, df2w), (h, _, df2h), (r, omega, df2r)]) =
        multivariate_degrees(re, l, ne);
    let pillai: f64 = lambdas.iter().map(|x| x / (1.0 + x)).sum();
    let wilks: f64 = lambdas.iter().map(|x| 1.0 / (1.0 + x)).product();
    let hotelling: f64 = lambdas.iter().sum();
    let roy = lambdas.first().copied().unwrap_or(0.0);
    let root = wilks.powf(1.0 / tau);
    vec![
        (
            p,
            pillai,
            df2 / df1 * pillai / (s - pillai),
            df1,
            df2,
            pillai / s,
        ),
        (
            w,
            wilks,
            df2w / (l * re) * (1.0 - root) / root,
            l * re,
            df2w,
            1.0 - wilks.powf(1.0 / s),
        ),
        (
            h,
            hotelling,
            df2h / (s * df1 / s) * hotelling / s,
            df1,
            df2h,
            (hotelling / s) / (hotelling / s + 1.0),
        ),
        (r, roy, roy * df2r / omega, omega, df2r, roy / (1.0 + roy)),
    ]
}

/// The Huynh-Feldt epsilon of `d` transformed variables from the Greenhouse-Geisser epsilon
/// `gg`, `n` cases and `dfe` error degrees of freedom, at most 1. NaN where it is undefined: no
/// `gg`, a denominator of 0 with a numerator not above 0, or a value below the lower bound 1/d
/// (a negative denominator, when the error df is smaller than d).
pub(crate) fn huynh_feldt(gg: f64, n: f64, d: f64, dfe: f64) -> f64 {
    if !gg.is_finite() {
        return f64::NAN;
    }
    let numerator = n * d * gg - 2.0;
    let denominator = d * dfe - d * d * gg;
    // a denominator within rounding of 0 is 0 (an error matrix of rank 1 gives gg = 1/d exactly)
    if denominator.abs() <= 1e-10 * (d * dfe).abs().max(d * d * gg.abs()) {
        return if numerator > 0.0 { 1.0 } else { f64::NAN };
    }
    let hf = (numerator / denominator).min(1.0);
    if hf >= 1.0 / d { hf } else { f64::NAN }
}

/// The note under the multivariate tests and Mauchly's test of the within-subjects effects whose
/// error has fewer degrees of freedom than transformed variables.
pub(crate) fn singular_note(effects: &[(String, f64)], dfe: f64) -> String {
    effects
        .iter()
        .map(|(name, d)| {
            format!(
                " The tests of {name} are empty: the error has {dfe} degrees of freedom, fewer than the {d} transformed variables, so its SSCP matrix is singular."
            )
        })
        .collect()
}

/// The note under Mauchly's test of the within-subjects effects with no error variation.
pub(crate) fn flat_note(effects: &[String]) -> String {
    match effects.is_empty() {
        true => String::new(),
        false => format!(
            " {} has no error variation (the model fits every case exactly), so Mauchly's W and the Greenhouse-Geisser and Huynh-Feldt epsilons are undefined and empty.",
            effects.join(", ")
        ),
    }
}

/// The note under the averaged tests when a corrected test is empty.
pub(crate) fn within_note(hf_undefined: bool, flat: &[String]) -> Option<String> {
    let mut notes = Vec::new();
    if hf_undefined {
        notes.push(
            "An empty Huynh-Feldt row has an undefined epsilon (see Mauchly's Test of Sphericity).",
        );
    }
    if !flat.is_empty() {
        notes.push("An empty Greenhouse-Geisser or Huynh-Feldt row belongs to an effect with no error variation.");
    }
    (!notes.is_empty()).then(|| notes.join(" "))
}

/// The note under a sphericity table when a Huynh-Feldt epsilon could not be formed.
pub(crate) const HF_UNDEFINED: &str = " A Huynh-Feldt epsilon that is empty is undefined for these data (too few error degrees of freedom for the number of transformed variables); its corrected test is left empty.";

/// The significance of Mauchly's chi-square by the manual's expansion.
/// A singular matrix gives W = 0 and no chi-square or Sig.; a matrix whose trace is not above 0
/// (no error variation at all) gives no W either.
pub(crate) fn mauchly(xi: &Matrix, dfe: f64, reference: &[f64]) -> (f64, f64, f64, f64) {
    let m = xi.len() as f64;
    let total = trace(xi);
    if total.is_nan() || total <= 0.0 {
        return (f64::NAN, f64::NAN, m * (m + 1.0) / 2.0 - 1.0, f64::NAN);
    }
    let (log_det, rank) = log_determinant_and_rank(xi, reference);
    let log_w = log_det - m * (trace(xi) / m).ln();
    let w = if rank == xi.len() { log_w.exp() } else { 0.0 };
    let rho = 1.0 - (2.0 * m * m + m + 2.0) / (6.0 * m * dfe);
    let f = m * (m + 1.0) / 2.0 - 1.0;
    let c = -rho * dfe * log_w;
    let omega2 =
        (m + 2.0) * (m - 1.0) * (m - 2.0) * (2.0 * m.powi(3) + 6.0 * m * m + 3.0 * m + 2.0)
            / (288.0 * m * m * dfe * dfe * rho * rho);
    let cdf = |c: f64, f: f64| 1.0 - crate::dist::chi_square_p(c, f);
    let sig = (1.0 - cdf(c, f) - omega2 * (cdf(c, f + 4.0) - cdf(c, f))).max(0.0);
    if rank == xi.len() {
        (w, c, f, sig)
    } else {
        (w, f64::NAN, f, f64::NAN)
    }
}

/// The within-subjects effects: WSDESIGN's terms as sets of factor positions, else every main
/// effect and interaction of the factors.
fn within_design(command: &Glm) -> Result<Vec<Vec<usize>>, Error> {
    let ws = &command.wsfactors;
    Ok(match &command.wsdesign {
        Some(terms) => {
            let mut out = Vec::new();
            for t in terms.iter().filter(|t| !t.variables.is_empty()) {
                let mut set = Vec::new();
                for name in &t.variables {
                    let Some(k) = ws.iter().position(|w| w.name.eq_ignore_ascii_case(name)) else {
                        return Err(Error(format!(
                            "{name} in WSDESIGN is not a within-subjects factor"
                        )));
                    };
                    if t.label.contains('(') {
                        return Err(Error("nested effects are not allowed in WSDESIGN, so ( ) cannot be used there".into()));
                    }
                    set.push(k);
                }
                set.sort_unstable();
                set.dedup();
                out.push(set);
            }
            out
        }
        None => {
            let t = ws.len();
            let mut out: Vec<Vec<usize>> = (1u32..(1 << t))
                .map(|mask| (0..t).filter(|k| mask & (1 << k) != 0).collect())
                .collect();
            out.sort_by_key(|s: &Vec<usize>| (s.len(), s.clone()));
            out
        }
    })
}

/// The columns of a within-subjects factor's contrasts, one column per contrast.
fn contrast_matrix(w: &statscraft_syntax::WsFactor, kind: &Contrast) -> Result<Matrix, Error> {
    let rows =
        contrast_rows(kind, w.levels).map_err(|e| Error(format!("WSFACTOR {}: {e}", w.name)))?;
    Ok(transpose(
        &rows.into_iter().map(|(_, r)| r).collect::<Matrix>(),
    ))
}

/// A block-diagonal matrix of `times` copies of `a`: the same transformation for each measure
/// of a doubly multivariate model.
fn block_diagonal(a: &Matrix, times: usize) -> Matrix {
    let (rows, cols) = (a.len(), a[0].len());
    let mut out = vec![vec![0.0; cols * times]; rows * times];
    for t in 0..times {
        for (i, row) in a.iter().enumerate() {
            for (j, v) in row.iter().enumerate() {
                out[t * rows + i][t * cols + j] = *v;
            }
        }
    }
    out
}

/// The Transformation Coefficients (M Matrix) table: a row for each dependent variable and a
/// column for each transformed variable.
fn m_matrix_table(dependents: &[String], m: &Matrix, names: &[String]) -> Table {
    let mut columns = plain(&["Dependent Variable"]);
    columns.extend(
        names
            .iter()
            .map(|n| ("Transformed Variable".into(), n.clone())),
    );
    let rows = dependents
        .iter()
        .zip(m)
        .map(|(dep, row)| {
            let mut cells = vec![text(dep.clone())];
            cells.extend(row.iter().map(|v| number(Some(*v))));
            cells
        })
        .collect();
    table(
        "Transformation Coefficients (M Matrix)",
        1,
        columns,
        rows,
        None,
    )
}

/// The whole transformation of a repeated measures model, for PRINT TEST(MMATRIX): for each
/// measure the average of its cells, then the contrast columns of each within-subjects effect,
/// named as in the contrast tests (the measure first when there are several).
fn full_m_matrix(
    command: &Glm,
    measures: &[String],
    r: usize,
) -> Result<(Matrix, Vec<String>), Error> {
    let ws = &command.wsfactors;
    let mut block: Matrix = vec![vec![1.0 / (r as f64).sqrt()]; r];
    let mut labels = Vec::new();
    for set in within_design(command)? {
        let mut parts = Vec::new();
        let mut names: Vec<Vec<String>> = Vec::new();
        for (k, w) in ws.iter().enumerate() {
            if set.contains(&k) {
                parts.push(contrast_matrix(w, &w.contrast)?);
                names.push(
                    contrast_rows(&w.contrast, w.levels)
                        .map(|rows| rows.into_iter().map(|(n, _)| n).collect())
                        .unwrap_or_default(),
                );
            } else {
                parts.push(vec![vec![1.0]; w.levels]);
            }
        }
        let columns = kronecker(&parts);
        for (row, extra) in block.iter_mut().zip(&columns) {
            row.extend(extra);
        }
        let effect = set
            .iter()
            .map(|&k| ws[k].name.clone())
            .collect::<Vec<_>>()
            .join(" * ");
        for c in combinations(&names.iter().map(Vec::len).collect::<Vec<_>>()) {
            let name = c
                .iter()
                .enumerate()
                .map(|(i, &j)| names[i][j].clone())
                .collect::<Vec<_>>()
                .join(" * ");
            labels.push(format!("{effect}: {name}"));
        }
    }
    let several = measures.len() > 1;
    let columns = measures
        .iter()
        .flat_map(|m| {
            std::iter::once(m.clone()).chain(labels.iter().map(move |l| {
                if several {
                    format!("{m} {l}")
                } else {
                    l.clone()
                }
            }))
        })
        .collect();
    Ok((block_diagonal(&block, measures.len()), columns))
}

/// The custom hypotheses of a repeated measures model (CONTRAST, LMATRIX, KMATRIX, MMATRIX):
/// unless MMATRIX gives another, the transformation is the average of each measure's cells
/// over the root of their number, as the manual says, so the tests are on the transformed
/// variables named after the measures (Average for one measure).
fn rm_hypotheses(
    command: &Glm,
    d: &Data,
    effects: &[Effect],
    dependents: &[String],
    names: &[String],
    warnings: &mut Vec<String>,
) -> Result<Vec<Table>, Error> {
    let wanted = !command.contrasts.is_empty()
        || !command.lmatrix.is_empty()
        || command.kmatrix.is_some()
        || command.mmatrix.is_some()
        || command.print.mmatrix;
    if !wanted {
        return Ok(Vec::new());
    }
    let m = names.len();
    let r = dependents.len() / m;
    let average = block_diagonal(&vec![vec![1.0 / (r as f64).sqrt()]; r], m);
    let default = (average, names.to_vec());
    let given = m_matrix(command, dependents)?;
    let fit = Fit::new_centered(d, effects.to_vec(), &d.y, command.eps);
    let flags = flags_of(command);
    let mut out = Vec::new();
    if command.print.mmatrix {
        // in repeated measures the set always holds the transformation of WSFACTOR, after the
        // matrix MMATRIX gives, if any
        if let Some((matrix, columns)) = &given {
            let mut t = m_matrix_table(dependents, matrix, columns);
            t.caption = Some("The M matrix of MMATRIX.".into());
            out.push(t);
        }
        let (matrix, columns) = full_m_matrix(command, names, r)?;
        let mut t = m_matrix_table(dependents, &matrix, &columns);
        if given.is_some() {
            t.caption = Some("The M matrix of WSFACTOR.".into());
        }
        out.push(t);
    }
    out.extend(custom_hypotheses(
        command,
        d,
        &fit,
        (given.as_ref(), Some(&default)),
        dependents,
        &flags,
        warnings,
    )?);
    Ok(out)
}

/// POSTHOC of a repeated measures model: the multiple comparisons of the between-subjects
/// factors on the average of each measure's cells over the root of their number (the
/// transformed variable of the Tests of Between-Subjects Effects). One measure gives the
/// tables of the univariate model; several have the measure as an outer column.
#[allow(clippy::too_many_arguments)]
fn rm_posthoc(
    command: &Glm,
    d: &Data,
    effects: &[Effect],
    dependents: &[String],
    names: &[String],
    label_of: &dyn Fn(usize, usize) -> String,
    warnings: &mut Vec<String>,
) -> Result<Vec<Table>, Error> {
    if command.posthoc.is_empty() {
        return Ok(Vec::new());
    }
    let m = names.len();
    let r = dependents.len() / m;
    let mut only = command.clone();
    only.emmeans.clear();
    only.plots.clear();
    let flags = flags_of(command);
    let mut per_measure: Vec<Vec<Table>> = Vec::new();
    for k in 0..m {
        let y: Vec<Vec<f64>> =
            d.y.iter()
                .map(|row| {
                    let sum: f64 = row[k * r..(k + 1) * r].iter().sum();
                    vec![sum / (r as f64).sqrt()]
                })
                .collect();
        let dk = Data { y, ..d.clone() };
        let fit = Fit::new_centered(&dk, effects.to_vec(), &dk.y, command.eps);
        per_measure.push(means_and_posthoc(
            &only, &dk, &fit, &names[k], &flags, label_of, warnings,
        )?);
    }
    if m == 1 {
        return Ok(per_measure.remove(0));
    }
    let mut out = Vec::new();
    for (at, first) in per_measure[0].iter().enumerate() {
        let tables: Vec<Table> = per_measure
            .iter()
            .filter_map(|t| t.get(at).cloned())
            .collect();
        if tables.len() == m {
            out.push(merge(tables, names, false, "Measure"));
        } else {
            out.push(first.clone());
        }
    }
    Ok(out)
}

/// The tables of a repeated measures model that concern the original dependent variables under
/// the between-subjects design, as in the multivariate model: Box's M and Levene's tests
/// (HOMOGENEITY), the parameter estimates and the lack of fit of each dependent, the design
/// matrices (GEF, TEST(LMATRIX)) and the SSCP matrices (TEST(SSCP), RSSCP).
fn original_dependent_tables(
    command: &Glm,
    d: &Data,
    effects: &[Effect],
    texts: &[String],
    warnings: &mut Vec<String>,
) -> Vec<Table> {
    let print = &command.print;
    let mut out = Vec::new();
    if !(print.homogeneity
        || print.parameter
        || print.lof
        || print.rsscp
        || print.sscp
        || print.lmatrix
        || print.gef)
    {
        return out;
    }
    let flags = flags_of(command);
    let fit = Fit::new_centered(d, effects.to_vec(), &d.y, command.eps);
    let parts: Vec<(Data, Fit)> = (0..texts.len())
        .map(|j| {
            let dj = d.only(j);
            let fj = Fit::new_centered(&dj, effects.to_vec(), &dj.y, command.eps);
            (dj, fj)
        })
        .collect();
    let dfe = fit.df_error();
    let design = fit
        .effects
        .iter()
        .map(|e| e.label.clone())
        .collect::<Vec<_>>()
        .join(" + ");
    if print.homogeneity {
        match box_m(d, &design) {
            Some(t) => out.push(t),
            None => warnings.push(
                "Box's M test needs two cells or more whose covariance matrix is not singular"
                    .into(),
            ),
        }
        let tables: Option<Vec<Table>> = parts.iter().map(|(dj, fj)| levene(dj, fj)).collect();
        match tables {
            Some(tables) => out.push(merge(tables, texts, false, "Dependent Variable")),
            None => warnings.push("Levene's test needs at least one factor".into()),
        }
    }
    if print.parameter {
        let tables = parts
            .iter()
            .zip(texts)
            .map(|((dj, fj), dep)| {
                parameter_table(command, dj, fj, dep, &flags, fj.s[0][0] / dfe, dfe)
            })
            .collect();
        out.push(merge(tables, texts, false, "Dependent Variable"));
    }
    let tests = if print.sscp || print.lmatrix {
        effect_tests(&fit, d, command.sstype, print.lmatrix, warnings)
    } else {
        EffectTests::default()
    };
    if let Some((d0, f0)) = parts.first() {
        out.extend(design_matrix_tables(command, d0, f0, &tests.automatic));
    }
    if print.lof {
        let tables = parts
            .iter()
            .zip(texts)
            .map(|((dj, fj), dep)| lack_of_fit(dj, fj, dep, &flags))
            .collect();
        out.push(merge(tables, texts, true, "Dependent Variable"));
    }
    if print.sscp {
        out.push(sscp_table(&fit, &tests.sscp, texts, command.sstype));
    }
    if print.rsscp {
        out.extend(residual_tables(&fit, texts, &design));
    }
    out
}

impl Engine {
    /// A doubly multivariate model: the dependents are `m` measures each over the `r` cells of
    /// the within-subjects design, a measure's cells together, the last factor varying fastest.
    /// Each measure has the tables of a repeated measures model of its own (sphericity, the
    /// averaged and contrast tests, the between-subjects tests, with the measure as an outer
    /// column), and the multivariate tests take the transformed variables of all measures
    /// together.
    #[allow(clippy::too_many_arguments)]
    fn doubly_multivariate(
        &mut self,
        command: &Glm,
        d: &Data,
        effects: Vec<Effect>,
        dependents: &[String],
        m: usize,
        warnings: &mut Vec<String>,
        label_of: &dyn Fn(usize, usize) -> String,
    ) -> Result<Vec<Table>, Error> {
        let ws = &command.wsfactors;
        let r = dependents.len() / m;
        let names: Vec<String> = if command.measures.is_empty() {
            (1..=m).map(|k| format!("MEASURE_{k}")).collect()
        } else {
            command.measures.clone()
        };
        let mut single = command.clone();
        single.measures.clear();
        single.posthoc.clear();
        single.contrasts.clear();
        single.lmatrix.clear();
        single.kmatrix = None;
        single.mmatrix = None;
        single.print.mmatrix = false;
        // these tables are about the original dependents, made once below
        for flag in [
            &mut single.print.homogeneity,
            &mut single.print.parameter,
            &mut single.print.lof,
            &mut single.print.rsscp,
            &mut single.print.sscp,
            &mut single.print.lmatrix,
            &mut single.print.gef,
        ] {
            *flag = false;
        }
        let mut taken: Vec<Vec<Table>> = Vec::new();
        for k in 0..m {
            let dk = d.columns(k * r..(k + 1) * r);
            let mut named = single.clone();
            named.measures = vec![names[k].clone()];
            let mut own = Vec::new();
            taken.push(self.repeated_measures(
                &named,
                &dk,
                effects.clone(),
                &dependents[k * r..(k + 1) * r],
                &mut own,
                label_of,
            )?);
            for w in own {
                if !warnings.contains(&w) {
                    warnings.push(w);
                }
            }
        }
        let mut out = Vec::new();
        // Within-Subjects Factors: the dependent variable of every measure in each cell
        let mut columns: Vec<(String, String)> =
            ws.iter().map(|w| (String::new(), w.name.clone())).collect();
        columns.extend(
            names
                .iter()
                .map(|n| ("Dependent Variable".to_string(), n.clone())),
        );
        let rows = combinations(&ws.iter().map(|w| w.levels).collect::<Vec<_>>())
            .iter()
            .enumerate()
            .map(|(i, combo)| {
                let mut row: Vec<Cell> = combo
                    .iter()
                    .map(|&l| Cell::Number((l + 1) as f64))
                    .collect();
                row.extend((0..m).map(|k| text(dependents[k * r + i].clone())));
                row
            })
            .collect();
        out.push(table(
            "Within-Subjects Factors",
            ws.len(),
            columns,
            rows,
            None,
        ));
        let find = |title: &str| -> Vec<Table> {
            taken
                .iter()
                .filter_map(|t| t.iter().find(|x| x.title == title).cloned())
                .collect()
        };
        if let Some(between) = taken[0]
            .iter()
            .find(|t| t.title == "Between-Subjects Factors")
        {
            out.push(between.clone());
        }
        for t in &taken {
            out.extend(
                t.iter()
                    .filter(|x| x.title.starts_with("Descriptive"))
                    .cloned(),
            );
        }
        out.extend(self.joint_multivariate(command, d, effects.clone(), m, r, warnings)?);
        for (title, by_source) in [
            ("Mauchly's Test of Sphericity", false),
            ("Tests of Within-Subjects Effects", true),
            ("Tests of Within-Subjects Contrasts", true),
            ("Tests of Between-Subjects Effects", false),
        ] {
            let tables = find(title);
            if tables.len() == m {
                out.push(merge(tables, &names, by_source, "Measure"));
            }
        }
        // the means of each measure, side by side
        let titles: Vec<String> = taken[0]
            .iter()
            .filter(|t| {
                t.title.starts_with("Estimated Marginal Means") || t.title == "Pairwise Comparisons"
            })
            .map(|t| t.title.clone())
            .collect();
        for title in titles {
            let tables = find(&title);
            if tables.len() == m {
                out.push(merge(tables, &names, false, "Measure"));
            }
        }
        out.extend(rm_hypotheses(
            command, d, &effects, dependents, &names, warnings,
        )?);
        out.extend(rm_posthoc(
            command, d, &effects, dependents, &names, label_of, warnings,
        )?);
        out.extend(original_dependent_tables(
            command, d, &effects, dependents, warnings,
        ));
        Ok(out)
    }

    /// The multivariate tests of a doubly multivariate model over the transformed variables of
    /// all measures: each within-subjects effect (with its crossings with the between-subjects
    /// effects), and the between-subjects effects on the measures' averages.
    fn joint_multivariate(
        &self,
        command: &Glm,
        d: &Data,
        effects: Vec<Effect>,
        m: usize,
        r: usize,
        warnings: &mut Vec<String>,
    ) -> Result<Vec<Table>, Error> {
        let ws = &command.wsfactors;
        let within = within_design(command)?;
        let label = |set: &[usize]| {
            set.iter()
                .map(|&k| ws[k].name.clone())
                .collect::<Vec<_>>()
                .join(" * ")
        };
        let y = d.y.clone();
        let fit = Fit::new_centered(d, effects, &y, command.eps);
        let sscp = effect_sscp(&fit, d, command.sstype, warnings);
        let dfe = fit.df_error();
        let raw = fit.raw();
        let flags = flags_of(command);
        let design = fit
            .effects
            .iter()
            .map(|e| e.label.clone())
            .collect::<Vec<_>>()
            .join(" + ");
        let mut rows = Vec::new();
        for set in &within {
            let mut parts = Vec::new();
            for (k, w) in ws.iter().enumerate() {
                parts.push(if set.contains(&k) {
                    contrast_matrix(w, &w.contrast)?
                } else {
                    vec![vec![1.0]; w.levels]
                });
            }
            let t = block_diagonal(&kronecker(&parts), m);
            debug_assert_eq!(t.len(), r * m);
            let se = quadratic(&t, &fit.s);
            let scale = transformed_scale(&t, &raw);
            for (e, (sh, rank)) in fit.effects.iter().zip(&sscp) {
                let name = if e.is_intercept() {
                    label(set)
                } else {
                    format!("{} * {}", label(set), e.label)
                };
                let sh = quadratic(&t, sh);
                for (i, mut row) in multivariate_rows(&sh, &se, &scale, *rank, dfe, &flags)
                    .into_iter()
                    .enumerate()
                {
                    row.insert(
                        0,
                        if i == 0 {
                            text(name.clone())
                        } else {
                            Cell::Empty
                        },
                    );
                    rows.push(row);
                }
            }
        }
        let mut out = vec![table(
            "Multivariate Tests",
            2,
            multivariate_columns(&flags, true),
            rows,
            Some(format!(
                "Design: {design}. Within Subjects Design: {}. The transformed variables of all measures are tested together.",
                within
                    .iter()
                    .map(|s| label(s))
                    .collect::<Vec<_>>()
                    .join(" + ")
            )),
        )];
        // the between-subjects effects on the average of each measure
        let average = kronecker(
            &ws.iter()
                .map(|w| vec![vec![1.0 / (w.levels as f64).sqrt()]; w.levels])
                .collect::<Vec<_>>(),
        );
        let t = block_diagonal(&average, m);
        let se = quadratic(&t, &fit.s);
        let scale = transformed_scale(&t, &raw);
        let mut rows = Vec::new();
        for (e, (sh, rank)) in fit.effects.iter().zip(&sscp) {
            let sh = quadratic(&t, sh);
            for (i, mut row) in multivariate_rows(&sh, &se, &scale, *rank, dfe, &flags)
                .into_iter()
                .enumerate()
            {
                row.insert(
                    0,
                    if i == 0 {
                        text(e.label.clone())
                    } else {
                        Cell::Empty
                    },
                );
                rows.push(row);
            }
        }
        out.push(table(
            "Multivariate Tests of Between-Subjects Effects",
            2,
            multivariate_columns(&flags, true),
            rows,
            Some(format!(
                "Design: {design}. The measures are averaged over the within-subjects cells."
            )),
        ));
        Ok(out)
    }
}

impl Engine {
    #[allow(clippy::too_many_arguments)]
    fn repeated_measures(
        &mut self,
        command: &Glm,
        d: &Data,
        effects: Vec<Effect>,
        dependents: &[String],
        warnings: &mut Vec<String>,
        label_of: &dyn Fn(usize, usize) -> String,
    ) -> Result<Vec<Table>, Error> {
        let ws = &command.wsfactors;
        let asked = &command.print;
        if asked.mbp || asked.bp || asked.f_test || asked.white {
            // the repeated measures PRINT list has no tests of heteroskedasticity
            warnings.push(
                "GLM: PRINT MBP, BP, F and WHITE test the residuals of a univariate model and are not available with WSFACTOR; they are left out"
                    .into(),
            );
        }
        let r: usize = ws.iter().map(|w| w.levels).product();
        if !dependents.len().is_multiple_of(r) {
            return Err(Error(format!(
                "WSFACTOR gives {r} level combinations for {} dependent variables; their number must be a multiple of that (one group of dependents for each measure)",
                dependents.len()
            )));
        }
        let m = dependents.len() / r;
        if !command.measures.is_empty() && command.measures.len() != m {
            return Err(Error(format!(
                "MEASURE names {} measures, but {} dependent variables over {r} level combinations make {m}",
                command.measures.len(),
                dependents.len()
            )));
        }
        if m > 1 {
            return self
                .doubly_multivariate(command, d, effects, dependents, m, warnings, label_of);
        }
        if !command.tests.is_empty() {
            return Err(Error("TEST is valid only for univariate analyses, and WSFACTOR makes the analysis multivariate".into()));
        }
        for w in ws {
            let clash = d
                .factors
                .iter()
                .chain(&d.covariates)
                .any(|n| n.eq_ignore_ascii_case(&w.name));
            if clash {
                return Err(Error(format!(
                    "the within-subjects factor {} has the name of a variable of the model",
                    w.name
                )));
            }
        }
        let within = within_design(command)?;
        let within_label = |set: &[usize]| {
            set.iter()
                .map(|&k| ws[k].name.clone())
                .collect::<Vec<_>>()
                .join(" * ")
        };
        let y = d.y.clone();
        let fit = Fit::new_centered(d, effects, &y, command.eps);
        let sscp = effect_sscp(&fit, d, command.sstype, warnings);
        let dfe = fit.df_error();
        let raw = fit.raw();
        let flags = flags_of(command);
        let between_label = |e: &Effect| e.label.clone();
        let mut out = Vec::new();
        // Within-Subjects Factors
        let mut columns: Vec<(String, String)> =
            ws.iter().map(|w| (String::new(), w.name.clone())).collect();
        columns.extend(plain(&["Dependent Variable"]));
        let combos = combinations(&ws.iter().map(|w| w.levels).collect::<Vec<_>>());
        let rows = combos
            .iter()
            .zip(dependents)
            .map(|(combo, dep)| {
                let mut row: Vec<Cell> = combo
                    .iter()
                    .map(|&l| Cell::Number((l + 1) as f64))
                    .collect();
                row.push(text(dep.clone()));
                row
            })
            .collect();
        out.push(table(
            "Within-Subjects Factors",
            ws.len(),
            columns,
            rows,
            None,
        ));
        if !d.factors.is_empty() {
            out.push(between_factors(d));
        }
        if command.print.descriptive {
            for (j, dep) in dependents.iter().enumerate() {
                out.push(descriptive_table(d, j, dep, label_of));
            }
        }
        // the columns of each within-subjects factor
        let contrast_columns = |k: usize, kind: &Contrast| contrast_matrix(&ws[k], kind);
        let contrast_names = |k: usize| -> Vec<String> {
            contrast_rows(&ws[k].contrast, ws[k].levels)
                .map(|rows| rows.into_iter().map(|(n, _)| n).collect())
                .unwrap_or_default()
        };
        let polynomial = Contrast::Polynomial(None);
        let mut mv_rows = Vec::new();
        let mut mauchly_rows = Vec::new();
        let mut hf_undefined = false;
        // effects with no error variation (no W, no epsilons) and with too few error df
        let mut flat: Vec<String> = Vec::new();
        let mut singular: Vec<(String, f64)> = Vec::new();
        let mut averaged = Vec::new();
        let mut contrast_table_rows = Vec::new();
        let mut contrast_sources: Vec<(String, String, f64, f64, f64, f64)> = Vec::new();
        for set in &within {
            let name = within_label(set);
            let mut mv_parts = Vec::new();
            let mut avg_parts = Vec::new();
            for (k, w) in ws.iter().enumerate() {
                if set.contains(&k) {
                    mv_parts.push(contrast_columns(k, &w.contrast)?);
                    avg_parts.push(contrast_columns(k, &polynomial)?);
                } else {
                    let n = w.levels;
                    mv_parts.push(vec![vec![1.0]; n]);
                    avg_parts.push(vec![vec![1.0 / (n as f64).sqrt()]; n]);
                }
            }
            let m_mv = kronecker(&mv_parts);
            let m_avg = kronecker(&avg_parts);
            let dd = m_avg[0].len() as f64;
            let se_mv = quadratic(&m_mv, &fit.s);
            let raw_mv = transformed_scale(&m_mv, &raw);
            let se_avg = quadratic(&m_avg, &fit.s);
            // Mauchly's test and the epsilons
            let gg = trace(&se_avg).powi(2) / (dd * trace(&multiply(&se_avg, &se_avg)));
            let n = fit.n;
            let hf = huynh_feldt(gg, n, dd, dfe);
            // no error variation at all leaves the Greenhouse-Geisser epsilon undefined, a
            // reason of its own
            if gg.is_finite() {
                hf_undefined |= hf.is_nan();
            } else {
                flat.push(name.clone());
            }
            let lb = 1.0 / dd;
            // an error df below the number of transformed variables makes the error SSCP
            // singular: Mauchly's test and the multivariate tests are undefined
            let few = dfe < dd;
            if few {
                singular.push((name.clone(), dd));
                warnings.push(format!(
                    "GLM: the error has {dfe} degrees of freedom, fewer than the {dd} transformed variables of {name}, so its SSCP matrix is singular; the multivariate tests and Mauchly's test of {name} are left empty (the univariate tests stay)"
                ));
            }
            let (w, chi, df, sig) = if few {
                (f64::NAN, f64::NAN, dd * (dd + 1.0) / 2.0 - 1.0, f64::NAN)
            } else if dd >= 2.0 {
                mauchly(&se_avg, dfe, &transformed_scale(&m_avg, &raw))
            } else {
                (1.0, 0.0, 0.0, f64::NAN)
            };
            mauchly_rows.push(vec![
                text(name.clone()),
                number(Some(w)),
                number(Some(chi)),
                number(Some(df)),
                number(Some(sig)),
                number(Some(gg)),
                number(Some(hf)),
                number(Some(lb)),
            ]);
            // the multivariate, averaged and contrast tests of each between-subjects source
            let mut sources = Vec::new();
            for (e, (sh, rank)) in fit.effects.iter().zip(&sscp) {
                let label = if e.is_intercept() {
                    name.clone()
                } else {
                    format!("{name} * {}", between_label(e))
                };
                let sh_mv = quadratic(&m_mv, sh);
                let l = *rank;
                for (i, mut row) in multivariate_rows(&sh_mv, &se_mv, &raw_mv, l, dfe, &flags)
                    .into_iter()
                    .enumerate()
                {
                    let first = if i == 0 {
                        text(label.clone())
                    } else {
                        Cell::Empty
                    };
                    if few {
                        for c in row.iter_mut().skip(1) {
                            *c = Cell::Empty;
                        }
                    }
                    row.insert(0, first);
                    mv_rows.push(row);
                }
                let sh_avg = quadratic(&m_avg, sh);
                sources.push((label.clone(), trace(&sh_avg), l * dd));
                let names: Vec<Vec<String>> = (0..ws.len())
                    .filter(|k| set.contains(k))
                    .map(contrast_names)
                    .collect();
                let names = combinations(&names.iter().map(Vec::len).collect::<Vec<_>>())
                    .into_iter()
                    .map(|c| {
                        c.iter()
                            .enumerate()
                            .map(|(i, &j)| names[i][j].clone())
                            .collect::<Vec<_>>()
                            .join(" * ")
                    })
                    .collect::<Vec<_>>();
                for (j, cname) in names.iter().enumerate() {
                    contrast_sources.push((
                        label.clone(),
                        cname.clone(),
                        sh_mv[j][j],
                        l,
                        se_mv[j][j],
                        dfe,
                    ));
                }
            }
            averaged.push((
                name.clone(),
                sources,
                trace(&se_avg),
                dfe * dd,
                [gg, hf, lb],
            ));
            let names = (0..ws.len())
                .filter(|k| set.contains(k))
                .map(contrast_names)
                .collect::<Vec<_>>();
            let names = combinations(&names.iter().map(Vec::len).collect::<Vec<_>>())
                .into_iter()
                .map(|c| {
                    c.iter()
                        .enumerate()
                        .map(|(i, &j)| names[i][j].clone())
                        .collect::<Vec<_>>()
                        .join(" * ")
                })
                .collect::<Vec<_>>();
            for (j, cname) in names.iter().enumerate() {
                contrast_sources.push((
                    format!("Error({name})"),
                    cname.clone(),
                    se_mv[j][j],
                    dfe,
                    f64::NAN,
                    dfe,
                ));
            }
        }
        out.push(table(
            "Multivariate Tests",
            2,
            multivariate_columns(&flags, true),
            mv_rows,
            Some(format!(
                "Design: {}. Within Subjects Design: {}.{}",
                fit.effects
                    .iter()
                    .map(|e| e.label.clone())
                    .collect::<Vec<_>>()
                    .join(" + "),
                within
                    .iter()
                    .map(|s| within_label(s))
                    .collect::<Vec<_>>()
                    .join(" + "),
                singular_note(&singular, dfe)
            )),
        ));
        let mut columns = plain(&[
            "Within Subjects Effect",
            "Mauchly's W",
            "Approx. Chi-Square",
            "df",
            "Sig.",
        ]);
        for e in ["Greenhouse-Geisser", "Huynh-Feldt", "Lower-bound"] {
            columns.push(("Epsilon".into(), e.into()));
        }
        out.push(table(
            "Mauchly's Test of Sphericity",
            1,
            columns,
            mauchly_rows,
            Some(format!(
                "Tests the null hypothesis that the error covariance matrix of the orthonormalized transformed dependent variables is proportional to an identity matrix. The epsilons adjust the degrees of freedom of the averaged tests of significance.{}{}{}",
                if hf_undefined { HF_UNDEFINED } else { "" },
                singular_note(&singular, dfe),
                flat_note(&flat)
            )),
        ));
        // Tests of Within-Subjects Effects
        let mut columns = plain(&[
            "Source",
            "",
            "Type III Sum of Squares",
            "df",
            "Mean Square",
            "F",
            "Sig.",
        ]);
        columns[2].1 = format!("Type {} Sum of Squares", roman(command.sstype));
        if flags.etasq {
            columns.extend(plain(&["Partial Eta Squared"]));
        }
        if flags.opower {
            columns.extend(plain(&["Noncent. Parameter", "Observed Power"]));
        }
        let mut rows = Vec::new();
        let corrections = [
            "Sphericity Assumed",
            "Greenhouse-Geisser",
            "Huynh-Feldt",
            "Lower-bound",
        ];
        for (_, sources, sse, dfe_avg, eps) in &averaged {
            let mse_sa = sse / dfe_avg;
            for (label, ss, df) in sources {
                for (i, corr) in corrections.iter().enumerate() {
                    let e = if i == 0 { 1.0 } else { eps[i - 1] };
                    if !df.is_finite() {
                        let mut row = vec![
                            if i == 0 {
                                text(label.clone())
                            } else {
                                Cell::Empty
                            },
                            text(*corr),
                        ];
                        row.resize(columns.len(), Cell::Empty);
                        rows.push(row);
                        continue;
                    }
                    let (df1, df2) = (df * e, dfe_avg * e);
                    let f = (ss / df) / mse_sa;
                    let mut row = vec![
                        if i == 0 {
                            text(label.clone())
                        } else {
                            Cell::Empty
                        },
                        text(*corr),
                        number(Some(*ss)),
                        number(Some(df1)),
                        number(Some(ss / df1)),
                        number(Some(f)),
                        number(Some(f_p(f, df1, df2))),
                    ];
                    if flags.etasq {
                        row.push(number(Some(ss / (ss + sse))));
                    }
                    if flags.opower {
                        let (lambda, power) = power_f(f, df1, df2, flags.alpha);
                        row.push(number(Some(lambda)));
                        row.push(number(Some(power)));
                    }
                    rows.push(row);
                }
            }
        }
        for (name, _, sse, dfe_avg, eps) in &averaged {
            for (i, corr) in corrections.iter().enumerate() {
                let e = if i == 0 { 1.0 } else { eps[i - 1] };
                let mut row = vec![
                    if i == 0 {
                        text(format!("Error({name})"))
                    } else {
                        Cell::Empty
                    },
                    text(*corr),
                    number(Some(*sse)),
                    number(Some(dfe_avg * e)),
                    number(Some(sse / (dfe_avg * e))),
                    Cell::Empty,
                    Cell::Empty,
                ];
                if flags.etasq {
                    row.push(Cell::Empty);
                }
                if flags.opower {
                    row.extend([Cell::Empty, Cell::Empty]);
                }
                rows.push(row);
            }
        }
        // the errors after their effects, as in the manual's tables: reorder by effect
        let mut ordered = Vec::new();
        let per_effect: Vec<usize> = averaged.iter().map(|a| a.1.len() * 4).collect();
        let split = per_effect.iter().sum::<usize>();
        let mut error_rows = rows.split_off(split).into_iter();
        let mut effect_rows = rows.into_iter();
        for n in &per_effect {
            ordered.extend(effect_rows.by_ref().take(*n));
            ordered.extend(error_rows.by_ref().take(4));
        }
        out.push(table(
            "Tests of Within-Subjects Effects",
            2,
            columns,
            ordered,
            within_note(hf_undefined, &flat),
        ));
        // Tests of Within-Subjects Contrasts
        let mut columns = plain(&[
            "Source",
            "",
            "Sum of Squares",
            "df",
            "Mean Square",
            "F",
            "Sig.",
        ]);
        columns[2].1 = format!("Type {} Sum of Squares", roman(command.sstype));
        if flags.etasq {
            columns.extend(plain(&["Partial Eta Squared"]));
        }
        if flags.opower {
            columns.extend(plain(&["Noncent. Parameter", "Observed Power"]));
        }
        let mut last_label = String::new();
        for (label, cname, ss, df, sse, dfe) in &contrast_sources {
            let first = *label != last_label;
            last_label = label.clone();
            let mut row = vec![
                if first {
                    text(label.clone())
                } else {
                    Cell::Empty
                },
                text(cname.clone()),
                number(Some(*ss)),
                number(Some(*df)),
                number(Some(ss / df)),
            ];
            if sse.is_nan() || !df.is_finite() {
                row.extend([Cell::Empty, Cell::Empty]);
                if flags.etasq {
                    row.push(Cell::Empty);
                }
                if flags.opower {
                    row.extend([Cell::Empty, Cell::Empty]);
                }
            } else {
                let f = (ss / df) / (sse / dfe);
                row.push(number(Some(f)));
                row.push(number(Some(f_p(f, *df, *dfe))));
                if flags.etasq {
                    row.push(number(Some(ss / (ss + sse))));
                }
                if flags.opower {
                    let (lambda, power) = power_f(f, *df, *dfe, flags.alpha);
                    row.push(number(Some(lambda)));
                    row.push(number(Some(power)));
                }
            }
            contrast_table_rows.push(row);
        }
        out.push(table(
            "Tests of Within-Subjects Contrasts",
            2,
            columns,
            contrast_table_rows,
            None,
        ));
        // Tests of Between-Subjects Effects on the average
        let m_b = kronecker(
            &ws.iter()
                .map(|w| vec![vec![1.0 / (w.levels as f64).sqrt()]; w.levels])
                .collect::<Vec<_>>(),
        );
        let sse_b = quadratic(&m_b, &fit.s)[0][0];
        let mut sources = Vec::new();
        for (e, (sh, rank)) in fit.effects.iter().zip(&sscp) {
            sources.push(Source {
                label: e.label.clone(),
                ss: quadratic(&m_b, sh)[0][0],
                df: *rank,
                tested: true,
            });
        }
        sources.push(Source {
            label: "Error".into(),
            ss: sse_b,
            df: dfe,
            tested: false,
        });
        let mut between = f_table(
            "Tests of Between-Subjects Effects",
            &sources,
            sse_b,
            dfe,
            &flags,
            "Source",
            "Transformed Variable: Average.".into(),
        );
        between.columns[1] = format!("Type {} Sum of Squares", roman(command.sstype));
        out.push(between);
        out.extend(original_dependent_tables(
            command,
            d,
            &fit.effects,
            dependents,
            warnings,
        ));
        let measure = ["Average".to_string()];
        out.extend(rm_hypotheses(
            command,
            d,
            &fit.effects,
            dependents,
            &measure,
            warnings,
        )?);
        out.extend(rm_posthoc(
            command,
            d,
            &fit.effects,
            dependents,
            &measure,
            label_of,
            warnings,
        )?);
        // the means stay; their standard errors, intervals and tests need the error
        if !command.emmeans.is_empty() && fit.df_error() <= 0.0 {
            let w = "EMMEANS: the error has no degrees of freedom, so the standard errors, confidence intervals and significances are empty".to_string();
            if !warnings.contains(&w) {
                warnings.push(w);
            }
        }
        for e in &command.emmeans {
            out.extend(rm_emmeans_tables(command, d, &fit, ws, e, label_of)?);
        }
        let measure =
            (command.measures.first().cloned()).unwrap_or_else(|| "MEASURE_1".to_string());
        let charts = rm_profile_plots(command, d, &fit, ws, label_of, &measure)?;
        self.charts.extend(charts);
        for (column, dependent) in dependents.iter().enumerate() {
            for plot in &command.plots {
                match plot {
                    GlmPlot::SpreadLevel => {
                        self.charts
                            .extend(spread_level(d, column, dependent, label_of));
                    }
                    GlmPlot::Residuals => {
                        self.charts.push(residual_plot(d, &fit, column, dependent));
                    }
                    GlmPlot::Profile(_) => {}
                }
            }
        }
        Ok(out)
    }
}

/// One table from the like tables of several dependent variables (or transformed variables),
/// with a column `header` naming them: after the source column with the sources outermost
/// (`by_source`), or first with the variables outermost. The caption is the first table's
/// without its "Dependent Variable" sentence.
fn merge(tables: Vec<Table>, names: &[String], by_source: bool, header: &str) -> Table {
    let at = usize::from(by_source);
    let mut out = tables[0].clone();
    out.columns.insert(at, header.into());
    out.column_groups.insert(at, Vec::new());
    out.row_headers += 1;
    out.rows.clear();
    out.formats.clear();
    let with_name = |row: &[Cell], name: Cell| {
        let mut row = row.to_vec();
        row.insert(at, name);
        row
    };
    let name = |j: usize| text(names[j].clone());
    if by_source {
        for k in 0..tables[0].rows.len() {
            for (j, t) in tables.iter().enumerate() {
                let mut row = with_name(&t.rows[k], name(j));
                if j > 0 {
                    row[0] = Cell::Empty;
                }
                out.rows.push(row);
            }
        }
    } else {
        for (j, t) in tables.iter().enumerate() {
            for (k, row) in t.rows.iter().enumerate() {
                out.rows
                    .push(with_name(row, if k == 0 { name(j) } else { Cell::Empty }));
            }
        }
    }
    let sentence = format!("Dependent Variable: {}.", names[0]);
    out.caption = tables[0]
        .caption
        .as_ref()
        .map(|c| c.replace(&sentence, "").trim().to_string())
        .filter(|c| !c.is_empty());
    out
}

fn multivariate_columns(flags: &Flags, effect: bool) -> Vec<(String, String)> {
    let mut columns = if effect {
        plain(&["Effect", ""])
    } else {
        plain(&[""])
    };
    columns.extend(plain(&["Value", "F", "Hypothesis df", "Error df", "Sig."]));
    if flags.etasq {
        columns.extend(plain(&["Partial Eta Squared"]));
    }
    if flags.opower {
        columns.extend(plain(&["Noncent. Parameter", "Observed Power"]));
    }
    columns
}

/// The rows of the four multivariate statistics of S_H against S_E, with `l` hypothesis and
/// `ne` error degrees of freedom; empty when the hypothesis has no degrees of freedom.
/// `reference` is each variable's noise scale (see `correlation_form` and `transformed_scale`).
fn multivariate_rows(
    sh: &Matrix,
    se: &Matrix,
    reference: &[f64],
    l: f64,
    ne: f64,
    flags: &Flags,
) -> Vec<Vec<Cell>> {
    if !l.is_finite() {
        return [
            "Pillai's Trace",
            "Wilks' Lambda",
            "Hotelling's Trace",
            "Roy's Largest Root",
        ]
        .map(|label| {
            let mut row = vec![text(label)];
            row.resize(multivariate_columns(flags, false).len(), Cell::Empty);
            row
        })
        .into();
    }
    multivariate_stat_rows(multivariate(sh, se, reference, l, ne), l, flags)
}

fn multivariate_stat_rows(
    stats: Vec<(&'static str, f64, f64, f64, f64, f64)>,
    l: f64,
    flags: &Flags,
) -> Vec<Vec<Cell>> {
    stats
        .into_iter()
        .map(|(stat, value, f, df1, df2, eta)| {
            let ok = l > 0.0 && df1 > 0.0 && df2 > 0.0 && f.is_finite();
            let mut row = vec![
                text(stat),
                number((l > 0.0 && value.is_finite()).then_some(value)),
                number(ok.then_some(f)),
                number(ok.then_some(df1)),
                number(ok.then_some(df2)),
                number(ok.then(|| f_p(f, df1, df2))),
            ];
            if flags.etasq {
                row.push(number(ok.then_some(eta)));
            }
            if flags.opower {
                let lambda = df2 * eta / (1.0 - eta);
                let power = ok.then(|| power_lambda(lambda, df1, df2, flags.alpha));
                row.push(number(ok.then_some(lambda)));
                row.push(number(power));
            }
            row
        })
        .collect()
}

fn multivariate_note(flags: &Flags) -> String {
    format!(
        " F is exact when the smaller of the hypothesis df and the number of variables is 1 (for Wilks' lambda also when it is 2), else approximate; Roy's F is then an upper bound, so its Sig. is a lower bound.{}",
        power_note(flags)
    )
}

/// The smallest eigenvalue of a matrix in correlation form that counts towards its rank.
const RANK_CUT: f64 = 1e-10;

fn has_error_variance(variance: f64, reference: f64) -> bool {
    variance > 0.0 && variance > 1e-12 * reference
}

/// The matrix in correlation form over the variables whose variance is more than a tiny share
/// of `reference`, their own scale (such as the diagonal of their raw sums of squares), with
/// those variables. Rounding noise left in the variance of a variable that is fitted exactly or
/// constant is thus no variance, whatever the units.
fn correlation_form(a: &Matrix, reference: &[f64]) -> (Matrix, Vec<usize>) {
    let kept: Vec<usize> = (0..a.len())
        .filter(|&i| has_error_variance(a[i][i], reference[i]))
        .collect();
    let r = kept
        .iter()
        .map(|&i| {
            kept.iter()
                .map(|&j| a[i][j] / (a[i][i] * a[j][j]).sqrt())
                .collect()
        })
        .collect();
    (r, kept)
}

/// The log determinant of a symmetric matrix and its rank (see `correlation_form`); the log is
/// meaningful only at full rank.
fn log_determinant_and_rank(a: &Matrix, reference: &[f64]) -> (f64, usize) {
    let (r, kept) = correlation_form(a, reference);
    let values: Vec<f64> = crate::matrix::symmetric_eigen(&r)
        .into_iter()
        .map(|(v, _)| v)
        .collect();
    let rank = values.iter().filter(|v| **v > RANK_CUT).count();
    let log_det = values.iter().map(|v| v.ln()).sum::<f64>()
        + kept.iter().map(|&i| a[i][i].ln()).sum::<f64>();
    (log_det, rank)
}

/// Box's M test that the covariance matrices of the dependent variables are equal in the cells
/// of all factors, from the observed cell means. A cell with a singular covariance matrix is
/// left out; None when fewer than two cells remain or the pooled matrix is singular.
fn box_m(d: &Data, design: &str) -> Option<Table> {
    let (m, f, f1, f2) = box_m_stats(d)?;
    let rows = vec![
        vec![text("Box's M"), number(Some(m))],
        vec![text("F"), number(f.is_finite().then_some(f))],
        vec![text("df1"), number(Some(f1))],
        vec![text("df2"), number(f2.is_finite().then_some(f2))],
        vec![
            text("Sig."),
            number((f.is_finite() && f2.is_finite()).then(|| f_p(f, f1, f2))),
        ],
    ];
    Some(table(
        "Box's Test of Equality of Covariance Matrices",
        1,
        plain(&["", "Value"]),
        rows,
        Some(format!(
            "Tests whether the covariance matrix of the dependent variables is the same in every cell. Design: {design}."
        )),
    ))
}

/// Box's M with its F approximation and the two df.
pub(crate) fn box_m_stats(d: &Data) -> Option<(f64, f64, f64, f64)> {
    let r = d.y.first()?.len();
    let mut cells: Vec<Vec<usize>> = d.level.clone();
    cells.sort();
    cells.dedup();
    // the scale cell variances are judged against: each variable's variance over all cases,
    // and at least a tiny share of its raw mean square, so that a constant has none
    let total: f64 = (0..d.rows()).map(|i| d.f[i]).sum();
    let reference: Vec<f64> = (0..r)
        .map(|a| {
            let mean = (0..d.rows()).map(|i| d.f[i] * d.y[i][a]).sum::<f64>() / total;
            let centred = (0..d.rows())
                .map(|i| d.w(i) * (d.y[i][a] - mean).powi(2))
                .sum::<f64>();
            let raw = (0..d.rows())
                .map(|i| d.w(i) * d.y[i][a] * d.y[i][a])
                .sum::<f64>();
            centred.max(1e-10 * raw) / total
        })
        .collect();
    let mut kept: Vec<(f64, Matrix, f64)> = Vec::new();
    for cell in &cells {
        let members: Vec<usize> = (0..d.rows()).filter(|&i| d.level[i] == *cell).collect();
        let n: f64 = members.iter().map(|&i| d.f[i]).sum();
        if n <= 1.0 {
            continue;
        }
        let mean: Vec<f64> = (0..r)
            .map(|a| members.iter().map(|&i| d.f[i] * d.y[i][a]).sum::<f64>() / n)
            .collect();
        let s: Matrix = (0..r)
            .map(|a| {
                (0..r)
                    .map(|b| {
                        members
                            .iter()
                            .map(|&i| d.w(i) * (d.y[i][a] - mean[a]) * (d.y[i][b] - mean[b]))
                            .sum::<f64>()
                            / (n - 1.0)
                    })
                    .collect()
            })
            .collect();
        let (log_det, rank) = log_determinant_and_rank(&s, &reference);
        if rank == r {
            kept.push((n, s, log_det));
        }
    }
    let g = kept.len() as f64;
    let n: f64 = kept.iter().map(|k| k.0).sum();
    if g < 2.0 || n <= g {
        return None;
    }
    let pooled: Matrix = (0..r)
        .map(|a| {
            (0..r)
                .map(|b| kept.iter().map(|k| (k.0 - 1.0) * k.1[a][b]).sum::<f64>() / (n - g))
                .collect()
        })
        .collect();
    let (log_det, rank) = log_determinant_and_rank(&pooled, &reference);
    if rank < r {
        return None;
    }
    let m = (n - g) * log_det - kept.iter().map(|k| (k.0 - 1.0) * k.2).sum::<f64>();
    let r = r as f64;
    let f1 = (g - 1.0) * r * (r + 1.0) / 2.0;
    let inverse_sum: f64 = kept.iter().map(|k| 1.0 / (k.0 - 1.0)).sum::<f64>() - 1.0 / (n - g);
    let square_sum: f64 =
        kept.iter().map(|k| 1.0 / (k.0 - 1.0).powi(2)).sum::<f64>() - 1.0 / (n - g).powi(2);
    let rho = 1.0 - (2.0 * r * r + 3.0 * r - 1.0) / (6.0 * (r + 1.0) * (g - 1.0)) * inverse_sum;
    let tau = (r - 1.0) * (r + 2.0) / (6.0 * (g - 1.0)) * square_sum;
    let f2 = (f1 + 2.0) / (tau - (1.0 - rho).powi(2)).abs();
    let gamma = (rho - f1 / f2) / f1;
    Some((m, gamma * m, f1, f2))
}

/// Residual SSCP Matrix (sums of squares and cross-products, covariance, correlation) and
/// Bartlett's test of sphericity of the residual covariance matrix.
fn residual_tables(fit: &Fit, names: &[String], design: &str) -> Vec<Table> {
    let dfe = fit.df_error();
    let s = &fit.s;
    let mut columns = plain(&["", ""]);
    columns.extend(names.iter().map(|n| (String::new(), n.clone())));
    let mut rows = Vec::new();
    let scaled = |f: &dyn Fn(usize, usize) -> f64| -> Matrix {
        (0..s.len())
            .map(|a| (0..s.len()).map(|b| s[a][b] / f(a, b)).collect())
            .collect()
    };
    let blocks = [
        ("Sum-of-Squares and Cross-Products", s.clone()),
        ("Covariance", scaled(&|_, _| dfe)),
        ("Correlation", {
            // a dependent with no residual variance has no correlation
            let (_, kept) = correlation_form(s, &fit.raw());
            let mut c = scaled(&|a, b| (s[a][a] * s[b][b]).sqrt());
            for (a, row) in c.iter_mut().enumerate() {
                for (b, v) in row.iter_mut().enumerate() {
                    if !kept.contains(&a) || !kept.contains(&b) {
                        *v = f64::NAN;
                    }
                }
            }
            c
        }),
    ];
    for (block, m) in blocks {
        for (a, (name, values)) in names.iter().zip(&m).enumerate() {
            let mut row = vec![
                if a == 0 { text(block) } else { Cell::Empty },
                text(name.clone()),
            ];
            row.extend(
                values
                    .iter()
                    .map(|v| number(Some(*v).filter(|v| v.is_finite()))),
            );
            rows.push(row);
        }
    }
    let residual = table("Residual SSCP Matrix", 2, columns, rows, None);
    let (w, chi, df, sig) = mauchly(s, dfe, &fit.raw());
    // mauchly gives no chi-square for a singular matrix; W itself may underflow to 0
    let fine = chi.is_finite();
    let rows = vec![
        // a singular residual SSCP gives a ratio of 0 but no chi-square
        vec![
            text("Likelihood Ratio"),
            number((trace(s) > 0.0).then(|| {
                if w > 0.0 {
                    (fit.n / 2.0 * w.ln()).exp()
                } else {
                    0.0
                }
            })),
        ],
        vec![text("Approx. Chi-Square"), number(fine.then_some(chi))],
        vec![text("df"), number(Some(df))],
        vec![text("Sig."), number(fine.then_some(sig))],
    ];
    let bartlett = table(
        "Bartlett's Test of Sphericity",
        1,
        plain(&["", "Value"]),
        rows,
        Some(format!(
            "Tests whether the residual covariance matrix is a multiple of the identity matrix. Design: {design}."
        )),
    );
    vec![residual, bartlett]
}

/// Between-Subjects SSCP Matrix: the hypothesis SSCP of every effect and the error SSCP.
fn sscp_table(fit: &Fit, sscp: &[(Matrix, f64)], names: &[String], sstype: u8) -> Table {
    let r = names.len();
    let mut columns = plain(&["", "", ""]);
    columns.extend(names.iter().map(|n| (String::new(), n.clone())));
    let mut rows = Vec::new();
    let blocks = fit
        .effects
        .iter()
        .zip(sscp)
        .map(|(e, (m, _))| ("Hypothesis", e.label.as_str(), m))
        .chain(std::iter::once(("Error", "", &fit.s)));
    let mut previous = "";
    for (kind, label, m) in blocks {
        for a in 0..r {
            let mut row = vec![
                if a == 0 && kind != previous {
                    text(kind)
                } else {
                    Cell::Empty
                },
                if a == 0 { text(label) } else { Cell::Empty },
                text(names[a].clone()),
            ];
            row.extend((0..r).map(|b| number(Some(m[a][b]))));
            rows.push(row);
        }
        previous = kind;
    }
    table(
        "Between-Subjects SSCP Matrix",
        3,
        columns,
        rows,
        Some(format!("Based on Type {} Sum of Squares.", roman(sstype))),
    )
}

/// The M matrix of MMATRIX (one row per dependent) with the names of its columns.
fn m_matrix(command: &Glm, dependents: &[String]) -> Result<Option<(Matrix, Vec<String>)>, Error> {
    let Some(columns) = &command.mmatrix else {
        return Ok(None);
    };
    let r = dependents.len();
    let mut m = vec![vec![0.0; columns.len()]; r];
    let mut names = Vec::new();
    for (c, column) in columns.iter().enumerate() {
        if column.entries.len() > 1 && column.entries.iter().any(|(n, _)| n.is_none()) {
            return Err(Error(
                "ALL in MMATRIX gives a whole column; end the column with ';' before naming dependents"
                    .into(),
            ));
        }
        for (name, values) in &column.entries {
            match name {
                Some(name) => {
                    let Some(j) = dependents.iter().position(|d| d.eq_ignore_ascii_case(name))
                    else {
                        return Err(Error(format!(
                            "MMATRIX names {name}, which is not a dependent variable"
                        )));
                    };
                    let twice = column
                        .entries
                        .iter()
                        .filter(|(n, _)| n.as_ref().is_some_and(|n| n.eq_ignore_ascii_case(name)))
                        .count()
                        > 1;
                    if twice {
                        return Err(Error(format!("MMATRIX names {name} twice in one column")));
                    }
                    m[j][c] = values[0];
                }
                None if values.len() == r => {
                    for (row, v) in m.iter_mut().zip(values) {
                        row[c] = *v;
                    }
                }
                None => {
                    return Err(Error(format!(
                        "ALL in MMATRIX needs {r} values, one per dependent variable, but has {}",
                        values.len()
                    )));
                }
            }
        }
        let name = column
            .label
            .clone()
            .unwrap_or_else(|| format!("T{}", c + 1));
        if m.iter().all(|row| row[c] == 0.0) {
            return Err(Error(format!(
                "MMATRIX column {name} has no coefficient other than 0"
            )));
        }
        names.push(name);
    }
    Ok(Some((m, names)))
}

impl Engine {
    /// The multivariate model: several dependent variables without WSFACTOR.
    #[allow(clippy::too_many_arguments)]
    fn multivariate_model(
        &mut self,
        command: &Glm,
        d: &Data,
        effects: Vec<Effect>,
        dependents: &[String],
        texts: &[String],
        cases: usize,
        label_of: &dyn Fn(usize, usize) -> String,
        warnings: &mut Vec<String>,
    ) -> Result<Vec<Table>, Error> {
        let flags = flags_of(command);
        let given_m = m_matrix(command, dependents)?;
        if !command.tests.is_empty() {
            return Err(Error(format!(
                "{}: TEST is valid only for univariate analyses, and {} dependent variables are given",
                command.command,
                dependents.len()
            )));
        }
        if command.print.mmatrix && given_m.is_none() {
            warnings.push(
                "PRINT TEST(MMATRIX) shows the M matrix of MMATRIX, which is not given".into(),
            );
        }
        let fit = Fit::new_centered(d, effects.clone(), &d.y, command.eps);
        // each dependent alone gives the univariate tables
        let parts: Vec<(Data, Fit)> = (0..texts.len())
            .map(|j| {
                let dj = d.only(j);
                let fj = Fit::new_centered(&dj, effects.clone(), &dj.y, command.eps);
                (dj, fj)
            })
            .collect();
        let dfe = fit.df_error();
        let design = fit
            .effects
            .iter()
            .map(|e| e.label.clone())
            .collect::<Vec<_>>()
            .join(" + ");
        let mut out = Vec::new();
        if !d.factors.is_empty() {
            out.push(between_factors(d));
        }
        if command.print.descriptive {
            for (j, dep) in texts.iter().enumerate() {
                out.push(descriptive_table(d, j, dep, label_of));
            }
        }
        if command.print.homogeneity {
            match box_m(d, &design) {
                Some(t) => out.push(t),
                None => warnings.push(
                    "Box's M test needs two cells or more whose covariance matrix is not singular"
                        .into(),
                ),
            }
        }
        let tests = effect_tests(&fit, d, command.sstype, command.print.lmatrix, warnings);
        let reference = fit.raw();
        let mut rows = Vec::new();
        for (e, (sh, l)) in fit.effects.iter().zip(&tests.sscp) {
            for (i, mut row) in multivariate_rows(sh, &fit.s, &reference, *l, dfe, &flags)
                .into_iter()
                .enumerate()
            {
                row.insert(
                    0,
                    if i == 0 {
                        text(e.label.clone())
                    } else {
                        Cell::Empty
                    },
                );
                rows.push(row);
            }
        }
        out.push(table(
            "Multivariate Tests",
            2,
            multivariate_columns(&flags, true),
            rows,
            Some(format!("Design: {design}.{}", multivariate_note(&flags))),
        ));
        if command.print.homogeneity {
            let tables: Option<Vec<Table>> = parts.iter().map(|(dj, fj)| levene(dj, fj)).collect();
            match tables {
                Some(tables) => out.push(merge(tables, texts, false, "Dependent Variable")),
                None => warnings.push("Levene's test needs at least one factor".into()),
            }
        }
        let (tables, r2): (Vec<Table>, Vec<String>) = parts
            .iter()
            .map(|(dj, fj)| {
                let single = effect_sscp(fj, dj, command.sstype, warnings);
                between_subjects(command, dj, fj, &flags, &single)
            })
            .unzip();
        let mut between = merge(tables, texts, true, "Dependent Variable");
        between.caption = Some(format!(
            "Type {} sums of squares. {}.{}",
            roman(command.sstype),
            texts
                .iter()
                .zip(&r2)
                .map(|(n, r)| format!("{n}: {r}"))
                .collect::<Vec<_>>()
                .join("; "),
            power_note(&flags)
        ));
        out.push(between);
        if command.print.parameter {
            let tables = parts
                .iter()
                .zip(texts)
                .map(|((dj, fj), dep)| {
                    parameter_table(command, dj, fj, dep, &flags, fj.s[0][0] / dfe, dfe)
                })
                .collect();
            out.push(merge(tables, texts, false, "Dependent Variable"));
        }
        // the design is the same for every dependent: the matrices of the first one
        if let Some((d0, f0)) = parts.first() {
            out.extend(design_matrix_tables(command, d0, f0, &tests.automatic));
        }
        if command.print.lof {
            let tables = parts
                .iter()
                .zip(texts)
                .map(|((dj, fj), dep)| lack_of_fit(dj, fj, dep, &flags))
                .collect();
            out.push(merge(tables, texts, true, "Dependent Variable"));
        }
        for ((dj, fj), dep) in parts.iter().zip(texts) {
            out.extend(heteroskedasticity_tests(command, dj, fj, dep, warnings)?);
        }
        if command.print.sscp {
            out.push(sscp_table(&fit, &tests.sscp, texts, command.sstype));
        }
        if command.print.rsscp {
            out.extend(residual_tables(&fit, texts, &design));
        }
        if let (true, Some((m, names))) = (command.print.mmatrix, &given_m) {
            out.push(m_matrix_table(texts, m, names));
        }
        out.extend(custom_hypotheses(
            command,
            d,
            &fit,
            (given_m.as_ref(), None),
            texts,
            &flags,
            warnings,
        )?);
        for ((dj, fj), dep) in parts.iter().zip(texts) {
            out.extend(means_and_posthoc(
                command, dj, fj, dep, &flags, label_of, warnings,
            )?);
        }
        for e in &command.emmeans {
            out.extend(emmeans_multivariate_tests(d, &fit, e, &flags, label_of)?);
        }
        for ((dj, fj), dep) in parts.iter().zip(texts) {
            let charts = plots(command, dj, fj, dep, label_of)?;
            self.charts.extend(charts);
        }
        if !command.save.is_empty() {
            for (j, ((dj, fj), name)) in parts.iter().zip(dependents).enumerate() {
                self.save_glm(command, dj, fj, (j, name), cases)?;
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod levene_tests {
    use super::levene_of;

    /// Three groups of absolute deviations, times `unit`.
    fn groups(unit: f64) -> Vec<Vec<(f64, f64)>> {
        [
            vec![0.5, 1.5, 2.5, 0.2],
            vec![3.0, 0.1, 4.2, 1.1, 0.7],
            vec![0.9, 2.2, 0.3],
        ]
        .iter()
        .map(|g| g.iter().map(|z| (z * unit, 1.0)).collect())
        .collect()
    }

    /// The deviations of a response in units of 1E150 or 1E-150 overflow or vanish when
    /// squared; the statistic is the one of the plain units.
    #[test]
    fn the_levene_statistic_does_not_depend_on_the_unit() {
        let plain = levene_of(&groups(1.0));
        assert!(plain.0.is_finite() && plain.0 > 0.0);
        for unit in [1e150, 1e-150, 1e300, 1e-300] {
            let got = levene_of(&groups(unit));
            for (a, b) in [
                (got.0, plain.0),
                (got.1, plain.1),
                (got.2, plain.2),
                (got.3, plain.3),
            ] {
                assert!((a - b).abs() <= 1e-9 * b.abs(), "{unit}: {a} against {b}");
            }
        }
    }

    /// EXAMINE's test of homogeneity of variance of a response in units of 1E150 and 1E-150.
    #[test]
    fn examine_gives_finite_levene_tests_at_any_unit() {
        for unit in ["1E150", "1E-150"] {
            let source = format!(
                "DATA LIST FREE /g y.\nBEGIN DATA\n1 4.5\n1 6.1\n1 5.2\n1 7.7\n2 3.1\n2 9.4\n2 5.5\n2 2.2\n3 8.8\n3 6.6\n3 7.1\n3 5.9\nEND DATA.\n\
                 COMPUTE y = y * {unit}.\nEXAMINE y BY g /PLOT=SPREADLEVEL."
            );
            let result = crate::session::Session::default()
                .run(&source, None)
                .unwrap();
            let table = result
                .commands
                .iter()
                .flat_map(|c| &c.tables)
                .find(|t| t.title == "Test of Homogeneity of Variance")
                .unwrap();
            let mut numbers = 0;
            for row in &table.rows {
                for cell in row {
                    if let crate::Cell::Number(n) = cell {
                        assert!(n.is_finite(), "{unit}: {row:?}");
                        numbers += 1;
                    }
                }
            }
            assert!(numbers > 0, "{unit}: no number in the table");
        }
    }
}

#[cfg(test)]
mod round3_tests {
    use super::round3;

    #[test]
    fn a_small_negative_value_shows_without_a_minus_sign() {
        assert_eq!(round3(-0.0004), "0.000");
        assert_eq!(round3(-0.0006), "-0.001");
        assert_eq!(round3(0.5), "0.500");
        assert_eq!(round3(f64::NAN), ".");
    }
}
