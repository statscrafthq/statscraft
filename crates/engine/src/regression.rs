//! REGRESSION: linear regression by sweeping the correlation matrix, with forced entry and
//! removal, stepwise selection, residuals and influence statistics.
//!
//! Rules from the Command Syntax Reference (REGRESSION) and the Algorithms manual (REGRESSION):
//! - One correlation matrix of all variables (VARIABLES, else those named on DEPENDENT and
//!   METHOD) serves every equation. LISTWISE uses the cases valid on all of them, PAIRWISE each
//!   pair's cases, MEANSUBSTITUTION every case with the means in place of missing values.
//!   Weights: w = case weight times REGWGT; means and cross-products use w; covariances divide
//!   by C - 1, C being the sum of the case weights; degrees of freedom use C.
//! - With ORIGIN the cross-products are about 0 and there is no constant.
//! - Sweeping a variable enters it; sweeping again removes it. A variable can enter only when
//!   its tolerance and the tolerances of the variables in the equation stay at or above
//!   TOLERANCE. ENTER takes the variable with the largest tolerance first.
//! - F-to-enter = (C - p* - 1) V / (r_yy - V), F-to-remove = (C - p*) |V| / r_yy with
//!   V = r_yk r_ky / r_kk, p* the number of coefficients in the equation.
//! - STEPWISE: remove the variable with the smallest F-to-remove while it fails POUT (any
//!   variable in the equation), else enter the block variable with the largest F-to-enter that
//!   passes PIN; at most twice the block's size of steps unless MAXSTEPS says. FORWARD enters
//!   only, BACKWARD removes only (block variables; an empty equation gets the block first).
//!   PIN above POUT (or FIN below FOUT) moves POUT (FOUT) to it, with a warning.
//! - Leverage, residuals and influence statistics follow the formulas of the Algorithms
//!   manual; ZPRED and ZRESID are system-missing with REGWGT.

use crate::descriptives::{case_weights, number};
use crate::dist::{f_p, t_p, t_quantile};
use crate::matrix::{Matrix, sweep, symmetric_eigen};
use crate::matrix_file::{Materials, MatrixRows};
use crate::means::is_valid;
use crate::npar_tests::text;
use crate::pooling::{Kind, PoolItem};
use crate::{Cell, Engine, Error, Table};
use serde_json::json;
use statscraft_data::{Measure, Values, Variable};

mod plots;
use statscraft_syntax::{
    Criterion, MethodKind, Regression, RegressionCriteria, RegressionDescriptives,
    RegressionMissing, SelectRelation, SelectValue, TempVar,
};

/// Weighted sums of one pair of variables over their common cases.
struct PairSums {
    /// The sum of case weights.
    c: f64,
    /// The sum of w = case weight times REGWGT.
    w: f64,
    mx: f64,
    cxx: f64,
    cyy: f64,
    cxy: f64,
}

/// Groups columns by the cases where they are valid (not NaN): the class of every column, and
/// the valid cases of every class in case order. Columns of one class share every sum over
/// their common cases, so pairwise statistics can take those sums once per column.
pub(crate) fn valid_classes<C: AsRef<[f64]>>(columns: &[C]) -> (Vec<usize>, Vec<Vec<usize>>) {
    let mut first: Vec<usize> = Vec::new();
    let mut class = Vec::with_capacity(columns.len());
    for (i, column) in columns.iter().enumerate() {
        let same = |&f: &usize| {
            let (a, b) = (columns[f].as_ref(), column.as_ref());
            a.iter().zip(b).all(|(x, y)| x.is_nan() == y.is_nan())
        };
        match first.iter().position(same) {
            Some(c) => class.push(c),
            None => {
                class.push(first.len());
                first.push(i);
            }
        }
    }
    let valid = (first.iter())
        .map(|&f| {
            let column = columns[f].as_ref();
            (0..column.len()).filter(|&k| !column[k].is_nan()).collect()
        })
        .collect();
    (class, valid)
}

/// The mean of `x` over `cases` with weights c g summing to `w`, as the first value plus the
/// mean deviation from it: a variable whose values are all equal gets exactly that value, so
/// its variance is 0 whatever the weights (a sum of x c g over w can miss it by a rounding).
fn weighted_mean(x: &[f64], (cw, g): (&[f64], &[f64]), cases: &[usize], w: f64) -> f64 {
    let first = cases.first().map_or(0.0, |&k| x[k]);
    first
        + cases
            .iter()
            .map(|&k| (x[k] - first) * cw[k] * g[k])
            .sum::<f64>()
            / w
}

/// The sums of one pair over `cases`, the cases where both values are valid, in case order.
/// `known` holds c, w and the two weighted means when the caller has them for these cases.
fn pair_sums(
    (x, y): (&[f64], &[f64]),
    (cw, g): (&[f64], &[f64]),
    cases: &[usize],
    known: Option<(f64, f64, f64, f64)>,
    origin: bool,
) -> PairSums {
    let (c, w, mx, my) = known.unwrap_or_else(|| {
        let c: f64 = cases.iter().map(|&k| cw[k]).sum();
        let w: f64 = cases.iter().map(|&k| cw[k] * g[k]).sum();
        (
            c,
            w,
            weighted_mean(x, (cw, g), cases, w),
            weighted_mean(y, (cw, g), cases, w),
        )
    });
    let (ox, oy) = if origin { (0.0, 0.0) } else { (mx, my) };
    let (mut cxx, mut cyy, mut cxy) = (0.0, 0.0, 0.0);
    for &k in cases {
        let (x, y, w) = (x[k], y[k], cw[k] * g[k]);
        cxx += w * (x - ox) * (x - ox);
        cyy += w * (y - oy) * (y - oy);
        cxy += w * (x - ox) * (y - oy);
    }
    PairSums {
        c,
        w,
        mx,
        cxx,
        cyy,
        cxy,
    }
}

/// The moments of the variables of the correlation matrix.
struct Moments {
    mean: Vec<f64>,
    /// Covariances (about 0 with ORIGIN), divided by C - 1.
    cov: Matrix,
    corr: Matrix,
    /// The sum of case weights behind each entry.
    c: Matrix,
    /// The sum of case weight times regression weight behind each entry.
    w: Matrix,
}

fn moments(columns: &[Vec<f64>], c: &[f64], g: &[f64], origin: bool) -> Moments {
    let m = columns.len();
    let mut out = Moments {
        mean: vec![f64::NAN; m],
        cov: vec![vec![f64::NAN; m]; m],
        corr: vec![vec![f64::NAN; m]; m],
        c: vec![vec![0.0; m]; m],
        w: vec![vec![0.0; m]; m],
    };
    // a pair of variables valid in the same cases has the sums of its class, taken once per
    // variable in the same order, so the results stay the same
    let (class, valid) = valid_classes(columns);
    let own: Vec<(f64, f64, f64)> = (0..m)
        .map(|i| {
            let (x, cases) = (&columns[i], &valid[class[i]]);
            let sum_c: f64 = cases.iter().map(|&k| c[k]).sum();
            let w: f64 = cases.iter().map(|&k| c[k] * g[k]).sum();
            (sum_c, w, weighted_mean(x, (c, g), cases, w))
        })
        .collect();
    for i in 0..m {
        for j in i..m {
            let (x, y) = (&columns[i][..], &columns[j][..]);
            let s = if class[i] == class[j] {
                let known = (own[i].0, own[i].1, own[i].2, own[j].2);
                pair_sums((x, y), (c, g), &valid[class[i]], Some(known), origin)
            } else {
                let both: Vec<usize> = (0..c.len())
                    .filter(|&k| !x[k].is_nan() && !y[k].is_nan())
                    .collect();
                pair_sums((x, y), (c, g), &both, None, origin)
            };
            if i == j {
                out.mean[i] = s.mx;
            }
            out.cov[i][j] = s.cxy / (s.c - 1.0);
            out.cov[j][i] = out.cov[i][j];
            out.corr[i][j] = if i == j && s.cxx > 0.0 {
                1.0
            } else {
                s.cxy / (s.cxx * s.cyy).sqrt()
            };
            out.corr[j][i] = out.corr[i][j];
            out.c[i][j] = s.c;
            out.c[j][i] = s.c;
            out.w[i][j] = s.w;
            out.w[j][i] = s.w;
        }
    }
    out
}

/// One equation: the candidate independents and the dependent last, as indices into the
/// matrix variables, with what the statistics need.
struct Equation {
    names: Vec<String>,
    /// The names as tables show them (SET TVARS); `names` go into saved variable labels.
    texts: Vec<String>,
    /// Correlations of the candidates and the dependent (last).
    r: Matrix,
    /// Variances (S_kk) and means.
    var: Vec<f64>,
    mean: Vec<f64>,
    /// Covariances, for the cross-product matrix of the collinearity diagnostics.
    cov: Matrix,
    c: f64,
    w: f64,
    origin: bool,
}

impl Equation {
    fn y(&self) -> usize {
        self.names.len() - 1
    }

    fn swept(&self, set: &[bool]) -> Matrix {
        let mut m = self.r.clone();
        for (k, _) in set.iter().enumerate().filter(|(_, in_)| **in_) {
            sweep(&mut m, k);
        }
        m
    }

    /// The number of coefficients of an equation with `p` variables.
    fn coefficients(&self, p: usize) -> f64 {
        (p + usize::from(!self.origin)) as f64
    }

    /// The weighted uncentered cross-product of two terms, None being the constant 1.
    fn cross(&self, a: Option<usize>, b: Option<usize>) -> f64 {
        let mean = |k: Option<usize>| k.map_or(1.0, |k| self.mean[k]);
        let centered = match (a, b) {
            (Some(a), Some(b)) => (self.c - 1.0) * self.cov[a][b],
            _ => 0.0,
        };
        if self.origin {
            centered
        } else {
            centered + self.w * mean(a) * mean(b)
        }
    }

    /// The total sum of squares of the dependent.
    fn ss_total(&self) -> f64 {
        (self.c - 1.0) * self.var[self.y()]
    }

    /// True when `k` may enter the equation `m` (swept on `set`) without breaking the
    /// tolerance.
    fn may_enter(&self, m: &Matrix, set: &[bool], k: usize, tolerance: f64) -> bool {
        let r_kk = m[k][k];
        r_kk.is_finite()
            && r_kk >= tolerance
            && set
                .iter()
                .enumerate()
                .filter(|(_, in_)| **in_)
                .all(|(j, _)| (m[j][j] - m[j][k] * m[k][j] / r_kk) * tolerance <= 1.0)
    }

    fn f_to_enter(&self, m: &Matrix, p: usize, k: usize) -> (f64, f64) {
        let y = self.y();
        let v = m[y][k] * m[k][y] / m[k][k];
        let df = self.c - self.coefficients(p) - 1.0;
        let f = df * v / (m[y][y] - v);
        (f, f_p(f, 1.0, df))
    }

    fn f_to_remove(&self, m: &Matrix, p: usize, k: usize) -> (f64, f64) {
        let y = self.y();
        let v = m[y][k] * m[k][y] / m[k][k];
        let df = self.c - self.coefficients(p);
        let f = df * v.abs() / m[y][y];
        (f, f_p(f, 1.0, df))
    }
}

/// The cases of one group of residual statistics: each case number with its values.
type GroupCases<'a> = [(usize, &'a CaseValues)];

/// A METHOD as indices into the equation: the kind, its variables and, for TEST, its sets.
type MethodBlock = (MethodKind, Vec<usize>, Vec<Vec<usize>>);

/// The state after one step: the variables in the equation, with what changed.
struct Model {
    set: Vec<bool>,
    entered: Vec<usize>,
    removed: Vec<usize>,
    method: String,
    /// The sets of a TEST method, each tested by what R square loses without it.
    subsets: Vec<Vec<usize>>,
}

fn passes(criterion: Criterion, (f, p): (f64, f64), entry: bool) -> bool {
    match (criterion, entry) {
        (Criterion::Probability(limit), true) => p < limit,
        (Criterion::Probability(limit), false) => p > limit,
        (Criterion::F(limit), true) => f > limit,
        (Criterion::F(limit), false) => f < limit,
    }
}

fn criterion_text(criterion: Criterion, entry: bool) -> String {
    match (criterion, entry) {
        (Criterion::Probability(v), true) => format!("Probability-of-F-to-enter <= {v:.3}"),
        (Criterion::Probability(v), false) => format!("Probability-of-F-to-remove >= {v:.3}"),
        (Criterion::F(v), true) => format!("F-to-enter >= {v:.3}"),
        (Criterion::F(v), false) => format!("F-to-remove <= {v:.3}"),
    }
}

