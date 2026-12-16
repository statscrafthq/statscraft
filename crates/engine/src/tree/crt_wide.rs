//! Exact branch-and-bound search over the floating scores for wide nominal CRT predictors.

use super::{
    Costs,
    crt::{Growth, MAX_SUBSET_CATEGORIES, improves},
};
use statscraft_syntax::TreeImpurity;

/// A positive mantissa and its binary exponent. Keeping the exponent apart lets us
/// normalize a category's relative class weights even when their common scale is tiny.
#[derive(Clone, Copy, Default)]
struct BinaryWeight {
    mantissa: f64,
    exponent: i32,
}

impl BinaryWeight {
    fn new(x: f64) -> Self {
        let (x, shift) = if x < f64::MIN_POSITIVE {
            (x * (1_u64 << 52) as f64, 52)
        } else {
            (x, 0)
        };
        let bits = x.to_bits();
        let exponent = (bits >> 52) as i32 - 1023 - shift;
        let mantissa = f64::from_bits((bits & ((1_u64 << 52) - 1)) | (1023_u64 << 52));
        Self { mantissa, exponent }
    }

    fn ratio(numerator: f64, denominator: f64) -> Self {
        if numerator == 0.0 || denominator <= 0.0 || !denominator.is_finite() {
            return Self::default();
        }
        let a = Self::new(numerator);
        let b = Self::new(denominator);
        let mantissa = a.mantissa / b.mantissa;
        let exponent = a.exponent - b.exponent;
        if mantissa < 1.0 {
            Self {
                mantissa: 2.0 * mantissa,
                exponent: exponent - 1,
            }
        } else {
            Self { mantissa, exponent }
        }
    }

    fn at_exponent(self, exponent: i32) -> f64 {
        let shift = self.exponent - exponent;
        if shift >= -1022 {
            self.mantissa * 2.0_f64.powi(shift)
        } else {
            (self.mantissa * 2.0_f64.powi(shift + 1022)) * f64::MIN_POSITIVE
        }
    }
}

/// A sum of at most n remaining floats is a linear combination of its initial sum and
/// the addends, each with a multiplier in [round_low(n), round_high(n)]. Each normal
/// addition rounds within one adjacent factor of 1, and subnormal sums of floats are exact.
fn rounding(n: usize) -> (f64, f64) {
    (0..n).fold((1.0, 1.0), |(lo, hi), _| {
        (
            (lo * 1.0_f64.next_down()).next_down(),
            (hi * 1.0_f64.next_up()).next_up(),
        )
    })
}

fn add_up(a: f64, b: f64) -> f64 {
    if a == 0.0 || b == 0.0 {
        a + b
    } else {
        (a + b).next_up()
    }
}

fn add_down(a: f64, b: f64) -> f64 {
    if a == 0.0 || b == 0.0 {
        a + b
    } else {
        (a + b).next_down()
    }
}

fn scale_up(x: f64, (lo, hi): (f64, f64)) -> f64 {
    if x == 0.0 {
        0.0
    } else {
        (x * if x > 0.0 { hi } else { lo }).next_up()
    }
}

#[derive(Clone, Copy, Default)]
struct Side {
    mass: f64,
    size: f64,
}

