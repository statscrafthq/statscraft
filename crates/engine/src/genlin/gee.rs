//! GENLIN REPEATED: generalized estimating equations.
//!
//! Rules from the Command Syntax Reference and the Algorithms manual (GENLIN), in our words:
//! - Subjects. With SORT=YES the cases that share the values of the SUBJECT variables make one
//!   subject. WITHINSUBJECT orders its measurements: each distinct combination of its values
//!   (over all subjects, ascending) is one position, and a position a subject lacks is a missing
//!   measurement. Without WITHINSUBJECT the cases of a subject keep their file order, so any
//!   missing ones count as the last. With SORT=NO every run of equal SUBJECT values in file
//!   order is a subject of its own and WITHINSUBJECT is ignored with a warning.
//! - The working correlation matrix R has a row per position. It is estimated from the Pearson
//!   residuals r = (y - mu) sqrt(w / V(mu)), w the prior weight: the mean product of the
//!   residual pairs of a subject (EXCHANGEABLE: all pairs; AR(1): pairs one position apart, R
//!   then the power of the distance; MDEPENDENT(m): pairs j apart for each j up to m, which is
//!   cut to the dimension less 1; UNSTRUCTURED: each pair of positions on its own), divided by
//!   the scale moment sum f r^2 / N', N' the measurements counted with their frequencies. With
//!   ADJUSTCORR=YES each count in a denominator loses the number of parameters, if it is larger.
//!   An estimate that is not positive definite is pulled toward the identity, (R + cI) / (1 + c);
//!   a FIXED matrix that is not positive definite is an error.
//! - Fitting starts at the estimates of the model without REPEATED. Each iteration is a Fisher
//!   step on sum f D' V^-1 (y - mu) = 0 with V = phi A^1/2 R A^1/2, A the variance function over
//!   the prior weight, D the derivative of the means. R is estimated at the start and again after
//!   every UPDATECORR iterations (0: never again). With SCALE=MLE the scale of the first fit is
//!   replaced by the Pearson moment after every iteration; any other scale keeps the value of the first fit, and so does a
//!   negative binomial k. A step that gives a case an invalid mean is halved.
//! - The iterations stop when the largest change of an estimate (absolute or relative) is below
//!   PCONVERGE (a full step only) and s' H^-1 s is below HCONVERGE, each when above 0. When HCONVERGE is 0, the
//!   last s' H^-1 s is held against 1E-4 and a warning says when it is above.
//! - The model-based covariance is H^-1, H = sum f D' V^-1 D; the robust one is
//!   H^-1 (sum f D' V^-1 e e' V^-1 D) H^-1 with e the residuals of a subject.
//! - QIC = -2 Q + 2 trace(H_I C) and QICC = -2 Q + 2 p: Q is the quasi-likelihood under
//!   independence at the estimates (full or kernel as LIKELIHOOD says), at a scale fixed on
//!   CRITERIA or else 1; H_I is H of the independent structure at its solution (the estimates of
//!   the first fit) and at that same scale; C is the robust covariance.

use super::{Cases, Family, link_d1, link_inverse, mat_vec, mu_valid, variance};
use crate::crosstabs::Key;
use crate::glm::ginverse_scaled;
use crate::matrix::{Matrix, multiply, symmetric_eigen};
use crate::restructure::compare_keys as compare;
use statscraft_syntax::{GenlinCorrelation, GenlinLink, GenlinTolerance};
use std::collections::HashMap;

/// The subjects of a fit.
pub(super) struct Subjects {
    /// The rows of the fit of each subject with their positions (0-based), in position order.
    pub(super) members: Vec<Vec<(usize, usize)>>,
    /// The number of positions: the dimension of the working correlation matrix.
    pub(super) dim: usize,
    /// The WITHINSUBJECT values of each position, when they set the positions.
    pub(super) positions: Vec<Vec<Key>>,
}

/// The value combinations of a list of rows or cases.
type Keys = [Vec<Key>];

/// The largest working correlation matrix: its dimension squared is held in memory.
const MAX_DIMENSION: usize = 200;

