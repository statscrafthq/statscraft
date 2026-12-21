//! The residual block of a REPEATED subject of more than `LARGEST_GROUP` cases, taken without
//! forming it. Over the subject's cases in the order of their levels l_1 < ... < l_m it is
//! B = D S D, D the inverse roots of the regression weights and S the structure over those
//! levels; B^-1 = D^-1 S^-1 D^-1, and every trace of B is the same trace of S.
//!
//! - CS and CSR: S = c I + d J (J all ones). Its eigenvalues are c (m - 1 times) and c + m d,
//!   so log |S|, S^-1 v and the traces have closed forms.
//! - AR1 and ARMA11: with A the AR(1) correlations rho^|l_i - l_j| and phi_k = rho^g_k for the
//!   gap g_k = l_(k+1) - l_k, A^-1 = T is tridiagonal: 1 plus phi^2 / (1 - phi^2) for each gap
//!   next to a place on the diagonal, -phi_k / (1 - phi_k^2) beside it. ARMA11 has sigma^2 on
//!   the diagonal and sigma^2 gamma rho^(d - 1) off it, so S = sigma^2 (I + gamma (A - I) / rho)
//!   = N A with N = sigma^2 (T + gamma (I - T) / rho), also tridiagonal; its entries hold
//!   rho^(g - 1), never 1 / rho. AR1 is gamma = rho, where N = sigma^2 I. Then
//!   S^-1 = T N^-1, S v = N T^-1 v and log |S| = log |N| - log |T|, each by tridiagonal
//!   elimination in O(m).
//!
//! The derivatives come from the same formulas evaluated in `Dual` numbers: tr(S^-1 S_s) is the
//! derivative of log |S|, S_s v and S_st v are the derivative parts of S v, and
//! tr(S^-1 S_s S^-1 S_t) = tr(S^-1 S_st) - d2 log |S| / ds dt. tr(S^-1 S_st) runs over the
//! nonzero entries of S^-1: closed form for CS and CSR, the band of T / sigma^2 for AR1, and
//! the upper triangle of T N^-1 for ARMA11 by a backward recurrence.

use super::{Dual, Model, Num, What, seeded};
use crate::expr::scaled_sum;
use statscraft_syntax::CovType;

/// Whether a REPEATED subject of more than `LARGEST_GROUP` cases can have this structure:
/// these four are taken here; ID, DIAG and VC link no two cases and need nothing.
pub(super) fn structured(covtype: CovType) -> bool {
    matches!(
        covtype,
        CovType::Ar1 | CovType::Arma11 | CovType::Cs | CovType::Csr
    )
}

/// c and d of S = c I + d J for CS and CSR.
fn compound<T: Num>(covtype: CovType, th: &impl Fn(usize) -> T) -> (T, T) {
    match covtype {
        CovType::Cs => (th(0), th(1)),
        // CSR: sigma^2 on the diagonal and sigma^2 rho off it
        _ => (th(0).mul(T::of(1.0) - th(1)), th(0).mul(th(1))),
    }
}

/// T and N of AR1 (`arma` false) or ARMA11 over places with these gaps: the diagonal and the
/// off-diagonal of each.
fn tridiagonals<T: Num>(arma: bool, th: &impl Fn(usize) -> T, gaps: &[usize]) -> [Vec<T>; 4] {
    let m = gaps.len() + 1;
    let one = T::of(1.0);
    let zero = T::of(0.0);
    let sigma = th(0);
    let rho = th(1);
    let mut td = vec![one; m];
    let mut to = Vec::with_capacity(m - 1);
    let mut nd = vec![sigma; m];
    let mut no = Vec::with_capacity(m - 1);
    for (k, &g) in gaps.iter().enumerate() {
        // rho^(g - 1) and phi = rho^g; levels differ, so g >= 1
        let below = rho.pow(g - 1);
        let phi = below.mul(rho);
        let u = (one - phi.mul(phi)).recip();
        let edge = phi.mul(phi).mul(u);
        td[k] = td[k] + edge;
        td[k + 1] = td[k + 1] + edge;
        to.push(zero - phi.mul(u));
        if arma {
            let gb = th(2).mul(below);
            let side = sigma.mul(phi.mul(phi) - gb.mul(phi)).mul(u);
            nd[k] = nd[k] + side;
            nd[k + 1] = nd[k + 1] + side;
            no.push(sigma.mul(gb - phi).mul(u));
        } else {
            no.push(zero);
        }
    }
    [td, to, nd, no]
}