/// Runs the methods on one equation and returns its models (one per step that changed it).
fn select(
    eq: &Equation,
    blocks: &[MethodBlock],
    criteria: &RegressionCriteria,
    warnings: &mut Vec<String>,
) -> Vec<Model> {
    let n = eq.y();
    let mut set = vec![false; n];
    let mut models: Vec<Model> = Vec::new();
    let count = |set: &[bool]| set.iter().filter(|s| **s).count();
    // MAXSTEPS bounds the steps of all the stepping methods of the equation together
    let mut steps_taken = 0;
    let mut mixed_warned = false;
    for (kind, block, subsets) in blocks {
        let block: Vec<usize> = block.iter().copied().filter(|&k| k < n).collect();
        match kind {
            MethodKind::Enter | MethodKind::Test => {
                let mut entered = Vec::new();
                loop {
                    let m = eq.swept(&set);
                    let best = block
                        .iter()
                        .copied()
                        .filter(|&k| !set[k] && eq.may_enter(&m, &set, k, criteria.tolerance))
                        .max_by(|&a, &b| m[a][a].total_cmp(&m[b][b]).then(b.cmp(&a)));
                    let Some(k) = best else { break };
                    set[k] = true;
                    entered.push(k);
                }
                let refused: Vec<&str> = block
                    .iter()
                    .filter(|&&k| !set[k])
                    .map(|&k| eq.names[k].as_str())
                    .collect();
                if !refused.is_empty() {
                    warnings.push(format!(
                        "{} not entered into the equation of {}: the tolerance limit {} was reached",
                        refused.join(", "),
                        eq.names[n],
                        criteria.tolerance
                    ));
                }
                // the sets of TEST, without the variables that never entered
                let tested: Vec<Vec<usize>> = subsets
                    .iter()
                    .map(|set_of| {
                        set_of
                            .iter()
                            .copied()
                            .filter(|&k| k < n && set[k])
                            .collect()
                    })
                    .filter(|set_of: &Vec<usize>| !set_of.is_empty())
                    .collect();
                if !entered.is_empty() {
                    entered.sort_unstable();
                    models.push(Model {
                        set: set.clone(),
                        entered,
                        removed: Vec::new(),
                        method: if *kind == MethodKind::Test {
                            "Test"
                        } else {
                            "Enter"
                        }
                        .into(),
                        subsets: tested,
                    });
                } else if let Some(last) = models.last_mut() {
                    // everything of the test was in the equation already
                    last.subsets.extend(tested);
                }
            }
            MethodKind::Remove => {
                let mut removed: Vec<usize> = block.iter().copied().filter(|&k| set[k]).collect();
                removed.sort_unstable();
                for &k in &removed {
                    set[k] = false;
                }
                if !removed.is_empty() {
                    models.push(Model {
                        set: set.clone(),
                        entered: Vec::new(),
                        removed,
                        method: "Remove".into(),
                        subsets: Vec::new(),
                    });
                }
            }
            MethodKind::Stepwise | MethodKind::Forward | MethodKind::Backward => {
                let (enter, remove) = match kind {
                    MethodKind::Stepwise => (true, true),
                    MethodKind::Forward => (true, false),
                    _ => (false, true),
                };
                let method = match kind {
                    MethodKind::Stepwise => format!(
                        "Stepwise (Criteria: {}, {})",
                        criterion_text(criteria.entry, true),
                        criterion_text(criteria.removal, false)
                    ),
                    MethodKind::Forward => {
                        format!(
                            "Forward (Criterion: {})",
                            criterion_text(criteria.entry, true)
                        )
                    }
                    _ => format!(
                        "Backward (Criterion: {})",
                        criterion_text(criteria.removal, false)
                    ),
                };
                if *kind == MethodKind::Backward && count(&set) == 0 {
                    let mut entered = Vec::new();
                    for &k in &block {
                        let m = eq.swept(&set);
                        if eq.may_enter(&m, &set, k, criteria.tolerance) {
                            set[k] = true;
                            entered.push(k);
                        }
                    }
                    if !entered.is_empty() {
                        models.push(Model {
                            set: set.clone(),
                            entered,
                            removed: Vec::new(),
                            method: "Enter".into(),
                            subsets: Vec::new(),
                        });
                    }
                }
                let limit = criteria.max_steps.map_or(
                    if *kind == MethodKind::Stepwise {
                        2 * block.len()
                    } else {
                        usize::MAX
                    },
                    |n| (n as usize).saturating_sub(steps_taken),
                );
                let mut steps = 0;
                while steps < limit {
                    let m = eq.swept(&set);
                    let p = count(&set);
                    // stepwise may remove any variable in the equation; backward its block's
                    let removable: Vec<usize> = (0..n)
                        .filter(|&k| {
                            set[k] && (*kind == MethodKind::Stepwise || block.contains(&k))
                        })
                        .collect();
                    let weakest = removable
                        .iter()
                        .map(|&k| (k, eq.f_to_remove(&m, p, k)))
                        .min_by(|a, b| a.1.0.total_cmp(&b.1.0));
                    // stepwise keeps a variable that still meets the entry criterion, so that
                    // it cannot leave and enter in turn: the manual's adjustment of POUT or
                    // FOUT, here also when one criterion is an F and the other a probability
                    // (both tests of a variable have the same df, so they compare directly)
                    let mut kept = |test| {
                        let keep =
                            *kind == MethodKind::Stepwise && passes(criteria.entry, test, true);
                        if keep && !mixed_warned {
                            mixed_warned = true;
                            warnings.push(format!(
                                "the entry criterion ({}) is less strict than the removal criterion ({}) at a step, so a variable that meets both stays in the equation",
                                criterion_text(criteria.entry, true),
                                criterion_text(criteria.removal, false)
                            ));
                        }
                        keep
                    };
                    if remove
                        && let Some((k, test)) = weakest
                        && passes(criteria.removal, test, false)
                        && !kept(test)
                    {
                        set[k] = false;
                        models.push(Model {
                            set: set.clone(),
                            entered: Vec::new(),
                            removed: vec![k],
                            method: method.clone(),
                            subsets: Vec::new(),
                        });
                        steps += 1;
                        continue;
                    }
                    if !enter {
                        break;
                    }
                    let strongest = block
                        .iter()
                        .copied()
                        .filter(|&k| !set[k] && eq.may_enter(&m, &set, k, criteria.tolerance))
                        .map(|k| (k, eq.f_to_enter(&m, p, k)))
                        .max_by(|a, b| a.1.0.total_cmp(&b.1.0).then(b.0.cmp(&a.0)));
                    match strongest {
                        Some((k, test)) if passes(criteria.entry, test, true) => {
                            set[k] = true;
                            models.push(Model {
                                set: set.clone(),
                                entered: vec![k],
                                removed: Vec::new(),
                                method: method.clone(),
                                subsets: Vec::new(),
                            });
                            steps += 1;
                        }
                        _ => break,
                    }
                }
                steps_taken += steps;
            }
        }
    }
    models
}

/// The statistics of one model.
struct Fit {
    p: usize,
    /// Coefficients p*.
    k: f64,
    r2: f64,
    ss_res: f64,
    ss_reg: f64,
    df_res: f64,
    mse: f64,
    swept: Matrix,
    /// 1 - R square from the swept matrix, never below 0 (rounding can leave a perfect fit a
    /// hair below it).
    unexplained: f64,
    /// b, its standard error, for the variables in the equation (in order) and the constant.
    b: Vec<(usize, f64, f64)>,
    constant: Option<(f64, f64)>,
}

fn fit(eq: &Equation, set: &[bool]) -> Fit {
    let m = eq.swept(set);
    let y = eq.y();
    let p = set.iter().filter(|s| **s).count();
    let k = eq.coefficients(p);
    // rounding can leave the unexplained share a hair below 0 in a perfect fit
    let unexplained = m[y][y].max(0.0);
    let r2 = 1.0 - unexplained;
    let ss_total = eq.ss_total();
    // a total weight C below the p* coefficients leaves no residual degrees of freedom: s2
    // and everything drawn from it has no value (empty cells, never a negative df)
    let df_res = Some(eq.c - k).filter(|df| *df >= 0.0).unwrap_or(f64::NAN);
    let ss_res = unexplained * ss_total;
    let mse = ss_res / df_res;
    let vars: Vec<usize> = (0..y).filter(|&j| set[j]).collect();
    let syy = eq.var[y];
    let b: Vec<(usize, f64, f64)> = vars
        .iter()
        .map(|&j| {
            let b = m[y][j] * (syy / eq.var[j]).sqrt();
            let se = (m[j][j] * unexplained * syy / (eq.var[j] * df_res)).sqrt();
            (j, b, se)
        })
        .collect();
    let cov = |a: usize, c: usize| {
        m[a][c] * unexplained * syy / ((eq.var[a] * eq.var[c]).sqrt() * df_res)
    };
    let constant = (!eq.origin).then(|| {
        let b0 = eq.mean[y] - b.iter().map(|&(j, b, _)| b * eq.mean[j]).sum::<f64>();
        let mut v = mse / eq.w;
        for (i, &a) in vars.iter().enumerate() {
            v += eq.mean[a] * eq.mean[a] * cov(a, a);
            for &c in &vars[..i] {
                v += 2.0 * eq.mean[a] * eq.mean[c] * cov(a, c);
            }
        }
        (b0, v.sqrt())
    });
    Fit {
        p,
        k,
        r2,
        ss_res,
        ss_reg: r2 * ss_total,
        df_res,
        mse,
        swept: m,
        unexplained,
        b,
        constant,
    }
}

impl Fit {
    /// The covariance of the coefficients of `a` and `c`.
    fn cov(&self, eq: &Equation, a: usize, c: usize) -> f64 {
        let (m, y) = (&self.swept, eq.y());
        m[a][c] * self.unexplained * eq.var[y] / ((eq.var[a] * eq.var[c]).sqrt() * self.df_res)
    }
}

const LABELS: [(TempVar, &str, &str); 19] = [
    (TempVar::Pred, "PRE", "Unstandardized Predicted Value"),
    (TempVar::AdjPred, "ADJ", "Adjusted Predicted Value"),
    (TempVar::Sresid, "SRE", "Studentized Residual"),
    (TempVar::Mahal, "MAH", "Mahalanobis Distance"),
    (TempVar::Resid, "RES", "Unstandardized Residual"),
    (TempVar::Zpred, "ZPR", "Standardized Predicted Value"),
    (TempVar::Sdresid, "SDR", "Studentized Deleted Residual"),
    (TempVar::Cook, "COO", "Cook's Distance"),
    (TempVar::Dresid, "DRE", "Deleted Residual"),
    (TempVar::Zresid, "ZRE", "Standardized Residual"),
    (TempVar::Sepred, "SEP", "Standard Error of Predicted Value"),
    (TempVar::Lever, "LEV", "Centered Leverage Value"),
    (TempVar::Dfbeta, "DFB", "DFBETA"),
    (TempVar::Sdbeta, "SDB", "Standardized DFBETA"),
    (TempVar::Dffit, "DFF", "DFFIT"),
    (TempVar::Sdfit, "SDF", "Standardized DFFIT"),
    (TempVar::Covratio, "COV", "COVRATIO"),
    (TempVar::Mcin, "MCI", "Mean Confidence Interval"),
    (TempVar::Icin, "ICI", "Individual Confidence Interval"),
];

fn label_of(var: TempVar) -> &'static (TempVar, &'static str, &'static str) {
    LABELS
        .iter()
        .find(|l| l.0 == var)
        .expect("every temporary variable")
}

/// The name of a temporary variable in the Residuals Statistics and casewise tables.
fn short_label(var: TempVar) -> &'static str {
    match var {
        TempVar::Pred => "Predicted Value",
        TempVar::Zpred => "Std. Predicted Value",
        TempVar::Sepred => "Standard Error of Predicted Value",
        TempVar::AdjPred => "Adjusted Predicted Value",
        TempVar::Resid => "Residual",
        TempVar::Zresid => "Std. Residual",
        TempVar::Sresid => "Stud. Residual",
        TempVar::Dresid => "Deleted Residual",
        TempVar::Sdresid => "Stud. Deleted Residual",
        TempVar::Mahal => "Mahal. Distance",
        TempVar::Cook => "Cook's Distance",
        TempVar::Lever => "Centered Leverage Value",
        TempVar::Dffit => "DFFIT",
        TempVar::Sdfit => "Standardized DFFIT",
        TempVar::Covratio => "COVRATIO",
        TempVar::Dfbeta => "DFBETA",
        TempVar::Sdbeta => "Standardized DFBETA",
        TempVar::Mcin => "Mean Confidence Interval",
        TempVar::Icin => "Individual Confidence Interval",
    }
}

/// The temporary variables of one case; NaN where not defined. DFBETA and SDBETA hold one
/// value per coefficient, MCIN and ICIN the lower and upper bound.
#[derive(Clone)]
struct CaseValues {
    pred: f64,
    resid: f64,
    zpred: f64,
    zresid: f64,
    sresid: f64,
    dresid: f64,
    sdresid: f64,
    adjpred: f64,
    sepred: f64,
    mahal: f64,
    cook: f64,
    lever: f64,
    dffit: f64,
    sdfit: f64,
    covratio: f64,
    dfbeta: Vec<f64>,
    sdbeta: Vec<f64>,
    mcin: (f64, f64),
    icin: (f64, f64),
}

