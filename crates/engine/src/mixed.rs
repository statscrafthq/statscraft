//! MIXED: the linear mixed model y = X b + Z u + e, with V = Z G Z' + R.
//!
//! Rules (our notes from the Command Syntax Reference and the Algorithms manual, MIXED):
//! - A case is used when the dependent, every factor, covariate, subject and repeated variable
//!   is valid, its frequency weight rounds to at least 1 (it then counts that many times) and
//!   its regression weight is positive. The regression weight w scales the residual covariance:
//!   R becomes W^-1/2 R W^-1/2.
//! - The fixed design is that of UNIANOVA: one column per level combination that occurs,
//!   redundant columns found by sweeping (SINGULAR) and fixed at 0.
//! - Each RANDOM subcommand is one covariance block G_k over the columns of its effects, the
//!   same for every subject of its SUBJECT variables and independent between subjects and
//!   between subcommands. VC is a scaled identity per effect. REPEATED gives every subject of
//!   its SUBJECT variables a residual block over the sorted levels of its variables; without it
//!   R is one variance times the identity.
//! - Structures over t levels, by entry (i, j), s_k the standard deviation of a variance v_k:
//!   CSR v (1 on the diagonal, else rho); ARMA11 v (1, else gamma rho^(|i-j|-1)); TP v (1, else
//!   rho_|i-j|); CSH s_i s_j (1, else rho); ARH1 s_i s_j rho^|i-j|; TPH s_i s_j rho_|i-j|; AD1
//!   s_i s_j times the neighbour correlations between i and j; UNR s_i s_j rho_ij; HF v_i on the
//!   diagonal, else (v_i + v_j) / 2 - lambda; FA1 l_i l_j plus d on the diagonal; FAH1 the same
//!   with d_i. Variances that scale correlations stay above 0, other variances and diagonal
//!   offsets at least 0, and correlations inside (-1, 1); nothing else is constrained. A
//!   factor's loadings are shown with a positive sum.
//! - The spatial structures of REPEATED: entry (a, c) of a subject's block is v c(d), d the
//!   Euclidean distance between the SPCOORDS values of measurements a and c, c(0) = 1 and
//!   otherwise SP_POWER rho^d (0 < rho < 1), SP_EXPONENTIAL exp(-d / r), SP_GAUSSIAN
//!   exp(-d^2 / r^2), SP_SPHERICAL 1 - 3/2 d/r + 1/2 (d/r)^3 while d < r (ranges r > 0),
//!   SP_LINEAR 1 - rho d and SP_LINEARLOG 1 - rho ln d while these are above 0, else 0. A case
//!   needs valid coordinates. The rate starts where the correlation is 1/2 at the mean distance
//!   from a measurement to the nearest other one of its subject (the linear ones: at the
//!   distance farthest from 1 on their scale, so that no pair starts cut off).
//! - -2 log likelihood: ML log|V| + r'V^-1 r + n log 2 pi; REML adds log|X'V^-1 X| and has
//!   (n - p) log 2 pi, p the rank of X. The covariance parameters minimize it by Newton steps
//!   (the expected Hessian for the first SCORING iterations), halving a step that leaves the
//!   parameter space or does not improve, up to MXSTEP times.
//! - V is block diagonal over the sets of cases that no covariance links. A set of more than
//!   2000 cases (a RANDOM without SUBJECT, or crossed ones, can link all) is taken exactly in the
//!   Woodbury form of low_rank.rs. Larger REPEATED blocks use diagonal structures or the
//!   AR1, ARMA11, CS, CSR, UN_AR1, UN_CS and spatial SP_EXPONENTIAL and SP_POWER solvers in long.rs.
//! - Starting values: the residual variance s^2 of the fixed model fitted by least squares;
//!   every variance starts at s^2 / (K + 1) for K RANDOM subcommands, covariances and
//!   correlations at 0.
//! - b = (X'V^-1 X)^-1 X'V^-1 y with covariance C = (X'V^-1 X)^-1. The covariance parameters
//!   have the asymptotic covariance 2 H^-1, H the observed Hessian of -2 log likelihood.
//! - Satterthwaite: for one row l, df = 2 (l C l')^2 / (g' 2H^-1 g) with g the gradient of
//!   l C l' in the covariance parameters. For several rows, the eigenvalues d_m of L C L' give
//!   one df v_m per direction, E = sum v_m / (v_m - 2) over v_m > 2 and df = 2E / (E - q).
//!   DFMETHOD(RESIDUAL): n - rank X.
//! - DFMETHOD(KENWARDROGER), from Kenward and Roger (1997): every test uses the adjusted
//!   covariance C_A = C + 2 C [sum W_ij (Q_ij - B_i C B_j - R_ij / 4)] C, with B_i =
//!   X'V^-1 V_i V^-1 X, Q_ij = X'V^-1 V_i V^-1 V_j V^-1 X, R_ij = X'V^-1 V_ij V^-1 X and W the
//!   inverse of the expected information of the covariance parameters, as published. An F test
//!   of q rows is scaled by lambda and has m denominator df, both from A1 and A2 of the paper
//!   (Theta built with C); for one row lambda is 1 and m is 2 / A2.
//! - Each random-effects block must stay positive semidefinite (the manual's step check asks for
//!   valid covariance matrices). An unstructured block whose maximum lies where it is singular is
//!   fitted on to it in its Cholesky factor (G = L L'). For 2 H^-1 a variance at its bound 0 is
//!   left out (no standard error; the df take it as fixed; with every parameter held so, the
//!   Satterthwaite df are empty with a note), and a singular unstructured block
//!   is taken in L without the directions that leave G unchanged, mapped back by the delta
//!   method.
//! - Information criteria from -2LL: AIC + 2d, AICC + 2dn / (n - d - 1) (empty unless
//!   n > d + 1), BIC + d ln n, CAIC + d (ln n + 1); REML: n less the fixed parameters and d the covariance parameters;
//!   ML: n all cases and d both kinds.
//! - Wald intervals: variances on the log scale, correlations on the Fisher z scale, other
//!   parameters as they are.
//! - SSTYPE(1) tests each effect after those before it: the rows of X'X (with regression weights)
//!   for its columns once the columns of the earlier effects are swept out, as the sums of
//!   squares appendix builds a Type I hypothesis matrix.
//! - EMMEANS and TEST are combinations l b of the fixed effects, built as in UNIANOVA (a mean
//!   averages the cells of the other factors equally; covariates sit at their means over the
//!   cases, or at the WITH values). Each has the standard error sqrt(l C l') and its own
//!   Satterthwaite df; a row that is not estimable is left out. Pairwise comparisons adjust the
//!   significance and the interval for m comparisons (every pair, or each level against REFCAT):
//!   Bonferroni p m, Sidak 1 - (1 - p)^m. The F tests of several rows use the df rule above.
//! - Predicted random effects u = G Z'V^-1 (y - X b). A combination l_f b + l_r u (SOLUTION on
//!   RANDOM, TEST after `|`, PRED for SEPRED) has the prediction error variance
//!   d'C d + l_r G l_r' - w'V^-1 w with w = Z G l_r' and d = l_f - X'V^-1 w, the joint
//!   covariance of the mixed model equations; its Satterthwaite df takes the gradient in θ by
//!   central differences, and Kenward-Roger leaves these rows unadjusted. TEST coefficients of
//!   a RANDOM with SUBJECT go to every subject divided by the number of subjects.
//! - PRINT G shows the covariance of one subject's random effects, R that of one subject's
//!   repeated levels (without regression weights); each is left out with a warning when there is
//!   no RANDOM or REPEATED. COVB is C, CORB its correlations; a redundant parameter has 0 and no
//!   correlation.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::crosstabs::{Key, categories, distinct_keys};
use crate::descriptives::{case_weights, number};
use crate::dist::{f_p, normal_p, normal_quantile, t_p, t_quantile};
use crate::glm::{
    Data, Effect, Fit, Part, adjusted, adjusted_t, adjustment_name, combinations, covariate_note,
    covariate_values, effects_of, emmeans_l, find_effect, intercept_term, key_value_text, l_row,
    parameter_name, percent_title,
};
use crate::matrix::{Matrix, geometric_mean, symmetric_eigen};
use crate::npar_tests::text;
use crate::regression::{plain, table};
use crate::shown::{Show, Shown};
use crate::{Cell, Engine, Error, Table};
use statscraft_data::{Measure, Values, Variable};
use statscraft_syntax::{
    CovType, CustomTest, DfMethod, Emmeans, GenlinOrder, LRow, Mixed, MixedTemp, RefCat, Term,
    Value,
};

mod genlinmixed;
mod long;
mod low_rank;

/// The most cases the frequency weights may add up to: each case is held once per unit of weight.
const MOST_CASES: f64 = 5_000_000.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Variance,
    Correlation,
    /// A spatial range: above 0, its Wald interval on the log scale as for a variance.
    Positive,
    /// The rate of SP_POWER: between 0 and 1, its Wald interval on the logit scale.
    Unit,
    General,
}

/// One covariance structure over `dim` levels, its parameters at `start..start + count` of θ.
struct Block {
    covtype: CovType,
    dim: usize,
    /// VC, ID and DIAG: the parameter of each level.
    group: Vec<usize>,
    start: usize,
    count: usize,
    /// Which pairs of the block's parameters have a second derivative somewhere.
    d2: Vec<Vec<bool>>,
    /// The start of the rate parameter of a spatial structure (see `spatial_start`).
    spatial_start: f64,
    /// Coordinate units per working unit of distance and range in this residual group.
    range_unit: f64,
    /// The levels of the second factor of a Kronecker structure (1 for any other): level
    /// l1 * second + l2 pairs level l1 of the first factor with level l2 of the second.
    second: usize,
}

#[derive(Clone, Copy)]
enum What {
    Value,
    D1(usize),
    D2(usize, usize),
}

// Hold the unit fixed while differentiating. Leave headroom for products of derivatives
// and keep rho itself in the original coordinates throughout the fit.
fn power_unit(rho: f64) -> f64 {
    if rho > 0.0 && !rho.powi(4).is_normal() {
        rho
    } else {
        1.0
    }
}

/// A number carrying two first-order parts and their cross part, so that one evaluation of a
/// structure's formula gives an exact first or second derivative.
#[derive(Clone, Copy)]
struct Dual<T = f64> {
    v: T,
    a: T,
    b: T,
    ab: T,
}

impl<T> Dual<T>
where
    T: Copy + From<f64> + std::ops::Add<Output = T> + std::ops::Mul<Output = T>,
{
    fn constant(v: f64) -> Self {
        Dual {
            v: T::from(v),
            a: T::from(0.0),
            b: T::from(0.0),
            ab: T::from(0.0),
        }
    }

    /// g of the number, given g, g' and g'' at its value.
    fn chain(self, g: T, g1: T, g2: T) -> Self {
        Dual {
            v: g,
            a: g1 * self.a,
            b: g1 * self.b,
            ab: g1 * self.ab + g2 * self.a * self.b,
        }
    }

    fn product(self, o: Self) -> Self {
        Dual {
            v: self.v * o.v,
            a: self.a * o.v + self.v * o.a,
            b: self.b * o.v + self.v * o.b,
            ab: self.ab * o.v + self.a * o.b + self.b * o.a + self.v * o.ab,
        }
    }
}

/// The parameters `th` as duals seeded on s and t, without building a vector.
fn seeded(th: &[f64], s: Option<usize>, t: Option<usize>) -> impl Fn(usize) -> Dual + '_ {
    move |k: usize| Dual {
        v: th[k],
        a: f64::from(u8::from(s == Some(k))),
        b: f64::from(u8::from(t == Some(k))),
        ab: 0.0,
    }
}

/// The arithmetic the structure formulas need.
trait Num: Copy + std::ops::Add<Output = Self> + std::ops::Sub<Output = Self> {
    fn mul(self, o: Self) -> Self;
    fn sqrt(self) -> Self;
    fn exp(self) -> Self;
    fn ln(self) -> Self;
    fn log_rate(self) -> Self {
        self.ln()
    }
    fn recip(self) -> Self;
    /// The value without its derivative parts.
    fn val(self) -> f64;
    fn of(v: f64) -> Self;
    fn pow(self, k: usize) -> Self {
        (0..k).fold(Self::of(1.0), |acc, _| acc.mul(self))
    }
}

impl Num for f64 {
    fn mul(self, o: f64) -> f64 {
        self * o
    }
    fn sqrt(self) -> f64 {
        f64::sqrt(self)
    }
    fn exp(self) -> f64 {
        f64::exp(self)
    }
    fn ln(self) -> f64 {
        f64::ln(self)
    }
    fn recip(self) -> f64 {
        1.0 / self
    }
    fn val(self) -> f64 {
        self
    }
    fn of(v: f64) -> f64 {
        v
    }
}

impl<T: std::ops::Add<Output = T>> std::ops::Add for Dual<T> {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Dual {
            v: self.v + o.v,
            a: self.a + o.a,
            b: self.b + o.b,
            ab: self.ab + o.ab,
        }
    }
}

impl<T: std::ops::Sub<Output = T>> std::ops::Sub for Dual<T> {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Dual {
            v: self.v - o.v,
            a: self.a - o.a,
            b: self.b - o.b,
            ab: self.ab - o.ab,
        }
    }
}

impl Num for Dual {
    fn mul(self, o: Dual) -> Dual {
        self.product(o)
    }
    fn sqrt(self) -> Dual {
        let r = self.v.sqrt();
        // d sqrt = 1 / (2r), d2 sqrt = -1 / (4 r^3)
        let d1 = 0.5 / r;
        let d2 = -0.25 / (r * r * r);
        Dual {
            v: r,
            a: d1 * self.a,
            b: d1 * self.b,
            ab: d1 * self.ab + d2 * self.a * self.b,
        }
    }
    fn exp(self) -> Dual {
        let e = self.v.exp();
        // A remote pair can overflow d/r or its square while its correlation vanishes.
        if e == 0.0 {
            Dual::constant(0.0)
        } else {
            self.chain(e, e, e)
        }
    }
    fn ln(self) -> Dual {
        let v = self.v;
        self.chain(v.ln(), 1.0 / v, -1.0 / (v * v))
    }
    fn log_rate(self) -> Dual {
        if power_unit(self.v) == 1.0 {
            self.ln()
        } else {
            self.chain(self.v.ln(), 1.0, -1.0)
        }
    }
    fn recip(self) -> Dual {
        let v = self.v;
        self.chain(1.0 / v, -1.0 / (v * v), 2.0 / (v * v * v))
    }
    fn val(self) -> f64 {
        self.v
    }
    fn of(v: f64) -> Dual {
        Dual::constant(v)
    }
}

impl Block {
    /// `effect_of` gives the effect of each column, for VC. A structure over one level is one
    /// variance (its other parameters would enter nothing). `second` is the number of levels
    /// of the second factor of a Kronecker structure, 1 for any other.
    fn new(
        covtype: CovType,
        dim: usize,
        effect_of: Vec<usize>,
        start: usize,
        second: usize,
    ) -> Block {
        let covtype = if dim == 1 && !matches!(covtype, CovType::Vc | CovType::Diag | CovType::Un) {
            CovType::Id
        } else {
            covtype
        };
        let group = match covtype {
            CovType::Vc => effect_of,
            CovType::Id => vec![0; dim],
            CovType::UnAr1 | CovType::UnCs => Vec::new(),
            _ => (0..dim).collect(),
        };
        let t = dim;
        let count = match covtype {
            CovType::Vc | CovType::Id | CovType::Diag => group.iter().max().map_or(0, |m| m + 1),
            CovType::Un | CovType::Unr => t * (t + 1) / 2,
            CovType::Cs | CovType::Ar1 | CovType::Csr => 2,
            CovType::Arma11 => 3,
            CovType::Csh | CovType::Arh1 | CovType::Hf | CovType::Fa1 => t + 1,
            CovType::Tp => t,
            CovType::Tph | CovType::Ad1 => (2 * t).saturating_sub(1),
            CovType::Fah1 => 2 * t,
            CovType::SpPow
            | CovType::SpExp
            | CovType::SpGau
            | CovType::SpLin
            | CovType::SpLinl
            | CovType::SpSph => 2,
            // the first factor's UN, then the second's: AR1 or CS one correlation, UN all but
            // its first entry, which is 1 (the scale is in the first factor)
            CovType::UnAr1 | CovType::UnCs => {
                let n1 = t / second;
                n1 * (n1 + 1) / 2 + 1
            }
            CovType::UnUn => {
                let n1 = t / second;
                n1 * (n1 + 1) / 2 + second * (second + 1) / 2 - 1
            }
        };
        let mut block = Block {
            covtype,
            dim,
            group,
            start,
            count,
            d2: Vec::new(),
            spatial_start: 1.0,
            range_unit: 1.0,
            second,
        };
        // probe the pairs at an ordinary point inside the parameter space, so that a mixed
        // second derivative that is 0 everywhere costs nothing in the Hessian
        let point: Vec<f64> = block
            .kinds()
            .iter()
            .enumerate()
            .map(|(k, kind)| {
                let k = k as f64;
                match kind {
                    Kind::Variance => 1.3 + 0.1 * k,
                    Kind::Correlation | Kind::Unit => 0.31 + 0.6 * (k / (count as f64 + 1.0)),
                    Kind::Positive | Kind::General => 0.7 + 0.05 * k,
                }
            })
            .collect();
        let mut d2 = vec![vec![false; count]; count];
        if covtype.is_spatial() {
            // the entries depend on distances, not on levels: the variance enters linearly, the
            // rate of the linear ones too
            d2[0][1] = true;
            d2[1][0] = true;
            d2[1][1] = !matches!(covtype, CovType::SpLin | CovType::SpLinl);
        } else if matches!(covtype, CovType::UnAr1 | CovType::UnCs) {
            // Each U entry can multiply rho. Only AR lags of two or more curve in rho.
            d2[count - 1][count - 1] = covtype == CovType::UnAr1 && second >= 3;
            d2[count - 1][..count - 1].fill(true);
            for row in &mut d2[..count - 1] {
                row[count - 1] = true;
            }
        } else if block.nonlinear() {
            let at = |s: usize, t: usize, i: usize, j: usize| {
                let seeded = |k: usize| Dual {
                    v: point[k],
                    a: f64::from(u8::from(k == s)),
                    b: f64::from(u8::from(k == t)),
                    ab: 0.0,
                };
                block.formula(seeded, i, j)
            };
            // Lags 0 through 3 expose every second derivative, including ARMA11 rho twice.
            let probed = if long::structured(covtype) {
                dim.min(4)
            } else {
                dim
            };
            for i in 0..probed {
                for j in 0..=i {
                    let used: Vec<usize> = (0..count)
                        .filter(|&s| at(s, usize::MAX, i, j).a != 0.0)
                        .collect();
                    for &s in &used {
                        for &t in &used {
                            if !d2[s][t] && at(s, t, i, j).ab != 0.0 {
                                d2[s][t] = true;
                            }
                        }
                    }
                }
            }
        }
        block.d2 = d2;
        block
    }

    /// Whether the first `dim` parameters are variances whose square roots scale correlations.
    fn uses_sd(&self) -> bool {
        matches!(
            self.covtype,
            CovType::Csh | CovType::Arh1 | CovType::Tph | CovType::Ad1 | CovType::Unr
        )
    }

    /// Whether some entry depends on the parameters other than linearly.
    fn nonlinear(&self) -> bool {
        !matches!(
            self.covtype,
            CovType::Vc | CovType::Id | CovType::Diag | CovType::Un | CovType::Cs | CovType::Hf
        )
    }

    fn touches(&self, what: What) -> bool {
        let mine = |s: usize| (self.start..self.start + self.count).contains(&s);
        match what {
            What::Value => true,
            What::D1(s) => mine(s),
            What::D2(s, t) => mine(s) && mine(t) && self.d2[s - self.start][t - self.start],
        }
    }

    /// Entry (i, j) of the structure at the block's own parameters `th`.
    fn formula<T: Num>(&self, th: impl Fn(usize) -> T, i: usize, j: usize) -> T {
        let t = self.dim;
        let zero = T::of(0.0);
        let d = i.abs_diff(j);
        let same = i == j;
        // the standard deviation of level k when the first t parameters are variances
        let sd = |k: usize| th(k).sqrt();
        match self.covtype {
            CovType::Vc | CovType::Id | CovType::Diag => {
                if same {
                    th(self.group[i])
                } else {
                    zero
                }
            }
            CovType::Un => {
                let (a, b) = (i.max(j), i.min(j));
                th(a * (a + 1) / 2 + b)
            }
            CovType::Cs => {
                if same {
                    th(0) + th(1)
                } else {
                    th(1)
                }
            }
            CovType::Ar1 => th(0).mul(th(1).pow(d)),
            CovType::Csr => {
                if same {
                    th(0)
                } else {
                    th(0).mul(th(1))
                }
            }
            CovType::Arma11 => {
                if same {
                    th(0)
                } else {
                    th(0).mul(th(2)).mul(th(1).pow(d - 1))
                }
            }
            CovType::Tp => {
                if same {
                    th(0)
                } else {
                    th(0).mul(th(d))
                }
            }
            // levels as coordinates; the model passes the real distances to `spatial`
            CovType::SpPow
            | CovType::SpExp
            | CovType::SpGau
            | CovType::SpLin
            | CovType::SpLinl
            | CovType::SpSph => self.spatial(&th, d as f64),
            CovType::UnAr1 | CovType::UnCs | CovType::UnUn => {
                // (first factor level, second factor level) of i and j
                let n2 = self.second;
                let (i1, i2, j1, j2) = (i / n2, i % n2, j / n2, j % n2);
                let tri = |a: usize, b: usize| a.max(b) * (a.max(b) + 1) / 2 + a.min(b);
                let m = (t / n2) * (t / n2 + 1) / 2;
                let second = match self.covtype {
                    CovType::UnAr1 => th(m).pow(i2.abs_diff(j2)),
                    CovType::UnCs if i2 == j2 => T::of(1.0),
                    CovType::UnCs => th(m),
                    // the first entry of the second factor is 1
                    _ if i2 + j2 == 0 => T::of(1.0),
                    _ => th(m + tri(i2, j2) - 1),
                };
                th(tri(i1, j1)).mul(second)
            }
            _ if same && self.covtype != CovType::Fa1 && self.covtype != CovType::Fah1 => th(i),
            CovType::Csh => sd(i).mul(sd(j)).mul(th(t)),
            CovType::Arh1 => sd(i).mul(sd(j)).mul(th(t).pow(d)),
            CovType::Tph => sd(i).mul(sd(j)).mul(th(t + d - 1)),
            CovType::Ad1 => {
                (i.min(j)..i.max(j)).fold(sd(i).mul(sd(j)), |acc, k| acc.mul(th(t + k)))
            }
            CovType::Unr => {
                let (a, b) = (i.max(j), i.min(j));
                sd(i).mul(sd(j)).mul(th(t + a * (a - 1) / 2 + b))
            }
            CovType::Hf => (th(i) + th(j)).mul(T::of(0.5)) - th(t),
            CovType::Fa1 => {
                let shared = th(i).mul(th(j));
                if same { shared + th(t) } else { shared }
            }
            CovType::Fah1 => {
                let shared = th(i).mul(th(j));
                if same { shared + th(t + i) } else { shared }
            }
        }
    }

    /// A spatial structure at distance `d`: the variance th(0) times a correlation that falls
    /// with d at the rate th(1).
    fn spatial<T: Num>(&self, th: impl Fn(usize) -> T, d: f64) -> T {
        if d == 0.0 {
            return th(0);
        }
        let (zero, one) = (T::of(0.0), T::of(1.0));
        let r = th(1);
        let corr = match self.covtype {
            CovType::SpPow => T::of(d).mul(r.log_rate()).exp(),
            CovType::SpExp => T::of(-d).mul(r.recip()).exp(),
            CovType::SpGau => {
                let u = T::of(d).mul(r.recip());
                (zero - u.mul(u)).exp()
            }
            CovType::SpLin | CovType::SpLinl => {
                let x = if self.covtype == CovType::SpLin {
                    d
                } else {
                    d.ln()
                };
                let fall = r.mul(T::of(x));
                if fall.val() < 1.0 { one - fall } else { zero }
            }
            CovType::SpSph => {
                let u = T::of(d).mul(r.recip());
                if u.val() < 1.0 {
                    one - u.mul(T::of(1.5)) + u.pow(3).mul(T::of(0.5))
                } else {
                    zero
                }
            }
            _ => unreachable!("not a spatial structure"),
        };
        th(0).mul(corr)
    }

    /// Entry of a spatial structure or its derivative in the fitted range units.
    fn value_at(&self, th: &[f64], a: &[f64], b: &[f64], what: What) -> f64 {
        let d = distance(a, b, self.range_unit);
        let th = &th[self.start..self.start + self.count];
        match what {
            What::Value => self.spatial(|k| th[k], d),
            What::D1(s) => self.spatial(seeded(th, Some(s - self.start), None), d).a,
            What::D2(s, t) => {
                self.spatial(seeded(th, Some(s - self.start), Some(t - self.start)), d)
                    .ab
            }
        }
    }

    /// The rate parameter of SP_POWER is a base above 0 (its correlation kind keeps it below
    /// 1), the ranges are above 0; the linear ones are bounded by V alone.
    fn in_range(&self, th: &[f64]) -> bool {
        !matches!(
            self.covtype,
            CovType::SpPow | CovType::SpExp | CovType::SpGau | CovType::SpSph
        ) || th[self.start + 1] > 0.0
    }

    /// Entry (i, j) of the matrix or of a derivative, `th` the whole parameter vector.
    fn value(&self, th: &[f64], i: usize, j: usize, what: What) -> f64 {
        let th = &th[self.start..self.start + self.count];
        let one = |b: bool| f64::from(u8::from(b));
        match what {
            What::Value => self.formula(|k| th[k], i, j),
            // the linear structures in closed form, without building duals
            What::D1(s) if !self.nonlinear() => {
                let ls = s - self.start;
                match self.covtype {
                    CovType::Un => {
                        let (a, b) = (i.max(j), i.min(j));
                        one(a * (a + 1) / 2 + b == ls)
                    }
                    CovType::Cs => one(ls == 1 || i == j),
                    CovType::Hf if i == j => one(i == ls),
                    CovType::Hf => 0.5 * (one(i == ls) + one(j == ls)) - one(ls == self.dim),
                    _ => one(i == j && self.group[i] == ls),
                }
            }
            What::D2(..) if !self.nonlinear() => 0.0,
            What::D1(s) => self.formula(seeded(th, Some(s - self.start), None), i, j).a,
            What::D2(s, t) => {
                self.formula(seeded(th, Some(s - self.start), Some(t - self.start)), i, j)
                    .ab
            }
        }
    }

