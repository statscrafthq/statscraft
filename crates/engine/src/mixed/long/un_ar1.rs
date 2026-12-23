//! Scalar innovations in (wave, outcome) order. Observations in the same wave
//! have transition one. Only the pivot of an observed outcome must be positive.
//! The state may include outcomes whose joint covariance is indefinite.

use super::range::{Fast, Scalar, Sum};
use super::un_cs::{index, minor};
use super::{Dual, Scaled};
use crate::mixed::Block;

struct Step {
    k: usize,
    pivot: Scaled,
    gain: Vec<Scaled>,
    // Transition from the previous observation, its derivatives and 1 - a^2.
    lag: Dual<Scaled>,
    noise: Scaled,
}

pub(super) struct Factor {
    width: usize,
    parameters: Vec<usize>,
    u: Vec<Scaled>,
    rate: usize,
    steps: Vec<Step>,
    pub(super) logdet: f64,
}

fn transition(rho: f64, mut gap: usize) -> (Dual<Scaled>, Scaled) {
    let one = Scaled::from(1.0);
    let mut base = Dual::constant(rho);
    base.a = one;
    base.b = one;
    let mut a = Dual::constant(1.0);
    let mut q = Scaled::from(0.0);
    let mut noise = (one - base.v) * (one + base.v);
    while gap != 0 {
        if gap & 1 != 0 {
            q = noise + base.v * base.v * q;
            a = a.product(base);
        }
        gap >>= 1;
        if gap != 0 {
            noise = noise * (one + base.v * base.v);
            base = base.product(base);
        }
    }
    (a, q)
}

impl Factor {
    pub(super) fn new(
        block: &Block,
        th: &[f64],
        cases: &[usize],
        level: &[usize],
    ) -> Option<(Vec<usize>, Self)> {
        let wave = |i: usize| level[cases[i]] % block.second;
        let outcome = |i: usize| level[cases[i]] / block.second;
        let mut order: Vec<_> = (0..cases.len()).collect();
        order.sort_unstable_by_key(|&i| (wave(i), outcome(i)));
        let mut active: Vec<_> = order.iter().copied().map(outcome).collect();
        active.sort_unstable();
        active.dedup();
        let width = active.len();
        let parameters: Vec<_> = active
            .iter()
            .flat_map(|&i| active.iter().map(move |&j| index(i, j)))
            .collect();
        let u: Vec<_> = parameters.iter().map(|&j| Scaled::from(th[j])).collect();
        let rate = th.len() - 1;
        let mut p = u.clone();
        let mut steps = Vec::with_capacity(order.len());
        let mut previous = order[0];
        let mut logdet = Sum::new();
        let zero = Scaled::from(0.0);
        for &row in &order {
            let k = active.binary_search(&outcome(row)).ok()?;
            let gap = wave(row) - wave(previous);
            previous = row;
            let (lag, noise) = transition(th[rate], gap);
            if gap != 0 {
                for (x, &v) in p.iter_mut().zip(&u) {
                    *x = lag.v * lag.v * *x + noise * v;
                }
            }
            let pivot = p[k * width + k];
            if !(pivot.0 > 0.0 && pivot.0.is_finite()) {
                return None;
            }
            logdet.add(Fast(pivot.log()));
            let column = p[k * width..(k + 1) * width].to_vec();
            let gain = column.iter().map(|&x| x / pivot).collect();
            for i in 0..width {
                for j in 0..=i {
                    let x = if i == k || j == k {
                        zero
                    } else {
                        minor(p[i * width + j], column[i], column[j], pivot) / pivot
                    };
                    p[i * width + j] = x;
                    p[j * width + i] = x;
                }
            }
            steps.push(Step {
                k,
                pivot,
                gain,
                lag,
                noise,
            });
        }
        Some((
            order,
            Self {
                width,
                parameters,
                u,
                rate,
                steps,
                logdet: logdet.value().0,
            },
        ))
    }

