//! Roy's largest root of H (H + E)^-1.

/// Return G/(1-G) directly so a root near one still gives an accurate interval.
/// Pillai's parameters are s = min(p, nh), m = (|nh-p|-1)/2, n = (ne-p-1)/2.
pub fn largest_root_odds(level: f64, s: usize, m: f64, n: f64) -> f64 {
    let (a, b) = (m + 1.0, n + 1.0);
    if s == 0 || !(level > 0.0 && level < 1.0 && a > 0.0 && b > 0.0 && (a + b).is_finite()) {
        return f64::NAN;
    }
    let d = s as f64 * (a + (s - 1) as f64 / 2.0);
    if n == 0.0 {
        // Scaling all roots by G leaves just the power G^d.
        return 1.0 / (-level.ln() / d).exp_m1();
    }
    if s == 2 && m == 0.0 && level >= 0.5 {
        // Upper tail in t = -log(1-G). Below the median use the positive series.
        let upper = 1.0 - level;
        let tail = |t: f64| {
            (2.0 * b + 1.0) * -(-t).exp_m1() * (-b * t).exp() + (-(2.0 * b + 1.0) * t).exp()
        };
        let mut hi = 1.0 / b;
        while tail(hi) > upper {
            hi *= 2.0;
        }
        return bisect(hi, |t| Some(tail(t) > upper))
            .unwrap_or(f64::NAN)
            .exp_m1();
    }
    // Check the inversion again with smaller steps, including the tail integral.
    let coarse = quantile(level, s, a, b, d, 1.0);
    let fine = quantile(level, s, a, b, d, 0.5);
    match (coarse, fine) {
        (Some(u), Some(v)) if (u / v - 1.0).abs() <= 1e-10 => v,
        _ => f64::NAN,
    }
}

fn bisect(mut hi: f64, below: impl Fn(f64) -> Option<bool>) -> Option<f64> {
    if !hi.is_finite() {
        return None;
    }
    let mut lo = 0.0;
    loop {
        let mid = lo + (hi - lo) * 0.5;
        if mid == lo || mid == hi {
            return Some(mid);
        }
        if below(mid)? {
            lo = mid;
        } else {
            hi = mid;
        }
    }
}

// In odds u = theta/(1-theta), the joint density is proportional to
// prod u^(a-1)/(1+u)^(a+b+s-1) times the absolute Vandermonde.
// Fix the maximum z, leaving r = s-1 variables in [0,z]. Let Y[k] integrate
// z^(a+r)/(1+z)^(a+b+r) times their joint weight with k factors (1-u/z).
// Y[r] is the density in log z. Integrating the derivatives of u(1+u) times
// the weight for the r-k unmarked variables gives
// dY/dlog z = (1-x) A Y + x B Y, x = z/(1+z), with the rows below.
// Append the integral of Y[r] as a final component, reset at each step.
struct Row {
    left: f64,
    a: f64,
    b: f64,
    right: f64,
}