impl Side {
    fn add(self, row: Self) -> Self {
        Self {
            mass: self.mass + row.mass,
            size: self.size + row.size,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Vertex {
    mass: f64,
    rest: f64,
    contrast: f64,
}

struct Bounds {
    // Separate envelopes for positive and negative contrast.
    axes: Vec<[Vec<Vertex>; 2]>,
    errors: (f64, f64),
    denominator_round: f64,
    mass_low: f64,
    mass_high: f64,
    size_high: f64,
    other_share: f64,
}

impl Bounds {
    fn new(rows: &[Side], terms: &[Vec<f64>], free: usize) -> Self {
        let errors = rounding(free);
        let axes = (0..terms[0].len())
            .map(|j| {
                [1.0, -1.0].map(|sign| {
                    let mut order: Vec<_> = (1..=free)
                        .filter(|&i| rows[i].mass > 0.0)
                        .map(|i| {
                            let z = scale_up(sign * terms[i][j], errors);
                            let slope = if z == 0.0 {
                                0.0
                            } else {
                                (z / rows[i].mass).next_up()
                            };
                            (rows[i].mass, slope)
                        })
                        .collect();
                    order.sort_by(|a, b| b.1.total_cmp(&a.1));
                    let mut vertices = vec![Vertex::default(); order.len() + 1];
                    for (i, &(mass, _)) in order.iter().enumerate().rev() {
                        vertices[i].rest = add_down(mass, vertices[i + 1].rest);
                    }
                    for (i, &(mass, slope)) in order.iter().enumerate() {
                        let step = if slope == 0.0 {
                            0.0
                        } else {
                            (mass * slope).next_up()
                        };
                        vertices[i + 1].mass = add_down(vertices[i].mass, mass);
                        vertices[i + 1].contrast = add_up(vertices[i].contrast, step);
                    }
                    vertices
                })
            })
            .collect();
        let remaining = &rows[1..free + 1];
        Self {
            axes,
            errors,
            // The product of the square roots incurs three more normal roundings.
            // One of the completed children contains a row of normalized mass 1.
            denominator_round: rounding(free + 3).0,
            mass_low: remaining.iter().fold(0.0, |s, r| add_down(s, r.mass)),
            mass_high: remaining.iter().fold(0.0, |s, r| add_up(s, r.mass)),
            size_high: remaining.iter().fold(0.0, |s, r| add_up(s, r.size)),
            other_share: (errors.0 / add_up(errors.0, errors.1)).next_down(),
        }
    }

    /// The best signed contrast at a fixed mass lies on the fractional envelope obtained
    /// by taking the highest slopes first. Along an edge the positive-part squared contrast
    /// over S*(T-S) is convex, since 1/(S*(T-S)) = (1/S + 1/(T-S))/T. The endpoints
    /// therefore bound all integral assignments. At the edge crossing the smaller-side
    /// limit, use convexity of the squared contrast over S and the guaranteed mass of the
    /// other side. The two envelopes widen the signed sums for all remaining roundings.
    fn projected(&self, vertices: &[Vertex], start: f64, side: Side, other: Side) -> f64 {
        let cap = ((1.0 - self.other_share).next_up()
            * add_up(add_up(side.mass, other.mass), self.mass_high))
        .next_up();
        let other_floor = (self.other_share
            * add_down(add_down(side.mass, other.mass), self.mass_low))
        .next_down()
        .max(0.0);
        let start = scale_up(start, self.errors);
        let mut best = 0.0_f64;
        let mut previous = 0.0_f64;
        for (i, v) in vertices.iter().enumerate() {
            let mass = add_down(side.mass, v.mass);
            let above = mass > cap;
            if above && i == 0 {
                break;
            }
            let z = add_up(start, v.contrast);
            let root_mass = mass.sqrt().next_down();
            let current = if z <= 0.0 || mass == 0.0 {
                0.0
            } else {
                (z / root_mass).next_up()
            };
            let other = if above {
                other_floor
            } else {
                add_down(other.mass, v.rest)
            };
            let numerator = if above {
                current.max(previous)
            } else {
                current
            };
            if numerator > 0.0 {
                if other <= 0.0 {
                    return f64::INFINITY;
                }
                best = best.max((numerator / other.sqrt().next_down()).next_up());
            }
            if above {
                break;
            }
            previous = current;
        }
        if best == 0.0 {
            0.0
        } else {
            (best / self.denominator_round).next_up()
        }
    }
}

struct Criterion<'a> {
    kind: TreeImpurity,
    costs: Option<&'a Costs>,
    cost_scale: f64,
    mass: f64,
}

impl Criterion<'_> {
    fn gain(&self, values: impl Iterator<Item = f64> + Clone) -> f64 {
        let metric = match self.kind {
            TreeImpurity::Gini => match self.costs {
                None => values.map(|x| x * x).sum(),
                Some(costs) => {
                    let mut sum = 0.0;
                    for (a, row) in values.clone().zip(costs.iter()) {
                        for (&cost, b) in row.iter().zip(values.clone()) {
                            sum += (-cost / self.cost_scale) * a * b;
                        }
                    }
                    sum
                }
            },
            TreeImpurity::Twoing => values.map(f64::abs).sum::<f64>().powi(2),
            TreeImpurity::OrderedTwoing => values.map(|x| x * x).reduce(f64::max).unwrap_or(0.0),
        };
        (metric * self.mass) * self.cost_scale
    }

    fn upper(&self, bounds: &[[f64; 2]]) -> f64 {
        if bounds.iter().flatten().any(|b| !b.is_finite()) {
            return f64::INFINITY;
        }
        if let Some(costs) = self.costs {
            let mut metric = 0.0;
            for (&[a, b], row) in bounds.iter().zip(costs.iter()) {
                for (&cost, &[c, d]) in row.iter().zip(bounds) {
                    let cost = cost / self.cost_scale;
                    // Upper corners of (-cost*x)*y on [-b,a] by [-d,c].
                    metric += (cost * b * c).max(cost * a * d);
                }
            }
            (metric * self.mass) * self.cost_scale
        } else {
            self.gain(bounds.iter().map(|b| b[0].max(b[1])))
        }
    }
}

struct Search<'a> {
    rows: Vec<Side>,
    terms: Vec<Vec<f64>>,
    bounds: Vec<Bounds>,
    left: Vec<Vec<f64>>,
    right: Vec<Vec<f64>>,
    upper: Vec<[f64; 2]>,
    criterion: Criterion<'a>,
    constant_gain: Option<f64>,
    min_child: f64,
    best: Option<(u32, f64)>,
}

