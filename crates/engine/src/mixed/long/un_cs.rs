//! Between waves the covariance is C = rho U. Within one wave add A = (1-rho) U.
//! For m waves with the same observed levels S, the m-1 contrasts have block A[S,S].
//! Eliminate their normalized mean with pivot P = (A + m C)[S,S]. The remaining
//! waves again share one C, even if they have different sets of observations.

use super::{Dual, Num, Scaled, exponent, scale, scaled_sum};
use crate::mixed::{Block, Matrix, dot, mat_vec};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

struct Pattern {
    levels: Vec<usize>,
    rows: Range<usize>,
}

struct Pivot {
    mean: Matrix,
    contrast: Matrix,
    gain: Matrix,
}

pub(super) struct Factor {
    width: usize,
    patterns: Vec<Pattern>,
    pivots: Vec<Pivot>,
    th: Vec<f64>,
    units: Vec<i32>,
    row_units: Vec<i32>,
    resolution: f64,
    corrections: usize,
    pub(super) logdet: f64,
}

fn index(i: usize, j: usize) -> usize {
    let a = i.max(j);
    a * (a + 1) / 2 + i.min(j)
}

// Keep the fused cancellation at the positivity boundary. If the result loses
// exponent range, fuse in product units before the variance and weights apply.
fn coupled(rho: f64, other: f64, here: f64) -> Scaled {
    let x = rho.mul_add(other, here);
    if x.abs() >= f64::MIN_POSITIVE || other == 0.0 || rho == 0.0 {
        return Scaled::new(x);
    }
    let Scaled(r, e) = Scaled::new(rho);
    let Scaled(w, f) = Scaled::new(other);
    Scaled(r.mul_add(w, scale(here, -e - f)), e + f)
}

type Square = Vec<Vec<Dual>>;

// Symmetric sweep on a single observed pivot, differentiating log |P| and P^-1 together.
fn invert(p: &mut Square) -> Option<Dual> {
    let zero = Dual::constant(0.0);
    let mut log = zero;
    for k in 0..p.len() {
        let d = p[k][k];
        if !(d.v > 0.0 && d.v.is_finite()) {
            return None;
        }
        log = log + d.ln();
        let inv = d.recip();
        // Subtract column column' / d from the unswept entries, accumulating -P^-1.
        let mut column = p[k].clone();
        column[k] = Dual::constant(-1.0);
        p[k].fill(zero);
        for (i, &v) in column.iter().enumerate() {
            let (before, tail) = p.split_at_mut(i);
            let row = &mut tail[0];
            row[k] = zero;
            let ratio = v.mul(inv);
            for (j, other) in before.iter_mut().enumerate() {
                row[j] = row[j] - ratio.mul(column[j]);
                other[i] = row[j];
            }
            row[i] = row[i] - ratio.mul(v);
        }
    }
    for x in p.iter_mut().flatten() {
        *x = zero - *x;
    }
    Some(log)
}

impl Factor {
    pub(super) fn new(
        block: &Block,
        th: &[f64],
        cases: &[usize],
        level: &[usize],
    ) -> Option<(Vec<usize>, Self)> {
        let mut waves = Vec::<Vec<usize>>::new();
        let mut positions = HashMap::new();
        let first = |i: usize| level[cases[i]] / block.second;
        for (i, &case) in cases.iter().enumerate() {
            let wave = positions
                .entry(level[case] % block.second)
                .or_insert_with(|| {
                    waves.push(Vec::new());
                    waves.len() - 1
                });
            waves[*wave].push(i);
        }
        let mut by_set = BTreeMap::new();
        for mut wave in waves {
            wave.sort_unstable_by_key(|&i| first(i));
            let levels: Vec<_> = wave.iter().copied().map(first).collect();
            if levels.windows(2).any(|p| p[0] == p[1]) {
                return None;
            }
            // Eliminate supersets first so a nearly singular shared mean
            // does not enter the derivatives of a later partial series.
            by_set
                .entry((Reverse(levels.len()), levels))
                .or_insert_with(Vec::new)
                .extend(wave);
        }
        let mut order = Vec::with_capacity(cases.len());
        let mut patterns = Vec::new();
        for ((_, levels), rows) in by_set {
            let start = order.len();
            order.extend(rows);
            patterns.push(Pattern {
                levels,
                rows: start..order.len(),
            });
        }
        let width = block.dim / block.second;
        // U = D H D. Hold D fixed while differentiating, with one power of two per level.
        let powers: Vec<_> = (0..width)
            .map(|k| exponent(th[index(k, k)].sqrt()))
            .collect();
        let mut observed = vec![false; width];
        for &i in &order {
            observed[first(i)] = true;
        }
        let mut th = th.to_vec();
        let rate = th.len() - 1;
        let mut units = vec![0; th.len()];
        let mut corrections = 0;
        let rho = th[rate];
        let wave = if rho == 0.0 { 1.0 } else { rho.abs() };
        let mut coupling = wave;
        let mut split = Vec::new();
        for i in 0..width {
            for j in 0..=i {
                let k = index(i, j);
                units[k] = powers[i] + powers[j];
                if !observed[i] || !observed[j] {
                    th[k] = 0.0;
                }
                // Disjoint levels can have unbounded H_ij even though rho H_ij is small.
                // Transfer excess powers to rho before forming C, leaving room for derivatives.
                if th[k] != 0.0 {
                    units[rate] = units[rate].min(units[k] - exponent(th[k]) + f64::MAX_EXP / 4);
                }
                if i == j || th[k] == 0.0 {
                    continue;
                }
                let h = scale(th[k], -units[k]).abs();
                if h < f64::MIN_POSITIVE || (1.0 - rho) * h < f64::MIN_POSITIVE {
                    split.push(k);
                } else if h * wave < f64::MIN_POSITIVE {
                    corrections += 1;
                    coupling = coupling.min(h);
                } else {
                    coupling = coupling.min(h * wave);
                }
            }
        }
        let row_units: Vec<_> = order.iter().map(|&i| powers[first(i)]).collect();
        let log_d: f64 = row_units.iter().map(|&e| f64::from(e)).sum();
        let (log, mut pivots) = eliminate(width, &patterns, &th, &units, None, None, false)?;
        if !split.is_empty() {
            // Only the auxiliary solve separates subnormal entries. The original
            // pivots determine positivity, the determinant and all derivatives.
            corrections += split.len();
            let mut base = th.clone();
            for k in split {
                base[k] = 0.0;
            }
            if let Some((_, factors)) =
                eliminate(width, &patterns, &base, &units, None, None, false)
            {
                pivots = factors;
            }
        }
        Some((
            order,
            Self {
                width,
                patterns,
                pivots,
                th,
                units,
                row_units,
                resolution: f64::MIN_POSITIVE * cases.len() as f64 / coupling,
                // Each correction crosses one more weak link. A simple path
                // through the observed levels uses at most width - 1 links.
                corrections: corrections.min(width - 1),
                logdet: log.v + 2.0 * log_d * std::f64::consts::LN_2,
            },
        ))
    }