impl CaseValues {
    fn empty(k: usize) -> Self {
        let nan = f64::NAN;
        Self {
            pred: nan,
            resid: nan,
            zpred: nan,
            zresid: nan,
            sresid: nan,
            dresid: nan,
            sdresid: nan,
            adjpred: nan,
            sepred: nan,
            mahal: nan,
            cook: nan,
            lever: nan,
            dffit: nan,
            sdfit: nan,
            covratio: nan,
            dfbeta: vec![nan; k],
            sdbeta: vec![nan; k],
            mcin: (nan, nan),
            icin: (nan, nan),
        }
    }

    fn get(&self, var: TempVar) -> f64 {
        match var {
            TempVar::Pred => self.pred,
            TempVar::Resid => self.resid,
            TempVar::Zpred => self.zpred,
            TempVar::Zresid => self.zresid,
            TempVar::Sresid => self.sresid,
            TempVar::Dresid => self.dresid,
            TempVar::Sdresid => self.sdresid,
            TempVar::AdjPred => self.adjpred,
            TempVar::Sepred => self.sepred,
            TempVar::Mahal => self.mahal,
            TempVar::Cook => self.cook,
            TempVar::Lever => self.lever,
            TempVar::Dffit => self.dffit,
            TempVar::Sdfit => self.sdfit,
            TempVar::Covratio => self.covratio,
            TempVar::Dfbeta => self.dfbeta.first().copied().unwrap_or(f64::NAN),
            TempVar::Sdbeta => self.sdbeta.first().copied().unwrap_or(f64::NAN),
            TempVar::Mcin => self.mcin.0,
            TempVar::Icin => self.icin.0,
        }
    }
}

/// Weighted minimum, maximum, mean, standard deviation and N of (value, case weight) pairs.
fn summary(values: &[(f64, f64)]) -> [Option<f64>; 5] {
    let values: Vec<(f64, f64)> = values.iter().copied().filter(|v| v.0.is_finite()).collect();
    let n: f64 = values.iter().map(|v| v.1).sum();
    if values.is_empty() {
        return [None, None, None, None, Some(0.0)];
    }
    let mean = values.iter().map(|v| v.0 * v.1).sum::<f64>() / n;
    let ss: f64 = values.iter().map(|v| v.1 * (v.0 - mean).powi(2)).sum();
    [
        values.iter().map(|v| v.0).reduce(f64::min),
        values.iter().map(|v| v.0).reduce(f64::max),
        Some(mean),
        (n > 1.0).then(|| (ss / (n - 1.0)).sqrt()),
        Some(n),
    ]
}

pub(crate) fn table(
    title: &str,
    row_headers: usize,
    columns: Vec<(String, String)>,
    rows: Vec<Vec<Cell>>,
    caption: Option<String>,
) -> Table {
    let groups = columns
        .iter()
        .map(|(g, _)| {
            if g.is_empty() {
                Vec::new()
            } else {
                vec![g.clone()]
            }
        })
        .collect();
    Table {
        title: title.into(),
        row_headers,
        columns: columns.into_iter().map(|(_, c)| c).collect(),
        column_groups: groups,
        rows,
        caption,
        ..Table::default()
    }
}

pub(crate) fn plain(names: &[&str]) -> Vec<(String, String)> {
    names
        .iter()
        .map(|n| (String::new(), n.to_string()))
        .collect()
}

