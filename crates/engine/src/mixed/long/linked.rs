//! Predict ARMA residuals and shared random coefficients together.
//! LowRank handles derivatives of the random covariance separately.

use super::{Dual, Long, Num, Scaled, What, seeded};
use crate::matrix::Matrix;
use crate::mixed::dot;
use std::ops::Range;

struct Step {
    at: usize,
    weight: Scaled,
    u: Vec<f64>,
    pivot: f64,
    gain: Vec<f64>,
    f: f64,
}

pub(in crate::mixed) struct Linked {
    pub(in crate::mixed) blocks: Vec<(Range<usize>, Long)>,
    steps: Vec<Step>,
    prior: Matrix,
}

// Use the current residual variance as a fixed unit throughout differentiation.
fn unit(v: Dual) -> Dual {
    Dual {
        v: 1.0,
        a: v.a / v.v,
        b: v.b / v.v,
        ab: 0.0,
    }
}

fn weighted_sum(x: &[Dual], z: &[f64]) -> Dual {
    x.iter().zip(z).fold(Dual::constant(0.0), |sum, (&a, &b)| {
        sum + a.mul(Dual::constant(b))
    })
}

impl Linked {
    pub(in crate::mixed) fn new(
        blocks: Vec<(Range<usize>, Long)>,
        z: &Matrix,
        covariance: &Matrix,
    ) -> Option<(Self, f64)> {
        let q = covariance.len();
        // Scale each coefficient separately, including zero variance directions.
        let units: Vec<_> = (0..q)
            .map(|j| {
                let v = covariance[j][j].abs();
                if v == 0.0 { 1.0 } else { v.sqrt() }
            })
            .collect();
        let prior = covariance
            .iter()
            .zip(&units)
            .map(|(row, a)| row.iter().zip(&units).map(|(x, b)| x / a / b).collect())
            .collect();
        let mut steps = Vec::with_capacity(z.len());
        let mut ld = 0.0;
        for (range, long) in &blocks {
            let scale = Scaled::new(long.th[0].sqrt());
            ld += range.len() as f64 * long.th[0].ln();
            for (&i, &root) in long.order.iter().zip(&long.root_g) {
                ld -= 2.0 * root.ln();
                let at = range.start + i;
                let weight = scale.divide(root);
                let mut u = vec![1.0];
                u.extend(
                    z[at]
                        .iter()
                        .zip(&units)
                        .map(|(&x, &a)| weight.times(x).times(a).value(0)),
                );
                steps.push(Step {
                    at,
                    weight,
                    u,
                    pivot: 0.0,
                    gain: Vec::new(),
                    f: 0.0,
                });
            }
        }
        let mut linked = Self {
            blocks,
            steps,
            prior,
        };
        let mut gains = Vec::with_capacity(z.len());
        ld += linked
            .log(None, None, |p, f, k| gains.push((p, f, k.to_vec())))
            .v;
        ld.is_finite().then_some(())?;
        for (step, (p, f, k)) in linked.steps.iter_mut().zip(gains) {
            step.pivot = p;
            step.f = f;
            step.gain = k;
        }
        Some((linked, ld))
    }

    // Only the coefficient covariance C carries across subject boundaries.
    fn log(
        &self,
        s: Option<usize>,
        t: Option<usize>,
        mut save: impl FnMut(f64, f64, &[f64]),
    ) -> Dual {
        let q = self.prior.len();
        let zero = Dual::constant(0.0);
        let mut c: Vec<Vec<Dual>> = self
            .prior
            .iter()
            .map(|row| row.iter().copied().map(Dual::constant).collect())
            .collect();
        let mut log = zero;
        let mut cross = vec![zero; q];
        let mut gain = vec![0.0; q + 1];
        let mut k = vec![zero; q];
        let mut h = vec![zero; q];
        for (range, long) in &self.blocks {
            let local = |i: usize| i.checked_sub(long.start);
            let th = seeded(&long.th, s.and_then(local), t.and_then(local));
            let (v, rho, gamma) = (unit(th(0)), th(1), th(2));
            let mut a = zero;
            let mut b = vec![zero; q];
            for (i, step) in self.steps[range.clone()].iter().enumerate() {
                let z = &step.u[1..];
                for j in 0..q {
                    cross[j] = weighted_sum(&c[j], z) - b[j];
                }
                let zb = weighted_sum(&b, z);
                let pivot = v - a + weighted_sum(&cross, z) - zb;
                log = log + pivot.ln();
                let (f, cov) = if let Some(&gap) = long.gaps.get(i) {
                    let below = rho.pow(gap - 1);
                    (rho.mul(below), v.mul(gamma).mul(below))
                } else {
                    (zero, zero)
                };
                let next = cov - f.mul(a + zb);
                let inv = pivot.recip();
                let ka = next.mul(inv);
                gain[0] = ka.v;
                for j in 0..q {
                    k[j] = cross[j].mul(inv);
                    gain[j + 1] = k[j].v;
                    h[j] = b[j] - k[j].mul(zb);
                }
                if q == 1 {
                    c[0][0] = (c[0][0].mul(v - a) - b[0].mul(b[0])).mul(inv);
                } else {
                    // Joseph form preserves small variances after a large loading.
                    // With T = I - k z', first form T C and then multiply by T'.
                    for j in 0..q {
                        for l in 0..q {
                            c[j][l] = c[j][l] - k[j].mul(cross[l] + b[l]);
                        }
                        let tc_z = weighted_sum(&c[j], z);
                        for l in 0..=j {
                            c[j][l] = c[j][l] - tc_z.mul(k[l])
                                + h[j].mul(k[l])
                                + k[j].mul(h[l])
                                + (v - a).mul(k[j]).mul(k[l]);
                            c[l][j] = c[j][l];
                        }
                    }
                }
                for j in 0..q {
                    b[j] = f.mul(b[j]) + ka.mul(cross[j]);
                }
                save(pivot.v, f.v, &gain);
                a = f.mul(f).mul(a) + ka.mul(next);
            }
        }
        log
    }