impl Search<'_> {
    fn walk(&mut self, free: usize, left: Side, right: Side, mask: u32) {
        if self.constant_gain.is_some() && self.best.is_some() {
            return;
        }
        if free == 0 {
            if left.size < self.min_child || right.size < self.min_child {
                return;
            }
            let gain = if let Some(gain) = self.constant_gain {
                gain
            } else if left.mass > 0.0 && right.mass > 0.0 {
                let z = if left.mass <= right.mass {
                    &self.left[0]
                } else {
                    &self.right[0]
                };
                let denominator = left.mass.sqrt() * right.mass.sqrt();
                self.criterion.gain(z.iter().map(|z| z / denominator))
            } else {
                0.0
            };
            if self.best.is_none_or(|(_, b)| improves(b, gain)) {
                self.best = Some((mask, gain));
            }
            return;
        }
        let bound = &self.bounds[free - 1];
        let size_high = |s: Side| (add_up(s.size, bound.size_high) * bound.errors.1).next_up();
        if size_high(left) < self.min_child || size_high(right) < self.min_child {
            return;
        }
        if let Some((_, best)) = self.best {
            let threshold = best + 1e-12 * best.abs();
            let mut can_improve = false;
            for (side, other, sums) in [(left, right, &self.left), (right, left, &self.right)] {
                for (j, out) in self.upper.iter_mut().enumerate() {
                    let z = sums[free][j];
                    *out = [
                        bound.projected(&bound.axes[j][0], z, side, other),
                        bound.projected(&bound.axes[j][1], -z, side, other),
                    ];
                }
                let upper = self.criterion.upper(&self.upper);
                if upper.partial_cmp(&threshold).is_none_or(|o| o.is_gt()) {
                    can_improve = true;
                    break;
                }
            }
            if !can_improve {
                return;
            }
        }

        // Higher bits are decided first, with zero before one. Each child inherits a sum
        // from its own parent path, with no remove-and-readd updates between candidates.
        for j in 0..self.upper.len() {
            self.left[free - 1][j] = self.left[free][j];
            self.right[free - 1][j] = self.right[free][j] + self.terms[free][j];
        }
        self.walk(free - 1, left, right.add(self.rows[free]), mask);
        for j in 0..self.upper.len() {
            self.left[free - 1][j] = self.left[free][j] + self.terms[free][j];
            self.right[free - 1][j] = self.right[free][j];
        }
        self.walk(
            free - 1,
            left.add(self.rows[free]),
            right,
            mask | (1 << free),
        );
    }
}