/// The pivots of the elimination of a symmetric tridiagonal matrix (the D of L D L').
fn pivots<T: Num>(diag: &[T], off: &[T]) -> Vec<T> {
    let mut out: Vec<T> = Vec::with_capacity(diag.len());
    for (k, &d) in diag.iter().enumerate() {
        let p = match k {
            0 => d,
            _ => d - off[k - 1].mul(off[k - 1]).mul(out[k - 1].recip()),
        };
        out.push(p);
    }
    out
}

/// x with M x = v for the symmetric tridiagonal M with this off-diagonal and these pivots.
fn tri_solve<T: Num>(off: &[T], piv: &[T], v: &[T]) -> Vec<T> {
    let m = v.len();
    // M = L D L', L unit lower bidiagonal with off[k - 1] / piv[k - 1] below the diagonal
    let mut y: Vec<T> = Vec::with_capacity(m);
    for k in 0..m {
        let next = match k {
            0 => v[0],
            _ => v[k] - off[k - 1].mul(piv[k - 1].recip()).mul(y[k - 1]),
        };
        y.push(next);
    }
    let mut x = vec![T::of(0.0); m];
    for k in (0..m).rev() {
        let z = y[k].mul(piv[k].recip());
        x[k] = match k + 1 == m {
            true => z,
            false => z - off[k].mul(piv[k].recip()).mul(x[k + 1]),
        };
    }
    x
}

/// M v for the symmetric tridiagonal M.
fn tri_times<T: Num>(diag: &[T], off: &[T], v: &[T]) -> Vec<T> {
    let m = v.len();
    (0..m)
        .map(|k| {
            let mut s = diag[k].mul(v[k]);
            if k > 0 {
                s = s + off[k - 1].mul(v[k - 1]);
            }
            if k + 1 < m {
                s = s + off[k].mul(v[k + 1]);
            }
            s
        })
        .collect()
}

/// The residual block of one long REPEATED subject.
pub(super) struct Long {
    covtype: CovType,
    /// Positions in the caller's list of cases, in the order of their levels.
    order: Vec<usize>,
    /// The root of the regression weight (D^-1) at each place of `order`.
    root_g: Vec<f64>,
    gaps: Vec<usize>,
    /// The residual block's own parameters, and where they start in θ.
    th: Vec<f64>,
    start: usize,
    /// AR1 and ARMA11 at θ: T and N (diagonal, off-diagonal) with the pivots of N.
    t: [Vec<f64>; 2],
    n: [Vec<f64>; 2],
    n_piv: Vec<f64>,
    pub(super) logdet: f64,
}

