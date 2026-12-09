//! ONEWAY: one-way analysis of variance, descriptives, Levene's test, the Welch and
//! Brown-Forsythe tests, contrasts and post hoc multiple comparisons.
//!
//! Rules from the Command Syntax Reference (ONEWAY) and the Algorithms manual (ONEWAY, and the
//! appendix Post Hoc Tests):
//! - Every value of the factor that has cases is a group, in ascending order; the dependents and
//!   the factor must be numeric. Weights are used as they are, so df = W - k.
//! - MISSING=ANALYSIS leaves out cases missing on the dependent or the factor of each analysis,
//!   LISTWISE cases missing on any variable named.
//! - Contrast coefficients go to the groups in ascending order; a list of the wrong length is
//!   not tested and coefficients that do not sum to 0 are tested with a warning.
//! - Pairwise post hoc tests compare every ordered pair of groups. LSD, Bonferroni, Sidak,
//!   Scheffe, Tukey, Hochberg's GT2 and Gabriel use the pooled variance; Games-Howell, Tamhane's
//!   T2, Dunnett's T3 and Dunnett's C the separate variances with Satterthwaite's df. GT2 and T3
//!   take the studentized maximum modulus of k(k-1)/2 values, Gabriel the same with the standard
//!   error s (1/sqrt(2 n_i) + 1/sqrt(2 n_j)), C a critical value averaged from the studentized
//!   ranges of k groups with n_i - 1 df (it has no significance).
//! - Dunnett's tests compare each group with the reference group (by default the last) using the
//!   pooled variance and the maximum of the correlated t statistics (two-sided, or one-sided for
//!   DUNNETTL and DUNNETTR, whose intervals are open on one side).
//! - Range tests (SNK, Tukey, Tukey's b, Duncan, Scheffe, GT2, Gabriel and the R-E-G-W F and Q
//!   tests) give homogeneous subsets: the means in ascending order are tested step down, from the
//!   whole range to smaller ones as long as the enclosing ranges were significant, and every
//!   range found not significant is a subset. They use the harmonic mean of the group sizes,
//!   except the R-E-G-W tests, which use the group sizes and the level 1 - (1 - alpha)^(r/k) for
//!   ranges of r < k - 1 means. A subset's significance is the smallest alpha at which its range
//!   would be significant; Tukey's b averages two critical values and has none.

use crate::descriptives::{case_weights, number};
use crate::dist::{
    dunnett_cdf, dunnett_quantile, f_p, f_quantile, hedges_j, maximum_modulus_cdf,
    maximum_modulus_quantile, noncentral_f_parameter, studentized_range_cdf,
    studentized_range_quantile, t_p, t_quantile,
};
use crate::examine::Distribution;
use crate::glm::levene_of;
use crate::matrix_file::{Materials, MatrixRows};
use crate::means::is_valid;
use crate::ttest::noncentral_limits;
use crate::{Cell, Engine, Error, Table};
use statscraft_data::{Dataset, Values, Variable};
use statscraft_syntax::{ContrastStandardizer, DunnettSide, Oneway, PercentileMethod, Posthoc};
use std::f64::consts::SQRT_2;

/// The statistics of one group.
#[derive(Clone, Copy)]
pub(crate) struct Group {
    pub(crate) w: f64,
    pub(crate) mean: f64,
    /// The corrected sum of squares.
    pub(crate) css: f64,
    pub(crate) variance: f64,
    pub(crate) min: f64,
    pub(crate) max: f64,
}

pub(crate) fn group(pairs: &[(f64, f64)]) -> Group {
    let w: f64 = pairs.iter().map(|(_, w)| w).sum();
    let mean = pairs.iter().map(|(x, w)| x * w).sum::<f64>() / w;
    let squares: f64 = pairs.iter().map(|(x, w)| w * (x - mean) * (x - mean)).sum();
    Group {
        w,
        mean,
        css: squares,
        // no sample variance for a weighted count of 1 or less (a negative one for less)
        variance: if w > 1.0 {
            squares / (w - 1.0)
        } else {
            f64::NAN
        },
        min: pairs.iter().map(|p| p.0).fold(f64::INFINITY, f64::min),
        max: pairs.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max),
    }
}

fn test_name(test: Posthoc) -> &'static str {
    match test {
        Posthoc::Lsd => "LSD",
        Posthoc::Bonferroni => "Bonferroni",
        Posthoc::Sidak => "Sidak",
        Posthoc::Tukey => "Tukey HSD",
        Posthoc::Scheffe => "Scheffe",
        Posthoc::GamesHowell => "Games-Howell",
        Posthoc::T2 => "Tamhane",
        Posthoc::Snk => "Student-Newman-Keuls",
        Posthoc::TukeyB => "Tukey B",
        Posthoc::Duncan => "Duncan",
        Posthoc::Waller(_) => "Waller-Duncan",
        Posthoc::Gt2 => "Hochberg",
        Posthoc::Gabriel => "Gabriel",
        Posthoc::Fregw => "Ryan-Einot-Gabriel-Welsch F",
        Posthoc::Qregw => "Ryan-Einot-Gabriel-Welsch Range",
        Posthoc::T3 => "Dunnett T3",
        Posthoc::C => "Dunnett C",
        Posthoc::Dunnett(_, DunnettSide::Both) => "Dunnett t (2-sided)",
        Posthoc::Dunnett(_, DunnettSide::Less) => "Dunnett t (<control)",
        Posthoc::Dunnett(_, DunnettSide::Greater) => "Dunnett t (>control)",
    }
}

/// Tests that give only homogeneous subsets.
fn range_only(test: Posthoc) -> bool {
    matches!(
        test,
        Posthoc::Snk
            | Posthoc::TukeyB
            | Posthoc::Duncan
            | Posthoc::Fregw
            | Posthoc::Qregw
            | Posthoc::Waller(_)
    )
}

/// Tests that give homogeneous subsets, alone or with pairwise comparisons.
fn range_test(test: Posthoc) -> bool {
    range_only(test)
        || matches!(
            test,
            Posthoc::Tukey | Posthoc::Scheffe | Posthoc::Gt2 | Posthoc::Gabriel
        )
}

/// A homogeneous subset: the first and last positions of its means in ascending order, and its
/// significance.
type Subset = (usize, usize, Option<f64>);

