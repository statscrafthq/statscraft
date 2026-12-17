//! CORRELATIONS: Pearson correlations with their significance, case counts and optionally
//! cross-products, covariances and descriptive statistics.
//!
//! Rules from the Command Syntax Reference (CORRELATIONS) and the Algorithms manual
//! (CORRELATIONS):
//! - A list alone gives a square matrix; WITH a rectangular one, left variables in rows.
//! - PAIRWISE (default) computes each coefficient from the cases valid on both variables;
//!   LISTWISE uses the cases valid on every variable of every list and shows N once, in a
//!   caption. INCLUDE makes user-missing values valid.
//! - The Descriptive Statistics table treats missing values variable by variable whatever
//!   /MISSING says (the Command Syntax Reference; the Algorithms manual applies LISTWISE).
//! - The significance comes from t = r sqrt((W - 2) / (1 - r^2)) with W - 2 df; ONETAIL halves
//!   it. A coefficient that cannot be computed is empty.
//! - NOSIG marks coefficients significant at 0.05 with * and at 0.01 with **; a marked
//!   coefficient is shown as text with three decimals.
//! - PRINT=NOMATRIX with /CI leaves the matrix out: each different pair is listed once with its
//!   statistics and interval in a Confidence Intervals table. Without /CI it is FULL.

use crate::descriptives::{case_weights, number};
use crate::dist::{correlation_limit, normal_quantile, t_p};
use crate::matrix::{Matrix, Product};
use crate::matrix_file::MatrixRows;
use crate::matrix_functions::unit_scale;
use crate::means::is_valid;
use crate::{Cell, Engine, Error, Table};
use statscraft_data::{Values, Variable};
use statscraft_syntax::{Correlations, CorrelationsLayout};

/// The interval of a correlation from Fisher's transformation of the Algorithms manual: with
/// zeta = atanh(r) and its standard error `se`, zeta - bias -/+ z se transformed back by tanh;
/// the one-tailed bound limits the side away from zero by the sign of r (-1 or 1 on the other).
pub(crate) fn fisher_interval(
    r: f64,
    se: f64,
    bias: f64,
    level: f64,
    one_tailed: bool,
) -> Option<(f64, f64)> {
    if !r.is_finite() || r.abs() >= 1.0 || !se.is_finite() {
        return None;
    }
    let zeta = r.atanh() - bias;
    let alpha = 1.0 - level / 100.0;
    if one_tailed {
        let z = normal_quantile(1.0 - alpha);
        Some(if r <= 0.0 {
            (-1.0, (zeta + z * se).tanh())
        } else {
            ((zeta - z * se).tanh(), 1.0)
        })
    } else {
        let z = normal_quantile(1.0 - alpha / 2.0);
        Some(((zeta - z * se).tanh(), (zeta + z * se).tanh()))
    }
}

/// Equal tails, using P(R >= r | rho) = P(R <= -r | -rho) to evaluate small tails directly.
fn exact_interval(r: f64, w: f64, level: f64, one_tailed: bool) -> Option<(f64, f64)> {
    if !r.is_finite() || r.abs() >= 1.0 || !w.is_finite() || w < 3.0 {
        return None;
    }
    let alpha = (100.0 - level) / 100.0;
    if one_tailed {
        let upper = if level < 50.0 {
            -correlation_limit(r.abs(), w, level / 100.0)
        } else {
            correlation_limit(-r.abs(), w, alpha)
        };
        Some(if r <= 0.0 {
            (-1.0, upper)
        } else {
            (-upper, 1.0)
        })
    } else {
        let upper = correlation_limit(r, w, alpha / 2.0);
        let lower = if r == 0.0 {
            -upper
        } else {
            -correlation_limit(-r, w, alpha / 2.0)
        };
        Some((lower, upper))
    }
}

/// Sums of one pair of variables over their common cases.
pub(crate) struct Pair {
    w: f64,
    // Keep the binary exponent separate until the requested statistic is known.
    cross: (f64, i32),
    pub r: f64,
}

pub(crate) fn pair(x: &[(f64, f64, f64)]) -> Pair {
    let w: f64 = x.iter().map(|p| p.2).sum();
    let mx = x.iter().map(|p| p.0 * p.2).sum::<f64>() / w;
    let my = x.iter().map(|p| p.1 * p.2).sum::<f64>() / w;
    let (mut cxx, mut cyy, mut cxy) = (0.0, 0.0, 0.0);
    for &(a, b, weight) in x {
        cxx += weight * (a - mx) * (a - mx);
        cyy += weight * (b - my) * (b - my);
        cxy += weight * (a - mx) * (b - my);
    }
    Pair {
        w,
        cross: (cxy, 0),
        r: cxy / (cxx * cyy).sqrt(),
    }
}

