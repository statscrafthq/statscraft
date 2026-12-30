//! The residual block of a REPEATED subject of more than `LARGEST_GROUP` cases, taken without
//! forming it. Over the subject's cases in level order (coordinate order for spatial fits) it is
//! B = D S D, D the inverse roots of the regression weights and S the structure over those
//! levels; B^-1 = D^-1 S^-1 D^-1, and every trace of B is the same trace of S.
//!
//! - CS and CSR: S = c I + d J (J all ones). Its eigenvalues are c (m - 1 times) and c + m d,
//!   so log |S|, S^-1 v and the traces have closed forms.
//! - AR1 and ARMA11: across a gap g, the correlation is gamma rho^(g-1), with gamma = rho
//!   for AR1. Each earlier column continues across the same gap by a factor rho^g. This
//!   gives two scans for a product and a scalar predictor for the next observation.
//!   The prediction errors are uncorrelated. Their variances give the determinant, and
//!   running the predictor and its transpose with inverse variances between gives the solve.
//! - SP_EXPONENTIAL and SP_POWER on a line use the AR1 recurrence with exp(-gap / range) or rho^gap.
//!   W subtracts the prediction from the previous distinct position and divides by the
//!   innovation standard deviation. Using W on X, y and Z keeps opposite large terms out
//!   of the normal equations. The determinant and traces remain in the original basis.
//!   Points off the line use their joint conditional distribution in border.rs.
//! - UN_AR1 processes observed outcomes in wave order in un_ar1.rs.
//! - UN_CS eliminates observed sets of first-factor levels in un_cs.rs.
//!
//! The derivatives come from the same formulas evaluated in `Dual` numbers: tr(S^-1 S_s) is the
//! derivative of log |S|, S_s v and S_st v are the derivative parts of S v, and
//! tr(S^-1 S_s S^-1 S_t) = tr(S^-1 S_st) - d2 log |S| / ds dt. tr(S^-1 S_st) runs over the
//! nonzero entries of S^-1: closed form for CS and CSR, the band for spatial fits, and
//! the upper triangle for AR1 and ARMA11 by a backward recurrence.

use super::{Dual, Model, Num, What, distance, seeded};
use crate::correlations::exponent;
use crate::expr::scaled_sum;
use crate::matrix::Product;
use statscraft_syntax::CovType;

mod border;
mod linked;
mod range;
mod sites;
pub(super) use sites::{layout, nearest};
pub(super) type Layout = (Vec<usize>, Vec<usize>);
mod un_ar1;
mod un_cs;

/// ID, DIAG and VC link no two cases and need no structured solver.
pub(super) fn structured(covtype: CovType) -> bool {
    matches!(
        covtype,
        CovType::Ar1
            | CovType::Arma11
            | CovType::Cs
            | CovType::Csr
            | CovType::UnAr1
            | CovType::UnCs
            | CovType::SpExp
            | CovType::SpPow
    )
}

fn direction<'a>(coords: &'a [Vec<f64>], cases: &[usize]) -> Option<(&'a [f64], usize)> {
    let origin = &coords[cases[0]];
    cases.iter().find_map(|&i| {
        let point = &coords[i];
        let axis = origin.iter().zip(point).position(|(x, y)| x != y)?;
        Some((point.as_slice(), axis))
    })
}

fn on_line(coords: &[Vec<f64>], cases: &[usize]) -> bool {
    use num_bigint::BigInt;

    let Some((point, axis)) = direction(coords, cases) else {
        return true;
    };
    // Measure in multiples of the smallest subnormal before subtracting offsets.
    let units = |v: f64| {
        let e = exponent(v);
        BigInt::from(scale(v, 52 - e) as i64) << (e + 1022) as usize
    };
    let origin = &coords[cases[0]];
    let base = units(origin[axis]);
    let step = units(point[axis]) - &base;
    (0..origin.len()).filter(|&j| j != axis).all(|j| {
        if origin[j] == point[j] {
            return cases.iter().all(|&i| coords[i][j] == origin[j]);
        }
        let start = units(origin[j]);
        let delta = units(point[j]) - &start;
        cases.iter().all(|&i| {
            (units(coords[i][j]) - &start) * &step == (units(coords[i][axis]) - &base) * &delta
        })
    })
}

fn coordinate_order(coords: &[Vec<f64>], cases: &[usize]) -> Vec<usize> {
    let mut order: Vec<_> = (0..cases.len()).collect();
    if let Some((_, axis)) = direction(coords, cases) {
        order.sort_unstable_by(|&a, &b| {
            let (x, y) = (coords[cases[a]][axis], coords[cases[b]][axis]);
            if x == y {
                std::cmp::Ordering::Equal
            } else {
                x.total_cmp(&y)
            }
        });
    }
    order
}

// Normalize before squaring. A finite pair can be farther apart than f64::MAX.
fn line_gap(a: &[f64], b: &[f64]) -> Scaled {
    let size = a
        .iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f64::max);
    if a.len() == 1 && size.is_finite() {
        return Scaled::new(size);
    }
    let e = exponent(size.min(f64::MAX));
    Scaled(distance(a, b, scale(1.0, e)), i64::from(e))
}

// Keep phi's derivatives divided by the innovation variance. The ratios
// have finite limits even when the correlation rounds to one.
struct Transition {
    phi: f64,
    root: f64,
    first: f64,
    second: f64,
}

fn power_transition(distance: Scaled, rho: f64, unit: f64) -> Transition {
    let gap = distance.value(0);
    let log_rho = rho.ln();
    let t = distance.times(log_rho).value(0);
    let phi = t.exp();
    let q = -(2.0 * t).exp_m1();
    let (root, ratio) = if q < f64::MIN_POSITIVE || gap < f64::MIN_POSITIVE {
        (distance.times(-2.0 * log_rho).sqrt(), -0.5 / log_rho)
    } else {
        (q.sqrt(), gap / q)
    };
    let (first, second) = if gap.is_infinite() {
        (0.0, 0.0)
    } else if phi < f64::MIN_POSITIVE {
        // Here q rounds to one. Either derivative can survive even if phi does not.
        let shift = if unit == 1.0 { 1.0 } else { 0.0 };
        let first = (gap.ln() + (gap - shift) * log_rho).exp();
        let second = (gap.ln() + (gap - 1.0).abs().ln() + (gap - 2.0 * shift) * log_rho).exp();
        (first, second.copysign(gap - 1.0))
    } else {
        let rate = rho / unit;
        let first = phi * ratio / rate;
        (first, first * (gap - 1.0) / rate)
    };
    Transition {
        phi,
        root,
        first,
        second,
    }
}

