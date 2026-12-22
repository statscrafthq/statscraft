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
//! Nothing of the size of the set squared is formed: memory is O(n + q^2) and one evaluation
//! costs the blocks of B (cubic in their size) plus O(q^3) per parameter. A block of B larger
//! than `LARGEST_GROUP` cases is a REPEATED subject alone (every RANDOM is then low rank); its
//! residual structure is taken without forming it (`long`).

use std::collections::{HashMap, HashSet};

use super::long::Long;
use super::{
    LARGEST_GROUP, Model, What, cholesky_inverse, cross, find, mat_vec, product, trace_product,
};
use crate::matrix::Matrix;
use statscraft_syntax::CovType;

/// One block of B: its cases (places in the set), the inverse of B there, the low-rank columns
/// its rows touch, Z on those columns and D^-1 Z.
struct Part {
    at: Vec<usize>,
    inv: Solver,
    cols: Vec<usize>,
    z: Matrix,
    e: Matrix,
}

/// B^-1 of one block: formed, or the residual structure of a long REPEATED subject.
enum Solver {
    Dense(Matrix),
    Long(Box<Long>),
}

impl Solver {
    fn solve(&self, v: &[f64]) -> Vec<f64> {
        match self {
            Solver::Dense(inv) => mat_vec(inv, v),
            Solver::Long(long) => long.solve(v),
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
    /// I - H K.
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
        for places in blocks {
            // a long REPEATED subject alone, every RANDOM low rank: its structure as it is
            let inv = if places.len() > LARGEST_GROUP && self.repeated.is_some() {
                let members: Vec<usize> = places.iter().map(|&a| cases[a]).collect();
                let long = Long::new(self, th, &members)?;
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
                logdet += long.logdet;
                Solver::Long(Box::new(long))
            } else {
                let (inv, ld) =
                    cholesky_inverse(&self.base_matrix(th, cases, &places, What::Value, &low))?;
                logdet += ld;
                Solver::Dense(inv)
            };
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
            let e = match &inv {
                Solver::Dense(inv) => product(inv, &z),
                Solver::Long(long) => {
                    if long.spatial() {
                        long_spatial = true;
                        z = columns(&z, |c| long.innovations(c, 0.0));
                    }
                    columns(&z, |c| long.solve(c))
                }
            };
            scatter(&mut k_mat, &cols, &cross(&z, &e));
            parts.push(Part {
                at: places,
                inv,
                cols,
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
        let mut gk = product(&g, &k_mat);
        for (j, row) in gk.iter_mut().enumerate() {
            row[j] += 1.0;
        }
        let (inv, ld) = inverse_logdet(&gk)?;
        logdet += ld;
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
            logdet,
        };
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
                    Solver::Long(_) => None,
                })
                .collect();
            let mut p = vec![vec![0.0; lr.q]; lr.q];
            for (part, b) in lr.parts.iter().zip(&bs) {
                let be = match (b, &part.inv) {
                    (Some(b), _) => product(b, &part.e),
                    (None, Solver::Long(long)) => columns(&part.e, |c| long.times(what, c)),
                    (None, Solver::Dense(_)) => unreachable!("a formed block has its derivative"),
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

impl LowRank {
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
                    (None, Solver::Long(long)) => long.times(d.what, &vb),
                    (None, Solver::Dense(_)) => unreachable!("a formed block has its derivative"),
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
                    for (&j, zj) in part.cols.iter().zip(row) {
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
                        .cols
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
                        let w2 = product(inv, b2);
                        sum += trace_product(&w1, &w2);
                        cross(&part.e, &product(b1, &product(&w2, &part.e)))
                    }
                    (Solver::Long(long), ..) => {
                        sum += long.trace2(s.what, t.what);
                        let bt_e = columns(&part.e, |c| long.times(t.what, c));
                        let w = columns(&bt_e, |c| long.solve(c));
                        cross(&part.e, &columns(&w, |c| long.times(s.what, c)))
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