impl Engine {
    pub(crate) fn regression(&mut self, command: &Regression) -> Result<Vec<Table>, Error> {
        let residuals_asked = [
            (!command.save.is_empty(), "SAVE"),
            (command.residuals.is_some(), "RESIDUALS"),
            (command.casewise.is_some(), "CASEWISE"),
            (
                !command.histograms.is_empty() || !command.normprobs.is_empty(),
                "RESIDUALS plots",
            ),
            (!command.scatterplots.is_empty(), "SCATTERPLOT"),
            (command.partial.is_some(), "PARTIALPLOT"),
        ];
        // the manual: residuals are not processed when the matrix replaces the active dataset,
        // and such a command is not run
        if command.matrix.output == Some(None)
            && let Some((_, name)) = residuals_asked.iter().find(|(on, _)| *on)
        {
            return Err(Error(format!(
                "REGRESSION /MATRIX=OUT(*) replaces the active dataset with the matrix, so {name} is not available; write the matrix to a file or leave {name} out"
            )));
        }
        let from_matrix = match &command.matrix.input {
            Some(source) => {
                let mut cases_needed = residuals_asked.into_iter().chain([
                    (command.select.is_some(), "SELECT"),
                    (command.regwgt.is_some(), "REGWGT"),
                ]);
                if let Some((_, name)) = cases_needed.find(|(on, _)| *on) {
                    return Err(Error(format!(
                        "REGRESSION /MATRIX=IN reads a matrix, not cases, so {name} is not available"
                    )));
                }
                let m = self.matrix_materials("REGRESSION", source.as_ref())?;
                m.no_grouping("REGRESSION")?;
                Some(m)
            }
            None => None,
        };
        let data = self.active()?;
        let dependents = self.expand(&command.dependent)?;
        let mut method_lists = Vec::new();
        for method in &command.methods {
            method_lists.push(self.expand(&method.variables)?);
        }
        let mut names: Vec<String> = match &command.variables {
            Some(items) => self.expand(items)?,
            None => Vec::new(),
        };
        let given = command.variables.as_ref().map(|_| names.clone());
        for name in dependents.iter().chain(method_lists.iter().flatten()) {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        // the variables come from the matrix file when it is read: it has their dictionary
        let source_data = from_matrix.as_ref().map_or(data, |m| &m.data);
        let variables: Vec<Variable> = names
            .iter()
            .map(|n| source_data.variable(n))
            .collect::<Result<_, _>>()?;
        if let Some(v) = variables.iter().find(|v| v.is_string()) {
            return Err(Error(format!(
                "REGRESSION needs numeric variables, but {} is a string variable",
                v.name()
            )));
        }
        let index = |name: &str| names.iter().position(|n| n == name).expect("collected");
        let shown = self.shown();
        let mut warnings = Vec::new();
        // the blocks of each method as matrix indices; an empty list is VARIABLES minus the
        // dependents
        let mut subset_lists: Vec<Vec<Vec<usize>>> = Vec::new();
        for method in &command.methods {
            let mut lists = Vec::new();
            for items in &method.subsets {
                let found = self.expand(items)?;
                lists.push(found.iter().map(|n| index(n)).collect());
            }
            subset_lists.push(lists);
        }
        let blocks: Vec<MethodBlock> = command
            .methods
            .iter()
            .zip(&method_lists)
            .zip(subset_lists)
            .map(|((method, list), subsets)| {
                let list: Vec<String> = if list.is_empty() {
                    given
                        .iter()
                        .flatten()
                        .filter(|n| !dependents.contains(n))
                        .cloned()
                        .collect()
                } else {
                    list.clone()
                };
                (
                    method.kind,
                    list.iter().map(|n| index(n)).collect(),
                    subsets,
                )
            })
            .collect();
        let mut criteria = command.criteria;
        match (criteria.entry, criteria.removal) {
            (Criterion::Probability(pin), Criterion::Probability(pout)) if pin > pout => {
                criteria.removal = Criterion::Probability(pin);
                warnings.push(format!(
                    "PIN {pin} is above POUT {pout}; POUT is set to {pin} so that no variable can enter and leave in turn"
                ));
            }
            (Criterion::F(fin), Criterion::F(fout)) if fin < fout => {
                criteria.removal = Criterion::F(fin);
                warnings.push(format!(
                    "FIN {fin} is below FOUT {fout}; FOUT is set to {fin} so that no variable can enter and leave in turn"
                ));
            }
            _ => {}
        }

        // the values, NaN where missing; case weights and REGWGT, 0 where the case is unusable
        // a matrix read has no cases
        let cases = if from_matrix.is_some() {
            0
        } else {
            data.case_count()
        };
        let weights = case_weights(data)?;
        let regwgt = match &command.regwgt {
            Some(name) => {
                let v = data.variable(name)?;
                if v.is_string() {
                    return Err(Error(format!(
                        "REGWGT needs a numeric variable, but {name} is a string variable"
                    )));
                }
                Some(v)
            }
            None => None,
        };
        let mut c: Vec<f64> = (0..cases)
            .map(|k| weights.as_ref().map_or(1.0, |w| w[k]))
            .collect();
        let g: Vec<f64> = (0..cases)
            .map(|k| match &regwgt {
                Some(v) if is_valid(v, k, false) => match v.values() {
                    Values::Numeric(values) => values.get(k).filter(|g| *g > 0.0).unwrap_or(0.0),
                    Values::String(_) => 0.0,
                },
                Some(_) => 0.0,
                None => 1.0,
            })
            .collect();
        // a case whose regression weight is 0, negative or missing is left out of the fit; like
        // an unselected case it keeps its predicted value and residual, so its case weight is kept
        let case_weight = c.clone();
        if let Some(name) = &command.regwgt {
            let left_out = (0..cases)
                .filter(|&k| case_weight[k] > 0.0 && g[k] <= 0.0)
                .count();
            if left_out > 0 {
                let (n, verb) = match left_out {
                    1 => ("1 case".to_string(), "was"),
                    n => (format!("{n} cases"), "were"),
                };
                warnings.push(format!(
                    "{n} {verb} left out of the fit because the regression weight {name} is 0, \
                     negative or missing; the predicted values and residuals are saved for them"
                ));
            }
        }
        for k in 0..cases {
            if g[k] <= 0.0 {
                c[k] = 0.0;
            }
        }
        let value = |v: &Variable, k: usize| -> f64 {
            if !is_valid(v, k, command.include) {
                return f64::NAN;
            }
            match v.values() {
                Values::Numeric(values) => values.get(k).unwrap_or(f64::NAN),
                Values::String(_) => f64::NAN,
            }
        };
        let raw: Vec<Vec<f64>> = variables
            .iter()
            .map(|v| {
                (0..cases)
                    .map(|k| {
                        if case_weight[k] > 0.0 {
                            value(v, k)
                        } else {
                            f64::NAN
                        }
                    })
                    .collect()
            })
            .collect();
        let complete: Vec<bool> = (0..cases)
            .map(|k| c[k] > 0.0 && raw.iter().all(|col| !col[k].is_nan()))
            .collect();
        // SELECT: the cases where the condition holds make the correlation matrix and the tests;
        // the others, a missing value on the variable included, keep only residuals and predictions
        let selected: Vec<bool> = match &command.select {
            None => vec![true; cases],
            Some(select) => {
                let v = data.variable(&select.variable)?;
                if names.iter().any(|n| n.eq_ignore_ascii_case(v.name())) {
                    return Err(Error(format!(
                        "{} is named on VARIABLES, DEPENDENT or METHOD and cannot be on SELECT",
                        v.name()
                    )));
                }
                let holds = |k: usize| -> Result<bool, Error> {
                    if !is_valid(&v, k, false) {
                        return Ok(false);
                    }
                    match (v.values(), &select.value) {
                        (Values::Numeric(values), SelectValue::Number(n)) => {
                            Ok(values.get(k).is_some_and(|x| select.relation.holds(x, *n)))
                        }
                        (Values::String(values), SelectValue::Text(t)) => {
                            let (a, b) = (values.get(k).trim_end(), t.trim_end());
                            Ok(match select.relation {
                                SelectRelation::Eq => a == b,
                                SelectRelation::Ne => a != b,
                                SelectRelation::Lt => a < b,
                                SelectRelation::Le => a <= b,
                                SelectRelation::Gt => a > b,
                                SelectRelation::Ge => a >= b,
                            })
                        }
                        (Values::Numeric(_), SelectValue::Text(_)) => Err(Error(format!(
                            "SELECT compares the numeric variable {} with a number, not quoted text",
                            v.name()
                        ))),
                        (Values::String(_), SelectValue::Number(_)) => Err(Error(format!(
                            "SELECT compares the string variable {} with quoted text, not a number",
                            v.name()
                        ))),
                    }
                };
                (0..cases).map(holds).collect::<Result<_, _>>()?
            }
        };
        // case weights of the cases that make the matrix
        let cf: Vec<f64> = (0..cases)
            .map(|k| if selected[k] { c[k] } else { 0.0 })
            .collect();
        let mask = |cols: &[Vec<f64>]| -> Vec<Vec<f64>> {
            cols.iter()
                .map(|col| {
                    col.iter()
                        .zip(&selected)
                        .map(|(v, s)| if *s { *v } else { f64::NAN })
                        .collect()
                })
                .collect()
        };
        let mut replacements = Vec::new();
        // the columns the matrix is built from
        let columns: Vec<Vec<f64>> = match command.missing {
            RegressionMissing::Listwise => raw
                .iter()
                .map(|col| {
                    col.iter()
                        .zip(&complete)
                        .map(|(v, ok)| if *ok { *v } else { f64::NAN })
                        .collect()
                })
                .collect(),
            RegressionMissing::Pairwise => raw.clone(),
            RegressionMissing::MeanSubstitution => raw
                .iter()
                .map(|col| {
                    let (mut sum, mut w) = (0.0, 0.0);
                    for k in (0..cases).filter(|&k| selected[k]) {
                        if !col[k].is_nan() {
                            sum += c[k] * g[k] * col[k];
                            w += c[k] * g[k];
                        }
                    }
                    let mean = sum / w;
                    if command.model_file.is_some() && from_matrix.is_none() {
                        replacements.push(mean);
                    }
                    (0..cases)
                        .map(|k| {
                            if case_weight[k] > 0.0 && col[k].is_nan() {
                                mean
                            } else {
                                col[k]
                            }
                        })
                        .collect()
                })
                .collect(),
        };
        let fit_columns = mask(&columns);
        let mo = match &from_matrix {
            Some(m) => matrix_moments(m, &names, command.origin, &mut warnings)?,
            None => moments(&fit_columns, &cf, &g, command.origin),
        };
        let matrix_out = command.matrix.output.is_some().then(|| {
            let labels = variables
                .iter()
                .map(|v| v.label().map(str::to_string))
                .collect();
            let mut out = MatrixRows::new(names.clone(), labels);
            out.push("MEAN", "", mo.mean.clone());
            out.push(
                "STDDEV",
                "",
                (0..names.len()).map(|i| mo.cov[i][i].sqrt()).collect(),
            );
            out.counts(&mo.c);
            // the sums of the regression weights, so that a REGRESSION reading the file is
            // weighted as the manual asks (the intercept's variance divides by W, not by C)
            if command.regwgt.is_some() {
                out.counts_as(REGWGT_ROW, &mo.w);
            }
            out.matrix(if command.origin { "OCORR" } else { "CORR" }, &mo.corr);
            out
        });
        if command.outfile.is_some() && command.matrix.output.is_some() {
            return Err(Error(
                "REGRESSION: OUTFILE and MATRIX=OUT cannot be used together".into(),
            ));
        }
        let mut outfile: Option<MatrixRows> = None;
        // OUTFILE MODEL or PARAMETER: the manual allows MODEL only without SPLIT FILE and with one
        // dependent; PARAMETER, which it leaves open, holds every equation and is not written per
        // split group, where each group would overwrite the last
        let mut model_file = command.model_file.clone();
        if let Some((_, true)) = &model_file {
            if self.split_group.is_some() {
                return Err(Error(
                    "REGRESSION: OUTFILE MODEL cannot be used under SPLIT FILE".into(),
                ));
            }
            if dependents.len() > 1 {
                return Err(Error(
                    "REGRESSION: OUTFILE MODEL is for one dependent variable".into(),
                ));
            }
        }
        if let Some((file, _)) = &model_file {
            self.check_model_outputs(
                [file.as_str()],
                command
                    .outfile
                    .as_ref()
                    .map(|o| o.target.as_str())
                    .or_else(|| {
                        command
                            .matrix
                            .output
                            .as_ref()
                            .and_then(|target| target.as_deref())
                    }),
            )?;
        }
        if model_file.is_some() && self.split_group.is_some() {
            warnings.push("REGRESSION: OUTFILE PARAMETER is not written under SPLIT FILE".into());
            model_file = None;
        }
        let mut equations: Vec<serde_json::Value> = Vec::new();
        let mut tables = Vec::new();
        if let Some(d) = command.descriptives {
            // the descriptive statistics use the cases valid on each variable unless LISTWISE
            let own = (command.missing == RegressionMissing::MeanSubstitution)
                .then(|| moments(&mask(&raw), &cf, &g, command.origin));
            let texts: Vec<String> = variables.iter().map(|v| shown.variable(v)).collect();
            tables.extend(descriptive_tables(
                &texts,
                own.as_ref().unwrap_or(&mo),
                &mo,
                d,
            ));
        }
        let source = if command.missing == RegressionMissing::MeanSubstitution {
            &columns
        } else {
            &raw
        };
        let mut per_case: Vec<PerCase> = Vec::new();
        let mut charts = Vec::new();
        let mut pool = Vec::new();
        let charted = !command.histograms.is_empty()
            || !command.normprobs.is_empty()
            || !command.scatterplots.is_empty()
            || command.partial.is_some();
        let partial = match &command.partial {
            Some(items) => self.expand(items)?,
            None => Vec::new(),
        };
        for dependent in &dependents {
            let skipped = if model_file.is_some() {
                " and is absent from the model file"
            } else {
                ""
            };
            let yi = index(dependent);
            // candidates: every variable named on a method, in matrix order, but the dependent
            let mut candidates: Vec<usize> = blocks
                .iter()
                .flat_map(|(_, list, _)| list.iter().copied())
                .filter(|&k| k != yi)
                .collect();
            candidates.sort_unstable();
            candidates.dedup();
            let order: Vec<usize> = candidates.iter().copied().chain([yi]).collect();
            let sub = |m: &Matrix| -> Matrix {
                order
                    .iter()
                    .map(|&i| order.iter().map(|&j| m[i][j]).collect())
                    .collect()
            };
            // with PAIRWISE the smallest count of a pair stands for C and that pair's sum of
            // weights for W, so that the intercept's variance s2 / W and the residual df C - p*
            // rest on the same cases (W equals C without REGWGT)
            let pairs = || {
                order
                    .iter()
                    .flat_map(|&i| order.iter().map(move |&j| (i, j)))
            };
            // among pairs with equal counts, the smallest W
            let (pair_c, pair_w) = pairs().map(|(i, j)| (mo.c[i][j], mo.w[i][j])).fold(
                (f64::INFINITY, f64::INFINITY),
                |a, b| {
                    if b.0 < a.0 || (b.0 == a.0 && b.1 < a.1) {
                        b
                    } else {
                        a
                    }
                },
            );
            let eq = Equation {
                names: order.iter().map(|&i| names[i].clone()).collect(),
                texts: order
                    .iter()
                    .map(|&i| shown.variable(&variables[i]))
                    .collect(),
                r: sub(&mo.corr),
                var: order.iter().map(|&i| mo.cov[i][i]).collect(),
                mean: order.iter().map(|&i| mo.mean[i]).collect(),
                cov: sub(&mo.cov),
                c: pair_c,
                w: pair_w,
                origin: command.origin,
            };
            // C is a sum of weights: at 1 or less the variances have no degrees of freedom
            if eq.c <= 1.0 {
                warnings.push(format!(
                    "too few cases have valid values of {dependent} and its independent variables; \
                     it gets no equation{skipped}"
                ));
                continue;
            }
            // a spread within 64 roundings of the mean is rounding (a substituted mean of 0.1,
            // weights that do not sum exactly), not variance; a dependent of 1E12 + 0 or 1 varies
            let (var_y, mean_y) = (eq.var[eq.y()], eq.mean[eq.y()]);
            if var_y.is_nan() || var_y <= 0.0 || var_y.sqrt() <= 64.0 * f64::EPSILON * mean_y.abs()
            {
                warnings.push(format!(
                    "{dependent} has no variance in the cases of the analysis; it gets no equation{skipped}"
                ));
                continue;
            }
            // the methods as indices into the equation
            let position = |k: &usize| candidates.iter().position(|c| c == k);
            let eq_blocks: Vec<MethodBlock> = blocks
                .iter()
                .map(|(kind, list, subsets)| {
                    let list = list.iter().filter_map(position).collect();
                    let subsets = subsets
                        .iter()
                        .map(|set_of| set_of.iter().filter_map(position).collect())
                        .collect();
                    (*kind, list, subsets)
                })
                .collect();
            let models = select(&eq, &eq_blocks, &criteria, &mut warnings);
            if models.is_empty() {
                warnings.push(format!(
                    "no variable entered the equation of {dependent}{skipped}"
                ));
                continue;
            }
            let fits: Vec<Fit> = models.iter().map(|m| fit(&eq, &m.set)).collect();
            if let Some(f) = fits.iter().find(|f| f.df_res.is_nan()) {
                warnings.push(format!(
                    "the cases of {dependent} weigh {} in all, less than the {} coefficients of a model: \
                     it has no residual degrees of freedom, so the statistics that need them are empty",
                    eq.c, f.k
                ));
            }
            let last = fits.last().expect("at least one model");
            let wants_cases = !command.save.is_empty()
                || command.residuals.is_some()
                || command.casewise.is_some()
                || charted;
            let in_fit: Vec<bool> = (0..cases)
                .map(|k| match command.missing {
                    RegressionMissing::Listwise => complete[k] && selected[k],
                    RegressionMissing::MeanSubstitution => cf[k] > 0.0,
                    RegressionMissing::Pairwise => {
                        cf[k] > 0.0
                            && !raw[yi][k].is_nan()
                            && last.b.iter().all(|b| !raw[order[b.0]][k].is_nan())
                    }
                })
                .collect();
            let rows = wants_cases.then(|| {
                let x = |j: usize, k: usize| source[order[j]][k];
                case_values(&eq, last, &x, &case_weight, &g, command, &in_fit)
            });
            let dw = rows
                .as_ref()
                .and_then(|rows| durbin_watson(rows, &c, &g, &in_fit));
            tables.extend(equation_tables(command, &eq, &models, &fits, &criteria, dw));
            if let Some(out) = &command.outfile {
                if outfile.is_some() {
                    return Err(Error(
                        "REGRESSION: OUTFILE is for one dependent variable".into(),
                    ));
                }
                outfile = Some(outfile_matrix(&eq, last, out.correlations));
            }
            if let Some((_, with_covariance)) = &model_file {
                equations.push(model_equation(&eq, last, *with_covariance, |j| {
                    replacements.get(order[j]).copied()
                }));
            }
            pool.extend(pool_items(&eq, &fits));
            if let Some(rows) = rows {
                if charted {
                    let x = |j: usize, k: usize| source[order[j]][k];
                    let variable = |name: &str| {
                        let i = names.iter().position(|n| n.eq_ignore_ascii_case(name))?;
                        Some((shown.variable(&variables[i]), source[i].clone()))
                    };
                    // with SELECT the plots are of the selected and the unselected cases apart,
                    // or of all cases together (POOLED)
                    let unselected: Vec<bool> = (0..cases)
                        .map(|k| command.select.is_some() && !selected[k] && !in_fit[k])
                        .collect();
                    let everyone: Vec<bool> =
                        (0..cases).map(|k| in_fit[k] || unselected[k]).collect();
                    let pooled = command.residuals.as_ref().is_some_and(|r| r.pooled);
                    let groups: Vec<(&str, &Vec<bool>)> = if command.select.is_none() {
                        vec![("", &in_fit)]
                    } else if pooled {
                        vec![(" (all cases)", &everyone)]
                    } else {
                        vec![
                            (" (selected cases)", &in_fit),
                            (" (unselected cases)", &unselected),
                        ]
                    };
                    for (suffix, group) in groups {
                        let plots = plots::Plots {
                            command,
                            eq: &eq,
                            fit: last,
                            x: &x,
                            rows: &rows,
                            c: &c,
                            g: &g,
                            in_fit: group,
                            variable: &variable,
                            partial: &partial,
                        };
                        let mut made = plots.charts(&mut warnings);
                        for chart in &mut made {
                            chart.title.push_str(suffix);
                        }
                        charts.extend(made);
                    }
                }
                let coefficients = coefficient_names(&eq, last);
                tables.extend(self.residual_tables(
                    command,
                    &eq,
                    &rows,
                    &c,
                    (&in_fit, &selected),
                    &coefficients,
                )?);
                per_case.push(PerCase {
                    dependent: dependent.clone(),
                    coefficients,
                    rows,
                });
            }
        }
        if model_file.is_some() && equations.is_empty() {
            warnings.push("REGRESSION: no equation was fitted, so OUTFILE is not written".into());
            model_file = None;
        }
        if command.template {
            warnings.push("REGRESSION: TEMPLATE is ignored; charts come as data".into());
        }
        if command.statistics.label {
            warnings.push(
                "REGRESSION: STATISTICS LABEL changes nothing; the tables show names or labels as SET TVARS says".into(),
            );
        }
        for warning in warnings {
            self.warn(warning);
        }
        if let Some(out) = matrix_out.or(outfile) {
            let part = self.matrix_part("REGRESSION", &out)?;
            self.matrix_parts.1.push(part);
        }
        self.charts.extend(charts);
        if let Some(items) = self.pool_items.as_mut() {
            items.extend(pool);
        }
        if !command.save.is_empty() {
            self.save_regression(command, &per_case)?;
        }
        if let Some((file, _)) = &model_file {
            let model = json!({
                "format": "statscraft-regression-model",
                "version": 1,
                "constant": !command.origin,
                "equations": equations,
            });
            self.write_json("REGRESSION", file, "model", &model)?;
        }
        Ok(tables)
    }
}

/// The ROWTYPE_ of the records that hold the sums of the regression weights in a matrix file
/// written with REGWGT. The manual names no record for them; other readers skip it.
const REGWGT_ROW: &str = "N_REGWGT";

/// The moments of the variables from matrix materials: the means, standard deviations, counts
/// and the correlations (OCORR when the equation goes through the origin).
fn matrix_moments(
    m: &Materials,
    names: &[String],
    origin: bool,
    warnings: &mut Vec<String>,
) -> Result<Moments, Error> {
    let found: Vec<String> = names
        .iter()
        .map(|n| {
            m.all
                .iter()
                .find(|a| a.eq_ignore_ascii_case(n))
                .cloned()
                .ok_or_else(|| {
                    Error(format!(
                        "REGRESSION /MATRIX=IN: the matrix file has no variable {n}"
                    ))
                })
        })
        .collect::<Result<_, _>>()?;
    let fail = |e: String| Error(format!("REGRESSION /MATRIX=IN: {e}"));
    let (wanted, other) = if origin {
        ("OCORR", "CORR")
    } else {
        ("CORR", "OCORR")
    };
    let corr = match m.matrix(wanted, &found).map_err(fail)? {
        Some(r) => r,
        None => {
            let r = m.matrix(other, &found).map_err(fail)?.ok_or_else(|| {
                Error(format!(
                    "REGRESSION /MATRIX=IN: the matrix file has no {wanted} records"
                ))
            })?;
            warnings.push(format!(
                "REGRESSION /MATRIX=IN: the file has {other} records, not {wanted}; the matrix was written {} ORIGIN",
                if origin { "without" } else { "with" }
            ));
            r
        }
    };
    let need = |kind: &str| {
        m.vector(kind, &found).ok_or_else(|| {
            Error(format!(
                "REGRESSION /MATRIX=IN: the matrix file has no {kind} record"
            ))
        })
    };
    let mean = need("MEAN")?;
    let sd = match m.vector("STDDEV", &found) {
        Some(sd) => sd,
        None => need("SD")?,
    };
    let c = m
        .counts(&found)
        .map_err(|e| Error(format!("REGRESSION /MATRIX=IN: {e}")))?
        .ok_or_else(|| Error("REGRESSION /MATRIX=IN: the matrix file has no N record".into()))?;
    let p = found.len();
    let cov = (0..p)
        .map(|i| (0..p).map(|j| corr[i][j] * sd[i] * sd[j]).collect())
        .collect();
    // a file written with REGWGT has the sums of the weights; else W is C
    let w = match m.counts_of(REGWGT_ROW, &found).map_err(fail)? {
        Some(w) => w,
        None => c.clone(),
    };
    Ok(Moments {
        mean,
        cov,
        corr,
        c,
        w,
    })
}

/// What pooling over imputations needs from each model: every coefficient with its squared
/// standard error, and the slopes with their covariance matrix for the test that all are 0.
fn pool_items(eq: &Equation, fits: &[Fit]) -> Vec<PoolItem> {
    let dependent = &eq.texts[eq.y()];
    let mut out = Vec::new();
    for (i, f) in fits.iter().enumerate() {
        let model = Cell::Number((i + 1) as f64);
        let coefficients = f.constant.iter().map(|&(b, se)| ("(Constant)", b, se));
        let slopes = f.b.iter().map(|&(j, b, se)| (eq.texts[j].as_str(), b, se));
        for (name, b, se) in coefficients.chain(slopes) {
            out.push(PoolItem::Estimate {
                title: format!("Pooled Coefficients: {dependent}"),
                heads: vec!["Model".into(), String::new()],
                label: vec![model.clone(), Cell::Text(name.into())],
                kind: Kind::Test {
                    name: "B",
                    exp: false,
                },
                q: b,
                u: se * se,
            });
        }
        if !f.b.is_empty() {
            out.push(PoolItem::Joint {
                title: format!("Pooled Model Test: {dependent}"),
                heads: vec!["Model".into()],
                label: vec![model],
                q: f.b.iter().map(|b| b.1).collect(),
                u: f.b
                    .iter()
                    .map(|a| f.b.iter().map(|c| f.cov(eq, a.0, c.0)).collect())
                    .collect(),
            });
        }
    }
    out
}

fn equation_tables(
    command: &Regression,
    eq: &Equation,
    models: &[Model],
    fits: &[Fit],
    criteria: &RegressionCriteria,
    dw: Option<f64>,
) -> Vec<Table> {
    let s = &command.statistics;
    let y = eq.y();
    let dependent = &eq.texts[y];
    let caption = Some(format!("Dependent variable: {dependent}."));
    let model_cell = |i: usize| Cell::Number((i + 1) as f64);
    let mut out = Vec::new();
    let names = |list: &[usize]| -> Cell {
        if list.is_empty() {
            Cell::Empty
        } else {
            Cell::Text(
                list.iter()
                    .map(|&k| eq.texts[k].as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            )
        }
    };
    out.push(table(
        "Variables Entered/Removed",
        1,
        plain(&["Model", "Variables Entered", "Variables Removed", "Method"]),
        models
            .iter()
            .enumerate()
            .map(|(i, m)| {
                vec![
                    model_cell(i),
                    names(&m.entered),
                    names(&m.removed),
                    text(&m.method),
                ]
            })
            .collect(),
        caption.clone(),
    ));
    let predictors: Vec<String> = models
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let mut list: Vec<&str> = Vec::new();
            if !eq.origin {
                list.push("(Constant)");
            }
            list.extend((0..y).filter(|&j| m.set[j]).map(|j| eq.texts[j].as_str()));
            format!("model {}: {}", i + 1, list.join(", "))
        })
        .collect();
    let predictors_caption = Some(format!(
        "Predictors: {}. Dependent variable: {dependent}.",
        predictors.join("; ")
    ));