fn transitions<'a>(
    covtype: CovType,
    th: &[f64],
    order: &[usize],
    at: impl Fn(usize) -> &'a [f64],
    unit: f64,
) -> Vec<Option<Transition>> {
    let r = th[1];
    order
        .windows(2)
        .map(|w| {
            let (a, b) = (at(w[0]), at(w[1]));
            if a == b {
                return None;
            }
            let gap = line_gap(a, b) / Scaled::new(unit);
            Some(transition(covtype, gap, r))
        })
        .collect()
}

fn transition(covtype: CovType, gap: Scaled, r: f64) -> Transition {
    if covtype == CovType::SpPow {
        return power_transition(gap, r, super::power_unit(r));
    }
    let decay = gap / Scaled::new(r);
    let t = decay.value(0);
    let phi = (-t).exp();
    let q = -(-2.0 * t).exp_m1();
    let (root, ratio) = if t < f64::MIN_POSITIVE {
        // The gap in working units can underflow before its square root does.
        (decay.times(2.0).sqrt(), 0.5)
    } else {
        (q.sqrt(), t / q)
    };
    let (first, second) = if phi == 0.0 {
        (0.0, 0.0)
    } else {
        let first = phi * ratio / r;
        (first, first * (t - 2.0) / r)
    };
    Transition {
        phi,
        root,
        first,
        second,
    }
}

// Keep the binary exponent separate until the final product or quotient.
#[derive(Clone, Copy)]
struct Scaled(f64, i64);

// A long gap can put the exponent of rho^gap outside i32. Only narrow
// when converting to f64, where even the largest mantissa must underflow.
fn scale(value: f64, shift: impl Into<i64>) -> f64 {
    let shift = shift.into();
    let span = i64::from(f64::MAX_EXP - f64::MIN_EXP) + i64::from(f64::MANTISSA_DIGITS) + 1;
    crate::correlations::scale(value, shift.clamp(-span, span) as i32)
}

impl Scaled {
    fn sqrt(self) -> f64 {
        scale(
            scale(self.0, self.1.rem_euclid(2)).sqrt(),
            self.1.div_euclid(2),
        )
    }

    fn new(x: f64) -> Self {
        let e = exponent(x);
        Self(scale(x, -e), i64::from(e))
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

    fn value(self, shift: impl Into<i64>) -> f64 {
        scale(self.0, self.1 + shift.into())
    }

    // Linearity lets us process entries that would underflow in a separate pass.
    fn pass(inputs: &mut [Self], w: &mut [f64], resolution: f64) -> Option<i64> {
        let e = inputs.iter().filter(|x| x.0 != 0.0).map(|x| x.1).max()?;
        let half = i64::from(f64::MAX_EXP / 2);
        // Even a subnormal mantissa at the largest exponent must clear this pass.
        let lower = i64::from(exponent(resolution)) + i64::from(f64::MANTISSA_DIGITS);
        let shift = e - e.clamp(lower.max(-half), half);
        for (x, y) in inputs.iter_mut().zip(w) {
            *y = x.value(-shift);
            if y.abs() < resolution {
                *y = 0.0;
            } else {
                x.0 = 0.0;
            }
        }
        Some(shift)
    }
}

/// At unit variance, the next prediction is gain times this observation
/// plus carry times its prediction. The last row has no successor.
struct Innovation {
    variance: f64,
    gain: Product,
    carry: Product,
}

enum Kronecker {
    Ar(un_ar1::Factor),
    Cs(un_cs::Factor),
}

impl Kronecker {
    fn solve(&self, w: &[Scaled]) -> Vec<Scaled> {
        match self {
            Self::Ar(f) => f.solve(w),
            Self::Cs(f) => f.solve(w),
        }
    }

    fn times(&self, w: &[Scaled], s: Option<usize>, t: Option<usize>) -> Vec<Scaled> {
        match self {
            Self::Ar(f) => f.times(w, s, t),
            Self::Cs(f) => f.times(w, s, t),
        }
    }

