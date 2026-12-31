//! V of a large linked set of cases in the Woodbury form: random effects without SUBJECT, or
//! crossed ones, can tie every case to every other, and V is then too large to form.
//!
//! The RANDOM subcommands are split in two. Those with the fewest columns in the set go to the
//! low-rank part Z G Z' (q columns in all) until V without them, B, is block diagonal over sets
//! of at most `LARGEST_GROUP` cases or only residual blocks remain. With D = B, E = D^-1 Z, K = Z' D^-1 Z and
//! H = (I + G K)^-1 G (all q x q but E):
//! - V^-1 = D^-1 - E H E' and log |V| = log |D| + log |I + G K|;
//! - for V_s = B_s + Z G_s Z' (one of the two parts is 0, as every parameter belongs to one
//!   block), with M = Z'V^-1 Z = K - K H K, P_s = E' B_s E, N_s = Z'V^-1 B_s V^-1 Z =
//!   (I - H K)' P_s (I - H K) and Q_st = E' B_s D^-1 B_t E:
//!   tr(V^-1 V_s) = sum of tr(D^-1 B_s) over the blocks - tr(H P_s) + tr(M G_s), and
//!   tr(V^-1 V_s V^-1 V_t) = sum of tr(D^-1 B_s D^-1 B_t) - 2 tr(H Q_st) + tr(H P_s H P_t)
//!   + tr(G_t N_s) + tr(G_s N_t) + tr(M G_s M G_t).
//!
//! Large REPEATED blocks use their residual structure directly, including when several
//! subjects are conditioned together. Joint predictions use O(n q + q^2) storage.

use std::collections::{HashMap, HashSet};

use super::long::{Linked, Long};
use super::{
    LARGEST_GROUP, Model, What, cholesky_inverse, cross, find, mat_vec, product, trace_product,
};
use crate::matrix::{Matrix, transpose};
use statscraft_syntax::CovType;

/// One block of B: its cases (places in the set), the inverse of B there, the low-rank columns
/// its rows touch, Z on those columns and D^-1 Z.
struct Part {
    at: Vec<usize>,
    inv: Solver,
    cols: Vec<usize>,
    // Conditioning gives E separate columns but leaves the RANDOM design unchanged.
    z_cols: Option<Vec<usize>>,
    z: Matrix,
    e: Matrix,
}

/// B^-1 of one block: formed, or the residual structure of a long REPEATED subject.
enum Solver {
    Dense(Matrix),
    Long(Box<Long>),
    Linked(Box<Linked>),
}

impl Solver {
    fn solve(&self, v: &[f64]) -> Vec<f64> {
        match self {
            Solver::Dense(inv) => mat_vec(inv, v),
            Solver::Long(long) => long.solve(v),
            Solver::Linked(linked) => linked.solve(v),
        }
    }

    fn times(&self, what: What, v: &[f64]) -> Vec<f64> {
        match self {
            Solver::Long(long) => long.times(what, v),
            Solver::Linked(linked) => linked.times(what, v),
            Solver::Dense(_) => unreachable!("a formed block has its derivative"),
        }
    }
}

/// V of one set of cases in the Woodbury form.
pub(super) struct LowRank {
    /// The RANDOM subcommands in the low-rank part.
    low: Vec<bool>,
    parts: Vec<Part>,
    /// Cases in the set.
    m: usize,
    q: usize,
    /// For each subject of a low-rank RANDOM: the RANDOM and its columns (place among the q,
    /// column of its block).
    units: Vec<(usize, Vec<(usize, usize)>)>,
    h: Matrix,
    /// Z'V^-1 Z.
    zvz: Matrix,
    /// I - H K, extended so that E ihk = V^-1 Z after conditioning.
    ihk: Matrix,
    pub(super) spatial: Option<Box<Spatial>>,
    pub(super) logdet: f64,
}

/// In groups with long spatial blocks, keep the design and centered response
/// in the same innovation basis as Z, the inverse and the derivatives.
pub(super) struct Spatial {
    pub(super) x: Matrix,
    pub(super) y: Vec<f64>,
    columns: HashMap<(usize, usize, usize), usize>,
    hex: std::cell::OnceCell<Matrix>,
}

/// A derivative of V in that form: B's blocks (None where B does not depend on the parameter,
/// with P = E' B_s E beside them; a long subject's block is not formed, None inside) and the
/// nonzero entries of G's.
pub(super) struct Derivative {
    what: What,
    b: Option<Vec<Option<Matrix>>>,
    p: Option<Matrix>,
    g: Vec<(usize, usize, f64)>,
}

/// Adds a matrix over some of the q columns into a q x q one.
fn scatter(into: &mut Matrix, cols: &[usize], local: &Matrix) {
    for (l1, row) in local.iter().enumerate() {
        for (l2, v) in row.iter().enumerate() {
            into[cols[l1]][cols[l2]] += v;
        }
    }
}

/// Each column of `m` (a row per case) through `f`.
fn columns(m: &Matrix, f: impl Fn(&[f64]) -> Vec<f64>) -> Matrix {
    let p = m.first().map_or(0, Vec::len);
    let mut out = vec![vec![0.0; p]; m.len()];
    for j in 0..p {
        let col: Vec<f64> = m.iter().map(|row| row[j]).collect();
        for (row, x) in out.iter_mut().zip(f(&col)) {
            row[j] = x;
        }
    }
    out
}

/// The inverse of a square matrix and the log of its determinant, by Gauss-Jordan elimination
/// with partial pivoting; None when it is singular or its determinant is not positive. The log
/// is summed pivot by pivot, as the determinant of a few thousand columns overflows.
fn inverse_logdet(a: &Matrix) -> Option<(Matrix, f64)> {
    let n = a.len();
    let mut m = a.clone();
    let mut inv: Matrix = (0..n)
        .map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect())
        .collect();
    let scale = a
        .iter()
        .flatten()
        .fold(0.0_f64, |s, v| s.max(v.abs()))
        .max(f64::MIN_POSITIVE);
    let mut log = 0.0;
    let mut negative = false;
    for col in 0..n {
        let pivot = (col..n).max_by(|&x, &y| m[x][col].abs().total_cmp(&m[y][col].abs()))?;
        let p = m[pivot][col];
        if p.is_nan() || p.abs() <= 1e-13 * scale {
            return None;
        }
        if pivot != col {
            m.swap(pivot, col);
            inv.swap(pivot, col);
            negative = !negative;
        }
        log += p.abs().ln();
        if p < 0.0 {
            negative = !negative;
        }
        for j in 0..n {
            m[col][j] /= p;
            inv[col][j] /= p;
        }
        for i in (0..n).filter(|&i| i != col) {
            let f = m[i][col];
            if f != 0.0 {
                for j in 0..n {
                    m[i][j] -= f * m[col][j];
                    inv[i][j] -= f * inv[col][j];
                }
            }
        }
    }
    (!negative && log.is_finite()).then_some((inv, log))
}

impl Model {
    pub(super) fn prefer_structured(&self, first: usize, rows: usize) -> bool {
        if !self.has_long_subject {
            return false;
        }
        let block = self.residual_block(first);
        // The ARMA11 factor adds five words per observation to the order, gaps
        // and weights. Allow the same 32 words per row as in the other sweeps.
        if block.covtype == CovType::Arma11 {
            return rows > 32;
        }
        let n = rows as f64;
        let k = block.count as f64;
        // Group width bounds the active AR state and sizes the CS sweep. Across
        // distinct wave patterns the sum of their widths is at most n.
        let w = (block.dim / block.second) as f64;
        let words = match block.covtype {
            // Steps with scaled gains, active U and its indices, one parameter copy.
            CovType::UnAr1 => n * (32.0 + 2.0 * w) + 3.0 * w * w + k,
            // Two square pivots and a gain per pattern, two copies of theta and units.
            CovType::UnCs => n * (32.0 + 9.0 * w) + 3.0 * k,
            _ => return false,
        };
        // Compare retained storage with one inverse, and k² differentiated
        // sweeps (allowing for scaled dual products) with k dense products.
        words < n * n && 32.0 * k * w * w < n * n
    }