/// The homogeneous subsets of a range test over the groups sorted by mean, each as the
/// positions `first..=last` with its significance.
fn subsets(test: Posthoc, sorted: &[Group], within: f64, df: f64, alpha: f64) -> Vec<Subset> {
    let k = sorted.len();
    let kf = k as f64;
    let s = within.sqrt();
    let harmonic = kf / sorted.iter().map(|g| 1.0 / g.w).sum::<f64>();
    let pairs = kf * (kf - 1.0) / 2.0;
    // Tukey's b needs the studentized range quantile of each range size, the same for every
    // range of that size, so each is worked out once
    let quantiles: Vec<f64> = (0..=k)
        .map(|r| {
            if test == Posthoc::TukeyB && r >= 2 {
                studentized_range_quantile(alpha, r as f64, df)
            } else {
                f64::NAN
            }
        })
        .collect();
    // the Waller-Duncan critical difference, the same for every range: t_B s sqrt(2/n) with the
    // F ratio of the one-way analysis
    let waller = match test {
        // no spread within the groups: any difference of means is beyond doubt
        Posthoc::Waller(_) if within <= 0.0 => 0.0,
        Posthoc::Waller(ratio) => {
            let w: f64 = sorted.iter().map(|g| g.w).sum();
            let grand = sorted.iter().map(|g| g.w * g.mean).sum::<f64>() / w;
            let between: f64 = sorted.iter().map(|g| g.w * (g.mean - grand).powi(2)).sum();
            let f_ratio = between / (kf - 1.0) / within;
            crate::waller::waller_t(f64::from(ratio), f_ratio, kf - 1.0, df)
                * s
                * (2.0 / harmonic).sqrt()
        }
        _ => f64::NAN,
    };
    // the significance of the range of means i..=j, None for Tukey's b and Waller-Duncan, and
    // whether the range is significant
    let test_range = |i: usize, j: usize| -> (Option<f64>, bool) {
        let r = (j - i + 1) as f64;
        let range = sorted[j].mean - sorted[i].mean;
        let q = range * harmonic.sqrt() / s;
        // the R-E-G-W level 1 - (1 - alpha)^(r/k), solved for alpha
        let regw = |p: f64| {
            if r < kf - 1.0 {
                1.0 - (1.0 - p).powf(kf / r)
            } else {
                p
            }
        };
        let sig = match test {
            Posthoc::Snk => 1.0 - studentized_range_cdf(q, r, df),
            Posthoc::Tukey => 1.0 - studentized_range_cdf(q, kf, df),
            // the level 1 - (1 - alpha)^(r-1), solved for alpha
            Posthoc::Duncan => {
                let p = 1.0 - studentized_range_cdf(q, r, df);
                1.0 - (1.0 - p).powf(1.0 / (r - 1.0))
            }
            Posthoc::Scheffe => {
                let f = range * range * harmonic / (2.0 * (kf - 1.0) * within);
                f_p(f, kf - 1.0, df)
            }
            // Gabriel's s (1/sqrt(2 n) + 1/sqrt(2 n)) M with the harmonic n is GT2's
            Posthoc::Gt2 | Posthoc::Gabriel => 1.0 - maximum_modulus_cdf(q / SQRT_2, pairs, df),
            Posthoc::Qregw => {
                let mut largest: f64 = 0.0;
                for a in i..=j {
                    for b in a + 1..=j {
                        let n = sorted[a].w.min(sorted[b].w);
                        largest = largest.max((sorted[b].mean - sorted[a].mean) * n.sqrt() / s);
                    }
                }
                regw(1.0 - studentized_range_cdf(largest, r, df))
            }
            Posthoc::Fregw => {
                let part = &sorted[i..=j];
                let w: f64 = part.iter().map(|g| g.w).sum();
                // deviations about the range's own mean: sum n m^2 - (sum n m)^2 / w cancels
                // to noise when the means are far from zero
                let centre = part.iter().map(|g| g.w * g.mean).sum::<f64>() / w;
                let between: f64 = part.iter().map(|g| g.w * (g.mean - centre).powi(2)).sum();
                let f = between / ((r - 1.0) * within);
                regw(f_p(f, r - 1.0, df))
            }
            Posthoc::TukeyB => {
                let critical = (quantiles[j - i + 1] + quantiles[k]) / 2.0;
                return (None, q > critical);
            }
            // equal means are never told apart, even when the critical difference is 0
            Posthoc::Waller(_) => return (None, range > 0.0 && range >= waller),
            _ => unreachable!("not a range test"),
        };
        let sig = sig.clamp(0.0, 1.0);
        (Some(sig), sig < alpha)
    };
    // step down: a range inside one found not significant is not tested
    let mut alike = vec![vec![false; k]; k];
    let mut found = Vec::new();
    for r in (2..=k).rev() {
        for i in 0..=k - r {
            let j = i + r - 1;
            if (i > 0 && alike[i - 1][j]) || (j + 1 < k && alike[i][j + 1]) {
                alike[i][j] = true;
                continue;
            }
            let (sig, significant) = test_range(i, j);
            if !significant {
                alike[i][j] = true;
                found.push((i, j, sig));
            }
        }
    }
    // a mean that differs from all others is a subset of its own
    let alone = !matches!(test, Posthoc::TukeyB | Posthoc::Waller(_));
    for i in 0..k {
        if !found.iter().any(|&(a, b, _)| a <= i && i <= b) {
            found.push((i, i, alone.then_some(1.0)));
        }
    }
    found.sort_by_key(|&(a, b, _)| (a, b));
    found
}

/// Dunnett's comparisons of each group with the reference group `control`: the position of
/// the group with its mean difference, standard error, significance and interval.
fn dunnett(
    side: DunnettSide,
    groups: &[Group],
    control: usize,
    within: f64,
    df: f64,
    alpha: f64,
) -> Vec<(usize, [f64; 5])> {
    let c = &groups[control];
    let others: Vec<usize> = (0..groups.len()).filter(|&i| i != control).collect();
    let lambdas: Vec<f64> = others
        .iter()
        .map(|&i| (groups[i].w / (c.w + groups[i].w)).sqrt())
        .collect();
    let two_sided = side == DunnettSide::Both;
    let critical = dunnett_quantile(alpha, &lambdas, df, two_sided);
    others
        .iter()
        .map(|&i| {
            let diff = groups[i].mean - c.mean;
            let se = (within * (1.0 / groups[i].w + 1.0 / c.w)).sqrt();
            let t = diff / se;
            let half = critical * se;
            let (p, low, high) = match side {
                DunnettSide::Both => (
                    1.0 - dunnett_cdf(t.abs(), &lambdas, df, true),
                    diff - half,
                    diff + half,
                ),
                DunnettSide::Less => (
                    1.0 - dunnett_cdf(-t, &lambdas, df, false),
                    f64::NEG_INFINITY,
                    diff + half,
                ),
                DunnettSide::Greater => (
                    1.0 - dunnett_cdf(t, &lambdas, df, false),
                    diff - half,
                    f64::INFINITY,
                ),
            };
            (i, [diff, se, p.clamp(0.0, 1.0), low, high])
        })
        .collect()
}

fn ci_title(ci: f64) -> String {
    let percent = 100.0 * ci;
    if (percent - percent.round()).abs() < 1e-9 {
        format!("{percent:.0}% Confidence Interval")
    } else {
        format!("{}% Confidence Interval", (percent * 1e6).round() / 1e6)
    }
}

fn simple(title: String, columns: &[&str], rows: Vec<Vec<Cell>>) -> Table {
    Table {
        title,
        row_headers: columns.iter().take_while(|c| c.is_empty()).count(),
        column_groups: vec![Vec::new(); columns.len()],
        columns: columns.iter().map(|c| c.to_string()).collect(),
        rows,
        ..Table::default()
    }
}

/// `f` of every item, in order. Many items are shared among the machine's threads in chunks (a
/// pure function gives the same answer on any of them); few are not worth the threads.
pub(crate) fn parallel_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(16);
    parallel_map_with(threads, items, f)
}