    pub(super) fn trace(&self, s: usize, t: Option<usize>, product: bool) -> f64 {
        let rate = self.th.len() - 1;
        let (s, t) = if t == Some(rate) {
            (rate, Some(s))
        } else {
            (s, t)
        };
        let rho = self.th[rate];
        // Lift subnormal couplings in the off-wave trace, before applying U.
        let lift = if s == rate && t != Some(rate) && rho.is_subnormal() {
            2 * f64::MANTISSA_DIGITS as i32
        } else {
            0
        };
        // A derivative linking disjoint waves can contribute two factors of rho
        // before restoring the units of U. Keep those products in range.
        let mut power = if rho != 0.0 && rho * rho < f64::MIN_POSITIVE {
            -exponent(rho)
        } else {
            0
        };
        if power != 0
            && product
            && let Some(x) = t.and_then(|k| self.disjoint_variances(s, k, rho))
        {
            return x;
        }
        loop {
            let seed = |k| (k, if k == rate { lift } else { power });
            let (s, t) = (seed(s), t.map(seed));
            let (log, _) = eliminate(
                self.width,
                &self.patterns,
                &self.th,
                &self.units,
                Some(s),
                t,
                product,
            )
            .expect("same pivots");
            let x = if product { -log.ab } else { log.a };
            if power == 0 || x.is_finite() {
                let unit = |(k, shift): (usize, i32)| self.units[k] + shift;
                return scale(x, -unit(s) - t.map_or(0, unit));
            }
            // Within-wave derivatives can overflow with the same scaling.
            power /= 2;
        }
    }

    // For two variances confined to distinct patterns, the inverse cross block
    // has only a mean mode. Square it in solve units even if rho H rounded to zero.
    fn disjoint_variances(&self, s: usize, t: usize, rho: f64) -> Option<f64> {
        let series = |k| {
            let i = (0..self.width).find(|&i| index(i, i) == k)?;
            let mut observed = self.patterns.iter().filter(|p| p.levels.contains(&i));
            let p = observed.next()?;
            if observed.next().is_some() {
                return None;
            }
            let start = p.rows.start + p.levels.iter().position(|&x| x == i)?;
            Some((p.rows.start, (start..p.rows.end).step_by(p.levels.len())))
        };
        let (first, a) = series(s)?;
        let (second, mut b) = series(t)?;
        if first == second {
            return None;
        }
        let (m, n) = (a.len() as f64, b.len() as f64);
        let mut x = vec![0.0; self.row_units.len()];
        for i in a {
            x[i] = 1.0;
        }
        let y = self.solve(&x)[b.next()?];
        let mode = |k| rho.mul_add(k - 1.0, 1.0);
        Some(y.times(y.0).times(n / m * mode(m) * mode(n)).value(y.1))
    }

    pub(super) fn solve(&self, w: &[f64]) -> Vec<Scaled> {
        let mut totals = if self.corrections > 0 {
            vec![Scaled::new(0.0); self.width]
        } else {
            Vec::new()
        };
        let inputs = w.iter().map(|&x| Scaled(x, 0)).collect();
        let mut result = self.solve_scaled(inputs, &mut totals);
        for _ in 0..self.corrections {
            // A cross term lost in D^-1 U D^-1 can still matter in R x.
            // Form w - R x in original units, using the solved means directly
            // so summing nearly opposite contrasts cannot erase their total.
            let rho = self.th[self.th.len() - 1];
            let mut residual = vec![Scaled::new(0.0); w.len()];
            for p in &self.patterns {
                let n = p.levels.len();
                for (k, &i) in p.levels.iter().enumerate() {
                    let mut common = Scaled::new(0.0);
                    for (j, &x) in totals.iter().enumerate() {
                        common = common.plus(x.times(-rho).times(self.th[index(i, j)]));
                    }
                    for start in p.rows.clone().step_by(n) {
                        let mut r = Scaled::new(w[start + k]).plus(common);
                        for (l, &j) in p.levels.iter().enumerate() {
                            r = r.plus(
                                result[start + l]
                                    .times(rho - 1.0)
                                    .times(self.th[index(i, j)]),
                            );
                        }
                        residual[start + k] = r;
                    }
                }
            }
            for (x, dx) in result
                .iter_mut()
                .zip(self.solve_scaled(residual, &mut totals))
            {
                *x = x.plus(dx);
            }
        }
        result
    }

    fn solve_scaled(&self, mut inputs: Vec<Scaled>, totals: &mut [Scaled]) -> Vec<Scaled> {
        for (x, &unit) in inputs.iter_mut().zip(&self.row_units) {
            let Scaled(v, e) = Scaled::new(x.0);
            *x = Scaled(v, x.1 + e - unit);
        }
        let mut result = vec![Scaled::new(0.0); inputs.len()];
        let mut rhs = vec![0.0; inputs.len()];
        // Keep weak products of the pattern mean in range before restoring D.
        while let Some(shift) = Scaled::pass(&mut inputs, &mut rhs, self.resolution) {
            let (solution, sums) = self.solve_normalized(&rhs);
            for (i, (x, y)) in totals.iter_mut().zip(sums).enumerate() {
                let Scaled(v, e) = Scaled::new(y);
                *x = x.plus(Scaled(v, e + shift - self.units[index(i, i)] / 2));
            }
            for ((x, &unit), y) in result.iter_mut().zip(&self.row_units).zip(solution) {
                let Scaled(v, e) = Scaled::new(y);
                *x = x.plus(Scaled(v, e + shift - unit));
            }
        }
        result
    }

    fn solve_normalized(&self, w: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let mut offset = vec![0.0; self.width];
        let mut anchor = vec![0.0; self.width];
        let mut means = Vec::new();
        let mut out = vec![0.0; w.len()];
        let rho = self.th[self.th.len() - 1];
        let direct = |m: f64| m > 1.0 && m * rho.abs() <= 1.0 - rho;
        for (p, pivot) in self.patterns.iter().zip(&self.pivots) {
            let n = p.levels.len();
            let rows = &w[p.rows.clone()];
            let m = (rows.len() / n) as f64;
            let center: Vec<_> = (0..n)
                .map(|k| scaled_sum(rows.iter().skip(k).step_by(n).copied()) / m)
                .collect();
            let mut low = vec![0.0; n];
            let weak = direct(m);
            if m > 1.0 && !weak {
                // A rounded mean error is amplified by 1/(1-rho) on the contrast space.
                for (k, d) in low.iter_mut().enumerate() {
                    *d = scaled_sum(
                        rows.iter()
                            .skip(k)
                            .step_by(n)
                            .flat_map(|&x| [x, -center[k]]),
                    ) / m;
                }
            }
            let mean: Vec<_> = p
                .levels
                .iter()
                .enumerate()
                .map(|(k, &i)| ((center[k] - anchor[i]) + low[k]) - offset[i])
                .collect();
            let solved = mat_vec(&pivot.mean, &mean);
            if m > 1.0 {
                // P^-1 - A^-1 = -m G[S,:]' A^-1. Apply the contrast inverse
                // first to keep a large mean in one outcome out of the others.
                let mut shift = vec![0.0; n];
                if weak {
                    for (&i, x) in p.levels.iter().zip(mat_vec(&pivot.contrast, &mean)) {
                        for (v, g) in shift.iter_mut().zip(&pivot.gain[i]) {
                            *v -= m * x * g;
                        }
                    }
                }
                let mut diff = vec![0.0; n];
                for (x, y) in rows
                    .chunks_exact(n)
                    .zip(out[p.rows.clone()].chunks_exact_mut(n))
                {
                    for (k, &i) in p.levels.iter().enumerate() {
                        // Subtract a weak common correction directly so it survives at zero inputs.
                        diff[k] = if weak {
                            (x[k] - anchor[i]) - offset[i]
                        } else {
                            (x[k] - center[k]) - low[k]
                        };
                    }
                    for ((v, row), d) in y.iter_mut().zip(&pivot.contrast).zip(&shift) {
                        *v = dot(row, &diff) + d;
                    }
                }
            }
            for (x, row) in offset.iter_mut().zip(&pivot.gain) {
                *x += m * dot(row, &mean);
            }
            if m * rho > 1.0 - rho && p.rows.end < w.len() {
                // On S, I - m G = A P^-1. Keep the small distance to the
                // current mean so the next pattern can subtract it accurately.
                for (k, &i) in p.levels.iter().enumerate() {
                    anchor[i] = center[k];
                    let mut diff = low[k];
                    for (&j, &x) in p.levels.iter().zip(&solved) {
                        let u = index(i, j);
                        diff -= (1.0 - rho) * scale(self.th[u], -self.units[u]) * x;
                    }
                    offset[i] = diff;
                }
            }
            means.push((solved, weak));
        }
        offset.fill(0.0);
        for ((p, pivot), (mut mean, weak)) in
            self.patterns.iter().zip(&self.pivots).zip(means).rev()
        {
            let n = p.levels.len();
            let m = (p.rows.len() / n) as f64;
            let mut correction = vec![0.0; n];
            for (&x, row) in offset.iter().zip(&pivot.gain) {
                for (y, r) in correction.iter_mut().zip(row) {
                    *y -= r * x;
                }
            }
            for ((&k, x), &y) in p.levels.iter().zip(&mut mean).zip(&correction) {
                *x += y;
                offset[k] += m * *x;
            }
            let add = if weak { correction } else { mean };
            for (x, y) in out[p.rows.clone()].iter_mut().zip(add.iter().cycle()) {
                *x += y;
            }
        }
        (out, offset)
    }