    /// Which RANDOM subcommands go to the low-rank part of a set of cases, and the blocks of B
    /// (places in `cases`): the subcommands with the fewest columns in the set first, until no
    /// block is larger than `LARGEST_GROUP` or every one is low rank (then only REPEATED can
    /// leave a block that large).
    pub(super) fn split(&self, cases: &[usize]) -> (Vec<bool>, Vec<Vec<usize>>) {
        let mut order: Vec<(usize, usize)> = self
            .nz
            .iter()
            .enumerate()
            .map(|(k, nz)| {
                let mut seen = HashSet::new();
                for &i in cases {
                    for &(col, _) in &nz[i] {
                        seen.insert((self.subject[k][i], col));
                    }
                }
                (seen.len(), k)
            })
            .collect();
        order.sort_unstable();
        let mut low = vec![false; self.nz.len()];
        let mut next = order.into_iter();
        loop {
            let parts = self.base_blocks(cases, &low);
            if parts.iter().all(|p| p.len() <= LARGEST_GROUP) {
                return (low, parts);
            }
            match next.next() {
                Some((_, k)) => low[k] = true,
                None => return (low, parts),
            }
        }
    }

    /// The sets of places in `cases` that V links once the RANDOM subcommands in `low` are left
    /// out, in the order of their first case.
    fn base_blocks(&self, cases: &[usize], low: &[bool]) -> Vec<Vec<usize>> {
        let m = cases.len();
        let diagonal = |t: CovType| matches!(t, CovType::Vc | CovType::Id | CovType::Diag);
        // a diagonal residual structure links no two cases, even of one REPEATED subject; under
        // GROUPING a level's block may be reduced to a simpler type, so any block that is not
        // diagonal links them
        let residual_linked = self.blocks[..self.residuals]
            .iter()
            .any(|b| !diagonal(b.covtype));
        let mut parent: Vec<usize> = (0..m).collect();
        let mut first: HashMap<(usize, usize, usize), usize> = HashMap::new();
        let mut link = |key: (usize, usize, usize), a: usize| {
            let other = *first.entry(key).or_insert(a);
            let (x, y) = (find(&mut parent, other), find(&mut parent, a));
            if x != y {
                parent[x] = y;
            }
        };
        for (a, &i) in cases.iter().enumerate() {
            if let Some(b) = &self.case_blocks {
                link((0, b.case[i], 0), a);
            } else if let Some((subject, _)) = &self.repeated
                && residual_linked
            {
                link((0, subject[i], 0), a);
            }
            for (k, nz) in self.nz.iter().enumerate() {
                if low[k] {
                    continue;
                }
                let by_column = diagonal(self.blocks[self.residuals + k].covtype);
                for &(col, _) in &nz[i] {
                    link(
                        (k + 1, self.subject[k][i], if by_column { col } else { 0 }),
                        a,
                    );
                }
            }
        }
        let mut index: HashMap<usize, usize> = HashMap::new();
        let mut out: Vec<Vec<usize>> = Vec::new();
        for a in 0..m {
            let root = find(&mut parent, a);
            let next = out.len();
            let j = *index.entry(root).or_insert(next);
            if j == next {
                out.push(Vec::new());
            }
            out[j].push(a);
        }
        out
    }

    /// B, or its derivative, over one of its blocks.
    fn base_matrix(
        &self,
        th: &[f64],
        cases: &[usize],
        places: &[usize],
        what: What,
        low: &[bool],
    ) -> Matrix {
        let n = places.len();
        let mut out = vec![vec![0.0; n]; n];
        for i in 0..n {
            for j in 0..=i {
                let v = self.base_entry(th, cases[places[i]], cases[places[j]], what, low);
                out[i][j] = v;
                out[j][i] = v;
            }
        }
        out
    }

    /// V of a large set of cases in the Woodbury form; None where it is not positive definite.
    pub(super) fn low_rank(&self, th: &[f64], cases: &[usize]) -> Option<LowRank> {
        let (low, blocks) = self.split(cases);
        // the low-rank columns: (RANDOM, subject, column of its block), and Z's rows over them
        let mut at: HashMap<(usize, usize, usize), usize> = HashMap::new();
        let mut unit_of: HashMap<(usize, usize), usize> = HashMap::new();
        let mut units: Vec<(usize, Vec<(usize, usize)>)> = Vec::new();
        let mut rows: Vec<Vec<(usize, f64)>> = Vec::with_capacity(cases.len());
        for &i in cases {
            let mut row = Vec::new();
            for (k, nz) in self.nz.iter().enumerate() {
                if !low[k] {
                    continue;
                }
                let s = self.subject[k][i];
                for &(col, v) in &nz[i] {
                    let next = at.len();
                    let j = *at.entry((k, s, col)).or_insert(next);
                    if j == next {
                        let fresh = units.len();
                        let u = *unit_of.entry((k, s)).or_insert(fresh);
                        if u == fresh {
                            units.push((k, Vec::new()));
                        }
                        units[u].1.push((j, col));
                    }
                    row.push((j, v * self.root(i)));
                }
            }
            rows.push(row);
        }
        let mut q = at.len();
        let mut corrections = Vec::new();
        let mut long_spatial = false;
        let mut k_mat = vec![vec![0.0; q]; q];
        let mut logdet = 0.0;
        let mut parts = Vec::with_capacity(blocks.len());
        let mut candidates = Vec::new();
        let residual_only = low.iter().all(|&removed| removed);
        for places in blocks {
            // A retained RANDOM can make V positive definite even when R is not.
            let required = places.len() > LARGEST_GROUP && self.repeated.is_some();
            let long = if required
                || residual_only && self.prefer_structured(cases[places[0]], places.len())
            {
                let members: Vec<usize> = places.iter().map(|&a| cases[a]).collect();
                Long::new(self, th, &members)
            } else {
                None
            };
            let (inv, ld) = if let Some(long) = long {
                // A random effect can distinguish observations at one position.
                // Undo the temporary diagonal on each extra observation with a
                // negative rank-one term. More contrasts than columns leave V singular.
                for (i, loading, variance) in long.ties() {
                    if corrections.len() >= at.len() {
                        return None;
                    }
                    rows[places[i]].push((q, loading));
                    corrections.push(variance);
                    q += 1;
                }
                if q > k_mat.len() {
                    for row in &mut k_mat {
                        row.resize(q, 0.0);
                    }
                    k_mat.resize_with(q, || vec![0.0; q]);
                }
                let ld = long.logdet;
                (Solver::Long(Box::new(long)), ld)
            } else if required {
                return None;
            } else {
                let (inv, ld) =
                    cholesky_inverse(&self.base_matrix(th, cases, &places, What::Value, &low))?;
                (Solver::Dense(inv), ld)
            };
            logdet += ld;
            let (cols, mut z) = design(&places, &rows);
            let e = match &inv {
                Solver::Dense(inv) => product(inv, &z),
                Solver::Linked(_) => unreachable!("conditioning follows residual solves"),
                Solver::Long(long) => {
                    if long.spatial() {
                        long_spatial = true;
                        z = columns(&z, |c| long.innovations(c, 0.0));
                    }
                    columns(&z, |c| long.solve(c))
                }
            };
            let block = self.residual_block(cases[places[0]]);
            if residual_only && !cols.is_empty() && block.covtype == CovType::Arma11 {
                // In correlation units the second trace can lose half the digits
                // once the squared amplification exceeds 1 / sqrt(epsilon).
                for (j, &col) in cols.iter().enumerate() {
                    let mut input = 0.0_f64;
                    let mut output = 0.0_f64;
                    for (i, &a) in places.iter().enumerate() {
                        let root = self.g[cases[a]].sqrt();
                        input = input.max(z[i][j].abs() * root);
                        output = output.max(e[i][j].abs() / root);
                    }
                    let amplification = output * th[block.start] / input;
                    if amplification > 1.0 / f64::EPSILON.sqrt().sqrt() {
                        candidates.push((amplification, parts.len(), col, ld));
                    }
                }
            }
            scatter(&mut k_mat, &cols, &cross(&z, &e));
            parts.push(Part {
                at: places,
                inv,
                cols,
                z_cols: None,
                z,
                e,
            });
        }
        let mut g = vec![vec![0.0; q]; q];
        for (j, variance) in (at.len()..q).zip(corrections) {
            g[j][j] = -variance;
        }
        for (k, cols) in &units {
            let block = &self.blocks[self.residuals + k];
            for &(j1, c1) in cols {
                for &(j2, c2) in cols {
                    g[j1][j2] = block.value(th, c1, c2, What::Value);
                }
            }
        }
        let (inv, ld) = random_inverse(&g, &k_mat)?;
        let h = product(&inv, &g);
        let hk = product(&h, &k_mat);
        let khk = product(&k_mat, &hk);
        let zvz = k_mat
            .iter()
            .zip(&khk)
            .map(|(a, b)| a.iter().zip(b).map(|(x, y)| x - y).collect())
            .collect();
        let ihk = hk
            .iter()
            .enumerate()
            .map(|(i, row)| {
                row.iter()
                    .enumerate()
                    .map(|(j, x)| f64::from(u8::from(i == j)) - x)
                    .collect()
            })
            .collect();
        let mut lr = LowRank {
            low,
            parts,
            m: cases.len(),
            q,
            units,
            h,
            zvz,
            ihk,
            spatial: None,
            logdet: logdet + ld,
        };
        if !candidates.is_empty() {
            if q == 1 {
                // Avoid subtracting nearly equal terms when the random column dominates.
                lr.ihk = inv;
                lr.zvz = product(&k_mat, &lr.ihk);
                // Only one block can account for more than half the precision.
                candidates.retain(|&(_, i, _, _)| {
                    let part = &lr.parts[i];
                    let k = cross(&part.z, &part.e)[0][0];
                    lr.h[0][0] * k > 0.5
                });
            }
            candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut ranges = Vec::new();
            let mut selected = HashSet::new();
            let mut places = Vec::new();
            for (_, i, col, ld) in candidates {
                let part = &lr.parts[i];
                if g[col][col] > 0.0 && selected.insert(part.at[0]) {
                    ranges.push(places.len()..places.len() + part.at.len());
                    places.extend_from_slice(&part.at);
                    logdet -= ld;
                    if q == 1 {
                        break;
                    }
                }
            }
            if !places.is_empty() {
                lr.condition(&selected, &g, logdet, places, &rows, |at, low, z, local| {
                    if at.len() > LARGEST_GROUP {
                        let mut blocks = Vec::with_capacity(ranges.len());
                        for range in ranges {
                            let members: Vec<_> =
                                at[range.clone()].iter().map(|&a| cases[a]).collect();
                            blocks.push((range, Long::new(self, th, &members)?));
                        }
                        let (linked, ld) = Linked::new(blocks, z, local)?;
                        return Some((Solver::Linked(Box::new(linked)), ld));
                    }
                    let mut s = self.base_matrix(th, cases, at, What::Value, low);
                    super::add_to(&mut s, &product(&product(z, local), &transpose(z)));
                    let (inv, ld) = cholesky_inverse(&s)?;
                    Some((Solver::Dense(inv), ld))
                });
            }
        }
        if long_spatial {
            // REPEATED takes only unit frequency weights.
            let x = cases.iter().map(|&i| self.x[i].clone()).collect();
            let y: Vec<_> = cases.iter().map(|&i| self.y[i]).collect();
            lr.spatial = Some(Box::new(Spatial {
                x: columns(&x, |c| lr.transform(c, 0.0)),
                y: lr.transform(&y, self.y_shift),
                columns: at,
                hex: std::cell::OnceCell::new(),
            }));
        }
        Some(lr)
    }