fn quantile(level: f64, s: usize, a: f64, b: f64, d: f64, step: f64) -> Option<f64> {
    let r = s - 1;
    let mut rows = Vec::new();
    let mut y = vec![1.0; s + 1];
    let mut shift = 0.0_f64;
    for i in 0..s {
        let (k, j) = (i as f64, (r - i) as f64);
        let left = k * (1.0 + j / 2.0);
        let right = j * (b + k / 2.0);
        let diag = a + j * (a + 0.5 + j / 2.0);
        // Divide each component by its leading coefficient at zero.
        // A then has row sums d, without tiny products of beta moments.
        let next_ratio = (0.5 + j / 2.0) / (a + j + k / 2.0);
        rows.push(Row {
            left: k * (a + j + (k + 1.0) / 2.0),
            a: diag,
            b: -b - left - right,
            right: right * next_ratio,
        });
        shift = shift.max(b + left + right);
    }
    rows.push(Row {
        left: 1.0,
        a: 0.0,
        b: 0.0,
        right: 0.0,
    });
    y[s] = 0.0;
    // At this starting point the omitted factors (1+u)^-c together
    // change the leading power by less than machine precision.
    let mut z = f64::EPSILON * level.powf(1.0 / d) / (s as f64 * (a + b + r as f64));
    let mut total = y[r] / d;
    let mut steps = Vec::new();
    let mut previous = Vec::new();
    let mut retained = 1.0;
    let remainder = loop {
        let x = z / (1.0 + z);
        // Bound both the series argument and the growth of the shifted solution.
        let h = step * (24.0 / (d / (1.0 + z) + x * shift)).min(0.4);
        let next = z / (1.0 - h);
        if !(next > z && next.is_finite() && y[r] > 0.0) {
            return None;
        }
        let mut end = advance(&rows, shift, &y, z, h)?;
        let mass = end[s];
        let slope = (end[r] / y[r]).ln() / -(-h).ln_1p();
        let sum = total + mass;
        // Discard a block only after its entire mass is below the requested rank.
        if retained < level {
            previous = std::mem::take(&mut steps);
            retained = 1.0;
        }
        retained *= total / sum;
        steps.push((z, h, y, total / sum, mass / sum));
        // The ordered log odds have a log-concave density (each log gap
        // contributes log(1-exp(-gap))). Its marginal is log-concave too,
        // so the last secant bounds the remaining tail by an exponential.
        // Its limiting slope is -b. Stop when the two tail bounds agree
        // and the requested point is inside the integrated range.
        if slope < 0.0 {
            let high = end[r] / (-slope * sum);
            let low = end[r] / (b * sum);
            if level * high < 1.0 - level && (high - low).abs() <= 1e-14 * (1.0 - level) {
                break low;
            }
        }
        end[s] = 0.0;
        for v in &mut end {
            *v /= sum;
        }
        y = end;
        total = 1.0;
        z = next;
    };
    // Walk back in units of each partial sum, using the smaller tail.
    let from_left = level <= 0.5;
    let mut rank = if from_left {
        level * (1.0 + remainder)
    } else {
        (1.0 - level) - level * remainder
    };
    for (z, h, y, prior, share) in previous.into_iter().chain(steps).rev() {
        let offset = if from_left {
            rank - prior
        } else {
            share - rank
        };
        if offset >= 0.0 {
            let fraction = offset / share;
            let target = fraction * advance(&rows, shift, &y, z, h)?[s];
            let t = bisect(h, |t| Some(advance(&rows, shift, &y, z, t)?[s] < target))?;
            return Some(z / (1.0 - t));
        }
        rank = if from_left { rank } else { -offset } / prior;
    }
    None
}

