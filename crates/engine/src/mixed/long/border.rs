//! Condition one extra site on the line. Start at its nearest site so the
//! initial conditional variance is accurate even when the correlation rounds
//! to one. Each step outwards contributes one independent predictor.

use super::{Dual, Long, Num, Scaled, Transition, line_gap, scaled_sum, transition};
use crate::mixed::dot;

pub(super) struct Border {
    pub(super) off: usize,
    pub(super) anchor: usize,
    base: Transition,
    predictor: Vec<f64>,
    root: f64,
    first: f64,
    pub(super) second: f64,
    cross: [Vec<f64>; 2],
}

impl Transition {
    // Change in correlation divided by the original innovation variance.
    fn delta(&self) -> Dual {
        Dual {
            v: 0.0,
            a: self.first,
            b: self.first,
            ab: self.second,
        }
    }

    fn correlation(&self) -> Dual {
        Dual::constant(self.phi) + self.delta().mul(Dual::constant(self.root * self.root))
    }

    // Ratio of the perturbed innovation variance to its value here.
    fn ratio(&self) -> Dual {
        Dual::constant(1.0)
            - self
                .delta()
                .mul(self.correlation() + Dual::constant(self.phi))
    }
}

// At the nearest site, compute distance minus the projection in each direction.
// Farther along the line, subtracting rounded unit vectors can swamp a tiny offset.
fn offsets(off: &[f64], center: &[f64], left: &[f64], right: &[f64], d: Scaled) -> [Scaled; 2] {
    let span = line_gap(left, right);
    let direction = |x: f64, y: f64, length: Scaled| {
        let d = x - y;
        let delta = if d.is_finite() {
            Scaled::new(d)
        } else {
            Scaled::new(x) - Scaled::new(y)
        };
        (delta / length).value(0)
    };
    let mut norms = [0.0_f64; 2];
    for ((&x, &y), (&a, &b)) in center.iter().zip(off).zip(left.iter().zip(right)) {
        let v = direction(x, y, d);
        let u = direction(b, a, span);
        norms[0] = norms[0].hypot(v + u);
        norms[1] = norms[1].hypot(v - u);
    }
    norms.map(|norm| d.times(norm).times(0.5 * norm))
}