pub(super) fn best(
    table: &[Vec<f64>],
    present: &[usize],
    root: &[f64],
    size: impl Fn(usize) -> f64,
    growth: &Growth<'_>,
) -> Option<(Vec<usize>, f64)> {
    debug_assert!(present.len() <= MAX_SUBSET_CATEGORIES);
    let kind = growth.impurity;
    let priors = growth.priors;
    let mut rows: Vec<_> = present
        .iter()
        .map(|&code| {
            let mass = table[code]
                .iter()
                .zip(root.iter().zip(priors))
                .map(|(&count, (&root, &prior))| {
                    if root > 0.0 {
                        (count / root) * prior
                    } else {
                        0.0
                    }
                })
                .sum();
            Side {
                mass,
                size: size(code),
            }
        })
        .collect();
    let node_size: f64 = rows.iter().map(|r| r.size).sum();
    // These are whole frequency counts. When their sum is exact, both children
    // cannot reach the minimum if the remaining size after either one is too small.
    if node_size < (1_u64 << f64::MANTISSA_DIGITS) as f64
        && node_size - growth.min_child < growth.min_child
    {
        return None;
    }
    let scale = rows.iter().map(|r| r.mass).fold(0.0_f64, f64::max);
    if scale == 0.0 {
        return None;
    }
    let mass: f64 = rows.iter().map(|r| r.mass).sum();
    let dim = priors.len() - usize::from(kind == TreeImpurity::OrderedTwoing);
    let factors: Vec<_> = priors
        .iter()
        .zip(root)
        .map(|(&p, &n)| BinaryWeight::ratio(p, n))
        .collect();
    let mut shares = Vec::with_capacity(rows.len());
    for (&code, row) in present.iter().zip(&mut rows) {
        row.mass /= scale;
        // Normalize the raw class profile before applying the fixed factors. Proportional
        // categories then use identical shares, including with unequal custom priors.
        let counts = &table[code];
        let largest = counts.iter().copied().fold(0.0_f64, f64::max);
        let relative: Vec<_> = counts
            .iter()
            .zip(&factors)
            .map(|(&count, &factor)| {
                let ratio = BinaryWeight::ratio(count, largest);
                BinaryWeight {
                    mantissa: ratio.mantissa * factor.mantissa,
                    exponent: ratio.exponent + factor.exponent,
                }
            })
            .collect();
        let Some(exponent) = relative
            .iter()
            .filter(|w| w.mantissa > 0.0)
            .map(|w| w.exponent)
            .max()
        else {
            shares.push(vec![0.0; dim]);
            continue;
        };
        let mut shares_of_row: Vec<_> = relative
            .iter()
            .map(|w| {
                if w.mantissa > 0.0 {
                    w.at_exponent(exponent)
                } else {
                    0.0
                }
            })
            .collect();
        let sum: f64 = shares_of_row.iter().sum();
        let mut prefix = 0.0;
        for x in &mut shares_of_row {
            *x /= sum;
            if kind == TreeImpurity::OrderedTwoing {
                prefix += *x;
                *x = prefix;
            }
        }
        shares_of_row.truncate(dim);
        shares.push(shares_of_row);
    }
    // Subtract a common reference before forming the parent average. Proportional rows
    // have a zero offset, avoiding a residual from multiplying back a rounded proportion.
    let reference = shares[rows.iter().position(|r| r.mass > 0.0)?].clone();
    let costs = growth.costs.as_ref().filter(|_| kind == TreeImpurity::Gini);
    let constant_gain =
        if kind == TreeImpurity::Gini && costs.is_none() && rows.iter().all(|r| r.mass == 1.0) {
            // For equally weighted, distinct pure categories the Gini loss in either child
            // is its mass minus the mass of one category. Every legal partition gains that
            // same category mass, so the first legal mask wins.
            let mut seen = vec![false; dim];
            let distinct = shares.iter().all(|p| {
                let Some(j) = p.iter().position(|&x| x == 1.0) else {
                    return false;
                };
                p.iter().filter(|&&x| x != 0.0).count() == 1
                    && !std::mem::replace(&mut seen[j], true)
            });
            distinct.then_some(mass / rows.len() as f64)
        } else {
            None
        };
    let mut center = vec![0.0; dim];
    for (row, share) in rows.iter().zip(&mut shares) {
        for j in 0..dim {
            share[j] -= reference[j];
            center[j] += row.mass * share[j];
        }
    }
    let normalized_mass: f64 = rows.iter().map(|r| r.mass).sum();
    for (row, share) in rows.iter().zip(&mut shares) {
        for j in 0..dim {
            share[j] = row.mass * (share[j] - center[j] / normalized_mass);
        }
    }
    let cost_scale = costs
        .map(|c| c.iter().flatten().copied().fold(0.0_f64, f64::max))
        .filter(|&c| c > 0.0)
        .unwrap_or(1.0);
    let free = rows.len() - 1;
    let bounds = (1..=free).map(|k| Bounds::new(&rows, &shares, k)).collect();
    let mut left = vec![vec![0.0; dim]; rows.len()];
    left[free].copy_from_slice(&shares[0]);
    let first = rows[0];
    let mut search = Search {
        rows,
        terms: shares,
        bounds,
        left,
        right: vec![vec![0.0; dim]; present.len()],
        upper: vec![[0.0; 2]; dim],
        criterion: Criterion {
            kind,
            costs,
            cost_scale,
            mass,
        },
        constant_gain,
        min_child: growth.min_child,
        best: None,
    };
    search.walk(free, first, Side::default(), 1);
    search.best.map(|(mask, gain)| {
        let left = present
            .iter()
            .enumerate()
            .filter_map(|(i, &code)| (mask >> i & 1 == 1).then_some(code))
            .collect();
        (left, gain)
    })
}