/// The most patterns of positions whose inverses `parts` keeps.
const CACHED: usize = 64;

/// A working correlation matrix whose smallest eigenvalue is at most this counts as not positive
/// definite: a nearly singular one would lose positions in the inverses of the subjects.
const SINGULAR: f64 = 1e-6;

fn smallest_eigenvalue(m: &Matrix) -> f64 {
    symmetric_eigen(m)
        .iter()
        .map(|(v, _)| *v)
        .fold(f64::INFINITY, f64::min)
}

/// What the working correlation matrix was changed to so that it is positive definite.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Adjusted {
    No,
    /// Pulled toward the identity, (R + cI) / (1 + c).
    Ridge,
    /// An AR(1) correlation above 0.999 in size cut to 0.999.
    Clamp,
}

/// Groups the rows of the fit (in file order) into subjects. `subject` holds the values of each
/// row; `within` those of each row and those of every case with valid subject and within values,
/// which set the positions.
pub(super) fn subjects(
    subject: &[Vec<Key>],
    within: Option<(&Keys, &Keys)>,
    sort: bool,
) -> Result<Subjects, String> {
    let n = subject.len();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    if sort {
        let mut order: Vec<usize> = (0..n).collect();
        // stable: without WITHINSUBJECT the file order stays within a subject
        order.sort_by(|a, b| compare(&subject[*a], &subject[*b]));
        for (at, &r) in order.iter().enumerate() {
            if at == 0 || compare(&subject[order[at - 1]], &subject[r]).is_ne() {
                groups.push(Vec::new());
            }
            groups.last_mut().expect("a group").push(r);
        }
    } else {
        for r in 0..n {
            if r == 0 || compare(&subject[r - 1], &subject[r]).is_ne() {
                groups.push(Vec::new());
            }
            groups.last_mut().expect("a group").push(r);
        }
    }
    let (within, every) = match within {
        Some((w, every)) => (Some(w), every),
        None => (None, &[][..]),
    };
    let mut positions: Vec<Vec<Key>> = every.to_vec();
    positions.sort_by(|a, b| compare(a, b));
    positions.dedup_by(|a, b| compare(a, b).is_eq());
    let mut members = Vec::with_capacity(groups.len());
    for g in groups {
        let mut m: Vec<(usize, usize)> = match within {
            Some(w) => g
                .iter()
                .map(|&r| {
                    let p = positions
                        .binary_search_by(|k| compare(k, &w[r]))
                        .expect("a position");
                    (r, p)
                })
                .collect(),
            None => g.iter().enumerate().map(|(p, &r)| (r, p)).collect(),
        };
        m.sort_by_key(|&(_, p)| p);
        if m.windows(2).any(|w| w[0].1 == w[1].1) {
            return Err(
                "GENLIN: REPEATED: two cases of one subject have the same WITHINSUBJECT values"
                    .into(),
            );
        }
        members.push(m);
    }
    let dim = if within.is_some() {
        positions.len()
    } else {
        members.iter().map(Vec::len).max().unwrap_or(0)
    };
    if dim > MAX_DIMENSION {
        return Err(format!(
            "GENLIN: REPEATED: the working correlation matrix would have dimension {dim}; at most {MAX_DIMENSION} measurements per subject (or WITHINSUBJECT values) are supported"
        ));
    }
    Ok(Subjects {
        members,
        dim,
        positions,
    })
}

/// What the fit needs besides the cases.
pub(super) struct Settings<'a> {
    pub(super) family: Family,
    pub(super) link: GenlinLink,
    pub(super) k: f64,
    pub(super) correlation: &'a GenlinCorrelation,
    pub(super) adjust: bool,
    /// SCALE=MLE: the scale follows the Pearson residuals.
    pub(super) update_scale: bool,
    pub(super) maxiterations: u32,
    pub(super) pconverge: GenlinTolerance,
    pub(super) hconverge: f64,
    pub(super) updatecorr: u32,
    pub(super) singular: f64,
}