impl Long {
    pub(super) fn new(model: &Model, th: &[f64], cases: &[usize]) -> Option<Long> {
        let block = model.residual_block(cases[0]);
        let (_, level) = model.repeated.as_ref()?;
        let mut order: Vec<usize> = (0..cases.len()).collect();
        order.sort_by_key(|&a| level[cases[a]]);
        let gaps: Vec<usize> = order
            .windows(2)
            .map(|w| level[cases[w[1]]] - level[cases[w[0]]])
            .collect();
        if gaps.contains(&0) {
            return None;
        }
        let root_g = order.iter().map(|&a| model.g[cases[a]].sqrt()).collect();
        let mut long = Long {
            covtype: block.covtype,
            order,
            root_g,
            gaps,
            th: th[block.start..block.start + block.count].to_vec(),
            start: block.start,
            t: [Vec::new(), Vec::new()],
            n: [Vec::new(), Vec::new()],
            n_piv: Vec::new(),
            logdet: 0.0,
        };
        let at = |k: usize| long.th[k];
        let m = long.order.len() as f64;
        let mut logdet = match long.covtype {
            CovType::Cs | CovType::Csr => {
                let (c, d) = compound(long.covtype, &at);
                // written so that NaN fails too
                let positive = c > 0.0 && c + m * d > 0.0;
                if !positive {
                    return None;
                }
                (m - 1.0) * c.ln() + (c + m * d).ln()
            }
            _ => {
                let [td, to, nd, no] = tridiagonals(long.arma(), &at, &long.gaps);
                let t_piv = pivots(&td, &to);
                let n_piv = pivots(&nd, &no);
                if !t_piv
                    .iter()
                    .chain(&n_piv)
                    .all(|p| *p > 0.0 && p.is_finite())
                {
                    return None;
                }
                let ld = n_piv.iter().map(|p| p.ln()).sum::<f64>()
                    - t_piv.iter().map(|p| p.ln()).sum::<f64>();
                long.t = [td, to];
                long.n = [nd, no];
                long.n_piv = n_piv;
                ld
            }
        };
        // B = D S D: log |B| = log |S| + 2 log |D|, D = 1 / root of the weight
        logdet -= 2.0 * long.root_g.iter().map(|r| r.ln()).sum::<f64>();
        if !logdet.is_finite() {
            return None;
        }
        long.logdet = logdet;
        Some(long)
    }

    fn arma(&self) -> bool {
        self.covtype == CovType::Arma11
    }

    /// The local indices of a derivative; None when it is not of this block's parameters.
    fn local(&self, what: What) -> Option<(Option<usize>, Option<usize>)> {
        let mine = |s: usize| (self.start..self.start + self.th.len()).contains(&s);
        match what {
            What::Value => Some((None, None)),
            What::D1(s) => mine(s).then(|| (Some(s - self.start), None)),
            What::D2(s, t) => {
                (mine(s) && mine(t)).then(|| (Some(s - self.start), Some(t - self.start)))
            }
        }
    }

    /// S v over the places in the order of their levels.
    fn s_times<T: Num>(&self, th: &impl Fn(usize) -> T, v: &[T]) -> Vec<T> {
        match self.covtype {
            CovType::Cs | CovType::Csr => {
                let (c, d) = compound(self.covtype, th);
                // Only the covariance parameters carry derivatives.
                let sum = T::of(scaled_sum(v.iter().map(|x| x.val())));
                v.iter().map(|&x| c.mul(x) + d.mul(sum)).collect()
            }
            _ => {
                let [td, to, nd, no] = tridiagonals(self.arma(), th, &self.gaps);
                let av = tri_solve(&to, &pivots(&td, &to), v);
                tri_times(&nd, &no, &av)
            }
        }
    }

    /// log |S|.
    fn log_s<T: Num>(&self, th: &impl Fn(usize) -> T) -> T {
        let m = self.order.len();
        match self.covtype {
            CovType::Cs | CovType::Csr => {
                let (c, d) = compound(self.covtype, th);
                c.ln().mul(T::of(m as f64 - 1.0)) + (c + d.mul(T::of(m as f64))).ln()
            }
            _ => {
                let [td, to, nd, no] = tridiagonals(self.arma(), th, &self.gaps);
                let sum = |p: Vec<T>| p.into_iter().fold(T::of(0.0), |acc, x| acc + x.ln());
                sum(pivots(&nd, &no)) - sum(pivots(&td, &to))
            }
        }
    }

