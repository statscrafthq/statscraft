//! Between waves the covariance is C = rho U. Within one wave add A = (1-rho) U.
//! For m waves with the same observed levels S, the m-1 contrasts have block A[S,S].
//! Eliminate their normalized mean with pivot P = (A + m C)[S,S]. The remaining
//! waves again share one C, even if they have different sets of observations.

use super::range::{Fast, Scalar, Sum};
use super::{Dual, Scaled, exponent, scale};
use crate::mixed::Block;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

struct Pattern {
    levels: Vec<usize>,
    rows: Range<usize>,
}

struct Pivot<T> {
    mean: Vec<Vec<T>>,
    contrast: Vec<Vec<T>>,
    gain: Vec<Vec<T>>,
}

enum Pivots {
    Fast(Vec<Pivot<Fast>>),
    Wide(Vec<Pivot<Scaled>>),
}

pub(super) struct Factor {
    width: usize,
    patterns: Vec<Pattern>,
    pivots: Pivots,
    th: Vec<f64>,
    units: Vec<i64>,
    row_units: Vec<i64>,
    pub(super) logdet: f64,
}

pub(super) fn index(i: usize, j: usize) -> usize {
    let a = i.max(j);
    a * (a + 1) / 2 + i.min(j)
}

// Neither the common mean nor the contrast dominates the wave covariance.
fn weak_waves(patterns: &[Pattern], rho: f64) -> bool {
    let waves: usize = patterns.iter().map(|p| p.rows.len() / p.levels.len()).sum();
    let change = waves as f64 * rho;
    change.abs() <= (1.0 - rho) + change.min(0.0)
}

type Square<T> = Vec<Vec<Dual<T>>>;

fn reciprocal<T: Scalar>(x: Dual<T>) -> Dual<T> {
    let v = x.v;
    x.chain(
        T::from(1.0) / v,
        T::from(-1.0) / (v * v),
        T::from(2.0) / (v * v * v),
    )
}

// Differentiate x = q y using the known quotient, including when a common
// wave factor was kept out of the entries to preserve proportional rows.
fn quotient<T: Scalar>(x: Dual<T>, y: Dual<T>, v: T) -> Dual<T> {
    let a = (x.a - v * y.a) / y.v;
    let b = (x.b - v * y.b) / y.v;
    Dual {
        v,
        a,
        b,
        ab: (x.ab - v * y.ab - a * y.b - b * y.a) / y.v,
    }
}

// The determinant can be smaller than the rounding error in either product.
pub(super) fn minor<T: Scalar>(a: T, b: T, c: T, d: T) -> T {
    let [x, lo] = a.split(d);
    let [y, err] = b.split(c);
    (x - y) + (lo - err)
}