impl<'a> Settings<'a> {
    /// The settings of REPEATED `r` for a fit of `family` and `link` at the negative binomial k.
    pub(super) fn of(
        r: &'a statscraft_syntax::GenlinRepeated,
        (family, link, k): (Family, GenlinLink, f64),
        update_scale: bool,
        singular: f64,
    ) -> Self {
        Settings {
            family,
            link,
            k,
            correlation: &r.correlation,
            adjust: r.adjust,
            update_scale,
            maxiterations: r.maxiterations,
            pconverge: r.pconverge,
            hconverge: r.hconverge,
            updatecorr: r.updatecorr,
            singular,
        }
    }
}

pub(super) struct GeeFit {
    pub(super) beta: Vec<f64>,
    pub(super) mu: Vec<f64>,
    pub(super) phi: f64,
    pub(super) r: Matrix,
    pub(super) model: Matrix,
    pub(super) robust: Matrix,
    pub(super) converged: bool,
    /// No shortened step kept every mean valid; the iterations stopped there.
    pub(super) halving_failed: bool,
    pub(super) hessian_ok: bool,
    /// How the final estimated matrix was made positive definite.
    pub(super) adjusted: Adjusted,
    /// Original coefficients at the start and after every accepted iteration.
    pub(super) history: Vec<Vec<f64>>,
    /// The last generalized score and the information the model-based covariance inverts.
    pub(super) score: Vec<f64>,
    pub(super) information: Matrix,
}

fn means(c: &Cases, x: &[Vec<f64>], set: &Settings, beta: &[f64]) -> Option<Vec<f64>> {
    (0..c.n())
        .map(|i| {
            let eta = super::dot(&x[i], beta) + c.offset[i];
            let mu = link_inverse(set.link, eta, set.k);
            mu_valid(set.family, mu).then_some(mu)
        })
        .collect()
}

/// The Pearson residual of every row.
fn residuals(c: &Cases, set: &Settings, mu: &[f64]) -> Vec<f64> {
    (0..c.n())
        .map(|i| (c.y[i] - mu[i]) * (c.a(i) / variance(set.family, mu[i], set.k)).sqrt())
        .collect()
}

/// A count of a denominator less the parameters with ADJUSTCORR=YES, when it is larger.
fn adjusted(set: &Settings, count: f64, px: usize) -> f64 {
    let px = px as f64;
    if set.adjust && count > px {
        count - px
    } else {
        count
    }
}

/// The scale moment sum f r^2 / N', N' less the parameters with ADJUSTCORR=YES when larger.
fn moment(c: &Cases, s: &Subjects, set: &Settings, px: usize, r: &[f64]) -> f64 {
    let n_prime: f64 = s.members.iter().map(|m| c.f[m[0].0] * m.len() as f64).sum();
    (0..c.n()).map(|i| c.f[i] * r[i] * r[i]).sum::<f64>() / adjusted(set, n_prime, px)
}

