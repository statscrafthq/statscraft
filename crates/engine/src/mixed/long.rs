//! The residual block of a REPEATED subject of more than `LARGEST_GROUP` cases, taken without
//! forming it. Over the subject's cases in level order (coordinate order for SP_EXPONENTIAL) it is
//! B = D S D, D the inverse roots of the regression weights and S the structure over those
//! levels; B^-1 = D^-1 S^-1 D^-1, and every trace of B is the same trace of S.
//!
//! - CS and CSR: S = c I + d J (J all ones). Its eigenvalues are c (m - 1 times) and c + m d,
//!   so log |S|, S^-1 v and the traces have closed forms.
//! - AR1 and ARMA11: with A the AR(1) correlations rho^|l_i - l_j| and phi_k = rho^g_k for the
//!   gap g_k = l_(k+1) - l_k, A^-1 = T is tridiagonal: 1 plus phi^2 / (1 - phi^2) for each gap
//!   next to a place on the diagonal, -phi_k / (1 - phi_k^2) beside it. ARMA11 has sigma^2 on
//!   the diagonal and sigma^2 gamma rho^(d - 1) off it, so S = sigma^2 (I + gamma (A - I) / rho)
//!   = sigma^2 N A with N = T + gamma (I - T) / rho. Its entries use rho^(g - 1), never
//!   1 / rho. AR1 is gamma = rho, where N = I. Factoring at unit variance keeps the scale
//!   out of pivot products. S^-1 = T N^-1 / sigma^2 and log |S| = m log(sigma^2) + log |N|
//!   - log |T|, each by tridiagonal elimination in O(m).
//! - SP_EXPONENTIAL on a line: the same Markov structure as AR1 with phi = exp(-gap / range).
//!   Each innovation after the first has unit-scale variance (1 - phi)(1 + phi).
//!
//! The derivatives come from the same formulas evaluated in `Dual` numbers: tr(S^-1 S_s) is the
//! derivative of log |S|, S_s v and S_st v are the derivative parts of S v, and
//! tr(S^-1 S_s S^-1 S_t) = tr(S^-1 S_st) - d2 log |S| / ds dt. tr(S^-1 S_st) runs over the
//! nonzero entries of S^-1: closed form for CS and CSR, the band for AR1 and SP_EXPONENTIAL, and
//! the upper triangle of T N^-1 for ARMA11 by a backward recurrence.

use super::{Dual, Model, Num, What, distance, seeded};
use crate::correlations::{exponent, scale};
use crate::expr::scaled_sum;
use statscraft_syntax::CovType;

/// ID, DIAG and VC link no two cases and need no structured solver.
pub(super) fn structured(covtype: CovType) -> bool {
    matches!(
        covtype,
        CovType::Ar1 | CovType::Arma11 | CovType::Cs | CovType::Csr | CovType::SpExp
    )
}

fn coordinate_order(coords: &[Vec<f64>], cases: &[usize]) -> Vec<usize> {
    let mut order: Vec<_> = (0..cases.len()).collect();
    order.sort_unstable_by(|&a, &b| coords[cases[a]][0].total_cmp(&coords[cases[b]][0]));
    order
}

fn transitions<'a>(
    th: &[f64],
    order: &[usize],
    at: impl Fn(usize) -> &'a [f64],
    unit: f64,
) -> Vec<Dual> {
    let rate = seeded(th, Some(1), Some(1))(1).recip();
    order
        .windows(2)
        .map(|w| {
            let gap = distance(at(w[0]), at(w[1]), unit);
            Dual::constant(-gap).mul(rate).exp()
        })
        .collect()
}

/// Each run of ties has the same two candidate neighbors, even after changing units.
pub(super) fn nearest(coords: &[Vec<f64>], cases: &[usize], unit: f64, near: &mut Vec<f64>) {
    let order = coordinate_order(coords, cases);
    let at = |i: usize| &coords[cases[order[i]]];
    let mut i = 0;
    while i < order.len() {
        let mut j = i + 1;
        while j < order.len() && at(j) == at(i) {
            j += 1;
        }
        let left = i.checked_sub(1);
        let right = (j < order.len()).then_some(j);
        if let Some(d) = left
            .into_iter()
            .chain(right)
            .map(|k| distance(at(i), at(k), unit))
            .reduce(f64::min)
        {
            near.extend(std::iter::repeat_n(d, j - i));
        }
        i = j;
    }
}

// Keep the binary exponent separate until the final product or quotient.
#[derive(Clone, Copy)]
struct Scaled(f64, i32);

impl Scaled {
    fn new(x: f64) -> Self {
        let e = exponent(x);
        Self(scale(x, -e), e)
    }

    fn times(self, x: f64) -> Self {
        let Self(y, e) = Self::new(x);
        Self(y * self.0, e + self.1)
    }

    fn divide(self, x: f64) -> Self {
        let Self(y, e) = Self::new(x);
        Self(y / self.0, e - self.1)
    }

    fn plus(self, other: Self) -> Self {
        if self.0 == 0.0 {
            return other;
        }
        if other.0 == 0.0 {
            return self;
        }
        let e = self.1.max(other.1);
        Self(self.value(-e) + other.value(-e), e)
    }

    fn value(self, shift: i32) -> f64 {
        scale(self.0, self.1 + shift)
    }
}