/// `parallel_map` on at most `threads` threads.
fn parallel_map_with<T: Sync, R: Send>(
    threads: usize,
    items: &[T],
    f: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    if items.len() < 400 || threads < 2 {
        return items.iter().map(f).collect();
    }
    let chunk = items.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let handles: Vec<_> = items
            .chunks(chunk)
            .map(|part| scope.spawn(|| part.iter().map(&f).collect::<Vec<R>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| {
                h.join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    })
}

/// Mean difference, standard error, significance and interval of one pair by one test.
/// `ranges` holds, for Dunnett's C, the studentized ranges of k groups with n_a - 1 and n_b - 1
/// df exceeded with probability alpha. `critical` is the test's critical value, the same for
/// every pair (Tukey, GT2, Gabriel), worked out once since each is a costly root search.
#[allow(clippy::too_many_arguments)]
fn compare(
    test: Posthoc,
    a: &Group,
    b: &Group,
    k: f64,
    within: f64,
    df: f64,
    alpha: f64,
    ranges: (f64, f64),
    critical: f64,
) -> [f64; 5] {
    let diff = a.mean - b.mean;
    let pairs = k * (k - 1.0) / 2.0;
    let pooled = (within * (1.0 / a.w + 1.0 / b.w)).sqrt();
    let separate_parts = [a.variance / a.w, b.variance / b.w];
    let separate = (separate_parts[0] + separate_parts[1]).sqrt();
    let welch_df = (separate_parts[0] + separate_parts[1]).powi(2)
        / (separate_parts[0].powi(2) / (a.w - 1.0) + separate_parts[1].powi(2) / (b.w - 1.0));
    let (se, p, half) = match test {
        Posthoc::Lsd => {
            let p = t_p(diff / pooled, df);
            (pooled, p, t_quantile(alpha / 2.0, df) * pooled)
        }
        Posthoc::Bonferroni => {
            let p = (t_p(diff / pooled, df) * pairs).min(1.0);
            (pooled, p, t_quantile(alpha / (2.0 * pairs), df) * pooled)
        }
        Posthoc::Sidak => {
            let p = 1.0 - (1.0 - t_p(diff / pooled, df)).powf(pairs);
            let level = 1.0 - (1.0 - alpha).powf(1.0 / pairs);
            (pooled, p, t_quantile(level / 2.0, df) * pooled)
        }
        Posthoc::Scheffe => {
            let f = diff * diff / (pooled * pooled * (k - 1.0));
            let critical = ((k - 1.0) * f_quantile(alpha, k - 1.0, df)).sqrt();
            (pooled, f_p(f, k - 1.0, df), critical * pooled)
        }
        Posthoc::Tukey => {
            let q = diff.abs() / pooled * std::f64::consts::SQRT_2;
            let p = 1.0 - studentized_range_cdf(q, k, df);
            (pooled, p, critical / std::f64::consts::SQRT_2 * pooled)
        }
        Posthoc::GamesHowell => {
            let q = diff.abs() / separate * std::f64::consts::SQRT_2;
            let p = 1.0 - studentized_range_cdf(q, k, welch_df);
            let critical =
                studentized_range_quantile(alpha, k, welch_df) / std::f64::consts::SQRT_2;
            (separate, p, critical * separate)
        }
        Posthoc::T2 => {
            let p = 1.0 - (1.0 - t_p(diff / separate, welch_df)).powf(pairs);
            let level = 1.0 - (1.0 - alpha).powf(1.0 / pairs);
            (separate, p, t_quantile(level / 2.0, welch_df) * separate)
        }
        Posthoc::Gt2 => {
            let p = 1.0 - maximum_modulus_cdf(diff.abs() / pooled, pairs, df);
            (pooled, p, critical * pooled)
        }
        Posthoc::Gabriel => {
            let scale = within.sqrt() * (1.0 / (2.0 * a.w).sqrt() + 1.0 / (2.0 * b.w).sqrt());
            let p = 1.0 - maximum_modulus_cdf(diff.abs() / scale, pairs, df);
            (pooled, p, critical * scale)
        }
        Posthoc::T3 => {
            let p = 1.0 - maximum_modulus_cdf(diff.abs() / separate, pairs, welch_df);
            let critical = maximum_modulus_quantile(alpha, pairs, welch_df);
            (separate, p, critical * separate)
        }
        Posthoc::C => {
            let [va, vb] = separate_parts;
            let critical = (ranges.0 * va + ranges.1 * vb) / SQRT_2 / (va + vb);
            (separate, f64::NAN, critical * separate)
        }
        _ => unreachable!("not a pairwise test"),
    };
    [diff, se, p.clamp(0.0, 1.0), diff - half, diff + half]
}

/// The post hoc tables of one dependent variable: Multiple Comparisons and Homogeneous Subsets.
/// `dependent` is the name for warnings and the text for titles, `factor` and `labels` as
/// tables show them (see `shown`).
/// `groups` are the groups in ascending order of the factor, `labels` their names; `within`
/// and `df` the error mean square and its degrees of freedom.
#[allow(clippy::too_many_arguments)]
pub(crate) fn posthoc_tables(
    (dependent, title): (&str, &str),
    factor: &str,
    labels: &[String],
    groups: &[Group],
    tests: &[Posthoc],
    within: f64,
    df: f64,
    alpha: f64,
    warnings: &mut Vec<String>,
) -> (Option<Table>, Option<Table>) {
    let k = groups.len() as f64;
    let (mut comparison, mut subset) = (None, None);
    // with every group at one case there is no error variance and no degrees of freedom
    if (df.is_nan() || df <= 0.0 || !within.is_finite()) && !tests.is_empty() {
        warnings.push(format!(
            "no post hoc tests for {dependent}: the error has no degrees of freedom"
        ));
        return (comparison, subset);
    }
    let pairwise: Vec<Posthoc> = tests.iter().copied().filter(|&t| !range_only(t)).collect();
    if !pairwise.is_empty() && k >= 2.0 {
        let mut rows = Vec::new();
        for &test in &pairwise {
            if let Posthoc::Dunnett(reference, side) = test {
                let control = reference.map_or(groups.len() - 1, |r| r as usize - 1);
                if control >= groups.len() {
                    warnings.push(format!(
                        "no {} test for {}: there are only {} groups",
                        test_name(test),
                        dependent,
                        groups.len()
                    ));
                    continue;
                }
                let found = dunnett(side, groups, control, within, df, alpha);
                for (n, (i, values)) in found.into_iter().enumerate() {
                    let mut row = vec![
                        Cell::Text(if n == 0 {
                            test_name(test).into()
                        } else {
                            String::new()
                        }),
                        Cell::Text(labels[i].clone()),
                        Cell::Text(labels[control].clone()),
                    ];
                    row.extend(values.map(|v| number(Some(v))));
                    rows.push(row);
                }
                continue;
            }
            // Dunnett's C takes the studentized range of each group's own df
            let ranges: Vec<f64> = groups
                .iter()
                .map(|g| {
                    if test == Posthoc::C {
                        studentized_range_quantile(alpha, k, g.w - 1.0)
                    } else {
                        f64::NAN
                    }
                })
                .collect();
            let pairs = k * (k - 1.0) / 2.0;
            let critical = match test {
                Posthoc::Tukey => studentized_range_quantile(alpha, k, df),
                Posthoc::Gt2 | Posthoc::Gabriel => maximum_modulus_quantile(alpha, pairs, df),
                _ => f64::NAN,
            };
            // each unordered pair once; the reverse direction mirrors it
            let mut found = vec![vec![[f64::NAN; 5]; groups.len()]; groups.len()];
            let pairs: Vec<(usize, usize)> = (0..groups.len())
                .flat_map(|i| (i + 1..groups.len()).map(move |j| (i, j)))
                .collect();
            // a studentized range probability costs about a millisecond, so many groups take
            // minutes on one thread; each pair is worked out on its own, whichever thread
            let results = parallel_map(&pairs, |&(i, j)| {
                compare(
                    test,
                    &groups[i],
                    &groups[j],
                    k,
                    within,
                    df,
                    alpha,
                    (ranges[i], ranges[j]),
                    critical,
                )
            });
            for (&(i, j), r) in pairs.iter().zip(results) {
                found[i][j] = r;
                found[j][i] = [-r[0], r[1], r[2], -r[4], -r[3]];
            }
            for i in 0..groups.len() {
                for j in (0..groups.len()).filter(|&j| j != i) {
                    let first_of_test = i == 0 && j == 1;
                    let mut row = vec![
                        Cell::Text(if first_of_test {
                            test_name(test).into()
                        } else {
                            String::new()
                        }),
                        Cell::Text(if j == usize::from(i == 0) {
                            labels[i].clone()
                        } else {
                            String::new()
                        }),
                        Cell::Text(labels[j].clone()),
                    ];
                    row.extend(found[i][j].map(|v| number(Some(v))));
                    rows.push(row);
                }
            }
        }
        let mut table = simple(
            format!("Multiple Comparisons: {title}"),
            &[
                "",
                "(I) group",
                "(J) group",
                "Mean Difference (I-J)",
                "Std. Error",
                "Sig.",
                "Lower Bound",
                "Upper Bound",
            ],
            rows,
        );
        table.columns[1] = format!("(I) {}", factor);
        table.columns[2] = format!("(J) {}", factor);
        let interval = ci_title(1.0 - alpha);
        table.column_groups[6] = vec![interval.clone()];
        table.column_groups[7] = vec![interval];
        table.row_headers = 3;
        comparison = Some(table);
    }
    let ranged: Vec<Posthoc> = tests.iter().copied().filter(|&t| range_test(t)).collect();
    if !ranged.is_empty() && k >= 2.0 {
        let mut order: Vec<usize> = (0..groups.len()).collect();
        order.sort_by(|&a, &b| groups[a].mean.total_cmp(&groups[b].mean));
        let sorted: Vec<Group> = order.iter().map(|&i| groups[i]).collect();
        let found: Vec<(Posthoc, Vec<Subset>)> = ranged
            .iter()
            .map(|&t| (t, subsets(t, &sorted, within, df, alpha)))
            .collect();
        let width = found.iter().map(|(_, s)| s.len()).max().unwrap_or(0);
        let mut rows = Vec::new();
        for (test, sets) in &found {
            for (position, &i) in order.iter().enumerate() {
                let mut row = vec![
                    Cell::Text(if position == 0 {
                        test_name(*test).into()
                    } else {
                        String::new()
                    }),
                    Cell::Text(labels[i].clone()),
                    Cell::Number(groups[i].w),
                ];
                row.extend((0..width).map(|s| match sets.get(s) {
                    Some(&(a, b, _)) if a <= position && position <= b => {
                        Cell::Number(groups[i].mean)
                    }
                    _ => Cell::Empty,
                }));
                rows.push(row);
            }
            let mut row = vec![Cell::Empty, Cell::Text("Sig.".into()), Cell::Empty];
            row.extend((0..width).map(|s| number(sets.get(s).and_then(|set| set.2))));
            rows.push(row);
        }
        let mut columns = vec![String::new(), factor.to_string(), "N".into()];
        columns.extend((1..=width).map(|s| s.to_string()));
        let mut column_groups = vec![Vec::new(); 3];
        // the Waller-Duncan test has no alpha: it works from the k-ratio
        let only_waller = found.iter().all(|(t, _)| matches!(t, Posthoc::Waller(_)));
        let heading = if only_waller {
            "Subset".to_string()
        } else {
            format!("Subset for alpha = {alpha}")
        };
        column_groups.extend(vec![vec![heading]; width]);
        let harmonic = k / groups.iter().map(|g| 1.0 / g.w).sum::<f64>();
        let mut caption = String::from("Means for groups in homogeneous subsets are displayed.");
        if groups.iter().any(|g| g.w != groups[0].w) {
            caption.push_str(&format!(
                " The group sizes are unequal, so their harmonic mean, {}, stands in for them, except in the Ryan-Einot-Gabriel-Welsch tests.",
                (harmonic * 1000.0).round() / 1000.0
            ));
        }
        for (test, _) in &found {
            if let Posthoc::Waller(ratio) = test {
                caption.push_str(&format!(
                    " Waller-Duncan: the ratio of the seriousness of a Type 1 to a Type 2 error is {ratio}."
                ));
            }
        }
        subset = Some(Table {
            title: format!("Homogeneous Subsets: {title}"),
            row_headers: 2,
            columns,
            column_groups,
            rows,
            caption: Some(caption),
            ..Table::default()
        });
    }
    (comparison, subset)
}

/// The groups of a dependent variable, the whole sample as a group and the pooled (MSE, DFE).
type Summaries = (Vec<(f64, Group)>, Group, Option<(f64, f64)>);

/// The groups of one dependent variable from matrix materials: the MEAN, N and (when there are
/// any) STDDEV records of each value of the independent variable, and the pooled MSE and DFE.
struct MatrixGroups {
    present: Vec<(f64, Group)>,
    pooled: Option<(f64, f64)>,
    has_sd: bool,
}

fn matrix_groups(m: &Materials, factor: &str, name: &str) -> Result<MatrixGroups, Error> {
    let one = [name.to_string()];
    let find = |kind: &str| m.leveled(kind, factor, &one);
    let (means, counts) = (find("MEAN"), find("N"));
    let mut sds = find("STDDEV");
    if sds.is_empty() {
        sds = find("SD");
    }
    let mut present = Vec::new();
    for (level, mean) in &means {
        let at = |rows: &[(f64, Vec<f64>)]| rows.iter().find(|(l, _)| l == level).map(|r| r.1[0]);
        let Some(w) = at(&counts).filter(|w| w.is_finite()) else {
            return Err(Error(format!(
                "ONEWAY /MATRIX=IN: the matrix file has no N record for {factor} = {level}"
            )));
        };
        let sd = at(&sds).filter(|v| v.is_finite());
        let variance = sd.map_or(f64::NAN, |s| s * s);
        if w > 0.0 {
            present.push((
                *level,
                Group {
                    w,
                    mean: mean[0],
                    css: variance * (w - 1.0),
                    variance,
                    min: f64::NAN,
                    max: f64::NAN,
                },
            ));
        }
    }
    present.sort_by(|a, b| a.0.total_cmp(&b.0));
    let pooled_of = |kind: &str| m.vector(kind, &one).map(|v| v[0]).filter(|v| v.is_finite());
    let pooled = pooled_of("MSE").map(|mse| (mse, pooled_of("DFE")));
    Ok(MatrixGroups {
        has_sd: sds.iter().any(|(_, v)| v[0].is_finite()),
        pooled: pooled.map(|(mse, dfe)| (mse, dfe.unwrap_or(f64::NAN))),
        present,
    })
}

impl Engine {
    pub(crate) fn oneway(&mut self, command: &Oneway) -> Result<Vec<Table>, Error> {
        if command.template {
            self.warn("ONEWAY: TEMPLATE is ignored; charts come as data");
        }
        let mut part = None;
        let result = self.oneway_inner(command, &mut part);
        if let (Ok(_), Some(part)) = (&result, part) {
            self.matrix_parts.1.push(part);
        }
        result
    }

    fn oneway_inner(
        &mut self,
        command: &Oneway,
        matrix_part: &mut Option<Dataset>,
    ) -> Result<Vec<Table>, Error> {
        let from_matrix = match &command.matrix.input {
            Some(source) => {
                if command.homogeneity {
                    return Err(Error(
                        "ONEWAY /MATRIX=IN reads group summaries, not cases, so the test of homogeneity of variances is not available".into(),
                    ));
                }
                let m = self.matrix_materials("ONEWAY", source.as_ref())?;
                // between ROWTYPE_ and VARNAME_ stands the independent variable alone: other
                // grouping variables would mix the records of different groups
                if m.grouping_count() > 1 {
                    return Err(Error(
                        "ONEWAY /MATRIX=IN: the matrix file has more than one variable between ROWTYPE_ and VARNAME_, which is not supported".into(),
                    ));
                }
                if !m.is_grouping(&command.factor) {
                    return Err(Error(format!(
                        "ONEWAY /MATRIX=IN: the independent variable {} is not between ROWTYPE_ and VARNAME_ in the matrix file",
                        command.factor
                    )));
                }
                Some(m)
            }
            None => None,
        };
        let data = self.active()?;
        // the variables come from the matrix file when it is read: it has their dictionary
        let source_data = from_matrix.as_ref().map_or(data, |m| &m.data);
        let names = match &from_matrix {
            Some(m) => {
                let names = crate::expand_in(&m.data, &command.dependents)?;
                if let Some(n) = names
                    .iter()
                    .find(|n| !m.all.iter().any(|a| a.eq_ignore_ascii_case(n)))
                {
                    return Err(Error(format!(
                        "ONEWAY /MATRIX=IN: {n} is not a dependent variable of the matrix file (a variable after VARNAME_)"
                    )));
                }
                names
            }
            None => self.expand(&command.dependents)?,
        };
        let dependents: Vec<Variable> = names
            .iter()
            .map(|n| source_data.variable(n))
            .collect::<Result<_, _>>()?;
        let factor = source_data.variable(&command.factor)?;
        let (shown, outline) = (self.shown(), self.outline());
        let label = |factor: &Variable, value: f64| shown.number(factor, value);
        for v in dependents.iter().chain([&factor]) {
            if v.is_string() {
                return Err(Error(format!(
                    "ONEWAY needs numeric variables, but {} is a string variable",
                    v.name()
                )));
            }
        }
        let weights = case_weights(data)?;
        let weight = |c: usize| weights.as_ref().map_or(1.0, |w| w[c]);
        let valid = |v: &Variable, c: usize| is_valid(v, c, command.include);
        let value = |v: &Variable, c: usize| match v.values() {
            Values::Numeric(values) => values.get(c).unwrap_or(f64::NAN),
            Values::String(_) => f64::NAN,
        };
        // a matrix read has no cases
        let usable: Vec<usize> = if from_matrix.is_some() {
            Vec::new()
        } else {
            (0..data.case_count())
                .filter(|&c| weight(c) > 0.0 && valid(&factor, c))
                .filter(|&c| !command.listwise || dependents.iter().all(|d| valid(d, c)))
                .collect()
        };
        // the groups of the contrasts: every factor value of a usable case (of a MEAN record)
        let mut levels: Vec<f64> = match &from_matrix {
            Some(m) => m
                .leveled("MEAN", &command.factor, &names)
                .into_iter()
                .map(|(l, _)| l)
                .collect(),
            None => usable.iter().map(|&c| value(&factor, c)).collect(),
        };
        levels.sort_by(f64::total_cmp);
        levels.dedup();
        let mut warnings = Vec::new();
        let mut charts = Vec::new();
        for (i, coefficients) in command.contrasts.iter().enumerate() {
            if coefficients.len() != levels.len() {
                warnings.push(format!(
                    "contrast {} has {} coefficients for {} groups and is not tested",
                    i + 1,
                    coefficients.len(),
                    levels.len()
                ));
            } else if coefficients.iter().sum::<f64>().abs() > 1e-8 {
                warnings.push(format!(
                    "the coefficients of contrast {} do not sum to 0",
                    i + 1
                ));
            }
        }
        let ci = ci_title(command.ci);
        let alpha = 1.0 - command.ci;
        let (mut descriptives, mut levene, mut anova, mut robust, mut contrast_rows) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut comparisons, mut subset_tables) = (Vec::new(), Vec::new());
        // the rows of /ES: the overall test and the contrasts
        let (mut overall_effects, mut contrast_effects) = (Vec::new(), Vec::new());
        let mut seen: Vec<Vec<(f64, Group)>> = Vec::new();
        for dependent in &dependents {
            let cases: Vec<usize> = usable
                .iter()
                .copied()
                .filter(|&c| valid(dependent, c))
                .collect();
            let pairs_of = |level: f64| -> Vec<(f64, f64)> {
                cases
                    .iter()
                    .filter(|&&c| value(&factor, c) == level)
                    .map(|&c| (value(dependent, c), weight(c)))
                    .collect()
            };
            let (present, mut total, pooled): Summaries = match &from_matrix {
                Some(m) => {
                    let found = matrix_groups(m, &command.factor, dependent.name())?;
                    if !found.has_sd && found.pooled.is_none() {
                        return Err(Error(format!(
                            "ONEWAY /MATRIX=IN: the matrix file has no STDDEV records for {}, nor MSE and DFE to take the within-group variance from",
                            dependent.name()
                        )));
                    }
                    if !found.has_sd {
                        warnings.push(format!(
                                "ONEWAY /MATRIX=IN: no STDDEV records for {}: the standard deviations, the robust tests, the contrasts and post hoc tests that do not assume equal variances are empty",
                                dependent.name()
                            ));
                    }
                    let w: f64 = found.present.iter().map(|(_, g)| g.w).sum();
                    let mean = found.present.iter().map(|(_, g)| g.w * g.mean).sum::<f64>() / w;
                    let total = Group {
                        w,
                        mean,
                        css: f64::NAN,
                        variance: f64::NAN,
                        min: f64::NAN,
                        max: f64::NAN,
                    };
                    (found.present, total, found.pooled)
                }
                None => {
                    let present: Vec<(f64, Group)> = levels
                        .iter()
                        .map(|&l| (l, pairs_of(l)))
                        .filter(|(_, p)| !p.is_empty())
                        .map(|(l, p)| (l, group(&p)))
                        .collect();
                    let all: Vec<(f64, f64)> = cases
                        .iter()
                        .map(|&c| (value(dependent, c), weight(c)))
                        .collect();
                    (present, group(&all), None)
                }
            };
            let k = present.len() as f64;
            let w = total.w;
            let grand = total.mean;
            let between: f64 = present
                .iter()
                .map(|(_, g)| g.w * (g.mean - grand).powi(2))
                .sum();
            // the pooled variance the matrix gives wins over the one from the group deviations
            let (within, df_within) = match pooled {
                Some((mse, dfe)) => {
                    let dfe = if dfe.is_finite() {
                        dfe
                    } else {
                        (w - k).max(0.0)
                    };
                    (mse * dfe, dfe)
                }
                None => (
                    present.iter().map(|(_, g)| g.css).sum::<f64>(),
                    // a weighted count below the number of groups leaves no degrees of freedom
                    (w - k).max(0.0),
                ),
            };
            let ms_within = within / df_within;
            if from_matrix.is_some() {
                total.css = within + between;
                total.variance = total.css / (w - 1.0);
            }
            seen.push(present.clone());
            let name = || Cell::Text(shown.variable(dependent));
            if command.plot_means && !present.is_empty() {
                charts.push(means_plot(
                    &shown.variable(dependent),
                    dependent.format(),
                    &shown.variable(&factor),
                    &command.factor,
                    present
                        .iter()
                        .map(|(l, g)| (label(&factor, *l), *l, g.mean))
                        .collect(),
                ));
            }
            if k < 2.0 {
                warnings.push(format!(
                    "no analysis of variance for {}: it needs at least two groups",
                    dependent.name()
                ));
            }
            let first_row = descriptives.len();
            if command.descriptives {
                let t_crit = |g: &Group| t_quantile(alpha / 2.0, g.w - 1.0);
                for (label_value, g) in present
                    .iter()
                    .map(|(l, g)| (Some(*l), g))
                    .chain([(None, &total)])
                {
                    let se = (g.variance / g.w).sqrt();
                    let half = t_crit(g) * se;
                    let mut row = vec![
                        Cell::Empty,
                        Cell::Text(label_value.map_or("Total".into(), |l| label(&factor, l))),
                    ];
                    row.extend(
                        [
                            g.w,
                            g.mean,
                            g.variance.sqrt(),
                            se,
                            g.mean - half,
                            g.mean + half,
                            g.min,
                            g.max,
                        ]
                        .map(|v| number(Some(v))),
                    );
                    if command.effects {
                        row.push(Cell::Empty);
                    }
                    descriptives.push(row);
                }
            }
            if command.effects && k >= 2.0 {
                // fixed effects: the pooled standard deviation and the error of the overall mean
                let fixed_se = (ms_within / w).sqrt();
                let fixed_half = if df_within > 0.0 {
                    t_quantile(alpha / 2.0, df_within) * fixed_se
                } else {
                    f64::NAN
                };
                descriptives.push(vec![
                    Cell::Empty,
                    Cell::Text("Fixed Effects".into()),
                    Cell::Empty,
                    Cell::Empty,
                    number(Some(ms_within.sqrt())),
                    number(Some(fixed_se)),
                    number(Some(grand - fixed_half)),
                    number(Some(grand + fixed_half)),
                    Cell::Empty,
                    Cell::Empty,
                    Cell::Empty,
                ]);
                // random effects: the between-groups component and the error it adds
                let spread: f64 = present.iter().map(|(_, g)| g.w * g.w).sum();
                let weight_part = w * w - spread;
                let ms_between = between / (k - 1.0);
                let component = (ms_between - ms_within) * (w * (k - 1.0)) / weight_part;
                let variance = if ms_between < ms_within {
                    warnings.push(format!(
                        "the variance component of {} is negative; it counts as 0 in the standard error of the random effects",
                        dependent.name()
                    ));
                    ms_within / w
                } else {
                    spread * (k - 1.0) * (ms_between - ms_within) / (w * weight_part)
                        + ms_within / w
                };
                let half = t_quantile(alpha / 2.0, k - 1.0) * variance.sqrt();
                descriptives.push(vec![
                    Cell::Empty,
                    Cell::Text("Random Effects".into()),
                    Cell::Empty,
                    Cell::Empty,
                    Cell::Empty,
                    number(Some(variance.sqrt())),
                    number(Some(grand - half)),
                    number(Some(grand + half)),
                    Cell::Empty,
                    Cell::Empty,
                    number(Some(component)),
                ]);
            }
            if descriptives.len() > first_row {
                descriptives[first_row][0] = name();
            }
            if command.homogeneity {
                // Levene's test on absolute deviations from the group means
                let deviations: Vec<Vec<(f64, f64)>> = present
                    .iter()
                    .map(|(l, g)| {
                        pairs_of(*l)
                            .into_iter()
                            .map(|(x, w)| ((x - g.mean).abs(), w))
                            .collect()
                    })
                    .collect();
                let z: Vec<Group> = deviations.iter().map(|d| group(d)).collect();
                let z_all = z.iter().map(|g| g.w * g.mean).sum::<f64>() / w;
                let spread: f64 = z.iter().map(|g| g.w * (g.mean - z_all).powi(2)).sum();
                let inside: f64 = deviations
                    .iter()
                    .zip(&z)
                    .map(|(d, g)| d.iter().map(|(x, w)| w * (x - g.mean).powi(2)).sum::<f64>())
                    .sum();
                let statistic = if w > k {
                    (w - k) * spread / ((k - 1.0) * inside)
                } else {
                    f64::NAN
                };
                let mut levene_row = |label: &str, statistic: f64, df1: f64, df2: f64| {
                    levene.push(vec![
                        if levene.len() % 4 == 0 {
                            name()
                        } else {
                            Cell::Empty
                        },
                        Cell::Text(label.into()),
                        number(Some(statistic)),
                        number(Some(df1)),
                        number(Some(df2).filter(|d| *d > 0.0)),
                        number(Some(f_p(statistic, df1, df2))),
                    ]);
                };
                levene_row("Based on Mean", statistic, k - 1.0, df_within);
                // the same test on the distances from the median and from the 5% trimmed mean
                let around =
                    |centre: &dyn Fn(&Distribution) -> Option<f64>| -> Vec<Vec<(f64, f64)>> {
                        present
                            .iter()
                            .map(|(l, _)| {
                                let pairs = pairs_of(*l);
                                let c = centre(&Distribution::new(&pairs)).unwrap_or(f64::NAN);
                                pairs.into_iter().map(|(x, w)| ((x - c).abs(), w)).collect()
                            })
                            .collect()
                    };
                let median =
                    levene_of(&around(&|d| d.percentile(50.0, PercentileMethod::Haverage)));
                levene_row("Based on Median", median.0, median.1, median.2);
                levene_row(
                    "Based on Median and with adjusted df",
                    median.0,
                    median.1,
                    median.3,
                );
                let trimmed = levene_of(&around(&|d| d.trimmed_mean()));
                levene_row("Based on trimmed mean", trimmed.0, trimmed.1, trimmed.2);
            }
            let combined = if command.polynomial.is_some() {
                "Between Groups (Combined)"
            } else {
                "Between Groups"
            };
            // source, sum of squares, df, whether the mean square is shown, whether F is tested
            let mut rows = vec![(
                combined.to_string(),
                between,
                (k - 1.0).max(0.0),
                true,
                true,
            )];
            if let Some(asked) = command.polynomial.filter(|_| k >= 2.0) {
                let degree = usize::from(asked).min(present.len() - 1);
                if degree < usize::from(asked) {
                    warnings.push(format!(
                        "POLYNOMIAL for {} is lowered to {degree}: there are {} groups",
                        dependent.name(),
                        present.len()
                    ));
                }
                let x: Vec<f64> = present.iter().map(|(l, _)| *l).collect();
                let sizes: Vec<f64> = present.iter().map(|(_, g)| g.w).collect();
                let means: Vec<f64> = present.iter().map(|(_, g)| g.mean).collect();
                rows.extend(trend_rows(&x, &sizes, &means, degree, between));
            }
            rows.push(("Within Groups".into(), within, df_within, true, false));
            rows.push((
                "Total".into(),
                between + within,
                (w - 1.0).max(0.0),
                false,
                false,
            ));
            for (i, (source, ss, df, with_ms, tested)) in rows.into_iter().enumerate() {
                let f = ss / df / ms_within;
                anova.push(vec![
                    if i == 0 { name() } else { Cell::Empty },
                    Cell::Text(source),
                    number(Some(ss)),
                    number(Some(df)),
                    number(with_ms.then_some(ss / df)),
                    number((tested && df_within > 0.0).then_some(f)),
                    number((tested && df_within > 0.0).then(|| f_p(f, df, df_within))),
                ]);
            }
            if command.es_overall {
                // eta, epsilon and omega squared, their limits from the noncentrality limits
                // of the observed F (the Algorithms chapter on effect sizes for ONEWAY)
                let (df1, df2, df_total) = (k - 1.0, df_within, w - 1.0);
                let total_ss = between + within;
                // fewer than two groups, no error df or no spread within the groups leave
                // nothing to measure: the rows are empty, with a warning
                let measurable = df1 > 0.0 && df2 > 0.0 && ms_within > 0.0;
                if !measurable {
                    warnings.push(format!(
                        "ES=OVERALL for {}: {}, so the effect sizes are empty",
                        dependent.name(),
                        if df1 <= 0.0 {
                            "there are fewer than two groups"
                        } else if df2 <= 0.0 {
                            "the groups leave no degrees of freedom within them"
                        } else {
                            "the values do not vary within the groups"
                        }
                    ));
                }
                let ms_between = between / df1;
                let f = ms_between / ms_within;
                let lambda = |p: f64| noncentral_f_parameter(f, df1, df2, p);
                let eta_of = |l: f64| l / (l + df1 + df2 + 1.0);
                let (low, high) = (
                    eta_of(lambda(1.0 - alpha / 2.0)),
                    eta_of(lambda(alpha / 2.0)),
                );
                let epsilon = |e: f64| e - df1 / df2 * (1.0 - e);
                let omega_fixed = |e: f64| (df_total * e - df1) / (df2 + 1.0 - e);
                let omega_random =
                    |e: f64| (df_total * e - df1) / ((df2 - df_total * df1) * e + df_total * df1);
                let rows = [
                    ("Eta-squared", between / total_ss, low, high),
                    (
                        "Epsilon-squared",
                        (between - df1 * ms_within) / total_ss,
                        epsilon(low),
                        epsilon(high),
                    ),
                    (
                        "Omega-squared Fixed-effect",
                        (between - df1 * ms_within) / (total_ss + ms_within),
                        omega_fixed(low),
                        omega_fixed(high),
                    ),
                    (
                        "Omega-squared Random-effect",
                        (ms_between - ms_within) / (ms_between + df_total * ms_within),
                        omega_random(low),
                        omega_random(high),
                    ),
                ];
                for (i, (measure, point, low, high)) in rows.into_iter().enumerate() {
                    let shown = |v: f64| number(measurable.then_some(v));
                    overall_effects.push(vec![
                        if i == 0 { name() } else { Cell::Empty },
                        Cell::Text(measure.into()),
                        shown(point),
                        shown(low),
                        shown(high),
                    ]);
                }
            }
            if command.welch || command.brown_forsythe {
                let mut first = true;
                let mut push = |test: &str, statistic: f64, df1: f64, df2: f64| {
                    robust.push(vec![
                        if first { name() } else { Cell::Empty },
                        Cell::Text(test.into()),
                        number(Some(statistic)),
                        number(Some(df1)),
                        number(Some(df2)),
                        number(Some(f_p(statistic, df1, df2))),
                    ]);
                    first = false;
                };
                if command.welch {
                    let omega: Vec<f64> = present.iter().map(|(_, g)| g.w / g.variance).collect();
                    let u: f64 = omega.iter().sum();
                    let center = present
                        .iter()
                        .zip(&omega)
                        .map(|((_, g), o)| o * g.mean)
                        .sum::<f64>()
                        / u;
                    let top = present
                        .iter()
                        .zip(&omega)
                        .map(|((_, g), o)| o * (g.mean - center).powi(2))
                        .sum::<f64>()
                        / (k - 1.0);
                    let lambda: f64 = present
                        .iter()
                        .zip(&omega)
                        .map(|((_, g), o)| (1.0 - o / u).powi(2) / (g.w - 1.0))
                        .sum();
                    let statistic = top / (1.0 + 2.0 * (k - 2.0) / (k * k - 1.0) * lambda);
                    let df2 = 1.0 / (3.0 / (k * k - 1.0) * lambda);
                    if present
                        .iter()
                        .any(|(_, g)| g.variance.is_nan() || g.variance <= 0.0)
                    {
                        warnings.push(format!(
                            "no Welch test for {}: a group has no spread",
                            dependent.name()
                        ));
                    }
                    push("Welch", statistic, k - 1.0, df2);
                }
                if command.brown_forsythe {
                    let parts: Vec<f64> = present
                        .iter()
                        .map(|(_, g)| (1.0 - g.w / w) * g.variance)
                        .collect();
                    let bottom: f64 = parts.iter().sum();
                    let statistic = between / bottom;
                    let inverse: f64 = present
                        .iter()
                        .zip(&parts)
                        .map(|((_, g), part)| (part / bottom).powi(2) / (g.w - 1.0))
                        .sum();
                    push("Brown-Forsythe", statistic, k - 1.0, 1.0 / inverse);
                }
            }
            for (equal, title) in [
                (true, "Assume equal variances"),
                (false, "Does not assume equal variances"),
            ] {
                for (i, coefficients) in command.contrasts.iter().enumerate() {
                    if coefficients.len() != levels.len() {
                        continue;
                    }
                    let mut groups = Vec::new();
                    // groups with a coefficient but no valid value of this dependent
                    let mut empty = Vec::new();
                    for (&level, &c) in levels.iter().zip(coefficients) {
                        match present.iter().find(|(l, _)| *l == level) {
                            Some((_, g)) => groups.push((c, *g)),
                            None if c == 0.0 => {}
                            None => empty.push(label(&factor, level)),
                        }
                    }
                    if !empty.is_empty() {
                        if equal {
                            warnings.push(format!(
                                "contrast {} of {} is not tested: group {} has no valid values of {}",
                                i + 1,
                                dependent.name(),
                                empty.join(", "),
                                dependent.name()
                            ));
                        }
                        contrast_rows.push(vec![
                            if equal && i == 0 { name() } else { Cell::Empty },
                            Cell::Text(if i == 0 { title.into() } else { String::new() }),
                            Cell::Number((i + 1) as f64),
                            Cell::Empty,
                            Cell::Empty,
                            Cell::Empty,
                            Cell::Empty,
                            Cell::Empty,
                        ]);
                        continue;
                    }
                    let value: f64 = groups.iter().map(|(c, g)| c * g.mean).sum();
                    let (se, df) = if equal {
                        let sum: f64 = groups.iter().map(|(c, g)| c * c / g.w).sum();
                        ((ms_within * sum).sqrt(), df_within)
                    } else {
                        let parts: Vec<(f64, f64)> = groups
                            .iter()
                            .map(|(c, g)| (c * c * g.variance / g.w, g.w))
                            .collect();
                        let sum: f64 = parts.iter().map(|p| p.0).sum();
                        let bottom: f64 = parts.iter().map(|(p, w)| p * p / (w - 1.0)).sum();
                        (sum.sqrt(), sum * sum / bottom)
                    };
                    let t = value / se;
                    if let (true, Some(standardizer)) = (equal, command.es_contrast) {
                        // Cohen's d with the limits from the noncentral t, and Hedges'
                        // correction: the pooled sd of all groups or of the groups in the
                        // contrast
                        let root = groups.iter().map(|(c, g)| c * c / g.w).sum::<f64>().sqrt();
                        let (s, df) = match standardizer {
                            ContrastStandardizer::Pooled => (ms_within.sqrt(), df_within),
                            ContrastStandardizer::Group => {
                                let used = groups.iter().filter(|(c, _)| *c != 0.0);
                                let df: f64 = used.clone().map(|(_, g)| g.w - 1.0).sum();
                                let css: f64 = used.map(|(_, g)| g.css).sum();
                                ((css / df).sqrt(), df)
                            }
                        };
                        // no degrees of freedom or no spread for the standardizer: nothing to
                        // scale the contrast by
                        let usable = df > 0.0 && s > 0.0;
                        let (low, high) = if usable {
                            noncentral_limits(value / (s * root), df, alpha, 1.0 / root)
                        } else {
                            warnings.push(format!(
                                "ES=CONTRAST for {}: the standardizer of contrast {} has {}, so its \
                                 effect sizes are empty",
                                dependent.name(),
                                i + 1,
                                if df > 0.0 {
                                    "no spread"
                                } else {
                                    "no degrees of freedom"
                                }
                            ));
                            (f64::NAN, f64::NAN)
                        };
                        let j = hedges_j(df);
                        let d = value / s;
                        for (r, (measure, s, d, low, high)) in [
                            ("Cohen's d", s, d, low, high),
                            ("Hedges' correction", s / j, d * j, low * j, high * j),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            contrast_effects.push(vec![
                                if i == 0 && r == 0 {
                                    name()
                                } else {
                                    Cell::Empty
                                },
                                if r == 0 {
                                    Cell::Number((i + 1) as f64)
                                } else {
                                    Cell::Empty
                                },
                                Cell::Text(measure.into()),
                                number(Some(s)),
                                number(Some(d)),
                                number(Some(low)),
                                number(Some(high)),
                            ]);
                        }
                    }
                    contrast_rows.push(vec![
                        if equal && i == 0 { name() } else { Cell::Empty },
                        Cell::Text(if i == 0 { title.into() } else { String::new() }),
                        Cell::Number((i + 1) as f64),
                        number(Some(value)),
                        number(Some(se)),
                        number(Some(t)),
                        number(Some(df)),
                        number(Some(t_p(t, df))),
                    ]);
                }
            }
            let groups: Vec<Group> = present.iter().map(|(_, g)| *g).collect();
            let labels: Vec<String> = present.iter().map(|(l, _)| label(&factor, *l)).collect();
            let (comparison, subset) = posthoc_tables(
                (dependent.name(), &outline.variable(dependent)),
                &shown.variable(&factor),
                &labels,
                &groups,
                &command.posthoc,
                ms_within,
                df_within,
                command.alpha,
                &mut warnings,
            );
            comparisons.extend(comparison);
            subset_tables.extend(subset);
        }
        let mut out = Vec::new();
        if command.descriptives || (command.effects && !descriptives.is_empty()) {
            let mut columns = vec![
                "",
                "",
                "N",
                "Mean",
                "Std. Deviation",
                "Std. Error",
                "Lower Bound",
                "Upper Bound",
                "Minimum",
                "Maximum",
            ];
            if command.effects {
                columns.push("Between-Component Variance");
            }
            let mut table = simple("Descriptives".into(), &columns, descriptives);
            table.columns[1] = shown.variable(&factor);
            let level = format!("{ci} for Mean");
            table.column_groups[6] = vec![level.clone()];
            table.column_groups[7] = vec![level];
            out.push(table);
        }
        if command.homogeneity {
            out.push(simple(
                "Test of Homogeneity of Variances".into(),
                &["", "", "Levene Statistic", "df1", "df2", "Sig."],
                levene,
            ));
        }
        out.push(simple(
            "ANOVA".into(),
            &["", "", "Sum of Squares", "df", "Mean Square", "F", "Sig."],
            anova,
        ));
        // the limits stand under the confidence level
        let with_ci = |mut table: Table| {
            let n = table.columns.len();
            table.column_groups[n - 2] = vec![ci.clone()];
            table.column_groups[n - 1] = vec![ci.clone()];
            table
        };
        if command.es_overall {
            out.push(with_ci(simple(
                "ANOVA Effect Sizes".into(),
                &["", "", "Point Estimate", "Lower", "Upper"],
                overall_effects,
            )));
        }
        if command.welch || command.brown_forsythe {
            out.push(simple(
                "Robust Tests of Equality of Means".into(),
                &["", "", "Statistic", "df1", "df2", "Sig."],
                robust,
            ));
        }
        let tested: Vec<(usize, &Vec<f64>)> = command
            .contrasts
            .iter()
            .enumerate()
            .filter(|(_, c)| c.len() == levels.len())
            .collect();
        if !tested.is_empty() {
            let mut columns = vec![String::new()];
            columns.extend(levels.iter().map(|&l| label(&factor, l)));
            let rows = tested
                .iter()
                .map(|(i, c)| {
                    let mut row = vec![Cell::Number((*i + 1) as f64)];
                    row.extend(c.iter().map(|&v| Cell::Number(v)));
                    row
                })
                .collect();
            let mut groups = vec![Vec::new()];
            groups.extend(vec![vec![shown.variable(&factor)]; levels.len()]);
            out.push(Table {
                title: "Contrast Coefficients".into(),
                row_headers: 1,
                columns,
                column_groups: groups,
                rows,
                ..Table::default()
            });
            out.push(simple(
                "Contrast Tests".into(),
                &[
                    "",
                    "",
                    "Contrast",
                    "Value of Contrast",
                    "Std. Error",
                    "t",
                    "df",
                    "Sig. (2-tailed)",
                ],
                contrast_rows,
            ));
            out.last_mut().expect("pushed").row_headers = 3;
            if let Some(standardizer) = command.es_contrast {
                let mut table = with_ci(simple(
                    "Contrast Effect Sizes".into(),
                    &[
                        "",
                        "",
                        "",
                        "Standardizer",
                        "Point Estimate",
                        "Lower",
                        "Upper",
                    ],
                    contrast_effects,
                ));
                table.caption = Some(match standardizer {
                    ContrastStandardizer::Pooled => {
                        "The standardizer of Cohen's d is the pooled standard deviation of all groups.".into()
                    }
                    ContrastStandardizer::Group => {
                        "The standardizer of Cohen's d is the pooled standard deviation of the groups in the contrast.".into()
                    }
                });
                out.push(table);
            }
        } else if command.es_contrast.is_some() {
            warnings.push("ES=CONTRAST: there is no contrast to measure; it is ignored".into());
        }
        out.extend(comparisons);
        out.extend(subset_tables);
        if command.matrix.output.is_some() {
            // per value of the independent variable: MEAN, STDDEV and N of every dependent
            let mut all_levels: Vec<f64> = seen.iter().flatten().map(|(l, _)| *l).collect();
            all_levels.sort_by(f64::total_cmp);
            all_levels.dedup();
            let labels = dependents
                .iter()
                .map(|v| v.label().map(str::to_string))
                .collect();
            let mut file = MatrixRows::new(names.clone(), labels);
            let mut level_values = Vec::new();
            for level in &all_levels {
                let of = |f: &dyn Fn(&Group) -> f64| -> Vec<f64> {
                    seen.iter()
                        .map(|groups| {
                            groups
                                .iter()
                                .find(|(l, _)| l == level)
                                .map_or(f64::NAN, |(_, g)| f(g))
                        })
                        .collect()
                };
                file.push("MEAN", "", of(&|g| g.mean));
                file.push("STDDEV", "", of(&|g| g.variance.sqrt()));
                file.push("N", "", of(&|g| g.w));
                level_values.extend([Some(*level); 3]);
            }
            file.factors = vec![(factor.name().to_string(), level_values)];
            *matrix_part = Some(self.matrix_part("ONEWAY", &file)?);
        }
        self.charts.extend(charts);
        for warning in warnings {
            self.warn(warning);
        }
        Ok(out)
    }
}