/// The working correlation matrix at the means `mu`, the scale moment, and whether the matrix
/// had to be moved toward the identity to be positive definite.
fn estimate(
    c: &Cases,
    s: &Subjects,
    set: &Settings,
    px: usize,
    mu: &[f64],
) -> Result<(Matrix, f64, Adjusted), String> {
    let t = s.dim;
    let adj = |den: f64| adjusted(set, den, px);
    let r = residuals(c, set, mu);
    // the divisor of every correlation estimate, also when the model's scale is fixed
    let phi = moment(c, s, set, px, &r);
    let mut m: Matrix = (0..t)
        .map(|u| (0..t).map(|v| f64::from(u8::from(u == v))).collect())
        .collect();
    match set.correlation {
        GenlinCorrelation::Independent => return Ok((m, phi, Adjusted::No)),
        GenlinCorrelation::Fixed(list) => {
            if t < 2 {
                return Err(
                    "GENLIN: REPEATED: the working correlation matrix has dimension 1, with no correlation to fix; use CORRTYPE=INDEPENDENT".into(),
                );
            }
            if list.len() != t * (t - 1) / 2 {
                return Err(format!(
                    "GENLIN: REPEATED: CORRTYPE=FIXED gives {} correlations; the working correlation matrix has dimension {t}, so it needs {}",
                    list.len(),
                    t * (t - 1) / 2
                ));
            }
            // the lower triangle row by row
            let below = (1..t).flat_map(|u| (0..u).map(move |v| (u, v)));
            for ((u, v), value) in below.zip(list) {
                m[u][v] = *value;
                m[v][u] = *value;
            }
            if smallest_eigenvalue(&m) <= SINGULAR {
                return Err(
                    "GENLIN: REPEATED: the FIXED working correlation matrix is not positive definite"
                        .into(),
                );
            }
            return Ok((m, phi, Adjusted::No));
        }
        _ => {}
    }
    // the sums of residual products and the numbers of pairs at positions u < v
    let mut sums = vec![vec![0.0; t]; t];
    let mut counts = vec![vec![0.0; t]; t];
    for m in &s.members {
        let f = c.f[m[0].0];
        for (at, &(i, u)) in m.iter().enumerate() {
            for &(j, v) in &m[at + 1..] {
                sums[u][v] += f * r[i] * r[j];
                counts[u][v] += f;
            }
        }
    }
    let ratio = |num: f64, den: f64| {
        let v = num / adj(den) / phi;
        if den > 0.0 && v.is_finite() { v } else { 0.0 }
    };
    let pair = |u: usize, v: usize| (sums[u][v], counts[u][v]);
    let lag = |j: usize| -> f64 {
        let (num, den) = (0..t - j)
            .map(|u| pair(u, u + j))
            .fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        ratio(num, den)
    };
    // the smallest eigenvalue where it has a closed form
    let mut smallest = None;
    match set.correlation {
        GenlinCorrelation::Independent | GenlinCorrelation::Fixed(_) => {
            unreachable!("returned above")
        }
        GenlinCorrelation::Exchangeable => {
            let num: f64 = sums.iter().flatten().sum();
            let den: f64 = counts.iter().flatten().sum();
            let alpha = ratio(num, den);
            for (u, row) in m.iter_mut().enumerate() {
                for (v, cell) in row.iter_mut().enumerate() {
                    if u != v {
                        *cell = alpha;
                    }
                }
            }
            smallest = Some((1.0 - alpha).min(1.0 + (t as f64 - 1.0) * alpha));
        }
        GenlinCorrelation::Ar1 => {
            let estimate = if t > 1 { lag(1) } else { 0.0 };
            // a power matrix is positive definite only for |alpha| < 1
            // near 1 the matrix is nearly singular: its smallest eigenvalue is about (1 - a) / (1 + a)
            let alpha = estimate.clamp(-0.999, 0.999);
            let adjusted = if alpha == estimate {
                Adjusted::No
            } else {
                Adjusted::Clamp
            };
            return Ok((ar1(t, alpha), phi, adjusted));
        }
        GenlinCorrelation::MDependent(order) => {
            let order = (*order as usize).min(t.saturating_sub(1));
            for j in 1..=order {
                let alpha = lag(j);
                for u in 0..t - j {
                    m[u][u + j] = alpha;
                    m[u + j][u] = alpha;
                }
            }
        }
        GenlinCorrelation::Unstructured => {
            for (u, v) in (0..t).flat_map(|u| (u + 1..t).map(move |v| (u, v))) {
                let (num, den) = pair(u, v);
                let alpha = ratio(num, den);
                m[u][v] = alpha;
                m[v][u] = alpha;
            }
        }
    }
    let smallest = smallest.unwrap_or_else(|| smallest_eigenvalue(&m));
    if smallest > SINGULAR {
        return Ok((m, phi, Adjusted::No));
    }
    // the ridge that leaves 0.01 as the smallest eigenvalue
    let ridge = (0.01 - smallest) / 0.99;
    for (u, row) in m.iter_mut().enumerate() {
        for (v, cell) in row.iter_mut().enumerate() {
            *cell = (*cell + if u == v { ridge } else { 0.0 }) / (1.0 + ridge);
        }
    }
    Ok((m, phi, Adjusted::Ridge))
}

