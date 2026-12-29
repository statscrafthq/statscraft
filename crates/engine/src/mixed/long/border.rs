//! Condition each extra site on the line and the sites already fitted. Start
//! with a contrast to its nearest fitted neighbor so the variance survives
//! even when their correlation rounds to one.

use super::{Dual, Long, Num, Scaled, Transition, line_gap, scaled_sum, transition};
use crate::mixed::dot;
use std::ops::Range;

pub(super) struct Border {
    pub(super) off: usize,
    pub(super) anchor: usize,
    pub(super) ties: Range<usize>,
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

// The standardized difference (X_b - phi X_a) / root, holding the transform
// fixed while differentiating the covariance.
struct Edge<'a> {
    a: &'a [f64],
    b: &'a [f64],
    p: &'a Transition,
}

fn direction(x: f64, y: f64, length: Scaled) -> f64 {
    let d = x - y;
    let delta = if d.is_finite() {
        Scaled::new(d)
    } else {
        Scaled::new(x) - Scaled::new(y)
    };
    (delta / length).value(0)
}

// At the nearest site, compute distance minus the projection in each direction.
// Farther along the line, subtracting rounded unit vectors can swamp a tiny offset.
fn offsets(off: &[f64], center: &[f64], left: &[f64], right: &[f64], d: Scaled) -> [Scaled; 2] {
    let span = line_gap(left, right);
    let mut norms = [0.0_f64; 2];
    for ((&x, &y), (&a, &b)) in center.iter().zip(off).zip(left.iter().zip(right)) {
        let v = direction(x, y, d);
        let u = direction(b, a, span);
        norms[0] = norms[0].hypot(v + u);
        norms[1] = norms[1].hypot(v - u);
    }
    norms.map(|norm| d.times(norm).times(0.5 * norm))
}

impl Edge<'_> {
    // Covariance with X_c. Compute |ab| + |ac| - |bc| via the squared
    // length of the sum of the two unit vectors to avoid cancellation.
    fn column(&self, c: &[f64], step: &impl Fn(Scaled) -> Transition) -> Dual {
        let p = self.p;
        let change = p.delta().mul(Dual::constant(p.root));
        if c == self.a {
            return change;
        }
        if c == self.b {
            return Dual::constant(p.root) - change.mul(Dual::constant(p.phi));
        }
        let h = line_gap(self.a, self.b);
        let g = line_gap(self.a, c);
        let d = line_gap(self.b, c);
        let norm = self
            .a
            .iter()
            .zip(self.b)
            .zip(c)
            .fold(0.0_f64, |norm, ((&x, &y), &z)| {
                norm.hypot(direction(y, x, h) + direction(z, x, g))
            });
        let slack = (h * g / (h + g + d)).times(norm).times(0.5 * norm);
        let loss = step(slack);
        let scale = (loss.root / p.root) * loss.root;
        step(d)
            .correlation()
            .mul(loss.ratio())
            .mul(Dual::constant(scale))
            + change.mul(step(g).correlation())
    }

    // Walk outward from a line anchor. Directly differencing two columns
    // loses the small covariance beyond an almost collinear site.
    fn line_column<'a>(
        &self,
        line: &Long,
        anchor: usize,
        at: impl Fn(usize) -> &'a [f64],
        step: &impl Fn(Scaled) -> Transition,
        column: &mut [Dual],
    ) {
        let n = line.transitions.len();
        let pos = |i: usize| at(line.order[i]);
        let d = line_gap(self.a, self.b);
        let offset = offsets(self.b, self.a, pos(0), pos(n), d);
        let start = self.p.delta().mul(Dual::constant(self.p.root));
        column[line.order[0]] = start;
        let mut current = start;
        let mut distance = d;
        for i in (0..anchor).rev().chain(anchor..n) {
            if i == anchor {
                current = start;
                distance = d;
            }
            let Some(p) = &line.transitions[i] else {
                continue;
            };
            let (a, b) = if i < anchor { (i + 1, i) } else { (i, i + 1) };
            let gap = line_gap(pos(a), pos(b));
            let next = line_gap(pos(b), self.b);
            let side = usize::from(i >= anchor);
            let mut delta = offset[side];
            if pos(a) != self.a {
                let along = line_gap(self.a, pos(a));
                delta = delta * offset[1 - side] / (distance + along + d - delta);
            }
            let loss = step(gap * delta / (distance + gap + next));
            let scale = (loss.root / p.root) * (loss.root / self.p.root);
            let residual = step(next)
                .correlation()
                .mul(loss.ratio())
                .mul(Dual::constant(scale));
            let root = Dual::constant(p.root);
            let phi = Dual::constant(p.phi);
            let outward = residual + p.delta().mul(root).mul(current);
            // A reversed innovation is root * previous - phi * forward.
            column[line.order[i + 1]] = if i < anchor {
                root.mul(current) - phi.mul(outward)
            } else {
                outward
            };
            current = phi.mul(current) + root.mul(outward);
            distance = next;
            if i < anchor {
                column[line.order[0]] = current;
            }
        }
    }

    fn pair(&self, other: &Edge<'_>, step: &impl Fn(Scaled) -> Transition) -> Dual {
        // Form the smaller difference first. Both columns are then at most
        // of the order of the remaining divisor.
        let (e, f) = if self.p.root <= other.p.root {
            (self, other)
        } else {
            (other, self)
        };
        let left = e.column(f.b, step);
        let right = e.column(f.a, step).mul(Dual::constant(f.p.phi));
        let x = left - right;
        let mut v = x.v / f.p.root;
        // Beyond almost collinear sites the two columns can cancel. Use
        // the transposed calculation if it subtracts smaller terms.
        if x.v.abs() < left.v.min(right.v) {
            let u = f.column(e.b, step).v;
            let w = e.p.phi * f.column(e.a, step).v;
            if u.max(w) / e.p.root < left.v.max(right.v) / f.p.root {
                v = (u - w) / e.p.root;
            }
        }
        Dual {
            v,
            a: x.a / f.p.root,
            b: x.b / f.p.root,
            ab: x.ab / f.p.root,
        }
    }
}