fn weight_total(weights: impl Iterator<Item = f64>) -> Product {
    weights.fold(Product::default(), |sum, w| sum.plus(Product::new(w)))
}

// For subnormals the exponent of the smallest normal still brings the
// mantissa into a range where products are safe.
fn exponent(value: f64) -> i32 {
    ((value.abs().to_bits() >> 52) as i32).max(1) - 1023
}

fn scale(mut value: f64, mut shift: i32) -> f64 {
    while shift != 0 {
        let step = shift.clamp(-1022, 1023);
        value *= f64::from_bits(((step + 1023) as u64) << 52);
        shift -= step;
    }
    value
}

/// Keep the numerator W Sxy - Sx Sy intact until after centering. Rounding
/// either mean first can change the sign used for a one-tailed interval.
fn pearson(rows: &[(f64, f64, f64)]) -> Pair {
    let total = weight_total(rows.iter().map(|p| p.2));
    let constant = Pair {
        w: total.0,
        cross: (0.0, 0),
        r: f64::NAN,
    };
    let Some(&(x0, y0, max_w)) = rows.iter().max_by(|a, b| a.2.total_cmp(&b.2)) else {
        return constant;
    };
    let (mx, my, min_w) = rows
        .iter()
        .fold((0.0_f64, 0.0_f64, max_w), |(mx, my, mw), &(a, b, w)| {
            (mx.max(a.abs()), my.max(b.abs()), mw.min(w))
        });
    let ew = exponent(max_w) / 2;
    let sw = scale(1.0, -2 * ew);
    let w = total.times(Product::new(sw));
    let (sx, sy) = (unit_scale(mx), unit_scale(my));
    let wide = !(min_w * sw).is_normal();
    let cross_exp = if wide {
        // Split each weight's exponent between the two offsets before
        // normalizing. A tiny weight can accompany the largest deviation.
        let mut ex = None;
        let mut ey = None;
        for &(a, b, weight) in rows {
            let k = exponent(weight) / 2;
            if a != x0 {
                ex = ex.max(Some(exponent(a.abs().max(x0.abs())) + k));
            }
            if b != y0 {
                ey = ey.max(Some(exponent(b.abs().max(y0.abs())) + k));
            }
        }
        let (Some(ex), Some(ey)) = (ex, ey) else {
            return constant;
        };
        (ex, ey)
    } else {
        (ew - exponent(sx), ew - exponent(sy))
    };
    let [mut x, mut y, mut xx, mut xy, mut yy] = [Product::default(); 5];
    for &(a, b, weight) in rows {
        let (a, b, first, second) = if wide {
            let k = exponent(weight) / 2;
            let offset = |v, origin, e| {
                if v == origin {
                    Product::default()
                } else {
                    Product::new(scale(v, k - e)).minus(Product::new(scale(origin, k - e)))
                }
            };
            (
                offset(a, x0, cross_exp.0),
                offset(b, y0, cross_exp.1),
                Product::new(scale(weight, -k - ew)),
                Product::new(scale(weight, -2 * k)),
            )
        } else {
            let weight = Product::new(weight * sw);
            (
                Product::new(a * sx).minus(Product::new(x0 * sx)),
                Product::new(b * sy).minus(Product::new(y0 * sy)),
                weight,
                weight,
            )
        };
        x = x.plus(a.times(first));
        y = y.plus(b.times(first));
        xx = xx.plus(a.times(a).times(second));
        xy = xy.plus(a.times(b).times(second));
        yy = yy.plus(b.times(b).times(second));
    }
    let xx = w.times(xx).minus(x.times(x));
    let xy = w.times(xy).minus(x.times(y));
    let yy = w.times(yy).minus(y.times(y));
    // Correct the rounded square root before division to distinguish a
    // perfect correlation from the next representable coefficient.
    let sqrt = |square: Product| {
        let root = Product::new(square.0.sqrt());
        root.plus(square.minus(root.times(root)).quotient(root.plus(root)))
    };
    let norm = sqrt(xx).times(sqrt(yy));
    Pair {
        w: total.0,
        cross: (xy.quotient(w).0, cross_exp.0 + cross_exp.1),
        r: xy.quotient(norm).0,
    }
}