fn ar1(t: usize, alpha: f64) -> Matrix {
    (0..t)
        .map(|u| (0..t).map(|v| alpha.powi(u.abs_diff(v) as i32)).collect())
        .collect()
}

/// The estimating equations s, H and the middle of the robust covariance at the means `mu`.
#[allow(clippy::too_many_arguments)]
fn parts(
    c: &Cases,
    x: &[Vec<f64>],
    s: &Subjects,
    set: &Settings,
    mu: &[f64],
    r: &Matrix,
    phi: f64,
    inverses: &mut HashMap<Vec<usize>, Matrix>,
) -> (Vec<f64>, Matrix, Matrix) {
    let q = x.first().map_or(0, Vec::len);
    let mut score = vec![0.0; q];
    let mut h = vec![vec![0.0; q]; q];
    let mut meat = vec![vec![0.0; q]; q];
    for m in &s.members {
        let n = m.len();
        let f = c.f[m[0].0];
        let pattern: Vec<usize> = m.iter().map(|&(_, u)| u).collect();
        let invert = || {
            let sub: Matrix = m
                .iter()
                .map(|&(_, u)| m.iter().map(|&(_, v)| r[u][v]).collect())
                .collect();
            ginverse_scaled(&sub, 1e-12).0
        };
        // shortcut: at most CACHED patterns are kept, so many distinct patterns do not fill memory
        let own;
        let inverse = if inverses.contains_key(&pattern) || inverses.len() < CACHED {
            &*inverses.entry(pattern).or_insert_with(invert)
        } else {
            own = invert();
            &own
        };
        let root: Vec<f64> = m
            .iter()
            .map(|&(i, _)| (variance(set.family, mu[i], set.k) / c.a(i)).sqrt())
            .collect();
        // the rows of D
        let d: Vec<Vec<f64>> = m
            .iter()
            .map(|&(i, _)| {
                let g = 1.0 / link_d1(set.link, mu[i], set.k);
                x[i].iter().map(|v| v * g).collect()
            })
            .collect();
        let e: Vec<f64> = m.iter().map(|&(i, _)| c.y[i] - mu[i]).collect();
        let w = |a: usize, b: usize| inverse[a][b] / (phi * root[a] * root[b]);
        let mut g = vec![0.0; q];
        for a in 0..n {
            let mut we = 0.0;
            let mut wd = vec![0.0; q];
            for b in 0..n {
                let wab = w(a, b);
                we += wab * e[b];
                for (t, v) in wd.iter_mut().enumerate() {
                    *v += wab * d[b][t];
                }
            }
            for j in 0..q {
                g[j] += d[a][j] * we;
                for l in 0..q {
                    h[j][l] += f * d[a][j] * wd[l];
                }
            }
        }
        for j in 0..q {
            score[j] += f * g[j];
            for l in 0..q {
                meat[j][l] += f * g[j] * g[l];
            }
        }
    }
    (score, h, meat)
}

/// H of the independent structure at `beta` and the scale `phi`: sum f D' A^-1 D / phi.
pub(super) fn independent_information(
    c: &Cases,
    x: &[Vec<f64>],
    set: &Settings,
    beta: &[f64],
    phi: f64,
) -> Option<Matrix> {
    let mu = means(c, x, set, beta)?;
    let q = beta.len();
    let mut h = vec![vec![0.0; q]; q];
    for (i, row) in x.iter().enumerate().take(c.n()) {
        let g = link_d1(set.link, mu[i], set.k);
        let w = c.f[i] * c.a(i) / (phi * variance(set.family, mu[i], set.k) * g * g);
        for (j, out) in h.iter_mut().enumerate() {
            for (l, v) in out.iter_mut().enumerate() {
                *v += w * row[j] * row[l];
            }
        }
    }
    Some(h)
}