    fn kinds(&self) -> Vec<Kind> {
        let t = self.dim;
        // an unstructured matrix over n levels, its lower triangle by rows
        let un = |n: usize| {
            (0..n).flat_map(|a| {
                (0..=a).map(move |b| {
                    if a == b {
                        Kind::Variance
                    } else {
                        Kind::General
                    }
                })
            })
        };
        let rest = |first: Kind, n: usize, then: Kind| -> Vec<Kind> {
            let mut out = vec![first; n];
            out.resize(self.count, then);
            out
        };
        match self.covtype {
            CovType::Vc | CovType::Id | CovType::Diag => vec![Kind::Variance; self.count],
            CovType::Un => un(self.dim).collect(),
            CovType::UnAr1 | CovType::UnCs => {
                let mut out: Vec<Kind> = un(t / self.second).collect();
                out.push(Kind::Correlation);
                out
            }
            CovType::UnUn => un(t / self.second).chain(un(self.second).skip(1)).collect(),
            CovType::Cs => vec![Kind::Variance, Kind::General],
            CovType::Ar1 | CovType::Csr | CovType::Arma11 | CovType::Tp => {
                rest(Kind::Variance, 1, Kind::Correlation)
            }
            CovType::Csh | CovType::Arh1 | CovType::Tph | CovType::Ad1 | CovType::Unr => {
                rest(Kind::Variance, t, Kind::Correlation)
            }
            CovType::Hf => rest(Kind::Variance, t, Kind::General),
            CovType::Fa1 | CovType::Fah1 => rest(Kind::General, t, Kind::Variance),
            CovType::SpPow => vec![Kind::Variance, Kind::Unit],
            CovType::SpExp | CovType::SpGau | CovType::SpSph => {
                vec![Kind::Variance, Kind::Positive]
            }
            // the linear rates are not bounded at 0, so their interval stays symmetric
            CovType::SpLin | CovType::SpLinl => vec![Kind::Variance, Kind::General],
        }
    }

    fn names(&self) -> Vec<String> {
        let t = self.dim;
        let vars = || (1..=t).map(|i| format!("Var({i})"));
        let pairs = || (2..=t).flat_map(|a| (1..a).map(move |b| (a, b)));
        let lags = |prefix: &str| -> Vec<String> {
            (1..t).map(|k| format!("{prefix} rho({k})")).collect()
        };
        let loadings =
            |prefix: &'static str| (1..=t).map(move |i| format!("{prefix} loading({i})"));
        match self.covtype {
            CovType::Vc | CovType::Id => vec!["Variance".into(); self.count],
            CovType::Diag => (1..=self.count).map(|i| format!("Var({i})")).collect(),
            CovType::Un => (1..=self.dim)
                .flat_map(|a| (1..=a).map(move |b| format!("UN ({a},{b})")))
                .collect(),
            CovType::Cs => vec!["CS diagonal offset".into(), "CS covariance".into()],
            CovType::Ar1 => vec!["AR1 diagonal".into(), "AR1 rho".into()],
            CovType::Csr => vec!["CSR diagonal".into(), "CSR rho".into()],
            CovType::Arma11 => vec![
                "ARMA11 diagonal".into(),
                "ARMA11 rho".into(),
                "ARMA11 gamma".into(),
            ],
            CovType::Tp => std::iter::once("TP diagonal".to_string())
                .chain(lags("TP"))
                .collect(),
            CovType::Csh => vars().chain(["CSH rho".to_string()]).collect(),
            CovType::Arh1 => vars().chain(["ARH1 rho".to_string()]).collect(),
            CovType::Hf => vars().chain(["HF lambda".to_string()]).collect(),
            CovType::Tph => vars().chain(lags("TPH")).collect(),
            CovType::Ad1 => vars()
                .chain((1..t).map(|k| format!("Corr({},{k})", k + 1)))
                .collect(),
            CovType::Unr => vars()
                .chain(pairs().map(|(a, b)| format!("Corr({a},{b})")))
                .collect(),
            CovType::Fa1 => loadings("FA1")
                .chain(["FA1 diagonal offset".to_string()])
                .collect(),
            CovType::Fah1 => loadings("FAH1")
                .chain((1..=t).map(|i| format!("FAH1 diagonal offset({i})")))
                .collect(),
            CovType::SpPow | CovType::SpLin | CovType::SpLinl => {
                let k = self.covtype.keyword();
                vec![format!("{k} variance"), format!("{k} rho")]
            }
            CovType::SpExp | CovType::SpGau | CovType::SpSph => {
                let k = self.covtype.keyword();
                vec![format!("{k} variance"), format!("{k} range")]
            }
            CovType::UnAr1 | CovType::UnCs | CovType::UnUn => {
                let k = self.covtype.keyword();
                let n2 = self.second;
                let mut out = Vec::new();
                for a in 1..=t / n2 {
                    for b in 1..=a {
                        out.push(format!("{k} first ({a},{b})"));
                    }
                }
                if self.covtype == CovType::UnUn {
                    for a in 2..=n2 {
                        for b in 1..=a {
                            out.push(format!("{k} second ({a},{b})"));
                        }
                    }
                } else {
                    out.push(format!("{k} rho"));
                }
                out
            }
        }
    }

    /// Every variance at `variance`, correlations at 0, so that the block starts as a scaled
    /// identity; the factor loadings start at a common factor of half the variance.
    fn start_values(&self, variance: f64) -> Vec<f64> {
        let t = self.dim;
        match self.covtype {
            // lambda equal to the variances makes every covariance 0
            CovType::Hf => vec![variance; self.count],
            CovType::Arma11 => vec![variance, 0.5, 0.5],
            CovType::Fa1 | CovType::Fah1 => {
                let mut v = vec![(variance / 2.0).sqrt(); t];
                v.resize(self.count, variance / 2.0);
                v
            }
            c if c.is_spatial() => vec![variance, self.spatial_start],
            // the first factor carries the variance, the second starts as the identity
            CovType::UnUn => {
                let un = |n: usize, diagonal: f64| {
                    (0..n).flat_map(move |a| {
                        (0..=a).map(move |b| if a == b { diagonal } else { 0.0 })
                    })
                };
                un(t / self.second, variance)
                    .chain(un(self.second, 1.0).skip(1))
                    .collect()
            }
            _ => self
                .kinds()
                .iter()
                .map(|k| if *k == Kind::Variance { variance } else { 0.0 })
                .collect(),
        }
    }
}

/// ARMA11 and FAH1 over two levels have a parameter more than the matrix can tell apart; the
/// correlation of UN_AR1 and UN_CS needs two levels of their second factor.
fn too_few_levels(b: &Block, on: &str) -> Result<(), Error> {
    if matches!(b.covtype, CovType::UnAr1 | CovType::UnCs) && b.second == 1 {
        return Err(Error(format!(
            "MIXED: COVTYPE({}) needs at least 2 levels of the repeated variables, since over 1 the correlation of its second factor enters nothing",
            b.covtype.keyword()
        )));
    }
    if matches!(b.covtype, CovType::Arma11 | CovType::Fah1) && b.dim == 2 {
        return Err(Error(format!(
            "MIXED: COVTYPE({}) on {on} needs at least 3 levels, since over 2 its parameters cannot all be estimated",
            b.covtype.keyword()
        )));
    }
    Ok(())
}

/// The start of the rate parameter of a spatial structure from the positive distances within
/// subjects, `near` from each measurement to the nearest other one and `all` between every two:
/// the correlation is 1/2 at the mean of `near`, and for the linear ones at the distance of
/// `all` farthest from 1 on their own scale (d, ln d), so that no pair starts cut off. (At the
/// mean of all distances SP_GAUSSIAN can start with V close to singular.)
fn spatial_start(t: CovType, near: &[f64], all: &[f64]) -> f64 {
    if near.is_empty() {
        // every pair at one place: nothing tells the rate, R is singular and the fit says so
        return 0.5;
    }
    let mean = near.iter().sum::<f64>() / near.len() as f64;
    let farthest = |f: fn(f64) -> f64| {
        all.iter()
            .map(|d| f(*d))
            .fold(0.0_f64, |m, x| if x.abs() > m.abs() { x } else { m })
    };
    let half = 2.0_f64.ln();
    match t {
        CovType::SpPow => 0.5_f64.powf(1.0 / mean),
        CovType::SpExp => mean / half,
        CovType::SpGau => mean / half.sqrt(),
        // 1 - 3/2 u + 1/2 u^3 = 1/2 at u = 2 cos(4 pi / 9)
        CovType::SpSph => mean / (2.0 * (4.0 * std::f64::consts::PI / 9.0).cos()),
        CovType::SpLin => 0.5 / farthest(|d| d),
        CovType::SpLinl => {
            let l = farthest(f64::ln);
            if l == 0.0 { 0.5 } else { 0.5 / l }
        }
        _ => 0.0,
    }
}

/// Subtract before changing units so a large common offset cannot erase a small gap.
fn distance(a: &[f64], b: &[f64], unit: f64) -> f64 {
    let gaps = a.iter().zip(b).map(|(x, y)| {
        let d = x - y;
        if d.is_finite() {
            d / unit
        } else {
            x / unit - y / unit
        }
    });
    let squared = gaps.clone().map(|d| d * d).sum::<f64>();
    if squared.is_normal() {
        squared.sqrt()
    } else {
        gaps.fold(0.0, f64::hypot)
    }
}

fn one_level(t: CovType, on: &str) -> String {
    format!(
        "MIXED: {on} has a block of one level, so COVTYPE({}) is fitted as one variance (ID)",
        t.keyword()
    )
}

fn structure_name(t: CovType) -> &'static str {
    match t {
        CovType::Vc => "Variance Components",
        CovType::Id => "Identity",
        CovType::Diag => "Diagonal",
        CovType::Un => "Unstructured",
        CovType::Cs => "Compound Symmetry",
        CovType::Ar1 => "First-Order Autoregressive",
        CovType::Ad1 => "First-Order Ante-Dependence",
        CovType::Arh1 => "Heterogeneous First-Order Autoregressive",
        CovType::Arma11 => "ARMA(1,1)",
        CovType::Csh => "Heterogeneous Compound Symmetry",
        CovType::Csr => "Compound Symmetry: Correlation Metric",
        CovType::Fa1 => "First-Order Factor Analytic",
        CovType::Fah1 => "Heterogeneous First-Order Factor Analytic",
        CovType::Hf => "Huynh-Feldt",
        CovType::Tp => "Toeplitz",
        CovType::Tph => "Heterogeneous Toeplitz",
        CovType::Unr => "Unstructured: Correlation Metric",
        CovType::SpPow => "Spatial Power",
        CovType::SpExp => "Spatial Exponential",
        CovType::SpGau => "Spatial Gaussian",
        CovType::SpLin => "Spatial Linear",
        CovType::SpLinl => "Spatial Linear-Log",
        CovType::SpSph => "Spatial Spherical",
        CovType::UnAr1 => "Kronecker Product: Unstructured by First-Order Autoregressive",
        CovType::UnCs => "Kronecker Product: Unstructured by Compound Symmetry",
        CovType::UnUn => "Kronecker Product: Unstructured by Unstructured",
    }
}

/// The model in the form the likelihood needs.
struct Model {
    y: Vec<f64>,
    /// Taken from every y inside the likelihood when the first fixed column is the constant:
    /// y'V^-1 y of values far from 0 and close together loses every digit, and the shift moves
    /// only the intercept's coefficient, which gets it back.
    y_shift: f64,
    /// The fixed design without its redundant columns.
    x: Vec<Vec<f64>>,
    p: usize,
    ml: bool,
    /// The residual blocks first (one per GROUPING level of the repeated measures, else one),
    /// then one per RANDOM subcommand and GROUPING level of it.
    blocks: Vec<Block>,
    /// How many residual blocks lead `blocks`.
    residuals: usize,
    /// The residual block of every case when there are several, else empty.
    residual_group: Vec<usize>,
    /// For each random block: the nonzero columns of every case (none for a case of another
    /// GROUPING level) and its subject.
    nz: Vec<Vec<Vec<(usize, f64)>>>,
    subject: Vec<Vec<usize>>,
    /// For each random block of a nominal target grouped by the target: the category of the
    /// expanded rows it belongs to.
    random_category: Vec<Option<usize>>,
    /// REPEATED: the subject (within its GROUPING level) and the level of every case.
    repeated: Option<(Vec<usize>, Vec<usize>)>,
    /// A subject exceeds the dense size and shorter blocks can use the same solver.
    has_long_subject: bool,
    /// The SPCOORDS values of every case for a spatial residual structure, else empty.
    coords: Vec<Vec<f64>>,
    /// Indexed by the first case. Both grouping passes retain the order within a subject.
    spatial_lines: HashMap<usize, long::Layout>,
    /// Regression weights.
    g: Vec<f64>,
    /// How many identical copies of each row the frequency weights stand for; empty when every
    /// row stands for one. A row of f copies is one row whose x, y and z are scaled by sqrt(f)
    /// (the mean of the copies) plus f - 1 contrasts that carry only the residual: they enter
    /// the log determinant and the traces, nowhere else. V is never built at the weighted size.
    mult: Vec<f64>,
    /// Sets of cases that no covariance links: V is block diagonal over them.
    groups: Vec<Vec<usize>>,
    /// The group of every case, and for each RANDOM the cases of each subject.
    group_of: Vec<usize>,
    members: Vec<Vec<Vec<usize>>>,
    /// Original units per working unit for each covariance parameter.
    parameter_units: Vec<f64>,
    /// GENLINMIXED with a discrete distribution: R = W^-1 with no parameter.
    unit_residual: bool,
    /// GENLINMIXED with a multinomial target: R = W^-1 is a block per case instead.
    case_blocks: Option<CaseBlocks>,
    /// N of the constant of the likelihood: the cases, fewer than the rows of a multinomial
    /// target, which has a row per category but the last.
    cases: f64,
}

/// The residual blocks of a multinomial target: row a is at position `pos[a]` of the block
/// `r` of its case `case[a]`.
struct CaseBlocks {
    case: Vec<usize>,
    pos: Vec<usize>,
    r: Vec<Matrix>,
}

struct Eval {
    f: f64,
    beta: Vec<f64>,
    a_inv: Matrix,
    /// Units of the derivatives and inverse information at this evaluation.
    derivative_units: Vec<f64>,
    grad: Vec<f64>,
    hess: Matrix,
    /// X'V^-1 (dV/dθ_s) V^-1 X for each parameter.
    b: Vec<Matrix>,
    /// V^-1 of every group.
    vi: Vec<Inverse>,
    /// X'V^-1 V_s V^-1 V_t V^-1 X for s <= t (Hessian depth), and X'V^-1 V_st V^-1 X (the
    /// observed Hessian only; zero at expected depth).
    q: Vec<Vec<Matrix>>,
    r2: Vec<Vec<Matrix>>,
    /// The expected Hessian, kept beside the one asked for (Hessian depth only).
    hess_expected: Matrix,
}

impl Eval {
    fn candidate(&self, th: &[f64], step: &[f64], fraction: f64) -> Vec<f64> {
        th.iter()
            .zip(step)
            .zip(&self.derivative_units)
            .map(|((&t, &d), &unit)| {
                if unit == 1.0 {
                    t - fraction * d
                } else {
                    (-fraction * d).mul_add(unit, t)
                }
            })
            .collect()
    }
}

/// V^-1 of one group: dense, or in the Woodbury form for a group too large to form V.
enum Inverse {
    Dense(Matrix),
    LowRank(low_rank::LowRank),
}

impl Inverse {
    fn spatial(&self) -> Option<&low_rank::Spatial> {
        match self {
            Inverse::LowRank(lr) => lr.spatial.as_deref(),
            Inverse::Dense(_) => None,
        }
    }

    /// V^-1 v in the fit basis (innovations on long spatial subjects).
    fn solve(&self, v: &[f64]) -> Vec<f64> {
        match self {
            Inverse::Dense(vi) => mat_vec(vi, v),
            Inverse::LowRank(lr) => lr.solve(v),
        }
    }

    /// V^-1 m for m with a row per case of the group.
    fn solve_columns(&self, m: &Matrix) -> Matrix {
        match self {
            Inverse::Dense(vi) => product(vi, m),
            Inverse::LowRank(lr) => lr.solve_columns(m),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Depth {
    Objective,
    Hessian { expected: bool },
}

/// The inverse of a symmetric positive definite matrix and its log determinant, by Cholesky;
/// None when it is not positive definite.
pub(crate) fn cholesky_inverse(a: &Matrix) -> Option<(Matrix, f64)> {
    let n = a.len();
    let mut l = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let s = a[i][j] - (0..j).map(|k| l[i][k] * l[j][k]).sum::<f64>();
            if i == j {
                if !(s > 0.0 && s.is_finite()) {
                    return None;
                }
                l[i][i] = s.sqrt();
            } else {
                l[i][j] = s / l[j][j];
            }
        }
    }
    let logdet = 2.0 * (0..n).map(|i| l[i][i].ln()).sum::<f64>();
    let mut li = vec![vec![0.0; n]; n];
    for i in 0..n {
        let row: Vec<f64> = (0..i)
            .map(|j| -(j..i).map(|k| l[i][k] * li[k][j]).sum::<f64>() / l[i][i])
            .collect();
        li[i][..i].copy_from_slice(&row);
        li[i][i] = 1.0 / l[i][i];
    }
    let mut inv = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let v: f64 = (i..n).map(|k| li[k][i] * li[k][j]).sum();
            inv[i][j] = v;
            inv[j][i] = v;
        }
    }
    Some((inv, logdet))
}