// Advance z to z/(1-h). Factoring out ((1-h)/(1-qh))^shift leaves
// V' = q A V/(1-qh) + x (B+shift I) V/((1-h)(1-qh)), q = 1-x.
// Both matrices are nonnegative. Sum the series with no alternating
// differences and no exponential of a distribution normalizer.
fn advance(rows: &[Row], shift: f64, y: &[f64], z: f64, h: f64) -> Option<Vec<f64>> {
    let q = 1.0 / (1.0 + z);
    let x = z / (1.0 + z);
    let mut sum = y.to_vec();
    let mut term = y.to_vec();
    let mut geometric = y.to_vec();
    let mut next = vec![0.0; y.len()];
    let mut order = 1.0;
    loop {
        for (i, row) in rows.iter().enumerate() {
            let left = i.saturating_sub(1);
            let right = (i + 1).min(y.len() - 1);
            let av = row.a * term[i] + row.left * term[left];
            let bv = (shift + row.b) * geometric[i]
                + row.left * geometric[left]
                + row.right * geometric[right];
            next[i] = h / order * (q * (av + (order - 1.0) * term[i]) + x * bv);
        }
        let mut done = true;
        for (v, &t) in sum.iter_mut().zip(&next) {
            *v += t;
            if !v.is_finite() {
                return None;
            }
            done &= t <= f64::EPSILON * *v;
        }
        if done {
            let scale = (-shift * (x * h / (1.0 - h)).ln_1p()).exp();
            for v in &mut sum {
                *v *= scale;
            }
            return Some(sum);
        }
        for (g, &t) in geometric.iter_mut().zip(&next) {
            *g = h * *g + t;
        }
        std::mem::swap(&mut term, &mut next);
        order += 1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_root_upper_tail_and_three_root_integral() {
        // The odd-order point comes from adaptive integration of the
        // three-root skew moments in R, followed by uniroot.
        for (s, m, n, level, want) in [
            (2, 0.0, 11.0, 0.9, 0.30278541614095),
            (3, 0.5, 7.0, 0.95, 0.61028007435460),
            (2, 0.0, -0.5, 0.95, 0.999374226850742),
            (2, 0.0, -0.5, 0.99, 0.999974998753016),
        ] {
            let z = largest_root_odds(level, s, m, n);
            let x = z / (1.0 + z);
            assert!((x - want).abs() < 1e-12, "{s} {m} {n} {level} {x} {want}");
        }
        for b in [0.5, 1.25, 12.0, 1e9] {
            let mut last = 0.0;
            for level in [0.05, 0.49, 0.5, 0.9, 0.95, 0.99, 1.0 - f64::EPSILON] {
                let z = largest_root_odds(level, 2, 0.0, b - 1.0);
                assert!(z > last);
                last = z;
                let x = z / (1.0 + z);
                let q = -z.ln_1p();
                let tail = (2.0 * b + 1.0) * x * (b * q).exp() + ((2.0 * b + 1.0) * q).exp();
                assert!(
                    (tail / (1.0 - level) - 1.0).abs() < 2e-13,
                    "{level} {b} {tail}"
                );
            }
        }
    }

    #[test]
    fn two_equal_dimensions_with_large_and_fractional_error_df() {
        // For a = 1/2, R uniroot on the two-root CDF from integration by parts:
        // I_x(2a,2b) - x^a (1-x)^b B_x(a,b) / (2 B(2a,2b)).
        for (b, level, want) in [
            (1e8, 0.95, 4.2974378930105955e-8),
            (7.3, 0.1, 0.06338024459369532),
            (0.5, 0.999999, 2.467401100128438e12),
            (0.125, 0.999999, 3.360528005918255e48),
        ] {
            let z = largest_root_odds(level, 2, -0.5, b - 1.0);
            assert!((z / want - 1.0).abs() < 1e-11, "{level} {b} {z}");
        }
    }

    #[test]
    fn both_tails_by_integrating_the_ordered_polynomial() {
        // Decimal expansion of the Vandermonde on 0 < t1 < t2 < t3 < sqrt(x)
        // after substituting theta = t^2, with each monomial integrated in turn.
        for (level, want) in [
            (1e-14, 0.003122994764662795),
            (1.0 - f64::EPSILON / 2.0, 204.622891214741),
        ] {
            let z = largest_root_odds(level, 3, 0.5, 7.0);
            assert!((z / want - 1.0).abs() < 1e-12, "{level} {z}");
        }
    }

    #[test]
    fn many_roots_with_zero_or_linear_weight_at_one() {
        let level = 0.95;
        let z = largest_root_odds(level, 100, 4.5, 0.0);
        assert!(((z / (1.0 + z)).powi(5500) - level).abs() < 1e-12);

        // At n = 1 expand prod(1-x t) in powers of (1-x) and x(1-t).
        // The k-th product moment follows from the Selberg integral.
        let z = largest_root_odds(level, 64, 2.5, 1.0);
        let x = z / (1.0 + z);
        let mut moment = 1.0;
        let mut choose = 1.0;
        let mut sum = (1.0 - x).powi(64);
        for k in 1..=64 {
            choose *= (65 - k) as f64 / k as f64;
            moment *= (66 - k) as f64 / (136 - k) as f64;
            sum += choose * moment * x.powi(k) * (1.0 - x).powi(64 - k);
        }
        assert!((x.powi(2240) * sum / moment - level).abs() < 1e-12);
    }

    #[test]
    fn one_root_matches_f_and_undefined_shapes_have_no_point() {
        let z = largest_root_odds(0.95, 1, 0.5, 11.0);
        assert!((z - 3.0 * crate::f_quantile(0.05, 3.0, 24.0) / 24.0).abs() < 1e-12);
        assert!(largest_root_odds(0.95, 2, 0.0, -1.0).is_nan());
    }
}