/// Fits the generalized estimating equations from `beta0` and the scale `phi0`; `parameters` is
/// the number of parameters of the model that ADJUSTCORR takes off the counts (the width of `x`,
/// except under a constraint, which keeps the parameters of the whole model).
pub(super) fn fit(
    c: &Cases,
    x: &[Vec<f64>],
    s: &Subjects,
    set: &Settings,
    (beta0, phi0): (&[f64], f64),
    parameters: usize,
    to_original: Option<&Matrix>,
) -> Result<GeeFit, String> {
    let q = beta0.len();
    let failed =
        || "GENLIN: REPEATED: the estimating equations give a case an invalid mean".to_string();
    let mut beta = beta0.to_vec();
    let mut mu = means(c, x, set, &beta).ok_or_else(failed)?;
    let (mut r, _, mut adjusted) = estimate(c, s, set, parameters, &mu)?;
    // the scale of the first fit; with SCALE=MLE each iteration replaces it by the moment
    let mut phi = phi0;
    // the inverse of R over the positions of a subject, once per pattern while R stays
    let mut inverses: HashMap<Vec<usize>, Matrix> = HashMap::new();
    let (mut score, mut h, mut meat) = parts(c, x, s, set, &mu, &r, phi, &mut inverses);
    let mut inverse = ginverse_scaled(&h, set.singular).0;
    let quadratic =
        |score: &[f64], inverse: &Matrix| super::dot(score, &mat_vec(inverse, score)).abs();
    let mut converged = set.maxiterations == 0 || q == 0;
    let mut halving_failed = false;
    let original = |b: &[f64]| to_original.map_or_else(|| b.to_vec(), |m| mat_vec(m, b));
    let mut history = vec![original(&beta)];
    for iteration in 1..=set.maxiterations {
        if q == 0 {
            break;
        }
        // a step that gives a case an invalid mean is halved
        let step = mat_vec(&inverse, &score);
        let mut size = 1.0;
        let found = loop {
            let next: Vec<f64> = beta.iter().zip(&step).map(|(b, d)| b + size * d).collect();
            if let Some(m) = means(c, x, set, &next) {
                break Some((next, m));
            }
            size /= 2.0;
            if size < 1e-9 {
                break None;
            }
        };
        let Some((next, next_mu)) = found else {
            halving_failed = true;
            break;
        };
        mu = next_mu;
        // the independent and the fixed structure have nothing to estimate again
        let estimated = !matches!(
            set.correlation,
            GenlinCorrelation::Independent | GenlinCorrelation::Fixed(_)
        );
        let update = estimated && set.updatecorr > 0 && iteration % set.updatecorr == 0;
        if update {
            let (nr, m, now) = estimate(c, s, set, parameters, &mu)?;
            r = nr;
            adjusted = now;
            inverses.clear();
            if set.update_scale {
                phi = m;
            }
        } else if set.update_scale {
            phi = moment(c, s, set, parameters, &residuals(c, set, &mu));
        }
        let coefficients = original(&next);
        let change = super::largest_change(
            history.last().unwrap(),
            &coefficients,
            set.pconverge.relative,
        );
        beta = next;
        history.push(coefficients);
        (score, h, meat) = parts(c, x, s, set, &mu, &r, phi, &mut inverses);
        inverse = ginverse_scaled(&h, set.singular).0;
        // a shortened step says nothing about convergence
        let p_met = set.pconverge.value == 0.0 || (size == 1.0 && change < set.pconverge.value);
        let h_met = set.hconverge == 0.0 || quadratic(&score, &inverse) < set.hconverge;
        if p_met && h_met {
            converged = true;
            break;
        }
    }
    let hessian_ok = set.hconverge > 0.0
        || set.maxiterations == 0
        || q == 0
        || quadratic(&score, &inverse) < 1e-4;
    let model = inverse;
    let robust = multiply(&multiply(&model, &meat), &model);
    Ok(GeeFit {
        beta,
        mu,
        phi,
        r,
        model,
        robust,
        converged,
        halving_failed,
        hessian_ok,
        adjusted,
        history,
        score,
        information: h,
    })
}