/// The rows of the trend components in the analysis of variance table: for each degree up to
/// `degree` the unweighted contrast (only when the group sizes differ and the groups are equally
/// spaced), the weighted contrast and the deviation from the polynomial of that degree. Each
/// is (source, sum of squares, df, mean square shown, F tested). The weighted components are the
/// sequential sums of squares of the group means on the powers of the group code, the groups
/// weighted by their sizes; the deviation is what the combined sum of squares keeps beyond them.
fn trend_rows(
    x: &[f64],
    sizes: &[f64],
    means: &[f64],
    degree: usize,
    between: f64,
) -> Vec<(String, f64, f64, bool, bool)> {
    // relative only, so that the codes' unit cannot make unequal steps or sizes look equal
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs());
    let balanced = sizes.iter().all(|&n| close(n, sizes[0]));
    let step = x[1] - x[0];
    let spaced = x.windows(2).all(|p| close(p[1] - p[0], step));
    let weighted = orthogonal_polynomials(x, sizes, degree);
    let unweighted =
        (!balanced && spaced).then(|| orthogonal_polynomials(x, &vec![1.0; x.len()], degree));
    let names = ["Linear", "Quadratic", "Cubic", "4th-degree", "5th-degree"];
    let groups = x.len() as f64;
    let mut rows = Vec::new();
    let mut explained = 0.0;
    for q in 1..=degree {
        let name = names[q - 1];
        if let Some(c) = unweighted.as_ref().map(|u| &u[q - 1]) {
            let value: f64 = c.iter().zip(means).map(|(c, m)| c * m).sum();
            let scale: f64 = c.iter().zip(sizes).map(|(c, n)| c * c / n).sum();
            rows.push((
                format!("{name} Term: Unweighted"),
                value * value / scale,
                1.0,
                true,
                true,
            ));
        }
        let c = &weighted[q - 1];
        let value: f64 = c
            .iter()
            .zip(sizes)
            .zip(means)
            .map(|((c, n), m)| c * n * m)
            .sum();
        let scale: f64 = c.iter().zip(sizes).map(|(c, n)| c * c * n).sum();
        let ss = value * value / scale;
        explained += ss;
        rows.push((format!("{name} Term: Weighted"), ss, 1.0, true, true));
        let df = groups - 1.0 - q as f64;
        if df > 0.0 {
            let ss = (between - explained).max(0.0);
            rows.push((format!("{name} Term: Deviation"), ss, df, true, true));
        }
    }
    rows
}