    /// V_s (what = D1(s)) or V_st (D2(s, t)) of a set of cases in the form of `lr`.
    pub(super) fn derivative(
        &self,
        lr: &LowRank,
        th: &[f64],
        cases: &[usize],
        what: What,
    ) -> Derivative {
        let block = match what {
            What::D1(s) | What::D2(s, _) => self.block_of(s),
            What::Value => 0,
        };
        let mut out = Derivative {
            what,
            b: None,
            p: None,
            g: Vec::new(),
        };
        // the residual blocks come first, one per GROUPING level
        if block < self.residuals || !lr.low[block - self.residuals] {
            let bs: Vec<Option<Matrix>> = lr
                .parts
                .iter()
                .map(|part| match &part.inv {
                    Solver::Dense(_) => Some(self.base_matrix(th, cases, &part.at, what, &lr.low)),
                    Solver::Long(_) | Solver::Linked(_) => None,
                })
                .collect();
            let mut p = vec![vec![0.0; lr.q]; lr.q];
            for (part, b) in lr.parts.iter().zip(&bs) {
                let be = match (b, &part.inv) {
                    (Some(b), _) => product(b, &part.e),
                    (None, solver) => columns(&part.e, |c| solver.times(what, c)),
                };
                scatter(&mut p, &part.cols, &cross(&part.e, &be));
            }
            out.b = Some(bs);
            out.p = Some(p);
        } else {
            let structure = &self.blocks[block];
            for (k, cols) in &lr.units {
                if self.residuals + k != block {
                    continue;
                }
                for &(j1, c1) in cols {
                    for &(j2, c2) in cols {
                        let v = structure.value(th, c1, c2, what);
                        if v != 0.0 {
                            out.g.push((j1, j2, v));
                        }
                    }
                }
            }
        }
        out
    }
}

fn design(places: &[usize], rows: &[Vec<(usize, f64)>]) -> (Vec<usize>, Matrix) {
    let mut cols: Vec<usize> = places
        .iter()
        .flat_map(|&a| rows[a].iter().map(|&(j, _)| j))
        .collect();
    cols.sort_unstable();
    cols.dedup();
    let mut z = vec![vec![0.0; cols.len()]; places.len()];
    for (r, &a) in places.iter().enumerate() {
        for &(j, v) in &rows[a] {
            let l = cols.binary_search(&j).expect("a column of the block");
            z[r][l] += v;
        }
    }
    (cols, z)
}

fn random_inverse(g: &Matrix, k: &Matrix) -> Option<(Matrix, f64)> {
    let mut gk = product(g, k);
    for (j, row) in gk.iter_mut().enumerate() {
        row[j] += 1.0;
    }
    inverse_logdet(&gk)
}

impl LowRank {
    // Condition the selected rows on the rest. With C the remaining
    // random covariance, S = B + Z C Z' gives its inverse block directly.
    fn condition(
        &mut self,
        selected: &HashSet<usize>,
        g: &Matrix,
        logdet: f64,
        at: Vec<usize>,
        rows: &[Vec<(usize, f64)>],
        factor: impl FnOnce(&[usize], &[bool], &Matrix, &Matrix) -> Option<(Solver, f64)>,
    ) {
        let q = self.q;
        let mut k = vec![vec![0.0; q]; q];
        for part in &self.parts {
            if !selected.contains(&part.at[0]) {
                scatter(&mut k, &part.cols, &cross(&part.z, &part.e));
            }
        }
        // Keep the original factorization if the partition cannot be inverted.
        let Some((j, ld)) = random_inverse(g, &k) else {
            return;
        };
        let c = product(&j, g);
        let (cols, z) = design(&at, rows);
        let selected_rows = |m: &Matrix| cols.iter().map(|&a| m[a].clone()).collect::<Matrix>();
        let ct = selected_rows(&c);
        let jt = selected_rows(&j);
        let local = selected_rows(&transpose(&ct));
        let Some((inv, sl)) = factor(&at, &self.low, &z, &local) else {
            return;
        };
        let e = columns(&z, |v| inv.solve(v));
        // H has blocks C - C L C, C, C and zero. Only the columns
        // present in the selected rows are needed for the off-diagonal blocks.
        let subtract = |mut a: Matrix, b: Matrix| {
            for (row, delta) in a.iter_mut().zip(b) {
                for (x, y) in row.iter_mut().zip(delta) {
                    *x -= y;
                }
            }
            a
        };
        if q > 1 {
            let l = cross(&z, &e);
            let lc = product(&l, &ct);
            let lj = product(&l, &jt);
            self.h = subtract(c, cross(&ct, &lc));
            self.zvz = product(&k, &j);
            super::add_to(&mut self.zvz, &cross(&jt, &lj));
            self.ihk = subtract(j, cross(&lc, &jt));
        }
        for (row, extra) in self.h.iter_mut().zip(transpose(&ct)) {
            row.extend(extra);
        }
        self.q += cols.len();
        self.h.extend(ct.into_iter().map(|mut row| {
            row.resize(self.q, 0.0);
            row
        }));
        self.ihk.extend(jt);
        self.parts.retain(|part| !selected.contains(&part.at[0]));
        self.parts.push(Part {
            at,
            inv,
            cols: (q..self.q).collect(),
            z_cols: Some(cols),
            z,
            e,
        });
        self.logdet = logdet + ld + sl;
    }