/// T and N of AR1 (`arma` false) or ARMA11 over places with these gaps: the diagonal and the
/// off-diagonal of each.
fn tridiagonals<T: Num>(arma: bool, th: &impl Fn(usize) -> T, gaps: &[usize]) -> [Vec<T>; 4] {
    let m = gaps.len() + 1;
    let one = T::of(1.0);
    let zero = T::of(0.0);
    let rho = th(1);
    let mut td = vec![one; m];
    let mut to = Vec::with_capacity(m - 1);
    let mut nd = vec![one; m];
    let mut no = Vec::with_capacity(m - 1);
    for (k, &g) in gaps.iter().enumerate() {
        // rho^(g - 1) and phi = rho^g; levels differ, so g >= 1
        let below = rho.pow(g - 1);
        let phi = below.mul(rho);
        let u = (one - phi.mul(phi)).recip();
        let edge = phi.mul(phi).mul(u);
        td[k] = td[k] + edge;
        td[k + 1] = td[k + 1] + edge;
        to.push(zero - phi.mul(u));
        if arma {
            let gb = th(2).mul(below);
            let side = (phi.mul(phi) - gb.mul(phi)).mul(u);
            nd[k] = nd[k] + side;
            nd[k + 1] = nd[k + 1] + side;
            no.push((gb - phi).mul(u));
        } else {
            no.push(zero);
        }
    }
    [td, to, nd, no]
}

/// The pivots of the elimination of a symmetric tridiagonal matrix (the D of L D L').
fn pivots<T: Num>(diag: &[T], off: &[T]) -> Vec<T> {
    let mut out: Vec<T> = Vec::with_capacity(diag.len());
    for (k, &d) in diag.iter().enumerate() {
        let p = match k {
            0 => d,
            _ => d - off[k - 1].mul(off[k - 1]).mul(out[k - 1].recip()),
        };
        out.push(p);
    }
    out
}

/// x with M x = v for the symmetric tridiagonal M with this off-diagonal and these pivots.
fn tri_solve<T: Num>(off: &[T], piv: &[T], v: &[T]) -> Vec<T> {
    let m = v.len();
    // M = L D L', L unit lower bidiagonal with off[k - 1] / piv[k - 1] below the diagonal
    let mut y: Vec<T> = Vec::with_capacity(m);
    for k in 0..m {
        let next = match k {
            0 => v[0],
            _ => v[k] - off[k - 1].mul(piv[k - 1].recip()).mul(y[k - 1]),
        };
        y.push(next);
    }
    let mut x = vec![T::of(0.0); m];
    for k in (0..m).rev() {
        let z = y[k].mul(piv[k].recip());
        x[k] = match k + 1 == m {
            true => z,
            false => z - off[k].mul(piv[k].recip()).mul(x[k + 1]),
        };
    }
    x
}

/// M v for the symmetric tridiagonal M.
fn tri_times<T: Num>(diag: &[T], off: &[T], v: &[T]) -> Vec<T> {
    let m = v.len();
    (0..m)
        .map(|k| {
            let mut s = diag[k].mul(v[k]);
            if k > 0 {
                s = s + off[k - 1].mul(v[k - 1]);
            }
            if k + 1 < m {
                s = s + off[k].mul(v[k + 1]);
            }
            s
        })
        .collect()
}

/// The residual block of one long REPEATED subject.
pub(super) struct Long {
    covtype: CovType,
    /// Positions in the caller's list of cases, in calculation order.
    order: Vec<usize>,
    /// The root of the regression weight (D^-1) at each place of `order`.
    root_g: Vec<f64>,
    gaps: Vec<usize>,
    /// Successive spatial correlations and their first and second range derivatives.
    transitions: Vec<Dual>,
    /// The residual block's own parameters, and where they start in θ.
    th: Vec<f64>,
    start: usize,
    /// AR1 and ARMA11 at θ: T and N (diagonal, off-diagonal) with the pivots of N.
    t: [Vec<f64>; 2],
    n: [Vec<f64>; 2],
    n_piv: Vec<f64>,
    pub(super) logdet: f64,
}

impl Long {
    pub(super) fn new(model: &Model, th: &[f64], cases: &[usize]) -> Option<Long> {
        let block = model.residual_block(cases[0]);
        let (_, level) = model.repeated.as_ref()?;
        let th = th[block.start..block.start + block.count].to_vec();
        let (order, gaps, transitions) = if block.covtype == CovType::SpExp {
            let order = coordinate_order(&model.coords, cases);
            let transitions =
                transitions(&th, &order, |i| &model.coords[cases[i]], block.range_unit);
            (order, Vec::new(), transitions)
        } else {
            let mut order: Vec<usize> = (0..cases.len()).collect();
            order.sort_by_key(|&a| level[cases[a]]);
            let gaps: Vec<usize> = order
                .windows(2)
                .map(|w| level[cases[w[1]]] - level[cases[w[0]]])
                .collect();
            if gaps.contains(&0) {
                return None;
            }
            (order, gaps, Vec::new())
        };
        let root_g = order.iter().map(|&a| model.g[cases[a]].sqrt()).collect();
        Long {
            covtype: block.covtype,
            order,
            root_g,
            gaps,
            transitions,
            th,
            start: block.start,
            t: [Vec::new(), Vec::new()],
            n: [Vec::new(), Vec::new()],
            n_piv: Vec::new(),
            logdet: 0.0,
        }
        .factor()
    }