    fn trace(&self, s: usize, t: Option<usize>, product: bool) -> f64 {
        match self {
            Self::Ar(f) => f.trace(s, t, product),
            Self::Cs(f) => f.trace(s, t, product),
        }
    }
}

/// The residual block of one long REPEATED subject.
pub(super) struct Long {
    covtype: CovType,
    /// Positions in the caller's list of cases, in calculation order.
    order: Vec<usize>,
    /// The root of the regression weight (D^-1) at each place of `order`.
    root_g: Vec<f64>,
    gaps: Vec<usize>,
    /// Successive spatial correlations and their first and second parameter derivatives.
    transitions: Vec<Option<Transition>>,
    borders: Vec<border::Border>,
    kron: Option<Kronecker>,
    /// The residual block's own parameters, and where they start in θ.
    th: Vec<f64>,
    start: usize,
    ar: Vec<Innovation>,
    linked: Option<linked::Linked>,
    pub(super) logdet: f64,
}

impl Long {
    pub(super) fn new(model: &Model, th: &[f64], cases: &[usize]) -> Option<Long> {
        let block = model.residual_block(cases[0]);
        let (_, level) = model.repeated.as_ref()?;
        let th = th[block.start..block.start + block.count].to_vec();
        let mut kron = None;
        let (order, gaps, transitions) = if block.covtype == CovType::UnCs {
            let (order, factor) = un_cs::Factor::new(block, &th, cases, level)?;
            kron = Some(Kronecker::Cs(factor));
            (order, Vec::new(), Vec::new())
        } else if block.covtype == CovType::UnAr1 {
            let (order, factor) = un_ar1::Factor::new(block, &th, cases, level)?;
            kron = Some(Kronecker::Ar(factor));
            (order, Vec::new(), Vec::new())
        } else if block.covtype.is_spatial() {
            let (order, off) = model.spatial_lines.get(&cases[0])?;
            let transitions = transitions(
                block.covtype,
                &th,
                order,
                |i| &model.coords[cases[i]],
                block.range_unit,
            );
            let mut order = order.clone();
            order.extend(off);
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
        let mut long = Long {
            covtype: block.covtype,
            order,
            root_g,
            gaps,
            transitions,
            borders: Vec::new(),
            kron,
            th,
            start: block.start,
            ar: Vec::new(),
            linked: None,
            logdet: 0.0,
        };
        if long.spatial() && long.transitions.len() + 1 < cases.len() {
            long.add_sites(|i| &model.coords[cases[i]], block.range_unit)?;
        }
        long.factor()
    }

    // At repeated positions the residual contrast is zero. Use the current
    // variance for the temporary diagonal so the correction scales with y.
    pub(super) fn ties(&self) -> impl Iterator<Item = (usize, f64, f64)> + '_ {
        self.transitions
            .iter()
            .enumerate()
            .filter(|(_, p)| p.is_none())
            .map(|(i, _)| i + 1)
            .chain(self.borders.iter().flat_map(|b| b.ties.clone()))
            .map(|i| (self.order[i], 1.0 / self.root_g[i], self.th[0]))
    }