    // Model Summary
    let durbin = command.residuals.as_ref().is_some_and(|r| r.durbin);
    if s.r || s.change || s.selection || durbin {
        let mut columns = plain(&["Model"]);
        if s.r {
            columns.extend(plain(&[
                "R",
                "R Square",
                "Adjusted R Square",
                "Std. Error of the Estimate",
            ]));
        }
        if s.change {
            for c in ["R Square Change", "F Change", "df1", "df2", "Sig. F Change"] {
                columns.push(("Change Statistics".into(), c.into()));
            }
        }
        if durbin {
            columns.extend(plain(&["Durbin-Watson"]));
        }
        if s.selection {
            for c in [
                "Akaike Information Criterion",
                "Amemiya Prediction Criterion",
                "Mallows' Prediction Criterion",
                "Schwarz Bayesian Criterion",
            ] {
                columns.push(("Selection Criteria".into(), c.into()));
            }
        }
        // Mallows' criterion compares with the equation of every candidate
        let full_mse = {
            let mut set = vec![false; y];
            for k in 0..y {
                let m = eq.swept(&set);
                if eq.may_enter(&m, &set, k, criteria.tolerance) {
                    set[k] = true;
                }
            }
            fit(eq, &set).mse
        };
        let rows = fits
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let mut row = vec![model_cell(i)];
                if s.r {
                    let adj = f.r2 - (1.0 - f.r2) * f.p as f64 / f.df_res;
                    row.extend([
                        number(Some(f.r2.max(0.0).sqrt())),
                        number(Some(f.r2)),
                        number(Some(adj)),
                        number(Some(f.mse.sqrt())),
                    ]);
                }
                if s.change {
                    let previous = if i == 0 { 0.0 } else { fits[i - 1].r2 };
                    let change = f.r2 - previous;
                    let (q_in, q_out) = (models[i].entered.len(), models[i].removed.len());
                    let (fc, df1, df2) = if q_out > 0 && q_in == 0 {
                        let q = q_out as f64;
                        (
                            change * (f.df_res - q) / (q * (previous - 1.0)),
                            q,
                            f.df_res - q,
                        )
                    } else {
                        let q = if i == 0 { f.p } else { q_in }.max(1) as f64;
                        (change * f.df_res / (q * (1.0 - f.r2)), q, f.df_res)
                    };
                    let fc = if df2 > 0.0 { fc } else { f64::NAN };
                    row.extend([
                        number(Some(change)),
                        number(Some(fc)),
                        number(Some(df1)),
                        number(Some(df2)),
                        number(Some(f_p(fc, df1, df2))),
                    ]);
                }
                if durbin {
                    row.push(if i + 1 == fits.len() {
                        number(dw)
                    } else {
                        Cell::Empty
                    });
                }
                if s.selection {
                    let ln = (f.ss_res / eq.c).ln();
                    row.extend([
                        number(Some(eq.c * ln + 2.0 * f.k)),
                        number(Some((1.0 - f.r2) * (eq.c + f.k) / f.df_res)),
                        number(Some(f.ss_res / full_mse + 2.0 * f.k - eq.c)),
                        number(Some(eq.c * ln + f.k * eq.c.ln())),
                    ]);
                }
                row
            })
            .collect();
        out.push(table(
            "Model Summary",
            1,
            columns,
            rows,
            predictors_caption.clone(),
        ));
    }

    if s.anova {
        let mut rows = Vec::new();
        for (i, f) in fits.iter().enumerate() {
            let df_reg = f.p as f64;
            let ms_reg = f.ss_reg / df_reg;
            // no residual degrees of freedom: no F
            let fv = if f.df_res > 0.0 {
                ms_reg / f.mse
            } else {
                f64::NAN
            };
            let df_total = eq.c - f64::from(u8::from(!eq.origin));
            rows.push(vec![
                model_cell(i),
                text("Regression"),
                number(Some(f.ss_reg)),
                number(Some(df_reg)),
                number(Some(ms_reg)),
                number(Some(fv)),
                number(Some(f_p(fv, df_reg, f.df_res))),
            ]);
            rows.push(vec![
                Cell::Empty,
                text("Residual"),
                number(Some(f.ss_res)),
                number(Some(f.df_res)),
                number(Some(f.mse)),
                Cell::Empty,
                Cell::Empty,
            ]);
            rows.push(vec![
                Cell::Empty,
                text("Total"),
                number(Some(f.ss_reg + f.ss_res)),
                number(Some(df_total)),
                Cell::Empty,
                Cell::Empty,
                Cell::Empty,
            ]);
        }
        out.push(table(
            "ANOVA",
            2,
            plain(&[
                "Model",
                "",
                "Sum of Squares",
                "df",
                "Mean Square",
                "F",
                "Sig.",
            ]),
            rows,
            predictors_caption.clone(),
        ));
    }

    // TEST: what each set costs in R square when it leaves the equation it was entered into
    let mut subset_rows = Vec::new();
    for (i, (m, full)) in models.iter().zip(fits).enumerate() {
        if m.subsets.is_empty() {
            continue;
        }
        for (j, subset) in m.subsets.iter().enumerate() {
            let mut without = m.set.clone();
            for &k in subset {
                without[k] = false;
            }
            let smaller = fit(eq, &without);
            let ss = full.ss_reg - smaller.ss_reg;
            let df = subset.len() as f64;
            let f = if full.df_res > 0.0 {
                ss / df / full.mse
            } else {
                f64::NAN
            };
            let label = subset
                .iter()
                .map(|&k| eq.texts[k].as_str())
                .collect::<Vec<_>>()
                .join(", ");
            subset_rows.push(vec![
                model_cell(i),
                text(format!("Set {}: {label}", j + 1)),
                number(Some(full.r2 - smaller.r2)),
                number(Some(ss)),
                number(Some(df)),
                number(Some(ss / df)),
                number(Some(f)),
                number(Some(f_p(f, df, full.df_res))),
            ]);
        }
        subset_rows.push(vec![
            model_cell(i),
            text("Residual"),
            Cell::Empty,
            number(Some(full.ss_res)),
            number(Some(full.df_res)),
            number(Some(full.mse)),
            Cell::Empty,
            Cell::Empty,
        ]);
    }
    if !subset_rows.is_empty() {
        out.push(table(
            "Subset Tests",
            2,
            plain(&[
                "Model",
                "",
                "R Square Change",
                "Sum of Squares",
                "df",
                "Mean Square",
                "F",
                "Sig.",
            ]),
            subset_rows,
            caption.clone(),
        ));
    }

    let test_name = if s.f { "F" } else { "t" };
    if s.coeff || s.ci.is_some() || s.zpp || s.tol || s.collin || s.ses {
        let mut columns = plain(&["Model", ""]);
        if s.coeff {
            columns.push(("Unstandardized Coefficients".into(), "B".into()));
            columns.push(("Unstandardized Coefficients".into(), "Std. Error".into()));
            columns.push(("Standardized Coefficients".into(), "Beta".into()));
        }
        if s.ses {
            columns.push(("Standardized Coefficients".into(), "Std. Error".into()));
        }
        if s.coeff {
            columns.extend(plain(&[test_name, "Sig."]));
        }
        let ci_group =
            s.ci.map(|level| format!("{level:.1}% Confidence Interval for B"));
        if let Some(group) = &ci_group {
            columns.push((group.clone(), "Lower Bound".into()));
            columns.push((group.clone(), "Upper Bound".into()));
        }
        if s.zpp {
            for c in ["Zero-order", "Partial", "Part"] {
                columns.push(("Correlations".into(), c.into()));
            }
        }
        if s.tol {
            columns.push(("Collinearity Statistics".into(), "Tolerance".into()));
        }
        if s.collin {
            columns.push(("Collinearity Statistics".into(), "VIF".into()));
        }
        let mut rows = Vec::new();
        for (i, f) in fits.iter().enumerate() {
            let m = &f.swept;
            let q =
                s.ci.map(|level| t_quantile((1.0 - level / 100.0) / 2.0, f.df_res));
            let test = |b: f64, se: f64| {
                let t = b / se;
                let sig = t_p(t, f.df_res);
                (if s.f { t * t } else { t }, sig)
            };
            let mut first = true;
            let mut push = |name: String, b: f64, se: f64, beta: Option<(f64, usize)>| {
                let mut row = vec![
                    if first { model_cell(i) } else { Cell::Empty },
                    Cell::Text(name),
                ];
                first = false;
                let (tv, sig) = test(b, se);
                if s.coeff {
                    row.extend([number(Some(b)), number(Some(se)), number(beta.map(|b| b.0))]);
                }
                if s.ses {
                    row.push(number(
                        beta.map(|(_, j)| (f.unexplained * m[j][j] / f.df_res).sqrt()),
                    ));
                }
                if s.coeff {
                    row.extend([number(Some(tv)), number(Some(sig))]);
                }
                if let Some(q) = q {
                    row.extend([number(Some(b - q * se)), number(Some(b + q * se))]);
                }
                if s.zpp {
                    match beta {
                        Some((beta, j)) => row.extend([
                            number(Some(eq.r[y][j])),
                            number(Some(beta / (m[j][j] * f.unexplained + beta * beta).sqrt())),
                            number(Some(beta / m[j][j].sqrt())),
                        ]),
                        None => row.extend([Cell::Empty, Cell::Empty, Cell::Empty]),
                    }
                }
                if s.tol {
                    row.push(number(beta.map(|(_, j)| 1.0 / m[j][j])));
                }
                if s.collin {
                    row.push(number(beta.map(|(_, j)| m[j][j])));
                }
                rows.push(row);
            };
            if let Some((b0, se0)) = f.constant {
                push("(Constant)".into(), b0, se0, None);
            }
            for &(j, b, se) in &f.b {
                push(eq.texts[j].clone(), b, se, Some((m[y][j], j)));
            }
        }
        out.push(table("Coefficients", 2, columns, rows, caption.clone()));
    }

    if s.outs {
        let mut columns = plain(&[
            "Model",
            "",
            "Beta In",
            test_name,
            "Sig.",
            "Partial Correlation",
        ]);
        if s.tol {
            columns.push(("Collinearity Statistics".into(), "Tolerance".into()));
        }
        if s.collin {
            columns.push(("Collinearity Statistics".into(), "VIF".into()));
        }
        columns.push(("Collinearity Statistics".into(), "Minimum Tolerance".into()));
        let mut rows = Vec::new();
        for (i, (model, f)) in models.iter().zip(fits).enumerate() {
            let m = &f.swept;
            let mut first = true;
            for k in (0..y).filter(|&k| !model.set[k]) {
                let r_kk = m[k][k];
                let usable = r_kk > 1e-12;
                let beta = usable.then(|| m[y][k] / r_kk);
                let df = f.df_res - 1.0;
                let fv = df * m[y][k] * m[y][k] / (r_kk * f.unexplained - m[y][k] * m[y][k]);
                let t = fv.sqrt() * m[y][k].signum();
                let min_tol = (0..y)
                    .filter(|&j| model.set[j])
                    .map(|j| 1.0 / (m[j][j] - m[j][k] * m[k][j] / r_kk))
                    .fold(r_kk, f64::min);
                let mut row = vec![
                    if first { model_cell(i) } else { Cell::Empty },
                    Cell::Text(eq.texts[k].clone()),
                    number(beta),
                    number(usable.then_some(if s.f { fv } else { t })),
                    number(usable.then(|| t_p(t, df))),
                    number(usable.then(|| m[y][k] / (f.unexplained * r_kk).sqrt())),
                ];
                first = false;
                if s.tol {
                    row.push(number(Some(r_kk)));
                }
                if s.collin {
                    row.push(number(usable.then(|| 1.0 / r_kk)));
                }
                row.push(number(usable.then_some(min_tol)));
                rows.push(row);
            }
        }
        if !rows.is_empty() {
            out.push(table(
                "Excluded Variables",
                2,
                columns,
                rows,
                predictors_caption.clone(),
            ));
        }
    }

    let used: Vec<usize> = (0..y)
        .filter(|&j| models.iter().any(|m| m.set[j]))
        .collect();
    if s.bcov {
        let mut columns = plain(&["Model", "", ""]);
        columns.extend(used.iter().map(|&j| (String::new(), eq.texts[j].clone())));
        let mut rows = Vec::new();
        for (i, (model, f)) in models.iter().zip(fits).enumerate() {
            let in_: Vec<usize> = (0..y).filter(|&j| model.set[j]).collect();
            let mut first = true;
            for (block, correlation) in [("Correlations", true), ("Covariances", false)] {
                for (n, &a) in in_.iter().enumerate() {
                    let mut row = vec![
                        if first { model_cell(i) } else { Cell::Empty },
                        if n == 0 { text(block) } else { Cell::Empty },
                        Cell::Text(eq.texts[a].clone()),
                    ];
                    first = false;
                    for &c in &used {
                        row.push(if !model.set[c] {
                            Cell::Empty
                        } else if correlation {
                            let m = &f.swept;
                            number(Some(m[a][c] / (m[a][a] * m[c][c]).sqrt()))
                        } else {
                            number(Some(f.cov(eq, a, c)))
                        });
                    }
                    rows.push(row);
                }
            }
        }
        out.push(table(
            "Coefficient Correlations",
            3,
            columns,
            rows,
            caption.clone(),
        ));
    }

    if s.collin {
        let mut columns = plain(&["Model", "Dimension", "Eigenvalue", "Condition Index"]);
        if !eq.origin {
            columns.push(("Variance Proportions".into(), "(Constant)".into()));
        }
        columns.extend(
            used.iter()
                .map(|&j| ("Variance Proportions".into(), eq.texts[j].clone())),
        );
        let mut rows = Vec::new();
        for (i, model) in models.iter().enumerate() {
            let in_: Vec<usize> = (0..y).filter(|&j| model.set[j]).collect();
            // the uncentered cross-products of the constant and the variables, scaled to
            // unit diagonal
            let terms: Vec<Option<usize>> = (!eq.origin)
                .then_some(None)
                .into_iter()
                .chain(in_.iter().map(|&j| Some(j)))
                .collect();
            let raw: Matrix = terms
                .iter()
                .map(|&a| terms.iter().map(|&b| eq.cross(a, b)).collect())
                .collect();
            let scaled: Matrix = (0..terms.len())
                .map(|a| {
                    (0..terms.len())
                        .map(|b| raw[a][b] / (raw[a][a] * raw[b][b]).sqrt())
                        .collect()
                })
                .collect();
            let pairs = symmetric_eigen(&scaled);
            let largest = pairs.first().map_or(f64::NAN, |p| p.0);
            let phi: Vec<Vec<f64>> = pairs
                .iter()
                .map(|(lambda, v)| v.iter().map(|x| x * x / lambda).collect())
                .collect();
            let totals: Vec<f64> = (0..terms.len())
                .map(|t| phi.iter().map(|row| row[t]).sum())
                .collect();
            for (d, (lambda, _)) in pairs.iter().enumerate() {
                let mut row = vec![
                    if d == 0 { model_cell(i) } else { Cell::Empty },
                    Cell::Number((d + 1) as f64),
                    number(Some(*lambda)),
                    // Belsley's condition index, the root of the ratio
                    number(Some((largest / lambda).sqrt())),
                ];
                let proportion = |t: usize| number(Some(phi[d][t] / totals[t]));
                if !eq.origin {
                    row.push(proportion(0));
                }
                for &j in &used {
                    row.push(match in_.iter().position(|&k| k == j) {
                        Some(at) => proportion(at + usize::from(!eq.origin)),
                        None => Cell::Empty,
                    });
                }
                rows.push(row);
            }
        }
        out.push(table(
            "Collinearity Diagnostics",
            2,
            columns,
            rows,
            caption.clone(),
        ));
    }

    if s.xtx {
        let last = fits.last().expect("a model");
        let mut columns = plain(&[""]);
        columns.extend(eq.texts.iter().map(|n| (String::new(), n.clone())));
        let rows = eq
            .texts
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let mut row = vec![Cell::Text(name.clone())];
                row.extend(last.swept[i].iter().map(|v| number(Some(*v))));
                row
            })
            .collect();
        out.push(table(
                "Swept Correlation Matrix",
                1,
                columns,
                rows,
                Some(format!(
                    "The correlation matrix swept on the variables of model {}. Dependent variable: {dependent}.",
                    fits.len()
                )),
            ));
    }
    out
}

