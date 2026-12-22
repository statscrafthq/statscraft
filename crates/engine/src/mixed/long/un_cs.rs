//! Between waves the covariance is C = rho U. Within one wave add A = (1-rho) U.
//! For m waves with the same observed levels S, the m-1 contrasts have block A[S,S].
//! Eliminate their normalized mean with pivot P = (A + m C)[S,S]. The remaining
//! waves again share one C, even if they have different sets of observations.

use super::{Dual, Num, Scaled, exponent, scale, scaled_sum, seeded};
use crate::mixed::{Block, Matrix, dot, mat_vec};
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
        let mut by_set = BTreeMap::<Vec<usize>, Vec<usize>>::new();
        for mut wave in waves {
            wave.sort_unstable_by_key(|&i| first(i));
            let levels: Vec<_> = wave.iter().copied().map(first).collect();
            if levels.windows(2).any(|p| p[0] == p[1]) {
                return None;
            }
            by_set.entry(levels).or_default().extend(wave);
        }
        let mut order = Vec::with_capacity(cases.len());
        let mut patterns = Vec::new();
        for (levels, rows) in by_set {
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
            }
        }
        let row_units: Vec<_> = order.iter().map(|&i| powers[first(i)]).collect();
        let log_d: f64 = row_units.iter().map(|&e| f64::from(e)).sum();
        let (log, pivots) = eliminate(width, &patterns, &th, &units, None, None, false)?;
        Some((
            order,
            Self {
                width,
                patterns,
                pivots,
                th,
                units,
                row_units,
                logdet: log.v + 2.0 * log_d * std::f64::consts::LN_2,
            },
        ))
    }

    pub(super) fn trace(&self, s: usize, t: Option<usize>, product: bool) -> f64 {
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
        scale(
            if product { -log.ab } else { log.a },
            -self.units[s] - t.map_or(0, |i| self.units[i]),
        )
    }

    pub(super) fn solve(&self, w: &[f64]) -> Vec<Scaled> {
        let mut inputs: Vec<_> = w
            .iter()
            .zip(&self.row_units)
            .map(|(&x, &unit)| {
                let Scaled(v, e) = Scaled::new(x);
                Scaled(v, e - unit)
            })
            .collect();
        let mut result = vec![Scaled::new(0.0); w.len()];
        let mut rhs = vec![0.0; w.len()];
        // A sparse entry contributes rho times its pattern mean. Process smaller
        // entries separately when that product would underflow before restoring D.
        let rho = self.th[self.th.len() - 1].abs();
        let resolution = if rho == 0.0 {
            f64::MIN_POSITIVE
        } else {
            f64::MIN_POSITIVE * w.len() as f64 / rho
        };
        while let Some(shift) = Scaled::pass(&mut inputs, &mut rhs, resolution) {
            for ((x, &unit), y) in result
                .iter_mut()
                .zip(&self.row_units)
                .zip(self.solve_normalized(&rhs))
            {
                let Scaled(v, e) = Scaled::new(y);
                *x = x.plus(Scaled(v, e + shift - unit));
            }
        }
        result
    }

    fn solve_normalized(&self, w: &[f64]) -> Vec<f64> {
        let mut offset = vec![0.0; self.width];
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
            if m > 1.0 && !direct(m) {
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
                .map(|(k, &i)| (center[k] + low[k]) - offset[i])
                .collect();
            for (x, row) in offset.iter_mut().zip(&pivot.gain) {
                *x += m * dot(row, &mean);
            }
            if m > 1.0 {
                let mut diff = vec![0.0; n];
                for (x, y) in rows
                    .chunks_exact(n)
                    .zip(out[p.rows.clone()].chunks_exact_mut(n))
                {
                    for (k, &i) in p.levels.iter().enumerate() {
                        // Subtract a weak common correction directly so it survives at zero inputs.
                        diff[k] = if direct(m) {
                            x[k] - offset[i]
                        } else {
                            (x[k] - center[k]) - low[k]
                        };
                    }
                    for (v, row) in y.iter_mut().zip(&pivot.contrast) {
                        *v = dot(row, &diff);
                    }
                }
            }
            means.push(mat_vec(&pivot.mean, &mean));
        }
        offset.fill(0.0);
        for ((p, pivot), mut mean) in self.patterns.iter().zip(&self.pivots).zip(means).rev() {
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
            let add = if direct(m) { correction } else { mean };
            for (x, y) in out[p.rows.clone()].iter_mut().zip(add.iter().cycle()) {
                *x += y;
            }
        }
        out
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
                (sum, factor.times(low))
            })
            .collect();
        // The low part contributes the same correction at every wave of a level.
        let mut correction = vec![Scaled::new(0.0); self.width];
        for (i, y) in correction.iter_mut().enumerate() {
            if !columns[i].is_empty() {
                for (j, &(_, low)) in totals.iter().enumerate() {
                    if let Some(u) = coefficient(i, j) {
                        *y = y.plus(low.times(u));
                    }
                }
            }
        }
        let mut out = Vec::with_capacity(w.len());
        let mut wave = vec![0.0; self.width];
        for p in &self.patterns {
            for row in w[p.rows.clone()].chunks_exact(p.levels.len()) {
                for (&i, &x) in p.levels.iter().zip(row) {
                    wave[i] = x;
                }
                for &i in &p.levels {
                    let mut y = Scaled::new(0.0);
                    for (j, &(sum, _)) in totals.iter().enumerate() {
                        let Some(u) = coefficient(i, j) else {
                            continue;
                        };
                        let other = sum - wave[j];
                        let x = if off_only {
                            Scaled::new(other)
                        } else {
                            coupled(th[rate], other, wave[j])
                        };
                        y = y.plus(x.times(u));
                    }
                    out.push(y.plus(correction[i]));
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
    s: Option<usize>,
    t: Option<usize>,
    product: bool,
) -> Option<(Dual, Vec<Pivot>)> {
    let at = seeded(th, s, t);
    let scaled = |k, shift| {
        let x = at(k);
        Dual {
            v: scale(x.v, shift - units[k]),
            a: scale(x.a, shift),
            b: scale(x.b, shift),
            ab: 0.0,
        }
    };
    let rate = th.len() - 1;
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
    let mut log = zero;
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
            for row in &c {
                gain.push(
                    mean.iter()
                        .map(|col| {
                            levels
                                .iter()
                                .zip(col)
                                .fold(zero, |v, (&k, x)| v + row[k].mul(*x))
                        })
                        .collect::<Vec<_>>(),
                );
            }
        }
        if r + 1 < patterns.len() {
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
        let width = if th.len() == 2 { 1 } else { 2 };
        data.blocks[0] = Block::new(CovType::UnCs, width * m, vec![], 0, m);
        data.residual_group.fill(0);
        data.repeated = Some((vec![0; levels.len()], levels));
        data.g = weights;
        Long::new(&data, th, &(0..data.g.len()).collect::<Vec<_>>()).unwrap()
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
    fn disjoint_levels_need_only_the_between_wave_covariance() {
        let block = Block::new(CovType::UnCs, 8, vec![], 0, 4);
        let u = scale(1.0, -600);
        let cross = scale(1.0, 430);
        for rho in [0.0, scale(1.0, -1040)] {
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