    fn factor(mut self) -> Option<Long> {
        let m = self.order.len() as f64;
        let mut logdet = match self.covtype {
            CovType::UnAr1 | CovType::UnCs => match self.kron.as_ref()? {
                Kronecker::Ar(f) => f.logdet,
                Kronecker::Cs(f) => f.logdet,
            },
            CovType::SpExp | CovType::SpPow => {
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
            _ => m * self.th[0].ln() + self.factor_ar()?,
        };
        // B = D S D: log |B| = log |S| + 2 log |D|, D = 1 / root of the weight
        logdet -= 2.0 * self.root_g.iter().map(|r| r.ln()).sum::<f64>();
        if !logdet.is_finite() {
            return None;
        }
        self.logdet = logdet;
        Some(self)
    }

    fn ar_parameters<T: Num>(&self, th: &impl Fn(usize) -> T) -> (T, T) {
        let rho = th(1);
        let gamma = if self.covtype == CovType::Arma11 {
            th(2)
        } else {
            rho
        };
        (rho, gamma)
    }

    fn factor_ar(&mut self) -> Option<f64> {
        let (rho, gamma) = self.ar_parameters(&|i| self.th[i]);
        let (rho, gamma) = (Product::new(rho), Product::new(gamma));
        let one = Product::new(1.0);
        let mut explained = Product::default();
        let mut variance = one;
        let mut logdet = 0.0;
        self.ar.reserve(self.order.len());
        for &gap in &self.gaps {
            let below = (1..gap).fold(one, |x, _| x.times(rho));
            let b = gamma.times(below);
            // Keeping the low parts through the next pivot matters even
            // for three observations close to the positive definite boundary.
            let delta = rho.minus(gamma).times(below);
            let carry = delta.quotient(variance);
            let gain = b.minus(carry.times(explained));
            self.ar.push(Innovation {
                variance: variance.0,
                gain,
                carry,
            });
            explained = b.times(b).plus(delta.times(carry).times(explained));
            variance = one.minus(explained);
            if !(variance.0 > 0.0 && variance.0.is_finite()) {
                return None;
            }
            logdet += if explained.0 < 0.5 {
                (-explained.0).ln_1p()
            } else {
                variance.0.ln()
            };
        }
        self.ar.push(Innovation {
            variance: variance.0,
            gain: Product::default(),
            carry: Product::default(),
        });
        Some(logdet)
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
            (Scaled::new(v), Scaled::new(r), Scaled(row, i64::from(e)))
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
                v: n * v.v.ln() + (row.ln() + e as f64 * std::f64::consts::LN_2),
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
        let (rho, gamma) = self.ar_parameters(th);
        let mut out = v.to_vec();
        let mut left = T::of(0.0);
        let mut right = T::of(0.0);
        for i in 0..self.gaps.len() {
            let j = self.gaps.len() - 1 - i;
            left = rho
                .pow(self.gaps[i] - 1)
                .mul(gamma.mul(v[i]) + rho.mul(left));
            right = rho
                .pow(self.gaps[j] - 1)
                .mul(gamma.mul(v[j + 1]) + rho.mul(right));
            out[i + 1] = out[i + 1] + left;
            out[j] = out[j] + right;
        }
        out
    }

    /// log |S|.
    fn log_s(&self, th: &impl Fn(usize) -> Dual) -> Dual {
        if let Some(linked) = &self.linked {
            return linked.log(self, th);
        }
        let m = (self.order.len() - self.ties().count()) as f64;
        match self.covtype {
            CovType::Cs | CovType::Csr => self.compound_log(th),
            _ => {
                // Differentiate m log(variance) without squaring the variance or its reciprocal.
                let v = th(0);
                let scale = Dual {
                    v: m * v.v.ln(),
                    a: m * v.a / v.v,
                    b: m * v.b / v.v,
                    ab: -m * v.a * v.b / v.v / v.v,
                };
                if self.spatial() {
                    let scale = self
                        .borders
                        .iter()
                        .fold(scale, |acc, b| acc + b.logdet(th(1)));
                    return self.transitions.iter().flatten().fold(scale, |acc, p| {
                        let slope = -2.0 * p.phi * p.first;
                        let curvature =
                            -2.0 * (p.phi * p.second + (1.0 + p.phi * p.phi) * p.first * p.first);
                        acc + th(1).chain(2.0 * p.root.ln(), slope, curvature)
                    });
                }
                // Differentiate the explained variance with the same pivots used for the solve.
                let (rho, gamma) = self.ar_parameters(th);
                let one = Dual::constant(1.0);
                let mut explained = Dual::constant(0.0);
                let mut variance = one;
                let mut log = scale;
                for (&gap, step) in self.gaps.iter().zip(&self.ar[1..]) {
                    let below = rho.pow(gap - 1);
                    let b = gamma.mul(below);
                    let delta = (rho - gamma).mul(below);
                    explained = b.mul(b) + delta.mul(delta).mul(explained).mul(variance.recip());
                    variance = one - explained;
                    variance.v = step.variance;
                    log = log + variance.ln();
                }
                log
            }
        }
    }

    // Keep both weight transformations inside the exponent range of the block operation.
    fn weighted(
        &self,
        v: &[f64],
        inverse: bool,
        kron: impl FnOnce(&Kronecker, &[Scaled]) -> Vec<Scaled>,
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
        // Keep the entire vector in one expansion. Separately rounded passes
        // can lose a small remainder when their leading terms cancel.
        if let Some(f) = &self.kron {
            if inputs.iter().all(|x| x.0 == 0.0) {
                return out;
            }
            for ((&a, &r), x) in self.order.iter().zip(&self.root_g).zip(kron(f, &inputs)) {
                out[a] = weight(r, x.0).value(x.1);
            }
            return out;
        }
        let mut w = vec![0.0; v.len()];
        while let Some(shift) = Scaled::pass(&mut inputs, &mut w, f64::MIN_POSITIVE) {
            for ((&a, &r), x) in self.order.iter().zip(&self.root_g).zip(apply(&w)) {
                out[a] += weight(r, x.0).value(shift + x.1);
            }
        }
        out
    }

    pub(super) fn spatial(&self) -> bool {
        self.covtype.is_spatial()
    }

    /// W (v - shift) in case order. Difference before centering or fitting
    /// so a small contrast survives even when the overall level is large.
    pub(super) fn innovations(&self, v: &[f64], shift: f64) -> Vec<f64> {
        let mut out = vec![0.0; v.len()];
        let mut prev = 0;
        out[self.order[0]] = self.root_g[0] * (v[self.order[0]] - shift);
        for (i, step) in self.transitions.iter().enumerate() {
            let (a, b) = (self.order[prev], self.order[i + 1]);
            let (ra, rb) = (self.root_g[prev], self.root_g[i + 1]);
            let prior = ra * (v[a] - shift);
            let diff = rb.mul_add(v[b] - v[a], (rb - ra) * (v[a] - shift));
            if let Some(p) = step {
                // Near one, use (1 - phi) / root = root / (1 + phi).
                // Below half, direct prediction preserves a weak correlation.
                out[b] = if p.phi > 0.5 {
                    diff / p.root + (p.root / (1.0 + p.phi)) * prior
                } else {
                    (-p.phi).mul_add(prior, rb * (v[b] - shift)) / p.root
                };
                prev = i + 1;
            } else {
                out[b] = diff;
            }
        }
        for b in &self.borders {
            out[b.off] = b.innovation(self, v, shift, &out);
            let ra = self.root_g[b.ties.start - 1];
            for i in b.ties.clone() {
                let j = self.order[i];
                let rb = self.root_g[i];
                out[j] = rb.mul_add(v[j] - v[b.off], (rb - ra) * (v[b.off] - shift));
            }
        }
        out
    }

    /// R W' v in original case units. Tied measurements share one residual.
    pub(super) fn residual(&self, v: &[f64]) -> Vec<f64> {
        if !self.spatial() {
            return self.times(What::Value, v);
        }
        let mut out = vec![0.0; v.len()];
        let mut y = self.th[0] * v[self.order[0]];
        out[self.order[0]] = y;
        for (i, step) in self.transitions.iter().enumerate() {
            let a = self.order[i + 1];
            if let Some(p) = step {
                y = p.phi.mul_add(y, p.root * (self.th[0] * v[a]));
            }
            out[a] = y;
        }
        for b in &self.borders {
            let value = b.residual(self, v, out[self.order[b.anchor]]);
            out[b.off] = value;
            for i in b.ties.clone() {
                out[self.order[i]] = value;
            }
        }
        for (&j, &root) in self.order.iter().zip(&self.root_g) {
            out[j] /= root;
        }
        out
    }

    /// B^-1 v in the fit basis. For spatial blocks W B W' is diagonal,
    /// including the temporary contrasts at duplicate positions.
    pub(super) fn solve(&self, v: &[f64]) -> Vec<f64> {
        if self.spatial() {
            return v.iter().map(|x| x / self.th[0]).collect();
        }
        self.weighted(v, true, Kronecker::solve, |w| match self.covtype {
            CovType::Cs | CovType::Csr => self.compound_apply(w, true, self.th[0]),
            _ => {
                if let Some(linked) = &self.linked {
                    return linked.solve(w);
                }
                let variance = Scaled::new(self.th[0]);
                let mut prediction = Product::default();
                let mut out = Vec::with_capacity(w.len());
                for (&y, step) in w.iter().zip(&self.ar) {
                    let y = Product::new(y);
                    out.push(y.minus(prediction).quotient(Product::new(step.variance)));
                    prediction = step.gain.times(y).plus(step.carry.times(prediction));
                }
                let mut tail = Product::default();
                for (e, step) in out.iter_mut().zip(&self.ar).rev() {
                    let x = e.minus(step.gain.times(tail));
                    tail = e.plus(step.carry.times(tail));
                    *e = x;
                }
                out.into_iter().map(|x| variance.divide(x.0)).collect()
            }
        })
    }

    /// B v (what = Value), B_s v (D1) or B_st v (D2); zero for another block's parameters.
    pub(super) fn times(&self, what: What, v: &[f64]) -> Vec<f64> {
        let Some((s, t)) = self.local(what) else {
            return vec![0.0; v.len()];
        };
        if self.spatial() {
            let mut out = self.spatial_times(v, s, t, seeded(&self.th, s, t)(0));
            for b in &self.borders {
                b.apply(self.th[0], s, t, v, &mut out);
            }
            return out;
        }
        self.weighted(v, false, |f, w| f.times(w, s, t), |w| self.s_times(w, s, t))
    }

    // Differentiate W S W' holding W fixed at the evaluation point. For
    // delta = (perturbed phi - phi) / root^2 the diagonal is 1 - 2 phi delta.
    // Entry i < j is left_i times the intervening correlations times right_j.
    fn spatial_times(
        &self,
        v: &[f64],
        s: Option<usize>,
        t: Option<usize>,
        variance: Dual,
    ) -> Vec<f64> {
        let mut out = vec![0.0; v.len()];
        let th = seeded(&self.th, s, t);
        let extract = |x: Dual| {
            let y = variance.mul(x);
            match (s, t) {
                (_, Some(_)) => y.ab,
                (Some(_), _) => y.a,
                _ => y.v,
            }
        };
        let terms = |p: &Transition| {
            let delta = th(1).chain(0.0, p.first, p.second);
            let right = Dual::constant(p.root).mul(delta);
            let left = Dual::constant(p.root) - Dual::constant(p.phi).mul(right);
            let corr = Dual::constant(p.phi) + Dual::constant(p.root).mul(right);
            (
                left,
                right,
                corr,
                Dual::constant(1.0) - Dual::constant(2.0 * p.phi).mul(delta),
            )
        };
        let head = self.order[0];
        let mut sum = Dual::constant(v[head]);
        out[head] = extract(sum);
        for (step, &a) in self.transitions.iter().zip(&self.order[1..]) {
            if let Some(p) = step {
                let (left, right, corr, diag) = terms(p);
                let x = Dual::constant(v[a]);
                out[a] = extract(diag.mul(x) + right.mul(sum));
                sum = left.mul(x) + corr.mul(sum);
            }
        }
        sum = Dual::constant(0.0);
        for (step, &a) in self.transitions.iter().zip(&self.order[1..]).rev() {
            if let Some(p) = step {
                let (left, right, corr, _) = terms(p);
                out[a] += extract(left.mul(sum));
                sum = right.mul(Dual::constant(v[a])) + corr.mul(sum);
            }
        }
        out[head] += extract(sum);
        out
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
        if let Some(factor) = &self.kron {
            return match self.local(what) {
                Some((Some(s), t)) => factor.trace(s, t, false),
                _ => 0.0,
            };
        }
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
        if let Some(factor) = &self.kron {
            return factor.trace(s, Some(t), true);
        }
        self.second(s, t) - self.log_s(&seeded(&self.th, Some(s), Some(t))).ab
    }

    /// tr(S^-1 S_st) for local parameters s and t.
    fn second(&self, s: usize, t: usize) -> f64 {
        let th = seeded(&self.th, Some(s), Some(t));
        if let Some(linked) = &self.linked {
            return linked.second(self, &th);
        }
        match self.covtype {
            CovType::Cs => 0.0,
            CovType::Csr if s == t => 0.0,
            _ if s == 0 && t == 0 => 0.0,
            // S = variance times a correlation matrix independent of the variance.
            _ if s == 0 || t == 0 => self.trace(What::D1(self.start + s.max(t))) / self.th[0],
            CovType::SpExp | CovType::SpPow => {
                self.borders.iter().map(|b| b.second).sum::<f64>()
                    - 2.0
                        * self
                            .transitions
                            .iter()
                            .flatten()
                            .map(|p| p.phi * p.second)
                            .sum::<f64>()
            }
            _ => {
                // For i < j the inverse entry is gain_i times the intervening
                // carries times c_j. Differentiate only the covariance factors.
                let (rho, gamma) = self.ar_parameters(&th);
                let mut h = 0.0;
                let mut tail = Dual::constant(0.0);
                let mut sum = Dual::constant(0.0);
                for (i, step) in self.ar.iter().enumerate().rev() {
                    let inv = 1.0 / step.variance;
                    let c = step.carry.0 * step.gain.0 * h - inv;
                    h = inv + step.carry.0 * step.carry.0 * h;
                    if let Some(&gap) = self.gaps.get(i) {
                        let row = rho.pow(gap - 1).mul(tail);
                        sum = sum + Dual::constant(step.gain.0).mul(row);
                        tail = Dual::constant(c) + Dual::constant(step.carry.0).mul(rho).mul(row);
                    } else {
                        tail = Dual::constant(c);
                    }
                }
                2.0 * gamma.mul(sum).ab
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
            borders: Vec::new(),
            kron: None,
            th,
            start: 0,
            ar: Vec::new(),
            linked: None,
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

    #[test]
    fn arma_zero_gamma_preserves_identity_and_derivatives_near_both_rho_endpoints() {
        let n = 2001;
        let mut v = vec![0.0; n];
        v[..2].copy_from_slice(&[0.25, 4.0]);
        let mut unit = vec![0.0; n];
        unit[0] = 1.0;
        let edge = 1.0_f64.next_down();
        for rho in [edge, -edge] {
            let b = unit_weight_block(CovType::Arma11, vec![1.0, rho, 0.0], n)
                .factor()
                .unwrap();
            for result in [b.solve(&v), b.times(What::Value, &v)] {
                for (i, &x) in result.iter().enumerate() {
                    assert_eq!(x, v[i], "rho={rho}, i={i}");
                }
            }
            assert!(b.times(What::D1(1), &v).iter().all(|&x| x == 0.0));

            // At lag k the gamma derivative is rho^(k-1). Its square
            // occurs twice for each of the n-k pairs in the product trace.
            let gamma = b.times(What::D1(2), &unit);
            let mixed = b.times(What::D2(1, 2), &unit);
            assert_eq!(gamma[0], 0.0);
            assert_eq!(mixed[0], 0.0);
            assert_eq!(mixed[1], 0.0);
            let mut trace = 0.0;
            for k in 1..n {
                let p = k as i32 - 1;
                let d = rho.powi(p);
                relative(gamma[k], d);
                if p > 0 {
                    relative(mixed[k], f64::from(p) * rho.powi(p - 1));
                }
                trace += 2.0 * (n - k) as f64 * d * d;
            }
            relative(b.trace2(What::D1(2), What::D1(2)), trace);
            assert_eq!(b.trace2(What::D1(1), What::D1(2)), 0.0);
        }
    }

    #[test]
    fn arma_with_gaps_near_both_rho_endpoints() {
        let levels = [0, 1, 3, 6, 10];
        let v = [2.0, -1.0, 0.5, 3.0, -2.0];
        for sign in [1.0, -1.0] {
            let th = vec![1.25, sign * 1.0_f64.next_down(), sign * 0.25];
            let matrix = dense(true, &th, &levels);
            let mut b = unit_weight_block(CovType::Arma11, th, levels.len());
            b.gaps = levels.windows(2).map(|w| w[1] - w[0]).collect();
            let b = b.factor().unwrap();
            let (inverse, logdet) = crate::mixed::cholesky_inverse(&matrix).unwrap();
            relative(b.logdet, logdet);
            for (got, expected) in [
                (b.solve(&v), times(&inverse, &v)),
                (b.times(What::Value, &v), times(&matrix, &v)),
            ] {
                for (a, e) in got.into_iter().zip(expected) {
                    assert!((a - e).abs() < 1e-12, "{a} vs {e}");
                }
            }
            // Dense contractions at the limit, where each off-diagonal is
            // sign^lag / 4 at unit variance. The derivatives retain the lags.
            for s in [1, 2] {
                relative(b.trace(What::D1(s)), -sign * 10.0 / 3.0);
            }
            relative(b.trace(What::D2(1, 1)), -50.0 / 3.0);
            relative(b.trace(What::D2(1, 2)), -40.0 / 3.0);
            relative(b.trace2(What::D1(1), What::D1(1)), 451.0 / 18.0);
            relative(b.trace2(What::D1(1), What::D1(2)), 100.0 / 9.0);
        }
    }

    #[test]
    fn arma_pivots_distinguish_nearly_singular_triples() {
        // With gaps 1,1 the determinant is (1-rg)(1+rg-2g²).
        // The large gaps leave less than 1e-23 coupling between triples.
        for (rho, gamma, positive) in [
            (-0.6527777777777776, 0.5625, true),
            (0.04619565217391303, 0.71875, false),
        ] {
            let mut b = unit_weight_block(CovType::Arma11, vec![1.0, rho, gamma], 2001);
            b.gaps = [1, 1, 128].into_iter().cycle().take(2000).collect();
            assert_eq!(b.factor().is_some(), positive);
        }
    }

    #[test]
    fn ar_solve_keeps_small_innovations_before_dividing() {
        let rho = 1.0_f64.next_down();
        for (kind, th) in [
            (CovType::Ar1, vec![1.0, rho]),
            (CovType::Arma11, vec![1.0, rho, rho]),
        ] {
            let b = unit_weight_block(kind, th, 2001).factor().unwrap();
            let x = b.solve(&[1.5; 2001]);
            relative(x[0], 1.5 / (1.0 + rho));
            relative(x[2000], 1.5 / (1.0 + rho));
        }
    }

    fn check_arma_scale(variance: f64) {
        // At rho = 0, triples separated by four levels are independent through order two.
        // Each correlation determinant is 1 - 2g^2 + 2g^3 rho - g^2 rho^2.
        let g = 0.25;
        let mut long = unit_weight_block(CovType::Arma11, vec![variance, 0.0, g], 2049);
        long.gaps = [1, 1, 4].into_iter().cycle().take(2048).collect();
        let long = long.factor().expect("positive definite triples");
        assert!(
            long.ar
                .iter()
                .all(|p| p.variance.is_finite() && p.variance > 0.0)
        );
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
    fn line_test_uses_exact_offsets_and_accepts_repeated_points() {
        let tiny = f64::from_bits(1);
        let mut coords =
            [-f64::MAX, -f64::MAX, f64::MAX, tiny, -0.0, 0.0].map(|x| vec![7.0, x, -x]);
        let cases = [0, 1, 2, 3, 4, 5];
        assert!(on_line(&coords, &cases[..2]));
        assert!(on_line(&coords, &cases));
        // Both subtractions from the first point round away this bend.
        coords[3][2] = 0.0;
        assert!(!on_line(&coords, &cases));
        assert!(!on_line(&coords, &[4, 5, 3, 2, 0]));
        coords[3][2] = -tiny;
        coords[5][0] = 7_f64.next_up();
        assert!(!on_line(&coords, &cases));
    }

    #[test]
    fn diagonal_gaps_keep_their_scale_through_the_innovation_root() {
        let tiny = f64::from_bits(1);
        let diagonal = |x: f64| vec![9.0, x, -x];
        let transition = |kind, r, unit, a, b| {
            let coords = [diagonal(a), diagonal(b)];
            transitions(kind, &[1.0, r], &[0, 1], |i| &coords[i], unit)
                .pop()
                .unwrap()
                .unwrap()
        };
        let h = tiny.sqrt() * 2_f64.powf(0.25);
        let p = transition(CovType::SpPow, 0.5, 1.0, 0.0, tiny);
        relative(p.root, h * (2.0 * 2_f64.ln()).sqrt());
        for unit in [1.0, 1e200] {
            let p = transition(CovType::SpExp, 2.0, unit, 0.0, tiny);
            relative(p.root, h / unit.sqrt());
        }
        let p = transition(CovType::SpExp, 1e-200, 1e200, 0.0, 1e-200);
        relative(p.root, 1e-100 * 2_f64.powf(0.75));
        let p = transition(CovType::SpExp, f64::MAX, 1.0, -f64::MAX, f64::MAX);
        relative(p.phi, (-2.0 * 2_f64.sqrt()).exp());
        let p = transition(CovType::SpPow, 0.5, 1.0, -f64::MAX, f64::MAX);
        assert_eq!((p.phi, p.root, p.first, p.second), (0.0, 1.0, 0.0, 0.0));
    }

    #[test]
    fn line_neighbors_use_all_axes_and_count_signed_zero_ties() {
        let coords = [3.0, -0.0, 1.0, 0.0].map(|t| vec![8.0, 3.0 * t, -4.0 * t]);
        let mut near = Vec::new();
        nearest(
            &coords,
            &[0, 1, 2],
            &layout(&coords, &[0, 1, 2]).unwrap(),
            1.0,
            &mut near,
        );
        assert_eq!(near, [5.0, 5.0, 10.0]);
        let range = 5.0 / 2_f64.ln();
        relative(
            super::super::spatial_start(CovType::SpExp, &near, &[]),
            20.0 / 3.0 / 2_f64.ln(),
        );
        near.clear();
        nearest(
            &coords,
            &[0, 1, 2, 3],
            &layout(&coords, &[0, 1, 2, 3]).unwrap(),
            1.0,
            &mut near,
        );
        assert_eq!(near, [5.0, 5.0, 5.0, 10.0]);
        let order = coordinate_order(&coords, &[0, 1, 2, 3]);
        for (kind, rate) in [(CovType::SpExp, range), (CovType::SpPow, 0.5_f64.powf(0.2))] {
            let steps = transitions(kind, &[1.0, rate], &order, |i| &coords[i], 1.0);
            assert!(steps[0].is_none());
            relative(steps[1].as_ref().unwrap().phi, 0.5);
            relative(steps[2].as_ref().unwrap().phi, 0.25);
        }
    }

    #[test]
    fn nearest_distinct_positions_count_each_member_of_a_tie() {
        let coords = [4.0, 7.0, 4.0, 0.0, 2.0, 4.0].map(|x| vec![x]);
        let mut near = Vec::new();
        nearest(
            &coords,
            &[2, 1, 0, 4, 3, 5],
            &layout(&coords, &[2, 1, 0, 4, 3, 5]).unwrap(),
            2.0,
            &mut near,
        );
        assert_eq!(near, [1.0, 1.0, 1.0, 1.0, 1.0, 1.5]);
    }

    #[test]
    fn exponential_distinct_gap_below_correlation_precision() {
        // At these gaps the first-order expansion 1 - phi = gap / range
        // is exact to working precision, including after a change of units.
        for (gap, unit) in [(1e-24_f64, 1.0_f64), (1e-200, 1e200)] {
            let coords = [vec![0.0], vec![gap]];
            let mut b = unit_weight_block(CovType::SpExp, vec![3.0, 2.0], 2);
            b.transitions = transitions(b.covtype, &b.th, &b.order, |i| &coords[i], unit);
            let b = b.factor().unwrap();
            assert_eq!(b.ties().count(), 0);
            let h = gap.sqrt() / unit.sqrt();
            relative(b.logdet, 9.0_f64.ln() + gap.ln() - unit.ln());
            relative(b.innovations(&[2.0, 2.0], 0.0)[1], h);
            relative(b.innovations(&[0.0, h], 1.0)[1], 1.0);
            let (d, dd) = (What::D1(1), What::D2(1, 1));
            relative(b.trace(d), -0.5);
            relative(b.trace(dd), 0.5);
            relative(b.trace2(d, d), 0.25);
            for (what, sign) in [(d, 1.0), (dd, -1.0)] {
                let v = b.times(what, &[0.0, 1.0]);
                relative(v[0], sign * 0.75 * h);
                relative(v[1], -sign * 1.5);
            }
        }
    }

    #[test]
    fn power_transition_preserves_tiny_roots_and_derivatives() {
        let rho = 1.0 - f64::EPSILON;
        let gap = f64::from_bits(1);
        let p = power_transition(Scaled::new(gap), rho, 1.0);
        assert_eq!(p.phi, 1.0);
        relative(p.root, gap.sqrt() * (2.0 * f64::EPSILON).sqrt());
        relative(p.first, 0.5 / f64::EPSILON);
        relative(p.second, -0.5 / f64::EPSILON);
        for (d, first, second) in [
            (1.0, 1.0, 0.0),
            (1.75, 1.75e-150, 1.3125e50),
            (2.0, 2e-200, 2.0),
            (3.0, 0.0, 6e-200),
            (f64::MAX, 0.0, 0.0),
            (f64::INFINITY, 0.0, 0.0),
        ] {
            let p = power_transition(Scaled::new(d), 1e-200, 1.0);
            relative(p.first, first);
            relative(p.second, second);
        }
    }

    #[test]
    fn extra_site_preserves_small_gaps_and_unweighted_anchor() {
        for gap in [1e-75, 0.25] {
            let mut coords: Vec<_> = (0..6).map(|i| vec![i as f64, i as f64, 0.0]).collect();
            coords.push(vec![0.0, 0.0, gap]);
            let mut b = unit_weight_block(CovType::SpExp, vec![1.0, 2.0], 7);
            b.transitions = transitions(b.covtype, &b.th, &b.order[..6], |i| &coords[i], 1.0);
            b.add_sites(|i| &coords[i], 1.0).unwrap();
            let mut x = [0.0; 7];
            x[6] = gap.sqrt();
            if gap < f64::EPSILON {
                relative(b.innovations(&x, 0.0)[6], 1.0);
            }
            b.root_g[0] = 1e150;
            b.root_g[6] = 1e-100;
            x[0] = 1e-200;
            x[6] = 0.0;
            relative(b.residual(&x)[6], (-gap / 2.0).exp() * 1e-100);
        }
    }

    #[test]
    fn almost_collinear_site_preserves_the_next_innovation() {
        for gap in [1e-10_f64, 1e-75] {
            let coords = [
                vec![0.0, 0.0],
                vec![2.0, 0.0],
                vec![4.0, 0.0],
                vec![1.0, gap],
                vec![0.5, gap],
            ];
            for n in [4, 5] {
                let mut b = unit_weight_block(CovType::SpExp, vec![1.0, 2.0], n);
                b.transitions = transitions(b.covtype, &b.th, &b.order[..3], |i| &coords[i], 1.0);
                b.add_sites(|i| &coords[i], 1.0).unwrap();
                // The difference in the two exponents is gap^2 / 6 to leading order.
                let expected = (-1.5_f64).exp() / (6.0 * (1.0 - (-2.0_f64).exp()).sqrt());
                let mut input = vec![0.0; n];
                input[2] = gap.powi(-2);
                relative(b.residual(&input)[3], expected);
            }
        }
    }

    #[test]
    fn close_pairs_off_the_line_keep_their_conditional_variance() {
        let mut coords: Vec<_> = (-3..=3).map(|i| vec![f64::from(i), 0.0, 0.0]).collect();
        coords.extend([
            vec![0.0, 0.75, 2_f64.powi(-80)],
            vec![0.0, 0.75, 0.0],
            vec![0.0, 2_f64.powi(-100), 0.0],
            vec![0.0, 2_f64.powi(-100), 2_f64.powi(-120)],
        ]);
        // Dense elimination at 185 decimal digits and central differences of log |R|.
        for (kind, rate, ld, first, second) in [
            (
                CovType::SpExp,
                2.0,
                -211.42588056473306,
                -3.617717267345466,
                1.2353779152983853,
            ),
            (
                CovType::SpPow,
                0.5,
                -209.19257813886,
                -18.51551237856203,
                -38.86718079850778,
            ),
        ] {
            for reverse in [false, true] {
                let mut b = unit_weight_block(kind, vec![1.0, rate], coords.len());
                if reverse {
                    b.order[7..].reverse();
                }
                b.transitions = transitions(kind, &b.th, &b.order[..7], |i| &coords[i], 1.0);
                b.add_sites(|i| &coords[i], 1.0).unwrap();
                let log = b.log_s(&seeded(&b.th, Some(1), Some(1)));
                relative(log.v, ld);
                relative(log.a, first);
                relative(log.ab, second);
            }
        }
    }

    #[test]
    fn spatial_matches_dense_products_and_traces_in_input_order() {
        for (diagonal, offset) in [(false, 0.0), (true, 0.0), (true, 0.5), (true, 2.0)] {
            check_spatial(CovType::SpExp, 1.75, 1e170, diagonal, offset);
            check_spatial(CovType::SpPow, 0.63, 1.0, diagonal, offset);
        }
    }

    fn check_spatial(kind: CovType, r: f64, unit: f64, diagonal: bool, offset: f64) {
        use crate::mixed::{cholesky_inverse, product, trace_product};
        let pos: [f64; 6] = [2.4, -0.5, 0.0, 8.5, -1.0, 2.35];
        let roots = [2.0, 0.5, 0.8, 1.25, 1.0, 1.5];
        let x = [0.4, 1.0, -0.25, 1.4, -2.0, 0.3];
        let v = 2.5;
        let corr = |d: f64| {
            if kind == CovType::SpPow {
                r.powf(d)
            } else {
                (-d / r).exp()
            }
        };
        let mut coords = pos.map(|p| {
            if diagonal {
                let t = p * unit * 0.5;
                vec![7.0, t, -t, t, -t]
            } else {
                vec![p * unit]
            }
        });
        coords[2][0] += offset * unit;
        let (order, extra) = layout(&coords, &[0, 1, 2, 3, 4, 5]).unwrap();
        assert_eq!(extra, if offset != 0.0 { vec![2] } else { vec![] });
        let mut block = unit_weight_block(kind, vec![v, r], x.len());
        block.start = 2;
        block.transitions = transitions(kind, &block.th, &order, |i| &coords[i], unit);
        block.order = order;
        block.order.extend(&extra);
        block.root_g = block.order.iter().map(|&i| roots[i]).collect();
        block.add_sites(|j| &coords[j], unit).unwrap();
        let block = block.factor().unwrap();
        // Differentiate each pair's covariance directly in the original order.
        let dense = |what| -> Vec<Vec<f64>> {
            (0..x.len())
                .map(|i| {
                    (0..x.len())
                        .map(|j| {
                            let dy = if (i == 2) != (j == 2) { offset } else { 0.0 };
                            let d = (pos[i] - pos[j]).hypot(dy);
                            let c = corr(d) / roots[i] / roots[j];
                            let (u, k) = if kind == CovType::SpPow {
                                (d, 1.0)
                            } else {
                                (d / r, 2.0)
                            };
                            match what {
                                What::Value => v * c,
                                What::D1(2) => c,
                                What::D1(3) => v * c * u / r,
                                What::D2(2, 3) | What::D2(3, 2) => c * u / r,
                                What::D2(3, 3) => v * c * u * (u - k) / (r * r),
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
        // W in case order, formed independently to take the solve back to
        // the input basis and put the dense derivatives into the fit basis.
        let mut w = vec![vec![0.0; x.len()]; x.len()];
        w[4][4] = roots[4];
        let mut line = vec![4, 1, 2, 5, 0, 3];
        for i in extra {
            line.retain(|&j| j != i);
            // W' W = v B^-1 and only row i of W touches column i.
            let scale = (v / inv[i][i]).sqrt();
            w[i] = inv[i].iter().map(|a| a * scale).collect();
        }
        for pair in line.windows(2) {
            let (i, j) = (pair[0], pair[1]);
            let phi = corr(pos[j] - pos[i]);
            let root = (1.0 - phi * phi).sqrt();
            w[j][i] = -phi * roots[i] / root;
            w[j][j] = roots[j] / root;
        }
        let wt = crate::matrix::transpose(&w);
        let q = block.solve(&block.innovations(&x, 0.0));
        for (a, b) in times(&wt, &q).into_iter().zip(times(&inv, &x)) {
            check(a, b);
        }
        for (a, b) in block.residual(&q).into_iter().zip(x) {
            check(a, b);
        }
        let compare = |what| {
            let d = dense(what);
            let wd = product(&product(&w, &d), &wt);
            for (a, b) in block.times(what, &x).into_iter().zip(times(&wd, &x)) {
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
    fn ar_innovations_match_the_dense_structure() {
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