/// The temporary variables of one dependent's final equation, case by case.
struct PerCase {
    dependent: String,
    /// The names of the coefficients, the constant ("Intercept") first, for DFBETA and SDBETA.
    coefficients: Vec<String>,
    rows: Vec<Option<CaseValues>>,
}

/// OUTFILE: a COV (or CORR) record for each coefficient of the equation (the constant first),
/// then the records EST, SE, SIG and DF.
fn outfile_matrix(eq: &Equation, f: &Fit, correlations: bool) -> MatrixRows {
    let y = eq.y();
    let cov = coefficient_covariance(eq, f, correlations);
    let size = cov.len();
    let mut names: Vec<String> = Vec::new();
    let mut estimates: Vec<f64> = Vec::new();
    let mut errors: Vec<f64> = Vec::new();
    if let Some((b0, se0)) = f.constant {
        names.push("(Constant)".into());
        estimates.push(b0);
        errors.push(se0);
    }
    for &(j, b, se) in &f.b {
        names.push(eq.texts[j].clone());
        estimates.push(b);
        errors.push(se);
    }
    let columns = (1..=size).map(|k| format!("P{k}")).collect();
    let labels = names.iter().cloned().map(Some).collect();
    let mut out = MatrixRows::new(columns, labels);
    for i in 0..size {
        let row = (0..size)
            .map(|j| {
                if correlations {
                    cov[i][j] / (cov[i][i] * cov[j][j]).sqrt()
                } else {
                    cov[i][j]
                }
            })
            .collect();
        out.push(if correlations { "CORR" } else { "COV" }, &names[i], row);
    }
    let dependent = &eq.texts[y];
    out.push("EST", dependent, estimates.clone());
    out.push("SE", dependent, errors.clone());
    out.push(
        "SIG",
        dependent,
        estimates
            .iter()
            .zip(&errors)
            .map(|(b, se)| t_p(b / se, f.df_res))
            .collect(),
    );
    out.push("DF", dependent, vec![f.df_res; size]);
    out
}

/// The covariance matrix of the coefficients, the constant first (unless ORIGIN). That of the
/// coefficients of the standardized equation is (1 - R square) / df times the inverse of the
/// correlations of the independents; it is scaled to the unstandardized ones, and the constant
/// b0 = mean y - sum b_j mean x_j follows. With `correlations` it is left unscaled by the
/// residual variance, for CORB.
fn coefficient_covariance(eq: &Equation, f: &Fit, correlations: bool) -> Vec<Vec<f64>> {
    let y = eq.y();
    let m = &f.swept;
    let offset = usize::from(f.constant.is_some());
    let size = offset + f.b.len();
    let mut cov = vec![vec![0.0; size]; size];
    // the correlations do not depend on the residual variance, so they leave it out and stay
    // defined in a perfect fit, as those of the Coefficient Correlations table do
    let unexplained = if correlations { 1.0 } else { f.unexplained };
    for (a, &(ja, ..)) in f.b.iter().enumerate() {
        for (b, &(jb, ..)) in f.b.iter().enumerate() {
            let standardized = unexplained / f.df_res * m[ja][jb];
            let scale = (eq.var[y] / eq.var[ja]).sqrt() * (eq.var[y] / eq.var[jb]).sqrt();
            cov[offset + a][offset + b] = standardized * scale;
        }
    }
    if let Some((_, se0)) = f.constant {
        cov[0][0] = if correlations {
            // the variance of the constant as in fit(), on the same scale
            let mut v = eq.ss_total() / (f.df_res * eq.w);
            for (a, &(ja, ..)) in f.b.iter().enumerate() {
                for (b, &(jb, ..)) in f.b.iter().enumerate() {
                    v += eq.mean[ja] * eq.mean[jb] * cov[offset + a][offset + b];
                }
            }
            v
        } else {
            se0 * se0
        };
        for b in 0..f.b.len() {
            let c: f64 =
                f.b.iter()
                    .enumerate()
                    .map(|(a, &(ja, ..))| -eq.mean[ja] * cov[offset + a][offset + b])
                    .sum();
            cov[0][offset + b] = c;
            cov[offset + b][0] = c;
        }
    }
    cov
}