    pub(super) fn residual_parts(&self) -> Option<impl Iterator<Item = (&[usize], Option<&Long>)>> {
        self.low.iter().all(|&removed| removed).then(|| {
            let mut parts = Vec::new();
            for part in &self.parts {
                let at = part.at.as_slice();
                match &part.inv {
                    Solver::Long(long) => parts.push((at, Some(long.as_ref()))),
                    Solver::Dense(_) => parts.push((at, None)),
                    Solver::Linked(linked) => {
                        for (range, long) in &linked.blocks {
                            parts.push((&at[range.clone()], Some(long)));
                        }
                    }
                }
            }
            parts.into_iter()
        })
    }

    pub(super) fn transform(&self, v: &[f64], shift: f64) -> Vec<f64> {
        let mut out: Vec<_> = v.iter().map(|x| x - shift).collect();
        for part in &self.parts {
            if let Solver::Long(long) = &part.inv
                && long.spatial()
            {
                let local: Vec<_> = part.at.iter().map(|&a| v[a]).collect();
                for (&a, value) in part.at.iter().zip(long.innovations(&local, shift)) {
                    out[a] = value;
                }
            }
        }
        out
    }

    /// For SAVE on a long exponential series, avoid another subject solve per case.
    /// H = G - G Z' V^-1 Z G and H E' X = G Z' V^-1 X, also at shifted parameters.
    pub(super) fn case_variance(
        &self,
        model: &Model,
        i: usize,
        lr: &super::RandomRow,
        c: &Matrix,
    ) -> Option<f64> {
        let prediction = self.spatial.as_ref()?;
        let hex = prediction.hex.get_or_init(|| {
            let mut ex = vec![vec![0.0; model.p]; self.q];
            for part in &self.parts {
                for (&a, row) in part.at.iter().zip(&part.e) {
                    for (&j, e) in part.cols.iter().zip(row) {
                        for (sum, x) in ex[j].iter_mut().zip(&prediction.x[a]) {
                            *sum += e * x;
                        }
                    }
                }
            }
            product(&self.h, &ex)
        });
        let z: Vec<_> = lr
            .iter()
            .map(|&(k, s, col, x)| (prediction.columns[&(k, s, col)], x))
            .collect();
        let mut d = model.x[i].clone();
        let mut random = 0.0;
        for &(j, x) in &z {
            for (a, b) in d.iter_mut().zip(&hex[j]) {
                *a -= x * b;
            }
            for &(k, y) in &z {
                random += x * self.h[j][k] * y;
            }
        }
        let fixed = super::dot(&d, &mat_vec(c, &d));
        Some(super::rounded_variance(
            fixed + random,
            fixed.abs() + random.abs(),
        ))
    }