/// The orthogonal polynomials of degree 1 to `degree` in `x`, each as its values at the points,
/// orthogonal to each other and to the constant with the points weighted by `weights`.
fn orthogonal_polynomials(x: &[f64], weights: &[f64], degree: usize) -> Vec<Vec<f64>> {
    let dot = |a: &[f64], b: &[f64]| -> f64 {
        a.iter()
            .zip(b)
            .zip(weights)
            .map(|((a, b), w)| a * b * w)
            .sum()
    };
    // centered and scaled so the powers stay well conditioned
    let mid = (x[0] + x[x.len() - 1]) / 2.0;
    let half = (x[x.len() - 1] - x[0]) / 2.0;
    let t: Vec<f64> = x.iter().map(|x| (x - mid) / half).collect();
    let mut basis: Vec<Vec<f64>> = vec![vec![1.0; x.len()]];
    for q in 1..=degree {
        let mut v: Vec<f64> = t.iter().map(|t| t.powi(q as i32)).collect();
        // twice, so rounding left by the first pass is removed
        for _ in 0..2 {
            for b in &basis {
                let along = dot(&v, b) / dot(b, b);
                v.iter_mut().zip(b).for_each(|(v, b)| *v -= along * b);
            }
        }
        basis.push(v);
    }
    basis.split_off(1)
}