    pub(in crate::mixed) fn times(&self, what: What, v: &[f64]) -> Vec<f64> {
        self.blocks
            .iter()
            .flat_map(|(range, long)| long.times(what, &v[range.clone()]))
            .collect()
    }

    pub(in crate::mixed) fn solve(&self, w: &[f64]) -> Vec<f64> {
        let mut state = vec![0.0; self.prior.len() + 1];
        let mut out = vec![0.0; w.len()];
        for s in &self.steps {
            let error = s.weight.times(w[s.at]).value(0) - dot(&s.u, &state);
            out[s.at] = error / s.pivot;
            state[0] *= s.f;
            for (x, k) in state.iter_mut().zip(&s.gain) {
                *x += k * error;
            }
        }
        state.fill(0.0);
        for s in self.steps.iter().rev() {
            let y = out[s.at] + dot(&s.gain, &state);
            state[0] *= s.f;
            for (x, u) in state.iter_mut().zip(&s.u) {
                *x -= u * y;
            }
            out[s.at] = s.weight.times(y).value(0);
        }
        out
    }

    pub(in crate::mixed) fn trace(&self, what: What) -> f64 {
        match what {
            What::D1(s) => self.log(Some(s), None, |_, _, _| {}).a,
            What::D2(s, t) => self.second(s, t),
            What::Value => 0.0,
        }
    }

    pub(in crate::mixed) fn trace2(&self, s: What, t: What) -> f64 {
        let (What::D1(s), What::D1(t)) = (s, t) else {
            return 0.0;
        };
        self.second(s, t) - self.log(Some(s), Some(t), |_, _, _| {}).ab
    }

    // Contract the upper triangle of the joint inverse with the residual
    // covariance derivatives. H is the future precision on the states.
    fn second(&self, s: usize, t: usize) -> f64 {
        let n = self.prior.len() + 1;
        let mut h = vec![vec![0.0; n]; n];
        let mut hg = vec![0.0; n];
        let mut tail = vec![Dual::constant(0.0); n];
        let mut total = 0.0;
        for (range, long) in self.blocks.iter().rev() {
            let th = seeded(
                &long.th,
                s.checked_sub(long.start),
                t.checked_sub(long.start),
            );
            let (rho, gamma) = (th(1), th(2));
            let mut sum = Dual::constant(0.0);
            tail.fill(Dual::constant(0.0));
            for (i, step) in self.steps[range.clone()].iter().enumerate().rev() {
                // A = diag(f, I) - gain u'. Apply A' H A as rank-one updates.
                let u = &step.u;
                for (x, row) in hg.iter_mut().zip(&h) {
                    *x = dot(row, &step.gain);
                }
                let p = dot(&hg, &step.gain) + 1.0 / step.pivot;
                hg[0] *= step.f;
                let below = long
                    .gaps
                    .get(i)
                    .map_or(Dual::constant(0.0), |gap| rho.pow(gap - 1));
                let g = below.mul(weighted_sum(&tail, &step.gain));
                sum = sum + g;
                let d = |j| if j == 0 { step.f } else { 1.0 };
                for j in 0..n {
                    let c = hg[j] - u[j] * p;
                    for k in 0..=j {
                        h[j][k] = d(j) * h[j][k] * d(k) - hg[k] * u[j] - c * u[k];
                        h[k][j] = h[j][k];
                    }
                    tail[j] = Dual::constant(c)
                        + rho.mul(
                            Dual::constant(d(j)).mul(below).mul(tail[j])
                                - Dual::constant(u[j]).mul(g),
                        );
                }
            }
            total += 2.0 * unit(th(0)).mul(gamma).mul(sum).ab;
        }
        total
    }
}