/// OUTFILE MODEL or PARAMETER: the last equation of one dependent, its coefficients by variable
/// name (the constant first, unless ORIGIN); MODEL adds their standard errors, the residual
/// degrees of freedom and mean square, and the covariance matrix of the coefficients.
fn model_equation(
    eq: &Equation,
    f: &Fit,
    with_covariance: bool,
    replacement: impl Fn(usize) -> Option<f64>,
) -> serde_json::Value {
    let parameter = |name: &str, b: f64, se: f64| {
        let mut p = json!({ "name": name, "estimate": b });
        if with_covariance {
            p["std_error"] = json!(se);
        }
        p
    };
    let mut parameters = Vec::new();
    if let Some((b0, se0)) = f.constant {
        parameters.push(parameter("(Constant)", b0, se0));
    }
    for &(j, b, se) in &f.b {
        let mut p = parameter(&eq.names[j], b, se);
        if let Some(mean) = replacement(j) {
            p["missing_mean"] = json!(mean);
        }
        parameters.push(p);
    }
    let mut equation = json!({
        "dependent": eq.names[eq.y()],
        "parameters": parameters,
    });
    if with_covariance {
        equation["df"] = json!(f.df_res);
        equation["residual_mean_square"] = json!(f.mse);
        equation["covariance"] = json!(coefficient_covariance(eq, f, false));
    }
    equation
}

fn coefficient_names(eq: &Equation, fit: &Fit) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    if !eq.origin {
        names.push("Intercept".into());
    }
    names.extend(fit.b.iter().map(|b| eq.names[b.0].clone()));
    names
}

/// The temporary variables of every case; None for a case without valid values of the
/// variables of the equation. `x(j, k)` is the value of equation variable j in case k.
fn case_values(
    eq: &Equation,
    fit: &Fit,
    x: &dyn Fn(usize, usize) -> f64,
    c: &[f64],
    g: &[f64],
    command: &Regression,
    in_fit: &[bool],
) -> Vec<Option<CaseValues>> {
    let y = eq.y();
    let m = &fit.swept;
    let vars: Vec<usize> = fit.b.iter().map(|b| b.0).collect();
    let k_coef = fit.k;
    let s2 = fit.mse;
    let s = s2.sqrt();
    let weighted = command.regwgt.is_some();
    let origin = eq.origin;
    let level = command.criteria.cin;
    let t = t_quantile((1.0 - level / 100.0) / 2.0, fit.df_res);
    // (X'WX)^-1 for DFBETA and SDBETA, in blocks of C^-1, the inverse of the centered cross
    // products that the model swept (as the leverage below uses it), with u the means:
    // [1/W + u'C^-1 u, -u'C^-1; -C^-1 u, C^-1]. The uncentered X'WX itself is singular to
    // working precision once a variable is shifted by 1E6, and every case lost its values.
    let c_inv: Matrix = vars
        .iter()
        .map(|&ja| {
            vars.iter()
                .map(|&jb| m[ja][jb] / ((eq.c - 1.0) * (eq.var[ja] * eq.var[jb]).sqrt()))
                .collect()
        })
        .collect();
    let means: Vec<f64> = vars.iter().map(|&j| eq.mean[j]).collect();
    let constant_diag = 1.0 / eq.w
        + c_inv
            .iter()
            .zip(&means)
            .map(|(row, ma)| ma * row.iter().zip(&means).map(|(i, mb)| i * mb).sum::<f64>())
            .sum::<f64>();
    let coefficients = usize::from(!origin) + vars.len();
    let cases = c.len();
    let predictors = |k: usize| -> Option<Vec<f64>> {
        let values: Vec<f64> = vars.iter().map(|&j| x(j, k)).collect();
        values.iter().all(|v| !v.is_nan()).then_some(values)
    };
    let predict = |values: &[f64]| -> f64 {
        fit.constant.map_or(0.0, |c| c.0)
            + fit.b.iter().zip(values).map(|(b, v)| b.1 * v).sum::<f64>()
    };
    // the spread of the predicted values over the cases of the analysis, for ZPRED
    let (mut sum, mut n) = (0.0, 0.0);
    for k in (0..cases).filter(|&k| in_fit[k]) {
        if let Some(values) = predictors(k) {
            let d = predict(&values) - eq.mean[y];
            sum += c[k] * d * d;
            n += c[k];
        }
    }
    let sd_pred = (sum / (n - 1.0)).sqrt();
    (0..cases)
        .map(|k| {
            if c[k] <= 0.0 {
                return None;
            }
            let values = predictors(k)?;
            let gk = g[k];
            let mut out = CaseValues::empty(coefficients);
            let pred = predict(&values);
            if gk <= 0.0 {
                // left out of the fit for its regression weight: what needs the weight is empty
                out.pred = pred;
                out.resid = x(y, k) - pred;
                return Some(out);
            }
            let d: Vec<f64> = vars
                .iter()
                .zip(&values)
                .map(|(&j, v)| if origin { *v } else { v - eq.mean[j] })
                .collect();
            let mut h = 0.0;
            for (a, &ja) in vars.iter().enumerate() {
                for (b, &jb) in vars.iter().enumerate() {
                    h += d[a] * d[b] * m[ja][jb] / (eq.var[ja] * eq.var[jb]).sqrt();
                }
            }
            h *= gk / (eq.c - 1.0);
            let ht = if origin { h } else { h + gk / eq.w };
            out.pred = pred;
            out.zpred = if weighted {
                f64::NAN
            } else {
                (pred - eq.mean[y]) / sd_pred
            };
            // a case outside the analysis (unselected) has the leverage it would have as a new
            // case added to the data, as the Algorithms manual gives it
            let (lever, mahal) = if in_fit[k] {
                (h, if origin { eq.c * h } else { (eq.c - 1.0) * h })
            } else {
                // h counts the weight once already: the leverage of the added case is
                // ht / (1 + ht), less gk / (W + gk) when the intercept's share is taken out
                let added = if origin {
                    h / (1.0 + h)
                } else {
                    ht / (1.0 + ht) - gk / (eq.w + gk)
                };
                (
                    added,
                    if origin {
                        (eq.c + 1.0) * added
                    } else {
                        eq.c * added
                    },
                )
            };
            out.lever = lever;
            out.mahal = mahal;
            out.sepred = s * (ht / gk).sqrt();
            out.mcin = (pred - t * out.sepred, pred + t * out.sepred);
            let half = t * s * ((ht + 1.0) / gk).sqrt();
            out.icin = (pred - half, pred + half);
            let yv = x(y, k);
            if yv.is_nan() {
                return Some(out);
            }
            let e = yv - pred;
            out.resid = e;
            out.zresid = if weighted { f64::NAN } else { e / s };
            if in_fit[k] {
                out.sresid = e / (s * ((1.0 - ht) / gk).sqrt());
                out.dresid = e / (1.0 - ht);
                // the manual prints s*(i) and SDRESID without the regression weight g; with it
                // they are those of weighted least squares (as SRESID and COOK already carry g),
                // and the root no longer goes negative for a case with a small g
                let star = (((eq.c - k_coef) * s2 / (1.0 - ht) - gk * out.dresid * out.dresid)
                    / (eq.c - k_coef - 1.0))
                    .sqrt();
                out.sdresid = gk.sqrt() * out.dresid / star;
                out.adjpred = yv - out.dresid;
                out.cook = out.dresid * out.dresid * ht * gk / (s2 * k_coef);
                if c[k] >= 1.0 {
                    let s_i = star * (1.0 - ht).sqrt();
                    out.dffit = ht * e / (1.0 - ht);
                    out.sdfit = out.dffit / (s_i * (ht / gk).sqrt());
                    out.covratio = (s_i / s).powf(2.0 * k_coef) / (1.0 - ht);
                    // each row of (X'WX)^-1 times the case's terms (1, x): C^-1 d for a
                    // variable and 1/W - u'C^-1 d for the constant, d the centered values
                    let cd: Vec<f64> = c_inv
                        .iter()
                        .map(|row| row.iter().zip(&d).map(|(i, v)| i * v).sum::<f64>())
                        .collect();
                    let constant = (!origin).then(|| {
                        let shift: f64 = means.iter().zip(&cd).map(|(ma, v)| ma * v).sum();
                        (1.0 / eq.w - shift, constant_diag)
                    });
                    let rows = constant.into_iter().chain(
                        cd.iter()
                            .zip(&c_inv)
                            .enumerate()
                            .map(|(a, (dot, row))| (*dot, row[a])),
                    );
                    for (a, (dot, diag)) in rows.enumerate() {
                        let dfb = gk * e * dot / (1.0 - ht);
                        out.dfbeta[a] = dfb;
                        out.sdbeta[a] = dfb / (s_i * diag.sqrt());
                    }
                }
            } else {
                let scale = s * ((1.0 + ht) / gk).sqrt();
                out.sresid = e / scale;
                out.dresid = e;
                out.sdresid = e / scale;
                out.adjpred = yv - e;
                // Cook's distance: the mean square of the equation with the case added
                let added = if origin {
                    fit.ss_res + e * e * (1.0 - lever)
                } else {
                    fit.ss_res + e * e * (1.0 - lever - 1.0 / (1.0 + eq.w))
                };
                let s2_added = added / (eq.c + 1.0 - k_coef);
                let numerator = if origin { lever } else { lever + 1.0 / eq.w };
                out.cook = e * e * numerator / (s2_added * k_coef);
            }
            Some(out)
        })
        .collect()
}

/// The Durbin-Watson statistic of the residuals of the cases of the analysis in case order;
/// None with fractional case weights.
fn durbin_watson(
    rows: &[Option<CaseValues>],
    c: &[f64],
    g: &[f64],
    in_fit: &[bool],
) -> Option<f64> {
    let mut previous: Option<f64> = None;
    let (mut num, mut den) = (0.0, 0.0);
    for (k, row) in rows.iter().enumerate() {
        let Some(row) = row.as_ref().filter(|r| in_fit[k] && !r.resid.is_nan()) else {
            continue;
        };
        if c[k].fract() != 0.0 {
            return None;
        }
        let e = row.resid * g[k].sqrt();
        if let Some(p) = previous {
            num += (e - p) * (e - p);
        }
        den += c[k] * e * e;
        previous = Some(e);
    }
    Some(num / den)
}

/// The columns of a temporary variable in a table: one per coefficient for DFBETA and SDBETA,
/// a lower and an upper bound for MCIN and ICIN.
fn temp_columns(var: TempVar, coefficients: &[String]) -> Vec<(String, TempVar, usize)> {
    let label = short_label(var);
    match var {
        TempVar::Dfbeta | TempVar::Sdbeta => coefficients
            .iter()
            .enumerate()
            .map(|(i, name)| (format!("{label} {name}"), var, i))
            .collect(),
        TempVar::Mcin | TempVar::Icin => vec![
            (format!("{label} Lower Bound"), var, 0),
            (format!("{label} Upper Bound"), var, 1),
        ],
        _ => vec![(label.to_string(), var, 0)],
    }
}

fn temp_value(row: &CaseValues, var: TempVar, at: usize) -> f64 {
    match var {
        TempVar::Dfbeta => row.dfbeta.get(at).copied().unwrap_or(f64::NAN),
        TempVar::Sdbeta => row.sdbeta.get(at).copied().unwrap_or(f64::NAN),
        TempVar::Mcin => [row.mcin.0, row.mcin.1][at],
        TempVar::Icin => [row.icin.0, row.icin.1][at],
        _ => row.get(var),
    }
}