fn mat_vec(m: &Matrix, v: &[f64]) -> Vec<f64> {
    m.iter()
        .map(|row| row.iter().zip(v).map(|(a, b)| a * b).sum())
        .collect()
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// a' b for two n x p matrices.
fn cross(a: &Matrix, b: &Matrix) -> Matrix {
    let p = a.first().map_or(0, Vec::len);
    let q = b.first().map_or(0, Vec::len);
    let mut out = vec![vec![0.0; q]; p];
    for (ra, rb) in a.iter().zip(b) {
        for (i, x) in ra.iter().enumerate() {
            if *x != 0.0 {
                for (j, y) in rb.iter().enumerate() {
                    out[i][j] += x * y;
                }
            }
        }
    }
    out
}

fn product(a: &Matrix, b: &Matrix) -> Matrix {
    let q = b.first().map_or(0, Vec::len);
    // A parameter from another covariance group gives a zero derivative here.
    if b.iter().flatten().all(|&y| y == 0.0) && a.iter().flatten().all(|x| x.is_finite()) {
        return vec![vec![0.0; q]; a.len()];
    }
    a.iter()
        .map(|row| {
            let mut out = vec![0.0; q];
            for (k, x) in row.iter().enumerate() {
                if *x != 0.0 {
                    for (o, y) in out.iter_mut().zip(&b[k]) {
                        *o += x * y;
                    }
                }
            }
            out
        })
        .collect()
}

/// tr(a b) for square a and b.
fn trace_product(a: &Matrix, b: &Matrix) -> f64 {
    (0..a.len())
        .map(|i| (0..a.len()).map(|j| a[i][j] * b[j][i]).sum::<f64>())
        .sum()
}

fn add_to(acc: &mut Matrix, m: &Matrix) {
    for (r, s) in acc.iter_mut().zip(m) {
        for (a, b) in r.iter_mut().zip(s) {
            *a += b;
        }
    }
}

impl Model {
    /// The copies of row i.
    fn copies(&self, i: usize) -> f64 {
        self.mult.get(i).copied().unwrap_or(1.0)
    }

    /// The scale of row i in the space of its mean: sqrt of its copies.
    fn root(&self, i: usize) -> f64 {
        self.copies(i).sqrt()
    }

    /// What the f - 1 contrasts of each row of `cases` add to log |V| (what = Value), to
    /// tr(V^-1 V_s) (what = D1(s)), to tr(V^-1 V_s V^-1 V_t) (what = D1(s), other = D1(t)) and
    /// to tr(V^-1 V_st) (what = D2(s, t)): they carry only the residual entry r of their own
    /// row, so each adds (f - 1) times the same expression of r and its derivatives.
    fn contrasts(&self, th: &[f64], cases: &[usize], what: What, other: Option<What>) -> f64 {
        let mut sum = 0.0;
        for &i in cases {
            let extra = self.copies(i) - 1.0;
            if extra == 0.0 {
                continue;
            }
            let r0 = self.residual_entry(th, i, i, What::Value);
            let term = match (what, other) {
                (What::Value, _) => r0.ln(),
                (w, Some(o)) => {
                    (self.residual_entry(th, i, i, w) / r0)
                        * (self.residual_entry(th, i, i, o) / r0)
                }
                (w, None) => self.residual_entry(th, i, i, w) / r0,
            };
            sum += extra * term;
        }
        sum
    }

    /// V^-1 and log |V| of a group with copies, from V = D + Z G Z' with D diagonal:
    /// V^-1 = D^-1 - D^-1 Z (I + G K)^-1 G Z' D^-1 and |V| = |D| |I + G K|, K = Z' D^-1 Z. With
    /// copies, the entries of Z G Z' are in the millions beside a D of 1, and the elimination of
    /// V itself loses the small pivots; here nothing is subtracted from anything larger than
    /// itself. None when there are no copies, R is not diagonal, or the small matrix is singular
    /// (the caller then eliminates V).
    fn woodbury(&self, th: &[f64], cases: &[usize]) -> Option<(Matrix, f64)> {
        if self.mult.is_empty() || self.repeated.is_some() || self.case_blocks.is_some() {
            return None;
        }
        let m = cases.len();
        let d: Vec<f64> = cases
            .iter()
            .map(|&i| self.residual_entry(th, i, i, What::Value))
            .collect();
        if !d.iter().all(|v| *v > 0.0 && v.is_finite()) {
            return None;
        }
        // the columns of Z of this group: (RANDOM, subject, column of its block)
        let mut at: HashMap<(usize, usize, usize), usize> = HashMap::new();
        let mut z: Vec<Vec<(usize, f64)>> = Vec::with_capacity(m);
        for &i in cases {
            let mut row = Vec::new();
            for (k, nz) in self.nz.iter().enumerate() {
                for &(col, v) in &nz[i] {
                    let next = at.len();
                    let j = *at.entry((k, self.subject[k][i], col)).or_insert(next);
                    row.push((j, v * self.root(i)));
                }
            }
            z.push(row);
        }
        let q = at.len();
        if q == 0 {
            let ld = d.iter().map(|v| v.ln()).sum();
            return Some((
                (0..m)
                    .map(|a| {
                        (0..m)
                            .map(|b| if a == b { 1.0 / d[a] } else { 0.0 })
                            .collect()
                    })
                    .collect(),
                ld,
            ));
        }
        let mut g = vec![vec![0.0; q]; q];
        for (&(k, s, c1), &j1) in &at {
            for (&(k2, s2, c2), &j2) in &at {
                if k == k2 && s == s2 {
                    g[j1][j2] = self.blocks[k + self.residuals].value(th, c1, c2, What::Value);
                }
            }
        }
        // D^-1 Z, and K = Z' D^-1 Z
        let mut dz = vec![vec![0.0; q]; m];
        for (a, row) in z.iter().enumerate() {
            for &(j, v) in row {
                dz[a][j] += v / d[a];
            }
        }
        let mut k_mat = vec![vec![0.0; q]; q];
        for (a, row) in z.iter().enumerate() {
            for &(j, v) in row {
                for (c, x) in k_mat[j].iter_mut().enumerate() {
                    *x += v * dz[a][c];
                }
            }
        }
        let mut gk = product(&g, &k_mat);
        for (j, row) in gk.iter_mut().enumerate() {
            row[j] += 1.0;
        }
        let (inv, det) = crate::matrix::inverse(&gk)?;
        if !(det > 0.0 && det.is_finite()) {
            return None;
        }
        let w = product(&inv, &g);
        let dzw = product(&dz, &w);
        let mut vi = vec![vec![0.0; m]; m];
        for a in 0..m {
            for b in 0..=a {
                let mut v = -dot(&dzw[a], &dz[b]);
                if a == b {
                    v += 1.0 / d[a];
                }
                vi[a][b] = v;
                vi[b][a] = v;
            }
        }
        let ld = d.iter().map(|v| v.ln()).sum::<f64>() + det.ln();
        Some((vi, ld))
    }

    /// Residual in the same coordinates as the inverse, with the fitted intercept
    /// either centered (objective) or back in response units (derivatives and output).
    fn fit_residual(
        &self,
        vi: &Inverse,
        cases: &[usize],
        beta: &[f64],
        centered: bool,
    ) -> Vec<f64> {
        if let Some(data) = vi.spatial() {
            let mut b = beta.to_vec();
            if !centered && self.y_shift != 0.0 {
                b[0] -= self.y_shift;
            }
            return data
                .y
                .iter()
                .zip(&data.x)
                .map(|(y, x)| y - dot(x, &b))
                .collect();
        }
        let shift = if centered { self.y_shift } else { 0.0 };
        cases
            .iter()
            .map(|&i| (self.y[i] - shift - dot(&self.x[i], beta)) * self.root(i))
            .collect()
    }

    /// R q over one group, taking q back from the fit basis. R links only the cases of one
    /// REPEATED subject (or the rows of one case of a multinomial target), so the sum runs over
    /// those alone, not over the whole group.
    fn residual_times(&self, th: &[f64], cases: &[usize], vi: &Inverse, q: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; cases.len()];
        let mut apply = |places: &[usize], block: Option<&long::Long>| {
            if let Some(block) = block {
                let v: Vec<f64> = places.iter().map(|&a| q[a]).collect();
                for (&a, x) in places.iter().zip(block.residual(&v)) {
                    out[a] = x;
                }
            } else {
                for &a in places {
                    out[a] = places
                        .iter()
                        .map(|&b| self.residual_entry(th, cases[a], cases[b], What::Value) * q[b])
                        .sum();
                }
            }
        };
        if let Inverse::LowRank(lr) = vi
            && let Some(parts) = lr.residual_parts()
        {
            for (places, block) in parts {
                apply(places, block);
            }
            return out;
        }
        let key = |i: usize| match (&self.case_blocks, &self.repeated) {
            (Some(b), _) => b.case[i],
            (None, Some((subject, _))) => subject[i],
            (None, None) => i,
        };
        let mut linked: HashMap<usize, Vec<usize>> = HashMap::new();
        for (a, &i) in cases.iter().enumerate() {
            linked.entry(key(i)).or_default().push(a);
        }
        for places in linked.values() {
            apply(places, None);
        }
        out
    }

    fn residual_block(&self, case: usize) -> &Block {
        &self.blocks[self.residual_group.get(case).copied().unwrap_or(0)]
    }

    /// Entry (a, c) of R, or of its derivative.
    fn residual_entry(&self, th: &[f64], a: usize, c: usize, what: What) -> f64 {
        if let Some(b) = &self.case_blocks {
            return if b.case[a] == b.case[c] && matches!(what, What::Value) {
                b.r[b.case[a]][b.pos[a]][b.pos[c]]
            } else {
                0.0
            };
        }
        if self.unit_residual {
            return if a == c && matches!(what, What::Value) {
                1.0 / self.g[a]
            } else {
                0.0
            };
        }
        // cases of different GROUPING levels are never in one subject, so a's block is c's
        let residual = self.residual_block(a);
        if !residual.touches(what) {
            return 0.0;
        }
        let at = match &self.repeated {
            Some((subject, level)) => (subject[a] == subject[c]).then(|| (level[a], level[c])),
            None => (a == c).then_some((0, 0)),
        };
        at.map_or(0.0, |(i, j)| {
            let v = if residual.covtype.is_spatial() {
                residual.value_at(th, &self.coords[a], &self.coords[c], what)
            } else {
                residual.value(th, i, j, what)
            };
            v / geometric_mean(self.g[a], self.g[c])
        })
    }

    /// Entry (a, c) of V = Z G Z' + R, or of its derivative.
    fn entry(&self, th: &[f64], a: usize, c: usize, what: What) -> f64 {
        self.base_entry(th, a, c, what, &[])
    }

    /// Entry (a, c) of V, or of its derivative, without the RANDOM subcommands in `low`.
    fn base_entry(&self, th: &[f64], a: usize, c: usize, what: What, low: &[bool]) -> f64 {
        let mut v = self.residual_entry(th, a, c, what);
        let scale = self.root(a) * self.root(c);
        for (k, block) in self.blocks[self.residuals..].iter().enumerate() {
            if low.get(k).copied().unwrap_or(false)
                || !block.touches(what)
                || self.subject[k][a] != self.subject[k][c]
            {
                continue;
            }
            for &(u, za) in &self.nz[k][a] {
                for &(w, zc) in &self.nz[k][c] {
                    v += scale * za * zc * block.value(th, u, w, what);
                }
            }
        }
        v
    }

    fn matrix(&self, cases: &[usize], th: &[f64], what: What) -> Matrix {
        let n = cases.len();
        let mut m = vec![vec![0.0; n]; n];
        for i in 0..n {
            for j in 0..=i {
                let v = self.entry(th, cases[i], cases[j], what);
                m[i][j] = v;
                m[j][i] = v;
            }
        }
        m
    }

    fn valid(&self, th: &[f64]) -> bool {
        // G is the covariance matrix of the random effects, so each of its blocks must be
        // positive semidefinite (to rounding), though V = R + Z G Z' can stay positive definite
        // without it; with the residual fixed at W^-1 (GENLINMIXED) the weights also change
        // between outer iterations, and V would not stay positive definite for the new ones.
        if self.blocks.iter().skip(self.residuals).any(|b| {
            let g: Matrix = (0..b.dim)
                .map(|i| (0..b.dim).map(|j| b.value(th, i, j, What::Value)).collect())
                .collect();
            let scale = g.iter().flatten().fold(0.0_f64, |m, v| m.max(v.abs()));
            symmetric_eigen(&g)
                .iter()
                .any(|(e, _)| *e < -1e-10 * scale.max(f64::MIN_POSITIVE))
        }) {
            return false;
        }
        self.blocks.iter().all(|b| {
            b.kinds()
                .iter()
                .zip(&th[b.start..b.start + b.count])
                .all(|(k, v)| match k {
                    // a standard deviation of 0 has no derivative
                    Kind::Variance if b.uses_sd() => *v > 0.0,
                    Kind::Variance => *v >= 0.0,
                    Kind::Correlation => v.abs() < 1.0,
                    Kind::Unit => *v > 0.0 && *v < 1.0,
                    Kind::Positive => *v > 0.0,
                    Kind::General => v.is_finite(),
                })
                && b.in_range(th)
        })
    }

    fn start_values(&self, share: f64, command: &Mixed) -> Vec<f64> {
        let mut th: Vec<_> = self
            .blocks
            .iter()
            .flat_map(|b| b.start_values(share))
            .collect();
        let mut arma = self.blocks[..self.residuals]
            .iter()
            .filter(|b| b.covtype == CovType::Arma11)
            .peekable();
        if command.mxiter == 0 || arma.peek().is_none() {
            return th;
        }
        // At gamma zero rho is unidentified. Compare both signs before taking a step.
        let objective = |t: &[f64]| {
            self.evaluate(t, Depth::Objective)
                .map(|e| e.f)
                .filter(|f| f.is_finite())
        };
        let mut best = objective(&th);
        for b in arma {
            let pair = b.start + 1..b.start + 3;
            th[pair.clone()].fill(-0.5);
            if let Some(f) = objective(&th)
                && best.is_none_or(|old| f < old)
            {
                best = Some(f);
            } else {
                th[pair].fill(0.5);
            }
        }
        th
    }

    /// The parameters that are variances (not standard deviations) and so stay at or above 0.
    fn non_negative(&self) -> Vec<bool> {
        let mut out = vec![false; self.parameter_units.len()];
        for b in &self.blocks {
            // only a block of variances alone: a variance of 0 beside covariances that are not
            // would leave the matrix without a positive definite value
            if b.uses_sd() || !b.kinds().iter().all(|k| matches!(k, Kind::Variance)) {
                continue;
            }
            for flag in &mut out[b.start..b.start + b.count] {
                *flag = true;
            }
        }
        out
    }

    fn block_of(&self, s: usize) -> usize {
        self.blocks
            .iter()
            .position(|b| (b.start..b.start + b.count).contains(&s))
            .expect("a parameter of a block")
    }

    fn parameter_change(&self, old: &[f64], new: &[f64], relative: bool) -> f64 {
        old.iter()
            .zip(new)
            .zip(&self.parameter_units)
            .map(|((&a, &b), &unit)| {
                let d = (b - a).abs();
                if relative {
                    d / if a == 0.0 { 1.0 } else { a.abs() }
                } else {
                    // The endpoints can exceed the numeric range even when their difference fits.
                    d * unit
                }
            })
            .fold(0.0, f64::max)
    }

    /// -2 log likelihood at θ, with its derivatives as deep as asked; None where V is not
    /// positive definite.
    fn evaluate(&self, th: &[f64], depth: Depth) -> Option<Eval> {
        let p = self.p;
        let n = self.cases;
        let mut logdet = 0.0;
        let mut a = vec![vec![0.0; p]; p];
        let mut c = vec![0.0; p];
        let mut vis = Vec::with_capacity(self.groups.len());
        let mut us = Vec::with_capacity(self.groups.len());
        for cases in &self.groups {
            let (vi, ld) = if cases.len() > LARGEST_GROUP
                || self.nz.is_empty() && self.prefer_structured(cases[0], cases.len())
            {
                let lr = self.low_rank(th, cases)?;
                let ld = lr.logdet;
                (Inverse::LowRank(lr), ld)
            } else {
                let (vi, ld) = match self.woodbury(th, cases) {
                    Some(done) => done,
                    None => cholesky_inverse(&self.matrix(cases, th, What::Value))?,
                };
                (Inverse::Dense(vi), ld)
            };
            logdet += ld + self.contrasts(th, cases, What::Value, None);
            let (xb, yb): (Matrix, Vec<f64>);
            let (x, y) = if let Some(data) = vi.spatial() {
                (&data.x, &data.y)
            } else {
                xb = cases
                    .iter()
                    .map(|&i| self.x[i].iter().map(|x| x * self.root(i)).collect())
                    .collect();
                yb = cases
                    .iter()
                    .map(|&i| (self.y[i] - self.y_shift) * self.root(i))
                    .collect();
                (&xb, &yb)
            };
            let u = vi.solve_columns(x);
            add_to(&mut a, &cross(x, &u));
            for (j, cj) in c.iter_mut().enumerate() {
                *cj += u.iter().zip(y).map(|(row, y)| row[j] * y).sum::<f64>();
            }
            vis.push(vi);
            us.push(u);
        }
        let (a_inv, log_a) = if p > 0 {
            cholesky_inverse(&a)?
        } else {
            (Vec::new(), 0.0)
        };
        let mut beta = mat_vec(&a_inv, &c);
        // (y - X b)' V^-1 (y - X b) from the residuals: y'V^-1 y - c'b subtracts two numbers of
        // the size of N and loses the digits that matter once the weights add up to millions
        let mut rvr = 0.0;
        for (cases, vi) in self.groups.iter().zip(&vis) {
            let r = self.fit_residual(vi, cases, &beta, true);
            rvr += dot(&r, &vi.solve(&r));
        }
        if self.y_shift != 0.0 && !beta.is_empty() {
            beta[0] += self.y_shift;
        }
        let two_pi = (2.0 * std::f64::consts::PI).ln();
        let f = if self.ml {
            logdet + rvr + n * two_pi
        } else {
            logdet + rvr + log_a + (n - p as f64) * two_pi
        };
        let k = self.parameter_units.len();
        let mut out = Eval {
            f,
            beta,
            a_inv,
            derivative_units: Vec::new(),
            grad: Vec::new(),
            hess: Vec::new(),
            b: Vec::new(),
            vi: Vec::new(),
            q: Vec::new(),
            r2: Vec::new(),
            hess_expected: Vec::new(),
        };
        if depth == Depth::Objective {
            out.vi = vis;
            return Some(out);
        }
        out.derivative_units = vec![1.0; k];
        for b in &self.blocks[..self.residuals] {
            if b.covtype == CovType::SpPow {
                let s = b.start + 1;
                out.derivative_units[s] = power_unit(th[s]);
            }
        }
        let hessian = matches!(depth, Depth::Hessian { .. });
        let mut tr = vec![0.0; k];
        let mut qvq = vec![0.0; k];
        let mut b = vec![vec![vec![0.0; p]; p]; k];
        let mut h = vec![vec![0.0; p]; k];
        let mut t1 = vec![vec![0.0; k]; k];
        let mut t2 = vec![vec![vec![vec![0.0; p]; p]; k]; k];
        let mut avia = vec![vec![0.0; k]; k];
        let mut tr2 = vec![vec![0.0; k]; k];
        let mut qv2q = vec![vec![0.0; k]; k];
        let mut uv2u = vec![vec![vec![vec![0.0; p]; p]; k]; k];
        let mut active: Vec<_> = (0..k).collect();
        let mut present = vec![true; self.blocks.len()];
        for (gi, cases) in self.groups.iter().enumerate() {
            let vi = &vis[gi];
            let u = &us[gi];
            let r = self.fit_residual(vi, cases, &out.beta, false);
            let q = vi.solve(&r);
            // A random effect can link several residual groups. Fixed effects still couple the final Hessian.
            if self.residuals > 1 || self.nz.len() > 1 {
                if self.residuals > 1 {
                    present[..self.residuals].fill(false);
                    for &case in cases {
                        present[self.residual_group[case]] = true;
                    }
                }
                for (used, nz) in present[self.residuals..].iter_mut().zip(&self.nz) {
                    *used = cases.iter().any(|&case| !nz[case].is_empty());
                }
                active.clear();
                for (block, &used) in self.blocks.iter().zip(&present) {
                    if used {
                        active.extend(block.start..block.start + block.count);
                    }
                }
            }
            // V^-1 V_s of a dense group; V_s itself in the Woodbury form
            let mut ws = Vec::new();
            let mut lows = Vec::new();
            let mut ds = Vec::new();
            let mut es = Vec::new();
            let mut avs = Vec::new();
            let mut vias = Vec::new();
            for &s in &active {
                let (trace, a_s, d_s) = match vi {
                    Inverse::Dense(vi) => {
                        let dv = self.matrix(cases, th, What::D1(s));
                        let trace = trace_product(vi, &dv);
                        let a_s = mat_vec(&dv, &q);
                        let d_s = product(&dv, u);
                        if hessian {
                            ws.push(product(vi, &dv));
                        }
                        (trace, a_s, d_s)
                    }
                    Inverse::LowRank(lr) => {
                        let dv = self.derivative(lr, th, cases, What::D1(s));
                        let trace = lr.trace(&dv);
                        let a_s = lr.apply(&dv, &q);
                        let d_s = lr.apply_columns(&dv, u);
                        if hessian {
                            lows.push(dv);
                        }
                        (trace, a_s, d_s)
                    }
                };
                tr[s] += trace + self.contrasts(th, cases, What::D1(s), None);
                qvq[s] += dot(&q, &a_s);
                add_to(&mut b[s], &cross(u, &d_s));
                for (j, hj) in h[s].iter_mut().enumerate() {
                    *hj += u.iter().zip(&a_s).map(|(row, x)| row[j] * x).sum::<f64>();
                }
                if hessian {
                    es.push(vi.solve_columns(&d_s));
                    vias.push(vi.solve(&a_s));
                    ds.push(d_s);
                    avs.push(a_s);
                }
            }
            if !hessian {
                continue;
            }
            for (i, &s) in active.iter().enumerate() {
                for (j, &t) in active.iter().enumerate().skip(i) {
                    let pair = match vi {
                        Inverse::Dense(_) => trace_product(&ws[i], &ws[j]),
                        Inverse::LowRank(lr) => lr.trace2(&lows[i], &lows[j]),
                    };
                    t1[s][t] += pair + self.contrasts(th, cases, What::D1(s), Some(What::D1(t)));
                    add_to(&mut t2[s][t], &cross(&ds[i], &es[j]));
                    avia[s][t] += dot(&avs[i], &vias[j]);
                    // the expected Hessian has no second derivatives of V
                    if depth == (Depth::Hessian { expected: false })
                        && self.blocks[self.block_of(s)].touches(What::D2(s, t))
                    {
                        let what = What::D2(s, t);
                        let (trace, qv, uvu) = match vi {
                            Inverse::Dense(vi) => {
                                let dv2 = self.matrix(cases, th, what);
                                (
                                    trace_product(vi, &dv2),
                                    dot(&q, &mat_vec(&dv2, &q)),
                                    cross(u, &product(&dv2, u)),
                                )
                            }
                            Inverse::LowRank(lr) => {
                                let dv2 = self.derivative(lr, th, cases, what);
                                (
                                    lr.trace(&dv2),
                                    dot(&q, &lr.apply(&dv2, &q)),
                                    cross(u, &lr.apply_columns(&dv2, u)),
                                )
                            }
                        };
                        tr2[s][t] += trace + self.contrasts(th, cases, what, None);
                        qv2q[s][t] += qv;
                        add_to(&mut uv2u[s][t], &uvu);
                    }
                }
            }
        }
        let ai = &out.a_inv;
        let tr_ai = |m: &Matrix| trace_product(ai, m);
        out.grad = (0..k)
            .map(|s| tr[s] - qvq[s] - if self.ml { 0.0 } else { tr_ai(&b[s]) })
            .collect();
        if let Depth::Hessian { expected } = depth {
            let mut hm = vec![vec![0.0; k]; k];
            let mut he = vec![vec![0.0; k]; k];
            let aib: Vec<Matrix> = b.iter().map(|bs| product(ai, bs)).collect();
            for s in 0..k {
                for t in s..k {
                    let bb = trace_product(&aib[s], &aib[t]);
                    let ex = if self.ml {
                        t1[s][t]
                    } else {
                        t1[s][t] - 2.0 * tr_ai(&t2[s][t]) + bb
                    };
                    he[s][t] = ex;
                    he[t][s] = ex;
                    let v = if expected {
                        ex
                    } else {
                        let ml = -t1[s][t]
                            + tr2[s][t]
                            + 2.0 * (avia[s][t] - dot(&h[s], &mat_vec(ai, &h[t])))
                            - qv2q[s][t];
                        if self.ml {
                            ml
                        } else {
                            ml - bb + 2.0 * tr_ai(&t2[s][t]) - tr_ai(&uv2u[s][t])
                        }
                    };
                    hm[s][t] = v;
                    hm[t][s] = v;
                }
            }
            out.hess = hm;
            out.hess_expected = he;
            out.q = t2;
            out.r2 = uv2u;
        }
        out.b = b;
        out.vi = vis;
        Some(out)
    }

    /// l C l' and its gradient in θ, for l in the reduced fixed coordinates.
    fn variance_and_gradient(&self, e: &Eval, l: &[f64]) -> (f64, Vec<f64>) {
        let cl = mat_vec(&e.a_inv, l);
        let var = dot(l, &cl);
        let grad = e.b.iter().map(|b| dot(&cl, &mat_vec(b, &cl))).collect();
        (var, grad)
    }
}

/// Solves a x = b for symmetric positive definite a; None otherwise.
fn solve_pd(a: &Matrix, b: &[f64]) -> Option<Vec<f64>> {
    cholesky_inverse(a).map(|(inv, _)| mat_vec(&inv, b))
}

/// Leaves out of a random effects fit the columns that `used` rejects, and any effect left
/// without a column; returns the new place of every old column. Only the effects and the column
/// count of such a fit are read afterwards.
fn keep_columns(fit: &mut Fit, used: &dyn Fn(usize) -> bool) -> Vec<Option<usize>> {
    let mut at = vec![None; fit.p];
    let mut next = 0;
    for e in &mut fit.effects {
        let start = e.start;
        let cells = std::mem::take(&mut e.cells);
        e.start = next;
        for (c, cell) in cells.into_iter().enumerate() {
            if used(start + c) {
                at[start + c] = Some(next);
                e.cells.push(cell);
                next += 1;
            }
        }
    }
    fit.effects.retain(|e| !e.cells.is_empty());
    fit.p = next;
    at
}

/// Indices of the distinct value combinations of `columns` over `rows`, in ascending order.
fn index_by(rows: &[usize], columns: &[&Vec<Option<Key>>]) -> (Vec<usize>, Vec<Vec<usize>>) {
    let key = |k: usize| -> Vec<&Key> {
        columns
            .iter()
            .map(|col| col[k].as_ref().expect("valid"))
            .collect()
    };
    let compare = |a: &Vec<&Key>, b: &Vec<&Key>| {
        a.iter()
            .zip(b)
            .map(|(x, y)| x.compare(y))
            .find(|o| o.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    };
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&a, &b| compare(&key(rows[a]), &key(rows[b])));
    let mut index = vec![0; rows.len()];
    let mut first: Vec<Vec<usize>> = Vec::new();
    for (pos, &i) in order.iter().enumerate() {
        if pos > 0 && compare(&key(rows[order[pos - 1]]), &key(rows[i])).is_ne() || pos == 0 {
            first.push(Vec::new());
        }
        index[i] = first.len() - 1;
        first.last_mut().expect("a level").push(i);
    }
    (index, first)
}

fn find(parent: &mut [usize], i: usize) -> usize {
    let mut r = i;
    while parent[r] != r {
        r = parent[r];
    }
    let mut i = i;
    while parent[i] != r {
        let next = parent[i];
        parent[i] = r;
        i = next;
    }
    r
}

/// Satterthwaite degrees of freedom of one direction: 2 (l C l')^2 / (g' Σ g).
fn satterthwaite(var: f64, grad: &[f64], sigma: Option<&Matrix>) -> f64 {
    let Some(sigma) = sigma else {
        return f64::NAN;
    };
    let denominator = dot(grad, &mat_vec(sigma, grad));
    if denominator > 0.0 {
        2.0 * var * var / denominator
    } else {
        f64::NAN
    }
}

/// Whether every covariance parameter is held at its bound 0: 2 H^-1 leaves them all out, so
/// Satterthwaite's df have no estimated covariance parameter to come from.
fn all_held(sigma: Option<&Matrix>) -> bool {
    sigma.is_some_and(|s| !s.is_empty() && s.iter().flatten().all(|v| *v == 0.0))
}

/// The note of the fixed-effects tables when `all_held` leaves their df empty.
const HELD_NOTE: &str = " The degrees of freedom are empty: every covariance parameter is held at its bound 0, which leaves none estimated for Satterthwaite's method.";

/// Why a standard error or df is empty, None when both are defined; `sigma`: the covariance of
/// the covariance parameters for Satterthwaite's df, unless `kr` gives the df.
fn empty_reason(
    se: f64,
    df: f64,
    residual_df: Option<f64>,
    sigma: Option<&Matrix>,
    kr: bool,
) -> Option<&'static str> {
    if !se.is_finite() {
        Some("the variance of an estimate is not defined at the fitted covariance parameters")
    } else if df.is_finite() && df > 0.0 {
        None
    } else if residual_df.is_some() {
        Some("the residual has no degrees of freedom")
    } else if !kr && all_held(sigma) {
        Some(
            "every covariance parameter is held at its bound 0, so the degrees of freedom are not defined",
        )
    } else if !kr && sigma.is_none() {
        Some(
            "the Hessian of the covariance parameters is not positive definite, so the degrees of freedom are not defined",
        )
    } else {
        Some(
            "the degrees of freedom of an estimate are not defined at the fitted covariance parameters",
        )
    }
}

/// Kenward-Roger: the adjusted covariance of the fixed effects and the covariance W of the
/// covariance parameters it was built with.
struct Kr {
    phi_a: Matrix,
    w: Matrix,
    /// Phi B_i Phi for each covariance parameter.
    pbp: Vec<Matrix>,
}

impl Kr {
    /// Phi_A = Phi + 2 Phi [sum W_ij (Q_ij - P_i Phi P_j - R_ij / 4)] Phi, P_i = -B_i; None
    /// when Phi_A is not positive definite.
    fn new(e: &Eval, w: Matrix) -> Option<Kr> {
        let phi = &e.a_inv;
        let p = phi.len();
        let b_phi: Vec<Matrix> = e.b.iter().map(|b| product(b, phi)).collect();
        let mut s = vec![vec![0.0; p]; p];
        for (i, wi) in w.iter().enumerate() {
            for (j, &wij) in wi.iter().enumerate() {
                if wij == 0.0 {
                    continue;
                }
                let (lo, hi) = (i.min(j), i.max(j));
                let q = &e.q[lo][hi];
                let r = &e.r2[lo][hi];
                let pp = product(&b_phi[i], &e.b[j]);
                for a in 0..p {
                    for c in 0..p {
                        // Q_ji is the transpose of Q_ij
                        let qv = if i <= j { q[a][c] } else { q[c][a] };
                        s[a][c] += wij * (qv - pp[a][c] - 0.25 * r[a][c]);
                    }
                }
            }
        }
        let mut phi_a = product(&product(phi, &s), phi);
        for (row, base) in phi_a.iter_mut().zip(phi) {
            for (v, b) in row.iter_mut().zip(base) {
                *v = b + 2.0 * *v;
            }
        }
        cholesky_inverse(&phi_a)?;
        let pbp = b_phi.iter().map(|bp| product(phi, bp)).collect();
        Some(Kr { phi_a, w, pbp })
    }

    /// The denominator df and the scale lambda of the F test of the full-rank rows `l`.
    fn df_and_scale(&self, e: &Eval, l: &Matrix) -> (f64, f64) {
        let phi = &e.a_inv;
        let rows = l.len() as f64;
        let lpl: Matrix = l
            .iter()
            .map(|x| l.iter().map(|y| dot(x, &mat_vec(phi, y))).collect())
            .collect();
        let Some((inv, _)) = cholesky_inverse(&lpl) else {
            return (f64::NAN, 1.0);
        };
        // Theta = L' (L Phi L')^-1 L, then M_i = Theta Phi B_i Phi
        let theta = product(&product(&crate::matrix::transpose(l), &inv), l);
        let m: Vec<Matrix> = self.pbp.iter().map(|x| product(&theta, x)).collect();
        let tr: Vec<f64> = m
            .iter()
            .map(|mi| (0..mi.len()).map(|a| mi[a][a]).sum())
            .collect();
        let (mut a1, mut a2) = (0.0, 0.0);
        for i in 0..m.len() {
            for j in 0..m.len() {
                a1 += self.w[i][j] * tr[i] * tr[j];
                a2 += self.w[i][j] * trace_product(&m[i], &m[j]);
            }
        }
        let b = (a1 + 6.0 * a2) / (2.0 * rows);
        let g = ((rows + 1.0) * a1 - (rows + 4.0) * a2) / ((rows + 2.0) * a2);
        let den = 3.0 * rows + 2.0 * (1.0 - g);
        let (c1, c2, c3) = (g / den, (rows - g) / den, (rows + 2.0 - g) / den);
        if l.len() == 1 {
            // one row: A1 = A2, lambda is 1 and m is 2 / A2
            return (if a2 > 0.0 { 2.0 / a2 } else { f64::NAN }, 1.0);
        }
        if a2 >= rows {
            // E(F) would not be positive: the expansion does not hold
            return (f64::NAN, 1.0);
        }
        let e_star = 1.0 / (1.0 - a2 / rows);
        let v_star = 2.0 / rows * (1.0 + c1 * b) / ((1.0 - c2 * b).powi(2) * (1.0 - c3 * b));
        let rho = v_star / (2.0 * e_star * e_star);
        let m_df = 4.0 + (rows + 2.0) / (rows * rho - 1.0);
        let lambda = m_df / (e_star * (m_df - 2.0));
        if m_df.is_finite() && m_df > 2.0 && lambda.is_finite() && lambda > 0.0 {
            (m_df, lambda)
        } else {
            (f64::NAN, 1.0)
        }
    }
}

/// The eigenvalues and eigenvectors of L C L' that carry a direction: the largest, as many as
/// the rank of its correlation form (its eigenvalues above 1e-8 of the largest).
fn directions(lcl: &Matrix) -> Vec<(f64, Vec<f64>)> {
    let pairs = symmetric_eigen(lcl);
    // the rank is judged on the correlation form of L C L', so a row about a covariate in large
    // or small units is not taken for a dependent one; the directions stay those of L C L'
    let d: Vec<f64> = (0..lcl.len())
        .map(|i| {
            let v = lcl[i][i].abs().sqrt();
            if v > 0.0 && v.is_finite() { v } else { 1.0 }
        })
        .collect();
    let scaled: Matrix = lcl
        .iter()
        .enumerate()
        .map(|(i, row)| {
            row.iter()
                .enumerate()
                .map(|(j, v)| v / (d[i] * d[j]))
                .collect()
        })
        .collect();
    let values = symmetric_eigen(&scaled);
    let top = values.first().map_or(0.0, |p| p.0);
    let rank = values
        .iter()
        .filter(|(v, _)| top > 0.0 && *v > 1e-8 * top)
        .count();
    pairs
        .into_iter()
        .take(rank)
        .filter(|(v, _)| *v > 0.0)
        .collect()
}