impl Engine {
    pub(crate) fn correlations(&mut self, command: &Correlations) -> Result<Vec<Table>, Error> {
        let data = self.active()?;
        let shown = self.shown();
        let mut lists: Vec<(Vec<String>, Option<Vec<String>>)> = Vec::new();
        for (rows, columns) in &command.lists {
            let rows = self.expand(rows)?;
            let columns = columns.as_ref().map(|c| self.expand(c)).transpose()?;
            lists.push((rows, columns));
        }
        let mut named: Vec<String> = Vec::new();
        for (rows, columns) in &lists {
            for name in rows.iter().chain(columns.iter().flatten()) {
                if !named.contains(name) {
                    named.push(name.clone());
                }
            }
        }
        let variables: Vec<Variable> = named
            .iter()
            .map(|n| data.variable(n))
            .collect::<Result<_, _>>()?;
        if let Some(v) = variables.iter().find(|v| v.is_string()) {
            return Err(Error(format!(
                "CORRELATIONS needs numeric variables, but {} is a string variable",
                v.name()
            )));
        }
        let index = |name: &str| named.iter().position(|n| n == name).expect("named above");
        let weights = case_weights(data)?;
        let weight = |c: usize| weights.as_ref().map_or(1.0, |w| w[c]);
        let cases: Vec<usize> = (0..data.case_count())
            .filter(|&c| weight(c) > 0.0)
            .collect();
        let valid = |v: &Variable, c: usize| is_valid(v, c, command.include);
        let value = |v: &Variable, c: usize| match v.values() {
            Values::Numeric(values) => values.get(c).unwrap_or(f64::NAN),
            Values::String(_) => f64::NAN,
        };
        let listwise: Vec<usize> = cases
            .iter()
            .copied()
            .filter(|&c| variables.iter().all(|v| valid(v, c)))
            .collect();
        let listwise_n = weight_total(listwise.iter().map(|&c| weight(c))).0;
        // the values and validity of each variable once, and one buffer for the cases of a pair
        let columns_of: Vec<Vec<(f64, bool)>> = variables
            .iter()
            .map(|v| {
                (0..data.case_count())
                    .map(|c| (value(v, c), valid(v, c)))
                    .collect()
            })
            .collect();
        let buffer = std::cell::RefCell::new(Vec::<(f64, f64, f64)>::new());
        let compute = |a: usize, b: usize| {
            let (x, y) = (&columns_of[a], &columns_of[b]);
            let mut triples = buffer.borrow_mut();
            triples.clear();
            if command.listwise {
                triples.extend(listwise.iter().map(|&c| (x[c].0, y[c].0, weight(c))));
            } else {
                triples.extend(
                    cases
                        .iter()
                        .filter(|&&c| x[c].1 && y[c].1)
                        .map(|&c| (x[c].0, y[c].0, weight(c))),
                );
            }
            pearson(&triples)
        };
        let mut out = Vec::new();
        if command.descriptives {
            let rows = variables
                .iter()
                .map(|v| {
                    let pairs: Vec<(f64, f64)> = cases
                        .iter()
                        .filter(|&&c| valid(v, c))
                        .map(|&c| (value(v, c), weight(c)))
                        .collect();
                    let s = crate::descriptives::summarize(&pairs);
                    vec![
                        Cell::Text(shown.variable(v)),
                        number(s.mean),
                        number(s.sd),
                        Cell::Number(weight_total(pairs.iter().map(|p| p.1)).0),
                    ]
                })
                .collect();
            out.push(Table {
                title: "Descriptive Statistics".into(),
                row_headers: 1,
                columns: ["", "Mean", "Std. Deviation", "N"].map(String::from).into(),
                column_groups: vec![Vec::new(); 4],
                rows,
                ..Table::default()
            });
        }
        let tail = if command.one_tailed {
            "Sig. (1-tailed)"
        } else {
            "Sig. (2-tailed)"
        };
        // what pooling over imputations needs: Fisher's z of each pair once, its variance
        let (ci_lower, ci_upper) = match &command.ci {
            Some(ci) => {
                let side = if command.one_tailed {
                    "1-tailed"
                } else {
                    "2-tailed"
                };
                (
                    format!("{}% CI Lower ({side})", ci.level),
                    format!("{}% CI Upper ({side})", ci.level),
                )
            }
            None => (String::new(), String::new()),
        };
        let mut stat_names: Vec<&str> = vec!["Pearson Correlation", tail];
        if command.xprod {
            stat_names.push("Sum of Squares and Cross-products");
            stat_names.push("Covariance");
        }
        if !command.listwise {
            stat_names.push("N");
        }
        if command.ci.is_some() {
            stat_names.push(ci_lower.as_str());
            stat_names.push(ci_upper.as_str());
        }
        let nomatrix = command.layout == CorrelationsLayout::NoMatrix && command.ci.is_some();
        let mut pool = Vec::new();
        // pairs are listed only when the results are being pooled over imputations
        let pooling = self.pool_items.is_some();
        let mut pooled: std::collections::HashSet<(usize, usize)> =
            std::collections::HashSet::new();
        let mut exact = std::collections::HashMap::new();
        for (rows, columns) in &lists {
            let square = columns.is_none();
            let columns = columns.as_ref().unwrap_or(rows);
            let mut table_rows = Vec::new();
            // NOMATRIX with /CI: one row per different pair, its two variables leading
            let mut pair_rows = Vec::new();
            let mut flagged = false;
            for (i, row_name) in rows.iter().enumerate() {
                let a = index(row_name);
                let mut statistics: Vec<(&str, Vec<Cell>)> =
                    stat_names.iter().map(|&name| (name, Vec::new())).collect();
                for (j, column_name) in columns.iter().enumerate() {
                    let b = index(column_name);
                    let hidden = square
                        && match command.layout {
                            CorrelationsLayout::Full => false,
                            CorrelationsLayout::Lower => j > i,
                            CorrelationsLayout::LowerNoDiagonal => j >= i,
                            // a square list names each pair twice: the pair above the diagonal
                            CorrelationsLayout::NoMatrix => nomatrix && j <= i,
                        };
                    let p = compute(a, b);
                    let same = a == b;
                    if pooling && !same && pooled.insert((a.min(b), a.max(b))) {
                        pool.push(crate::pooling::PoolItem::Estimate {
                            title: "Pooled Correlations".into(),
                            heads: vec![String::new(); 2],
                            label: vec![
                                Cell::Text(shown.named(data, row_name)),
                                Cell::Text(shown.named(data, column_name)),
                            ],
                            kind: crate::pooling::Kind::Correlation,
                            q: p.r.atanh(),
                            u: if p.w > 3.0 {
                                1.0 / (p.w - 3.0)
                            } else {
                                f64::NAN
                            },
                        });
                    }
                    let r = if same && p.w > 0.0 && p.cross.0 > 0.0 {
                        1.0
                    } else {
                        p.r
                    };
                    let t = r * ((p.w - 2.0) / (1.0 - r * r).max(0.0)).sqrt();
                    let mut sig = t_p(t, p.w - 2.0);
                    if command.one_tailed {
                        sig /= 2.0;
                    }
                    // the test has W - 2 degrees of freedom: none to test at W = 2 or less
                    let sig = (!same && r.is_finite() && p.w > 2.0).then_some(sig);
                    let r_cell = match sig {
                        Some(s) if command.flag && s < 0.05 => {
                            flagged = true;
                            let stars = if s < 0.01 { "**" } else { "*" };
                            Cell::Text(format!("{r:.3}{stars}"))
                        }
                        _ => number(Some(r)),
                    };
                    let mut values = vec![r_cell, number(sig)];
                    if command.xprod {
                        let (cross, e) = p.cross;
                        values.push(number(Some(scale(cross, e))));
                        values.push(number((p.w > 1.0).then(|| {
                            let df = p.w - 1.0;
                            let shift = exponent(df);
                            scale(cross / scale(df, -shift), e - shift)
                        })));
                    }
                    if !command.listwise {
                        values.push(Cell::Number(p.w));
                    }
                    if let Some(ci) = &command.ci {
                        let interval = if same || hidden {
                            None
                        } else if ci.exact {
                            *exact.entry((a.min(b), a.max(b))).or_insert_with(|| {
                                exact_interval(r, p.w, ci.level, command.one_tailed)
                            })
                        } else if p.w > 3.0 {
                            let bias = if ci.bias {
                                r / (2.0 * (p.w - 1.0))
                            } else {
                                0.0
                            };
                            fisher_interval(
                                r,
                                (1.0 / (p.w - 3.0)).sqrt(),
                                bias,
                                ci.level,
                                command.one_tailed,
                            )
                        } else {
                            None
                        };
                        values.push(number(interval.map(|i| i.0)));
                        values.push(number(interval.map(|i| i.1)));
                    }
                    if nomatrix {
                        if !hidden && !same {
                            let mut row = vec![
                                Cell::Text(shown.named(data, row_name)),
                                Cell::Text(shown.named(data, column_name)),
                            ];
                            row.extend(values);
                            pair_rows.push(row);
                        }
                        continue;
                    }
                    for ((_, cells), value) in statistics.iter_mut().zip(values) {
                        cells.push(if hidden { Cell::Empty } else { value });
                    }
                }
                for (k, (name, cells)) in statistics.into_iter().enumerate() {
                    let mut row = vec![
                        if k == 0 {
                            Cell::Text(shown.named(data, row_name))
                        } else {
                            Cell::Empty
                        },
                        Cell::Text(name.to_string()),
                    ];
                    row.extend(cells);
                    table_rows.push(row);
                }
            }
            let mut captions = Vec::new();
            if flagged {
                let side = if command.one_tailed {
                    "1-tailed"
                } else {
                    "2-tailed"
                };
                captions.push(format!(
                    "* significant at the 0.05 level, ** at the 0.01 level ({side})."
                ));
            }
            if command.listwise {
                captions.push(format!("Listwise N = {listwise_n}."));
            }
            let mut header = vec![String::new(), String::new()];
            let (title, body) = if nomatrix {
                header.extend(stat_names.iter().map(|name| name.to_string()));
                ("Confidence Intervals", pair_rows)
            } else {
                header.extend(columns.iter().map(|n| shown.named(data, n)));
                ("Correlations", table_rows)
            };
            out.push(Table {
                title: title.into(),
                row_headers: 2,
                column_groups: vec![Vec::new(); header.len()],
                columns: header,
                rows: body,
                caption: (!captions.is_empty()).then(|| captions.join(" ")),
                ..Table::default()
            });
        }
        let mut matrix_file = None;
        // MATRIX=OUT: the last list without WITH; the means and standard deviations come from
        // the cases of the matrix (listwise) or of each variable alone (pairwise)
        if command.matrix.output.is_some()
            && let Some((names, _)) = lists.iter().rev().find(|(_, c)| c.is_none())
        {
            let cols: Vec<usize> = names.iter().map(|n| index(n)).collect();
            let labels = cols
                .iter()
                .map(|&i| variables[i].label().map(str::to_string))
                .collect();
            let mut file = MatrixRows::new(names.clone(), labels);
            let mut means = Vec::new();
            let mut sds = Vec::new();
            for &i in &cols {
                let v = &variables[i];
                let used: &[usize] = if command.listwise { &listwise } else { &cases };
                let pairs: Vec<(f64, f64)> = used
                    .iter()
                    .filter(|&&c| valid(v, c))
                    .map(|&c| (value(v, c), weight(c)))
                    .collect();
                let s = crate::descriptives::summarize(&pairs);
                means.push(s.mean.unwrap_or(f64::NAN));
                sds.push(s.sd.unwrap_or(f64::NAN));
            }
            file.push("MEAN", "", means);
            file.push("STDDEV", "", sds);
            let pairs: Vec<Vec<_>> = cols
                .iter()
                .map(|&a| cols.iter().map(|&b| compute(a, b)).collect())
                .collect();
            if command.listwise {
                file.push("N", "", vec![listwise_n; cols.len()]);
            } else {
                let counts: Matrix = pairs
                    .iter()
                    .map(|row| row.iter().map(|p| p.w).collect())
                    .collect();
                file.counts(&counts);
            }
            let corr: Matrix = pairs
                .iter()
                .enumerate()
                .map(|(i, row)| {
                    row.iter()
                        .enumerate()
                        .map(|(j, p)| if i == j && p.w > 0.0 { 1.0 } else { p.r })
                        .collect()
                })
                .collect();
            file.matrix("CORR", &corr);
            matrix_file = Some(self.matrix_part("CORRELATIONS", &file)?);
        }
        if let Some(items) = self.pool_items.as_mut() {
            items.extend(pool);
        }
        if let Some(part) = matrix_file {
            self.matrix_parts.1.push(part);
        } else if command.matrix.output.is_some() {
            // the manual: a rectangular matrix (a list with WITH) is never written
            self.warn(
                "CORRELATIONS /MATRIX=OUT: every variable list uses WITH, and a matrix of a list \
                 with WITH cannot be written, so nothing is written; add a list without WITH",
            );
        }
        Ok(out)
    }
}