    /// B^-1 v, v in the caller's order of cases.
    pub(super) fn solve(&self, v: &[f64]) -> Vec<f64> {
        let w: Vec<f64> = (self.order.iter().zip(&self.root_g))
            .map(|(&a, r)| v[a] * r)
            .collect();
        let x: Vec<f64> = match self.covtype {
            CovType::Cs | CovType::Csr => {
                let (c, d) = compound(self.covtype, &|k| self.th[k]);
                let m = w.len() as f64;
                let common = c + m * d;
                if m * d <= c {
                    // A small common shift preserves sparse entries near the diagonal.
                    let shift = if d == 0.0 {
                        0.0
                    } else {
                        d / common * scaled_sum(w.iter().copied())
                    };
                    w.iter().map(|x| (x - shift) / c).collect()
                } else {
                    // Keep the part of the mean below one ulp separate before dividing by c.
                    let center = scaled_sum(w.iter().map(|x| x / m));
                    let delta = scaled_sum(w.iter().flat_map(|&x| [x, -center])) / m;
                    let level = (center + delta) / common;
                    w.iter()
                        .map(|x| ((x - center) - delta) / c + level)
                        .collect()
                }
            }
            _ => {
                let inner = tri_solve(&self.n[1], &self.n_piv, &w);
                tri_times(&self.t[0], &self.t[1], &inner)
            }
        };
        let mut out = vec![0.0; v.len()];
        for ((&a, r), x) in self.order.iter().zip(&self.root_g).zip(x) {
            out[a] = x * r;
        }
        out
    }