/// The df of an F test from the Satterthwaite df of each direction: E = sum v / (v - 2) over
/// v > 2 and df = 2E / (E - q), defined when E > q.
fn combined_df(nus: &[f64]) -> f64 {
    let q = nus.len() as f64;
    if nus.len() == 1 {
        return nus[0];
    }
    let big_e: f64 = nus
        .iter()
        .filter(|v| **v > 2.0)
        .map(|v| v / (v - 2.0))
        .sum();
    if big_e > q {
        2.0 * big_e / (big_e - q)
    } else {
        f64::NAN
    }
}

/// Inference on combinations of the fixed effects, l in the reduced fixed coordinates.
struct Infer<'a> {
    model: &'a Model,
    e: &'a Eval,
    sigma: Option<&'a Matrix>,
    /// DFMETHOD(RESIDUAL): n - rank X for every test; Satterthwaite otherwise.
    residual_df: Option<f64>,
    kr: Option<Kr>,
    /// GENLINMIXED COVB=ROBUST: the sandwich covariance; the df stay those of C.
    robust: Option<Matrix>,
}

impl Infer<'_> {
    /// The covariance of the fixed effects that the tests use: Kenward-Roger's adjusted one,
    /// the robust one or C.
    fn cov(&self) -> &Matrix {
        match (&self.kr, &self.robust) {
            (Some(k), _) => &k.phi_a,
            (None, Some(r)) => r,
            (None, None) => &self.e.a_inv,
        }
    }

    /// Why the standard error or the df of an estimate (and with them its interval and test)
    /// is empty; None when both are defined.
    fn empty_reason(&self, se: f64, df: f64) -> Option<&'static str> {
        empty_reason(se, df, self.residual_df, self.sigma, self.kr.is_some())
    }

    /// l b with its standard error and degrees of freedom.
    fn estimate(&self, l: &[f64]) -> (f64, f64, f64) {
        let b = dot(l, &self.e.beta);
        if let Some(kr) = &self.kr {
            // for one row the method's df is 2 / A2: Satterthwaite's with W
            let var = dot(l, &mat_vec(&kr.phi_a, l));
            let (var0, grad) = self.model.variance_and_gradient(self.e, l);
            return (b, var.sqrt(), satterthwaite(var0, &grad, Some(&kr.w)));
        }
        let (var, grad) = self.model.variance_and_gradient(self.e, l);
        let df = self
            .residual_df
            .unwrap_or_else(|| satterthwaite(var, &grad, self.sigma));
        let var = match &self.robust {
            Some(r) => dot(l, &mat_vec(r, l)),
            None => var,
        };
        (b, var.sqrt(), df)
    }

    /// The F test of L b = a: the rank q of L C L', the denominator df and F; None when q is 0.
    fn f_test(&self, l: &Matrix, a: &[f64]) -> Option<(usize, f64, f64)> {
        let e = self.e;
        let lcl: Matrix = l
            .iter()
            .map(|x| l.iter().map(|y| dot(x, &mat_vec(&e.a_inv, y))).collect())
            .collect();
        // each eigenvector v gives the direction v'L, tested by v'(L b - a)
        let used: Vec<(f64, Vec<f64>, f64)> = directions(&lcl)
            .into_iter()
            .map(|(d, v)| {
                let lm: Vec<f64> = (0..e.beta.len())
                    .map(|j| v.iter().zip(l).map(|(c, row)| c * row[j]).sum())
                    .collect();
                let shift = dot(&lm, &e.beta) - dot(&v, a);
                (d, lm, shift)
            })
            .collect();
        let q = used.len();
        if q == 0 {
            return None;
        }
        if let Some(kr) = &self.kr {
            // F with the adjusted covariance, scaled by lambda
            let rows: Matrix = used.iter().map(|(_, lm, _)| lm.clone()).collect();
            let shift: Vec<f64> = used.iter().map(|(_, _, s)| *s).collect();
            let lal: Matrix = rows
                .iter()
                .map(|x| {
                    rows.iter()
                        .map(|y| dot(x, &mat_vec(&kr.phi_a, y)))
                        .collect()
                })
                .collect();
            let (inv, _) = cholesky_inverse(&lal)?;
            let f = dot(&shift, &mat_vec(&inv, &shift)) / q as f64;
            let (df, lambda) = kr.df_and_scale(e, &rows);
            // without the method's df its scaled F is not known either
            let f = if df.is_nan() { f64::NAN } else { lambda * f };
            return Some((q, df, f));
        }
        let f = used.iter().map(|(d, _, s)| s * s / d).sum::<f64>() / q as f64;
        let df = self.residual_df.unwrap_or_else(|| {
            let nus: Vec<f64> = used
                .iter()
                .map(|(d, lm, _)| {
                    let (_, grad) = self.model.variance_and_gradient(e, lm);
                    satterthwaite(*d, &grad, self.sigma)
                })
                .collect();
            combined_df(&nus)
        });
        if let Some(r) = &self.robust {
            // the Wald F with the robust covariance, over its own directions
            let lrl: Matrix = l
                .iter()
                .map(|x| l.iter().map(|y| dot(x, &mat_vec(r, y))).collect())
                .collect();
            let shift: Vec<f64> = l
                .iter()
                .zip(a)
                .map(|(row, a)| dot(row, &e.beta) - a)
                .collect();
            let dirs = directions(&lrl);
            if dirs.is_empty() {
                return None;
            }
            let qr = dirs.len();
            let f = dirs
                .iter()
                .map(|(d, v)| dot(v, &shift).powi(2) / d)
                .sum::<f64>()
                / qr as f64;
            return Some((qr, df, f));
        }
        Some((q, df, f))
    }
}

/// Coefficients of predicted random effects: (RANDOM, subject, column, coefficient).
type RandomRow = Vec<(usize, usize, usize, f64)>;

/// PRINT LMATRIX for TEST: the parameter names (fixed, then one subject's random effects) and
/// the number of random columns.
type LmatrixRows<'a> = (&'a [String], usize);

/// Turns the coefficients after `|` of a TEST row into a RandomRow.
/// Also gives the coefficients as written, over every RANDOM's columns in order.
type RandomBuilder<'a> = &'a dyn Fn(&LRow) -> Result<(RandomRow, Vec<f64>), Error>;

/// A combination l_f b + l_r u of fixed and predicted random effects, worked out at one θ.
struct Combo {
    estimate: f64,
    /// l_f - X'V^-1 w, with w = Z G l_r'.
    d: Vec<f64>,
    /// w and V^-1 w at the cases they touch.
    w: Vec<(usize, f64)>,
    vw: HashMap<usize, f64>,
    /// G l_r' for each (RANDOM, subject) the row touches.
    gl: BTreeMap<(usize, usize), Vec<f64>>,
    lr: RandomRow,
}

impl Model {
    fn combo(&self, th: &[f64], e: &Eval, lf: &[f64], lr: &RandomRow) -> Combo {
        let mut gl: BTreeMap<(usize, usize), Vec<f64>> = BTreeMap::new();
        for &(k, s, col, c) in lr {
            let block = &self.blocks[k + self.residuals];
            let v = gl.entry((k, s)).or_insert_with(|| vec![0.0; block.dim]);
            for (j, vj) in v.iter_mut().enumerate() {
                *vj += block.value(th, j, col, What::Value) * c;
            }
        }
        // only the cases of the subjects the row touches, and their groups
        let mut w: BTreeMap<usize, f64> = BTreeMap::new();
        let mut touched = BTreeSet::new();
        for (&(k, s), g) in &gl {
            for &i in &self.members[k][s] {
                *w.entry(i).or_insert(0.0) +=
                    self.root(i) * self.nz[k][i].iter().map(|&(c, z)| z * g[c]).sum::<f64>();
                touched.insert(self.group_of[i]);
            }
        }
        let mut vw = HashMap::new();
        let mut u = vec![0.0; self.p];
        let mut estimate = dot(lf, &e.beta);
        for g in touched {
            let cases = &self.groups[g];
            let mut wg: Vec<f64> = cases
                .iter()
                .map(|i| w.get(i).copied().unwrap_or(0.0))
                .collect();
            let vi = &e.vi[g];
            if let Inverse::LowRank(low) = vi
                && let Some(data) = vi.spatial()
            {
                wg = low.transform(&wg, 0.0);
                let v = vi.solve(&wg);
                let r = self.fit_residual(vi, cases, &e.beta, false);
                estimate += dot(&v, &r);
                for (a, &i) in cases.iter().enumerate() {
                    w.insert(i, wg[a]);
                    vw.insert(i, v[a]);
                    for (uj, xj) in u.iter_mut().zip(&data.x[a]) {
                        *uj += xj * v[a];
                    }
                }
                continue;
            }
            let v = vi.solve(&wg);
            for (a, &i) in cases.iter().enumerate() {
                vw.insert(i, v[a]);
                let root = self.root(i);
                for (uj, xj) in u.iter_mut().zip(&self.x[i]) {
                    *uj += xj * root * v[a];
                }
                // l_r u = l_r G Z' V^-1 (y - X b) = (V^-1 w)' (y - X b)
                estimate += v[a] * root * (self.y[i] - dot(&self.x[i], &e.beta));
            }
        }
        Combo {
            estimate,
            d: lf.iter().zip(&u).map(|(a, b)| a - b).collect(),
            w: w.into_iter().collect(),
            vw,
            gl,
            lr: lr.clone(),
        }
    }

    /// The covariance of the prediction errors of two combinations:
    /// d_a' C d_b + l_a G l_b' - w_a' V^-1 w_b.
    fn combo_cov(e: &Eval, a: &Combo, b: &Combo) -> f64 {
        let [fixed, lgl, wvw] = Model::combo_cov_parts(e, a, b);
        fixed + lgl - wvw
    }

    /// The three terms of `combo_cov`.
    fn combo_cov_parts(e: &Eval, a: &Combo, b: &Combo) -> [f64; 3] {
        let lgl: f64 =
            a.lr.iter()
                .map(|&(k, s, col, c)| b.gl.get(&(k, s)).map_or(0.0, |g| c * g[col]))
                .sum();
        let wvw: f64 =
            a.w.iter()
                .map(|(i, x)| x * b.vw.get(i).copied().unwrap_or(0.0))
                .sum();
        [dot(&a.d, &mat_vec(&e.a_inv, &b.d)), lgl, wvw]
    }

    /// The prediction error variance of a combination, as `rounded_variance` takes it.
    fn combo_var(e: &Eval, c: &Combo) -> f64 {
        let [fixed, lgl, wvw] = Model::combo_cov_parts(e, c, c);
        rounded_variance(fixed + lgl - wvw, fixed.abs() + lgl.abs() + wvw.abs())
    }
}

/// A variance summed from terms of total absolute size `size`. A small negative from rounding
/// (within 1e-8 of that size) is 0; a negative beyond rounding (the fitted covariances are not
/// positive definite) is no variance and NaN, as is one that is not defined.
fn rounded_variance(var: f64, size: f64) -> f64 {
    if var >= 0.0 {
        var
    } else if var >= -1e-8 * size {
        0.0
    } else {
        f64::NAN
    }
}

/// Combinations with random effects: the estimate, the prediction error variance and its
/// Satterthwaite df, the gradient in θ taken numerically.
struct Predict<'a> {
    model: &'a Model,
    e: &'a Eval,
    th: &'a [f64],
    sigma: Option<&'a Matrix>,
    residual_df: Option<f64>,
    /// For each parameter: the step h and the evaluations at θ + h and θ - h.
    shifted: Vec<(f64, Option<Eval>, Option<Eval>)>,
}

impl Predict<'_> {
    fn shifts(
        model: &mut Model,
        e: &Eval,
        th: &[f64],
        sigma: &Matrix,
    ) -> Vec<(f64, Option<Eval>, Option<Eval>)> {
        (0..th.len())
            .map(|s| {
                let unit = e.derivative_units[s];
                let h = if unit != 1.0 {
                    // One derivative unit is rho. Its SE can be hundreds of times larger.
                    1e-4
                } else {
                    let se = sigma[s][s].max(0.0).sqrt();
                    let h = 1e-4 * th[s].abs().max(se);
                    if h > 0.0 { h } else { 1e-6 }
                };
                let mut at = |d: f64| {
                    let mut t = th.to_vec();
                    let rescaled = if unit.is_subnormal() {
                        // A relative perturbation can round away. Use sqrt(rho) at twice the distance.
                        let k = model.block_of(s);
                        let original = model.blocks[k].range_unit;
                        model.blocks[k].range_unit = original * 0.5;
                        t[s] = unit.sqrt() * (1.0 + d).sqrt();
                        Some((k, original))
                    } else {
                        t[s] += d * unit;
                        None
                    };
                    let shifted = model
                        .valid(&t)
                        .then(|| model.evaluate(&t, Depth::Objective))
                        .flatten();
                    if let Some((k, original)) = rescaled {
                        model.blocks[k].range_unit = original;
                    }
                    shifted
                };
                (h, at(h), at(-h))
            })
            .collect()
    }

    /// The variance of one combination at θ shifted by d in parameter s.
    fn variance_at(&self, s: usize, d: f64, e: &Eval, lf: &[f64], lr: &RandomRow) -> f64 {
        let mut t = self.th.to_vec();
        t[s] += d * self.e.derivative_units[s];
        let c = self.model.combo(&t, e, lf, lr);
        Model::combo_cov(e, &c, &c)
    }

    fn df(&self, var: f64, lf: &[f64], lr: &RandomRow) -> f64 {
        self.df_by(var, |s, h, e| self.variance_at(s, h, e, lf, lr))
    }

    fn df_by(&self, var: f64, variance: impl Fn(usize, f64, &Eval) -> f64) -> f64 {
        if let Some(df) = self.residual_df {
            return df;
        }
        let grad: Vec<f64> = self
            .shifted
            .iter()
            .enumerate()
            .map(|(s, (h, up, down))| match (up, down) {
                (Some(u), Some(dn)) => (variance(s, *h, u) - variance(s, -h, dn)) / (2.0 * h),
                (Some(u), None) => (variance(s, *h, u) - var) / h,
                (None, Some(dn)) => (var - variance(s, -h, dn)) / h,
                (None, None) => f64::NAN,
            })
            .collect();
        satterthwaite(var, &grad, self.sigma)
    }

    /// l_f b + l_r u with its standard error and df.
    fn estimate(&self, lf: &[f64], lr: &RandomRow) -> (f64, f64, f64) {
        self.estimate_with(lf, lr, true)
    }

    /// The same, the df (NaN) skipped unless `with_df`.
    fn estimate_with(&self, lf: &[f64], lr: &RandomRow, with_df: bool) -> (f64, f64, f64) {
        let c = self.model.combo(self.th, self.e, lf, lr);
        let var = Model::combo_var(self.e, &c);
        let df = if with_df {
            self.df(var, lf, lr)
        } else {
            f64::NAN
        };
        (c.estimate, var.sqrt(), df)
    }

    fn case_error(&self, i: usize, lr: &RandomRow, with_df: bool) -> (f64, f64) {
        let variance = |e: &Eval| match &e.vi[self.model.group_of[i]] {
            Inverse::LowRank(group) => group.case_variance(self.model, i, lr, &e.a_inv),
            Inverse::Dense(_) => None,
        };
        let Some(var) = variance(self.e) else {
            let (_, se, df) = self.estimate_with(&self.model.x[i], lr, with_df);
            return (se, df);
        };
        let df = if with_df {
            self.df_by(var, |_, _, e| variance(e).expect("same random design"))
        } else {
            f64::NAN
        };
        (var.sqrt(), df)
    }

    /// Why the standard error or df of a combination is empty, None when both are defined.
    fn empty_reason(&self, se: f64, df: f64) -> Option<&'static str> {
        empty_reason(se, df, self.residual_df, self.sigma, false)
    }

    /// The F test of rows (l_f, l_r) against `a`, as Infer::f_test does for fixed rows.
    fn f_test(&self, rows: &[(Vec<f64>, RandomRow)], a: &[f64]) -> Option<(usize, f64, f64)> {
        let combos: Vec<Combo> = rows
            .iter()
            .map(|(lf, lr)| self.model.combo(self.th, self.e, lf, lr))
            .collect();
        let lcl: Matrix = combos
            .iter()
            .map(|x| {
                combos
                    .iter()
                    .map(|y| Model::combo_cov(self.e, x, y))
                    .collect()
            })
            .collect();
        // the rows combined with coefficients v
        let combine = |v: &[f64]| -> (Vec<f64>, RandomRow) {
            let lf = (0..self.model.p)
                .map(|j| v.iter().zip(rows).map(|(c, r)| c * r.0[j]).sum())
                .collect();
            let lr = v
                .iter()
                .zip(rows)
                .flat_map(|(c, r)| r.1.iter().map(move |&(k, s, col, x)| (k, s, col, c * x)))
                .collect();
            (lf, lr)
        };
        // a direction whose prediction error variance is below zero beyond rounding leaves the
        // F test undefined (NaN), instead of a test over the other directions only
        let pairs = symmetric_eigen(&lcl);
        let negative = pairs.iter().filter(|(d, _)| *d < 0.0).any(|(_, v)| {
            let (lf, lr) = combine(v);
            Model::combo_var(self.e, &self.model.combo(self.th, self.e, &lf, &lr)).is_nan()
        });
        if negative {
            let top = pairs.iter().map(|(d, _)| d.abs()).fold(0.0, f64::max);
            let q = pairs.iter().filter(|(d, _)| d.abs() > 1e-8 * top).count();
            return Some((q, f64::NAN, f64::NAN));
        }
        let used: Vec<(f64, Vec<f64>, RandomRow, f64)> = directions(&lcl)
            .into_iter()
            .map(|(d, v)| {
                let (lf, lr) = combine(&v);
                let shift = v
                    .iter()
                    .zip(&combos)
                    .map(|(c, x)| c * x.estimate)
                    .sum::<f64>()
                    - dot(&v, a);
                (d, lf, lr, shift)
            })
            .collect();
        let q = used.len();
        if q == 0 {
            return None;
        }
        let f = used.iter().map(|(d, _, _, s)| s * s / d).sum::<f64>() / q as f64;
        let nus: Vec<f64> = used
            .iter()
            .map(|(d, lf, lr, _)| self.df(*d, lf, lr))
            .collect();
        let df = if self.residual_df.is_some() {
            nus[0]
        } else {
            combined_df(&nus)
        };
        Some((q, df, f))
    }
}

/// EMMEANS (MIXED and GENLINMIXED, whose warnings are renamed): a warning for standard
/// errors or df that are empty, once per reason.
fn warn_empty_emmeans(warnings: &mut Vec<String>, dependent: &str, why: &str) {
    warn_empty(
        warnings,
        &format!("EMMEANS for {dependent}"),
        why,
        "standard errors, df, confidence intervals and significances",
    );
}

/// The same for any output: `what` names it, `cells` the kinds of values that can go empty.
fn warn_empty(warnings: &mut Vec<String>, what: &str, why: &str, cells: &str) {
    let w = format!("MIXED: {what}: {why}; the {cells} that need them are empty");
    if !warnings.contains(&w) {
        warnings.push(w);
    }
}

/// The t value of a two-sided interval at `alpha` on `df`, NaN when df is not known.
fn t_crit(alpha: f64, df: f64) -> f64 {
    if df.is_finite() {
        t_quantile(alpha / 2.0, df)
    } else {
        f64::NAN
    }
}

/// The fixed part for EMMEANS and TEST: combinations over every parameter of `fit` are checked
/// for estimability and reduced to the kept columns.
struct FixedPart<'a> {
    inf: Infer<'a>,
    d: &'a Data,
    fit: &'a Fit,
    h: Matrix,
    kept: &'a [usize],
    coordinates: &'a dyn Fn(&[f64]) -> Vec<f64>,
    cin: f64,
    dependent: &'a str,
}

// Center the exponents together so the joint test keeps its eigenvectors.
// Only shorten gaps if the fourth powers cannot fit on a common scale.
fn joint_scales(sizes: &[f64]) -> Vec<f64> {
    let mut scales = vec![1.0; sizes.len()];
    if sizes.iter().all(|s| *s == 0.0 || s.powi(4).is_normal()) {
        return scales;
    }
    let mut powers: Vec<_> = sizes
        .iter()
        .enumerate()
        .filter(|(_, s)| **s > 0.0)
        .map(|(i, s)| (s.log2().round() as i32, i))
        .collect();
    powers.sort_unstable();
    let mut gap = f64::MAX_EXP / 2;
    let span = |gap| {
        powers
            .windows(2)
            .map(|p| (p[1].0 - p[0].0).min(gap))
            .sum::<i32>()
    };
    // Leave room for sums and products in the variance gradient.
    while span(gap) > f64::MAX_EXP / 2 - f64::MANTISSA_DIGITS as i32 {
        gap /= 2;
    }
    let mut target = -span(gap) / 2;
    let mut previous = powers[0].0;
    for (power, i) in powers {
        target += (power - previous).min(gap);
        scales[i] = 2f64.powi((target - power).clamp(-1022, 1022));
        previous = power;
    }
    scales
}