    /// V^-1 v.
    pub(super) fn solve(&self, v: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; self.m];
        let mut t = vec![0.0; self.q];
        for part in &self.parts {
            let vb: Vec<f64> = part.at.iter().map(|&a| v[a]).collect();
            for (&a, x) in part.at.iter().zip(part.inv.solve(&vb)) {
                out[a] = x;
            }
            for (row, x) in part.e.iter().zip(&vb) {
                for (&j, ej) in part.cols.iter().zip(row) {
                    t[j] += ej * x;
                }
            }
        }
        let w = mat_vec(&self.h, &t);
        for part in &self.parts {
            for (&a, row) in part.at.iter().zip(&part.e) {
                out[a] -= part
                    .cols
                    .iter()
                    .zip(row)
                    .map(|(&j, ej)| ej * w[j])
                    .sum::<f64>();
            }
        }
        out
    }

    /// V^-1 m, column by column.
    pub(super) fn solve_columns(&self, m: &Matrix) -> Matrix {
        columns(m, |c| self.solve(c))
    }

    /// V_s v.
    pub(super) fn apply(&self, d: &Derivative, v: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; self.m];
        if let Some(bs) = &d.b {
            for (part, b) in self.parts.iter().zip(bs) {
                let vb: Vec<f64> = part.at.iter().map(|&a| v[a]).collect();
                let bv = match (b, &part.inv) {
                    (Some(b), _) => mat_vec(b, &vb),
                    (None, solver) => solver.times(d.what, &vb),
                };
                for (&a, x) in part.at.iter().zip(bv) {
                    out[a] += x;
                }
            }
        }
        if !d.g.is_empty() {
            let mut t = vec![0.0; self.q];
            for part in &self.parts {
                for (row, &a) in part.z.iter().zip(&part.at) {
                    for (&j, zj) in part.z_cols.as_ref().unwrap_or(&part.cols).iter().zip(row) {
                        t[j] += zj * v[a];
                    }
                }
            }
            let mut w = vec![0.0; self.q];
            for &(i, j, g) in &d.g {
                w[i] += g * t[j];
            }
            for part in &self.parts {
                for (row, &a) in part.z.iter().zip(&part.at) {
                    out[a] += part
                        .z_cols
                        .as_ref()
                        .unwrap_or(&part.cols)
                        .iter()
                        .zip(row)
                        .map(|(&j, zj)| zj * w[j])
                        .sum::<f64>();
                }
            }
        }
        out
    }

    /// V_s m, column by column.
    pub(super) fn apply_columns(&self, d: &Derivative, m: &Matrix) -> Matrix {
        columns(m, |c| self.apply(d, c))
    }

    /// tr(V^-1 V_s).
    pub(super) fn trace(&self, d: &Derivative) -> f64 {
        let mut sum = 0.0;
        if let (Some(bs), Some(p)) = (&d.b, &d.p) {
            sum += self
                .parts
                .iter()
                .zip(bs)
                .map(|(part, b)| match (&part.inv, b) {
                    (Solver::Dense(inv), Some(b)) => trace_product(inv, b),
                    (Solver::Long(long), _) => long.trace(d.what),
                    (Solver::Linked(linked), _) => linked.trace(d.what),
                    (Solver::Dense(_), None) => unreachable!("a formed block has its derivative"),
                })
                .sum::<f64>();
            sum -= trace_product(&self.h, p);
        }
        sum + d.g.iter().map(|&(i, j, g)| self.zvz[j][i] * g).sum::<f64>()
    }

    /// tr(V^-1 V_s V^-1 V_t).
    pub(super) fn trace2(&self, s: &Derivative, t: &Derivative) -> f64 {
        let mut sum = 0.0;
        if let (Some(bs), Some(ps), Some(bt), Some(pt)) = (&s.b, &s.p, &t.b, &t.p) {
            let mut q_st = vec![vec![0.0; self.q]; self.q];
            for ((part, b1), b2) in self.parts.iter().zip(bs).zip(bt) {
                // E' B_s B^-1 B_t E
                let q_local = match (&part.inv, b1, b2) {
                    (Solver::Dense(inv), Some(b1), Some(b2)) => {
                        let w1 = product(inv, b1);
                        let w2 = if std::ptr::eq(s, t) {
                            &w1
                        } else {
                            &product(inv, b2)
                        };
                        sum += trace_product(&w1, w2);
                        cross(&part.e, &product(b1, &product(w2, &part.e)))
                    }
                    (solver, None, None) => {
                        sum += match solver {
                            Solver::Long(long) => long.trace2(s.what, t.what),
                            Solver::Linked(linked) => linked.trace2(s.what, t.what),
                            Solver::Dense(_) => unreachable!("a formed block has its derivative"),
                        };
                        let bt_e = columns(&part.e, |c| solver.times(t.what, c));
                        let w = columns(&bt_e, |c| solver.solve(c));
                        cross(&part.e, &columns(&w, |c| solver.times(s.what, c)))
                    }
                    _ => unreachable!("a formed block has its derivative"),
                };
                scatter(&mut q_st, &part.cols, &q_local);
            }
            sum -= 2.0 * trace_product(&self.h, &q_st);
            sum += trace_product(&product(&self.h, ps), &product(&self.h, pt));
        }
        // tr(G_t N_s) + tr(G_s N_t)
        for (a, b) in [(s, t), (t, s)] {
            if let Some(p) = &a.p
                && !b.g.is_empty()
            {
                let n = cross(&self.ihk, &product(p, &self.ihk));
                sum += b.g.iter().map(|&(i, j, g)| n[j][i] * g).sum::<f64>();
            }
        }
        // tr(M G_s M G_t)
        for &(i, j, g1) in &s.g {
            for &(k, l, g2) in &t.g {
                sum += g1 * g2 * self.zvz[l][i] * self.zvz[j][k];
            }
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mixed::{Block, Depth, Inverse};

    fn pair(kind: CovType, first: usize, second: usize, linked: bool) -> Model {
        let n = first + second;
        let a = Block::new(kind, first, vec![], 0, first);
        let b = Block::new(kind, 2 * second, vec![], a.count, second);
        let mut blocks = vec![a, b];
        if linked {
            blocks.push(Block::new(CovType::Id, 1, vec![], 6, 1));
        }
        let group: Vec<_> = (0..n).map(|i| usize::from(i >= first)).collect();
        // Interleave the two halves of the second group's levels.
        let levels = (0..first)
            .chain((0..second).map(|i| i + i % 2 * second))
            .collect();
        let groups = if linked {
            vec![(0..n).collect()]
        } else {
            vec![(0..first).collect(), (first..n).collect()]
        };
        Model {
            y: (0..n).map(|i| (i as f64 * 0.73).sin()).collect(),
            y_shift: 0.0,
            x: (0..n).map(|i| vec![1.0, (i as f64 * 0.2).cos()]).collect(),
            p: 2,
            ml: false,
            blocks,
            residuals: 2,
            residual_group: group.clone(),
            nz: vec![vec![vec![(0, 1.0)]; n]; usize::from(linked)],
            subject: vec![vec![0; n]; usize::from(linked)],
            random_category: vec![None; usize::from(linked)],
            repeated: Some((group.clone(), levels)),
            has_long_subject: first.max(second) > LARGEST_GROUP,
            coords: vec![],
            spatial_lines: HashMap::new(),
            g: (0..n).map(|i| 0.75 + (i % 5) as f64 * 0.25).collect(),
            mult: vec![],
            groups,
            group_of: if linked { vec![0; n] } else { group },
            members: vec![],
            parameter_units: vec![1.0; 6 + usize::from(linked)],
            unit_residual: false,
            case_blocks: None,
            cases: n as f64,
        }
    }

    fn check_grouped_derivatives(mut m: Model, th: &[f64]) {
        let depth = Depth::Hessian { expected: false };
        let groups = m.groups.clone();
        let group_of = m.group_of.clone();
        for ml in [false, true] {
            m.ml = ml;
            m.groups.clone_from(&groups);
            m.group_of.clone_from(&group_of);
            let separate = m.evaluate(th, depth).unwrap();
            m.groups = vec![(0..m.y.len()).collect()];
            m.group_of.fill(0);
            let joint = m.evaluate(th, depth).unwrap();
            assert!(joint.hess[0][3].abs() > 1e-6);
            for s in 0..th.len() {
                assert!((separate.grad[s] - joint.grad[s]).abs() < 1e-10);
                for t in s..th.len() {
                    assert!((separate.hess[s][t] - joint.hess[s][t]).abs() < 1e-10);
                    assert!(
                        (separate.hess_expected[s][t] - joint.hess_expected[s][t]).abs() < 1e-10
                    );
                }
            }
        }
    }

    #[test]
    fn grouped_derivatives_match_one_block_diagonal_fit() {
        check_grouped_derivatives(
            pair(CovType::Arma11, 6, 8, false),
            &[1.0, 0.5, 0.2, 1.2, -0.6, -0.25],
        );
    }

    #[test]
    fn grouped_random_slopes_start_at_zero() {
        let mut m = pair(CovType::Arma11, 6, 8, false);
        m.parameter_units.resize(8, 1.0);
        m.subject = vec![vec![0; 14]; 2];
        m.random_category = vec![None; 2];
        m.nz = vec![vec![vec![]; 14]; 2];
        for (k, cases) in m.groups.iter().enumerate() {
            m.blocks.push(Block::new(CovType::Id, 1, vec![], 6 + k, 1));
            for (j, &case) in cases.iter().enumerate().skip(1) {
                m.nz[k][case].push((0, j as f64));
            }
        }
        let th = [1.0, 0.5, 0.2, 1.2, -0.6, -0.25, 0.7, 0.4];
        let fit = m.evaluate(&th, Depth::Hessian { expected: false }).unwrap();
        assert!(fit.grad[6..].iter().all(|g| g.abs() > 1e-6));
        check_grouped_derivatives(m, &th);
    }

    #[test]
    fn random_intercept_links_first_and_third_residual_blocks() {
        let mut m = pair(CovType::Arma11, 6, 12, true);
        m.blocks
            .insert(2, Block::new(CovType::Arma11, 24, vec![], 6, 12));
        m.blocks[3].start = 9;
        m.residuals = 3;
        m.parameter_units.resize(10, 1.0);
        m.residual_group[6..12].fill(2);
        m.repeated.as_mut().unwrap().0[6..12].fill(2);
        m.subject[0][12..].fill(1);
        m.groups = vec![(0..12).collect(), (12..18).collect()];
        m.group_of[12..].fill(1);
        check_grouped_derivatives(m, &[1.0, 0.5, 0.2, 1.2, -0.6, -0.25, 1.5, 0.3, 0.1, 0.7]);
    }

    #[test]
    fn zero_derivative_product_preserves_nonfinite_entries() {
        let b = vec![vec![0.0, -0.0]; 3];
        let mut a = vec![vec![1.0, -2.0, f64::MAX]];
        assert_eq!(product(&a, &b), [vec![0.0, 0.0]]);
        a[0][2] = f64::INFINITY;
        assert!(product(&a, &b)[0].iter().all(|x| x.is_nan()));
    }

    #[test]
    fn long_arma_trace_with_a_shared_intercept() {
        let n = 2001;
        let mut m = pair(CovType::Arma11, n, 2, true);
        m.g.fill(1.0);
        let cases = &m.groups[0][..n];
        let gamma = -0.0005 * (1.0 - 1e-12);
        for v in [1.0, 1e-120, 1e120] {
            let th = [v, 1.0_f64.next_down(), gamma, 1.0, 0.0, 0.0, -gamma * v];
            let lr = m.low_rank(&th, cases).unwrap();
            let d = m.derivative(&lr, &th, cases, What::D1(2));
            // At rho = 1 the intercept cancels every off-diagonal entry.
            let expected = (n * (n - 1)) as f64 / (1.0 - gamma).powi(2);
            let got = lr.trace2(&d, &d);
            assert!(
                (got - expected).abs() < 1e-10 * expected,
                "{got} vs {expected}"
            );
        }
    }

    #[test]
    fn long_arma_trace_with_two_shared_columns() {
        let n = 2001;
        let mut m = pair(CovType::Arma11, n, 2, true);
        m.g.fill(1.0);
        m.blocks[2] = Block::new(CovType::Id, 2, vec![], 6, 2);
        for (i, row) in m.nz[0][..n - 1].iter_mut().enumerate() {
            row.push((1, if i % 2 == 0 { 1.0 } else { -1.0 }));
        }
        let cases = &m.groups[0][..n];
        let gamma = -0.0005 * (1.0 - 1e-10);
        for v in [1.0, 1e-120, 1e120] {
            let th = [v, 1.0_f64.next_down(), gamma, 1.0, 0.0, 0.0, -gamma * v];
            let lr = m.low_rank(&th, cases).unwrap();
            let d = m.derivative(&lr, &th, cases, What::D1(2));
            // At rho one, the alternating column is orthogonal to the intercept.
            let t = 1.0 - gamma;
            let k = (n - 1) as f64;
            let expected = (k * k + k - 1.0) / t.powi(2) + (t - gamma * k).powi(-2);
            let got = lr.trace2(&d, &d);
            assert!(
                (got - expected).abs() < 1e-10 * expected,
                "{got} vs {expected}"
            );
        }
    }

    #[test]
    fn short_arma_trace_near_a_residual_boundary() {
        let n = 2001;
        let mut m = pair(CovType::Arma11, n, 3, true);
        m.g.fill(1.0);
        m.repeated.as_mut().unwrap().1[n..].copy_from_slice(&[0, 1, 2]);
        m.blocks[1] = Block::new(CovType::Arma11, 3, vec![], 3, 3);
        for row in &mut m.nz[0][1..n] {
            row.clear();
        }
        let cases = &m.groups[0];
        // The only linked rows are 0 and the three short waves.
        for (eps, exact) in [(1e-9, 1.3717421077960676), (1e-11, 1.3717421124359854)] {
            let th = [1.0, 0.0, 0.0, 1.0, -0.35, -0.8 + eps, 1.0];
            let lr = m.low_rank(&th, cases).unwrap();
            let d = m.derivative(&lr, &th, cases, What::D1(4));
            let got = lr.trace2(&d, &d);
            assert!((got - exact).abs() < 1e-10, "{got} vs {exact}");
        }
    }

    #[test]
    fn large_arma_loadings_preserve_conditional_variance() {
        let n = 2001;
        let mut m = pair(CovType::Arma11, n, 2, true);
        m.g.fill(1.0);
        m.blocks[0] = Block::new(CovType::Arma11, 4 * n, vec![], 0, 4 * n);
        m.blocks[2] = Block::new(CovType::Id, 2, vec![], 6, 2);
        let levels = &mut m.repeated.as_mut().unwrap().1;
        levels[..4].copy_from_slice(&[0, 1, 5, 6]);
        for (i, row) in m.nz[0][..n].iter_mut().enumerate() {
            if i < 4 {
                row[0] = (i / 2, 1e8);
            } else {
                levels[i] = 4 * i;
                row.clear();
            }
        }
        let gamma = -1.0 + 1e-10;
        let th = [1.0, 0.0, gamma, 1.0, 0.0, 0.0, 1.0];
        let lr = m.low_rank(&th, &m.groups[0][..n]).unwrap();
        // Each pair has one contrast and one mean with the shared variance.
        let expected = 2.0 * ((1.0 - gamma) * (1.0 + gamma + 2e16)).ln();
        assert!(
            (lr.logdet - expected).abs() < 1e-10,
            "{} vs {expected}",
            lr.logdet
        );
    }

    #[test]
    fn linked_arma_with_gaps_matches_dense_derivatives() {
        let mut m = pair(CovType::Arma11, 12, 3, true);
        let cases = &[7, 0, 3, 1, 5, 11, 8, 13, 12, 14];
        let z: Matrix = cases.iter().map(|&i| vec![m.y[i], 1.0]).collect();
        m.blocks[2] = Block::new(CovType::Un, 2, vec![], 6, 2);
        for (&i, row) in cases.iter().zip(&z) {
            m.nz[0][i] = vec![(0, row[0]), (1, row[1])];
        }
        let th = [1.7, -0.45, 0.3, 0.8, 0.55, -0.25, 0.65, 0.15, 0.35];
        let blocks = [0..7, 7..10]
            .into_iter()
            .map(|range| {
                let block = Long::new(&m, &th, &cases[range.clone()]).unwrap();
                (range, block)
            })
            .collect();
        let prior = vec![vec![th[6], th[7]], vec![th[7], th[8]]];
        let (long, logdet) = Linked::new(blocks, &z, &prior).unwrap();
        let (inv, ld) = cholesky_inverse(&m.matrix(cases, &th, What::Value)).unwrap();
        let close = |x: f64, y: f64| assert!((x - y).abs() < 1e-10, "{x} vs {y}");
        close(logdet, ld);
        let rhs: Vec<_> = cases.iter().map(|&i| m.x[i][1]).collect();
        for (x, y) in long.solve(&rhs).into_iter().zip(mat_vec(&inv, &rhs)) {
            close(x, y);
        }
        let weighted = |s| product(&inv, &m.matrix(cases, &th, What::D1(s)));
        assert!(trace_product(&weighted(0), &weighted(3)).abs() > 1e-6);
        for s in 0..6 {
            for t in s..6 {
                let d = What::D2(s, t);
                close(long.trace(d), trace_product(&inv, &m.matrix(cases, &th, d)));
                close(
                    long.trace2(What::D1(s), What::D1(t)),
                    trace_product(&weighted(s), &weighted(t)),
                );
            }
        }
    }

    #[test]
    fn weighted_long_arma_with_a_shared_slope() {
        let n = 2001;
        for sign in [-1.0, 1.0] {
            let mut m = pair(CovType::Arma11, n, 4, true);
            m.blocks[0] = Block::new(CovType::Arma11, 4 * n, vec![], 0, 4 * n);
            let levels = &mut m.repeated.as_mut().unwrap().1;
            // Keep the triple out of order. At rho zero the other waves are
            // independent through the second derivative.
            levels[..3].copy_from_slice(&[2, 0, 1]);
            m.nz[0][2][0].1 = -sign * 1.5;
            for (i, level) in levels[..n].iter_mut().enumerate().skip(3) {
                *level = 4 * i;
                m.nz[0][i].clear();
                m.x[i].fill(0.0);
                m.y[i] = 0.0;
                m.g[i] = 1.0;
            }
            let gamma = sign * (std::f64::consts::FRAC_1_SQRT_2 - 1e-10);
            let th = [1.0, 0.0, gamma, 1.4, -0.5, 0.2, 0.7];
            let subset = [0, 1, 2, n, n + 1, n + 2, n + 3];
            check_arma_subset(m, &th, &subset);
        }
    }

    #[test]
    fn strongest_shared_slope_across_many_short_arma_series() {
        let n = 2001;
        let mut m = pair(CovType::Arma11, n, 3, true);
        m.g.fill(1.0);
        let (ids, levels) = m.repeated.as_mut().unwrap();
        for i in 0..n + 3 {
            ids[i] = i / 3;
            levels[i] = i % 3;
            if i < n {
                m.nz[0][i][0].1 = 1e-15;
            }
        }
        let th = [1.0, -0.35, -0.8 + 1e-11, 1.0, -0.35, -0.8 + 1e-9, 0.5];
        let cases = &m.groups[0];
        let lr = m.low_rank(&th, cases).unwrap();
        let d = m.derivative(&lr, &th, cases, What::D1(4));
        // The small loadings together change the slope precision by less than 1e-14.
        let got = lr.trace2(&d, &d);
        assert!((got - 1.3717421077960676).abs() < 1e-10, "{got}");
    }

    #[test]
    fn weighted_arma_boundary_with_two_shared_random_columns() {
        let n = 2001;
        for (sign, short, subjects) in [
            (-1.0, 3, 1),
            (1.0, 33, 1),
            (-1.0, 33, 2),
            (-1.0, 2001, 1),
            (1.0, 1001, 2),
        ] {
            let mut m = pair(CovType::Arma11, n, short * subjects, true);
            m.blocks = vec![
                Block::new(CovType::Arma11, 4 * n, vec![], 0, 4 * n),
                Block::new(CovType::Un, 2, vec![], 3, 2),
            ];
            m.residual_group.fill(0);
            m.residuals = 1;
            m.parameter_units.truncate(6);
            let mut subset = vec![0, 1];
            let (ids, levels) = m.repeated.as_mut().unwrap();
            m.nz[0][0].push((1, -0.75));
            m.nz[0][1].push((1, 0.5));
            // At rho zero, gaps of four give zero covariance through the second derivative.
            for i in 2..levels.len() {
                let t = if i < n { i } else { (i - n) % short };
                if i >= n {
                    ids[i] = 1 + (i - n) / short;
                }
                if i >= n && t < 3 {
                    levels[i] = t;
                    subset.push(i);
                    if short > 3 {
                        m.nz[0][i].clear();
                    }
                    m.nz[0][i].push((ids[i] % 2, [1.0, -1.0, 1.0][t]));
                } else {
                    levels[i] = 4 * t;
                    m.nz[0][i].clear();
                    m.x[i].fill(0.0);
                    m.y[i] = 0.0;
                    m.g[i] = 1.0;
                }
            }
            let gamma = sign * (std::f64::consts::FRAC_1_SQRT_2 - 1e-10);
            let th = [1.0, 0.0, gamma, 0.7, 0.15, 0.45];
            check_arma_subset(m, &th, &subset);
        }
    }

    fn check_arma_subset(mut m: Model, th: &[f64], subset: &[usize]) {
        let close = |x: f64, y: f64| assert!((x - y).abs() <= 2e-8 * (1.0 + y.abs()), "{x} vs {y}");
        let depth = Depth::Hessian { expected: false };
        let fit = m.evaluate(th, depth).unwrap();
        let Inverse::LowRank(lr) = &fit.vi[0] else {
            panic!("expected a structured fit")
        };
        let (inv, ld) = cholesky_inverse(&m.matrix(subset, th, What::Value)).unwrap();
        close(lr.logdet, ld);
        let solved = lr.solve(&m.y);
        let rhs: Vec<_> = subset.iter().map(|&i| m.y[i]).collect();
        for (&i, expected) in subset.iter().zip(mat_vec(&inv, &rhs)) {
            close(solved[i], expected);
        }

        // Each omitted row contributes just log(variance) and a constant.
        m.groups[0] = subset.to_vec();
        m.cases = subset.len() as f64;
        let dense = m.evaluate(th, depth).unwrap();
        let extra = (m.y.len() - subset.len()) as f64;
        close(fit.f - extra * std::f64::consts::TAU.ln(), dense.f);
        for s in 0..th.len() {
            let d = if s == 0 { extra } else { 0.0 };
            close(fit.grad[s] - d, dense.grad[s]);
            for t in s..th.len() {
                let dd = if t == 0 { d } else { 0.0 };
                close(fit.hess[s][t] + dd, dense.hess[s][t]);
                close(fit.hess_expected[s][t] - dd, dense.hess_expected[s][t]);
            }
        }
    }

    #[test]
    fn dense_spatial_trace_pairs_with_a_shared_random_slope() {
        let n = 8;
        let mut m = pair(CovType::Ar1, 2001, n, true);
        m.blocks[1] = Block::new(CovType::SpExp, n, vec![], 2, n);
        m.blocks[2] = Block::new(CovType::Id, 1, vec![], 4, 1);
        m.parameter_units.truncate(5);
        m.coords = (0..2001 + n).map(|i| vec![i as f64]).collect();
        // At zero AR correlation, rows with zero slope drop out of the spatial trace.
        for row in &mut m.nz[0][1..2001] {
            row.clear();
        }
        let th = [1.0, 0.0, 1.3, 2.4, 0.6];
        let cases = &m.groups[0];
        let lr = m.low_rank(&th, cases).unwrap();
        assert_eq!(lr.low, [true]);
        assert!(matches!(lr.parts[1].inv, Solver::Dense(_)));
        let subset: Vec<_> = std::iter::once(0).chain(2001..2001 + n).collect();
        let v = |what| m.matrix(&subset, &th, what);
        let (inv, _) = cholesky_inverse(&v(What::Value)).unwrap();
        let ds = [0, 1, 2, 3].map(|s| m.derivative(&lr, &th, cases, What::D1(s)));
        let ws = [0, 1, 2, 3].map(|s| product(&inv, &v(What::D1(s))));
        for s in 0..4 {
            for t in s.max(2)..4 {
                let expected = trace_product(&ws[s], &ws[t]);
                assert!((lr.trace2(&ds[s], &ds[t]) - expected).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn residual_projection_reuses_the_fitted_spatial_block() {
        let n = LARGEST_GROUP + 1;
        let mut m = pair(CovType::SpExp, n, 4, true);
        m.has_long_subject = false;
        m.blocks[2] = Block::new(CovType::Id, 1, vec![], 4, 1);
        m.parameter_units.truncate(5);
        m.coords = (0..n + 4).map(|i| vec![i as f64, 0.0]).collect();
        m.coords[19][1] = 0.5;
        let cases = &m.groups[0];
        let layout = crate::mixed::long::layout(&m.coords, &cases[..n]).unwrap();
        m.spatial_lines.insert(0, layout);
        let th = [1.2, 2.5, 0.8, 1.5, 0.4];
        let fit = m.evaluate(&th, Depth::Objective).unwrap();
        let vi = &fit.vi[0];
        let data = vi.spatial().unwrap();
        let q = vi.solve(&data.y);
        let random = th[4] * data.x.iter().zip(&q).map(|(x, q)| x[0] * q).sum::<f64>();

        // Only a new factorization would need the long subject's layout again.
        m.spatial_lines.clear();
        let residual = m.residual_times(&th, cases, vi, &q);
        assert_eq!(residual.len(), cases.len());
        for (r, y) in residual.iter().zip(&m.y) {
            assert!((r + random - y).abs() < 1e-10);
        }
    }

    #[test]
    fn mixed_size_residual_dispatch() {
        for kind in [CovType::UnAr1, CovType::UnCs, CovType::Arma11] {
            for linked in [false, true] {
                let m = pair(kind, 2001, 96, linked);
                let th = if kind == CovType::Arma11 {
                    [1.0, 0.5, 0.2, 1.2, -0.6, -0.25, 0.3]
                } else {
                    [1.0, 0.1, 1.0, 0.1, 1.1, -0.008, 0.3]
                };
                let e = m
                    .evaluate(&th[..m.parameter_units.len()], Depth::Objective)
                    .unwrap();
                for (cases, vi) in m.groups.iter().zip(&e.vi) {
                    let Inverse::LowRank(lr) = vi else {
                        panic!("dense group")
                    };
                    assert!(lr.parts.iter().all(|p| matches!(p.inv, Solver::Long(_))));
                    let y: Vec<_> = cases.iter().map(|&i| m.y[i]).collect();
                    let q = vi.solve(&y);
                    let random = if linked {
                        th[6] * q.iter().sum::<f64>()
                    } else {
                        0.0
                    };
                    for (r, y) in m.residual_times(&th, cases, vi, &q).iter().zip(y) {
                        assert!((r + random - y).abs() < 1e-10);
                    }
                }
            }
        }
    }

    #[test]
    fn short_weighted_subject_matches_dense_profiles_and_traces() {
        let close = |x: f64, y: f64| assert!((x - y).abs() <= 2e-9 * (1.0 + y.abs()), "{x} vs {y}");
        for kind in [CovType::UnAr1, CovType::UnCs, CovType::Arma11] {
            let mut m = pair(kind, 9, 64, false);
            let parameters = if kind == CovType::Arma11 {
                [
                    [1.0, 0.5, 0.2, 1.2, -0.6, -0.25],
                    [1.0, 0.5, 0.2, 1.2, 0.0, 0.25],
                ]
            } else {
                // U is indefinite, but no wave observes both outcomes.
                [-0.008, 0.0].map(|rho| [1.0, 0.1, 1.0, 1.2, 1.0, rho])
            };
            for th in parameters {
                for ml in [false, true] {
                    m.ml = ml;
                    for _ in 0..2 {
                        let depth = Depth::Hessian { expected: false };
                        m.has_long_subject = false;
                        let dense = m.evaluate(&th, depth).unwrap();
                        assert!(dense.vi.iter().all(|v| matches!(v, Inverse::Dense(_))));
                        // Enable the mixed-size path without a large reference matrix.
                        m.has_long_subject = true;
                        let fast = m.evaluate(&th, depth).unwrap();
                        assert!(matches!(fast.vi[0], Inverse::Dense(_)));
                        let Inverse::LowRank(lr) = &fast.vi[1] else {
                            panic!("dense group")
                        };
                        let cases = &m.groups[1];
                        let (inv, ld) =
                            cholesky_inverse(&m.matrix(cases, &th, What::Value)).unwrap();
                        close(lr.logdet, ld);
                        let y: Vec<_> = cases.iter().map(|&i| m.y[i]).collect();
                        for (x, y) in lr.solve(&y).into_iter().zip(mat_vec(&inv, &y)) {
                            close(x, y);
                        }
                        let direction = |s| m.derivative(lr, &th, cases, What::D1(s));
                        let product_of = |s| product(&inv, &m.matrix(cases, &th, What::D1(s)));
                        close(fast.f, dense.f);
                        for s in 0..th.len() {
                            close(fast.grad[s], dense.grad[s]);
                            close(
                                lr.trace(&direction(s)),
                                trace_product(&inv, &m.matrix(cases, &th, What::D1(s))),
                            );
                            for t in s..th.len() {
                                close(fast.hess[s][t], dense.hess[s][t]);
                                close(fast.hess_expected[s][t], dense.hess_expected[s][t]);
                                close(
                                    lr.trace2(&direction(s), &direction(t)),
                                    trace_product(&product_of(s), &product_of(t)),
                                );
                            }
                        }
                        m.groups[1].reverse();
                    }
                }
            }
        }
    }

    #[test]
    fn shared_random_slope_matches_the_dense_short_part() {
        for kind in [CovType::UnAr1, CovType::UnCs, CovType::Arma11] {
            let mut m = pair(kind, 2001, 64, true);
            for (i, row) in m.nz[0].iter_mut().enumerate() {
                row[0].1 = (i % 7 + 1) as f64 / 8.0;
            }
            for (ml, rho) in [(true, -0.008), (false, 0.0)] {
                m.ml = ml;
                let th = if kind == CovType::Arma11 {
                    [1.0, 0.5, 0.2, 1.2, -0.6, -0.25, 0.3]
                } else {
                    [1.0, 0.1, 1.0, 1.2, 1.0, rho, 0.3]
                };
                let depth = Depth::Hessian { expected: false };
                m.has_long_subject = false;
                let dense = m.evaluate(&th, depth).unwrap();
                m.has_long_subject = true;
                let fast = m.evaluate(&th, depth).unwrap();
                assert!((fast.f - dense.f).abs() < 1e-8);
                for s in 0..th.len() {
                    assert!((fast.grad[s] - dense.grad[s]).abs() < 1e-8);
                    for t in s..th.len() {
                        assert!((fast.hess[s][t] - dense.hess[s][t]).abs() < 1e-8);
                        assert!(
                            (fast.hess_expected[s][t] - dense.hess_expected[s][t]).abs() < 1e-8
                        );
                    }
                }
                m.groups[0].reverse();
            }
        }
    }

    #[test]
    fn retained_random_intercept_keeps_the_combined_covariance() {
        for n in [3, 96] {
            let mut m = pair(CovType::UnCs, 2001, n, true);
            m.groups = vec![(0..2001).collect(), (2001..2001 + n).collect()];
            m.subject[0][2001..].fill(1);
            m.g.fill(1.0);
            m.repeated.as_mut().unwrap().1[2001..].copy_from_slice(&(0..n).collect::<Vec<_>>());
            m.blocks[1] = Block::new(CovType::UnCs, n, vec![], 2, n);
            m.blocks[2] = Block::new(CovType::Id, 1, vec![], 4, 1);
            m.parameter_units.truncate(5);
            let th = [1.0, 0.1, 1.0, -0.6, 1.0];
            let cases = &m.groups[1];
            assert!(Long::new(&m, &th, cases).is_none());
            let e = m.evaluate(&th, Depth::Objective).unwrap();
            assert!(matches!(e.vi[1], Inverse::Dense(_)));
            let lr = m.low_rank(&th, cases).unwrap();
            assert_eq!(lr.low, [false]);
            assert!(matches!(lr.parts[0].inv, Solver::Dense(_)));
            // R has negative row sum. V has row sum 1.6 + 0.4 n.
            for x in e.vi[1].solve(&vec![1.0; n]) {
                assert!((x - 1.0 / (1.6 + 0.4 * n as f64)).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn short_arma_with_a_retained_intercept_checks_the_joint_covariance() {
        let n = 96;
        let mut m = pair(CovType::Arma11, 2001, n, true);
        m.groups = vec![(0..2001).collect(), (2001..2001 + n).collect()];
        m.subject[0][2001..].fill(1);
        m.g.fill(1.0);
        let th = [1.0, 0.5, 0.2, 1.0, 1.0_f64.next_down(), -0.25, 1.0];
        let cases = &m.groups[1];
        assert!(m.prefer_structured(2001, n));
        assert!(Long::new(&m, &th, cases).is_none());
        let e = m.evaluate(&th, Depth::Objective).unwrap();
        assert!(matches!(e.vi[1], Inverse::Dense(_)));
        // At rho = 1 the joint covariance is 1.25 I + 0.75 J.
        for x in e.vi[1].solve(&vec![1.0; n]) {
            assert!((x - 1.0 / (1.25 + 0.75 * n as f64)).abs() < 1e-12);
        }
    }

    #[test]
    fn short_observed_pivot_can_retry_dense_cholesky() {
        // The determinant of the first three outcomes is 1.14e-16.
        // Rounded Schur entries can leave a negative final pivot.
        let th = [1.0, 0.1, 1.0, 0.04, 1.0, 0.11, 0.9975361236003853, 1.0, 0.0];
        for kind in [CovType::UnAr1, CovType::UnCs] {
            let mut m = pair(kind, 2001, 96, false);
            m.g.fill(1.0);
            m.blocks[1] = Block::new(kind, 3 * 94, vec![], 2, 94);
            m.repeated.as_mut().unwrap().1[2001..]
                .copy_from_slice(&[0, 94, 188].into_iter().chain(1..94).collect::<Vec<_>>());
            let cases = &m.groups[1];
            assert!(m.prefer_structured(2001, cases.len()));
            assert!(Long::new(&m, &th, cases).is_none());
            let lr = m.low_rank(&th, cases).unwrap();
            assert!(matches!(lr.parts[0].inv, Solver::Dense(_)));
        }
    }

    #[test]
    fn sparse_wide_groups_stay_dense() {
        for kind in [CovType::UnAr1, CovType::UnCs] {
            let mut m = pair(kind, 2001, 64, false);
            m.blocks[1] = Block::new(kind, 64 * 64, vec![], 2, 64);
            let mut th = vec![0.0; 2 + m.blocks[1].count];
            th[0] = 1.0;
            th[2] = 1.0;
            th[4] = 1.0;
            assert!(!m.prefer_structured(2001, 64));
            let e = m.evaluate(&th, Depth::Objective).unwrap();
            assert!(matches!(e.vi[1], Inverse::Dense(_)));
        }
    }
}