/// The generalized score statistic of L b = 0 (the Algorithms manual): the estimating equations
/// are solved under the constraint, here by fitting the model of the null space of L (b = N g,
/// N an orthonormal basis, so the constrained equations N' s = 0 are the equations of the
/// reduced design), and with s, the model-based covariance M = H^-1 and the robust covariance C
/// at the constrained estimates, T = s' M L' (L C L')^- L M s on the rank of L degrees of
/// freedom. None when the constrained estimates give a case an invalid mean.
#[allow(clippy::too_many_arguments)]
pub(super) fn score_statistic(
    c: &Cases,
    x: &[Vec<f64>],
    s: &Subjects,
    set: &Settings,
    l: &Matrix,
    basis: &Matrix,
    beta0: &[f64],
    phi0: f64,
    to_original: Option<&Matrix>,
) -> Result<Option<f64>, String> {
    let p = beta0.len();
    let r = basis.first().map_or(0, Vec::len);
    let reduced = super::times(x, basis);
    let gamma0: Vec<f64> = (0..r)
        .map(|j| (0..p).map(|i| basis[i][j] * beta0[i]).sum())
        .collect();
    // a constraint that no valid means satisfy leaves the statistic out, not the run aborted
    let Ok(constrained) = fit(c, &reduced, s, set, (&gamma0, phi0), p, to_original) else {
        return Ok(None);
    };
    if constrained.halving_failed {
        return Ok(None);
    }
    let beta: Vec<f64> = (0..p)
        .map(|i| (0..r).map(|j| basis[i][j] * constrained.beta[j]).sum())
        .collect();
    let Some(mu) = means(c, x, set, &beta) else {
        return Ok(None);
    };
    let mut inverses: HashMap<Vec<usize>, Matrix> = HashMap::new();
    let (score, h, meat) = parts(
        c,
        x,
        s,
        set,
        &mu,
        &constrained.r,
        constrained.phi,
        &mut inverses,
    );
    let model = ginverse_scaled(&h, set.singular).0;
    let robust = multiply(&multiply(&model, &meat), &model);
    let ms = mat_vec(&model, &score);
    let lms: Vec<f64> = l.iter().map(|row| super::dot(row, &ms)).collect();
    let lcl: Matrix = l
        .iter()
        .map(|a| {
            l.iter()
                .map(|b| super::dot(a, &mat_vec(&robust, b)))
                .collect()
        })
        .collect();
    let (inverse, _) = ginverse_scaled(&lcl, 1e-12);
    Ok(Some(super::dot(&lms, &mat_vec(&inverse, &lms))))
}

/// The quasi-likelihood of one case per unit of prior weight at scale 1: the kernel, or the
/// full form (the kernel less its value at mu = y).
pub(super) fn quasi(family: Family, y: f64, mu: f64, k: f64, full: bool) -> f64 {
    let ylog = |m: f64| if y == 0.0 { 0.0 } else { y * m.ln() };
    let kernel = |m: f64| match family {
        Family::Normal => -0.5 * (y - m) * (y - m),
        Family::Binomial => {
            ylog(m)
                + if y < 1.0 {
                    (1.0 - y) * (-m).ln_1p()
                } else {
                    0.0
                }
        }
        Family::Gamma => -(y / m + m.ln()),
        Family::InverseGaussian => -(y / (2.0 * m * m) - 1.0 / m),
        Family::NegBin if k > 0.0 => ylog(k * m) - (y + 1.0 / k) * (k * m).ln_1p(),
        Family::NegBin | Family::Poisson => ylog(m) - m,
        Family::Tweedie(q) => {
            (if y == 0.0 {
                0.0
            } else {
                y * m.powf(1.0 - q) / (1.0 - q)
            }) - m.powf(2.0 - q) / (2.0 - q)
        }
    };
    if full && family != Family::Normal {
        kernel(mu) - kernel(y)
    } else {
        kernel(mu)
    }
}