impl FixedPart<'_> {
    fn reduce(&self, l: &[f64]) -> Option<Vec<f64>> {
        self.fit
            .estimable(l, &self.h)
            .then(|| (self.coordinates)(l))
    }

    fn alpha(&self) -> f64 {
        1.0 - self.cin / 100.0
    }

    fn emmeans(
        &self,
        e: &Emmeans,
        label_of: &dyn Fn(usize, usize) -> String,
        level_of: &dyn Fn(usize, &Value) -> Option<usize>,
        warnings: &mut Vec<String>,
    ) -> Result<Vec<Table>, Error> {
        let d = self.d;
        let find = |name: &str| -> Result<usize, Error> {
            d.factors
                .iter()
                .position(|v| v.eq_ignore_ascii_case(name))
                .ok_or_else(|| Error(format!("EMMEANS names {name}, which is not a factor")))
        };
        let factors: Vec<usize> = e
            .factors
            .iter()
            .map(|n| find(n))
            .collect::<Result<_, _>>()?;
        let with = covariate_values(d, &e.with, "EMMEANS")?;
        let alpha = self.alpha();
        let combos = combinations(
            &factors
                .iter()
                .map(|&f| d.values[f].len())
                .collect::<Vec<_>>(),
        );
        // every mean over all parameters; a difference is checked on its own, since it can be
        // estimable when the two means are not
        let full: Vec<Vec<f64>> = combos
            .iter()
            .map(|combo| {
                let fixed: Vec<(usize, usize)> =
                    factors.iter().copied().zip(combo.iter().copied()).collect();
                emmeans_l(d, self.fit, &fixed, &with)
            })
            .collect();
        let ls: Vec<Option<Vec<f64>>> = full.iter().map(|l| self.reduce(l)).collect();
        let ci = |columns: &mut Vec<(String, String)>, what: &str| {
            let group = format!("{}{what}", ci_title(self.cin));
            columns.push((group.clone(), "Lower Bound".into()));
            columns.push((group, "Upper Bound".into()));
        };
        let mut columns: Vec<(String, String)> = factors
            .iter()
            .map(|&f| (String::new(), d.factor_texts[f].clone()))
            .collect();
        columns.extend(plain(&["Mean", "Std. Error", "df"]));
        ci(&mut columns, "");
        let mut rows = Vec::new();
        let mut not_estimable = false;
        for (combo, l) in combos.iter().zip(&ls) {
            let mut row: Vec<Cell> = factors
                .iter()
                .zip(combo)
                .enumerate()
                .map(|(k, (&f, &lv))| {
                    if rows.is_empty() || combo[k + 1..].iter().all(|&x| x == 0) {
                        text(label_of(f, lv))
                    } else {
                        Cell::Empty
                    }
                })
                .collect();
            match l {
                Some(l) => {
                    let (m, se, df) = self.inf.estimate(l);
                    if let Some(why) = self.inf.empty_reason(se, df) {
                        warn_empty_emmeans(warnings, self.dependent, why);
                    }
                    let tc = t_crit(alpha, df);
                    row.extend([m, se, df, m - tc * se, m + tc * se].map(|v| number(Some(v))));
                }
                None => {
                    not_estimable = true;
                    row.extend(std::iter::repeat_n(Cell::Empty, 5));
                }
            }
            rows.push(row);
        }
        let dependent = self.dependent;
        let mut caption = format!(
            "Dependent Variable: {dependent}.{}",
            covariate_note(d, &with)
        );
        if not_estimable {
            caption.push_str(" A mean without a value is not estimable.");
        }
        let title = if factors.is_empty() {
            "Estimated Marginal Means: Grand Mean".to_string()
        } else {
            format!("Estimated Marginal Means: {}", e.factors.join(" * "))
        };
        let mut out = vec![table(&title, factors.len(), columns, rows, Some(caption))];
        let Some(compare) = &e.compare else {
            return Ok(out);
        };
        let compared = match compare {
            Some(n) => find(n)?,
            None => factors[0],
        };
        let Some(at) = factors.iter().position(|&f| f == compared) else {
            return Err(Error(format!(
                "COMPARE names {}, which is not in TABLES",
                d.factors[compared]
            )));
        };
        let k = d.values[compared].len();
        let reference = match &e.refcat {
            None => None,
            Some(RefCat::First) => Some(0),
            Some(RefCat::Last) => Some(k - 1),
            Some(RefCat::Value(v)) => Some(level_of(compared, v).ok_or_else(|| {
                let shown_value = match v {
                    Value::Number(n) => n.to_string(),
                    Value::String(s) => format!("'{s}'"),
                };
                Error(format!(
                    "REFCAT {shown_value} is not a level of {} among the cases used",
                    d.factors[compared]
                ))
            })?),
        };
        let pairs: Vec<(usize, usize)> = match reference {
            Some(r) => (0..k).filter(|&i| i != r).map(|i| (i, r)).collect(),
            None => (0..k)
                .flat_map(|i| (0..k).filter(move |&j| j != i).map(move |j| (i, j)))
                .collect(),
        };
        let m = if reference.is_some() {
            k as f64 - 1.0
        } else {
            (k * (k - 1) / 2) as f64
        };
        let others: Vec<usize> = (0..factors.len()).filter(|&i| i != at).collect();
        let other_combos = combinations(
            &others
                .iter()
                .map(|&i| d.values[factors[i]].len())
                .collect::<Vec<_>>(),
        );
        let mean_at = |other: &[usize], lv: usize| -> &Vec<f64> {
            let mut combo = vec![0; factors.len()];
            for (o, &i) in other.iter().zip(&others) {
                combo[i] = *o;
            }
            combo[at] = lv;
            &full[combos
                .iter()
                .position(|c| *c == combo)
                .expect("a combination")]
        };
        // the difference of two means over the kept columns, when it is estimable
        let difference = |a: &[f64], b: &[f64]| -> Option<Vec<f64>> {
            self.reduce(&a.iter().zip(b).map(|(x, y)| x - y).collect::<Vec<f64>>())
        };
        // a difference that is not estimable; then some shown one is too, since
        // d(i, j) = d(i, r) - d(j, r)
        let mut missing = false;
        let mut columns: Vec<(String, String)> = others
            .iter()
            .map(|&i| (String::new(), d.factor_texts[factors[i]].clone()))
            .collect();
        let name = d.factor_texts[compared].as_str();
        columns.push((String::new(), format!("(I) {name}")));
        columns.push((String::new(), format!("(J) {name}")));
        columns.extend(plain(&[
            "Mean Difference (I-J)",
            "Std. Error",
            "df",
            "Sig.",
        ]));
        ci(&mut columns, " for Difference");
        let mut rows = Vec::new();
        let mut tests = Vec::new();
        for other in &other_combos {
            for (n, &(i, j)) in pairs.iter().enumerate() {
                let mut row: Vec<Cell> = others
                    .iter()
                    .zip(other)
                    .map(|(&o, &lv)| {
                        if n == 0 {
                            text(label_of(factors[o], lv))
                        } else {
                            Cell::Empty
                        }
                    })
                    .collect();
                let first_of_i = n == 0 || pairs[n - 1].0 != i;
                row.push(if first_of_i {
                    text(label_of(compared, i))
                } else {
                    Cell::Empty
                });
                row.push(text(label_of(compared, j)));
                match difference(mean_at(other, i), mean_at(other, j)) {
                    Some(diff) => {
                        let (md, se, df) = self.inf.estimate(&diff);
                        if let Some(why) = self.inf.empty_reason(se, df) {
                            warn_empty_emmeans(warnings, self.dependent, why);
                        }
                        let p = adjusted(t_p(md / se, df), m, e.adjustment);
                        let tc = if df.is_finite() {
                            adjusted_t(alpha, m, df, e.adjustment)
                        } else {
                            f64::NAN
                        };
                        row.extend(
                            [md, se, df, p, md - tc * se, md + tc * se].map(|v| number(Some(v))),
                        );
                    }
                    None => {
                        missing = true;
                        row.extend(std::iter::repeat_n(Cell::Empty, 6));
                    }
                }
                rows.push(row);
            }
            // the simple effect of the compared factor at these levels of the others: linearly
            // independent estimable differences, those against the last level first. The
            // Satterthwaite df of several rows depends on the rows, so with every mean
            // estimable these are the k - 1 differences against the last level.
            let pairs = (0..k - 1)
                .map(|i| (i, k - 1))
                .chain((0..k - 1).flat_map(|i| (i + 1..k - 1).map(move |j| (i, j))));
            let mut l: Matrix = Vec::new();
            let mut basis: Matrix = Vec::new();
            for (i, j) in pairs {
                let Some(row) = difference(mean_at(other, i), mean_at(other, j)) else {
                    missing = true;
                    continue;
                };
                // Gram-Schmidt: keep the row when it adds a new direction
                let mut rest = row.clone();
                for q in &basis {
                    let c = dot(&rest, q);
                    rest.iter_mut().zip(q).for_each(|(r, v)| *r -= c * v);
                }
                let size = dot(&rest, &rest).sqrt();
                if size > 1e-9 * dot(&row, &row).sqrt() {
                    basis.push(rest.iter().map(|v| v / size).collect());
                    l.push(row);
                }
            }
            let label: Vec<String> = others
                .iter()
                .zip(other)
                .map(|(&o, &lv)| {
                    format!(
                        "{} = {}",
                        d.factor_texts[factors[o]],
                        label_of(factors[o], lv)
                    )
                })
                .collect();
            let mut row = vec![text(if label.is_empty() {
                name.to_string()
            } else {
                label.join(", ")
            })];
            match self.inf.f_test(&l, &vec![0.0; l.len()]) {
                Some((q, df, f)) => row.extend([
                    Cell::Number(q as f64),
                    number(Some(df)),
                    number(Some(f)),
                    number(Some(f_p(f, q as f64, df))),
                ]),
                None => row.extend(std::iter::repeat_n(Cell::Empty, 4)),
            }
            tests.push(row);
        }
        out.push(table(
            "Pairwise Comparisons",
            others.len() + 2,
            columns,
            rows,
            Some(format!(
                "Dependent Variable: {dependent}. Based on estimated marginal means. Adjustment for multiple comparisons: {}.{}",
                adjustment_name(e.adjustment),
                if missing {
                    " A difference without a value is not estimable."
                } else {
                    ""
                }
            )),
        ));
        out.push(table(
            "Univariate Tests",
            1,
            plain(&["", "Numerator df", "Denominator df", "F", "Sig."]),
            tests,
            Some(format!(
                "Dependent Variable: {dependent}. The F tests the effect of {name}, based on the linearly independent pairwise comparisons among the estimated marginal means.{}",
                if missing {
                    " Comparisons that are not estimable are left out."
                } else {
                    ""
                }
            )),
        ));
        Ok(out)
    }

    /// TEST: one row per estimable combination and the joint F test of all of them. With
    /// coefficients for random effects, `random` turns them into a RandomRow and predicts.
    fn custom_test(
        &self,
        n: usize,
        t: &CustomTest,
        random: Option<(&Predict, RandomBuilder)>,
        lmatrix: Option<LmatrixRows>,
        warnings: &mut Vec<String>,
    ) -> Result<Vec<Table>, Error> {
        let title = t
            .label
            .clone()
            .unwrap_or_else(|| format!("Custom Hypothesis Test {n}"));
        let alpha = self.alpha();
        let mut rows = Vec::new();
        let mut l = Vec::new();
        let mut a = Vec::new();
        // the rows that can be tested, with their random parts
        let mut kept = Vec::new();
        for (r, (row, constant)) in t.rows.iter().zip(&t.constants).enumerate() {
            let full = l_row(self.d, self.fit, row, "TEST")?;
            let name = format!("L{}", r + 1);
            // the random part is checked even when the row turns out not estimable
            let given = t.random.get(r).filter(|g| !g.is_empty());
            let (lr, written) = match (random, given) {
                (Some((_, build)), Some(given)) => build(given)?,
                _ => (Vec::new(), Vec::new()),
            };
            // Check estimability relative to the row, even below the absolute tolerance.
            let size = full.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
            let normalized;
            let check = if size > 0.0 && (size < 1.0 || !size.powi(4).is_normal()) {
                normalized = full.iter().map(|x| x / size).collect::<Vec<_>>();
                &normalized
            } else {
                &full
            };
            if !self.fit.estimable(check, &self.h) {
                warnings.push(format!(
                    "TEST {title}: {name} is not estimable and is not tested"
                ));
                continue;
            }
            let lf = (self.coordinates)(&full);
            let has_random = random.is_some() && given.is_some();
            // Match the coefficient to its parameter units before forming fourth powers.
            let size = lf
                .iter()
                .enumerate()
                .filter(|(j, v)| **v != 0.0 && self.inf.e.a_inv[*j][*j] > 0.0)
                .map(|(j, v)| {
                    // Only the scale estimate is bounded, never the coefficient or its variance.
                    (v.abs() * self.inf.e.a_inv[j][j].sqrt()).clamp(f64::MIN_POSITIVE, f64::MAX)
                })
                .chain(written.iter().map(|v| v.abs()))
                .fold(0.0_f64, f64::max);
            kept.push((name, full, lf, lr, written, *constant, has_random, size));
        }
        let any_random = kept.iter().any(|row| row.6);
        let scales = joint_scales(&kept.iter().map(|row| row.7).collect::<Vec<_>>());
        let mut coefficients: Vec<(String, Vec<f64>)> = Vec::new();
        for ((name, full, mut lf, mut lr, written, constant, _, size), joint_scale) in
            kept.into_iter().zip(scales)
        {
            let scale = if size.powi(4).is_normal() {
                1.0
            } else {
                crate::matrix_functions::unit_scale(size)
            };
            let scaled = |v: f64| v * joint_scale;
            l.push((
                lf.iter().copied().map(scaled).collect::<Vec<_>>(),
                lr.iter()
                    .map(|&(k, s, j, v)| (k, s, j, scaled(v)))
                    .collect::<RandomRow>(),
            ));
            a.push(constant * joint_scale);
            for x in &mut lf {
                *x *= scale;
            }
            for (_, _, _, x) in &mut lr {
                *x *= scale;
            }
            if let Some((_, random_columns)) = lmatrix {
                let mut column = full;
                if any_random {
                    let mut written = written;
                    written.resize(random_columns, 0.0);
                    column.extend(written);
                }
                coefficients.push((name.clone(), column));
            }
            let ((est, se, df), why) = match random {
                Some((predict, _)) if any_random => {
                    let e = predict.estimate(&lf, &lr);
                    (e, predict.empty_reason(e.1, e.2))
                }
                _ => {
                    let e = self.inf.estimate(&lf);
                    (e, self.inf.empty_reason(e.1, e.2))
                }
            };
            if let Some(why) = why {
                warn_empty(
                    warnings,
                    &format!("TEST {title} for {}", self.dependent),
                    why,
                    "standard errors, df, confidence intervals and significances",
                );
            }
            let null = constant * scale;
            let tv = (est - null) / se;
            let tc = t_crit(alpha, df);
            let mut lost = false;
            let mut original = |value: f64| {
                let v = value / scale;
                if value.is_finite() && (!v.is_finite() || (v == 0.0 && value != 0.0)) {
                    lost = true;
                    f64::NAN
                } else {
                    v
                }
            };
            let mut cells = vec![text(&name)];
            cells.extend(
                [
                    original(est),
                    constant,
                    original(se),
                    df,
                    tv,
                    t_p(tv, df),
                    original(est - tc * se),
                    original(est + tc * se),
                ]
                .map(|v| number(Some(v))),
            );
            if lost {
                warnings.push(format!("MIXED: TEST {title}, {name}: results outside the numeric range in the requested units are blank."));
            }
            rows.push(cells);
        }
        let caption = format!("{title}. Dependent Variable: {}.", self.dependent);
        let mut out = Vec::new();
        if let Some((names, _)) = lmatrix
            && !coefficients.is_empty()
        {
            let shown = coefficients.iter().map(|(_, c)| c.len()).max().unwrap_or(0);
            out.push(l_table(
                &format!("Estimable Function for {title}"),
                &names[..shown.min(names.len())],
                &coefficients,
                format!("Coefficients of the rows of the test. {caption}"),
            ));
        }
        if rows.is_empty() {
            return Ok(out);
        }
        let mut columns = plain(&[
            "Contrast",
            "Estimate",
            "Test Value",
            "Std. Error",
            "df",
            "t",
            "Sig.",
        ]);
        let group = ci_title(self.cin);
        columns.push((group.clone(), "Lower Bound".into()));
        columns.push((group, "Upper Bound".into()));
        out.push(table(
            "Contrast Estimates",
            1,
            columns,
            rows,
            Some(caption.clone()),
        ));
        let joint = match random {
            Some((predict, _)) if any_random => {
                let joint = predict.f_test(&l, &a);
                if joint.is_some_and(|(_, _, f)| f.is_nan()) {
                    warn_empty(
                        warnings,
                        &format!("TEST {title} for {}", self.dependent),
                        "a combination of the tested rows has a prediction error variance below zero at the fitted covariance parameters",
                        "F, denominator df and significance of the joint test",
                    );
                }
                joint
            }
            _ => {
                let fixed: Matrix = l.into_iter().map(|(lf, _)| lf).collect();
                self.inf.f_test(&fixed, &a)
            }
        };
        if let Some((q, df, f)) = joint {
            out.push(table(
                "Test Results",
                1,
                plain(&["Source", "Numerator df", "Denominator df", "F", "Sig."]),
                vec![vec![
                    text(title),
                    Cell::Number(q as f64),
                    number(Some(df)),
                    number(Some(f)),
                    number(Some(f_p(f, q as f64, df))),
                ]],
                Some(caption),
            ));
        }
        Ok(out)
    }
}

/// The coefficients of a hypothesis, one column per row of L.
fn l_table(title: &str, names: &[String], l: &[(String, Vec<f64>)], caption: String) -> Table {
    let mut columns = plain(&["Parameter"]);
    columns.extend(l.iter().map(|(name, _)| (String::new(), name.clone())));
    let rows = names
        .iter()
        .enumerate()
        .map(|(j, n)| {
            let mut row = vec![text(n.clone())];
            row.extend(
                l.iter()
                    .map(|(_, lr)| Cell::Number(lr.get(j).copied().unwrap_or(0.0))),
            );
            row
        })
        .collect();
    table(title, 1, columns, rows, Some(caption))
}

/// A square matrix table with the same names on its rows and columns.
pub(crate) fn matrix_table(
    title: &str,
    names: &[String],
    value: &dyn Fn(usize, usize) -> Cell,
    caption: String,
) -> Table {
    let mut columns = plain(&[""]);
    columns.extend(names.iter().map(|n| (String::new(), n.clone())));
    let rows = names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let mut row = vec![text(n.clone())];
            row.extend((0..names.len()).map(|j| value(i, j)));
            row
        })
        .collect();
    table(title, 1, columns, rows, Some(caption))
}

/// The largest set of linked cases whose V is formed in full. A larger one (a random effect
/// without SUBJECT, or crossed ones, can link every case) is taken in the Woodbury form of
/// low_rank.rs, with larger residual blocks handled by long.rs.
const LARGEST_GROUP: usize = 2000;

struct Fitted {
    th: Vec<f64>,
    eval: Eval,
    sigma: Option<Matrix>,
    /// Variances at their bound 0, left out of `sigma` (their rows are 0).
    at_bound: Vec<bool>,
    /// Unstructured random-effects blocks (index in `blocks`) whose matrix is singular at the
    /// estimate, with `sigma` taken along that boundary.
    singular: Vec<usize>,
    history: Vec<Step>,
}

/// One row of the iteration history.
struct Step {
    iteration: usize,
    update: &'static str,
    halvings: usize,
    f: f64,
    th: Vec<f64>,
    beta: Vec<f64>,
}

fn fit_model(
    model: &Model,
    start: Vec<f64>,
    command: &Mixed,
) -> Result<(Fitted, Vec<String>), Error> {
    let mut warnings = Vec::new();
    let mut th = start;
    let mut converged = false;
    let mut iteration = 0;
    let mut history = Vec::new();
    while iteration < command.mxiter {
        iteration += 1;
        let scoring = iteration <= command.scoring;
        let Some(e) = model.evaluate(&th, Depth::Hessian { expected: scoring }) else {
            return Err(Error(
                "MIXED: the covariance matrix of the cases is not positive definite at the start"
                    .into(),
            ));
        };
        if iteration == 1 {
            history.push(Step {
                iteration: 0,
                update: "Initial",
                halvings: 0,
                f: e.f,
                th: th.clone(),
                beta: e.beta.clone(),
            });
        }
        let mut step = solve_pd(&e.hess, &e.grad);
        let mut update = if scoring { "Scoring" } else { "Newton" };
        let mut hess_used = &e.hess;
        if step.is_none() && !scoring {
            step = solve_pd(&e.hess_expected, &e.grad);
            hess_used = &e.hess_expected;
            update = "Scoring";
        }
        let Some(mut step) = step else {
            warnings.push(format!(
                "MIXED stopped at iteration {iteration}: the Hessian is not positive definite. The estimates may not be final."
            ));
            break;
        };
        // a variance the step would take below 0 stays at 0 and the others are stepped without
        // it: the estimate on the boundary of the parameter space
        {
            let nonneg = model.non_negative();
            let n = th.len();
            let mut pinned = vec![false; n];
            for _ in 0..n {
                let out: Vec<usize> = (0..n)
                    .filter(|&j| nonneg[j] && !pinned[j] && th[j] - step[j] < 0.0)
                    .collect();
                if out.is_empty() {
                    break;
                }
                for j in out {
                    pinned[j] = true;
                }
                let free: Vec<usize> = (0..n).filter(|&j| !pinned[j]).collect();
                let h: Matrix = free
                    .iter()
                    .map(|&a| free.iter().map(|&b| hess_used[a][b]).collect())
                    .collect();
                let g: Vec<f64> = free.iter().map(|&a| e.grad[a]).collect();
                let Some(reduced) = solve_pd(&h, &g) else {
                    break;
                };
                step = (0..n)
                    .map(|j| if pinned[j] { th[j] } else { 0.0 })
                    .collect();
                for (&j, v) in free.iter().zip(reduced) {
                    step[j] = v;
                }
            }
        }
        let l_now = -e.f / 2.0;
        if command.hconverge.value > 0.0 {
            let mut crit = dot(&e.grad, &step);
            if command.hconverge.relative {
                crit /= if l_now == 0.0 { 1.0 } else { l_now.abs() };
            }
            if crit.abs() < command.hconverge.value {
                converged = true;
                break;
            }
        }
        let mut rho = 1.0;
        let mut accepted = None;
        for halvings in 0..=command.mxstep {
            let candidate = e.candidate(&th, &step, rho);
            if model.valid(&candidate)
                && let Some(o) = model.evaluate(&candidate, Depth::Objective)
                && o.f <= e.f + 1e-10 * e.f.abs().max(1.0)
            {
                history.push(Step {
                    iteration,
                    update,
                    halvings,
                    f: o.f,
                    th: candidate.clone(),
                    beta: o.beta,
                });
                accepted = Some((candidate, o.f));
                break;
            }
            rho /= 2.0;
        }
        let Some((next, f_next)) = accepted else {
            warnings.push(format!(
                "MIXED stopped at iteration {iteration}: no step of up to MXSTEP halvings improved the likelihood. A covariance parameter at its bound (a variance at 0, a correlation of -1 or 1) can cause this, and then the estimates are the maximum on that bound; otherwise they may not be final."
            ));
            break;
        };
        let pc = command.pconverge;
        let change = model.parameter_change(&th, &next, pc.relative);
        let lc = command.lconverge;
        let mut l_change = ((f_next - e.f) / 2.0).abs();
        if lc.relative {
            l_change /= if l_now == 0.0 { 1.0 } else { l_now.abs() };
        }
        th = next;
        if (pc.value > 0.0 && change < pc.value) || (lc.value > 0.0 && l_change < lc.value) {
            converged = true;
            break;
        }
    }
    if !converged && warnings.is_empty() {
        warnings.push(format!(
            "MIXED reached MXITER ({}) iterations without converging. The estimates may not be final.",
            command.mxiter
        ));
    }
    // a factor's loadings and their negatives give the same matrix: show them summing up
    for b in &model.blocks {
        if matches!(b.covtype, CovType::Fa1 | CovType::Fah1) {
            let loadings = b.start..b.start + b.dim;
            if th[loadings.clone()].iter().sum::<f64>() < 0.0 {
                // the start row keeps the values the fit started from
                let steps = history.iter_mut().skip(1).map(|h| &mut h.th);
                for t in std::iter::once(&mut th).chain(steps) {
                    t[loadings.clone()].iter_mut().for_each(|v| *v = -*v);
                }
            }
        }
    }
    // a step that would leave an unstructured block not positive semidefinite is refused, so a
    // maximum on that boundary is reached in its Cholesky factor
    if let Some((next, done)) = boundary_fit(model, &th, command, !converged, &mut history) {
        th = next;
        if done {
            warnings.retain(|w| !w.starts_with("MIXED stopped") && !w.starts_with("MIXED reached"));
        }
    }
    let eval = model
        .evaluate(&th, Depth::Hessian { expected: false })
        .ok_or_else(|| {
            Error("MIXED: the final covariance matrix is not positive definite".into())
        })?;
    let (sigma, at_bound, singular) = estimate_covariance(model, &th, &eval);
    Ok((
        Fitted {
            th,
            eval,
            sigma,
            at_bound,
            singular,
            history,
        },
        warnings,
    ))
}

/// The unstructured random-effects blocks of more than one level whose matrix is singular (to
/// rounding) at θ.
fn singular_un_blocks(model: &Model, th: &[f64]) -> Vec<usize> {
    (model.residuals..model.blocks.len())
        .filter(|&k| {
            let b = &model.blocks[k];
            if b.covtype != CovType::Un || b.dim < 2 {
                return false;
            }
            let g = block_matrix(b, th);
            let scale = g.iter().flatten().fold(0.0_f64, |m, v| m.max(v.abs()));
            symmetric_eigen(&g)
                .iter()
                .any(|(e, _)| *e <= 1e-6 * scale.max(f64::MIN_POSITIVE))
        })
        .collect()
}

fn block_matrix(b: &Block, th: &[f64]) -> Matrix {
    (0..b.dim)
        .map(|i| (0..b.dim).map(|j| b.value(th, i, j, What::Value)).collect())
        .collect()
}

/// Place of entry (i, j), i >= j, in a packed lower triangle (the order of an unstructured block).
fn packed(i: usize, j: usize) -> usize {
    i * (i + 1) / 2 + j
}

/// φ: θ with each listed unstructured block replaced by the packed Cholesky factor L of its
/// matrix (G = L L'). A pivot below `floor` times the largest entry is raised to that floor, or
/// with a floor of 0 set to 0 with the rest of its column.
fn to_factor(model: &Model, blocks: &[usize], th: &[f64], floor: f64) -> Vec<f64> {
    let mut phi = th.to_vec();
    for &k in blocks {
        let b = &model.blocks[k];
        let g = block_matrix(b, th);
        let scale = g.iter().flatten().fold(0.0_f64, |m, v| m.max(v.abs()));
        // a block of zeros starts from a small identity
        let scale = if scale > 0.0 { scale } else { 1.0 };
        let d = b.dim;
        let mut l = vec![vec![0.0; d]; d];
        for j in 0..d {
            let s = g[j][j] - (0..j).map(|m| l[j][m] * l[j][m]).sum::<f64>();
            l[j][j] = if s > 1e-12 * scale {
                s.max(floor * scale).sqrt()
            } else {
                (floor * scale).sqrt()
            };
            for i in j + 1..d {
                l[i][j] = if l[j][j] > 0.0 {
                    (g[i][j] - (0..j).map(|m| l[i][m] * l[j][m]).sum::<f64>()) / l[j][j]
                } else {
                    0.0
                };
            }
        }
        for i in 0..d {
            for j in 0..=i {
                phi[b.start + packed(i, j)] = l[i][j];
            }
        }
    }
    phi
}

/// θ of φ, dθ/dφ, and for a gradient g the curvature Σ_k g_k d²θ_k/dφ dφ'.
fn from_factor(
    model: &Model,
    blocks: &[usize],
    phi: &[f64],
    grad: Option<&[f64]>,
) -> (Vec<f64>, Matrix, Matrix) {
    let n = phi.len();
    let mut th = phi.to_vec();
    let mut jac: Matrix = (0..n)
        .map(|a| (0..n).map(|c| f64::from(u8::from(a == c))).collect())
        .collect();
    let mut curve = vec![vec![0.0; n]; n];
    for &k in blocks {
        let b = &model.blocks[k];
        let at = |i: usize, j: usize| b.start + packed(i, j);
        for i in 0..b.dim {
            for j in 0..=i {
                let t = at(i, j);
                th[t] = 0.0;
                jac[t][t] = 0.0;
            }
        }
        // θ_ij = Σ_{m <= j} L_im L_jm
        for i in 0..b.dim {
            for j in 0..=i {
                let t = at(i, j);
                for m in 0..=j {
                    let (u, w) = (at(i, m), at(j, m));
                    th[t] += phi[u] * phi[w];
                    jac[t][u] += phi[w];
                    jac[t][w] += phi[u];
                    if let Some(g) = grad {
                        curve[u][w] += g[t];
                        curve[w][u] += g[t];
                    }
                }
            }
        }
    }
    (th, jac, curve)
}

/// J' H J + C, the Hessian in φ.
fn hessian_in_factor(jac: &Matrix, hess: &Matrix, curve: &Matrix) -> Matrix {
    let n = jac.len();
    let hj: Matrix = (0..n)
        .map(|a| {
            (0..n)
                .map(|c| (0..n).map(|t| hess[a][t] * jac[t][c]).sum())
                .collect()
        })
        .collect();
    (0..n)
        .map(|a| {
            (0..n)
                .map(|c| (0..n).map(|t| jac[t][a] * hj[t][c]).sum::<f64>() + curve[a][c])
                .collect()
        })
        .collect()
}

/// Continues a fit that stopped, or ended with a singular unstructured block, by Newton steps
/// in the Cholesky factors of the unstructured blocks, which keep them positive semidefinite.
/// Gives the new θ when it improved the likelihood, and whether it converged.
fn boundary_fit(
    model: &Model,
    th: &[f64],
    command: &Mixed,
    stopped: bool,
    history: &mut Vec<Step>,
) -> Option<(Vec<f64>, bool)> {
    if !stopped && singular_un_blocks(model, th).is_empty() {
        return None;
    }
    let blocks: Vec<usize> = (model.residuals..model.blocks.len())
        .filter(|&k| model.blocks[k].covtype == CovType::Un && model.blocks[k].dim > 1)
        .collect();
    if blocks.is_empty() {
        return None;
    }
    let f_start = model.evaluate(th, Depth::Objective)?.f;
    // a pivot of 0 has no gradient: start just inside, from where a maximum on the boundary is
    // reached again
    let mut phi = to_factor(model, &blocks, th, 1e-6);
    let mut done = false;
    let first = history.last().map_or(0, |h| h.iteration) + 1;
    for iteration in first..first + command.mxiter.max(1) {
        let (t, _, _) = from_factor(model, &blocks, &phi, None);
        let e = model.evaluate(&t, Depth::Hessian { expected: false })?;
        let (_, jac, curve) = from_factor(model, &blocks, &phi, Some(&e.grad));
        let n = phi.len();
        let grad: Vec<f64> = (0..n)
            .map(|c| (0..n).map(|a| jac[a][c] * e.grad[a]).sum())
            .collect();
        let zero = vec![vec![0.0; n]; n];
        let step = solve_pd(&hessian_in_factor(&jac, &e.hess, &curve), &grad)
            .or_else(|| solve_pd(&hessian_in_factor(&jac, &e.hess_expected, &zero), &grad))?;
        let mut rho = 1.0;
        let mut accepted = None;
        for halvings in 0..=command.mxstep {
            let candidate = e.candidate(&phi, &step, rho);
            let (tc, _, _) = from_factor(model, &blocks, &candidate, None);
            if model.valid(&tc)
                && let Some(o) = model.evaluate(&tc, Depth::Objective)
                && o.f <= e.f + 1e-10 * e.f.abs().max(1.0)
            {
                history.push(Step {
                    iteration,
                    update: "Newton",
                    halvings,
                    f: o.f,
                    th: tc.clone(),
                    beta: o.beta,
                });
                accepted = Some((candidate, tc, o.f));
                break;
            }
            rho /= 2.0;
        }
        let Some((next, tc, f_next)) = accepted else {
            break;
        };
        let pc = command.pconverge;
        let change = model.parameter_change(&t, &tc, pc.relative);
        let lc = command.lconverge;
        let l_now = -e.f / 2.0;
        let mut l_change = ((f_next - e.f) / 2.0).abs();
        if lc.relative {
            l_change /= if l_now == 0.0 { 1.0 } else { l_now.abs() };
        }
        phi = next;
        if (pc.value > 0.0 && change < pc.value) || (lc.value > 0.0 && l_change < lc.value) {
            done = true;
            break;
        }
    }
    let (t, _, _) = from_factor(model, &blocks, &phi, None);
    let f = model.evaluate(&t, Depth::Objective)?.f;
    (f < f_start).then_some((t, done))
}

