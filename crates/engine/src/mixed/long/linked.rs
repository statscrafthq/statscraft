//! Predict the ARMA residual and one shared random coefficient together.
//! The coefficient variance is fixed here. LowRank handles its derivatives.

use super::{Dual, Long, Num, Scaled, seeded};
use crate::matrix::Matrix;

struct Step {
    z: f64,
    pivot: f64,
    gain: [f64; 2],
    carry: [[f64; 2]; 2],
}

pub(super) struct Linked {
    steps: Vec<Step>,
    scale: Scaled,
}

impl Long {
    pub(in crate::mixed) fn link(mut self, z: &Matrix, variance: f64) -> Option<Self> {
        let scale = self.th[0];
        let mut steps = Vec::with_capacity(z.len());
        let design = self.order.iter().zip(&self.root_g).map(|(&i, &r)| {
            Scaled::new(scale.sqrt())
                .divide(z[i][0])
                .times(variance.sqrt())
                .times(r)
                .value(0)
        });
        let log = linked_log(&self, &seeded(&self.th, None, None), design, |s| {
            steps.push(s)
        });
        self.logdet = log.v + (z.len() as f64) * scale.ln()
            - 2.0 * self.root_g.iter().map(|r| r.ln()).sum::<f64>();
        self.logdet.is_finite().then_some(())?;
        self.linked = Some(Linked {
            steps,
            scale: Scaled::new(scale),
        });
        Some(self)
    }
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

// The state predicts the next residual and the coefficient. Track the
// covariance of the predictions (a, b) and the remaining coefficient variance c.
fn linked_log(
    long: &Long,
    th: &impl Fn(usize) -> Dual,
    design: impl Iterator<Item = f64>,
    mut save: impl FnMut(Step),
) -> Dual {
    let (v, rho, gamma) = (unit(th(0)), th(1), th(2));
    let zero = Dual::constant(0.0);
    let (mut a, mut b, mut c) = (zero, zero, Dual::constant(1.0));
    let mut log = zero;
    for (i, value) in design.enumerate() {
        let z = Dual::constant(value);
        let cross = c.mul(z) - b;
        let pivot = v - a + z.mul(cross - b);
        log = log + pivot.ln();
        let (f, cov) = if let Some(&gap) = long.gaps.get(i) {
            let below = rho.pow(gap - 1);
            (rho.mul(below), v.mul(gamma).mul(below))
        } else {
            (zero, zero)
        };
        let next = cov - f.mul(a + z.mul(b));
        let inv = pivot.recip();
        let ka = next.mul(inv);
        let kb = cross.mul(inv);
        save(Step {
            z: value,
            pivot: pivot.v,
            gain: [ka.v, kb.v],
            carry: [
                [f.v - ka.v, -ka.v * value],
                [-kb.v, (v.v - a.v - b.v * value) / pivot.v],
            ],
        });
        // Avoid subtracting the full prior variance for a large loading.
        c = (c.mul(v - a) - b.mul(b)).mul(inv);
        a = f.mul(f).mul(a) + ka.mul(next);
        b = f.mul(b) + ka.mul(cross);
    }
    log
}

fn dot(x: [f64; 2], y: [f64; 2]) -> f64 {
    x[0] * y[0] + x[1] * y[1]
}

impl Linked {
    pub(super) fn log(&self, long: &Long, th: &impl Fn(usize) -> Dual) -> Dual {
        linked_log(long, th, self.steps.iter().map(|s| s.z), |_| {})
    }

    pub(super) fn solve(&self, w: &[f64]) -> Vec<Scaled> {
        let mut state = [0.0; 2];
        let mut out = Vec::with_capacity(w.len());
        for (&x, s) in w.iter().zip(&self.steps) {
            out.push((x - dot([1.0, s.z], state)) / s.pivot);
            state = std::array::from_fn(|i| dot(s.carry[i], state) + s.gain[i] * x);
        }
        let mut tail = [0.0; 2];
        for (x, s) in out.iter_mut().zip(&self.steps).rev() {
            let y = *x + dot(s.gain, tail);
            tail = std::array::from_fn(|i| {
                dot([s.carry[0][i], s.carry[1][i]], tail) - [1.0, s.z][i] * *x
            });
            *x = y;
        }
        out.into_iter().map(|x| self.scale.divide(x)).collect()
    }

    // Contract the upper triangle of the joint inverse with the residual
    // covariance derivatives. H is the future precision on the two states.
    pub(super) fn second(&self, long: &Long, th: &impl Fn(usize) -> Dual) -> f64 {
        let (rho, gamma) = (th(1), th(2));
        let mut h = [[0.0; 2]; 2];
        let mut tail = [Dual::constant(0.0); 2];
        let mut sum = Dual::constant(0.0);
        for (i, s) in self.steps.iter().enumerate().rev() {
            let u = [1.0, s.z];
            let t = s.carry;
            let col = |j: usize| [t[0][j], t[1][j]];
            let ht = [0, 1].map(|j| h.map(|row| dot(row, col(j))));
            let c = [0, 1].map(|j| dot(ht[j], s.gain) - u[j] / s.pivot);
            h = [0, 1].map(|j| [0, 1].map(|k| dot(col(j), ht[k]) + u[j] * u[k] / s.pivot));
            if let Some(&gap) = long.gaps.get(i) {
                let below = rho.pow(gap - 1);
                let row = tail.map(|x| below.mul(x));
                let times = |v: [f64; 2]| {
                    Dual::constant(v[0]).mul(row[0]) + Dual::constant(v[1]).mul(row[1])
                };
                sum = sum + times(s.gain);
                tail = [0, 1].map(|j| Dual::constant(c[j]) + rho.mul(times(col(j))));
            } else {
                tail = c.map(Dual::constant);
            }
        }
        2.0 * unit(th(0)).mul(gamma).mul(sum).ab
    }
}