// Symmetric sweep on a single observed pivot, differentiating log |P| and P^-1 together.
fn invert<T: Scalar>(p: &mut Square<T>, factor: Dual<T>) -> Option<Dual<T>> {
    let zero = Dual::constant(0.0);
    let ln = |d: Dual<T>| {
        let value = d.v.log();
        let v = d.v;
        value
            .is_finite()
            .then(|| d.chain(T::from(value), T::from(1.0) / v, T::from(-1.0) / (v * v)))
    };
    let mut log = Dual::constant(p.len() as f64).product(ln(factor)?);
    for k in 0..p.len() {
        let d = p[k][k];
        log = log + ln(d)?;
        // Subtract column column' / d from the unswept entries, accumulating -P^-1.
        let mut column = p[k].clone();
        column[k] = Dual::constant(-1.0);
        p[k].fill(zero);
        for (i, &v) in column.iter().enumerate() {
            let (before, tail) = p.split_at_mut(i);
            let row = &mut tail[0];
            row[k] = zero;
            let ratio = quotient(v, d, v.v / d.v);
            let update = |j: usize, x: Dual<T>| {
                let mut next = x - ratio.product(column[j]);
                if j > k {
                    next.v = minor(x.v, v.v, column[j].v, d.v) / d.v;
                }
                next
            };
            for (j, other) in before.iter_mut().enumerate() {
                row[j] = update(j, row[j]);
                other[i] = row[j];
            }
            row[i] = update(i, row[i]);
        }
    }
    let inverse = reciprocal(factor);
    for x in p.iter_mut().flatten() {
        *x = (zero - *x).product(inverse);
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
            // Earlier eliminations can round proportional rows apart. Test
            // the original principal minors only for pairs sharing a wave.
            let u = |i, j| Scaled::new(th[index(i, j)]);
            for (k, &i) in levels.iter().enumerate() {
                for &j in &levels[..k] {
                    let c = u(i, j);
                    if minor(u(i, i), c, c, u(j, j)).0 <= 0.0 {
                        return None;
                    }
                }
            }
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
            .map(|k| i64::from(exponent(th[index(k, k)].sqrt())))
            .collect();
        let mut observed = vec![false; width];
        for &i in &order {
            observed[first(i)] = true;
        }
        let mut th = th.to_vec();
        let mut units = vec![0; th.len()];
        for i in 0..width {
            for j in 0..=i {
                let k = index(i, j);
                units[k] = powers[i] + powers[j];
                if !observed[i] || !observed[j] {
                    th[k] = 0.0;
                }
            }
        }
        let row_units: Vec<_> = order.iter().map(|&i| powers[first(i)]).collect();
        let log_d: f64 = row_units.iter().map(|&e| e as f64).sum();
        let (log, pivots) =
            match eliminate::<Fast>(width, &patterns, &th, &units, None, None, false) {
                Some((log, pivots)) => (log.v.0, Pivots::Fast(pivots)),
                None => {
                    let (log, pivots) =
                        eliminate::<Scaled>(width, &patterns, &th, &units, None, None, false)?;
                    (log.v.value(0), Pivots::Wide(pivots))
                }
            };
        Some((
            order,
            Self {
                width,
                patterns,
                pivots,
                th,
                units,
                row_units,
                logdet: log + 2.0 * log_d * std::f64::consts::LN_2,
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
        let unit = -self.units[s] - t.map_or(0, |k| self.units[k]);
        if matches!(self.pivots, Pivots::Fast(_))
            && let Some((log, _)) = eliminate::<Fast>(
                self.width,
                &self.patterns,
                &self.th,
                &self.units,
                Some(s),
                t,
                product,
            )
        {
            let x = if product { -log.ab.0 } else { log.a.0 };
            if x.is_finite() {
                return scale(x, unit);
            }
        }
        let (log, _) = eliminate::<Scaled>(
            self.width,
            &self.patterns,
            &self.th,
            &self.units,
            Some(s),
            t,
            product,
        )
        .expect("same pivots");
        if product {
            -log.ab.value(unit)
        } else {
            log.a.value(unit)
        }
    }

    pub(super) fn solve(&self, w: &[Scaled]) -> Vec<Scaled> {
        match &self.pivots {
            Pivots::Wide(p) => self.solve_wide(w, p),
            Pivots::Fast(p) => {
                let fast = self.normalize::<Fast>(w);
                if fast.iter().all(|x| x.0.is_finite()) {
                    let (result, refine) = self.solve_normalized(fast, p);
                    if !refine && result.iter().all(|x| x.0.is_finite()) {
                        return result;
                    }
                }
                let (_, wide) = eliminate::<Scaled>(
                    self.width,
                    &self.patterns,
                    &self.th,
                    &self.units,
                    None,
                    None,
                    false,
                )
                .expect("same pivots");
                self.solve_wide(w, &wide)
            }
        }
    }

    fn solve_wide(&self, w: &[Scaled], pivots: &[Pivot<Scaled>]) -> Vec<Scaled> {
        let (mut dx, refine) = self.solve_normalized(self.normalize(w), pivots);
        let rho = self.th[self.th.len() - 1];
        let weak = self.patterns.len() > 1 && rho != 0.0 && weak_waves(&self.patterns, rho);
        if !refine && !weak {
            return dx;
        }
        // Carry the residual and solution as sums of parts. On overlapping
        // patterns allow for the gap from rho to rho^2. When outcomes cancel,
        // allow a mean and a contrast correction per mantissa of input range.
        let mut rhs: Vec<_> = w.iter().map(|&v| vec![v]).collect();
        let mut result: Vec<_> = dx.iter().map(|&v| vec![v]).collect();
        let mut gap = if weak { -i64::from(exponent(rho)) } else { 0 };
        if refine {
            let mut powers = w
                .iter()
                .zip(&self.row_units)
                .filter(|(x, _)| !x.is_zero())
                .map(|(&x, &unit)| i64::from(exponent(x.0)) + x.1 - unit);
            if let Some(first) = powers.next() {
                let (lo, hi) = powers.fold((first, first), |(lo, hi), e| (lo.min(e), hi.max(e)));
                gap += 2 * (hi - lo);
            }
        }
        let passes = 2 + gap / i64::from(f64::MANTISSA_DIGITS);
        for _ in 0..passes {
            let mut columns = vec![Vec::new(); self.width];
            for p in &self.patterns {
                for (&i, &v) in p.levels.iter().cycle().zip(&dx[p.rows.clone()]) {
                    columns[i].push(v);
                }
            }
            let totals: Vec<_> = columns
                .into_iter()
                .map(|v| Scaled::parts(v.into_iter()))
                .collect();
            let mut residual = Vec::with_capacity(w.len());
            for p in &self.patterns {
                let n = p.levels.len();
                for j in p.rows.clone().step_by(n) {
                    for (k, &i) in p.levels.iter().enumerate() {
                        let here = p.levels.iter().enumerate().flat_map(|(l, &q)| {
                            let z = dx[j + l].split_product(self.th[index(i, q)]);
                            z.into_iter()
                                .map(|v| v.times(-1.0))
                                .chain(z.into_iter().flat_map(|v| v.split_product(rho)))
                        });
                        let common = totals.iter().enumerate().flat_map(|(q, parts)| {
                            let u = self.th[index(i, q)];
                            parts
                                .iter()
                                .flat_map(|v| v.split_product(-rho))
                                .flat_map(move |v| v.split_product(u))
                        });
                        let row = &mut rhs[j + k];
                        *row = Scaled::parts(row.iter().copied().chain(here).chain(common));
                        let Scaled(v, e) = Scaled::total(row.iter().copied());
                        residual.push(Scaled(v, e - self.row_units[j + k]));
                    }
                }
            }
            dx = self.solve_normalized(residual, pivots).0;
            for (row, &v) in result.iter_mut().zip(&dx) {
                row.push(v);
            }
        }
        result
            .into_iter()
            .map(|row| Scaled::total(row.into_iter()))
            .collect()
    }

    fn normalize<T: Scalar>(&self, input: &[Scaled]) -> Vec<T> {
        input
            .iter()
            .zip(&self.row_units)
            .map(|(&x, &e)| T::shifted(x.0, x.1 - e))
            .collect()
    }

    fn solve_normalized<T: Scalar>(&self, w: Vec<T>, pivots: &[Pivot<T>]) -> (Vec<Scaled>, bool) {
        let mut refine = false;
        let zero = T::from(0.0);
        let mat_vec = |matrix: &[Vec<T>], x: &[T], refine: &mut bool| {
            matrix
                .iter()
                .map(|row| {
                    Sum::new().project(row.iter().copied().zip(x.iter().copied()), zero, refine)
                })
                .collect::<Vec<_>>()
        };
        let mut offset = vec![zero; self.width];
        let mut anchor = vec![zero; self.width];
        let mut observed = vec![0; self.width];
        let mut previous = 0;
        let mut means = Vec::new();
        let mut out = vec![zero; w.len()];
        let mut sum = Sum::new();
        let rho = self.th[self.th.len() - 1];
        let direct = |m: f64| m > 1.0 && m * rho.abs() <= 1.0 - rho;
        for (p, pivot) in self.patterns.iter().zip(pivots) {
            let n = p.levels.len();
            let rows = &w[p.rows.clone()];
            let count = (rows.len() / n) as f64;
            let m = T::from(count);
            let mut center = rows[..n].to_vec();
            let mut low = vec![zero; n];
            let weak = direct(count);
            for k in 0..n {
                let column = rows.iter().skip(k).step_by(n).copied();
                // A constant design column has exactly zero contrasts, even
                // when summing and dividing would round its mean.
                if column.clone().all(|x| (x - center[k]).is_zero()) {
                    continue;
                }
                center[k] = T::total(column.clone()) / m;
                // A rounded mean error is amplified by 1/(1-rho) on the contrast space.
                if !weak {
                    low[k] = T::total(column.flat_map(|x| [x, zero - center[k]])) / m;
                }
            }
            let mean: Vec<_> = p
                .levels
                .iter()
                .enumerate()
                .map(|(k, &i)| {
                    let delta = center[k] - anchor[i];
                    T::total([center[k], zero - anchor[i], low[k], zero - offset[i]].into_iter())
                        .check(delta.abs() + low[k].abs() + offset[i].abs(), &mut refine)
                })
                .collect();
            let solved = mat_vec(&pivot.mean, &mean, &mut refine);
            if count > 1.0 {
                // P^-1 - A^-1 = -m G[S,:]' A^-1. Apply the contrast inverse
                // first to keep a large mean in one outcome out of the others.
                let mut shift = vec![zero; n];
                if weak {
                    let x = mat_vec(&pivot.contrast, &mean, &mut refine);
                    for (k, v) in shift.iter_mut().enumerate() {
                        *v = (zero - m)
                            * sum.project(
                                p.levels
                                    .iter()
                                    .zip(&x)
                                    .map(|(&i, &v)| (v, pivot.gain[i][k])),
                                zero,
                                &mut refine,
                            );
                    }
                }
                let mut diff = vec![zero; n];
                for (x, y) in rows
                    .chunks_exact(n)
                    .zip(out[p.rows.clone()].chunks_exact_mut(n))
                {
                    for (k, &i) in p.levels.iter().enumerate() {
                        // Subtract a weak common correction directly so it survives at zero inputs.
                        diff[k] = if weak {
                            (x[k] - anchor[i]).combine(zero - offset[i], &mut refine)
                        } else {
                            (x[k] - center[k]).combine(zero - low[k], &mut refine)
                        };
                    }
                    for ((v, row), d) in y.iter_mut().zip(&pivot.contrast).zip(&shift) {
                        *v = sum.project(
                            row.iter().copied().zip(diff.iter().copied()),
                            *d,
                            &mut refine,
                        );
                    }
                }
            }
            if p.rows.end == w.len() {
                means.push((solved, weak));
                continue;
            }
            for (x, row) in offset.iter_mut().zip(&pivot.gain) {
                let gain = sum.project(
                    row.iter().copied().zip(mean.iter().copied()),
                    zero,
                    &mut refine,
                );
                *x = sum.project([(m, gain)].into_iter(), *x, &mut refine);
            }
            if count * rho > 1.0 - rho {
                // On S, I - m G = A P^-1. Keep the small distance to the
                // current mean so the next pattern can subtract it accurately.
                for (k, &i) in p.levels.iter().enumerate() {
                    anchor[i] = center[k];
                    // When i occurs in every earlier wave, row i of A P^-1
                    // is b(previous)/b(previous+count) times the identity row.
                    if observed[i] == previous {
                        let q = previous as f64;
                        let ratio =
                            T::from(-rho.mul_add(q - 1.0, 1.0) / rho.mul_add(q + count - 1.0, 1.0));
                        offset[i] =
                            sum.project([(ratio, mean[k])].into_iter(), low[k], &mut refine);
                        continue;
                    }
                    let terms = p.levels.iter().zip(&solved).flat_map(|(&j, &x)| {
                        let u = index(i, j);
                        x.split(T::shifted(self.th[u], -self.units[u]))
                            .map(|v| (T::from(rho - 1.0), v))
                    });
                    offset[i] = sum.project(terms, low[k], &mut refine);
                }
            }
            previous += rows.len() / n;
            for &i in &p.levels {
                observed[i] += rows.len() / n;
            }
            means.push((solved, weak));
        }
        offset.fill(zero);
        for ((p, pivot), (mut mean, weak)) in self.patterns.iter().zip(pivots).zip(means).rev() {
            let n = p.levels.len();
            let m = T::from((p.rows.len() / n) as f64);
            let mut correction = vec![zero; n];
            for (k, y) in correction.iter_mut().enumerate() {
                *y = zero
                    - sum.project(
                        offset.iter().zip(&pivot.gain).map(|(&x, row)| (x, row[k])),
                        zero,
                        &mut refine,
                    );
            }
            for ((&k, x), &y) in p.levels.iter().zip(&mut mean).zip(&correction) {
                *x = x.combine(y, &mut refine);
                if p.rows.start != 0 {
                    offset[k] = sum.project([(m, *x)].into_iter(), offset[k], &mut refine);
                }
            }
            let add = if weak { correction } else { mean };
            for (x, y) in out[p.rows.clone()]
                .iter_mut()
                .zip(add.iter().copied().cycle())
            {
                *x = x.combine(y, &mut refine);
            }
        }
        let result = out
            .into_iter()
            .zip(&self.row_units)
            .map(|(x, &unit)| {
                let Scaled(v, e) = x.scaled();
                Scaled(v, e - unit)
            })
            .collect();
        (result, refine)
    }

    pub(super) fn times(&self, w: &[Scaled], s: Option<usize>, t: Option<usize>) -> Vec<Scaled> {
        let rate = self.th.len() - 1;
        let (parameter, off_only) = match (s, t) {
            (Some(i), Some(j)) if (i == rate) != (j == rate) => (Some(i.min(j)), true),
            (_, Some(_)) => return vec![Scaled::new(0.0); w.len()],
            (Some(i), None) if i == rate => (None, true),
            _ => (s, false),
        };
        let fast: Vec<_> = w.iter().map(|x| Fast::shifted(x.0, x.1)).collect();
        if fast.iter().all(|v| v.0.is_finite()) {
            let result = self.multiply(&fast, parameter, off_only);
            if result.iter().all(|x| x.0.is_finite()) {
                return result;
            }
        }
        self.multiply(w, parameter, off_only)
    }

    fn multiply<T: Scalar>(
        &self,
        w: &[T],
        parameter: Option<usize>,
        off_only: bool,
    ) -> Vec<Scaled> {
        let th = &self.th;
        let coefficient = |i, j| match parameter {
            Some(k) => (index(i, j) == k).then_some(T::from(1.0)),
            None => Some(T::from(th[index(i, j)])),
        };
        let rho = if off_only { 1.0 } else { th[th.len() - 1] };
        let mut local = Sum::new();
        if !off_only {
            local.add(T::from(1.0));
        }
        local.add(T::from(-rho));
        // Apply U to column totals and to each wave separately. Combine
        // both contributions before rounding, including all product errors.
        let between = T::from(rho);
        let mut common = vec![Sum::new(); self.width];
        if !between.is_zero() {
            let mut columns = vec![Sum::new(); self.width];
            for p in &self.patterns {
                for (&k, &x) in p.levels.iter().cycle().zip(&w[p.rows.clone()]) {
                    columns[k].add(x);
                }
            }
            for (j, column) in columns.iter().enumerate() {
                if column.0.is_empty() {
                    continue;
                }
                for (i, sum) in common.iter_mut().enumerate() {
                    if let Some(u) = coefficient(i, j) {
                        for &x in &column.0 {
                            for v in x.split(u) {
                                sum.product(between, v);
                            }
                        }
                    }
                }
            }
        }
        let mut out = Vec::with_capacity(w.len());
        let mut here = Sum::new();
        let mut sum = Sum::new();
        for p in &self.patterns {
            for row in w[p.rows.clone()].chunks_exact(p.levels.len()) {
                for &i in &p.levels {
                    let terms = p
                        .levels
                        .iter()
                        .zip(row)
                        .filter_map(|(&j, &x)| Some((coefficient(i, j)?, x)));
                    if let Some(v) = T::compact(terms.clone(), &local, &common[i]) {
                        out.push(v.scaled());
                        continue;
                    }
                    here.0.clear();
                    for (u, x) in terms {
                        here.product(u, x);
                    }
                    sum.0.clone_from(&common[i].0);
                    for &x in &here.0 {
                        for &v in &local.0 {
                            sum.product(v, x);
                        }
                    }
                    out.push(sum.value().scaled());
                }
            }
        }
        out
    }
}

fn eliminate<T: Scalar>(
    width: usize,
    patterns: &[Pattern],
    th: &[f64],
    units: &[i64],
    s: Option<usize>,
    t: Option<usize>,
    product: bool,
) -> Option<(Dual<T>, Vec<Pivot<T>>)> {
    let rate = th.len() - 1;
    let at = |k: usize| Dual {
        v: T::shifted(th[k], -units[k]),
        a: T::from(f64::from(u8::from(s == Some(k)))),
        b: T::from(f64::from(u8::from(t == Some(k)))),
        ab: T::from(0.0),
    };
    let rho = at(rate);
    let r = th[rate];
    let zero = Dual::constant(0.0);
    // Seed a single direction S_st for its trace. For a trace product use
    // S + x S_s + y S_t, whose log determinant has cross derivative -tr(S^-1 S_s S^-1 S_t).
    let entry = |mut x: Dual<T>| {
        if t.is_some() && !product {
            x.a = x.ab;
        }
        x.ab = T::from(0.0);
        x
    };
    let u = |i, j| at(index(i, j));
    let difference = Dual::constant(1.0) - rho;
    let a = |i, j| entry(u(i, j).product(difference));
    let normalized = |i, j, h| {
        let x = u(i, j);
        quotient(entry(x.product(h)), entry(h), x.v)
    };
    let between = |i, j| entry(u(i, j).product(rho));
    let mut c: Square<T> = (0..width)
        .map(|i| (0..width).map(|j| between(i, j)).collect())
        .collect();
    // Let q_i count earlier waves of i and b(q) = 1 + (q-1) rho.
    // F[i,:] = b(q_i) C[i,:] - rho A[i,:] starts at zero except for
    // the separately seeded U,rho cross direction.
    let b = |q: f64| {
        entry(rho).chain(
            T::from(r.mul_add(q - 1.0, 1.0)),
            T::from(q - 1.0),
            T::from(0.0),
        )
    };
    let mut counts = vec![0.0; width];
    let mut residual = (patterns.len() > 1).then(|| {
        let mut e = vec![vec![zero; width]; width];
        if t.is_some() {
            for (i, row) in e.iter_mut().enumerate() {
                for (j, x) in row.iter_mut().enumerate() {
                    let h = u(i, j);
                    *x = c[i][j] - entry(h).product(entry(rho));
                }
            }
        }
        e
    });
    let mut log = zero;
    // For an off-wave direction K, track changes to C separately from its
    // initial derivative K. The second axis differentiates the trace for U.
    let weak = weak_waves(patterns, r);
    let off = s == Some(rate) && t != s && weak;
    let mut delta = if off {
        vec![vec![zero; width]; width]
    } else {
        Vec::new()
    };
    let mut slope = zero;
    let mut factors = Vec::new();
    for (r, p) in patterns.iter().enumerate() {
        let levels = &p.levels;
        let count = (p.rows.len() / levels.len()) as f64;
        let m = Dual::constant(count);
        let mut contrast: Square<T> = levels
            .iter()
            .map(|&i| {
                levels
                    .iter()
                    .map(|&j| normalized(i, j, difference))
                    .collect()
            })
            .collect();
        let common = rho.chain(
            T::from(th[rate].mul_add(count - 1.0, 1.0)),
            T::from(count - 1.0),
            T::from(0.0),
        );
        let mut mean: Square<T> = levels
            .iter()
            .map(|&i| {
                levels
                    .iter()
                    .map(|&j| {
                        if r == 0 {
                            normalized(i, j, common)
                        } else if let Some(e) = &residual {
                            // Use the row with more previous observations for both triangles.
                            let (i, j) = if counts[i] < counts[j] {
                                (j, i)
                            } else {
                                (i, j)
                            };
                            let q = counts[i];
                            (a(i, j).product(b(q + count)) + m.product(e[i][j]))
                                .product(reciprocal(b(q)))
                        } else {
                            a(i, j) + m.product(c[i][j])
                        }
                    })
                    .collect()
            })
            .collect();
        if count > 1.0 {
            log = log
                + Dual::constant(count - 1.0).product(invert(&mut contrast, entry(difference))?);
        }
        let factor = if r == 0 {
            entry(common)
        } else {
            Dual::constant(1.0)
        };
        log = log + invert(&mut mean, factor)?;
        let mut gain = Vec::new();
        if r + 1 < patterns.len() || s.is_none() || off {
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
                                .fold(zero, |v, (&k, x)| v + source[k].product(*x));
                            if selected.is_some() {
                                let q = counts[i];
                                let base = if i == j { entry(rho) } else { zero };
                                (base + g).product(reciprocal(b(q + count)))
                            } else {
                                g
                            }
                        })
                        .collect::<Vec<_>>(),
                );
            }
        }
        if off {
            // P_x = (m-1) K + m delta_x. Combine the two K terms using
            // P^-1 - A^-1 = -m A^-1 G[S,:] before any subtraction.
            for (i, &a) in levels.iter().enumerate() {
                for (j, &b) in levels.iter().enumerate() {
                    let mut part = mean[i][j].product(delta[a][b]);
                    if count > 1.0 {
                        let k = between(a, b).a;
                        if k.scaled().0 != 0.0 {
                            let d = levels
                                .iter()
                                .enumerate()
                                .fold(zero, |v, (l, &u)| v + contrast[i][l].product(gain[u][j]));
                            part = part
                                - d.product(Dual {
                                    a: T::from(count - 1.0) * k,
                                    ..zero
                                });
                        }
                    }
                    slope = slope + m.product(part);
                }
            }
        }
        if r + 1 < patterns.len() {
            // Near one, use A + m C directly. For weak waves, retaining F
            // avoids cancelling first-order terms in later gains.
            if th[rate] >= 0.0 && !weak {
                residual = None;
            }
            if let Some(e) = &mut residual {
                // On S, F' = F - m F[:,S] G'. Elsewhere subtract
                // b(q) times the ordinary Schur correction.
                for (i, row) in e.iter_mut().enumerate() {
                    let selected = levels.contains(&i);
                    let factor = if selected { m } else { m.product(b(counts[i])) };
                    let source = if selected { &*row } else { &c[i] };
                    let terms: Vec<_> = levels.iter().map(|&k| factor.product(source[k])).collect();
                    for (x, g) in row.iter_mut().zip(&gain) {
                        for (&term, &y) in terms.iter().zip(g) {
                            *x = *x - term.product(y);
                        }
                    }
                    if selected {
                        counts[i] += count;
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
                        if off {
                            let change = m.product(c[i][k]).product(g);
                            delta[i][j].a = delta[i][j].a - change.a;
                            delta[i][j].ab = delta[i][j].ab - change.ab;
                            delta[j][i] = delta[i][j];
                        }
                        value = if selected {
                            value + a(i, k).product(g)
                        } else {
                            value - m.product(c[i][k]).product(g)
                        };
                    }
                    next[i][j] = value;
                    next[j][i] = value;
                }
            }
            c = next;
        }
        if s.is_none() {
            if mean
                .iter()
                .chain(&contrast)
                .chain(&gain)
                .flatten()
                .any(|x| !x.v.scaled().0.is_finite())
            {
                return None;
            }
            let values = |m: Square<T>| {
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
    use crate::mixed::{
        Depth, Model, What, cholesky_inverse, long::Long, mat_vec, product, trace_product,
    };
    use statscraft_syntax::CovType;

    fn model(kind: CovType, waves: usize) -> Model {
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
                Block::new(kind, waves, vec![], 0, waves),
                Block::new(kind, 3 * waves, vec![], 2, waves),
                Block::new(CovType::Id, 1, vec![], 9, 1),
            ],
            residuals: 2,
            residual_group: group.clone(),
            nz: vec![(0..n).map(|i| vec![(0, (i % 7) as f64 / 4.0)]).collect()],
            subject: vec![vec![0; n]],
            random_category: vec![None],
            has_long_subject: group.iter().filter(|&&g| g == 1).count()
                > crate::mixed::LARGEST_GROUP,
            repeated: Some((group, levels)),
            coords: vec![],
            spatial_lines: Default::default(),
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

    fn scaled(w: &[f64]) -> Vec<Scaled> {
        w.iter().copied().map(Scaled::new).collect()
    }

    fn series(th: &[f64], weights: Vec<f64>, levels: Vec<usize>) -> Long {
        let m = 2048;
        let mut data = model(CovType::UnCs, m);
        let width = 1 + levels.iter().max().unwrap() / m;
        data.blocks[0] = Block::new(CovType::UnCs, width * m, vec![], 0, m);
        data.residual_group.fill(0);
        data.repeated = Some((vec![0; levels.len()], levels));
        data.g = weights;
        Long::new(&data, th, &(0..data.g.len()).collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn observed_sweep_distinguishes_proportional_rows_from_adjacent_pivots() {
        let n = 1001;
        let block = Block::new(CovType::UnCs, 2 * n, vec![], 0, n);
        let levels: Vec<_> = (0..2 * n).collect();
        for (x, y) in [(7.0, 7.0), (7.0, -3.0), (-3.0, 7.0), (9.0, 17.0)] {
            for (i, j) in [(0, 0), (-400, 400), (430, -360)] {
                let a = scale(x * x, 2 * i);
                let b = scale(x * y, i + j);
                let d = scale(y * y, 2 * j);
                for rho in [0.0, 0.05, 0.5, -0.0007] {
                    let factor = |v| Factor::new(&block, &[a, b, v, rho], &levels, &levels);
                    assert!(factor(d).is_none(), "{a} {b} {d} {rho}");
                    assert!(factor(d.next_down()).is_none());
                    let (_, f) = factor(d.next_up()).expect("positive neighboring pivot");
                    let gap = d.next_up() - d;
                    let waves = (n - 1) as f64;
                    let log = waves * (-rho).ln_1p() + (waves * rho).ln_1p();
                    relative(f.logdet, n as f64 * (a.ln() + gap.ln()) + 2.0 * log);
                    relative(f.trace(2, None, false), n as f64 / gap);
                    relative(
                        f.trace(0, Some(2), true),
                        n as f64 * (b / (a * gap)).powi(2),
                    );
                }
            }
        }
    }

    #[test]
    fn proportional_pair_remains_singular_after_sweeping_another_outcome() {
        let n = 1001;
        let block = Block::new(CovType::UnCs, 3 * n, vec![], 0, n);
        let levels: Vec<_> = (0..3 * n).collect();
        let valid = |d| {
            let th = [3.0, 3.0, 9.0, 5.0, 15.0, d, 0.3];
            Factor::new(&block, &th, &levels, &levels).is_some()
        };
        assert!(!valid(25.0));
        assert!(!valid(25.0_f64.next_down()));
        assert!(valid(25.0_f64.next_up()));
    }

    #[test]
    fn weighted_product_keeps_cancellations_across_the_exponent_range() {
        let n = 2048;
        let rho = scale(1.0, -100);
        for root in [1.0, 4.0, 0.5] {
            let mut weights = vec![root * root; n];
            if root < 1.0 {
                weights[3..5].fill(scale(1.0, -200));
            }
            let b = series(&[1.0, rho], weights, (0..n).collect());
            let mut w = vec![0.0; n];
            w[..5].copy_from_slice(&[
                -scale(root, -600),
                scale(root, -500),
                scale(root, -700),
                scale(root, 1000),
                -scale(root, 1000),
            ]);
            for what in [What::Value, What::D1(0)] {
                relative(b.times(what, &w)[0], scale(1.0, -800) / root);
            }
            w[1] = scale(root, -534);
            w[2] = -scale(root, -535);
            w[5] = w[2];
            w[6] = scale(root, -700);
            for what in [What::D1(1), What::D2(0, 1)] {
                relative(b.times(what, &w)[0], scale(1.0, -700) / root);
            }
        }
    }

    #[test]
    fn weighted_inverse_keeps_cancellations_across_the_exponent_range() {
        let n = 2048;
        for (root, sign) in [(1.0, 1.0), (0.25, -1.0)] {
            let rho = scale(sign, -100);
            let mut weights = vec![root * root; n];
            if root < 1.0 {
                weights[3..5].fill(scale(1.0, 200));
            }
            let b = series(&[1.0, rho], weights, (0..n).collect());
            let mut w = vec![0.0; n];
            w[..5].copy_from_slice(&[
                scale(1.0, -600),
                scale(sign, -500),
                scale(1.0, -700),
                scale(1.0, 1000),
                -scale(1.0, 1000),
            ]);
            w[5] = (n - 2) as f64 * w[0];
            let expected = -rho * w[2] / ((1.0 - rho) * (1.0 + (n - 1) as f64 * rho));
            relative(b.solve(&w)[0], root * root * expected);
        }
    }

    #[test]
    fn inverse_keeps_the_remainder_after_combining_contrast_and_mean() {
        let n = 2048;
        let b = series(&[1.0, 0.5], vec![1.0; n], (0..n).collect());
        for (middle, power, target) in [(2048.0, -60, 0), (1.0 / 2048.0, -100, 1)] {
            let mut w = vec![0.0; n];
            w[..3].copy_from_slice(&[1.0, middle, scale(1.0, power)]);
            relative(b.solve(&w)[target], -2.0 * w[2] / 2049.0);
        }
    }

    #[test]
    fn inverse_keeps_the_remainder_after_back_substitution() {
        let n = 2048;
        // A single shared wave splits the first outcome into two patterns.
        // The extra outcome is independent, so the first still has the scalar inverse.
        let levels: Vec<_> = (0..=n).rev().collect();
        let b = series(&[1.0, 0.0, 1.0, 0.5], vec![1.0; n + 1], levels);
        let mut w = vec![0.0; n + 1];
        w[n] = 1.0;
        w[n - 1] = 2048.0;
        w[n - 2] = scale(1.0, -60);
        relative(b.solve(&w)[n], -2.0 * w[n - 2] / 2049.0);
    }

    #[test]
    fn inverse_keeps_the_remainder_after_removing_a_pattern_offset() {
        let n = 2048;
        for rho in [scale(1.0, -12), -scale(1.0, -12), 1.0_f64.next_down()] {
            let b = series(&[1.0, 0.0, 1.0, rho], vec![1.0; n + 1], (0..=n).collect());
            let mut w = vec![rho; n + 1];
            w[0] = 1.0;
            w[n - 2] = 2.0 * rho;
            w[n - 1] = scale(1.0, -80);
            w[n] = 0.0;
            let expected = -rho * w[n - 1] / ((1.0 - rho) * rho.mul_add((n - 1) as f64, 1.0));
            relative(b.solve(&w)[1], expected);
        }
    }

    #[test]
    fn constant_design_columns_stay_on_the_ordinary_solve() {
        let n = 2048;
        let levels: Vec<_> = (0..n + 3).collect();
        let block = Block::new(CovType::UnCs, 2 * n, vec![], 0, n);
        for rho in [0.0, -0.0004, 0.5, 1.0_f64.next_down()] {
            let (order, f) = Factor::new(&block, &[1.0, 0.3, 1.3, rho], &levels, &levels).unwrap();
            let Pivots::Fast(p) = &f.pivots else {
                panic!("ordinary pivots expected");
            };
            for (a, b) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.1, 0.1)] {
                let w: Vec<_> = order.iter().map(|&i| if i < n { a } else { b }).collect();
                let (y, refine) = f.solve_normalized(f.normalize(&scaled(&w)), p);
                assert!(!refine && y.iter().all(|v| v.0.is_finite()));
            }
        }
    }

    #[test]
    fn indicator_columns_keep_exact_anchor_zeros_on_overlapping_patterns() {
        let n = 1001;
        let levels: Vec<_> = (0..n)
            .flat_map(|i| {
                (0..3)
                    .filter(move |&j| (i + j) % 4 != 0)
                    .map(move |j| j * n + i)
            })
            .collect();
        let cases: Vec<_> = (0..levels.len()).collect();
        let block = Block::new(CovType::UnCs, 3 * n, vec![], 0, n);
        let th = [1.0, 0.3, 1.3, 0.4, 0.1, 1.2, 0.5];
        let (order, f) = Factor::new(&block, &th, &cases, &levels).unwrap();
        let Pivots::Fast(p) = &f.pivots else {
            panic!("ordinary pivots expected");
        };
        for outcome in 0..3 {
            let w: Vec<_> = order
                .iter()
                .map(|&i| f64::from(levels[i] / n == outcome))
                .collect();
            let (y, refine) = f.solve_normalized(f.normalize(&scaled(&w)), p);
            assert!(!refine && y.iter().all(|v| v.0.is_finite()));
        }
    }

    #[test]
    fn inverse_keeps_small_weighted_wave_remainders() {
        let n = 2048;
        let levels: Vec<_> = (0..n).map(|k| (k * 17) % n).collect();
        for rho in [0.3, scale(1.0, -12), -scale(1.0, -12)] {
            let mut weights = vec![1.0; n];
            weights[0] = 4.0;
            weights[1] = 0.25;
            let b = series(&[1.0, rho], weights, levels.clone());
            // Before the small perturbation the unweighted sum is 1 + (n-1) rho.
            let mut w = vec![rho; n];
            w[..4].copy_from_slice(&[rho / 2.0, 2.0, 2.0 * rho, -scale(1.0, -80)]);
            let expected = -rho * w[3] / ((1.0 - rho) * rho.mul_add((n - 1) as f64, 1.0));
            let y = b.solve(&w);
            relative(y[0], 2.0 * expected);
            relative(y[n - 1], expected);
        }
    }

    #[test]
    fn outcome_products_keep_cancelled_terms_and_product_errors() {
        let n = 1024;
        let levels: Vec<_> = (0..3)
            .flat_map(|i| (0..n).map(move |j| 2048 * i + j))
            .collect();
        let big = scale(1.0, 60);
        for (c, x, expected) in [
            (0.5, [big, 2.0, -2.0 * big], 1.0),
            (0.25, [1.0, 1.0 / big, -4.0], 0.25 / big),
            (0.1, [-1.0, 10.0, 0.0], 0.1_f64.mul_add(10.0, -1.0)),
        ] {
            for (rho, sign, root) in [
                (0.0, 1.0, 1.0),
                (-scale(1.0, -100), -1.0, 2.0),
                (0.25, 1.0, 0.5),
            ] {
                for order in [[0, 1, 2], [2, 0, 1], [1, 2, 0]] {
                    let mut w = vec![0.0; levels.len()];
                    let mut weights = vec![1.0; levels.len()];
                    for (&i, v) in order.iter().zip(x) {
                        weights[i * n] = root * root;
                        w[i * n] = sign * root * v;
                    }
                    let b = series(&[1.0, c, 1.0, c, c, 1.0, rho], weights, levels.clone());
                    let k = order[0] * n;
                    let y = b.times(What::Value, &w);
                    relative(y[k], sign * expected / root);
                    if rho != 0.0 {
                        relative(y[k + 1], sign * rho * expected);
                    }
                    relative(b.times(What::D1(6), &w)[k + 1], sign * expected);
                }
            }
        }
    }

    #[test]
    fn products_keep_remainders_below_a_second_cancellation() {
        let n = 512;
        let levels: Vec<_> = (0..5)
            .flat_map(|i| (0..n).map(move |j| 2048 * i + j))
            .collect();
        let mut th = vec![0.5; 16];
        for i in 0..5 {
            th[index(i, i)] = 1.0;
        }
        let small = scale(1.0, -60);
        for tiny in [scale(1.0, -120), -scale(1.0, -1000)] {
            let mut w = vec![0.0; levels.len()];
            for (i, x) in [1.0, small, tiny, -small, -2.0].into_iter().enumerate() {
                w[i * n] = x;
            }
            let b = series(&th, vec![1.0; levels.len()], levels.clone());
            let y = b.times(What::Value, &w);
            relative(y[0], tiny / 2.0);
            relative(y[1], tiny / 4.0);
            relative(b.times(What::D1(15), &w)[1], tiny / 2.0);
        }
    }

    #[test]
    fn inverse_outcome_dots_keep_the_small_impulse() {
        let n = 1024;
        let levels: Vec<_> = (0..3)
            .flat_map(|i| (0..n).map(move |j| 2048 * i + j))
            .collect();
        let big = scale(1.0, 60);
        // The first inverse row is [3, -1, -1].
        for rho in [
            0.0,
            scale(1.0, -100),
            -scale(1.0, -100),
            0.25,
            -0.0005,
            1.0_f64.next_down(),
        ] {
            let mut weights = vec![1.0; levels.len()];
            weights[0] = 4.0;
            let b = series(
                &[1.0, 1.0, 2.0, 1.0, 1.0, 2.0, rho],
                weights,
                levels.clone(),
            );
            for (x, middle) in [(big, 1.0), (big, -1.0), (1.0_f64.next_up(), 0.0)] {
                let mut w = vec![0.0; levels.len()];
                w[0] = x / 2.0;
                w[n] = middle;
                w[2 * n] = 3.0 * x;
                let expected = 3.0_f64.mul_add(x, -w[2 * n]) - middle;
                let y = b.solve(&w);
                let tail = -rho / ((1.0 - rho) * rho.mul_add((n - 1) as f64, 1.0));
                relative(y[0], 2.0 * expected * (1.0 / (1.0 - rho) + tail));
                if rho != 0.0 {
                    relative(y[1], tail * expected);
                }
            }
        }
    }

    #[test]
    fn inverse_cancellation_survives_sweeping_the_target_last() {
        let n = 11;
        let levels: Vec<_> = (0..3)
            .flat_map(|i| (0..n).map(move |j| 2048 * i + j))
            .collect();
        let mut w = vec![0.0; levels.len()];
        w[0] = 1.0;
        w[2 * n] = scale(1.0, 500);
        w[n] = 3.0 * w[2 * n];
        for rho in [0.0, 0.25, 1.0_f64.next_down()] {
            let b = series(
                &[2.0, 1.0, 2.0, 1.0, 1.0, 1.0, rho],
                vec![1.0; levels.len()],
                levels.clone(),
            );
            let y = b.solve(&w);
            let tail = rho / ((1.0 - rho) * rho.mul_add((n - 1) as f64, 1.0));
            relative(y[2 * n], tail - 1.0 / (1.0 - rho));
            if rho != 0.0 {
                relative(y[2 * n + 1], tail);
            }
        }
    }

    #[test]
    fn incomplete_pattern_retains_cancellation_in_the_solved_means() {
        let n = 1001;
        let mut levels: Vec<_> = (0..3)
            .flat_map(|i| (0..n).map(move |j| 2048 * i + j))
            .collect();
        // A later wave of outcome two only changes that outcome's inverse row.
        levels.push(2048 + n);
        let mut w = vec![0.0; levels.len()];
        w[0] = scale(1.0, 60);
        w[n] = 1.0;
        w[2 * n] = 3.0 * w[0];
        for rho in [0.25, -0.0005, 1.0_f64.next_down()] {
            let b = series(
                &[1.0, 1.0, 2.0, 1.0, 1.0, 2.0, rho],
                vec![1.0; levels.len()],
                levels.clone(),
            );
            let y = b.solve(&w);
            let tail = rho / ((1.0 - rho) * rho.mul_add((n - 1) as f64, 1.0));
            relative(y[0], tail - 1.0 / (1.0 - rho));
            relative(y[1], tail);
        }
    }

    #[test]
    fn disjoint_patterns_keep_forward_and_backward_dots() {
        let n = 1024;
        let levels: Vec<_> = (0..6)
            .flat_map(|i| (0..n).map(move |j| 2048 * i + j + (i / 3) * n))
            .collect();
        let big = scale(1.0, 60);
        for rho in [scale(1.0, -100), -scale(1.0, -100), 0.25, -0.0005] {
            for (source, target) in [(0, 3), (3, 0)] {
                let mut th = vec![0.0; 22];
                th[21] = rho;
                for i in 0..6 {
                    th[index(i, i)] = 1.0;
                }
                let mut w = vec![0.0; levels.len()];
                for (j, x) in [big, 2.0, -big].into_iter().enumerate() {
                    th[index(source + j, target)] = 0.25;
                    w[(source + j) * n] = x;
                }
                let b = series(&th, vec![1.0; levels.len()], levels.clone());
                let common = 1.0 + (n - 1) as f64 * rho;
                let cross = n as f64 * rho * 0.25;
                relative(
                    b.solve(&w)[target * n],
                    -0.5 * rho / (common * common - 3.0 * cross * cross),
                );
            }
        }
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
    fn variance_traces_keep_a_squared_weak_cross_entry() {
        let n = 1001;
        let u = scale(1.0, -400);
        for m in [n, n + 17] {
            let levels: Vec<_> = (0..m).chain(2048..2048 + n).collect();
            for rho in [0.0, 0.25, -0.0005] {
                for c in [scale(1.0, -1000), -scale(1.0, -1000)] {
                    let b = series(&[u, c, u, rho], vec![1.0; m + n], levels.clone());
                    // The conditional variance of the shorter series is u - c^2/u.
                    let cross = c / u / u;
                    relative(b.trace(What::D1(1)), -2.0 * n as f64 * cross);
                    for (s, t) in [(0, 2), (2, 0)] {
                        relative(b.trace2(What::D1(s), What::D1(t)), n as f64 * cross * cross);
                    }
                }
            }
        }
    }

    #[test]
    fn inverse_keeps_chains_of_normal_cross_entries() {
        let n = 671;
        for width in [3, 4, 5] {
            let last = width - 1;
            let mut th = vec![0.0; index(last, last) + 2];
            for i in 0..width {
                th[index(i, i)] = scale(1.0, if i == 0 || i == last { -1000 } else { 1000 });
                if i > 0 {
                    let shift = if i == 1 || i == last { 0 } else { 1000 };
                    th[index(i - 1, i)] = scale(1.0, shift - 1200 / last as i32);
                }
            }
            for m in [n, n + 13] {
                let levels: Vec<_> = (0..width)
                    .flat_map(|i| {
                        let count = if i == 0 || i == last { n } else { m };
                        (0..count).map(move |k| i * 2048 + k)
                    })
                    .collect();
                for rho in [0.0, 0.25, -0.001] {
                    *th.last_mut().unwrap() = rho;
                    for sign in [1.0, -1.0] {
                        th[1] = th[1].abs() * sign;
                        let b = series(&th, vec![1.0; levels.len()], levels.clone());
                        // Conditioning on the full interior leaves the same endpoint
                        // precision on n waves. Its cofactor uses every link once.
                        let cross = scale(sign * (-1.0_f64).powi(last as i32), -700);
                        let tail = -rho / ((1.0 - rho) * (1.0 + (n - 1) as f64 * rho));
                        let end = levels.len() - n;
                        let precision = scale(cross, 500);
                        let a = What::D1(0);
                        let d = What::D1(index(last, last));
                        relative(b.trace2(a, d), n as f64 * precision * precision);
                        relative(b.trace2(d, a), n as f64 * precision * precision);
                        relative(
                            b.trace(What::D1(index(last, 0))),
                            2.0 * n as f64 * precision,
                        );
                        for (i, j) in [(0, end), (end, 0)] {
                            let mut w = vec![0.0; levels.len()];
                            w[i] = scale(1.0, -500);
                            let y = b.solve(&w);
                            relative(y[j], cross * (1.0 / (1.0 - rho) + tail));
                            if rho != 0.0 {
                                relative(y[j + 1], cross * tail);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn weak_wave_links_survive_cancellation_on_nonnested_grids() {
        let u = scale(1.0, -1000);
        let h = scale(1.0, -600);
        let levels: Vec<_> = [[0, 1, 2, 4, 6].as_slice(), &[0, 1, 3, 5], &[2, 3, 4, 5, 6]]
            .into_iter()
            .enumerate()
            .flat_map(|(i, waves)| waves.iter().map(move |&j| i * 2048 + j))
            .collect();
        for rho in [1e-20, -1e-20, 1e-28] {
            let b = series(
                &[u, h, 1.0 / u, 0.0, -h, u, rho],
                vec![1.0; levels.len()],
                levels.clone(),
            );
            // A dense inverse gives these leading terms. Further powers of rho
            // are below one rounding unit at both destinations.
            let mut w = vec![0.0; levels.len()];
            w[5] = scale(1.0, 500);
            relative(b.solve(&w)[10], scale(-3.0, -100) * rho * rho);
            w[5] = 0.0;
            w[2] = scale(1.0, -500);
            relative(b.solve(&w)[9], scale(4.0, -700) * rho * rho * rho);
        }
        // Unequal mantissas also require the low parts of the residual products.
        // Reference values use a 950-digit inverse of the 14 observed rows.
        for rho in [1e-20, -1e-20, 1e-50] {
            let b = series(
                &[1.3 * u, 0.35 * h, 1.5 / u, 0.0, -0.725 * h, 1.7 * u, rho],
                vec![1.0; levels.len()],
                levels.clone(),
            );
            let mut w = vec![0.0; levels.len()];
            w[5] = scale(1.0, 500);
            relative(b.solve(&w)[10], -6.72851948570863e-31 * rho * rho);
            relative(
                b.trace2(What::D1(0), What::D1(5)),
                3.630502610944482e-122 * rho * rho,
            );
        }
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
                    for (&i, x) in order.iter().zip(f.solve(&scaled(&v))) {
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
            relative(
                f.solve(&[Scaled::new(1.0); 4])[0].value(0),
                1.0 / (u * (1.0 + c)),
            );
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
                for (&i, x) in order.iter().zip(f.solve(&scaled(&rhs))) {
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
        check_dense(CovType::UnCs);
    }

    #[test]
    fn un_ar1_incomplete_weighted_blocks_match_dense_cholesky() {
        check_dense(CovType::UnAr1);
    }

    #[test]
    fn un_ar1_extreme_weights_preserve_products_and_solves() {
        let n = 1001;
        let mut data = model(CovType::UnAr1, n);
        data.residual_group.fill(0);
        data.blocks[0] = Block::new(CovType::UnAr1, 2 * n, vec![], 0, n);
        data.repeated = Some((vec![0; 2 * n], (0..2 * n).collect()));
        let (large, small) = (2f64.powi(1000), 2f64.powi(-1000));
        data.g = (0..2 * n)
            .map(|i| if i < n { large } else { small })
            .collect();
        let cases: Vec<_> = (0..2 * n).rev().collect();
        let mut v = vec![0.0; 2 * n];
        v[0] = f64::from_bits(1);
        v[n] = 1e308;
        let identity = Long::new(&data, &[large, 0.0, small, 0.0], &cases).unwrap();
        assert_eq!(identity.solve(&v), v);
        assert_eq!(identity.times(What::Value, &v), v);
        let ar = Long::new(&data, &[large, 0.25, small, -0.5], &cases).unwrap();
        v.fill(0.0);
        v[n] = 1.0;
        let y = ar.times(What::Value, &v);
        relative(y[1], -0.125);
        relative(y[n + 2], 0.25);
        let x = ar.solve(&v);
        relative(x[1], -0.125 / (0.75 * 0.9375));
        relative(x[n], 1.0 / (0.75 * 0.9375));
        relative(ar.trace(What::D1(0)), n as f64 / 0.9375 / large);
        relative(ar.trace(What::D1(2)), n as f64 / 0.9375 / small);
    }

    fn check_dense(kind: CovType) {
        let model = model(kind, 8);
        let cases: Vec<_> = model.groups[0]
            .iter()
            .copied()
            .filter(|&i| model.residual_group[i] == 1)
            .filter(|&i| kind != CovType::UnAr1 || model.repeated.as_ref().unwrap().1[i] % 8 != 3)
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
                    for (&i, x) in order.iter().zip(f.solve(&scaled(&v))) {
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
                    for (&i, x) in order.iter().zip(f.solve(&scaled(&rhs))) {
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
        close(
            f.solve(&vec![Scaled::new(1.0); 2051])[0].value(0),
            2_f64.powi(60),
            1e-12,
        );
        close(
            f.times(&vec![Scaled::new(1.0); 2051], None, None)[0].value(0),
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
                f.solve(&vec![Scaled::new(0.1); 2003])[0].value(0) * u * common,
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
        assert_eq!(f.solve(&scaled(&x))[1].value(0), x[1]);
    }

    #[test]
    fn long_grouped_blocks_and_shared_random_effect_have_the_profile_hessian() {
        check_profile(CovType::UnCs);
    }

    #[test]
    fn un_ar1_grouped_blocks_and_shared_random_effect_have_the_profile_hessian() {
        check_profile(CovType::UnAr1);
    }

    fn check_profile(kind: CovType) {
        let mut model = model(kind, 900);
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