/// The covariance of the covariance parameter estimates, 2 H^-1. A variance at its bound 0 is
/// left out (its row is 0), and a singular unstructured block is taken in its Cholesky factor
/// without the directions that do not move its matrix: the covariance along the boundary.
fn estimate_covariance(
    model: &Model,
    th: &[f64],
    eval: &Eval,
) -> (Option<Matrix>, Vec<bool>, Vec<usize>) {
    let nonneg = model.non_negative();
    let at_bound: Vec<bool> = (0..th.len()).map(|j| nonneg[j] && th[j] == 0.0).collect();
    let singular = singular_un_blocks(model, th);
    let twice = |inv: Matrix| -> Matrix {
        inv.iter()
            .map(|row| row.iter().map(|v| 2.0 * v).collect())
            .collect()
    };
    if singular.is_empty() && !at_bound.contains(&true) {
        let sigma = cholesky_inverse(&eval.hess).map(|(inv, _)| twice(inv));
        return (sigma, at_bound, singular);
    }
    let phi = to_factor(model, &singular, th, 0.0);
    let (_, jac, curve) = from_factor(model, &singular, &phi, Some(&eval.grad));
    let hess = hessian_in_factor(&jac, &eval.hess, &curve);
    let n = th.len();
    let keep: Vec<usize> = (0..n)
        .filter(|&c| !at_bound[c] && jac.iter().any(|row| row[c] != 0.0))
        .collect();
    let reduced: Matrix = keep
        .iter()
        .map(|&a| keep.iter().map(|&c| hess[a][c]).collect())
        .collect();
    let sigma = cholesky_inverse(&reduced).map(|(inv, _)| {
        let inv = twice(inv);
        // J S J' over the kept directions
        (0..n)
            .map(|a| {
                (0..n)
                    .map(|c| {
                        let mut v = 0.0;
                        for (x, &u) in keep.iter().enumerate() {
                            for (y, &w) in keep.iter().enumerate() {
                                v += jac[a][u] * inv[x][y] * jac[c][w];
                            }
                        }
                        v
                    })
                    .collect()
            })
            .collect()
    });
    (sigma, at_bound, singular)
}

fn ci_title(cin: f64) -> String {
    format!("{} Confidence Interval", percent_title(1.0 - cin / 100.0))
}

impl Engine {
    pub(crate) fn mixed_model(&mut self, command: &Mixed) -> Result<Vec<Table>, Error> {
        self.mixed_fit(command, None)
    }