impl Engine {
    fn residual_tables(
        &self,
        command: &Regression,
        eq: &Equation,
        rows: &[Option<CaseValues>],
        c: &[f64],
        (in_fit, selected): (&[bool], &[bool]),
        coefficients: &[String],
    ) -> Result<Vec<Table>, Error> {
        use TempVar as T;
        let data = self.active()?;
        let dependent = &eq.texts[eq.y()];
        let caption = Some(format!("Dependent variable: {dependent}."));
        let number_of = |k: usize| self.case_numbers.as_ref().map_or(k, |n| n[k]) + 1;
        let id = command.residuals.as_ref().and_then(|r| r.id.as_ref());
        let id_variable = id.map(|name| data.variable(name)).transpose()?;
        let id_cell = |k: usize| match id_variable.as_ref().map(|v| v.values()) {
            Some(Values::Numeric(values)) => number(values.get(k)),
            Some(Values::String(values)) => Cell::Text(values.get(k).trim_end().to_string()),
            None => Cell::Empty,
        };
        let mut referred: Vec<TempVar> = command.save.iter().map(|s| s.0).collect();
        if let Some(cw) = &command.casewise {
            referred.push(cw.plot);
            referred.extend(&cw.listed);
        }
        if let Some(r) = &command.residuals {
            referred.extend(&r.outliers);
        }
        let mut out = Vec::new();
        let fitted: Vec<(usize, &CaseValues)> = rows
            .iter()
            .enumerate()
            .filter(|(k, _)| in_fit[*k])
            .filter_map(|(k, r)| r.as_ref().map(|r| (k, r)))
            .collect();
        // with SELECT the cases outside the analysis, reported with the others (POOLED) or after
        // them (SEPARATE, the default)
        let unselected: Vec<(usize, &CaseValues)> = rows
            .iter()
            .enumerate()
            .filter(|(k, _)| command.select.is_some() && !selected[*k] && !in_fit[*k])
            .filter_map(|(k, r)| r.as_ref().map(|r| (k, r)))
            .collect();
        let pooled = command.residuals.as_ref().is_some_and(|r| r.pooled);
        let mut all_cases: Vec<(usize, &CaseValues)> =
            fitted.iter().chain(&unselected).copied().collect();
        all_cases.sort_by_key(|(k, _)| *k);
        // (title ending, caption note, cases) of each group of statistics
        let groups: Vec<(&str, &str, &GroupCases)> = if command.select.is_none() {
            vec![("", "", &fitted)]
        } else if pooled {
            vec![("", " All cases, selected and unselected.", &all_cases)]
        } else {
            vec![
                ("", " Selected cases.", &fitted),
                (": Unselected Cases", " Unselected cases.", &unselected),
            ]
        };
        let shown = [
            (T::Pred, true),
            (T::Zpred, true),
            (T::Sepred, referred.contains(&T::Sepred)),
            (T::AdjPred, referred.contains(&T::AdjPred)),
            (T::Resid, true),
            (T::Zresid, true),
            (T::Sresid, referred.contains(&T::Sresid)),
            (T::Dresid, referred.contains(&T::Dresid)),
            (T::Sdresid, referred.contains(&T::Sdresid)),
            (T::Mahal, referred.contains(&T::Mahal)),
            (T::Cook, referred.contains(&T::Cook)),
            (T::Lever, referred.contains(&T::Lever)),
        ];
        for (ending, note, group) in &groups {
            let mut stats_rows = Vec::new();
            for (var, _) in shown.iter().filter(|s| s.1) {
                let values: Vec<(f64, f64)> =
                    group.iter().map(|(k, r)| (r.get(*var), c[*k])).collect();
                let s = summary(&values);
                if s[4] == Some(0.0) {
                    continue;
                }
                let mut row = vec![text(short_label(*var))];
                row.extend(s.iter().map(|v| number(*v)));
                stats_rows.push(row);
            }
            out.push(table(
                &format!("Residuals Statistics{ending}"),
                1,
                plain(&["", "Minimum", "Maximum", "Mean", "Std. Deviation", "N"]),
                stats_rows,
                caption.clone().map(|c| format!("{c}{note}")),
            ));
        }
        if let Some(cw) = &command.casewise {
            // RESID is shown standardized and DRESID studentized
            let plot = match cw.plot {
                T::Resid => T::Zresid,
                T::Dresid => T::Sdresid,
                other => other,
            };
            let mut columns = plain(&["Case Number"]);
            if let Some(id) = id {
                columns.extend(plain(&[id.as_str()]));
            }
            if command.select.is_some() {
                columns.extend(plain(&["Selected Status"]));
            }
            columns.extend(plain(&[short_label(plot)]));
            if cw.dependent {
                columns.extend(plain(&[dependent.as_str()]));
            }
            let listed: Vec<(String, TempVar, usize)> = cw
                .listed
                .iter()
                .flat_map(|&v| temp_columns(v, coefficients))
                .collect();
            columns.extend(listed.iter().map(|(l, _, _)| (String::new(), l.clone())));
            let mut table_rows = Vec::new();
            let casewise_cases: &[(usize, &CaseValues)] = if command.select.is_some() {
                &all_cases
            } else {
                &fitted
            };
            for &(k, row) in casewise_cases {
                let value = row.get(plot);
                if value.is_nan() || !(cw.all || value.abs() >= cw.limit) {
                    continue;
                }
                let mut cells = vec![Cell::Number(number_of(k) as f64)];
                if id.is_some() {
                    cells.push(id_cell(k));
                }
                if command.select.is_some() {
                    cells.push(text(if selected[k] { "S" } else { "U" }));
                }
                cells.push(number(Some(value)));
                if cw.dependent {
                    cells.push(number(Some(row.pred + row.resid)));
                }
                cells.extend(
                    listed
                        .iter()
                        .map(|(_, v, at)| number(Some(temp_value(row, *v, *at)))),
                );
                table_rows.push(cells);
            }
            let caption = if cw.all {
                caption.clone()
            } else {
                Some(format!(
                    "Cases whose {} is at least {} in absolute value. Dependent variable: {dependent}.",
                    short_label(plot),
                    cw.limit
                ))
            };
            out.push(table(
                "Casewise Diagnostics",
                1,
                columns,
                table_rows,
                caption,
            ));
        }
        if let Some(r) = command
            .residuals
            .as_ref()
            .filter(|r| !r.outliers.is_empty())
        {
            for (ending, _, group) in &groups {
                let mut columns = plain(&["", "", "Case Number"]);
                if let Some(id) = id {
                    columns.extend(plain(&[id.as_str()]));
                }
                columns.extend(plain(&["Statistic"]));
                let mut table_rows = Vec::new();
                for &var in &r.outliers {
                    let mut ranked: Vec<(usize, f64)> = group
                        .iter()
                        .map(|(k, row)| (*k, row.get(var)))
                        .filter(|(_, v)| !v.is_nan())
                        .collect();
                    ranked.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()).then(a.0.cmp(&b.0)));
                    for (rank, (k, value)) in ranked.into_iter().take(10).enumerate() {
                        let mut cells = vec![
                            if rank == 0 {
                                text(short_label(var))
                            } else {
                                Cell::Empty
                            },
                            Cell::Number((rank + 1) as f64),
                            Cell::Number(number_of(k) as f64),
                        ];
                        if id.is_some() {
                            cells.push(id_cell(k));
                        }
                        cells.push(number(Some(value)));
                        table_rows.push(cells);
                    }
                }
                out.push(table(
                    &format!("Outlier Statistics{ending}"),
                    2,
                    columns,
                    table_rows,
                    caption.clone(),
                ));
            }
        }
        Ok(out)
    }

    /// SAVE: adds the temporary variables of each dependent's final equation.
    fn save_regression(&mut self, command: &Regression, per_case: &[PerCase]) -> Result<(), Error> {
        let level = command.criteria.cin;
        self.all_or_nothing(|engine| {
            let data = engine.active_mut()?;
            let cases = data.case_count();
            for equation in per_case {
                let coefficients = &equation.coefficients;
                // DFBETA numbers the coefficients from 0, the constant; without it from 1
                let first = usize::from(coefficients.first().is_none_or(|c| c != "Intercept"));
                for (var, given) in &command.save {
                    let (_, root, label) = *label_of(*var);
                    let parts: Vec<(String, String, usize)> = match var {
                        TempVar::Dfbeta | TempVar::Sdbeta => coefficients
                            .iter()
                            .enumerate()
                            .map(|(i, name)| (format!("{}", i + first), format!("{label} {name}"), i))
                            .collect(),
                        TempVar::Mcin | TempVar::Icin => {
                            let (kind, letters) = if *var == TempVar::Mcin {
                                ("Mean", "MCI")
                            } else {
                                ("Individual", "ICI")
                            };
                            let dependent = &equation.dependent;
                            ["Lower", "Upper"]
                                .iter()
                                .enumerate()
                                .map(|(at, bound)| {
                                    (
                                        format!("{}{letters}", &bound[..1]),
                                        format!(
                                            "{level}% {kind} Confidence Interval {bound} Bound for {dependent}"
                                        ),
                                        at,
                                    )
                                })
                                .collect()
                        }
                        _ => vec![(String::new(), label.to_string(), 0)],
                    };
                    let names: Vec<String> = match (given, var) {
                        (Some(name), TempVar::Dfbeta | TempVar::Sdbeta) => parts
                            .iter()
                            .map(|(suffix, _, _)| format!("{name}{suffix}"))
                            .collect(),
                        (Some(name), _) => vec![name.clone()],
                        (None, _) => {
                            let make = |n: usize| -> Vec<String> {
                                parts
                                    .iter()
                                    .map(|(part, _, _)| match var {
                                        TempVar::Mcin | TempVar::Icin => format!("{part}_{n}"),
                                        _ => format!("{root}{part}_{n}"),
                                    })
                                    .collect()
                            };
                            let mut n = 1;
                            while make(n).iter().any(|name| data.variable_index(name).is_some()) {
                                n += 1;
                            }
                            make(n)
                        }
                    };
                    for (name, (_, label, at)) in names.iter().zip(&parts) {
                        if data.variable_index(name).is_some() {
                            return Err(Error(format!(
                                "REGRESSION /SAVE: variable {name} already exists"
                            )));
                        }
                        let values: Vec<Option<f64>> = (0..cases)
                            .map(|k| {
                                equation.rows[k]
                                    .as_ref()
                                    .map(|row| temp_value(row, *var, *at))
                                    .filter(|v| v.is_finite())
                            })
                            .collect();
                        data.set_numeric_values(name, values)?;
                        data.set_variable_label(name, Some(label))?;
                        data.set_format(name, "F11.5")?;
                        data.set_measure(name, Measure::Scale)?;
                    }
                }
            }
            Ok(())
        })
    }
}

/// The Descriptive Statistics and Correlations tables of DESCRIPTIVES: `own` holds the moments
/// of each variable on its own cases, `used` the matrix of the analysis.
fn descriptive_tables(
    names: &[String],
    own: &Moments,
    used: &Moments,
    d: RegressionDescriptives,
) -> Vec<Table> {
    let mut out = Vec::new();
    if d.mean || d.stddev || d.variance {
        let mut columns = plain(&[""]);
        let picked: Vec<&str> = [
            ("Mean", d.mean),
            ("Std. Deviation", d.stddev),
            ("Variance", d.variance),
        ]
        .iter()
        .filter(|c| c.1)
        .map(|c| c.0)
        .collect();
        columns.extend(plain(&picked));
        columns.extend(plain(&["N"]));
        let rows = names
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let mut row = vec![Cell::Text(name.clone())];
                if d.mean {
                    row.push(number(Some(own.mean[i])));
                }
                if d.stddev {
                    row.push(number(Some(own.cov[i][i].sqrt())));
                }
                if d.variance {
                    row.push(number(Some(own.cov[i][i])));
                }
                row.push(number(Some(own.c[i][i])));
                row
            })
            .collect();
        out.push(table("Descriptive Statistics", 1, columns, rows, None));
    }
    let bad = used.corr.iter().flatten().any(|r| !r.is_finite());
    let lines: Vec<&str> = [
        ("Pearson Correlation", d.corr || (d.badcorr && bad)),
        ("Sig. (1-tailed)", d.sig),
        ("Sum of Squares and Cross-products", d.xprod),
        ("Covariance", d.cov),
        ("N", d.n),
    ]
    .iter()
    .filter(|l| l.1)
    .map(|l| l.0)
    .collect();
    if !lines.is_empty() {
        let mut columns = plain(&["", ""]);
        columns.extend(names.iter().map(|n| (String::new(), n.clone())));
        let mut rows = Vec::new();
        for (i, name) in names.iter().enumerate() {
            for (l, line) in lines.iter().enumerate() {
                let mut row = vec![
                    if l == 0 {
                        Cell::Text(name.clone())
                    } else {
                        Cell::Empty
                    },
                    text(*line),
                ];
                for j in 0..names.len() {
                    let (r, n) = (used.corr[i][j], used.c[i][j]);
                    row.push(match *line {
                        "Pearson Correlation" => number(Some(r)),
                        "Sig. (1-tailed)" if i != j => {
                            let t = r * ((n - 2.0) / (1.0 - r * r)).sqrt();
                            number(Some(t_p(t, n - 2.0) / 2.0))
                        }
                        "Sig. (1-tailed)" => Cell::Empty,
                        "Sum of Squares and Cross-products" => {
                            number(Some(used.cov[i][j] * (n - 1.0)))
                        }
                        "Covariance" => number(Some(used.cov[i][j])),
                        _ => number(Some(n)),
                    });
                }
                rows.push(row);
            }
        }
        out.push(table("Correlations", 2, columns, rows, None));
    }
    out
}