    pub(super) fn times(
        &self,
        th: &[f64],
        w: &[f64],
        s: Option<usize>,
        t: Option<usize>,
    ) -> Vec<Scaled> {
        let rate = th.len() - 1;
        let (parameter, off_only) = match (s, t) {
            (Some(i), Some(j)) if (i == rate) != (j == rate) => (Some(i.min(j)), true),
            (_, Some(_)) => return vec![Scaled::new(0.0); w.len()],
            (Some(i), None) if i == rate => (None, true),
            _ => (s, false),
        };
        let mut columns = vec![Vec::new(); self.width];
        for p in &self.patterns {
            for (&k, &x) in p.levels.iter().cycle().zip(&w[p.rows.clone()]) {
                columns[k].push(x);
            }
        }
        let coefficient = |i, j| match parameter {
            Some(k) => (index(i, j) == k).then_some(1.0),
            None => Some(th[index(i, j)]),
        };
        let factor = Scaled::new(if off_only { 1.0 } else { th[rate] });
        let totals: Vec<_> = columns
            .iter()
            .map(|v| {
                let sum = scaled_sum(v.iter().copied());
                let low = scaled_sum(v.iter().copied().chain([-sum]));
                let rest = if low == 0.0 {
                    0.0
                } else {
                    scaled_sum(v.iter().copied().chain([-sum, -low]))
                };
                (sum, low, rest)
            })
            .collect();
        let mut out = Vec::with_capacity(w.len());
        let mut wave = vec![0.0; self.width];
        for p in &self.patterns {
            for row in w[p.rows.clone()].chunks_exact(p.levels.len()) {
                for (&i, &x) in p.levels.iter().zip(row) {
                    wave[i] = x;
                }
                for &i in &p.levels {
                    let mut y = Scaled::new(0.0);
                    let mut correction = Scaled::new(0.0);
                    for (j, &(sum, low, rest)) in totals.iter().enumerate() {
                        let Some(u) = coefficient(i, j) else {
                            continue;
                        };
                        let other = sum - wave[j];
                        // FastTwoSum recovers the part lost when removing this wave.
                        // It can cancel the first remainder of the column total.
                        let error = if sum.abs() >= wave[j].abs() {
                            (sum - other) - wave[j]
                        } else {
                            sum - (other + wave[j])
                        };
                        let tail = (low + error) + rest;
                        if tail != 0.0 {
                            correction = correction.plus(factor.times(tail).times(u));
                        }
                        let x = if off_only {
                            Scaled::new(other)
                        } else {
                            coupled(th[rate], other, wave[j])
                        };
                        y = y.plus(x.times(u));
                    }
                    out.push(y.plus(correction));
                }
                for &i in &p.levels {
                    wave[i] = 0.0;
                }
            }
        }
        out
    }
}