    /// B v (what = Value), B_s v (D1) or B_st v (D2); zero for another block's parameters.
    pub(super) fn times(&self, what: What, v: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; v.len()];
        let Some((s, t)) = self.local(what) else {
            return out;
        };
        let w: Vec<f64> = (self.order.iter().zip(&self.root_g))
            .map(|(&a, r)| v[a] / r)
            .collect();
        let x: Vec<f64> = match what {
            What::Value => self.s_times(&|k| self.th[k], &w),
            _ => {
                let wd: Vec<Dual> = w.iter().map(|&x| Dual::constant(x)).collect();
                let part = |d: Dual| if t.is_some() { d.ab } else { d.a };
                (self.s_times(&seeded(&self.th, s, t), &wd).into_iter())
                    .map(part)
                    .collect()
            }
        };
        for ((&a, r), x) in self.order.iter().zip(&self.root_g).zip(x) {
            out[a] = x / r;
        }
        out
    }

    /// tr(B^-1 B_s) (D1) or tr(B^-1 B_st) (D2).
    pub(super) fn trace(&self, what: What) -> f64 {
        match self.local(what) {
            Some((Some(s), None)) => self.log_s(&seeded(&self.th, Some(s), None)).a,
            Some((Some(s), Some(t))) => self.second(s, t),
            _ => 0.0,
        }
    }

    /// tr(B^-1 B_s B^-1 B_t) for first derivatives s and t.
    pub(super) fn trace2(&self, s: What, t: What) -> f64 {
        let (Some((Some(s), None)), Some((Some(t), None))) = (self.local(s), self.local(t)) else {
            return 0.0;
        };
        self.second(s, t) - self.log_s(&seeded(&self.th, Some(s), Some(t))).ab
    }

    /// tr(S^-1 S_st) for local parameters s and t.
    fn second(&self, s: usize, t: usize) -> f64 {
        let th = seeded(&self.th, Some(s), Some(t));
        let m = self.order.len();
        match self.covtype {
            CovType::Cs | CovType::Csr => {
                // eigenvalues c (m - 1 times) and c + m d; S_st = c_st I + d_st J has c_st and
                // c_st + m d_st in the same directions
                let (c, d) = compound(self.covtype, &th);
                let mf = m as f64;
                (mf - 1.0) * c.ab / c.v + (c.ab + mf * d.ab) / (c.v + mf * d.v)
            }
            CovType::Ar1 => {
                // S^-1 = T / sigma^2 is tridiagonal; S_st at distance d is sigma^2 rho^d's
                let entry = |d: usize| th(0).mul(th(1).pow(d)).ab;
                let sigma = self.th[0];
                let diagonal = entry(0) * self.t[0].iter().sum::<f64>();
                let beside: f64 = (self.t[1].iter().zip(&self.gaps))
                    .map(|(o, &g)| o * entry(g))
                    .sum();
                (diagonal + 2.0 * beside) / sigma
            }
            _ => {
                // For H = N^-1 and j > i, H_ij = u_i H_(i+1,j) by elimination.
                // Thus (T H)_ij = edge_i H_(i+1,j). Accumulate the upper triangle
                // against rho^(distance - 1), differentiating only the covariance.
                let u = |i: usize| -self.n[1][i] / self.n_piv[i];
                let mut diag = 1.0 / self.n_piv[m - 1];
                let mut tail = Dual::constant(0.0);
                let mut sum = Dual::constant(0.0);
                for i in (0..m - 1).rev() {
                    // Substitute N in N H = I to get the edge without dividing by rho - gamma.
                    let below = th(1).pow(self.gaps[i] - 1);
                    let phi = below.v * self.th[1];
                    let edge =
                        -self.th[0] * self.th[2] * below.v / (1.0 - phi * phi) / self.n_piv[i];
                    let row = below.mul(Dual::constant(diag) + tail);
                    sum = sum + Dual::constant(edge).mul(row);
                    tail = th(1).mul(Dual::constant(u(i))).mul(row);
                    diag = 1.0 / self.n_piv[i] + u(i) * u(i) * diag;
                }
                2.0 * th(0).mul(th(2)).mul(sum).ab
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compound_block(covtype: CovType, variance: f64, parameter: f64) -> Long {
        let m = 2048;
        Long {
            covtype,
            order: (0..m).collect(),
            root_g: vec![1.0; m],
            gaps: vec![1; m - 1],
            th: vec![variance, parameter],
            start: 0,
            t: [vec![], vec![]],
            n: [vec![], vec![]],
            n_piv: vec![],
            logdet: 0.0,
        }
    }

    #[test]
    fn compound_products_retain_the_unit_between_cancelling_terms() {
        let got = [CovType::Cs, CovType::Csr].map(|covtype| {
            let block = compound_block(covtype, 2.0, 0.25);
            let mut v = vec![0.0; block.order.len()];
            let large = 2_f64.powi(54);
            [large, -large].map(|first| {
                v[..3].copy_from_slice(&[first, 1.0, -first]);
                // At a zero entry only the common covariance times the exact sum remains.
                [What::Value, What::D1(0), What::D1(1), What::D2(0, 1)]
                    .map(|what| block.times(what, &v)[3])
            })
        });
        assert_eq!(
            got,
            [[[0.25, 0.0, 1.0, 0.0]; 2], [[0.5, 0.25, 2.0, 1.0]; 2]]
        );
    }

    fn check_compound(covtype: CovType, variance: f64, parameter: f64) {
        let block = compound_block(covtype, variance, parameter);
        let m = block.order.len();
        let (contrast, common) = match covtype {
            CovType::Cs => (variance, variance + m as f64 * parameter),
            _ => (
                variance * (1.0 - parameter),
                variance * (1.0 + (m - 1) as f64 * parameter),
            ),
        };
        for (base, step) in [(1.0, 0.0), (0.1, 0.0), (2_f64.powi(40), 2_f64.powi(-12))] {
            // Equal halves have opposite contrasts, even when the midpoint rounds to base.
            let mut v = vec![base; m];
            v[m / 2..].fill(base + step);
            let mean = base / common + (step / 2.0) / common;
            for (i, x) in block.solve(&v).into_iter().enumerate() {
                let half = (step / 2.0) / contrast;
                let expected = if i < m / 2 { mean - half } else { mean + half };
                assert!(
                    (x - expected).abs() <= 8.0 * f64::EPSILON * expected.abs(),
                    "{base} + {step}: {x} vs {expected}"
                );
            }
        }
        if parameter.abs() < f64::EPSILON {
            let mut v = vec![0.0; m];
            v[0] = 2_f64.powi(50);
            v[1] = 1.0;
            let x = block.solve(&v);
            let coupling = if covtype == CovType::Cs {
                parameter
            } else {
                variance * parameter
            };
            let shift = coupling * (v[0] + v[1]) / common;
            assert_eq!(x[1], (1.0 - shift) / contrast);
            assert_eq!(x[2], -shift / contrast);
        }
    }

    #[test]
    fn cs_keeps_the_intercept_and_small_contrasts() {
        check_compound(CovType::Cs, 2_f64.powi(-44), 1.0);
        for d in [0.0, 2_f64.powi(-70)] {
            check_compound(CovType::Cs, 1.0, d);
        }
    }

    #[test]
    fn csr_keeps_the_intercept_and_small_contrasts() {
        check_compound(CovType::Csr, 1.0, 1.0 - 2_f64.powi(-44));
        check_compound(CovType::Csr, 1.5, 1.0 - f64::EPSILON);
        for rho in [0.0, 2_f64.powi(-70)] {
            check_compound(CovType::Csr, 1.0, rho);
        }
    }

    /// Covariances evaluated directly at each observed lag.
    fn dense(arma: bool, th: &[f64], levels: &[usize]) -> Vec<Vec<f64>> {
        levels
            .iter()
            .map(|&a| {
                levels
                    .iter()
                    .map(|&b| {
                        let d = a.abs_diff(b);
                        match (d, arma) {
                            (0, _) => th[0],
                            (_, false) => th[0] * th[1].powi(d as i32),
                            (_, true) => th[0] * th[2] * th[1].powi(d as i32 - 1),
                        }
                    })
                    .collect()
            })
            .collect()
    }

    fn times(m: &[Vec<f64>], v: &[f64]) -> Vec<f64> {
        m.iter()
            .map(|row| row.iter().zip(v).map(|(a, b)| a * b).sum())
            .collect()
    }

    /// N T^-1 v and T N^-1 v agree with the dense S and S^-1 of AR1 and ARMA11 over levels with
    /// gaps, and log |N| - log |T| with log |S| (from the Cholesky factor of the dense S).
    #[test]
    fn tridiagonal_forms_match_the_dense_structure() {
        let levels = [0usize, 1, 3, 4, 7, 8, 9];
        let gaps: Vec<usize> = levels.windows(2).map(|w| w[1] - w[0]).collect();
        let v = [0.3, -1.2, 0.7, 2.0, -0.4, 1.1, 0.25];
        for (arma, th) in [
            (false, vec![2.5, 0.6]),
            (true, vec![1.7, -0.45, 0.3]),
            (true, vec![1.7, 0.0, -0.35]),
        ] {
            let at = |k: usize| th[k];
            let s = dense(arma, &th, &levels);
            let [td, to, nd, no] = tridiagonals(arma, &at, &gaps);
            let t_piv = pivots(&td, &to);
            let n_piv = pivots(&nd, &no);
            let sv = tri_times(&nd, &no, &tri_solve(&to, &t_piv, &v));
            for (a, b) in sv.iter().zip(times(&s, &v)) {
                assert!((a - b).abs() < 1e-10, "S v {arma}: {a} vs {b}");
            }
            let x = tri_times(&td, &to, &tri_solve(&no, &n_piv, &v));
            for (a, b) in times(&s, &x).iter().zip(&v) {
                assert!((a - b).abs() < 1e-10, "S S^-1 v {arma}: {a} vs {b}");
            }
            let (inv, want) = crate::mixed::cholesky_inverse(&s).expect("positive definite");
            let got: f64 = n_piv.iter().map(|p| p.ln()).sum::<f64>()
                - t_piv.iter().map(|p| p.ln()).sum::<f64>();
            assert!(
                (got - want).abs() < 1e-10,
                "log |S| {arma}: {got} vs {want}"
            );
            if arma {
                let long = Long {
                    covtype: CovType::Arma11,
                    order: (0..v.len()).collect(),
                    root_g: vec![1.0; v.len()],
                    gaps: gaps.clone(),
                    th,
                    start: 2,
                    t: [td, to],
                    n: [nd, no],
                    n_piv,
                    logdet: got,
                };
                // Contract the dense inverse with the second derivative in rho.
                let mut expected = 0.0;
                for (i, &a) in levels.iter().enumerate() {
                    for (j, &b) in levels.iter().enumerate() {
                        let d = a.abs_diff(b);
                        if d >= 3 {
                            expected += inv[i][j]
                                * long.th[0]
                                * long.th[2]
                                * ((d - 1) * (d - 2)) as f64
                                * long.th[1].powi(d as i32 - 3);
                        }
                    }
                }
                assert!((long.trace(What::D2(3, 3)) - expected).abs() < 1e-10);
                assert_eq!(long.trace(What::D2(1, 3)), 0.0);
            }
        }
    }
}