    pub(super) fn solve(&self, w: &[Scaled]) -> Vec<Scaled> {
        let zero = Scaled::from(0.0);
        let mut state = vec![zero; self.width];
        let mut out = Vec::with_capacity(w.len());
        for (step, &y) in self.steps.iter().zip(w) {
            let a = step.lag.v;
            let [high, low] = a.split(state[step.k]);
            let e = (y - high) - low;
            out.push(e / step.pivot);
            for (m, &g) in state.iter_mut().zip(&step.gain) {
                *m = a * *m + g * e;
            }
            state[step.k] = y;
        }
        // Apply the transpose of the innovation transform.
        state.fill(zero);
        let mut dot = Sum::new();
        for (step, x) in self.steps.iter().zip(&mut out).rev() {
            dot.0.clear();
            let later = state[step.k];
            state[step.k] = zero;
            dot.add(*x);
            for (&g, &m) in step.gain.iter().zip(&state) {
                dot.product(g, m);
            }
            state[step.k] = zero - dot.value();
            dot.add(later);
            *x = dot.value();
            for m in &mut state {
                *m = step.lag.v * *m;
            }
        }
        out
    }

    pub(super) fn times(&self, w: &[Scaled], s: Option<usize>, t: Option<usize>) -> Vec<Scaled> {
        let mut out = vec![Scaled::from(0.0); w.len()];
        let u = [s, t].into_iter().flatten().find(|&j| j != self.rate);
        if u.is_some() && t.is_some() && ![s, t].contains(&Some(self.rate)) {
            return out;
        }
        let derivatives = usize::from(s == Some(self.rate)) + usize::from(t == Some(self.rate));
        let mut state = vec![Dual::constant(0.0); self.width];
        let mut dot = Sum::new();
        // Combine the diagonal with both lag sums before rounding a cancellation.
        for reverse in [false, true] {
            state.fill(Dual::constant(0.0));
            for n in 0..w.len() {
                let i = if reverse { w.len() - 1 - n } else { n };
                let step = &self.steps[i];
                if !reverse {
                    for x in &mut state {
                        *x = x.product(step.lag);
                    }
                }
                dot.0.clear();
                dot.add(out[i]);
                for (j, x) in state.iter().enumerate() {
                    let h = step.k * self.width + j;
                    let v = match derivatives {
                        0 => x.v,
                        1 => x.a,
                        _ => x.ab,
                    };
                    let mut add = |value| match u {
                        None => dot.product(self.u[h], value),
                        Some(k) if k == self.parameters[h] => dot.add(value),
                        _ => (),
                    };
                    add(v);
                    if reverse && derivatives == 0 && step.k == j {
                        add(w[i]);
                    }
                }
                out[i] = dot.value();
                state[step.k].v = state[step.k].v + w[i];
                if reverse {
                    for x in &mut state {
                        *x = x.product(step.lag);
                    }
                }
            }
        }
        out
    }

    pub(super) fn trace(&self, s: usize, t: Option<usize>, product: bool) -> f64 {
        let (s, t) = (s.min(t.unwrap_or(s)), t.map(|j| s.max(j)));
        if t.is_some_and(|j| j != self.rate) && !product {
            return 0.0;
        }
        let fast = self.moments::<Fast>(s, t, product);
        if fast.0.is_finite() {
            fast.0
        } else {
            self.moments::<Scaled>(s, t, product).value(0)
        }
    }