fn eliminate(
    width: usize,
    patterns: &[Pattern],
    th: &[f64],
    units: &[i32],
    s: Option<(usize, i32)>,
    t: Option<(usize, i32)>,
    product: bool,
) -> Option<(Dual, Vec<Pivot>)> {
    let rate = th.len() - 1;
    let scaled = |k, shift| {
        let seed = |axis: Option<(usize, i32)>| match axis {
            Some((i, power)) if i == k => scale(1.0, if k == rate { shift } else { shift + power }),
            _ => 0.0,
        };
        Dual {
            v: scale(th[k], shift - units[k]),
            a: seed(s),
            b: seed(t),
            ab: 0.0,
        }
    };
    let rho = scaled(rate, units[rate]);
    let zero = Dual::constant(0.0);
    // Seed a single direction S_st for its trace. For a trace product use
    // S + x S_s + y S_t, whose log determinant has cross derivative -tr(S^-1 S_s S^-1 S_t).
    let entry = |mut x: Dual| {
        if t.is_some() && !product {
            x.a = x.ab;
        }
        x.ab = 0.0;
        x
    };
    let u = |i, j| scaled(index(i, j), 0);
    let a = |i, j| entry(u(i, j).mul(Dual::constant(1.0) - rho));
    let between = |i, j| entry(scaled(index(i, j), units[rate]).mul(scaled(rate, 0)));
    let mut c: Square = (0..width)
        .map(|i| (0..width).map(|j| between(i, j)).collect())
        .collect();
    // Let q_i count earlier waves of i and b(q) = 1 + (q-1) rho.
    // F[i,:] = b(q_i) C[i,:] - rho A[i,:] starts at zero except for
    // the separately seeded U,rho cross direction.
    let b = |q: f64| entry(rho).chain(rho.v.mul_add(q - 1.0, 1.0), q - 1.0, 0.0);
    let mut counts = vec![0.0; width];
    let mut residual = (patterns.len() > 1).then(|| {
        let mut e = vec![vec![zero; width]; width];
        if t.is_some() {
            for (i, row) in e.iter_mut().enumerate() {
                for (j, x) in row.iter_mut().enumerate() {
                    let h = scaled(index(i, j), units[rate]);
                    *x = c[i][j] - entry(h).mul(entry(scaled(rate, 0)));
                }
            }
        }
        e
    });
    let mut log = zero;
    // For an off-wave direction K, track changes to C separately from its
    // initial derivative K. The second axis differentiates the trace for U.
    let off = s.is_some_and(|(k, _)| k == rate) && t != s && {
        let waves: usize = patterns.iter().map(|p| p.rows.len() / p.levels.len()).sum();
        let change = waves as f64 * rho.v;
        // Use the ordinary pivot derivatives when a mean or contrast dominates.
        change.abs() <= (1.0 - rho.v) + change.min(0.0)
    };
    let mut delta = if off {
        vec![vec![zero; width]; width]
    } else {
        Vec::new()
    };
    // The value and b components hold the scaled C. The a and ab components
    // hold only the Schur correction to its off-wave derivative.
    let lift = s.filter(|&(k, _)| k == rate).map_or(0, |(_, e)| e);
    let direction = |x: Dual| Dual {
        a: x.a,
        ab: x.ab,
        ..zero
    };
    let base = |x: Dual| Dual {
        v: x.v,
        b: x.b,
        ..zero
    };
    if off {
        for (i, row) in delta.iter_mut().enumerate() {
            for (j, x) in row.iter_mut().enumerate() {
                *x = base(scaled(index(i, j), units[rate]).mul(scaled(rate, lift)));
            }
        }
    }
    let mut slope = zero;
    let mut factors = Vec::new();
    for (r, p) in patterns.iter().enumerate() {
        let levels = &p.levels;
        let m = Dual::constant((p.rows.len() / levels.len()) as f64);
        let mut contrast: Square = levels
            .iter()
            .map(|&i| levels.iter().map(|&j| a(i, j)).collect())
            .collect();
        let common = rho.chain(rho.v.mul_add(m.v - 1.0, 1.0), m.v - 1.0, 0.0);
        let mut mean: Square = levels
            .iter()
            .map(|&i| {
                levels
                    .iter()
                    .map(|&j| {
                        if r == 0 {
                            entry(u(i, j).mul(common))
                        } else if let Some(e) = &residual {
                            // Use the row with more previous observations for both triangles.
                            let (i, j) = if counts[i] < counts[j] {
                                (j, i)
                            } else {
                                (i, j)
                            };
                            let q = counts[i];
                            (a(i, j).mul(b(q + m.v)) + m.mul(e[i][j])).mul(b(q).recip())
                        } else {
                            a(i, j) + m.mul(c[i][j])
                        }
                    })
                    .collect()
            })
            .collect();
        if m.v > 1.0 {
            log = log + Dual::constant(m.v - 1.0).mul(invert(&mut contrast)?);
        }
        log = log + invert(&mut mean)?;
        let mut gain = Vec::new();
        if r + 1 < patterns.len() || s.is_none() {
            for (i, row) in c.iter().enumerate() {
                // On an observed row, G = (rho I + F P^-1) / b(q+m).
                let selected = residual.as_ref().filter(|_| levels.contains(&i));
                let source = selected.map_or(row, |e| &e[i]);
                gain.push(
                    mean.iter()
                        .zip(levels)
                        .map(|(col, &j)| {
                            let g = levels
                                .iter()
                                .zip(col)
                                .fold(zero, |v, (&k, x)| v + source[k].mul(*x));
                            if selected.is_some() {
                                let q = counts[i];
                                let base = if i == j { entry(rho) } else { zero };
                                (base + g).mul(b(q + m.v).recip())
                            } else {
                                g
                            }
                        })
                        .collect::<Vec<_>>(),
                );
            }
        }
        if off {
            let wide: Square = delta
                .iter()
                .map(|row| {
                    mean.iter()
                        .map(|col| {
                            levels
                                .iter()
                                .zip(col)
                                .fold(zero, |v, (&k, &x)| v + base(row[k]).mul(base(x)))
                        })
                        .collect()
                })
                .collect();
            // P_x = (m-1) K + m delta_x. Combine the two K terms using
            // P^-1 - A^-1 = -m A^-1 G[S,:] before any subtraction.
            for (i, &a) in levels.iter().enumerate() {
                for (j, &b) in levels.iter().enumerate() {
                    let mut part = mean[i][j].mul(direction(delta[a][b]));
                    if m.v > 1.0 {
                        let k = between(a, b).a;
                        if k != 0.0 {
                            let d = levels
                                .iter()
                                .enumerate()
                                .fold(zero, |v, (l, &u)| v + contrast[i][l].mul(wide[u][j]));
                            part = part
                                - d.mul(Dual {
                                    a: (m.v - 1.0) * k,
                                    ..zero
                                });
                        }
                    }
                    slope = slope + m.mul(part);
                }
            }
            if r + 1 < patterns.len() {
                // Differentiate C - m C[:,S] G'. Scale one factor in each product.
                for (i, row) in delta.iter_mut().enumerate() {
                    let before: Vec<_> = levels.iter().map(|&k| base(row[k])).collect();
                    for (j, x) in row.iter_mut().enumerate() {
                        for (l, &k) in levels.iter().enumerate() {
                            let term =
                                before[l].mul(gain[j][l]) + direction(c[i][k]).mul(wide[j][l]);
                            *x = *x - m.mul(term);
                        }
                    }
                }
            }
        }
        if r + 1 < patterns.len() {
            // After the first gain, keep the direct A + m C form near rho = 1.
            // Only negative correlations can make the scalar b(q+m) vanish.
            if rho.v >= 0.0 {
                residual = None;
            }
            if let Some(e) = &mut residual {
                // On S, F' = F - m F[:,S] G'. Elsewhere subtract
                // b(q) times the ordinary Schur correction.
                for (i, row) in e.iter_mut().enumerate() {
                    let selected = levels.contains(&i);
                    let factor = if selected { m } else { m.mul(b(counts[i])) };
                    let source = if selected { &*row } else { &c[i] };
                    let terms: Vec<_> = levels.iter().map(|&k| factor.mul(source[k])).collect();
                    for (x, g) in row.iter_mut().zip(&gain) {
                        for (&term, &y) in terms.iter().zip(g) {
                            *x = *x - term.mul(y);
                        }
                    }
                    if selected {
                        counts[i] += m.v;
                    }
                }
            }
            // G = C[:,S] P^-1. On S, C - m G C[S,:] = A[S,S] G' avoids cancellation near rho = 1.
            let mut next = c.clone();
            for i in 0..width {
                for j in 0..=i {
                    let (i, j) = if levels.contains(&j) { (j, i) } else { (i, j) };
                    let selected = levels.contains(&i);
                    let mut value = if selected { zero } else { c[i][j] };
                    for (&k, &g) in levels.iter().zip(&gain[j]) {
                        value = if selected {
                            value + a(i, k).mul(g)
                        } else {
                            value - m.mul(c[i][k]).mul(g)
                        };
                    }
                    next[i][j] = value;
                    next[j][i] = value;
                }
            }
            c = next;
        }
        if s.is_none() {
            let values = |m: Square| {
                m.into_iter()
                    .map(|r| r.into_iter().map(|x| x.v).collect())
                    .collect()
            };
            factors.push(Pivot {
                mean: values(mean),
                contrast: values(contrast),
                gain: values(gain),
            });
        }
    }
    if off {
        log.a = slope.a;
        log.ab = slope.ab;
    }
    Some((log, factors))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mixed::{Depth, Model, What, cholesky_inverse, long::Long, product, trace_product};
    use statscraft_syntax::CovType;

    fn model(waves: usize) -> Model {
        let mut levels = Vec::new();
        let mut group = Vec::new();
        for i in 0..waves {
            for k in [2, 0, 1] {
                for g in [1, 0] {
                    if (i + k + g) % 4 != 0 && (g == 1 || k == 0 && i < 6) {
                        levels.push(k * waves + i);
                        group.push(g);
                    }
                }
            }
        }
        let n = levels.len();
        Model {
            y: (0..n).map(|i| (i as f64 * 1.3).sin()).collect(),
            y_shift: 0.0,
            x: (0..n).map(|i| vec![1.0, (i as f64 * 0.3).cos()]).collect(),
            p: 2,
            ml: false,
            blocks: vec![
                Block::new(CovType::UnCs, waves, vec![], 0, waves),
                Block::new(CovType::UnCs, 3 * waves, vec![], 2, waves),
                Block::new(CovType::Id, 1, vec![], 9, 1),
            ],
            residuals: 2,
            residual_group: group.clone(),
            nz: vec![(0..n).map(|i| vec![(0, (i % 7) as f64 / 4.0)]).collect()],
            subject: vec![vec![0; n]],
            random_category: vec![None],
            repeated: Some((group, levels)),
            coords: vec![],
            g: (0..n).map(|i| 0.6 + (i % 9) as f64 * 0.21).collect(),
            mult: vec![],
            groups: vec![(0..n).rev().collect()],
            group_of: vec![0; n],
            members: vec![],
            parameter_units: vec![1.0; 10],
            unit_residual: false,
            case_blocks: None,
            cases: n as f64,
        }
    }

    fn close(x: f64, y: f64, tol: f64) {
        assert!((x - y).abs() <= tol * (1.0 + y.abs()), "{x} vs {y}");
    }

    fn relative(x: f64, y: f64) {
        assert!(y != 0.0 && (x / y - 1.0).abs() < 2e-11, "{x:e} vs {y:e}");
    }

    fn series(th: &[f64], weights: Vec<f64>, levels: Vec<usize>) -> Long {
        let m = 2048;
        let mut data = model(m);
        let width = 1 + levels.iter().max().unwrap() / m;
        data.blocks[0] = Block::new(CovType::UnCs, width * m, vec![], 0, m);
        data.residual_group.fill(0);
        data.repeated = Some((vec![0; levels.len()], levels));
        data.g = weights;
        Long::new(&data, th, &(0..data.g.len()).collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn removing_a_wave_preserves_the_small_total() {
        let m = 2048;
        let rho = 1.0_f64.next_down();
        let b = series(&[1.0, rho], vec![1.0; m], (0..m).collect());
        for sign in [1.0, -1.0] {
            let mut w = vec![0.0; m];
            let tiny = sign * scale(1.0, -54);
            w[..3].copy_from_slice(&[1.0, -1.0, tiny]);
            for what in [What::Value, What::D1(0)] {
                let y = b.times(what, &w);
                relative(y[0], (1.0 - rho) + rho * tiny);
                relative(y[1], -(1.0 - rho) + rho * tiny);
            }
        }
    }

    #[test]
    fn removing_a_wave_keeps_derivative_remainders_across_outcomes() {
        let m = 1001;
        let levels: Vec<_> = (0..m).chain(2048..2048 + m).collect();
        let b = series(&[1.0, 0.5, 1.0, 0.25], vec![1.0; 2 * m], levels);
        let mut w = vec![0.0; 2 * m];
        let tiny = scale(1.0, -54);
        w[..3].copy_from_slice(&[1.0, -1.0, tiny]);
        w[m + 1] = 2.0;
        relative(b.times(What::D1(3), &w)[0], tiny);
        w[1] = 0.0;
        relative(b.times(What::D2(3, 0), &w)[0], tiny);
    }

    #[test]
    fn inverse_keeps_cross_entries_below_the_normalized_range() {
        let m = 1001;
        let large = scale(1.0, 1000);
        for first in [0, 1] {
            for n in [m, m + 17] {
                let levels: Vec<_> = (0..m)
                    .map(|i| first * 2048 + i)
                    .chain((0..n).map(|i| (1 - first) * 2048 + i))
                    .collect();
                for h in [scale(1.0, -600), -scale(1.0, -559), scale(1.0, -522)] {
                    for rho in [0.0, 0.25, -0.0005, scale(1.0, -200), 1.0_f64.next_down()] {
                        let mut th = [1.0, h, 1.0, rho];
                        th[2 * first] = large;
                        let mut weights = vec![1.0; m + n];
                        if n > m {
                            weights[0] = 0.25;
                            weights[m] = 4.0;
                        }
                        let b = series(&th, weights, levels.clone());
                        let mut w = vec![0.0; m + n];
                        w[0] = if m == n { large } else { 2.0 * large };
                        let y = b.solve(&w);
                        // The first outcome conditional on the second has variance
                        // large - h^2, which rounds to large in these units.
                        let tail = -rho / ((1.0 - rho) * (1.0 + (m - 1) as f64 * rho));
                        let diag = 1.0 / (1.0 - rho) + tail;
                        relative(y[m], -h * diag * if n > m { 2.0 } else { 1.0 });
                        if rho != 0.0 {
                            relative(y[m + 1], -h * tail);
                            relative(y[1], tail);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn disjoint_inverse_uses_the_solved_mean_for_a_tiny_cross_entry() {
        let m = 1001;
        let n = 1018;
        let u = scale(1.0, 1000);
        let levels: Vec<_> = (0..m).chain(2048 + m..2048 + m + n).collect();
        let mut w = vec![0.0; m + n];
        w[0] = u;
        for (h, rho) in [
            (scale(1.3, -600), 1.0_f64.next_down()),
            (-scale(1.0, -350), scale(1.0, -400)),
        ] {
            let b = series(&[u, h, 1.0, rho], vec![1.0; m + n], levels.clone());
            let common = |k: usize| rho.mul_add((k - 1) as f64, 1.0);
            relative(b.solve(&w)[m], -rho * h / (common(m) * common(n)));
        }
    }

    #[test]
    fn weak_cross_products_of_a_small_impulse_survive_restoring_units() {
        let m = 1001;
        let levels: Vec<_> = (0..m).chain(2048..2048 + m).collect();
        let h = scale(1.3, -700);
        let rho = scale(1.0, -200);
        let th = [scale(1.0, 1000), h, scale(1.0, -1000), rho];
        let b = series(&th, vec![1.0; 2 * m], levels);
        let mut w = vec![0.0; 2 * m];
        w[0] = scale(1.0, -110);
        let y = b.solve(&w);
        relative(y[m], -h * w[0]);
        relative(y[m + 1], rho * h * w[0]);
    }

    #[test]
    fn inverse_propagates_two_tiny_cross_entries() {
        let n = 671;
        let levels = (0..3)
            .flat_map(|i| (0..n).map(move |k| i * 2048 + k))
            .collect();
        let mut weights = vec![1.0; 3 * n];
        weights[2 * n] = scale(1.0, 400);
        let u = scale(1.0, -1000);
        let h = scale(1.0, -1060);
        let b = series(&[u, h, 1.0 / u, 0.0, h, u, 0.0], weights, levels);
        let mut w = vec![0.0; 3 * n];
        w[0] = 1.0;
        // The last cofactor is h^2 and the determinant rounds to u.
        relative(b.solve(&w)[2 * n], scale(1.0, -920));
    }

    #[test]
    fn weak_products_recover_a_remainder_smaller_than_the_removed_wave() {
        let m = 2048;
        for rho in [scale(1.0, -100), -scale(1.0, -100)] {
            let b = series(&[1.0, rho], vec![1.0; m], (0..m).collect());
            let mut w = vec![0.0; m];
            w[..3].copy_from_slice(&[-rho, 1.0, scale(1.0, -200)]);
            relative(b.times(What::Value, &w)[0], scale(rho, -200));
        }
    }

    #[test]
    fn weak_products_survive_variance_and_weight_scaling() {
        let m = 2048;
        for sign in [1.0, -1.0] {
            for (rho, impulse) in [(1e-250, 1e-100), (1e-200, 1e-200), (1e-200, 1e-115)] {
                let u = 1e300;
                let b = series(&[u, sign * rho], vec![1.0; m], (0..m).collect());
                let mut v = vec![0.0; m];
                v[0] = impulse;
                let y = b.times(What::Value, &v);
                relative(y[0], u * impulse);
                for &x in &y[1..] {
                    relative(x, sign * (u * rho) * impulse);
                }
                relative(b.times(What::D1(1), &v)[1], u * impulse);
            }
        }
    }

    #[test]
    fn weak_products_keep_the_remainder_of_the_wave_sum() {
        let m = 2048;
        for rho in [scale(1.0, -600), -scale(1.0, -600)] {
            let b = series(&[scale(1.0, 1000), rho], vec![1.0; m], (0..m).collect());
            let mut v = vec![0.0; m];
            v[..3].copy_from_slice(&[-rho, 1.0, scale(1.0, -500)]);
            relative(b.times(What::Value, &v)[0], scale(rho, 500));
        }
    }

    #[test]
    fn weak_derivatives_on_disjoint_weighted_levels() {
        let m = 2048;
        let mut weights = vec![1.0; m];
        weights[0] = 4.0;
        weights[1] = 1e-280;
        for sign in [1.0, -1.0] {
            let levels = (0..m).map(|i| i + m * (i % 2)).collect();
            let th = [2.0, -0.25, 1.0, sign * 1e-200];
            let b = series(&th, weights.clone(), levels);
            let mut v = vec![0.0; m];
            v[0] = 2e-200;
            relative(b.times(What::Value, &v)[1], -0.25 * sign * 1e-260);
            relative(b.times(What::D1(1), &v)[1], sign * 1e-260);
            relative(b.times(What::D1(3), &v)[1], -0.25 * 1e-60);
            relative(b.times(What::D2(3, 1), &v)[1], 1e-60);
        }
    }

    #[test]
    fn weak_inverse_tail_survives_variance_scaling() {
        let m = 2048;
        for u in [1e-300, 1e-200] {
            for rho in [1e-300, -1e-300] {
                let b = series(&[u, rho], vec![1.0; m], (0..m).collect());
                let mut v = vec![0.0; m];
                v[0] = 1e-200;
                let y = b.solve(&v);
                relative(y[0], v[0] / u);
                for &x in &y[1..] {
                    relative(x, -(rho / u) * v[0]);
                }
            }
        }
    }

    #[test]
    fn weak_inverse_separates_weighted_inputs_at_different_scales() {
        let m = 2048;
        let mut weights = vec![1.0; m + 1];
        weights[0] = 4.0;
        weights[1] = 0.25;
        let mut v = vec![0.0; m + 1];
        v[0] = 1e-200;
        v[m] = 1.0;
        for sign in [1.0, -1.0] {
            let th = [1e-300, 0.0, 1.0, sign * 1e-300];
            let b = series(&th, weights.clone(), (0..=m).collect());
            let y = b.solve(&v);
            relative(y[0], 4e100);
            relative(y[1], -sign * 1e-200);
            relative(y[m - 1], -sign * 2e-200);
            relative(y[m], 1.0);
        }
    }

    #[test]
    fn weak_wave_coupling_keeps_the_impulse_tail() {
        for n in [0, 1001] {
            let m = 2048;
            let levels: Vec<_> = (0..m + n).collect();
            let block = Block::new(CovType::UnCs, if n == 0 { m } else { 2 * m }, vec![], 0, m);
            for rho in [1e-20, -1e-20, 1e-12, -1e-12] {
                let th = if n == 0 {
                    vec![1.0, rho]
                } else {
                    vec![1.0, 0.5, 2.0, rho]
                };
                let (order, f) = Factor::new(&block, &th, &levels, &levels).unwrap();
                // The second outcome minus half the first has independent variance 1.75.
                let tail = |k: usize| -rho / ((1.0 - rho) * (1.0 + (k - 1) as f64 * rho));
                for impulse in [0, m - 1] {
                    let v: Vec<_> = order
                        .iter()
                        .map(|&i| if i == impulse { 1.0 } else { 0.0 })
                        .collect();
                    for (&i, x) in order.iter().zip(f.solve(&v)) {
                        if i % m == impulse {
                            continue;
                        }
                        if i < n && impulse < n {
                            relative(x.value(0), tail(m) + tail(n) / 7.0);
                        } else if i < m {
                            relative(x.value(0), tail(m));
                        } else if impulse < n {
                            relative(x.value(0), -2.0 * tail(n) / 7.0);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn disjoint_cross_derivatives_keep_their_units_before_multiplication() {
        let n = 1001;
        let levels: Vec<_> = (0..n).chain(2048 + n..2048 + 2 * n).collect();
        let u = scale(1.0, -600);
        for rho in [u, -u, scale(1.0, -1074), -scale(1.0, -1074), 0.0] {
            let b = series(&[u, 0.0, u, rho], vec![1.0; 2 * n], levels.clone());
            let cross = What::D1(1);
            let actual = b.trace2(cross, cross);
            if rho == 0.0 {
                assert_eq!(actual, 0.0);
            } else {
                let mean = 1.0 + (n - 1) as f64 * rho;
                relative(actual, 2.0 * (n as f64 * (rho / u) / mean).powi(2));
                // A nonzero coupling carries the same two factors of rho
                // through the Schur update for the two variance derivatives.
                let h = -0.25;
                let b = series(&[u, h * u, u, rho], vec![1.0; 2 * n], levels.clone());
                let det = mean * mean - (n as f64 * rho * h).powi(2);
                let expected = (n as f64 * (rho / u) * h * mean / det).powi(2);
                for (s, t) in [(0, 2), (2, 0)] {
                    relative(b.trace2(What::D1(s), What::D1(t)), expected);
                }
                let b = series(&[1.0, 0.0, 1.0, rho], vec![1.0; 2 * n], levels.clone());
                relative(b.trace2(What::D1(0), What::D1(0)), n as f64);
            }
        }
    }

    #[test]
    fn weak_wave_traces_keep_the_mean_and_contrast_difference() {
        let m = 2048;
        for rho in [
            1e-20_f64,
            -1e-20,
            scale(1.0, -1074),
            -scale(1.0, -1074),
            -0.0004,
            0.25,
            1.0_f64.next_down(),
        ] {
            let slope =
                -((m * (m - 1)) as f64) * rho / ((1.0 - rho) * rho.mul_add((m - 1) as f64, 1.0));
            let u = if rho == 1.0_f64.next_down() {
                1.0
            } else {
                1e-300
            };
            let b = series(&[u, rho], vec![1.0; m], (0..m).collect());
            for (s, t) in [(0, 1), (1, 0)] {
                relative(b.trace(What::D2(s, t)), slope / u);
                relative(b.trace2(What::D1(s), What::D1(t)), slope / u);
            }
            relative(b.trace(What::D1(1)), slope);
        }
    }

    #[test]
    fn weak_wave_traces_include_the_schur_update_on_partial_grids() {
        let (m, n) = (2048, 1001);
        let levels: Vec<_> = (0..m + n).collect();
        let h = 0.25;
        for rho in [1e-20_f64, -1e-20, 0.0] {
            let b = series(&[1.0, h, 1.0, rho], vec![1.0; m + n], levels.clone());
            let slope = |k: usize| {
                -((k * (k - 1)) as f64) * rho / ((1.0 - rho) * (1.0 + (k - 1) as f64 * rho))
            };
            // Regress the partial series on the complete one to separate the two wave counts.
            let partial = slope(n) / (1.0 - h * h);
            let check = |x, y| {
                if rho == 0.0 {
                    assert_eq!(x, 0.0)
                } else {
                    relative(x, y)
                }
            };
            check(b.trace(What::D1(3)), slope(m) + slope(n));
            for (k, expected) in [slope(m) + h * h * partial, -2.0 * h * partial, partial]
                .into_iter()
                .enumerate()
            {
                for (s, t) in [(k, 3), (3, k)] {
                    check(b.trace(What::D2(s, t)), expected);
                    check(b.trace2(What::D1(s), What::D1(t)), expected);
                }
            }
        }
    }

    #[test]
    fn disjoint_levels_need_only_the_between_wave_covariance() {
        let block = Block::new(CovType::UnCs, 8, vec![], 0, 4);
        let u = scale(1.0, -600);
        let cross = scale(1.0, 430);
        for rho in [0.0, scale(1.0, -1040), -scale(1.0, -1040)] {
            let th = [u, cross, u, rho];
            let (_, f) = Factor::new(&block, &th, &[0, 1, 2, 3], &[0, 1, 6, 7]).unwrap();
            // The two constant modes have eigenvalues u(1+rho) +/- 2 rho cross.
            let c = 2.0 * rho * cross / u;
            relative(f.logdet, 4.0 * u.ln() + (1.0 - c * c).ln());
            relative(f.solve(&[1.0; 4])[0].value(0), 1.0 / (u * (1.0 + c)));
            if rho == 0.0 {
                assert_eq!(f.trace(3, None, false), 0.0);
            } else {
                relative(
                    f.trace(3, None, false),
                    -4.0 * c * cross / u / (1.0 - c * c),
                );
            }
        }
    }

    #[test]
    fn disparate_level_scales_keep_observed_pivots_and_traces() {
        let m = 2001;
        let block = Block::new(CovType::UnCs, 2 * m, vec![], 0, m);
        for (u, v, r) in [
            (1.0_f64, 1e306_f64, 0.0_f64),
            (1e306, 1.0, 0.0),
            (1e-250, 1e306, 0.375),
            (1e306, 1e-250, -0.375),
        ] {
            for n in [m, 1203] {
                let levels: Vec<_> = (0..m + n).collect();
                let root = u.sqrt() * v.sqrt();
                let rho = 0.5;
                let th = [u, r * root, v, rho];
                let (order, f) =
                    Factor::new(&block, &th, &levels, &levels).expect("positive observed pivots");
                // Regress the second outcome on the first. Its residual has n waves
                // and variance v(1-r^2), independent of the first outcome's m waves.
                let (a, b) = (m as f64, n as f64);
                let d = 1.0 - r * r;
                let log = |k: f64| (k - 1.0) * (1.0 - rho).ln() + (1.0 + (k - 1.0) * rho).ln();
                relative(f.logdet, a * u.ln() + b * (v * d).ln() + log(a) + log(b));
                relative(f.trace(0, None, false), (a + b * r * r / d) / u);
                relative(f.trace(2, None, false), b / (v * d));
                let slope =
                    |k: f64| (k - 1.0) * (1.0 / (1.0 + (k - 1.0) * rho) - 1.0 / (1.0 - rho));
                relative(f.trace(3, None, false), slope(a) + slope(b));
                if r != 0.0 {
                    relative(f.trace(1, None, false), -2.0 * b * r / (root * d));
                    relative(f.trace(0, Some(2), true), b * (r / (root * d)).powi(2));
                    relative(f.trace(2, Some(3), false), slope(b) / (v * d));
                }
                let rhs: Vec<_> = order
                    .iter()
                    .map(|&i| if i == m { 1.0 } else { 0.0 })
                    .collect();
                let tail = -rho / ((1.0 - rho) * (1.0 + (b - 1.0) * rho));
                for (&i, x) in order.iter().zip(f.solve(&rhs)) {
                    let value = if i % m == 0 {
                        1.0 / (1.0 - rho) + tail
                    } else {
                        tail
                    };
                    if i >= m {
                        relative(x.value(0), value / (v * d));
                    } else if i < n && r != 0.0 {
                        relative(x.value(0), -r * value / (root * d));
                    }
                }
            }
        }
    }

    #[test]
    fn incomplete_weighted_blocks_match_dense_cholesky() {
        let model = model(8);
        let cases: Vec<_> = model.groups[0]
            .iter()
            .copied()
            .filter(|&i| model.residual_group[i] == 1)
            .collect();
        let w: Vec<_> = cases.iter().map(|&i| model.y[i]).collect();
        for rho in [-0.16, 0.0, 0.42, 0.9999] {
            let th = [0.6, 0.1, 1.3, -0.05, 1.1, 0.13, 0.09, 2.1, rho, 0.0];
            let long = Long::new(&model, &th, &cases).unwrap();
            let matrix = |what| model.matrix(&cases, &th, what);
            let dense = matrix(What::Value);
            let (inv, ld) = cholesky_inverse(&dense).unwrap();
            let tol = if rho > 0.9 { 2e-7 } else { 1e-10 };
            close(long.logdet, ld, tol);
            for (x, y) in long.solve(&w).into_iter().zip(mat_vec(&inv, &w)) {
                close(x, y, tol);
            }
            let check = |what| {
                let d = matrix(what);
                for (x, y) in long.times(what, &w).into_iter().zip(mat_vec(&d, &w)) {
                    close(x, y, 1e-11);
                }
                if !matches!(what, What::Value) {
                    close(long.trace(what), trace_product(&inv, &d), tol);
                }
            };
            check(What::Value);
            for s in 0..9 {
                check(What::D1(s));
                let a = product(&inv, &matrix(What::D1(s)));
                for t in 0..9 {
                    check(What::D2(s, t));
                    let b = product(&inv, &matrix(What::D1(t)));
                    close(
                        long.trace2(What::D1(s), What::D1(t)),
                        trace_product(&a, &b),
                        tol,
                    );
                }
            }
        }
    }

    #[test]
    fn disjoint_mean_pivots_retain_the_schur_correction_in_both_orders() {
        let n = 2051;
        let r = -1.0_f64 / 2050.0;
        for k in [1, 2] {
            let waves = n + k;
            let block = Block::new(CovType::UnCs, 2 * waves, vec![], 0, waves);
            let cases: Vec<_> = (0..waves).collect();
            for long in [1, 0] {
                let levels: Vec<_> = cases
                    .iter()
                    .map(|&i| i + waves * if i < n { long } else { 1 - long })
                    .collect();
                let factor = |rho, h| Factor::new(&block, &[1.0, h, 1.0, rho], &cases, &levels);
                assert!(factor(r.next_down(), 0.0).is_none());
                assert!(factor(r, scale(1.0, -24)).is_none());
                for h in [0.0, scale(1.0, -26), -scale(1.0, -26)] {
                    let (order, f) = factor(r, h).expect("positive observed means");
                    // The contrast modes have variance 1-r. The two constant modes
                    // have diagonal a,b and covariance sqrt(kn) r h.
                    let a = 1.0 + (k - 1) as f64 * r;
                    let b = scale(1.0, -60);
                    let kn = (k * n) as f64;
                    let d = a * b - kn * (r * h).powi(2);
                    let slope = ((k - 1) as f64 * b + 2050.0 * a - 2.0 * kn * r * h * h) / d;
                    let contrasts = (waves - 2) as f64;
                    relative(f.logdet, contrasts * (1.0 - r).ln() + d.ln());
                    relative(f.trace(3, None, false), slope - contrasts / (1.0 - r));
                    relative(f.trace(2 * long, None, false), 2050.0 + a * b / d);
                    relative(
                        f.trace(2 * (1 - long), None, false),
                        (k - 1) as f64 + a * b / d,
                    );
                    let cross = -2.0 * kn * r * r * h / d;
                    relative(
                        f.trace(1, Some(1), true),
                        2.0 * kn * r * r / d + cross * cross,
                    );
                    if h != 0.0 {
                        relative(f.trace(1, None, false), cross);
                        relative(f.trace(1, Some(3), false), cross / r);
                        relative(f.trace(1, Some(3), true), cross * (slope - 1.0 / r));
                    }
                    let v: Vec<_> = order
                        .iter()
                        .map(|&i| if i < n { 1.0 } else { 0.0 })
                        .collect();
                    for (&i, x) in order.iter().zip(f.solve(&v)) {
                        if i < n {
                            relative(x.value(0), a / d);
                        } else {
                            close(x.value(0), -(n as f64) * r * h / d, 2e-11);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn split_outcome_means_retain_the_full_wave_boundary() {
        let n = 2051;
        let r = -1.0_f64 / 2050.0;
        let block = Block::new(CovType::UnCs, 2 * n, vec![], 0, n);
        for k in [1, 2, 1000, 2050] {
            let cases: Vec<_> = (0..n + k).collect();
            for long in [0, 1] {
                let levels: Vec<_> = cases
                    .iter()
                    .map(|&i| if i < n { long * n + i } else { i - long * n })
                    .collect();
                let h = 0.3;
                let factor = |rho| Factor::new(&block, &[1.0, h, 1.0, rho], &cases, &levels);
                assert!(factor(r.next_down()).is_none());
                for rho in [r, r.next_up(), 1.0_f64.next_down()] {
                    let (order, f) = factor(rho).expect("positive split mean");
                    // Subtract h times the complete series from the partial one.
                    let a = rho.mul_add((k - 1) as f64, 1.0);
                    let b = rho.mul_add(2050.0, 1.0);
                    let v = 1.0 - h * h;
                    let contrasts = (n + k - 2) as f64;
                    relative(
                        f.logdet,
                        contrasts * (1.0 - rho).ln() + (a * b).ln() + k as f64 * v.ln(),
                    );
                    relative(
                        f.trace(3, None, false),
                        2050.0 / b + (k - 1) as f64 / a - contrasts / (1.0 - rho),
                    );
                    relative(
                        f.trace(3, Some(3), true),
                        (2050.0 / b).powi(2)
                            + ((k - 1) as f64 / a).powi(2)
                            + contrasts / (1.0 - rho).powi(2),
                    );
                    relative(f.trace(1, None, false), -2.0 * k as f64 * h / v);
                    let cross = -2.0 * h / v * (k - 1) as f64 * (1.0 / a - 1.0 / (1.0 - rho));
                    for product in [false, true] {
                        close(f.trace(1, Some(3), product), cross, 2e-11);
                    }
                    let rhs: Vec<_> = order
                        .iter()
                        .map(|&i| if i < n { 1.0 } else { 0.0 })
                        .collect();
                    for (&i, x) in order.iter().zip(f.solve(&rhs)) {
                        let expected = if i < k {
                            1.0 / b + h * h / (a * v)
                        } else if i < n {
                            1.0 / b
                        } else {
                            -h / (a * v)
                        };
                        relative(x.value(0), expected);
                    }
                }
            }
        }
    }

    #[test]
    fn only_observed_pairs_need_a_positive_pivot() {
        let block = Block::new(CovType::UnCs, 8, vec![], 0, 4);
        let valid = |rho| {
            Factor::new(&block, &[1.0, 1.5, 1.0, rho], &[0, 1, 2, 3], &[0, 1, 6, 7]).is_some()
        };
        // U alone is indefinite. The two disjoint pairs have smallest eigenvalue 1+4 rho for rho < 0.
        assert!(valid(0.0));
        assert!(valid(-0.24999));
        assert!(!valid(-0.25001));
        let block = Block::new(CovType::UnCs, 2051, vec![], 0, 2051);
        let levels: Vec<_> = (0..2051).collect();
        let factor = |rho| Factor::new(&block, &[1.0, rho], &levels, &levels);
        let r = -1.0 / 2050.0;
        let (_, f) = factor(r).unwrap();
        close(f.solve(&vec![1.0; 2051])[0].value(0), 2_f64.powi(60), 1e-12);
        close(
            f.times(&[1.0, r], &vec![1.0; 2051], None, None)[0].value(0),
            2_f64.powi(-60),
            0.0,
        );
        assert!(factor(r.next_down()).is_none());
    }

    #[test]
    fn constant_and_sparse_inputs_at_extreme_variances() {
        let block = Block::new(CovType::UnCs, 2003, vec![], 0, 2003);
        let levels: Vec<_> = (0..2003).collect();
        let rho = 1.0_f64.next_down();
        for u in [1e-250, 1e306] {
            let (_, f) = Factor::new(&block, &[u, rho], &levels, &levels).unwrap();
            let common = 1.0 + 2002.0 * rho;
            close(
                f.solve(&vec![0.1; 2003])[0].value(0) * u * common,
                0.1,
                1e-12,
            );
            close(f.trace(0, None, false) * u, 2003.0, 1e-12);
            close(f.trace(1, None, false) * (1.0 - rho), -2002.0, 1e-12);
        }
        let (_, f) = Factor::new(&block, &[1.0, 0.0], &levels, &levels).unwrap();
        let mut x = vec![0.0; 2003];
        x[0] = 1e100;
        x[1] = 1e-100;
        assert_eq!(f.solve(&x)[1].value(0), x[1]);
    }

    #[test]
    fn long_grouped_blocks_and_shared_random_effect_have_the_profile_hessian() {
        let mut model = model(900);
        let th = [0.6, -0.12, 1.3, -0.05, 1.1, 0.13, 0.09, 2.1, 0.15, 0.2];
        for ml in [true, false] {
            model.ml = ml;
            let e = model
                .evaluate(&th, Depth::Hessian { expected: false })
                .unwrap();
            for j in 0..th.len() {
                let mut p = th;
                let step = 1e-5;
                p[j] -= step;
                let lo = model
                    .evaluate(&p, Depth::Hessian { expected: true })
                    .unwrap();
                p[j] += 2.0 * step;
                let hi = model
                    .evaluate(&p, Depth::Hessian { expected: true })
                    .unwrap();
                close(e.grad[j], (hi.f - lo.f) / (2.0 * step), 1e-5);
                for i in 0..th.len() {
                    close(e.hess[i][j], (hi.grad[i] - lo.grad[i]) / (2.0 * step), 1e-5);
                }
            }
        }
    }
}