impl Border {
    pub(super) fn new<'a>(
        line: &Long,
        off: usize,
        at: impl Fn(usize) -> &'a [f64],
        unit: f64,
    ) -> Option<Self> {
        let n = line.order.len();
        let order = &line.order[..n - 1];
        let distances: Vec<_> = order.iter().map(|&j| line_gap(at(off), at(j))).collect();
        let anchor = (0..n - 1).min_by(|&a, &b| {
            let e = distances[a].1.max(distances[b].1);
            distances[a].value(-e).total_cmp(&distances[b].value(-e))
        })?;
        let step = |d| transition(line.covtype, d / Scaled::new(unit), line.th[1]);
        let center = at(order[anchor]);
        let d = distances[anchor];
        let base = step(d);
        let offset = offsets(at(off), center, at(order[0]), at(order[n - 2]), d);
        let mut h = base.ratio();
        // Express the outward predictions in the original line innovations.
        // Divide by the anchor's conditional standard deviation throughout.
        let mut coeff = vec![Dual::constant(0.0); n];
        let mut raw = vec![Dual::constant(0.0); n];
        raw[anchor] = base.delta().mul(Dual::constant(base.root));
        for (i, p) in line.transitions.iter().enumerate() {
            let Some(p) = p else { continue };
            let (a, b) = if i < anchor { (i + 1, i) } else { (i, i + 1) };
            let gap = line_gap(at(order[a]), at(order[b]));
            let side = usize::from(i >= anchor);
            // The product of the offsets is the squared perpendicular distance.
            // Beyond the anchor, divide by distance plus outward projection.
            let mut delta = offset[side];
            if at(order[a]) != center {
                let along = line_gap(center, at(order[a]));
                delta = delta * offset[1 - side] / (distances[a] + along + d - delta);
            }
            let slack = gap * delta / (distances[a] + gap + distances[b]);
            if slack.0 == 0.0 {
                continue;
            }
            let loss = step(slack);
            let scale = (loss.root / p.root) * (loss.root / base.root);
            let f = step(distances[b])
                .correlation()
                .mul(loss.ratio())
                .mul(Dual::constant(scale))
                .mul(p.ratio().recip());
            h = h - f.mul(f).mul(p.ratio());
            raw[a] = raw[a] - f.mul(p.delta()).mul(Dual::constant(p.root));
            if i < anchor {
                // Reverse innovation = root * previous value - phi * forward innovation.
                raw[i] = raw[i] + f.mul(Dual::constant(p.root));
                coeff[order[i + 1]] = f.mul(Dual::constant(-p.phi));
            } else {
                coeff[order[i + 1]] = f;
            }
        }
        if !(h.v > 0.0 && h.v.is_finite()) {
            return None;
        }
        for (i, p) in line.transitions.iter().enumerate().rev() {
            let x = raw[i + 1];
            if let Some(p) = p {
                let j = order[i + 1];
                coeff[j] = coeff[j] + x.mul(Dual::constant(p.root));
                raw[i] = raw[i] + x.mul(Dual::constant(p.phi));
            } else {
                raw[i] = raw[i] + x;
            }
        }
        coeff[order[0]] = raw[0];
        let root = h.v.sqrt();
        let first = h.a / h.v;
        let slope: Vec<_> = coeff.iter().map(|x| x.a / root).collect();
        // In the fixed fit basis the cross column is A times the change
        // in predictor, where A is the perturbed line correlation.
        let change = line.spatial_times(&slope, Some(1), None, Dual::constant(1.0));
        let curvature = coeff
            .iter()
            .zip(change)
            .map(|(x, d)| x.ab / root + 2.0 * d)
            .collect();
        let second = h.ab / h.v + 2.0 * dot(&slope, &slope);
        Some(Self {
            off,
            anchor,
            base,
            predictor: coeff.iter().map(|x| x.v).collect(),
            root,
            first,
            second,
            cross: [slope, curvature],
        })
    }

    pub(super) fn logdet(&self, rate: Dual) -> Dual {
        let curvature =
            self.second - 2.0 * dot(&self.cross[0], &self.cross[0]) - self.first * self.first;
        rate.chain(
            2.0 * (self.base.root.ln() + self.root.ln()),
            self.first,
            curvature,
        )
    }

    pub(super) fn innovation(&self, line: &Long, v: &[f64], shift: f64, out: &[f64]) -> f64 {
        let a = line.order[self.anchor];
        let ra = line.root_g[self.anchor];
        let rb = line.root_g[line.order.len() - 1];
        let prior = ra * (v[a] - shift);
        let x = if self.base.phi > 0.5 {
            let diff = rb.mul_add(v[self.off] - v[a], (rb - ra) * (v[a] - shift));
            diff / self.base.root + (self.base.root / (1.0 + self.base.phi)) * prior
        } else {
            (-self.base.phi).mul_add(prior, rb * (v[self.off] - shift)) / self.base.root
        };
        scaled_sum(std::iter::once(x).chain(self.predictor.iter().zip(out).map(|(c, y)| -c * y)))
            / self.root
    }

    pub(super) fn residual(&self, line: &Long, v: &[f64], prior: f64) -> f64 {
        let rest = self.root.mul_add(v[self.off], dot(&self.predictor, v));
        self.base
            .phi
            .mul_add(prior, self.base.root * (line.th[0] * rest))
            / line.root_g[line.order.len() - 1]
    }

    pub(super) fn apply(
        &self,
        variance: f64,
        s: Option<usize>,
        t: Option<usize>,
        v: &[f64],
        out: &mut [f64],
    ) {
        let factor = if s == Some(0) || t == Some(0) {
            1.0
        } else {
            variance
        };
        let i = self.off;
        if s == Some(0) && t == Some(0) {
            return;
        }
        if s != Some(1) && t != Some(1) {
            out[i] = factor * v[i];
            return;
        }
        let second = s == Some(1) && t == Some(1);
        let diag = if second { self.second } else { self.first };
        let col = &self.cross[usize::from(second)];
        for (y, c) in out.iter_mut().zip(col) {
            *y += factor * (c * v[i]);
        }
        out[i] = factor * diag.mul_add(v[i], dot(col, v));
    }
}