/// The means plot of one dependent: a line through the (weighted) mean of every group with
/// cases, the groups in ascending order of the factor.
fn means_plot(
    dependent: &str,
    format: &str,
    factor: &str,
    factor_name: &str,
    groups: Vec<(String, f64, f64)>,
) -> crate::Chart {
    use crate::chart::{Axis, Category, Series, Statistic};
    let title = format!("Means plot of {dependent} by {factor}");
    let categories = groups
        .iter()
        .map(|(label, value, _)| Category {
            label: label.clone(),
            value: Cell::Number(*value),
            missing: false,
            bin: None,
        })
        .collect();
    let mut x = Axis::titled(factor);
    x.variable = Some(factor_name.to_string());
    let mut y = Axis::titled(format!("Mean of {dependent}"));
    y.format = crate::format::procedure_format(format, crate::format::Stat::Value);
    let series = vec![Series {
        name: format!("Mean of {dependent}"),
        statistic: Statistic::Mean,
        variable: None,
        value: Cell::Empty,
        values: groups.iter().map(|g| g.2).collect(),
    }];
    crate::Chart::lines(title, x, y, categories, series)
}

#[cfg(test)]
mod parallel_tests {
    use super::{parallel_map, parallel_map_with};

    #[test]
    fn many_items_give_what_a_plain_map_gives_in_the_same_order() {
        let items: Vec<u64> = (0..5000).collect();
        let f = |x: &u64| (x * x) as f64 / 7.0 + (*x as f64).sqrt();
        let plain: Vec<f64> = items.iter().map(f).collect();
        assert_eq!(parallel_map(&items, f), plain);
        assert_eq!(parallel_map(&items[..10], f), plain[..10].to_vec());
        assert!(parallel_map(&[] as &[u64], f).is_empty());
    }

    #[test]
    fn the_numbers_have_the_same_bits_on_any_number_of_threads() {
        let items: Vec<u64> = (0..5000).collect();
        let f = |x: &u64| ((*x as f64) * 0.1).sin() / (1.0 + (*x as f64).sqrt());
        let one: Vec<u64> = parallel_map_with(1, &items, f)
            .iter()
            .map(|v| v.to_bits())
            .collect();
        for threads in [2, 3, 8, 16, 64] {
            let many: Vec<u64> = parallel_map_with(threads, &items, f)
                .iter()
                .map(|v| v.to_bits())
                .collect();
            assert_eq!(one, many, "{threads} threads");
        }
    }
}