    // M = Var(m), S and T are derivatives of the innovation covariance P.
    // For a trace product, W = Cov(m_s,m_t) + its transpose and C = Cov(m_s,m).
    // Differentiating each conditional normal gives p_s p_t / p^2 + W_kk / p.
    // For a direct second derivative hold the filter fixed. W is then the
    // second derivative of the error covariance and C the first derivative
    // of Cov(error, latent outcome) - U. These moments are formal on missing cells.
    fn moments<T: Scalar>(&self, s: usize, t: Option<usize>, product: bool) -> T {
        let n = self.width;
        let zero = T::from(0.0);
        let one = T::from(1.0);
        let two = T::from(2.0);
        let cast = |x: Scaled| T::shifted(x.0, x.1);
        let direction = |j| {
            self.parameters
                .iter()
                .map(|&k| if j == Some(k) { one } else { zero })
                .collect::<Vec<_>>()
        };
        let us = direction(Some(s));
        let ut = direction(t);
        let mut ps = us.clone();
        let mut pt = ut.clone();
        let mut m = vec![zero; n * n];
        let mut w = m.clone();
        let mut c = m.clone();
        let mut gain = vec![zero; n];
        let mut ds = gain.clone();
        let mut dt = gain.clone();
        let mut sum = Sum::new();
        let first = t.is_none();
        let rho = s == self.rate;
        let cross = t == Some(self.rate);
        for step in &self.steps {
            let k = step.k;
            let h = k * n + k;
            let p = cast(step.pivot);
            let a = cast(step.lag.v);
            let aa = a * a;
            let ad = a * cast(step.lag.a);
            let q = cast(step.noise);
            if !q.is_zero() {
                for ij in 0..n * n {
                    if !first {
                        w[ij] = aa * w[ij];
                        if cross {
                            let ji = (ij % n) * n + ij / n;
                            let term = ad * (c[ij] + c[ji]);
                            w[ij] = w[ij] + if rho { two * term } else { term };
                            if rho {
                                let change = if product {
                                    cast(step.lag.a) * cast(step.lag.a)
                                } else {
                                    zero - a * cast(step.lag.ab)
                                };
                                w[ij] = w[ij] + two * change * m[ij];
                            }
                        }
                    }
                    if first || product {
                        ps[ij] = aa * ps[ij]
                            + if rho {
                                zero - two * ad * m[ij]
                            } else {
                                q * us[ij]
                            };
                        if product {
                            pt[ij] = aa * pt[ij]
                                + if cross {
                                    zero - two * ad * m[ij]
                                } else {
                                    q * ut[ij]
                                };
                        }
                    }
                }
                if cross || rho {
                    for ij in 0..n * n {
                        c[ij] = aa * c[ij];
                        if rho {
                            let x = ad * m[ij];
                            c[ij] = if product { c[ij] + x } else { c[ij] - x };
                        }
                        m[ij] = aa * m[ij];
                    }
                }
            }

            sum.add(if first { ps[h] / p } else { w[h] / p });
            if product {
                sum.product(ps[h] / p, pt[h] / p);
            }
            for i in 0..n {
                gain[i] = cast(step.gain[i]);
                ds[i] = ps[i * n + k] - gain[i] * ps[h];
                dt[i] = pt[i * n + k] - gain[i] * pt[h];
            }
            // L = I - K H. Apply L on both sides before zeroing row and column k.
            for i in 0..n {
                let gi = gain[i];
                for j in 0..n {
                    let ij = i * n + j;
                    let gj = gain[j];
                    if rho || cross {
                        m[ij] = m[ij] + gi * gj * p;
                    }
                    if cross && i != k {
                        let update = if product {
                            ds[i] * gj
                        } else {
                            zero - gi * us[k * n + j]
                        };
                        c[ij] = c[ij] - gi * c[k * n + j] + update;
                    }
                    if i == k || j == k {
                        continue;
                    }
                    let project =
                        |x: &[T]| x[ij] - gi * x[k * n + j] - (x[i * n + k] - gi * x[h]) * gj;
                    if first || product {
                        ps[ij] = project(&ps);
                    }
                    if product {
                        pt[ij] = project(&pt);
                    }
                    if !first {
                        w[ij] = project(&w);
                        if product {
                            w[ij] = w[ij] + (ds[i] * dt[j] + dt[i] * ds[j]) / p;
                        }
                    }
                }
            }
            for j in 0..n {
                c[k * n + j] = if product { zero } else { zero - us[k * n + j] };
                for x in [&mut ps, &mut pt, &mut w] {
                    x[k * n + j] = zero;
                    x[j * n + k] = zero;
                }
            }
        }
        sum.value()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use statscraft_syntax::CovType;

    fn relative(x: f64, expected: f64) {
        assert!((x / expected - 1.0).abs() < 3e-12, "{x:e} vs {expected:e}");
    }

    #[test]
    fn only_observed_outcomes_must_have_positive_pivots() {
        let block = Block::new(CovType::UnAr1, 4, vec![], 0, 2);
        let pair = |u, rho| Factor::new(&block, &[1.0, u, 1.0, rho], &[1, 0], &[0, 3]);
        for rho in [0.25, -0.25] {
            let (order, f) = pair(2.0, rho).unwrap();
            assert_eq!(order, [1, 0]);
            relative(f.logdet, 0.75f64.ln());
            let y = [Scaled::from(1.0), Scaled::from(0.0)];
            let x = f.solve(&y);
            relative(x[0].value(0), 1.0 / 0.75);
            relative(x[1].value(0), -2.0 * rho / 0.75);
            relative(f.trace(3, None, false), -8.0 * rho / 0.75);
            relative(f.trace(1, Some(3), false), -4.0 * rho / 0.75);
            assert!(pair(1.0, rho).is_some());
        }
        for rho in [-0.75, -0.5, 0.5, 0.75] {
            assert!(pair(2.0, rho).is_none());
        }
    }

    #[test]
    fn signed_gaps_and_adjacent_correlations_keep_the_innovation_variance() {
        let n = 2051;
        let block = Block::new(CovType::UnAr1, n, vec![], 0, n);
        let levels: Vec<_> = (0..n).filter(|i| *i != 1 && *i != 4 && *i != 5).collect();
        let cases: Vec<_> = (0..levels.len()).rev().collect();
        for rho in [1.0f64.next_down(), (-1.0f64).next_up()] {
            let (_, f) = Factor::new(&block, &[1.0, rho], &cases, &levels).unwrap();
            let q = (1.0 - rho) * (1.0 + rho);
            let edges = levels.len() as f64 - 1.0;
            relative(f.logdet, edges * q.ln() + 6.0f64.ln());
            relative(f.trace(1, None, false), -2.0 * rho * edges / q);
            relative(f.trace(1, Some(1), true), 4.0 * edges / q / q);
            relative(f.trace(1, Some(1), false), -6.0 / q);
            let mut y = vec![Scaled::from(0.0); levels.len()];
            y[0] = Scaled::from(1.0);
            let x = f.solve(&y);
            relative(x[0].value(0), 0.5 / q);
            relative(x[1].value(0), -0.5 / q);
            let v = f.times(&y, Some(1), Some(1));
            relative(v[1].value(0), 2.0);
            relative(v[3].value(0), 30.0);
        }
    }

    #[test]
    fn remote_waves_keep_the_exponents_of_tiny_correlations() {
        let n = 3_000_001;
        let block = Block::new(CovType::UnAr1, n, vec![], 0, n);
        let (_, f) = Factor::new(&block, &[1.0, 2f64.powi(-1000)], &[0, 1], &[0, n - 1]).unwrap();
        assert_eq!(f.logdet, 0.0);
        assert_eq!(f.trace(1, Some(1), true), 0.0);
        let w = [Scaled::from(1.0), Scaled::from(0.0)];
        for v in [f.times(&w, None, None), f.solve(&w)] {
            assert_eq!(v[0].value(0), 1.0);
            assert_eq!(v[1].value(0), 0.0);
        }
    }

    #[test]
    fn opposing_lags_leave_the_small_diagonal_contribution() {
        let block = Block::new(CovType::UnAr1, 3, vec![], 0, 3);
        let (_, f) = Factor::new(&block, &[1.0, 0.5], &[0, 1, 2], &[0, 1, 2]).unwrap();
        let tiny = 2f64.powi(-600);
        let w = [2.0, tiny, -2.0].map(Scaled::from);
        assert_eq!(f.times(&w, None, None)[1].value(0), tiny);
    }

    #[test]
    fn late_outcomes_have_all_cross_derivatives_without_allocating_the_grid() {
        for waves in [2, 3, 100_000_000] {
            let b = Block::new(CovType::UnAr1, 5 * waves, vec![], 7, waves);
            assert!(b.group.is_empty());
            for k in 7..22 {
                assert!(b.touches(crate::mixed::What::D2(k, 22)));
                assert!(b.touches(crate::mixed::What::D2(22, k)));
            }
            assert_eq!(b.touches(crate::mixed::What::D2(22, 22)), waves >= 3);
        }
    }
}