impl Long {
    pub(super) fn add_sites<'a>(
        &mut self,
        at: impl Fn(usize) -> &'a [f64],
        unit: f64,
    ) -> Option<()> {
        let n = self.transitions.len() + 1;
        let mut start = n;
        let mut pending = Vec::new();
        for run in self.order[n..].chunk_by(|&i, &j| at(i) == at(j)) {
            let i = run[0];
            let gap = |j| line_gap(at(i), at(j));
            let (anchor, d) = self.order[..n]
                .iter()
                .enumerate()
                .map(|(k, &j)| (k, gap(j)))
                .min_by(|a, b| compare(a.1, b.1))?;
            pending.push((start..start + run.len(), anchor, d));
            start += run.len();
        }
        // Attach the closest remaining site first, including close pairs
        // that are both far from the line.
        while let Some((k, _)) = pending
            .iter()
            .enumerate()
            .min_by(|a, b| compare(a.1.2, b.1.2))
        {
            let (run, anchor, d) = pending.remove(k);
            let off = self.order[run.start];
            for (other, a, gap) in &mut pending {
                let next = line_gap(at(off), at(self.order[other.start]));
                if compare(next, *gap).is_lt() {
                    *a = run.start;
                    *gap = next;
                }
            }
            let step = |d: Scaled| transition(self.covtype, d / Scaled::new(unit), self.th[1]);
            let base = step(d);
            let edge = Edge {
                a: at(self.order[anchor]),
                b: at(off),
                p: &base,
            };
            let mut column = vec![Dual::constant(0.0); self.order.len()];
            if anchor < n {
                edge.line_column(self, anchor, &at, &step, &mut column);
            } else {
                column[self.order[0]] = edge.column(at(self.order[0]), &step);
                for (pair, p) in self.order.windows(2).zip(&self.transitions) {
                    if let Some(p) = p {
                        column[pair[1]] = edge.pair(
                            &Edge {
                                a: at(pair[0]),
                                b: at(pair[1]),
                                p,
                            },
                            &step,
                        );
                    }
                }
            }
            for b in &self.borders {
                let other = Edge {
                    a: at(self.order[b.anchor]),
                    b: at(b.off),
                    p: &b.base,
                };
                let raw = edge.pair(&other, &step);
                let predicted = b
                    .predictor
                    .iter()
                    .zip(&column)
                    .fold(Dual::constant(0.0), |sum, (&w, x)| {
                        sum + x.mul(Dual::constant(w))
                    });
                column[b.off] = (raw - predicted).mul(Dual::constant(1.0 / b.root));
            }
            let predictor: Vec<_> = column.iter().map(|x| x.v).collect();
            let h = 1.0 - dot(&predictor, &predictor);
            if !(h > 0.0 && h.is_finite()) {
                return None;
            }
            let root = h.sqrt();
            // The new row is (edge - predictor' previous) / root. Apply
            // this same row on both sides of each covariance derivative.
            let derive = |second: bool| {
                let t = second.then_some(1);
                let mut change = self.spatial_times(&predictor, Some(1), t, Dual::constant(1.0));
                for b in &self.borders {
                    b.apply(1.0, Some(1), t, &predictor, &mut change);
                }
                let slope = if second { base.second } else { base.first };
                let mut diag = -2.0 * base.phi * slope;
                for ((y, x), w) in change.iter_mut().zip(&column).zip(&predictor) {
                    let c = if second { x.ab } else { x.a };
                    diag += w * (*y - 2.0 * c);
                    *y = (c - *y) / root;
                }
                (diag / h, change)
            };
            let (first, slope) = derive(false);
            let (second, curvature) = derive(true);
            self.borders.push(Border {
                off,
                anchor,
                ties: run.start + 1..run.end,
                base,
                predictor,
                root,
                first,
                second,
                cross: [slope, curvature],
            });
        }
        Some(())
    }
}

fn compare(a: Scaled, b: Scaled) -> std::cmp::Ordering {
    let e = a.1.max(b.1);
    a.value(-e).total_cmp(&b.value(-e))
}

impl Border {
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
        let rb = line.root_g[self.ties.start - 1];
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