    // At repeated positions the residual contrast is zero. Use the current
    // variance for the temporary diagonal so the correction scales with y.
    pub(super) fn ties(&self) -> impl Iterator<Item = (usize, f64, f64)> + '_ {
        self.transitions
            .iter()
            .enumerate()
            .filter(|(_, p)| p.v == 1.0)
            .map(|(i, _)| (self.order[i + 1], 1.0 / self.root_g[i + 1], self.th[0]))
    }

    fn factor(mut self) -> Option<Long> {
        let at = |k: usize| self.th[k];
        let m = self.order.len() as f64;
        let mut logdet = match self.covtype {
            CovType::SpExp => {
                // The temporary diagonal stays constant when differentiating.
                self.log_s(&seeded(&self.th, None, None)).v
                    + self.ties().count() as f64 * self.th[0].ln()
            }
            CovType::Cs | CovType::Csr => {
                let (c, _, common) = self.compound(self.th[0]);
                if !(c.0 > 0.0 && common.0 > 0.0) {
                    return None;
                }
                self.compound_log(&seeded(&self.th, None, None)).v
            }
            _ => {
                let [td, to, nd, no] = tridiagonals(self.arma(), &at, &self.gaps);
                let t_piv = pivots(&td, &to);
                let n_piv = pivots(&nd, &no);
                if !t_piv
                    .iter()
                    .chain(&n_piv)
                    .all(|p| *p > 0.0 && p.is_finite())
                {
                    return None;
                }
                let ld = m * self.th[0].ln() + n_piv.iter().map(|p| p.ln()).sum::<f64>()
                    - t_piv.iter().map(|p| p.ln()).sum::<f64>();
                self.t = [td, to];
                self.n = [nd, no];
                self.n_piv = n_piv;
                ld
            }
        };
        // B = D S D: log |B| = log |S| + 2 log |D|, D = 1 / root of the weight
        logdet -= 2.0 * self.root_g.iter().map(|r| r.ln()).sum::<f64>();
        if !logdet.is_finite() {
            return None;
        }
        self.logdet = logdet;
        Some(self)
    }

    fn arma(&self) -> bool {
        self.covtype == CovType::Arma11
    }

    /// The local indices of a derivative; None when it is not of this block's parameters.
    fn local(&self, what: What) -> Option<(Option<usize>, Option<usize>)> {
        let mine = |s: usize| (self.start..self.start + self.th.len()).contains(&s);
        match what {
            What::Value => Some((None, None)),
            What::D1(s) => mine(s).then(|| (Some(s - self.start), None)),
            What::D2(s, t) => {
                (mine(s) && mine(t)).then(|| (Some(s - self.start), Some(t - self.start)))
            }
        }
    }

    // Contrast, off-diagonal and common eigenvalue. Fuse the row sum before
    // rounding so a small positive eigenvalue keeps its sign.
    fn compound(&self, v: f64) -> (Scaled, Scaled, Scaled) {
        let r = self.th[1];
        let m = self.order.len() as f64;
        if self.covtype == CovType::Cs {
            let e = exponent(v.max(r.abs()));
            let row = scale(r, -e).mul_add(m, scale(v, -e));
            (Scaled::new(v), Scaled::new(r), Scaled(row, e))
        } else {
            let Scaled(a, e) = Scaled::new(v);
            let Scaled(b, f) = Scaled::new(r);
            (
                Scaled(a * (1.0 - r), e),
                Scaled(a * b, e + f),
                Scaled(a * r.mul_add(m - 1.0, 1.0), e),
            )
        }
    }

    fn compound_log(&self, th: &impl Fn(usize) -> Dual) -> Dual {
        let m = self.order.len() as f64;
        let n = m - 1.0;
        let (v, r) = (th(0), th(1));
        if self.covtype == CovType::Cs {
            let (_, _, Scaled(row, e)) = self.compound(self.th[0]);
            let da = v.a + m * r.a;
            let db = v.b + m * r.b;
            Dual {
                v: n * v.v.ln() + (row.ln() + f64::from(e) * std::f64::consts::LN_2),
                a: n * v.a / v.v + scale(da / row, -e),
                b: n * v.b / v.v + scale(db / row, -e),
                ab: -n * v.a * v.b / v.v / v.v - scale(da * db / row / row, -2 * e),
            }
        } else {
            let c = 1.0 - r.v;
            let row = r.v.mul_add(n, 1.0);
            let slope = -m * n * r.v / c / row;
            Dual {
                v: m * v.v.ln() + n * c.ln() + row.ln(),
                a: m * v.a / v.v + slope * r.a,
                b: m * v.b / v.v + slope * r.b,
                ab: -m * v.a * v.b / v.v / v.v - r.a * r.b * (n / c / c + n * n / row / row),
            }
        }
    }

    fn compound_apply(&self, w: &[f64], inverse: bool, v: f64) -> Vec<Scaled> {
        let (c, d, row) = self.compound(v);
        let m = w.len() as f64;
        let apply = |a: Scaled, x| {
            if inverse { a.divide(x) } else { a.times(x) }
        };
        if d.0 == 0.0 {
            return w.iter().map(|&x| apply(c, x)).collect();
        }
        let sum = scaled_sum(w.iter().copied());
        if inverse && scale(d.0 * m, d.1 - c.1) <= c.0 {
            // Keep sparse entries near the diagonal, even for very weak coupling.
            let ratio = Scaled(d.0 / row.0, d.1 - row.1);
            let offset = ratio.times(sum).value(0);
            let low = ratio
                .times(scaled_sum(w.iter().copied().chain([-sum])))
                .value(0);
            return w.iter().map(|&x| c.divide((x - offset) - low)).collect();
        }
        if !inverse && scale(-d.0 * m, d.1 - row.1) <= row.0 {
            let offset = d.times(sum);
            return w.iter().map(|&x| c.times(x).plus(offset)).collect();
        }
        // Keep the part of the mean below one ulp separate before applying c.
        let center = sum / m;
        let delta = scaled_sum(w.iter().flat_map(|&x| [x, -center])) / m;
        let level = apply(row, center + delta);
        w.iter()
            .map(|&x| apply(c, (x - center) - delta).plus(level))
            .collect()
    }

    fn ar_times<T: Num>(&self, th: &impl Fn(usize) -> T, v: &[T]) -> Vec<T> {
        let [td, to, nd, no] = tridiagonals(self.arma(), th, &self.gaps);
        let av = tri_solve(&to, &pivots(&td, &to), v);
        tri_times(&nd, &no, &av)
    }

    /// log |S|.
    fn log_s(&self, th: &impl Fn(usize) -> Dual) -> Dual {
        let m = (self.order.len() - self.ties().count()) as f64;
        match self.covtype {
            CovType::Cs | CovType::Csr => self.compound_log(th),
            _ => {
                let sum = |p: Vec<Dual>| {
                    p.into_iter()
                        .fold(Dual::constant(0.0), |acc, x| acc + x.ln())
                };
                // Differentiate m log(variance) without squaring the variance or its reciprocal.
                let v = th(0);
                let scale = Dual {
                    v: m * v.v.ln(),
                    a: m * v.a / v.v,
                    b: m * v.b / v.v,
                    ab: -m * v.a * v.b / v.v / v.v,
                };
                if self.covtype == CovType::SpExp {
                    let one = Dual::constant(1.0);
                    return self
                        .transitions
                        .iter()
                        .filter(|p| p.v != 1.0)
                        .fold(scale, |acc, p| {
                            let phi = th(1).chain(p.v, p.a, p.ab);
                            acc + (one - phi).mul(one + phi).ln()
                        });
                }
                let [td, to, nd, no] = tridiagonals(self.arma(), th, &self.gaps);
                scale + sum(pivots(&nd, &no)) - sum(pivots(&td, &to))
            }
        }
    }

    // Keep both weight transformations inside the exponent range of the block operation.
    fn weighted(
        &self,
        v: &[f64],
        inverse: bool,
        apply: impl Fn(&[f64]) -> Vec<Scaled>,
    ) -> Vec<f64> {
        let weight = |r: f64, x: f64| {
            let root = Scaled::new(r);
            if inverse {
                root.times(x)
            } else {
                root.divide(x)
            }
        };
        let mut inputs: Vec<_> = self
            .order
            .iter()
            .zip(&self.root_g)
            .map(|(&a, &r)| weight(r, v[a]))
            .collect();
        let mut out = vec![0.0; v.len()];
        let mut w = vec![0.0; v.len()];
        // Linearity lets us process entries that would underflow in a separate pass.
        while let Some(e) = inputs.iter().filter(|x| x.0 != 0.0).map(|x| x.1).max() {
            let half = f64::MAX_EXP / 2;
            let shift = e - e.clamp(-half, half);
            for (x, y) in inputs.iter_mut().zip(&mut w) {
                *y = x.value(-shift);
                if y.abs() < f64::MIN_POSITIVE {
                    *y = 0.0;
                } else {
                    x.0 = 0.0;
                }
            }
            for ((&a, &r), x) in self.order.iter().zip(&self.root_g).zip(apply(&w)) {
                out[a] += weight(r, x.0).value(shift + x.1);
            }
        }
        out
    }

    /// B^-1 v, v in the caller's order of cases.
    pub(super) fn solve(&self, v: &[f64]) -> Vec<f64> {
        self.weighted(v, true, |w| match self.covtype {
            CovType::Cs | CovType::Csr => self.compound_apply(w, true, self.th[0]),
            CovType::SpExp => {
                // Apply the innovation differences, inverse variances and transpose.
                let variance = Scaled::new(self.th[0]);
                let mut out = vec![Scaled::new(0.0); w.len()];
                let mut at = 0;
                let mut previous = w[0];
                for (i, p) in self.transitions.iter().enumerate() {
                    if p.v == 1.0 {
                        let difference = w[i + 1] - w[at];
                        out[i + 1] = variance.divide(difference);
                        out[at] = out[at].plus(variance.divide(-difference));
                        continue;
                    }
                    let next = (-p.v).mul_add(w[at], w[i + 1]) / ((1.0 - p.v) * (1.0 + p.v));
                    out[at] = out[at].plus(variance.divide((-p.v).mul_add(next, previous)));
                    at = i + 1;
                    previous = next;
                }
                out[at] = out[at].plus(variance.divide(previous));
                out
            }
            _ => {
                let variance = Scaled::new(self.th[0]);
                let inner = tri_solve(&self.n[1], &self.n_piv, w);
                tri_times(&self.t[0], &self.t[1], &inner)
                    .into_iter()
                    .map(|x| variance.divide(x))
                    .collect()
            }
        })
    }

    /// B v (what = Value), B_s v (D1) or B_st v (D2); zero for another block's parameters.
    pub(super) fn times(&self, what: What, v: &[f64]) -> Vec<f64> {
        let Some((s, t)) = self.local(what) else {
            return vec![0.0; v.len()];
        };
        self.weighted(v, false, |w| self.s_times(w, s, t))
    }

    fn s_times(&self, w: &[f64], s: Option<usize>, t: Option<usize>) -> Vec<Scaled> {
        let variance = Scaled::new(self.th[0]);
        let unit = Scaled::new(1.0);
        match (self.covtype, s, t) {
            (CovType::Cs | CovType::Csr, None, _) => self.compound_apply(w, false, self.th[0]),
            (CovType::Cs, Some(0), None) => w.iter().copied().map(Scaled::new).collect(),
            (CovType::Cs, Some(1), None) => {
                vec![Scaled::new(scaled_sum(w.iter().copied())); w.len()]
            }
            (CovType::Cs, _, _) | (_, Some(0), Some(0)) => vec![Scaled::new(0.0); w.len()],
            (CovType::Csr, Some(0), None) => self.compound_apply(w, false, 1.0),
            (CovType::Csr, Some(a), Some(b)) if a == b => vec![Scaled::new(0.0); w.len()],
            (CovType::Csr, _, _) => {
                let sum = scaled_sum(w.iter().copied());
                // Removing the diagonal can expose terms lost when rounding the total.
                let low = scaled_sum(w.iter().copied().chain([-sum]));
                let factor = if t.is_none() { variance } else { unit };
                w.iter().map(|x| factor.times((sum - x) + low)).collect()
            }
            (CovType::SpExp, _, _) => {
                // Sweep contributions from the left and right, counting the diagonal once.
                let mut out: Vec<_> = w.iter().copied().map(Dual::constant).collect();
                for (i, p) in self.transitions.iter().enumerate() {
                    out[i + 1] = out[i + 1] + p.mul(out[i]);
                }
                let mut tail = Dual::constant(0.0);
                for (i, p) in self.transitions.iter().enumerate().rev() {
                    tail = p.mul(Dual::constant(w[i + 1]) + tail);
                    out[i] = out[i] + tail;
                }
                let factor = if s == Some(0) || t == Some(0) {
                    unit
                } else {
                    variance
                };
                out.into_iter()
                    .map(|d| {
                        factor.times(match (s, t) {
                            (Some(1), Some(1)) => d.ab,
                            (Some(1), _) | (_, Some(1)) => d.a,
                            _ => d.v,
                        })
                    })
                    .collect()
            }
            (_, None, _) | (_, Some(0), None) => {
                let factor = if s.is_none() { variance } else { unit };
                self.ar_times(&|k| self.th[k], w)
                    .into_iter()
                    .map(|x| factor.times(x))
                    .collect()
            }
            _ => {
                let wd: Vec<Dual> = w.iter().map(|&x| Dual::constant(x)).collect();
                let (s, t, factor) = match (s, t) {
                    (Some(0), t) => (t, None, unit),
                    (s, Some(0)) => (s, None, unit),
                    _ => (s, t, variance),
                };
                self.ar_times(&seeded(&self.th, s, t), &wd)
                    .into_iter()
                    .map(|d| factor.times(if t.is_some() { d.ab } else { d.a }))
                    .collect()
            }
        }
    }

    /// tr(B^-1 B_s) (D1) or tr(B^-1 B_st) (D2).
    pub(super) fn trace(&self, what: What) -> f64 {
        match self.local(what) {
            Some((Some(s), None)) => self.log_s(&seeded(&self.th, Some(s), None)).a,
            Some((Some(s), Some(t))) => self.second(s, t),
            _ => 0.0,
        }
    }

    /// tr(B^-1 B_s B^-1 B_t) for first derivatives s and t.
    pub(super) fn trace2(&self, s: What, t: What) -> f64 {
        let (Some((Some(s), None)), Some((Some(t), None))) = (self.local(s), self.local(t)) else {
            return 0.0;
        };
        self.second(s, t) - self.log_s(&seeded(&self.th, Some(s), Some(t))).ab
    }

    /// tr(S^-1 S_st) for local parameters s and t.
    fn second(&self, s: usize, t: usize) -> f64 {
        let th = seeded(&self.th, Some(s), Some(t));
        let m = self.order.len();
        match self.covtype {
            CovType::Cs => 0.0,
            CovType::Csr if s == t => 0.0,
            _ if s == 0 && t == 0 => 0.0,
            // S = variance times a correlation matrix independent of the variance.
            _ if s == 0 || t == 0 => self.trace(What::D1(self.start + s.max(t))) / self.th[0],
            CovType::SpExp => {
                -2.0 * self
                    .transitions
                    .iter()
                    .filter(|p| p.v != 1.0)
                    .map(|p| p.v * p.ab / ((1.0 - p.v) * (1.0 + p.v)))
                    .sum::<f64>()
            }
            CovType::Ar1 => {
                let beside: f64 = self.t[1]
                    .iter()
                    .zip(&self.gaps)
                    .map(|(o, &g)| o * th(1).pow(g).ab)
                    .sum();
                2.0 * beside
            }
            _ => {
                // For H = N^-1 and j > i, H_ij = u_i H_(i+1,j) by elimination.
                // Thus (T H)_ij = edge_i H_(i+1,j). Accumulate the upper triangle
                // against rho^(distance - 1), differentiating only the covariance.
                let u = |i: usize| -self.n[1][i] / self.n_piv[i];
                let mut diag = 1.0 / self.n_piv[m - 1];
                let mut tail = Dual::constant(0.0);
                let mut sum = Dual::constant(0.0);
                for i in (0..m - 1).rev() {
                    // Substitute N in N H = I to get the edge without dividing by rho - gamma.
                    let below = th(1).pow(self.gaps[i] - 1);
                    let phi = below.v * self.th[1];
                    let edge = -self.th[2] * below.v / (1.0 - phi * phi) / self.n_piv[i];
                    let row = below.mul(Dual::constant(diag) + tail);
                    sum = sum + Dual::constant(edge).mul(row);
                    tail = th(1).mul(Dual::constant(u(i))).mul(row);
                    diag = 1.0 / self.n_piv[i] + u(i) * u(i) * diag;
                }
                2.0 * th(2).mul(sum).ab
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_weight_block(covtype: CovType, th: Vec<f64>, m: usize) -> Long {
        Long {
            covtype,
            order: (0..m).collect(),
            root_g: vec![1.0; m],
            gaps: vec![1; m - 1],
            transitions: vec![],
            th,
            start: 0,
            t: [vec![], vec![]],
            n: [vec![], vec![]],
            n_piv: vec![],
            logdet: 0.0,
        }
    }

    #[test]
    fn weighted_identity_preserves_extreme_inputs() {
        let mut v = vec![0.0; 2048];
        v[..4].copy_from_slice(&[1e308, -1e308, f64::from_bits(1), -1e-300]);
        for kind in [CovType::Cs, CovType::Csr, CovType::Ar1, CovType::Arma11] {
            for root in [2.0, 0.5, 2_f64.powi(500), 2_f64.powi(-500)] {
                // With zero correlation and variance equal to weight, B is the identity.
                let mut th = vec![root * root, 0.0];
                if kind == CovType::Arma11 {
                    th.push(0.0);
                }
                let mut b = unit_weight_block(kind, th, v.len());
                b.root_g.fill(root);
                b.order.reverse();
                let b = b.factor().unwrap();
                assert_eq!(&b.solve(&v)[..4], &v[..4], "{kind:?} {root}");
                assert_eq!(&b.times(What::Value, &v)[..4], &v[..4], "{kind:?} {root}");
            }
        }
    }

    #[test]
    fn compound_shift_keeps_the_remainder_after_subtraction() {
        let b = unit_weight_block(CovType::Cs, vec![1.0, 1.0 / 2048.0], 2048)
            .factor()
            .unwrap();
        let mut v = vec![0.0; 2048];
        v[..3].copy_from_slice(&[4096.0, 1.0, -1.0 + f64::EPSILON]);
        // Summing the equations gives sum(x) = sum(v)/2, so x_i = v_i - sum(v)/4096.
        assert_eq!(b.solve(&v)[1], -2_f64.powi(-64));
        v.reverse();
        assert_eq!(b.solve(&v)[2046], -2_f64.powi(-64));
    }

    fn relative(got: f64, expected: f64) {
        assert!(
            (got - expected).abs() <= 2e-12 * expected.abs(),
            "{got} vs {expected}"
        );
    }

    #[test]
    fn compound_extreme_scales() {
        let m = 2048.0;
        for v in [1e305, 2e154, 1e-150, 2e-305] {
            // Both parameterizations have contrast v and row sum 2049 v.
            for (kind, th) in [
                (CovType::Cs, vec![v, v]),
                (CovType::Csr, vec![2.0 * v, 0.5]),
            ] {
                let b = unit_weight_block(kind, th, 2048).factor().unwrap();
                relative(b.logdet, m * v.ln() + 2049_f64.ln());
                let ones = vec![v; 2048];
                relative(b.solve(&ones)[0], 1.0 / 2049.0);
                relative(b.times(What::Value, &vec![2.0 / v; 2048])[0], 4098.0);
                let mut contrast = vec![0.0; 2048];
                contrast[..2].copy_from_slice(&[v, -v]);
                relative(b.solve(&contrast)[0], 1.0);
                let (a, d) = (What::D1(0), What::D1(1));
                if kind == CovType::Cs {
                    relative(b.trace(a) * v, 2047.0 + 1.0 / 2049.0);
                    relative(b.trace(d) * v, m / 2049.0);
                    if v == 2e154 || v == 1e-150 {
                        relative(b.trace2(a, a) * v * v, 2047.0 + 1.0 / 2049_f64.powi(2));
                        relative(b.trace2(d, d) * v * v, (m / 2049.0).powi(2));
                        relative(b.trace2(a, d) * v * v, m / 2049_f64.powi(2));
                    }
                } else {
                    let slope = 2047.0 * (2.0 / 2049.0 - 2.0);
                    relative(b.trace(a) * v, m / 2.0);
                    relative(b.trace(d), slope);
                    relative(b.trace(What::D2(0, 1)) * v, slope / 2.0);
                    relative(b.trace2(a, d) * v, slope / 2.0);
                    relative(b.trace2(d, d), 2047.0 * 4.0 + (4094_f64 / 2049.0).powi(2));
                    relative(b.times(d, &vec![1.0 / v; 2048])[0], 4094.0);
                }
            }
        }
    }

    #[test]
    fn compound_boundary_keeps_the_exact_row_sum() {
        // The stored reciprocal of 2050 is (2^60 - 1) / (2050 * 2^60).
        let r = -1.0 / 2050.0;
        for (kind, m) in [(CovType::Cs, 2050), (CovType::Csr, 2051)] {
            let b = unit_weight_block(kind, vec![1.0, r], m).factor().unwrap();
            let ones = vec![1.0; m];
            relative(b.solve(&ones)[0], 2_f64.powi(60));
            relative(b.times(What::Value, &ones)[0], 2_f64.powi(-60));
            relative(b.trace(What::D1(1)), 2050.0 * 2_f64.powi(60));
            relative(
                b.trace2(What::D1(1), What::D1(1)),
                2050_f64.powi(2) * 2_f64.powi(120),
            );
            assert!(
                unit_weight_block(kind, vec![1.0, r.next_down()], m)
                    .factor()
                    .is_none()
            );
        }
    }

    #[test]
    fn extreme_inputs_keep_diagonals_and_weak_coupling() {
        let mut v = vec![0.0; 2048];
        v[0] = 1e308;
        v[1] = 1e-300;
        for kind in [CovType::Cs, CovType::Csr] {
            let b = unit_weight_block(kind, vec![1.0, 0.0], 2048)
                .factor()
                .unwrap();
            assert_eq!(b.solve(&v), v);
            assert_eq!(b.times(What::Value, &v), v);
            assert_eq!(b.times(What::D1(0), &v), v);
            let d = -2_f64.powi(-70);
            let b = unit_weight_block(kind, vec![1.0, d], 2048)
                .factor()
                .unwrap();
            relative(b.times(What::Value, &v)[2], d * v[0]);
            let mut cancel = v.clone();
            cancel[2] = -v[0];
            let b = unit_weight_block(kind, vec![1.0, 0.25], 2048)
                .factor()
                .unwrap();
            relative(b.times(What::Value, &cancel)[3], 0.25 * v[1]);
            relative(b.times(What::D1(1), &cancel)[3], v[1]);
            if kind == CovType::Csr {
                cancel[1] = 1.0;
                cancel[2] = 0.0;
                relative(b.times(What::D2(0, 1), &cancel)[0], 1.0);
            }
        }
    }

    #[test]
    fn large_ar_inputs_rescale_before_elimination() {
        // A two-case correlation of one half has eigenvalues 1.5 and 0.5.
        for (kind, mut th) in [
            (CovType::Ar1, vec![0.5, 0.5]),
            (CovType::Arma11, vec![0.5, 0.0, 0.5]),
        ] {
            let x = 1.4e308;
            let b = unit_weight_block(kind, th.clone(), 2).factor().unwrap();
            relative(b.times(What::Value, &[x, x])[0], 0.75 * x);
            relative(b.times(What::D1(th.len() - 1), &[x, x])[0], 0.5 * x);
            th[0] = 4.0;
            let b = unit_weight_block(kind, th, 2).factor().unwrap();
            relative(b.solve(&[x, -x])[0], 0.5 * x);
        }
    }

    fn check_arma_scale(variance: f64) {
        // At rho = 0, triples separated by four levels are independent through order two.
        // Each correlation determinant is 1 - 2g^2 + 2g^3 rho - g^2 rho^2.
        let g = 0.25;
        let mut long = unit_weight_block(CovType::Arma11, vec![variance, 0.0, g], 2049);
        long.gaps = [1, 1, 4].into_iter().cycle().take(2048).collect();
        let long = long.factor().expect("positive definite triples");
        assert!(long.n_piv.iter().all(|p| p.is_finite() && *p > 0.0));
        let n = 683.0;
        let det = 1.0 - 2.0 * g * g;
        let close = |got: f64, expected: f64| {
            assert!(
                (got - expected).abs() <= 1e-11 * expected.abs(),
                "{got} vs {expected}"
            );
        };
        close(long.logdet, n * (3.0 * variance.ln() + det.ln()));
        let log = |s, t| long.log_s(&seeded(&long.th, Some(s), Some(t)));
        close(log(0, 2).a * variance, 3.0 * n);
        let curvature = -3.0 * n / variance / variance;
        if curvature.is_finite() {
            close(log(0, 0).ab, curvature);
        }
        assert_eq!(log(0, 2).ab, 0.0);
        close(log(1, 2).a, n * 2.0 * g.powi(3) / det);
        close(log(1, 2).b, -n * 4.0 * g / det);
        close(
            log(1, 2).ab,
            n * (6.0 * g * g / det + 8.0 * g.powi(4) / det.powi(2)),
        );
        close(long.trace(What::D2(1, 2)), n * 2.0 * g * g / det);
        close(
            long.trace2(What::D1(0), What::D1(2)) * variance,
            -n * 4.0 * g / det,
        );
        let ones = vec![1.0; 2049];
        let product = long.times(What::Value, &ones);
        let solution = long.solve(&ones);
        for i in 0..ones.len() {
            let middle = i % 3 == 1;
            close(
                product[i] / variance,
                if middle { 1.0 + 2.0 * g } else { 1.0 + g },
            );
            close(
                solution[i] * variance,
                (if middle { 1.0 - 2.0 * g } else { 1.0 - g }) / det,
            );
        }
    }

    #[test]
    fn large_arma_variance_preserves_pivots_and_derivatives() {
        check_arma_scale(1e160);
        check_arma_scale(1e300);
    }

    #[test]
    fn small_arma_variance_preserves_pivots_and_derivatives() {
        check_arma_scale(1e-160);
        check_arma_scale(1e-150);
    }

    #[test]
    fn compound_products_retain_the_unit_between_cancelling_terms() {
        let got = [CovType::Cs, CovType::Csr].map(|covtype| {
            let block = unit_weight_block(covtype, vec![2.0, 0.25], 2048);
            let mut v = vec![0.0; block.order.len()];
            let large = 2_f64.powi(54);
            [large, -large].map(|first| {
                v[..3].copy_from_slice(&[first, 1.0, -first]);
                // At a zero entry only the common covariance times the exact sum remains.
                [What::Value, What::D1(0), What::D1(1), What::D2(0, 1)]
                    .map(|what| block.times(what, &v)[3])
            })
        });
        assert_eq!(
            got,
            [[[0.25, 0.0, 1.0, 0.0]; 2], [[0.5, 0.25, 2.0, 1.0]; 2]]
        );
    }

    fn check_compound(covtype: CovType, variance: f64, parameter: f64) {
        let block = unit_weight_block(covtype, vec![variance, parameter], 2048);
        let m = block.order.len();
        let (contrast, common) = match covtype {
            CovType::Cs => (variance, variance + m as f64 * parameter),
            _ => (
                variance * (1.0 - parameter),
                variance * (1.0 + (m - 1) as f64 * parameter),
            ),
        };
        for (base, step) in [(1.0, 0.0), (0.1, 0.0), (2_f64.powi(40), 2_f64.powi(-12))] {
            // Equal halves have opposite contrasts, even when the midpoint rounds to base.
            let mut v = vec![base; m];
            v[m / 2..].fill(base + step);
            let mean = base / common + (step / 2.0) / common;
            for (i, x) in block.solve(&v).into_iter().enumerate() {
                let half = (step / 2.0) / contrast;
                let expected = if i < m / 2 { mean - half } else { mean + half };
                assert!(
                    (x - expected).abs() <= 8.0 * f64::EPSILON * expected.abs(),
                    "{base} + {step}: {x} vs {expected}"
                );
            }
        }
        if parameter.abs() < f64::EPSILON {
            let mut v = vec![0.0; m];
            v[0] = 2_f64.powi(50);
            v[1] = 1.0;
            let x = block.solve(&v);
            let coupling = if covtype == CovType::Cs {
                parameter
            } else {
                variance * parameter
            };
            let shift = coupling * (v[0] + v[1]) / common;
            assert_eq!(x[1], (1.0 - shift) / contrast);
            assert_eq!(x[2], -shift / contrast);
        }
    }

    #[test]
    fn cs_keeps_the_intercept_and_small_contrasts() {
        check_compound(CovType::Cs, 2_f64.powi(-44), 1.0);
        for d in [0.0, 2_f64.powi(-70)] {
            check_compound(CovType::Cs, 1.0, d);
        }
    }

    #[test]
    fn csr_keeps_the_intercept_and_small_contrasts() {
        check_compound(CovType::Csr, 1.0, 1.0 - 2_f64.powi(-44));
        check_compound(CovType::Csr, 1.5, 1.0 - f64::EPSILON);
        for rho in [0.0, 2_f64.powi(-70)] {
            check_compound(CovType::Csr, 1.0, rho);
        }
    }

    /// Covariances evaluated directly at each observed lag.
    fn dense(arma: bool, th: &[f64], levels: &[usize]) -> Vec<Vec<f64>> {
        levels
            .iter()
            .map(|&a| {
                levels
                    .iter()
                    .map(|&b| {
                        let d = a.abs_diff(b);
                        match (d, arma) {
                            (0, _) => th[0],
                            (_, false) => th[0] * th[1].powi(d as i32),
                            (_, true) => th[0] * th[2] * th[1].powi(d as i32 - 1),
                        }
                    })
                    .collect()
            })
            .collect()
    }

    fn times(m: &[Vec<f64>], v: &[f64]) -> Vec<f64> {
        m.iter()
            .map(|row| row.iter().zip(v).map(|(a, b)| a * b).sum())
            .collect()
    }

    #[test]
    fn nearest_distinct_positions_count_each_member_of_a_tie() {
        let coords = [4.0, 7.0, 4.0, 0.0, 2.0, 4.0].map(|x| vec![x]);
        let mut near = Vec::new();
        nearest(&coords, &[2, 1, 0, 4, 3, 5], 2.0, &mut near);
        assert_eq!(near, [1.0, 1.0, 1.0, 1.0, 1.0, 1.5]);
    }

    #[test]
    fn exponential_matches_dense_products_and_traces_in_input_order() {
        use crate::mixed::{cholesky_inverse, product, trace_product};
        let pos: [f64; 6] = [2.4, -0.5, 0.0, 8.5, -1.0, 2.35];
        let roots = [2.0, 0.5, 0.8, 1.25, 1.0, 1.5];
        let x = [0.4, 1.0, -0.25, 1.4, -2.0, 0.3];
        let (v, r) = (2.5, 1.75);
        let coords = pos.map(|p| vec![p * 1e170]);
        let mut block = unit_weight_block(CovType::SpExp, vec![v, r], x.len());
        block.start = 2;
        block.order = coordinate_order(&coords, &[0, 1, 2, 3, 4, 5]);
        block.root_g = block.order.iter().map(|&i| roots[i]).collect();
        block.transitions = transitions(&block.th, &block.order, |i| &coords[i], 1e170);
        let block = block.factor().unwrap();
        // Differentiate each pair's covariance directly in the original order.
        let dense = |what| -> Vec<Vec<f64>> {
            (0..x.len())
                .map(|i| {
                    (0..x.len())
                        .map(|j| {
                            let u = (pos[i] - pos[j]).abs() / r;
                            let c = (-u).exp() / roots[i] / roots[j];
                            match what {
                                What::Value => v * c,
                                What::D1(2) => c,
                                What::D1(3) => v * c * u / r,
                                What::D2(2, 3) | What::D2(3, 2) => c * u / r,
                                What::D2(3, 3) => v * c * u * (u - 2.0) / (r * r),
                                _ => 0.0,
                            }
                        })
                        .collect()
                })
                .collect()
        };
        let (inv, ld) = cholesky_inverse(&dense(What::Value)).unwrap();
        let check = |a: f64, b: f64| assert!((a - b).abs() < 1e-10, "{a} vs {b}");
        check(block.logdet, ld);
        for (a, b) in block.solve(&x).into_iter().zip(times(&inv, &x)) {
            check(a, b);
        }
        let compare = |what| {
            let d = dense(what);
            for (a, b) in block.times(what, &x).into_iter().zip(times(&d, &x)) {
                check(a, b);
            }
            if !matches!(what, What::Value) {
                check(block.trace(what), trace_product(&inv, &d));
            }
        };
        compare(What::Value);
        for s in 1..=3 {
            compare(What::D1(s));
            for t in 1..=3 {
                compare(What::D2(s, t));
                let (a, b) = (What::D1(s), What::D1(t));
                check(
                    block.trace2(a, b),
                    trace_product(&product(&inv, &dense(a)), &product(&inv, &dense(b))),
                );
            }
        }
    }

    #[test]
    fn tridiagonal_forms_match_the_dense_structure() {
        let levels = [0usize, 1, 3, 4, 7, 8, 9];
        let gaps: Vec<usize> = levels.windows(2).map(|w| w[1] - w[0]).collect();
        let v = [0.3, -1.2, 0.7, 2.0, -0.4, 1.1, 0.25];
        for (arma, th) in [
            (false, vec![2.5, 0.6]),
            (true, vec![1.7, -0.45, 0.3]),
            (true, vec![1.7, 0.0, -0.35]),
        ] {
            let s = dense(arma, &th, &levels);
            let covtype = if arma { CovType::Arma11 } else { CovType::Ar1 };
            let mut long = unit_weight_block(covtype, th, v.len());
            long.start = 2;
            long.gaps = gaps.clone();
            let long = long.factor().expect("positive definite");
            let sv = long.times(What::Value, &v);
            for (a, b) in sv.iter().zip(times(&s, &v)) {
                assert!((a - b).abs() < 1e-10, "S v {arma}: {a} vs {b}");
            }
            let x = long.solve(&v);
            for (a, b) in times(&s, &x).iter().zip(&v) {
                assert!((a - b).abs() < 1e-10, "S S^-1 v {arma}: {a} vs {b}");
            }
            let (inv, want) = crate::mixed::cholesky_inverse(&s).expect("positive definite");
            let got = long.logdet;
            assert!(
                (got - want).abs() < 1e-10,
                "log |S| {arma}: {got} vs {want}"
            );
            if arma {
                // Contract the dense inverse with the second derivative in rho.
                let mut expected = 0.0;
                for (i, &a) in levels.iter().enumerate() {
                    for (j, &b) in levels.iter().enumerate() {
                        let d = a.abs_diff(b);
                        if d >= 3 {
                            expected += inv[i][j]
                                * long.th[0]
                                * long.th[2]
                                * ((d - 1) * (d - 2)) as f64
                                * long.th[1].powi(d as i32 - 3);
                        }
                    }
                }
                assert!((long.trace(What::D2(3, 3)) - expected).abs() < 1e-10);
                assert_eq!(long.trace(What::D2(1, 3)), 0.0);
            }
        }
    }
}