    /// MIXED, or with `glmm` the working linear model of GENLINMIXED, refitted as it says.
    fn mixed_fit(
        &mut self,
        command: &Mixed,
        glmm: Option<&genlinmixed::Glmm<'_>>,
    ) -> Result<Vec<Table>, Error> {
        let data = self.active()?;
        let shown = self.shown();
        let factor_names = self.expand(&command.factors)?;
        let covariate_names = self.expand(&command.covariates)?;
        let dependent = data.variable(&command.dependent)?;
        let mut seen: Vec<String> = Vec::new();
        for n in std::iter::once(dependent.name().to_string())
            .chain(factor_names.iter().cloned())
            .chain(covariate_names.iter().cloned())
        {
            if seen.iter().any(|s| s.eq_ignore_ascii_case(&n)) {
                return Err(Error(format!(
                    "{n} appears more than once among the dependent variable, factors and covariates"
                )));
            }
            seen.push(n);
        }
        let factor_vars: Vec<Variable> = factor_names
            .iter()
            .map(|n| data.variable(n))
            .collect::<Result<_, _>>()?;
        let cov_vars: Vec<Variable> = covariate_names
            .iter()
            .map(|n| data.variable(n))
            .collect::<Result<_, _>>()?;
        let numeric_ones = std::iter::once(&dependent).filter(|_| glmm.is_none());
        for v in numeric_ones.chain(&cov_vars) {
            if v.is_string() {
                return Err(Error(format!(
                    "MIXED needs a numeric dependent variable and numeric covariates, but {} is a string variable",
                    v.name()
                )));
            }
        }
        let regwgt = match &command.regwgt {
            Some(n) => {
                let v = data.variable(n)?;
                if v.is_string() {
                    return Err(Error(format!(
                        "REGWGT needs a numeric variable, but {n} is a string variable"
                    )));
                }
                Some(v)
            }
            None => None,
        };
        // the subject, repeated and GROUPING variables, each once
        let mut group_names: Vec<String> = Vec::new();
        let lists = command
            .random
            .iter()
            .flat_map(|r| [&r.subject, &r.grouping])
            .chain(
                command
                    .repeated
                    .iter()
                    .flat_map(|r| [&r.subject, &r.variables, &r.kronecker, &r.grouping]),
            );
        for list in lists {
            for n in list {
                if !group_names.iter().any(|g| g.eq_ignore_ascii_case(n)) {
                    group_names.push(n.clone());
                }
            }
        }
        let group_vars: Vec<Variable> = group_names
            .iter()
            .map(|n| data.variable(n))
            .collect::<Result<_, _>>()?;
        // SPCOORDS places the measurements of a spatial structure; any other ignores it
        let coord_vars: Vec<Variable> = match &command.repeated {
            Some(rep) if rep.covtype.is_spatial() => rep
                .coords
                .iter()
                .map(|n| data.variable(n))
                .collect::<Result<_, _>>()?,
            _ => Vec::new(),
        };
        if let Some(v) = coord_vars.iter().find(|v| v.is_string()) {
            return Err(Error(format!(
                "MIXED: SPCOORDS needs numeric variables, but {} is a string variable",
                v.name()
            )));
        }
        if let Some(rep) = &command.repeated {
            for r in &command.random {
                if let Some(v) = r
                    .subject
                    .iter()
                    .find(|v| !rep.subject.iter().any(|s| s.eq_ignore_ascii_case(v)))
                {
                    return Err(Error(format!(
                        "MIXED: the RANDOM subject variable {v} must also be a subject variable of REPEATED"
                    )));
                }
            }
        }
        let cases = data.case_count();
        let weights = case_weights(data)?;
        let numeric = |v: &Variable, k: usize| -> Option<f64> {
            if !crate::means::is_valid(v, k, command.include) {
                return None;
            }
            match v.values() {
                Values::Numeric(values) => values.get(k),
                Values::String(_) => None,
            }
        };
        let target = |k: usize| match glmm {
            Some(g) => g.y[k],
            None => numeric(&dependent, k),
        };
        let factor_keys: Vec<Vec<Option<Key>>> = factor_vars
            .iter()
            .map(|v| categories(v, command.include))
            .collect();
        let group_keys: Vec<Vec<Option<Key>>> = group_vars
            .iter()
            .map(|v| categories(v, command.include))
            .collect();
        // a case counts as many times as its rounded weight: MIXED holds it once with that many
        // copies (see Model::mult); the working model of GENLINMIXED holds it that many times
        let collapse = glmm.is_none();
        let mut rows: Vec<usize> = Vec::new();
        let mut copies: Vec<f64> = Vec::new();
        for k in 0..cases {
            let f = weights.as_ref().map_or(1.0, |w| w[k].round());
            let g = match &regwgt {
                Some(v) => numeric(v, k).unwrap_or(0.0),
                None => 1.0,
            };
            let valid = f >= 1.0
                && g > 0.0
                && target(k).is_some()
                && cov_vars.iter().all(|v| numeric(v, k).is_some())
                && factor_keys.iter().all(|col| col[k].is_some())
                && group_keys.iter().all(|col| col[k].is_some())
                && coord_vars.iter().all(|v| numeric(v, k).is_some());
            if valid {
                if f != 1.0 && command.repeated.is_some() {
                    return Err(Error(
                        "MIXED with REPEATED takes no frequency weight other than 1".into(),
                    ));
                }
                if collapse {
                    rows.push(k);
                    copies.push(f);
                } else {
                    if rows.len() as f64 + f > MOST_CASES {
                        return Err(Error(format!(
                            "MIXED: the frequency weights add up to more than {MOST_CASES} cases, which is more than the model can hold"
                        )));
                    }
                    rows.extend(std::iter::repeat_n(k, f as usize));
                }
            }
        }
        if rows.is_empty() {
            return Err(Error(
                "MIXED: no case has valid values on every variable".into(),
            ));
        }
        let mut levels: Vec<Vec<Key>> = Vec::new();
        for col in &factor_keys {
            let mut found: Vec<Key> =
                distinct_keys(rows.iter().map(|&k| col[k].as_ref().expect("valid")));
            // the last level is the reference: GENLINMIXED may sort down or keep the order met
            match glmm.map_or(GenlinOrder::Ascending, |g| g.command.inputs_order) {
                GenlinOrder::Ascending => found.sort_by(|a, b| a.compare(b)),
                GenlinOrder::Descending => found.sort_by(|a, b| b.compare(a)),
                GenlinOrder::Data => {}
            }
            levels.push(found);
        }
        if copies.is_empty() {
            copies = vec![1.0; rows.len()];
        }
        // N: the cases the rows stand for
        let total: f64 = copies.iter().sum();
        if !total.is_finite() {
            return Err(Error(
                "MIXED: the frequency weights add up to more than the largest number".into(),
            ));
        }
        let labels = Shown::labels(shown.currencies.clone());
        // each factor's levels in ascending order, as positions in its own order (GENLINMIXED
        // may order them down or as the data meet them), to find a case's level by bisection
        let ascending: Vec<Vec<usize>> = levels
            .iter()
            .map(|ls| {
                let mut up: Vec<usize> = (0..ls.len()).collect();
                up.sort_by(|&a, &b| ls[a].compare(&ls[b]));
                up
            })
            .collect();
        let mut d = Data {
            factors: factor_names.clone(),
            factor_texts: factor_vars.iter().map(|v| shown.variable(v)).collect(),
            values: factor_vars
                .iter()
                .zip(&levels)
                .map(|(v, ls)| ls.iter().map(|k| key_value_text(v, k)).collect())
                .collect(),
            labels: factor_vars
                .iter()
                .zip(&levels)
                .map(|(v, ls)| ls.iter().map(|k| labels.value(v, k)).collect())
                .collect(),
            labelled: factor_vars.iter().any(|v| !v.value_labels().is_empty())
                && shown.values != Show::Plain,
            covariates: covariate_names.clone(),
            level: rows
                .iter()
                .map(|&k| {
                    factor_keys
                        .iter()
                        .zip(&levels)
                        .zip(&ascending)
                        .map(|((col, ls), up)| {
                            let key = col[k].as_ref().expect("valid");
                            let at = up
                                .binary_search_by(|&i| ls[i].compare(key))
                                .expect("a level");
                            up[at]
                        })
                        .collect()
                })
                .collect(),
            cov: rows
                .iter()
                .map(|&k| {
                    cov_vars
                        .iter()
                        .map(|v| numeric(v, k).expect("valid"))
                        .collect()
                })
                .collect(),
            y: rows
                .iter()
                .map(|&k| vec![target(k).expect("valid")])
                .collect(),
            f: copies.clone(),
            g: rows
                .iter()
                .map(|&k| {
                    regwgt
                        .as_ref()
                        .map_or(1.0, |v| numeric(v, k).expect("valid"))
                })
                .collect(),
            case: rows.clone(),
        };
        let n = rows.len();
        let coords: Vec<Vec<f64>> = if coord_vars.is_empty() {
            Vec::new()
        } else {
            rows.iter()
                .map(|&k| {
                    coord_vars
                        .iter()
                        .map(|v| numeric(v, k).expect("valid"))
                        .collect()
                })
                .collect()
        };
        let covariate_texts: Vec<String> = cov_vars.iter().map(|v| shown.variable(v)).collect();
        let relabel = |effects: &mut Vec<Effect>| {
            for e in effects
                .iter_mut()
                .filter(|e| !e.is_intercept() && !e.label.contains('('))
            {
                let parts = e.parts.iter().map(|p| match p {
                    Part::Factor(f) => d.factor_texts[*f].clone(),
                    Part::Covariate(c) => covariate_texts[*c].clone(),
                });
                e.label = parts.collect::<Vec<_>>().join(" * ");
            }
        };
        // the fixed part
        let mut terms: Vec<Term> = command
            .fixed
            .iter()
            .filter(|t| !t.variables.is_empty())
            .cloned()
            .collect();
        if command.intercept {
            terms.insert(0, intercept_term());
        }
        let mut fixed_effects = effects_of(&terms, &factor_names, &covariate_names)?;
        relabel(&mut fixed_effects);
        crate::glm::check_columns("MIXED", &d, &fixed_effects)?;
        let fixed = Fit::new_centered(&d, fixed_effects, &d.y, command.singular);
        let kept: Vec<usize> = (0..fixed.p).filter(|&j| !fixed.redundant[j]).collect();
        let p = kept.len();
        if total <= p as f64 {
            return Err(Error(format!(
                "MIXED: {total} cases are too few for {p} fixed parameters"
            )));
        }
        // the random part
        let empty = vec![Vec::new(); n];
        let mut random_fits = Vec::new();
        let mut blocks = Vec::new();
        let mut nz = Vec::new();
        let mut subject = Vec::new();
        let mut subject_counts = Vec::new();
        // the first case of every subject, for its label
        let mut subject_first: Vec<Vec<usize>> = Vec::new();
        let mut members: Vec<Vec<Vec<usize>>> = Vec::new();
        let group_column = |name: &String| {
            let at = group_names
                .iter()
                .position(|g| g.eq_ignore_ascii_case(name))
                .expect("listed");
            &group_keys[at]
        };
        // "site = 1, arm = 2": the values of `names` in the case at row position i
        let level_label = |names: &[&String], i: usize| -> String {
            names
                .iter()
                .map(|v| {
                    let at = group_names
                        .iter()
                        .position(|g| g.eq_ignore_ascii_case(v))
                        .expect("listed");
                    let key = group_keys[at][rows[i]].as_ref().expect("valid");
                    format!("{v} = {}", shown.value(&group_vars[at], key))
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        // the residual block comes first; its size is known once REPEATED is read
        let mut warnings = Vec::new();
        let mut has_long_subject = false;
        let mut spatial_lines = HashMap::new();
        let repeated = match &command.repeated {
            Some(rep) => {
                let subject_cols: Vec<&Vec<Option<Key>>> =
                    rep.subject.iter().map(group_column).collect();
                let grouping_cols: Vec<&Vec<Option<Key>>> =
                    rep.grouping.iter().map(group_column).collect();
                // each GROUPING level has its own residual block; a subject's cases of two
                // levels share nothing, so the model's subject is the subject within its level
                let (_, own_subjects) = index_by(&rows, &subject_cols);
                let (res_group, res_levels) = index_by(&rows, &grouping_cols);
                let both: Vec<&Vec<Option<Key>>> =
                    subject_cols.iter().chain(&grouping_cols).copied().collect();
                let (subj, subjects) = index_by(&rows, &both);
                has_long_subject = matches!(
                    rep.covtype,
                    CovType::UnAr1 | CovType::UnCs | CovType::Arma11
                ) && subjects.iter().any(|rows| rows.len() > LARGEST_GROUP);
                // a Kronecker structure: the KRONECKER levels index its first factor and the
                // repeated variables not in that list its second, level l1 * (second levels) + l2
                let kronecker = rep.covtype.is_kronecker();
                let second_vars: Vec<String> = rep
                    .variables
                    .iter()
                    .filter(|v| {
                        !(kronecker && rep.kronecker.iter().any(|k| k.eq_ignore_ascii_case(v)))
                    })
                    .cloned()
                    .collect();
                if second_vars.is_empty() {
                    return Err(Error(
                        "MIXED: KRONECKER needs a list other than the repeated variables; the two lists may share some variables"
                            .into(),
                    ));
                }
                let second_cols: Vec<&Vec<Option<Key>>> =
                    second_vars.iter().map(group_column).collect();
                let (second_of, distinct) = index_by(&rows, &second_cols);
                let kron_cols: Vec<&Vec<Option<Key>>> = match kronecker {
                    true => rep.kronecker.iter().map(group_column).collect(),
                    false => Vec::new(),
                };
                // without KRONECKER one first level
                let (first_of, kron_distinct) = index_by(&rows, &kron_cols);
                for members in &own_subjects {
                    let mut seen: Vec<usize> = members
                        .iter()
                        .map(|&i| first_of[i] * distinct.len() + second_of[i])
                        .collect();
                    seen.sort_unstable();
                    if seen.windows(2).any(|w| w[0] == w[1]) {
                        return Err(Error(if kronecker {
                            "MIXED: a subject of REPEATED has the same pair of KRONECKER and repeated levels twice".into()
                        } else {
                            "MIXED: a subject of REPEATED has the same repeated level twice".into()
                        }));
                    }
                }
                let mut covtype = rep.covtype;
                if covtype == CovType::Vc {
                    warnings.push(
                        "MIXED: COVTYPE(VC) on REPEATED is run as DIAG, one variance per level"
                            .to_string(),
                    );
                    covtype = CovType::Diag;
                }
                // Refuse before allocating per-level parameter pairs or spatial distances.
                if !matches!(covtype, CovType::Id | CovType::Diag)
                    && let Some(big) = subjects
                        .iter()
                        .filter(|m| m.len() > LARGEST_GROUP)
                        .filter(|m| {
                            if !long::structured(covtype) {
                                return true;
                            }
                            if covtype.is_spatial() {
                                let Some(line) = long::layout(&coords, m) else {
                                    return true;
                                };
                                spatial_lines.insert(m[0], line);
                            }
                            false
                        })
                        .map(Vec::len)
                        .max()
                {
                    let (subject, types) = if glmm.is_some() {
                        (
                            "REPEATED_MEASURES",
                            "IDENTITY, DIAGONAL, VARIANCE_COMPONENTS, AR1, ARMA11, COMPOUND_SYMMETRY, UN_AR1, UN_CS, SP_EXPONENTIAL or SP_POWER",
                        )
                    } else {
                        (
                            "REPEATED",
                            "ID, DIAG, VC, AR1, ARMA11, CS, CSR, UN_AR1, UN_CS, SP_EXPONENTIAL or SP_POWER",
                        )
                    };
                    return Err(Error(format!(
                        "MIXED: a subject of {subject} has {big} cases. Over {LARGEST_GROUP} cases the residual structure must be {types}. Both spatial types require all but at most 32 distinct positions per subject to lie exactly on a straight line in SPCOORDS"
                    )));
                }
                // each GROUPING level's block covers the levels its cases have, numbered in
                // order within the level: a level no case of the group has would enter nothing
                let mut level = vec![0; rows.len()];
                let mut present: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
                for gl in 0..res_levels.len() {
                    let cases: Vec<usize> =
                        (0..rows.len()).filter(|&i| res_group[i] == gl).collect();
                    let own = |of: &[usize]| {
                        let mut v: Vec<usize> = cases.iter().map(|&i| of[i]).collect();
                        v.sort_unstable();
                        v.dedup();
                        v
                    };
                    let (firsts, seconds) = (own(&first_of), own(&second_of));
                    for &i in &cases {
                        let f = firsts.binary_search(&first_of[i]).expect("present");
                        let l = seconds.binary_search(&second_of[i]).expect("present");
                        level[i] = f * seconds.len() + l;
                    }
                    present.push((firsts, seconds));
                }
                let mut start = 0;
                for (gl, (firsts, seconds)) in present.iter().enumerate() {
                    let second = if kronecker { seconds.len() } else { 1 };
                    let dim = firsts.len() * seconds.len();
                    let mut block = Block::new(covtype, dim, Vec::new(), start, second);
                    if gl == 0 && block.covtype != covtype {
                        warnings.push(one_level(covtype, "REPEATED"));
                    }
                    if block.covtype.is_spatial() {
                        // the rate of each level starts from the distances within its subjects
                        let (mut near, mut all) = (Vec::new(), Vec::new());
                        for members in subjects.iter().filter(|m| res_group[m[0]] == gl) {
                            if members.len() > LARGEST_GROUP {
                                long::nearest(
                                    &coords,
                                    members,
                                    &spatial_lines[&members[0]],
                                    1.0,
                                    &mut near,
                                );
                                continue;
                            }
                            for &a in members {
                                let to: Vec<f64> = members
                                    .iter()
                                    .filter(|&&c| c != a)
                                    .map(|&c| distance(&coords[a], &coords[c], 1.0))
                                    .filter(|d| *d > 0.0)
                                    .collect();
                                // 1 - rho ln d is 1 at d = 1 and above 1 closer: distinct points
                                // need d above 1, and a distance that only rounding moves off 1
                                // (1.4 - 0.4) counts as 1
                                if block.covtype == CovType::SpLinl
                                    && let Some(d) = to.iter().copied().find(|d| *d <= 1.0 + 1e-12)
                                {
                                    let d = (d * 1e12).round() / 1e12;
                                    let label = rep
                                        .subject
                                        .iter()
                                        .map(|v| {
                                            let at = group_names
                                                .iter()
                                                .position(|g| g.eq_ignore_ascii_case(v))
                                                .expect("listed");
                                            let key =
                                                group_keys[at][rows[a]].as_ref().expect("valid");
                                            format!("{v} = {}", shown.value(&group_vars[at], key))
                                        })
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    return Err(Error(format!(
                                        "MIXED: SP_LINEARLOG needs the measurements of a subject more than 1 apart, but two of the subject {label} are {d} apart; rescale the coordinates"
                                    )));
                                }
                                near.extend(to.iter().copied().reduce(f64::min));
                                if matches!(block.covtype, CovType::SpLin | CovType::SpLinl) {
                                    all.extend(to);
                                }
                            }
                        }
                        if matches!(block.covtype, CovType::SpExp | CovType::SpGau | CovType::SpSph)
                            && let Some(size) = near.iter().copied().reduce(f64::max)
                            // Leave headroom for the cubic reciprocal in the second derivative.
                            && !size.powi(4).is_normal()
                        {
                            let unit =
                                crate::matrix_functions::unit_scale(size.min(f64::MAX)).recip();
                            block.range_unit = unit;
                            near.clear();
                            // A positive gap that rounds to zero still counts in the mean.
                            for members in subjects.iter().filter(|m| res_group[m[0]] == gl) {
                                if members.len() > LARGEST_GROUP {
                                    long::nearest(
                                        &coords,
                                        members,
                                        &spatial_lines[&members[0]],
                                        unit,
                                        &mut near,
                                    );
                                    continue;
                                }
                                for &a in members {
                                    near.extend(
                                        members
                                            .iter()
                                            .filter(|&&c| coords[a] != coords[c])
                                            .map(|&c| distance(&coords[a], &coords[c], unit))
                                            .reduce(f64::min),
                                    );
                                }
                            }
                        }
                        block.spatial_start = spatial_start(block.covtype, &near, &all);
                        if block.covtype == CovType::SpPow
                            && matches!(block.spatial_start, 0.0 | 1.0)
                            && subjects
                                .iter()
                                .any(|m| m.len() > LARGEST_GROUP && res_group[m[0]] == gl)
                        {
                            let group = if rep.grouping.is_empty() {
                                String::new()
                            } else {
                                let names: Vec<_> = rep.grouping.iter().collect();
                                format!(" for {}", level_label(&names, res_levels[gl][0]))
                            };
                            return Err(Error(format!(
                                "MIXED: the SP_POWER starting correlation{group} rounds to {} and cannot be represented in the original coordinate units. Rescale the coordinates",
                                block.spatial_start
                            )));
                        }
                    }
                    too_few_levels(&block, "REPEATED")?;
                    start += block.count;
                    blocks.push(block);
                }
                if !rep.coords.is_empty() && !covtype.is_spatial() {
                    warnings.push(
                        "MIXED: SPCOORDS is ignored, since the residual structure is not a spatial one"
                            .to_string(),
                    );
                }
                // the subjects of each level
                let level_subjects: Vec<usize> = (0..res_levels.len())
                    .map(|gl| subjects.iter().filter(|m| res_group[m[0]] == gl).count())
                    .collect();
                Some((
                    subj,
                    level,
                    level_subjects,
                    (distinct, second_vars),
                    (kron_distinct, present),
                    res_group,
                    res_levels,
                ))
            }
            None => {
                let mut block = Block::new(CovType::Id, 1, Vec::new(), 0, 1);
                if glmm.is_some_and(|g| g.unit_scale) {
                    block.count = 0;
                }
                blocks.push(block);
                None
            }
        };
        let residuals = blocks.len();
        let mut start: usize = blocks.iter().map(|b| b.count).sum();
        // a nominal target: its categories' random effects are subjects of their own (see
        // Multi::expand), so GROUPING by the target gives each category its own block
        let nominal = glmm.and_then(|g| g.multi.as_ref()).filter(|m| !m.ordinal);
        let is_target =
            |name: &String| glmm.is_some() && name.eq_ignore_ascii_case(&command.dependent);
        // for each random block: its RANDOM subcommand, its GROUPING level ("" without one) and
        // the category of a nominal target it belongs to
        let mut random_of: Vec<usize> = Vec::new();
        let mut random_level: Vec<String> = Vec::new();
        let mut random_category: Vec<Option<usize>> = Vec::new();
        for (rk, r) in command.random.iter().enumerate() {
            let mut effects = effects_of(&r.terms, &factor_names, &covariate_names)?;
            relabel(&mut effects);
            crate::glm::check_columns("MIXED", &d, &effects)?;
            let by_category = nominal.is_some() && r.grouping.iter().any(is_target);
            let case_fields: Vec<&String> = r
                .grouping
                .iter()
                .filter(|g| !(by_category && is_target(g)))
                .collect();
            let grouping_cols: Vec<&Vec<Option<Key>>> =
                case_fields.iter().map(|g| group_column(g)).collect();
            let (group_index, group_levels) = index_by(&rows, &grouping_cols);
            let categories: Vec<Option<usize>> = match nominal {
                Some(m) if by_category => (0..m.rows()).map(Some).collect(),
                _ => vec![None],
            };
            let target_written = r.grouping.iter().find(|g| is_target(g));
            let all_subjects = (!r.subject.is_empty()).then(|| {
                let cols: Vec<&Vec<Option<Key>>> = r.subject.iter().map(group_column).collect();
                index_by(&rows, &cols).1
            });
            for (gl, level_rows) in group_levels.iter().enumerate() {
                for &category in &categories {
                    let mut fit = Fit::new(&d, effects.clone(), &empty, command.singular);
                    let design = fit.design(&d);
                    // under GROUPING a column that no case of this level has would enter
                    // nothing: the block covers only the columns of its own cases
                    let at: Vec<Option<usize>> = match case_fields.is_empty() {
                        true => (0..fit.p).map(Some).collect(),
                        false => keep_columns(&mut fit, &|j| {
                            design
                                .iter()
                                .zip(&group_index)
                                .any(|(row, &g)| g == gl && row[j] != 0.0)
                        }),
                    };
                    let effect_of: Vec<usize> = fit
                        .effects
                        .iter()
                        .enumerate()
                        .flat_map(|(k, e)| std::iter::repeat_n(k, e.cells.len()))
                        .collect();
                    let block = Block::new(r.covtype, effect_of.len(), effect_of, start, 1);
                    if random_of.last() != Some(&rk) && block.covtype != r.covtype {
                        warnings.push(one_level(r.covtype, "RANDOM"));
                    }
                    too_few_levels(&block, "RANDOM")?;
                    start += block.count;
                    blocks.push(block);
                    // a case of another level has no column in this block
                    nz.push(
                        design
                            .iter()
                            .zip(&group_index)
                            .map(|(row, &g)| {
                                row.iter()
                                    .enumerate()
                                    .filter(|(_, v)| g == gl && **v != 0.0)
                                    .filter_map(|(j, v)| at[j].map(|j| (j, *v)))
                                    .collect::<Vec<_>>()
                            })
                            .collect::<Vec<_>>(),
                    );
                    match &all_subjects {
                        None => {
                            subject.push(vec![0; n]);
                            subject_counts.push(1);
                            subject_first.push(vec![level_rows[0]]);
                            members.push(vec![level_rows.clone()]);
                        }
                        Some(all) => {
                            // the subjects with a case of this level, in their order
                            let kept: Vec<Vec<usize>> = all
                                .iter()
                                .map(|m| {
                                    m.iter()
                                        .copied()
                                        .filter(|&i| group_index[i] == gl)
                                        .collect::<Vec<_>>()
                                })
                                .filter(|m| !m.is_empty())
                                .collect();
                            let mut index = vec![0; n];
                            for (s, m) in kept.iter().enumerate() {
                                for &i in m {
                                    index[i] = s;
                                }
                            }
                            subject.push(index);
                            subject_counts.push(kept.len());
                            subject_first.push(kept.iter().map(|m| m[0]).collect());
                            members.push(kept);
                        }
                    }
                    random_fits.push(fit);
                    let mut label = level_label(&case_fields, level_rows[0]);
                    if let (Some(c), Some(m), Some(t)) = (category, nominal, target_written) {
                        if !label.is_empty() {
                            label.push_str(", ");
                        }
                        label.push_str(&format!("{t} = {}", m.label(c)));
                    }
                    random_of.push(rk);
                    random_level.push(label);
                    random_category.push(category);
                }
            }
        }
        let np = start;
        let mut parameter_units = vec![1.0; np];
        for b in &blocks[..residuals] {
            if b.range_unit != 1.0 {
                parameter_units[b.start + 1] = b.range_unit;
            }
        }
        // independent sets of cases
        let mut parent: Vec<usize> = (0..n).collect();
        let mut link = |key: (usize, usize, usize), i: usize, map: &mut HashMap<_, usize>| {
            let first = *map.entry(key).or_insert(i);
            let (a, b) = (find(&mut parent, first), find(&mut parent, i));
            if a != b {
                parent[a] = b;
            }
        };
        let mut map: HashMap<(usize, usize, usize), usize> = HashMap::new();
        for (k, block) in blocks[residuals..].iter().enumerate() {
            let diagonal = matches!(block.covtype, CovType::Vc | CovType::Id | CovType::Diag);
            for i in 0..n {
                for &(col, _) in &nz[k][i] {
                    let key = (k + 1, subject[k][i], if diagonal { col } else { 0 });
                    link(key, i, &mut map);
                }
            }
        }
        if let Some((subj, ..)) = &repeated {
            for (i, &s) in subj.iter().enumerate() {
                link((0, s, 0), i, &mut map);
            }
        }
        let mut by_root: HashMap<usize, Vec<usize>> = HashMap::new();
        for i in 0..n {
            by_root.entry(find(&mut parent, i)).or_default().push(i);
        }
        let mut groups: Vec<Vec<usize>> = by_root.into_values().collect();
        groups.sort();
        let mut group_of = vec![0; n];
        for (g, cases) in groups.iter().enumerate() {
            for &i in cases {
                group_of[i] = g;
            }
        }
        let fixed_x = fixed.design(&d);
        let y_values: Vec<f64> = d.y.iter().map(|y| y[0]).collect();
        let constant_first =
            glmm.is_none() && p > 0 && fixed_x.iter().all(|row| row[kept[0]] == 1.0);
        // Fit and test in the same centered columns. T has determinant one, so
        // the change of coordinates leaves the restricted likelihood unchanged.
        let map = if command.sstype == 1 && glmm.is_none() {
            fixed.forward_map()
        } else {
            None
        };
        let reduce = |row: &[f64]| -> Vec<f64> {
            kept.iter()
                .map(|&j| match map {
                    Some(c) => c.coordinate(row, j),
                    None => row[j],
                })
                .collect()
        };
        let mut model = Model {
            unit_residual: glmm.is_some_and(|g| g.unit_scale),
            y_shift: if constant_first {
                y_values
                    .iter()
                    .copied()
                    .find(|v| v.is_finite())
                    .unwrap_or(0.0)
            } else {
                0.0
            },
            y: y_values,
            x: fixed_x.iter().map(|row| reduce(row)).collect(),
            p,
            ml: command.ml,
            blocks,
            residuals,
            residual_group: repeated
                .as_ref()
                .map_or_else(Vec::new, |(.., res_group, _)| res_group.clone()),
            nz,
            subject,
            random_category,
            has_long_subject,
            repeated: repeated
                .as_ref()
                .map(|(subj, level, ..)| (subj.clone(), level.clone())),
            coords,
            spatial_lines,
            g: d.g.clone(),
            mult: if copies.iter().any(|&f| f != 1.0) {
                copies.clone()
            } else {
                Vec::new()
            },
            group_of,
            members,
            groups,
            parameter_units,
            case_blocks: None,
            cases: total,
        };
        // a multinomial target: a row per category but the last, with its own fixed columns
        let multi = glmm.and_then(|g| g.multi.as_ref());
        if let Some(m) = multi {
            m.expand(&mut model);
            if total <= model.p as f64 {
                return Err(Error(format!(
                    "MIXED: {total} cases are too few for {} fixed parameters",
                    model.p
                )));
            }
        }
        // start: the least squares residual variance shared out. Only a linear model fits the
        // target itself; a generalized one fits a working target on the link scale, whose
        // residuals the outer iterations make.
        let s2 = fixed.s[0][0] / (total - p as f64);
        if glmm.is_none_or(|g| g.linear()) && (s2.is_nan() || s2 <= 0.0) {
            return Err(Error(
                "MIXED: the fixed effects fit the dependent variable exactly".into(),
            ));
        }
        let share = s2 / (command.random.len() + 1) as f64;
        // EMMEANS holds covariates at their means over the cases, not weighted by REGWGT
        d.g = vec![1.0; n];
        let (fitted, more) = match glmm {
            Some(g) => g.fit(&mut model, &d.case, command)?,
            None => fit_model(&model, model.start_values(share, command), command)?,
        };
        warnings.extend(more);
        let p = model.p;
        // each parameter of the tables: its name and its place among the estimates, if any
        let mut params: Vec<(String, Option<usize>)> = Vec::new();
        for ef in &fixed.effects {
            for (k, cell) in ef.cells.iter().enumerate() {
                let at = kept.iter().position(|&c| c == ef.start + k);
                params.push((parameter_name(&d, ef, cell), at));
            }
        }
        if let Some(m) = multi {
            params = m.parameters(params);
        }
        let dep_text = shown.variable(&dependent);
        let caption = format!("Dependent Variable: {dep_text}.");
        let e = &fitted.eval;
        let sigma = fitted.sigma.as_ref();
        let residual_df = total - p as f64;
        let kr = if command.df_method == DfMethod::KenwardRoger {
            // W is the inverse of the expected information, as the method was published
            let w = cholesky_inverse(&e.hess_expected).map(|(inv, _)| {
                inv.iter()
                    .map(|row| row.iter().map(|v| 2.0 * v).collect())
                    .collect()
            });
            let kr = w.and_then(|w| Kr::new(e, w));
            if kr.is_none() {
                warnings.push("MIXED: the Kenward-Roger adjustment cannot be made (the expected information of the covariance parameters is singular or the adjusted covariance is not positive definite), so the degrees of freedom are Satterthwaite's".into());
            } else if command.ml {
                // the method was derived for REML; with ML it still runs, flagged
                warnings.push("MIXED: the Kenward-Roger adjustment is meant for REML estimates; with METHOD=ML it is only approximate".into());
            }
            kr
        } else {
            None
        };
        let robust = glmm.filter(|g| g.command.robust).and_then(|g| {
            // the DATA_STRUCTURE subject of each row of the model (a multinomial target has a
            // row per category but the last of each case)
            let columns: Vec<Vec<Option<Key>>> = g
                .command
                .subjects
                .iter()
                .filter_map(|name| data.variable(name).ok())
                .map(|v| categories(&v, false))
                .collect();
            let cols: Vec<&Vec<Option<Key>>> = columns.iter().collect();
            let (of_row, _) = index_by(&d.case, &cols);
            let subject: Vec<usize> = if cols.is_empty() {
                Vec::new()
            } else {
                (0..model.y.len())
                    .map(|a| of_row[model.case_blocks.as_ref().map_or(a, |b| b.case[a])])
                    .collect()
            };
            let r = genlinmixed::robust(&model, e, command.df_method, &subject, &mut warnings);
            g.robust_used.set(r.is_some());
            r
        });
        // predictions with random effects, for SOLUTION on RANDOM, TEST after `|` and SAVE
        // every user of prediction df; SEPRED alone needs predictions without df
        let with_df = command.random.iter().any(|r| r.solution)
            || command.save.iter().any(|(t, _)| *t == MixedTemp::Dfpred)
            || command
                .tests
                .iter()
                .any(|t| t.random.iter().any(|r| !r.is_empty()));
        // GENLINMIXED intervals of the saved means
        let glmm_intervals = glmm.is_some_and(|g| {
            g.command
                .save
                .as_ref()
                .is_some_and(|s| s.intervals.is_some())
        });
        let with_df = with_df || glmm_intervals;
        let shifted = if with_df
            && command.df_method != DfMethod::Residual
            && let Some(sigma) = sigma
        {
            Predict::shifts(&mut model, e, &fitted.th, sigma)
        } else {
            Vec::new()
        };
        let inf = Infer {
            model: &model,
            e,
            sigma,
            residual_df: (command.df_method == DfMethod::Residual).then_some(residual_df),
            kr,
            robust,
        };
        // Satterthwaite's df with every covariance parameter held at its bound: none to come from
        let held = inf.residual_df.is_none() && inf.kr.is_none() && all_held(sigma);
        let mut tables = Vec::new();
        // labels shared by the tables: each random block's subject and GROUPING level suffix
        // and the owner of each of its covariance parameters (VC: the effect, otherwise all its
        // effects)
        let level_suffix = |label: &String| -> String {
            if label.is_empty() {
                String::new()
            } else {
                format!(" [{label}]")
            }
        };
        let subject_suffix: Vec<String> = random_of
            .iter()
            .zip(&random_level)
            .map(|(&rk, label)| {
                let r = &command.random[rk];
                let subject = if r.subject.is_empty() {
                    String::new()
                } else {
                    format!(" [subject = {}]", r.subject.join(" * "))
                };
                format!("{subject}{}", level_suffix(label))
            })
            .collect();
        let random_groups: Vec<Vec<String>> = random_fits
            .iter()
            .enumerate()
            .map(|(k, fit)| {
                let sfx = &subject_suffix[k];
                let block = &model.blocks[k + model.residuals];
                if block.covtype == CovType::Vc {
                    fit.effects
                        .iter()
                        .map(|ef| format!("{}{sfx}", ef.label))
                        .collect()
                } else {
                    let all: Vec<&str> = fit.effects.iter().map(|ef| ef.label.as_str()).collect();
                    vec![format!("{}{sfx}", all.join(" + ")); block.count]
                }
            })
            .collect();
        let residual_group = if command.repeated.is_some() {
            "Repeated Measures"
        } else {
            "Residual"
        };
        // the label of each residual block: with GROUPING, its level too
        let residual_labels: Vec<String> = match (&command.repeated, &repeated) {
            (Some(rep), Some((.., res_levels))) if !rep.grouping.is_empty() => {
                let names: Vec<&String> = rep.grouping.iter().collect();
                res_levels
                    .iter()
                    .map(|m| format!("{residual_group} [{}]", level_label(&names, m[0])))
                    .collect()
            }
            _ => vec![residual_group.to_string()],
        };

        // Case Processing Summary: the sorted values of the factors, repeated variables and
        // subject variables among the cases used
        if command.print.cps {
            let mut out = Vec::new();
            let lists = factor_names.iter().chain(&group_names);
            let mut listed: Vec<&String> = Vec::new();
            for name in lists {
                if listed.iter().any(|l| l.eq_ignore_ascii_case(name)) {
                    continue;
                }
                listed.push(name);
                let (var, col) = match factor_names.iter().position(|f| f == name) {
                    Some(f) => (&factor_vars[f], &factor_keys[f]),
                    None => {
                        let at = group_names.iter().position(|g| g == name).expect("listed");
                        (&group_vars[at], &group_keys[at])
                    }
                };
                let (_, members) = index_by(&rows, &[col]);
                for (m, list) in members.iter().enumerate() {
                    let key = col[rows[list[0]]].as_ref().expect("valid");
                    let count: f64 = list.iter().map(|&i| copies[i]).sum();
                    out.push(vec![
                        text(if m == 0 {
                            shown.variable(var)
                        } else {
                            String::new()
                        }),
                        text(shown.value(var, key)),
                        Cell::Number(count),
                        Cell::Number(100.0 * count / total),
                    ]);
                }
            }
            out.push(vec![
                text("Total"),
                Cell::Empty,
                Cell::Number(total),
                Cell::Number(100.0),
            ]);
            tables.push(table(
                "Case Processing Summary",
                2,
                plain(&["", "", "N", "Percent"]),
                out,
                Some("Cases used, each counted as many times as its frequency weight.".into()),
            ));
        }
        // Descriptive Statistics of the dependent and covariates in each cell of the factors
        if command.print.descriptives {
            let mut cells: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by(|&a, &b| d.level[a].cmp(&d.level[b]));
            for i in order {
                match cells.last_mut() {
                    Some((lv, members)) if *lv == d.level[i] => members.push(i),
                    _ => cells.push((d.level[i].clone(), vec![i])),
                }
            }
            let mut vars: Vec<(String, Vec<f64>)> =
                vec![(dep_text.clone(), d.y.iter().map(|y| y[0]).collect())];
            for (c, t) in covariate_texts.iter().enumerate() {
                vars.push((t.clone(), d.cov.iter().map(|row| row[c]).collect()));
            }
            let stats = |members: &[usize]| -> Vec<Cell> {
                let m: f64 = members.iter().map(|&i| copies[i]).sum();
                let mut row = vec![Cell::Number(m)];
                for (_, values) in &vars {
                    let mean = members.iter().map(|&i| copies[i] * values[i]).sum::<f64>() / m;
                    let ss: f64 = members
                        .iter()
                        .map(|&i| copies[i] * (values[i] - mean).powi(2))
                        .sum();
                    row.push(Cell::Number(mean));
                    row.push(number((m > 1.0).then(|| (ss / (m - 1.0)).sqrt())));
                }
                row
            };
            let headers = factor_names.len().max(1);
            let mut out = Vec::new();
            for (ci, (lv, members)) in cells.iter().enumerate() {
                if factor_names.is_empty() {
                    break;
                }
                let mut row: Vec<Cell> = lv
                    .iter()
                    .enumerate()
                    .map(|(f, &l)| {
                        let changed = ci == 0 || cells[ci - 1].0[..=f] != lv[..=f];
                        text(if changed {
                            shown.value(&factor_vars[f], &levels[f][l])
                        } else {
                            String::new()
                        })
                    })
                    .collect();
                row.extend(stats(members));
                out.push(row);
            }
            let mut total = vec![text("Total")];
            total.extend(std::iter::repeat_n(Cell::Empty, headers - 1));
            total.extend(stats(&(0..n).collect::<Vec<_>>()));
            out.push(total);
            let mut columns: Vec<(String, String)> = if factor_names.is_empty() {
                plain(&[""])
            } else {
                factor_vars
                    .iter()
                    .map(|v| (String::new(), shown.variable(v)))
                    .collect()
            };
            columns.push((String::new(), "N".into()));
            for (name, _) in &vars {
                columns.push((name.clone(), "Mean".into()));
                columns.push((name.clone(), "Std. Deviation".into()));
            }
            tables.push(table(
                "Descriptive Statistics",
                headers,
                columns,
                out,
                Some(caption.clone()),
            ));
        }

        // Model Dimension
        let mut rows_md: Vec<Vec<Cell>> = Vec::new();
        let mut total_levels = 0usize;
        let mut total_params = 0usize;
        for (i, ef) in fixed.effects.iter().enumerate() {
            let params = ef.range().filter(|&j| !fixed.redundant[j]).count();
            // the thresholds of an ordinal target take the intercept's place, and a nominal
            // one has every parameter once per category but the last
            let (label, levels, params) = match multi {
                Some(m) if m.ordinal && ef.is_intercept() => {
                    ("Threshold".to_string(), m.rows(), m.rows())
                }
                Some(m) if !m.ordinal => (ef.label.clone(), ef.cells.len(), params * m.rows()),
                _ => (ef.label.clone(), ef.cells.len(), params),
            };
            total_levels += levels;
            total_params += params;
            rows_md.push(vec![
                text(if i == 0 { "Fixed Effects" } else { "" }),
                text(label),
                Cell::Number(levels as f64),
                Cell::Empty,
                Cell::Number(params as f64),
                Cell::Empty,
                Cell::Empty,
            ]);
        }
        for (k, fit) in random_fits.iter().enumerate() {
            let r = &command.random[random_of[k]];
            let block = &model.blocks[k + model.residuals];
            total_params += block.count;
            let subjects = r.subject.join(" * ");
            let level = level_suffix(&random_level[k]);
            for (i, ef) in fit.effects.iter().enumerate() {
                total_levels += ef.cells.len();
                let params = match block.covtype {
                    CovType::Vc => Some(1.0),
                    _ if i == 0 => Some(block.count as f64),
                    _ => None,
                };
                rows_md.push(vec![
                    text(if k == 0 && i == 0 {
                        "Random Effects"
                    } else {
                        ""
                    }),
                    text(format!("{}{level}", ef.label)),
                    Cell::Number(ef.cells.len() as f64),
                    text(structure_name(block.covtype)),
                    number(params),
                    text(subjects.clone()),
                    Cell::Empty,
                ]);
            }
        }
        match (&command.repeated, &repeated) {
            (Some(rep), Some((_, _, level_subjects, (_, second_vars), ..))) => {
                let effect = if rep.covtype.is_kronecker() {
                    // the first factor by the second, as the structure's name says
                    format!(
                        "{} by {}",
                        rep.kronecker.join(" * "),
                        second_vars.join(" * ")
                    )
                } else {
                    rep.variables.join(" * ")
                };
                // one row per GROUPING level, each with its own block and subjects
                for (g, block) in model.blocks[..model.residuals].iter().enumerate() {
                    total_levels += block.dim;
                    total_params += block.count;
                    let level = residual_labels[g]
                        .strip_prefix(residual_group)
                        .unwrap_or_default();
                    rows_md.push(vec![
                        text(if g == 0 { "Repeated Effects" } else { "" }),
                        text(format!("{effect}{level}")),
                        Cell::Number(block.dim as f64),
                        text(structure_name(block.covtype)),
                        Cell::Number(block.count as f64),
                        text(rep.subject.join(" * ")),
                        Cell::Number(level_subjects[g] as f64),
                    ]);
                }
            }
            _ if !model.unit_residual => {
                total_params += 1;
                rows_md.push(vec![
                    text("Residual"),
                    Cell::Empty,
                    Cell::Empty,
                    Cell::Empty,
                    Cell::Number(1.0),
                    Cell::Empty,
                    Cell::Empty,
                ]);
            }
            _ => {}
        }
        rows_md.push(vec![
            text("Total"),
            Cell::Empty,
            Cell::Number(total_levels as f64),
            Cell::Empty,
            Cell::Number(total_params as f64),
            Cell::Empty,
            Cell::Empty,
        ]);
        tables.push(table(
            "Model Dimension",
            2,
            plain(&[
                "",
                "",
                "Number of Levels",
                "Covariance Structure",
                "Number of Parameters",
                "Subject Variables",
                "Number of Subjects",
            ]),
            rows_md,
            Some(caption.clone()),
        ));

        // Raw parameter rows of T for the solution, covariance and history tables.
        let parameter = |at: usize| {
            if map.is_some() {
                let mut full = vec![0.0; fixed.p];
                full[kept[at]] = 1.0;
                reduce(&full)
            } else {
                let mut l = vec![0.0; p];
                l[at] = 1.0;
                l
            }
        };
        let units = &model.parameter_units;
        let mut range_loss = false;
        let mut reported = |result: f64, unit: f64| {
            if unit != 1.0 && (result == 0.0 || result.is_infinite()) {
                range_loss = true;
                Cell::Empty
            } else {
                number(Some(result))
            }
        };
        // Iteration History: every n-th iteration from the start, and the last
        if let Some(every) = command.print.history {
            let mut columns = plain(&["Iteration", "Update Type", "Number of Step-halvings"]);
            columns.push((
                String::new(),
                if command.ml {
                    "-2 Log Likelihood".into()
                } else {
                    "-2 Restricted Log Likelihood".into()
                },
            ));
            for (k, block) in model.blocks.iter().enumerate() {
                for (i, name) in block.names().into_iter().enumerate() {
                    let label = match k {
                        0 if command.repeated.is_none() => residual_group.to_string(),
                        k if k < model.residuals => format!("{} {name}", residual_labels[k]),
                        _ => format!("{} {name}", random_groups[k - model.residuals][i]),
                    };
                    columns.push(("Covariance Parameters".into(), label));
                }
            }
            for (name, at) in &params {
                if at.is_some() {
                    columns.push(("Fixed Effect Parameters".into(), name.clone()));
                }
            }
            let last = fitted.history.len().saturating_sub(1);
            let out = fitted
                .history
                .iter()
                .enumerate()
                .filter(|(at, h)| h.iteration % every == 0 || *at == last)
                .map(|(_, h)| {
                    let mut row = vec![
                        Cell::Number(h.iteration as f64),
                        text(h.update),
                        Cell::Number(h.halvings as f64),
                        Cell::Number(h.f),
                    ];
                    row.extend(h.th.iter().zip(units).map(|(&v, &u)| reported(v * u, u)));
                    row.extend(h.beta.iter().enumerate().map(|(i, &v)| {
                        Cell::Number(if map.is_some() {
                            dot(&parameter(i), &h.beta)
                        } else {
                            v
                        })
                    }));
                    row
                })
                .collect();
            tables.push(table(
                "Iteration History",
                1,
                columns,
                out,
                Some(caption.clone()),
            ));
        }

        // Information Criteria
        let m2ll = e.f;
        let (nn, dd) = if command.ml {
            (total, (p + np) as f64)
        } else {
            (total - p as f64, np as f64)
        };
        if nn - dd - 1.0 <= 0.0 {
            warnings.push(format!(
                "MIXED: AICC is left empty: it needs n > d + 1, and here n is {nn} and d is {dd}"
            ));
        }
        let criteria = [
            (
                if command.ml {
                    "-2 Log Likelihood"
                } else if glmm.is_some() {
                    "-2 Restricted Log Pseudo Likelihood"
                } else {
                    "-2 Restricted Log Likelihood"
                },
                m2ll,
            ),
            ("Akaike's Information Criterion (AIC)", m2ll + 2.0 * dd),
            (
                "Hurvich and Tsai's Criterion (AICC)",
                // defined only for n > d + 1
                if nn - dd - 1.0 > 0.0 {
                    m2ll + 2.0 * dd * nn / (nn - dd - 1.0)
                } else {
                    f64::NAN
                },
            ),
            ("Bozdogan's Criterion (CAIC)", m2ll + dd * (nn.ln() + 1.0)),
            ("Schwarz's Bayesian Criterion (BIC)", m2ll + dd * nn.ln()),
        ];
        tables.push(table(
            "Information Criteria",
            1,
            plain(&["", "Value"]),
            criteria
                .iter()
                .map(|(label, v)| vec![text(*label), number(Some(*v))])
                .collect(),
            Some(format!("Smaller values mean a better fit. {caption}")),
        ));

        // Type I or III Tests of Fixed Effects
        let mut tests = Vec::new();
        let type_l: Vec<Matrix> = (0..fixed.effects.len())
            .map(|i| {
                if command.sstype == 1 {
                    fixed.type1(i)
                } else {
                    fixed.type34(i, false)
                }
            })
            .collect();
        for (i, ef) in fixed.effects.iter().enumerate() {
            // the thresholds of an ordinal target are not tested
            if multi.is_some_and(|m| m.ordinal) && ef.is_intercept() {
                continue;
            }
            let mut l: Matrix = type_l[i].iter().map(|r| reduce(r)).collect();
            if let Some(m) = multi {
                l = m.l_rows(&l);
            }
            let Some((q, df, f)) = inf.f_test(&l, &vec![0.0; l.len()]) else {
                tests.push(vec![
                    text(ef.label.clone()),
                    Cell::Number(0.0),
                    Cell::Empty,
                    Cell::Empty,
                    Cell::Empty,
                ]);
                continue;
            };
            tests.push(vec![
                text(ef.label.clone()),
                Cell::Number(q as f64),
                number(Some(df)),
                number(Some(f)),
                number(Some(f_p(f, q as f64, df))),
            ]);
        }
        if !tests.is_empty() {
            tables.push(table(
                if command.sstype == 1 {
                    "Type I Tests of Fixed Effects"
                } else {
                    "Type III Tests of Fixed Effects"
                },
                1,
                plain(&["Source", "Numerator df", "Denominator df", "F", "Sig."]),
                tests,
                Some(if held {
                    format!("{caption}{HELD_NOTE}")
                } else {
                    caption.clone()
                }),
            ));
        }

        // Estimates of Fixed Effects
        let alpha = 1.0 - command.cin / 100.0;
        if command.print.solution && fixed.p > 0 {
            let mut columns = plain(&["Parameter", "Estimate", "Std. Error", "df", "t", "Sig."]);
            let group = ci_title(command.cin);
            columns.push((group.clone(), "Lower Bound".into()));
            columns.push((group, "Upper Bound".into()));
            let mut out = Vec::new();
            let mut redundant = false;
            for (name, at) in &params {
                let Some(at) = *at else {
                    redundant = true;
                    let mut row = vec![text(format!("{name} (redundant)")), Cell::Number(0.0)];
                    row.extend(std::iter::repeat_n(Cell::Empty, 6));
                    out.push(row);
                    continue;
                };
                let (b, se, df) = inf.estimate(&parameter(at));
                let t = b / se;
                let tc = t_crit(alpha, df);
                out.push(vec![
                    text(name.clone()),
                    number(Some(b)),
                    number(Some(se)),
                    number(Some(df)),
                    number(Some(t)),
                    number(Some(t_p(t, df))),
                    number(Some(b - tc * se)),
                    number(Some(b + tc * se)),
                ]);
            }
            let mut cap = caption.clone();
            if redundant {
                cap.push_str(" A parameter marked redundant is set to zero.");
            }
            if held {
                cap.push_str(HELD_NOTE);
            }
            tables.push(table(
                "Estimates of Fixed Effects",
                1,
                columns,
                out,
                Some(cap),
            ));
        }
        let names: Vec<String> = params.iter().map(|(n, _)| n.clone()).collect();
        let at = |j: usize| params[j].1;
        let raw_cov = if map.is_some() && (command.print.covb || command.print.corb) {
            let t: Matrix = (0..p).map(parameter).collect();
            Some(product(
                &product(&t, inf.cov()),
                &crate::matrix::transpose(&t),
            ))
        } else {
            None
        };
        let cov = raw_cov.as_ref().unwrap_or_else(|| inf.cov());
        if command.print.covb {
            tables.push(matrix_table(
                "Covariance Matrix for Estimates of Fixed Effects",
                &names,
                &|i, j| match (at(i), at(j)) {
                    (Some(a), Some(b)) => Cell::Number(cov[a][b]),
                    _ => Cell::Number(0.0),
                },
                caption.clone(),
            ));
        }
        if command.print.corb {
            tables.push(matrix_table(
                "Correlation Matrix for Estimates of Fixed Effects",
                &names,
                &|i, j| match (at(i), at(j)) {
                    (Some(a), Some(b)) => {
                        Cell::Number(cov[a][b] / geometric_mean(cov[a][a], cov[b][b]))
                    }
                    _ => Cell::Empty,
                },
                caption.clone(),
            ));
        }
        let part = FixedPart {
            inf,
            d: &d,
            fit: &fixed,
            // H only serves the estimability checks of TEST and EMMEANS
            h: if command.tests.is_empty()
                && command.emmeans.is_empty()
                && glmm.is_none_or(|g| g.command.emmeans.is_empty())
            {
                Vec::new()
            } else {
                fixed.h()
            },
            kept: &kept,
            coordinates: &reduce,
            cin: command.cin,
            dependent: &dep_text,
        };
        let needs_predict = with_df || command.save.iter().any(|(t, _)| *t == MixedTemp::Sepred);
        let predict = needs_predict.then_some(Predict {
            model: &model,
            e,
            th: &fitted.th,
            sigma,
            residual_df: (command.df_method == DfMethod::Residual).then_some(residual_df),
            shifted,
        });
        // coefficients after `|` of TEST: per effect of a RANDOM (only one may have it) or ALL
        // over every RANDOM in order; each subject gets them divided by the number of subjects
        let random_row = |given: &LRow| -> Result<(RandomRow, Vec<f64>), Error> {
            let mut coef: Vec<Vec<f64>> = random_fits.iter().map(|f| vec![0.0; f.p]).collect();
            for (effect, values) in given {
                let (k, range) = match effect {
                    None => {
                        let total: usize = random_fits.iter().map(|f| f.p).sum();
                        if values.len() != total {
                            return Err(Error(format!(
                                "TEST gives {} coefficients after '|' where the random effects have {total} parameters",
                                values.len()
                            )));
                        }
                        let mut at = values.iter();
                        for c in &mut coef {
                            for (v, x) in c.iter_mut().zip(&mut at) {
                                *v += x;
                            }
                        }
                        continue;
                    }
                    Some(term) => {
                        let mut found = None;
                        for (k, f) in random_fits.iter().enumerate() {
                            if let Some(ef) = find_effect(&d, &f.effects, term)? {
                                if found.is_some() {
                                    return Err(Error(format!(
                                        "TEST names {} after '|', which is on more than one RANDOM; give the random coefficients as bare values after '|'",
                                        term.label
                                    )));
                                }
                                found = Some((k, ef.range()));
                            }
                        }
                        found.ok_or_else(|| {
                            Error(format!(
                                "TEST names {} after '|', which is not a random effect",
                                term.label
                            ))
                        })?
                    }
                };
                if values.len() != range.len() {
                    return Err(Error(format!(
                        "TEST gives {} coefficients where the random effect has {} parameters",
                        values.len(),
                        range.len()
                    )));
                }
                for (j, v) in range.zip(values) {
                    coef[k][j] += v;
                }
            }
            let mut out = Vec::new();
            for (k, c) in coef.iter().enumerate() {
                let subjects = subject_counts[k];
                for s in 0..subjects {
                    for (col, v) in c.iter().enumerate().filter(|(_, v)| **v != 0.0) {
                        out.push((k, s, col, v / subjects as f64));
                    }
                }
            }
            Ok((out, coef.concat()))
        };
        let random_names: Vec<Vec<String>> = random_fits
            .iter()
            .map(|fit| {
                fit.effects
                    .iter()
                    .flat_map(|ef| ef.cells.iter().map(|cell| parameter_name(&d, ef, cell)))
                    .collect()
            })
            .collect();
        // the rows of the Estimable Function of a TEST: fixed, then one subject's random
        let random_columns: usize = random_fits.iter().map(|f| f.p).sum();
        let mut lmatrix_names = names.clone();
        for (k, sfx) in subject_suffix.iter().enumerate() {
            lmatrix_names.extend(random_names[k].iter().map(|n| format!("{n}{sfx}")));
        }
        for (k, t) in command.tests.iter().enumerate() {
            let random = predict.as_ref().map(|p| (p, &random_row as RandomBuilder));
            let lmatrix = command
                .print
                .lmatrix
                .then_some((lmatrix_names.as_slice(), random_columns));
            tables.extend(part.custom_test(k + 1, t, random, lmatrix, &mut warnings)?);
        }
        if command.print.lmatrix {
            let kind = if command.sstype == 1 { "I" } else { "III" };
            for (i, ef) in fixed.effects.iter().enumerate() {
                tables.push(l_table(
                    &format!("Estimable Function for {}", ef.label),
                    &names,
                    &type_l[i]
                        .iter()
                        .cloned()
                        .enumerate()
                        .map(|(r, l)| (format!("L{}", r + 1), l))
                        .collect::<Vec<_>>(),
                    format!("Type {kind} test of {}. {caption}", ef.label),
                ));
            }
        }
        // the predicted random effects of each random block of a RANDOM with SOLUTION
        for (k, &rk) in random_of.iter().enumerate() {
            let r = &command.random[rk];
            let Some(predict) = predict.as_ref().filter(|_| r.solution) else {
                continue;
            };
            let mut columns = plain(&[
                "Subject",
                "Parameter",
                "Estimate",
                "Std. Error",
                "df",
                "t",
                "Sig.",
            ]);
            let group = ci_title(command.cin);
            columns.push((group.clone(), "Lower Bound".into()));
            columns.push((group, "Upper Bound".into()));
            let zero = vec![0.0; p];
            let mut out = Vec::new();
            // a nominal target has the random effects of each subject once per category but
            // the last, as subjects s * rows + j of the expanded model; a block grouped by the
            // target has those of its own category only
            let per = multi.filter(|m| !m.ordinal).map_or(1, |m| m.rows());
            let only = model.random_category[k];
            let subjects = subject_first[k].iter().enumerate().flat_map(|(s, &first)| {
                (0..per)
                    .filter(move |&j| only.is_none_or(|c| c == j))
                    .map(move |j| (s * per + j, first, j))
            });
            for (s, first, j) in subjects {
                let mut label = r
                    .subject
                    .iter()
                    .map(|v| {
                        let at = group_names
                            .iter()
                            .position(|g| g.eq_ignore_ascii_case(v))
                            .expect("listed");
                        let key = group_keys[at][rows[first]].as_ref().expect("valid");
                        format!("{v} = {}", shown.value(&group_vars[at], key))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                if let Some(m) = multi.filter(|m| !m.ordinal) {
                    label.push_str(&format!("; {dep_text} = {}", m.label(j)));
                }
                for (col, name) in random_names[k].iter().enumerate() {
                    let (est, se, df) = predict.estimate(&zero, &vec![(k, s, col, 1.0)]);
                    if let Some(why) = predict.empty_reason(se, df) {
                        warn_empty(
                            &mut warnings,
                            &format!("the predicted random effects of {dep_text}"),
                            why,
                            "standard errors, df, confidence intervals and significances",
                        );
                    }
                    let t = est / se;
                    let tc = t_crit(alpha, df);
                    let mut row = vec![
                        text(if col == 0 {
                            label.clone()
                        } else {
                            String::new()
                        }),
                        text(name.clone()),
                    ];
                    row.extend(
                        [est, se, df, t, t_p(t, df), est - tc * se, est + tc * se]
                            .map(|v| number(Some(v))),
                    );
                    out.push(row);
                }
            }
            let effects: Vec<&str> = random_fits[k]
                .effects
                .iter()
                .map(|ef| ef.label.as_str())
                .collect();
            let subject = &subject_suffix[k];
            tables.push(table(
                "Estimates of Random Effects",
                2,
                columns,
                out,
                Some(format!(
                    "Predicted random effects (EBLUP) of {}{subject}. {caption}",
                    effects.join(" + ")
                )),
            ));
        }

        // Estimates of Covariance Parameters
        let mut columns = plain(&["", "", "Estimate"]);
        if command.print.testcov {
            columns.extend(plain(&["Std. Error", "Wald Z", "Sig."]));
            let group = ci_title(command.cin);
            columns.push((group.clone(), "Lower Bound".into()));
            columns.push((group, "Upper Bound".into()));
        }
        let z = normal_quantile(1.0 - alpha / 2.0);
        let mut cov_rows = Vec::new();
        let mut bound_names = Vec::new();
        let mut power_loss = false;
        let mut push_block = |block: &Block, groups: Vec<String>| {
            let names = block.names();
            let kinds = block.kinds();
            for i in 0..block.count {
                let s = block.start + i;
                let est = fitted.th[s];
                let unit = units[s];
                let first = i == 0 || groups[i] != groups[i - 1];
                let name = if command.repeated.is_none() && s == 0 {
                    String::new()
                } else {
                    names[i].clone()
                };
                let mut row = vec![
                    text(if first {
                        groups[i].clone()
                    } else {
                        String::new()
                    }),
                    text(name.clone()),
                    reported(est * unit, unit),
                ];
                if fitted.at_bound[s] {
                    let what = if name.is_empty() {
                        groups[i].clone()
                    } else {
                        format!("{} {}", groups[i], name)
                    };
                    bound_names.push(what);
                }
                if command.print.testcov {
                    // a variance at its bound has no standard error: it was left out of 2 H^-1
                    let se = sigma
                        .filter(|_| !fitted.at_bound[s])
                        .map_or(f64::NAN, |m| m[s][s].sqrt());
                    let derivative_unit = e.derivative_units[s];
                    let scaled_est = est / derivative_unit;
                    let wald = scaled_est / se;
                    let (lo, hi) = match kinds[i] {
                        Kind::Positive if unit != 1.0 => {
                            let w = z * se / est;
                            let center = est.ln() + unit.ln();
                            ((center - w).exp(), (center + w).exp())
                        }
                        Kind::Variance | Kind::Positive => {
                            let w = z * se / est;
                            (est * (-w).exp(), est * w.exp())
                        }
                        Kind::Correlation => {
                            let w = z * se / (1.0 - est * est);
                            ((est.atanh() - w).tanh(), (est.atanh() + w).tanh())
                        }
                        Kind::Unit => {
                            // logit(rho) +- z SE / (rho (1 - rho)), back through the logistic
                            let w = z * se / (scaled_est * (1.0 - est));
                            let logit = (est / (1.0 - est)).ln();
                            let back = |x: f64| {
                                let a = (-x.abs()).exp();
                                if x < 0.0 {
                                    a / (1.0 + a)
                                } else {
                                    1.0 / (1.0 + a)
                                }
                            };
                            (back(logit - w), back(logit + w))
                        }
                        Kind::General => (est - z * se, est + z * se),
                    };
                    let mut result = |value: f64, unit: f64| {
                        if kinds[i] == Kind::Unit && (value == 0.0 || value.is_infinite()) {
                            power_loss = true;
                            Cell::Empty
                        } else {
                            reported(value, unit)
                        }
                    };
                    row.extend([
                        result(se * derivative_unit * unit, unit),
                        result(wald, 1.0),
                        number(Some(normal_p(wald))),
                        result(lo, unit),
                        result(hi, unit),
                    ]);
                }
                cov_rows.push(row);
            }
        };
        for (g, block) in model.blocks[..model.residuals].iter().enumerate() {
            push_block(block, vec![residual_labels[g].clone(); block.count]);
        }
        for (k, groups) in random_groups.iter().enumerate() {
            push_block(&model.blocks[k + model.residuals], groups.clone());
        }
        if range_loss {
            warnings.push("MIXED: spatial range results outside the numeric range are left blank in the original coordinate units".into());
        }
        if power_loss {
            warnings
                .push("MIXED: SP_POWER results outside the numeric range are left blank.".into());
        }
        if !bound_names.is_empty() {
            let (one, verb) = if bound_names.len() == 1 {
                ("parameter", "is")
            } else {
                ("parameters", "are")
            };
            let df = if held {
                format!(
                    ". {} held there; with no covariance parameter left to estimate, Satterthwaite's degrees of freedom are empty",
                    if bound_names.len() == 1 {
                        "It is"
                    } else {
                        "They are"
                    }
                )
            } else {
                ", and the degrees of freedom take it as fixed at 0".to_string()
            };
            warnings.push(format!(
                "MIXED: the covariance {one} {} {verb} at the bound 0 (redundant): no standard error, Wald test or confidence interval{df}",
                bound_names.join(", ")
            ));
        }
        for &k in &fitted.singular {
            warnings.push(format!(
                "MIXED: the covariance matrix of {} is singular at the estimate (the maximum is on the boundary of positive semidefinite matrices){}",
                random_groups[k - model.residuals][0],
                if sigma.is_some() {
                    "; its standard errors and the degrees of freedom are taken along that boundary"
                } else {
                    ""
                }
            ));
        }
        if sigma.is_none() && (command.print.testcov || command.df_method != DfMethod::Residual) {
            warnings.push("MIXED: the Hessian of the covariance parameters is not positive definite at the estimate, so their standard errors and the degrees of freedom that need them (with Sig. and confidence intervals) are left empty".into());
        }
        // a generalized linear model with fixed effects only and a fixed scale has none
        if !cov_rows.is_empty() {
            tables.push(table(
                "Estimates of Covariance Parameters",
                2,
                columns,
                cov_rows,
                Some(caption.clone()),
            ));
        }
        if command.print.g && command.random.is_empty() {
            warnings.push("MIXED: PRINT G needs a RANDOM subcommand and is ignored".into());
        }
        if command.print.g {
            for (k, fit) in random_fits.iter().enumerate() {
                let block = &model.blocks[k + model.residuals];
                let names: Vec<String> = fit
                    .effects
                    .iter()
                    .flat_map(|ef| ef.cells.iter().map(|cell| parameter_name(&d, ef, cell)))
                    .collect();
                let effects: Vec<&str> = fit.effects.iter().map(|ef| ef.label.as_str()).collect();
                let subject = &subject_suffix[k];
                tables.push(matrix_table(
                    "Random Effect Covariance Structure (G)",
                    &names,
                    &|i, j| Cell::Number(block.value(&fitted.th, i, j, What::Value)),
                    format!(
                        "{}: {}{subject}. {caption}",
                        structure_name(block.covtype),
                        effects.join(" + ")
                    ),
                ));
            }
        }
        match (&command.repeated, &repeated) {
            (
                Some(rep),
                Some((_, _, _, (distinct, second_vars), (kron_distinct, present), res_group, _)),
            ) if command.print.r => {
                let level_names = |levels: &[Vec<usize>], vars: &[String]| -> Vec<String> {
                    levels
                        .iter()
                        .map(|members| {
                            let k = rows[members[0]];
                            vars.iter()
                                .map(|v| {
                                    let at = group_names
                                        .iter()
                                        .position(|g| g.eq_ignore_ascii_case(v))
                                        .expect("listed");
                                    let key = group_keys[at][k].as_ref().expect("valid");
                                    format!("[{v} = {}]", key_value_text(&group_vars[at], key))
                                })
                                .collect::<Vec<_>>()
                                .join(" * ")
                        })
                        .collect()
                };
                let all_second = level_names(distinct, second_vars);
                let all_first = level_names(kron_distinct, &rep.kronecker);
                // one matrix per GROUPING level, over the levels its cases have
                for (g, block) in model.blocks[..model.residuals].iter().enumerate() {
                    let (firsts, seconds) = &present[g];
                    let second: Vec<&String> = seconds.iter().map(|&l| &all_second[l]).collect();
                    let names: Vec<String> = if rep.covtype.is_kronecker() {
                        // every pair of a first factor level and a second factor level, also a
                        // pair that no case has
                        firsts
                            .iter()
                            .flat_map(|&f| {
                                let name = &all_first[f];
                                second.iter().map(move |r| format!("{name} * {r}"))
                            })
                            .collect()
                    } else {
                        second.iter().map(|r| r.to_string()).collect()
                    };
                    let level = residual_labels[g]
                        .strip_prefix(residual_group)
                        .unwrap_or_default();
                    if block.covtype.is_spatial() {
                        // the block of a spatial structure depends on each subject's
                        // coordinates: the first subject's own measurements
                        let (subj, level_of) = model.repeated.as_ref().expect("REPEATED");
                        let s0 = (0..subj.len())
                            .filter(|&i| res_group[i] == g)
                            .map(|i| subj[i])
                            .min()
                            .unwrap_or(0);
                        let mut first: Vec<usize> =
                            (0..subj.len()).filter(|&i| subj[i] == s0).collect();
                        first.sort_by_key(|&i| level_of[i]);
                        let own: Vec<String> =
                            first.iter().map(|&i| names[level_of[i]].clone()).collect();
                        let at = |i: usize, j: usize| {
                            Cell::Number(block.value_at(
                                &fitted.th,
                                &model.coords[first[i]],
                                &model.coords[first[j]],
                                What::Value,
                            ))
                        };
                        tables.push(matrix_table(
                            "Residual Covariance (R) Matrix",
                            &own,
                            &at,
                            format!(
                                "{}{level}, at the coordinates of the first subject. {caption}",
                                structure_name(block.covtype)
                            ),
                        ));
                    } else {
                        tables.push(matrix_table(
                            "Residual Covariance (R) Matrix",
                            &names,
                            &|i, j| Cell::Number(block.value(&fitted.th, i, j, What::Value)),
                            format!("{}{level}. {caption}", structure_name(block.covtype)),
                        ));
                    }
                }
            }
            _ if command.print.r => {
                warnings.push("MIXED: PRINT R needs a REPEATED subcommand and is ignored".into());
            }
            _ => {}
        }
        let level_texts: Vec<Vec<String>> = factor_vars
            .iter()
            .zip(&levels)
            .map(|(v, ls)| ls.iter().map(|k| shown.value(v, k)).collect())
            .collect();
        let label_of = |f: usize, l: usize| level_texts[f][l].clone();
        let level_of = |f: usize, v: &Value| -> Option<usize> {
            levels[f].iter().position(|key| match (v, key) {
                (Value::Number(a), Key::Number(b)) => a == b,
                (Value::String(a), Key::Text(b)) => a.trim_end() == b.trim_end(),
                (Value::String(a), Key::Number(b)) => a.trim().parse::<f64>().ok() == Some(*b),
                _ => false,
            })
        };
        for em in &command.emmeans {
            tables.extend(part.emmeans(em, &label_of, &level_of, &mut warnings)?);
        }
        let after = match glmm {
            Some(g) => {
                let after = g.after(
                    &model,
                    &fitted.th,
                    &part,
                    predict.as_ref(),
                    &params,
                    &label_of,
                    &mut warnings,
                )?;
                tables.extend(after.tables);
                Some((after.saved, after.model))
            }
            None => None,
        };
        for w in warnings {
            self.warn(match glmm {
                Some(_) => genlinmixed::renamed(&w),
                None => w,
            });
        }
        if !command.save.is_empty() {
            let saved = |t: MixedTemp| command.save.iter().any(|(s, _)| *s == t);
            let want_df = saved(MixedTemp::Dfpred);
            let wanted = want_df || saved(MixedTemp::Sepred);
            let (fixed_se, fixed_df) = (saved(MixedTemp::Sefixp), saved(MixedTemp::Dffixp));
            let mut values: Vec<[f64; 7]> = vec![[f64::NAN; 7]; n];
            let mut empty = Vec::new();
            for (gi, cases) in model.groups.iter().enumerate() {
                let r = model.fit_residual(&e.vi[gi], cases, &e.beta, false);
                let q = e.vi[gi].solve(&r);
                // y - PRED = R V^-1 r, since Z G Z' = V - R; r and q are in the scale of the
                // row's mean (sqrt of its copies), which the division below takes off
                let resid: Vec<f64> = model
                    .residual_times(&fitted.th, cases, &e.vi[gi], &q)
                    .iter()
                    .zip(cases)
                    .map(|(v, &i)| v / model.root(i))
                    .collect();
                for (a, &i) in cases.iter().enumerate() {
                    let fixpred = dot(&model.x[i], &e.beta);
                    let (_, se, df) = part.inf.estimate(&model.x[i]);
                    // only what is saved counts
                    if fixed_se || fixed_df {
                        let se = if fixed_se { se } else { 1.0 };
                        let df = if fixed_df { df } else { 1.0 };
                        if let Some(why) = part.inf.empty_reason(se, df) {
                            warn_empty(
                                &mut empty,
                                &format!("SAVE for {dep_text}"),
                                why,
                                "values of SEFIXP and DFFIXP",
                            );
                        }
                    }
                    // PRED as x b + z u: the case's own random columns
                    let (sepred, dfpred) = match &predict {
                        Some(pr) if wanted => {
                            let lr: RandomRow = model
                                .nz
                                .iter()
                                .enumerate()
                                .flat_map(|(k, nz)| {
                                    let s = model.subject[k][i];
                                    nz[i].iter().map(move |&(col, z)| (k, s, col, z))
                                })
                                .collect();
                            let (se, df) = pr.case_error(i, &lr, want_df);
                            // without DFPRED only the standard error counts
                            if let Some(why) = pr.empty_reason(se, if want_df { df } else { 1.0 }) {
                                warn_empty(
                                    &mut empty,
                                    &format!("SAVE for {dep_text}"),
                                    why,
                                    "values of SEPRED and DFPRED",
                                );
                            }
                            (se, df)
                        }
                        _ => (f64::NAN, f64::NAN),
                    };
                    values[i] = [
                        fixpred,
                        model.y[i] - resid[a],
                        resid[a],
                        se,
                        df,
                        sepred,
                        dfpred,
                    ];
                }
            }
            for w in empty {
                self.warn(w);
            }
            self.save_mixed(command, &d.case, &values, &dep_text, cases)?;
        }
        if let Some((saved, model_file)) = after {
            if let (Some(file), Some(value)) =
                (glmm.and_then(|g| g.command.outfile.as_ref()), &model_file)
            {
                self.write_json("GENLINMIXED", file, "model", value)?;
            }
            if !saved.is_empty() {
                self.save_glmm(saved)?;
            }
        }
        Ok(tables)
    }

    fn save_mixed(
        &mut self,
        command: &Mixed,
        rows: &[usize],
        values: &[[f64; 7]],
        dependent: &str,
        cases: usize,
    ) -> Result<(), Error> {
        let temps = [
            (MixedTemp::Fixpred, "FXPRED", "Fixed Predicted Values"),
            (MixedTemp::Pred, "PRED", "Predicted Values"),
            (MixedTemp::Resid, "RESID", "Residuals"),
            (
                MixedTemp::Sefixp,
                "SEFIXP",
                "Standard Errors of Fixed Predicted Values",
            ),
            (
                MixedTemp::Dffixp,
                "DFFIXP",
                "Degrees of Freedom of Fixed Predicted Values",
            ),
            (
                MixedTemp::Sepred,
                "SEPRED",
                "Standard Errors of Predicted Values",
            ),
            (
                MixedTemp::Dfpred,
                "DFPRED",
                "Degrees of Freedom of Predicted Values",
            ),
        ];
        self.all_or_nothing(|engine| {
            let data = engine.active_mut()?;
            for (temp, given) in &command.save {
                let at = temps.iter().position(|t| t.0 == *temp).expect("listed");
                let (_, root, what) = temps[at];
                let var = match given {
                    Some(n) => n.clone(),
                    None => {
                        let mut k = 1;
                        while data.variable_index(&format!("{root}_{k}")).is_some() {
                            k += 1;
                        }
                        format!("{root}_{k}")
                    }
                };
                if data.variable_index(&var).is_some() {
                    return Err(Error(format!("MIXED /SAVE: variable {var} already exists")));
                }
                let mut column = vec![None; cases];
                for (i, &k) in rows.iter().enumerate() {
                    let v = values[i][at];
                    column[k] = v.is_finite().then_some(v);
                }
                data.set_numeric_values(&var, column)?;
                data.set_variable_label(&var, Some(&format!("{what} for {dependent}")))?;
                data.set_format(&var, "F11.5")?;
                data.set_measure(&var, Measure::Scale)?;
            }
            Ok(())
        })
    }
}
