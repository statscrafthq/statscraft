//! Small dense matrix helpers for the procedures that need linear algebra (REGRESSION,
//! RELIABILITY): the sweep operator, the inverse with the determinant, and the eigenvalues
//! of a symmetric matrix.

pub(crate) type Matrix = Vec<Vec<f64>>;

pub(crate) fn geometric_mean(a: f64, b: f64) -> f64 {
    let product = a * b;
    if product.is_normal() {
        product.sqrt()
    } else if a == b && a > 0.0 {
        a
    } else {
        a.sqrt() * b.sqrt()
    }
}

/// A cross-product and the low part lost when rounding it to f64.
#[derive(Clone, Copy, Default)]
pub(crate) struct Product(pub(crate) f64, f64);

impl Product {
    pub(crate) fn new(x: f64) -> Self {
        Self(x, 0.0)
    }

    fn parts(a: f64, b: f64) -> Self {
        let sum = a + b;
        let part = sum - a;
        Self(sum, (a - (sum - part)) + (b - part))
    }

    pub(crate) fn plus(self, rhs: Self) -> Self {
        let sum = Self::parts(self.0, rhs.0);
        Self::parts(sum.0, sum.1 + (self.1 + rhs.1))
    }

    pub(crate) fn minus(self, rhs: Self) -> Self {
        self.plus(Self(-rhs.0, -rhs.1))
    }

    pub(crate) fn times(self, rhs: Self) -> Self {
        let product = self.0 * rhs.0;
        let error = self.0.mul_add(rhs.0, -product);
        Self::parts(product, error + (self.0 * rhs.1 + self.1 * rhs.0))
    }

    pub(crate) fn quotient(self, rhs: Self) -> Self {
        let q = self.0 / rhs.0;
        let remainder = self.minus(rhs.times(Self::new(q)));
        Self::parts(q, remainder.0 / rhs.0)
    }
}

/// Sweeps the square matrix on pivot `k` as the Algorithms manual describes (Dempster 1969):
/// the pivot becomes 1/pivot, its column is divided by the pivot, its row by minus the pivot,
/// and the rest loses the product of row and column over the pivot. Sweeping twice on the same
/// pivot gives the matrix back, so the same call enters and removes a variable.
pub(crate) fn sweep(m: &mut Matrix, k: usize) {
    sweep_with(m, k, |_, _, a, b, pivot| a * b / pivot);
}

pub(crate) fn sweep_with(
    m: &mut Matrix,
    k: usize,
    update: impl Fn(usize, usize, f64, f64, f64) -> f64,
) {
    let pivot = m[k][k];
    // row k does not change while the others do; each element is worked out as it always was,
    // on whole rows instead of through an index for every element. The pivot column of a row is
    // run through the same loop (one branch fewer, so the loop can be done in pairs) and put
    // back afterwards as its own quotient.
    let row_k = m[k].clone();
    for (i, row) in m.iter_mut().enumerate() {
        if i == k {
            continue;
        }
        let factor = row[k];
        for (j, (value, above)) in row.iter_mut().zip(&row_k).enumerate() {
            *value -= update(i, j, factor, *above, pivot);
        }
        row[k] = factor / pivot;
    }
    for (i, value) in row_k.iter().enumerate() {
        if i != k {
            m[k][i] = value / -pivot;
        }
    }
    m[k][k] = 1.0 / pivot;
}

/// The lower Cholesky factor; None when not positive definite.
pub(crate) fn cholesky(a: &Matrix) -> Option<Matrix> {
    let n = a.len();
    let mut l = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let s: f64 = a[i][j] - (0..j).map(|k| l[i][k] * l[j][k]).sum::<f64>();
            if i == j {
                if s <= 1e-12 * a[i][i].abs().max(f64::MIN_POSITIVE) {
                    return None;
                }
                l[i][i] = s.sqrt();
            } else {
                l[i][j] = s / l[j][j];
            }
        }
    }
    Some(l)
}

/// The inverse of a lower-triangular matrix with a non-zero diagonal, by forward substitution:
/// exact in scale, where the equilibration `inverse_scaled` works on cannot suit a triangle (a
/// factor whose columns differ by 1e150 has entries of 1e75 against a unit diagonal there).
pub(crate) fn lower_inverse(l: &Matrix) -> Matrix {
    let n = l.len();
    let mut inv = vec![vec![0.0; n]; n];
    for j in 0..n {
        let mut col = vec![0.0; n];
        for i in j..n {
            let rest: f64 = (j..i).map(|k| l[i][k] * col[k]).sum();
            let unit = if i == j { 1.0 } else { 0.0 };
            col[i] = (unit - rest) / l[i][i];
        }
        for (row, v) in inv.iter_mut().zip(&col) {
            row[j] = *v;
        }
    }
    inv
}

/// The transpose of a matrix.
pub(crate) fn transpose(a: &Matrix) -> Matrix {
    let cols = a.first().map_or(0, Vec::len);
    (0..cols)
        .map(|j| a.iter().map(|row| row[j]).collect())
        .collect()
}

/// The product a b. The columns of b are read as rows of its transpose: each element is the
/// same sum in the same order, found without a jump through memory for every term. The sums
/// are worked out four rows by two columns at a time: eight sums go along together, each one
/// still adding its terms in order from -0.0 as `sum` does, so every element has the very bits
/// it had when one sum was finished before the next began (a sum is a chain of additions each
/// waiting for the one before, and eight chains side by side keep the processor busy where one
/// leaves it waiting).
pub(crate) fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    const ROWS: usize = 4;
    const COLUMNS: usize = 2;
    let columns = transpose(b);
    let width = a.first().map_or(0, Vec::len);
    let even = a.iter().all(|row| row.len() == width) && columns.iter().all(|c| c.len() == width);
    let element = |row: &Vec<f64>, column: &Vec<f64>| -> f64 {
        row.iter().zip(column).map(|(x, y)| x * y).sum()
    };
    if !even {
        return a
            .iter()
            .map(|row| columns.iter().map(|column| element(row, column)).collect())
            .collect();
    }
    let mut product = vec![vec![0.0; columns.len()]; a.len()];
    for (block, rows) in a.chunks(ROWS).enumerate() {
        let first = block * ROWS;
        for (pair, these) in columns.chunks(COLUMNS).enumerate() {
            let at = pair * COLUMNS;
            if rows.len() == ROWS && these.len() == COLUMNS {
                let mut sums = [[-0.0f64; COLUMNS]; ROWS];
                for k in 0..width {
                    let b: [f64; COLUMNS] = std::array::from_fn(|q| these[q][k]);
                    for (r, sum) in sums.iter_mut().enumerate() {
                        let x = rows[r][k];
                        for q in 0..COLUMNS {
                            sum[q] += x * b[q];
                        }
                    }
                }
                for (r, sum) in sums.iter().enumerate() {
                    product[first + r][at..at + COLUMNS].copy_from_slice(sum);
                }
            } else {
                for (r, row) in rows.iter().enumerate() {
                    for (q, column) in these.iter().enumerate() {
                        product[first + r][at + q] = element(row, column);
                    }
                }
            }
        }
    }
    product
}

/// The inverse and the determinant by Gauss-Jordan elimination with partial pivoting; None
/// when the matrix is singular.
pub(crate) fn inverse(a: &Matrix) -> Option<(Matrix, f64)> {
    let n = a.len();
    let mut m: Matrix = a.clone();
    let mut inv: Matrix = (0..n)
        .map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect())
        .collect();
    let mut det = 1.0;
    let scale = a
        .iter()
        .flatten()
        .fold(0.0_f64, |s, v| s.max(v.abs()))
        .max(f64::MIN_POSITIVE);
    for col in 0..n {
        let pivot = (col..n).max_by(|&x, &y| m[x][col].abs().total_cmp(&m[y][col].abs()))?;
        if m[pivot][col].abs() <= 1e-13 * scale {
            return None;
        }
        if pivot != col {
            m.swap(pivot, col);
            inv.swap(pivot, col);
            det = -det;
        }
        let p = m[col][col];
        det *= p;
        for j in 0..n {
            m[col][j] /= p;
            inv[col][j] /= p;
        }
        for i in (0..n).filter(|&i| i != col) {
            let f = m[i][col];
            if f != 0.0 {
                subtract_pivot(&mut m, i, col, f);
                subtract_pivot(&mut inv, i, col, f);
            }
        }
    }
    Some((inv, det))
}

fn subtract_pivot(matrix: &mut Matrix, i: usize, col: usize, factor: f64) {
    let n = matrix.len();
    let [row, pivot] = matrix.get_disjoint_mut([i, col]).unwrap();
    let row = &mut row[..n];
    let pivot = &pivot[..n];
    let mut j = 0;
    while j < n {
        row[j] -= factor * pivot[j];
        j += 1;
    }
}

/// The inverse and determinant of a matrix whose rows have very different sizes, found on the
/// matrix with each row and column divided by the root of its diagonal (so a variable measured in
/// millions and one in millionths are judged by their correlation, not by their sizes); None when
/// singular or when a diagonal element is 0.
pub(crate) fn inverse_scaled(a: &Matrix) -> Option<(Matrix, f64)> {
    let d: Vec<f64> = (0..a.len()).map(|i| a[i][i].abs().sqrt()).collect();
    if d.iter().any(|v| *v == 0.0 || !v.is_finite()) {
        return None;
    }
    let scaled: Matrix = a
        .iter()
        .enumerate()
        .map(|(i, row)| {
            row.iter()
                .enumerate()
                .map(|(j, v)| v / (d[i] * d[j]))
                .collect()
        })
        .collect();
    let (inv, det) = inverse(&scaled)?;
    let inv = inv
        .iter()
        .enumerate()
        .map(|(i, row)| {
            row.iter()
                .enumerate()
                .map(|(j, v)| v / (d[i] * d[j]))
                .collect()
        })
        .collect();
    Some((inv, det * d.iter().map(|v| v * v).product::<f64>()))
}

/// The eigenvalues of a symmetric matrix in descending order, each with its unit eigenvector,
/// by Jacobi rotations. Compare each off-diagonal entry with its own diagonal pair
/// so a small block converges independently of the size of the rest of the matrix.
pub(crate) fn symmetric_eigen(a: &Matrix) -> Vec<(f64, Vec<f64>)> {
    let n = a.len();
    let tolerance = 1e-15;
    let mut m = a.clone();
    let mut v: Matrix = (0..n)
        .map(|i| (0..n).map(|j| f64::from(u8::from(i == j))).collect())
        .collect();
    for _ in 0..100 {
        let mut rotated = false;
        for p in 0..n {
            for q in p + 1..n {
                let apq = m[p][q];
                let (app, aqq) = (m[p][p], m[q][q]);
                let gap = aqq - app;
                // A tiny coupling can still rotate the vectors when the diagonals nearly tie.
                if apq == 0.0
                    || (apq.abs() <= tolerance * gap.abs()
                        && apq.abs() <= tolerance * app.abs().sqrt() * aqq.abs().sqrt())
                {
                    continue;
                }
                rotated = true;
                let t = if gap == 0.0 {
                    1.0
                } else {
                    // Form the tangent from the diagonal gap and off-diagonal entry
                    // in common units. Halve both if the gap itself exceeds the range.
                    let (gap, off) = if gap.is_finite() {
                        (gap, apq)
                    } else {
                        (aqq * 0.5 - app * 0.5, apq * 0.5)
                    };
                    let scale = gap.abs().max(off.abs());
                    let gap = gap / scale;
                    let off = 2.0 * (off / scale);
                    off / (gap + gap.hypot(off).copysign(gap))
                };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in (0..n).filter(|&k| k != p && k != q) {
                    let (mkp, mkq) = (m[k][p], m[k][q]);
                    m[k][p] = c * mkp - s * mkq;
                    m[k][q] = s * mkp + c * mkq;
                    m[p][k] = m[k][p];
                    m[q][k] = m[k][q];
                }
                let shift = t * apq;
                m[p][p] = app - shift;
                m[q][q] = aqq + shift;
                m[p][q] = 0.0;
                m[q][p] = 0.0;
                for row in v.iter_mut() {
                    let (vp, vq) = (row[p], row[q]);
                    row[p] = c * vp - s * vq;
                    row[q] = s * vp + c * vq;
                }
            }
        }
        if !rotated {
            break;
        }
    }
    let mut pairs: Vec<(f64, Vec<f64>)> = (0..n)
        .map(|i| (m[i][i], v.iter().map(|row| row[i]).collect()))
        .collect();
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The product as it was before the sums were worked out side by side: one finished
    /// before the next.
    fn multiply_one_sum_at_a_time(a: &Matrix, b: &Matrix) -> Matrix {
        let columns = transpose(b);
        a.iter()
            .map(|row| {
                columns
                    .iter()
                    .map(|column| row.iter().zip(column).map(|(x, y)| x * y).sum())
                    .collect()
            })
            .collect()
    }

    /// The sweep as it was, the pivot column left out of the loop of each row.
    fn sweep_leaving_the_pivot_column_out(m: &mut Matrix, k: usize) {
        let pivot = m[k][k];
        let row_k = m[k].clone();
        for (i, row) in m.iter_mut().enumerate() {
            if i == k {
                continue;
            }
            let factor = row[k];
            for (j, (value, above)) in row.iter_mut().zip(&row_k).enumerate() {
                if j != k {
                    *value -= factor * above / pivot;
                }
            }
            row[k] /= pivot;
        }
        for (i, value) in row_k.iter().enumerate() {
            if i != k {
                m[k][i] = value / -pivot;
            }
        }
        m[k][k] = 1.0 / pivot;
    }

    /// Numbers from a seed over a wide range, with some zeros, negative zeros and repeats.
    fn numbers(rows: usize, columns: usize, seed: u64) -> Matrix {
        let mut state = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let mut next = move || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            state >> 11
        };
        (0..rows)
            .map(|_| {
                (0..columns)
                    .map(|_| match next() % 11 {
                        0 => 0.0,
                        1 => -0.0,
                        2 => 1.0,
                        3 => ((next() % 5) as f64 - 2.0) * 1e-170,
                        4 => ((next() % 5) as f64 - 2.0) * 1e170,
                        _ => (next() as f64 / (1u64 << 53) as f64 - 0.5) * 1e3,
                    })
                    .collect()
            })
            .collect()
    }

    fn bits(m: &Matrix) -> Vec<Vec<u64>> {
        m.iter()
            .map(|row| row.iter().map(|v| v.to_bits()).collect())
            .collect()
    }

    /// Every element of the product has the bits the sum of its own terms has, whatever the
    /// shape (whole blocks of four rows by two columns and the edges that are not), with zeros
    /// of both signs, tiny and huge numbers, an infinity and a NaN.
    #[test]
    fn the_product_keeps_every_bit_of_each_sum() {
        for (r, k, c) in [
            (0, 3, 3),
            (3, 0, 4),
            (1, 1, 1),
            (4, 5, 2),
            (5, 7, 3),
            (8, 9, 4),
            (9, 13, 7),
            (17, 31, 10),
            (33, 40, 31),
            (64, 64, 64),
        ] {
            for seed in 0..3 {
                let mut a = numbers(r, k, seed);
                let mut b = numbers(k, c, seed + 100);
                if seed == 2 && r > 1 && k > 1 && c > 1 {
                    a[0][0] = f64::NAN;
                    a[1][1] = f64::INFINITY;
                    b[1][1] = 0.0;
                    b[0][c - 1] = f64::NEG_INFINITY;
                }
                assert_eq!(
                    bits(&multiply(&a, &b)),
                    bits(&multiply_one_sum_at_a_time(&a, &b)),
                    "{r}x{k}x{c} seed {seed}"
                );
            }
        }
        // rows of different lengths (the sum of a pair is as long as the shorter)
        let uneven: Matrix = vec![
            vec![1.0, 2.0, 3.0],
            vec![4.0, 5.0],
            vec![6.0; 3],
            vec![7.0; 3],
        ];
        let b = numbers(3, 4, 5);
        assert_eq!(
            bits(&multiply(&uneven, &b)),
            bits(&multiply_one_sum_at_a_time(&uneven, &b))
        );
    }

    /// The sweep leaves every element with the bits it had, on every pivot of a matrix and on
    /// matrices of all shapes of zero, tiny and huge numbers, an infinity and a NaN.
    #[test]
    fn the_sweep_keeps_every_bit() {
        for n in [1, 2, 3, 8, 17, 40] {
            for seed in 0..4 {
                let mut flat = numbers(n, n, seed);
                if seed == 3 && n > 2 {
                    flat[1][1] = f64::NAN;
                    flat[2][0] = f64::INFINITY;
                }
                let mut old = flat.clone();
                for k in (0..n).rev().chain(0..n) {
                    sweep(&mut flat, k);
                    sweep_leaving_the_pivot_column_out(&mut old, k);
                    assert_eq!(bits(&flat), bits(&old), "n {n} seed {seed} pivot {k}");
                }
            }
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn sweeping_gives_the_inverse_and_undoes_itself() {
        let r = vec![
            vec![1.0, 0.5, 0.3, 0.6],
            vec![0.5, 1.0, 0.2, 0.4],
            vec![0.3, 0.2, 1.0, 0.1],
            vec![0.6, 0.4, 0.1, 1.0],
        ];
        let mut m = r.clone();
        sweep(&mut m, 0);
        sweep(&mut m, 1);
        let (inv, _) = inverse(&vec![vec![1.0, 0.5], vec![0.5, 1.0]]).unwrap();
        for i in 0..2 {
            for j in 0..2 {
                assert!(close(m[i][j], inv[i][j]));
            }
        }
        // removing the first variable leaves the matrix swept on the second alone
        sweep(&mut m, 0);
        let mut only = r.clone();
        sweep(&mut only, 1);
        for i in 0..4 {
            for j in 0..4 {
                assert!(close(m[i][j], only[i][j]), "{i} {j}");
            }
        }
        // 1 - R squared of the last on the first two: 1 - b' r
        let mut full = r.clone();
        sweep(&mut full, 0);
        sweep(&mut full, 1);
        let beta = [full[3][0], full[3][1]];
        assert!(close(full[3][3], 1.0 - beta[0] * 0.6 - beta[1] * 0.4));
    }

    #[test]
    fn inverse_and_determinant() {
        let a = vec![vec![4.0, 2.0], vec![2.0, 3.0]];
        let (inv, det) = inverse(&a).unwrap();
        assert!(close(det, 8.0));
        assert!(close(inv[0][0], 3.0 / 8.0) && close(inv[0][1], -0.25));
        assert!(inverse(&vec![vec![1.0, 2.0], vec![2.0, 4.0]]).is_none());
    }

    #[test]
    fn inverse_after_a_row_swap() {
        let a = vec![
            vec![0.0, 2.0, 1.0],
            vec![4.0, 2.0, 0.0],
            vec![0.0, 0.0, 2.0],
        ];
        let (inv, det) = inverse(&a).unwrap();
        assert_eq!(det, -16.0);
        assert_eq!(inv[0], [-0.25, 0.25, 0.125]);
        assert_eq!(inv[1], [0.5, 0.0, -0.25]);
        assert_eq!(inv[2], [0.0, 0.0, 0.5]);
    }

    #[test]
    fn eigenvalues_of_a_symmetric_matrix() {
        let a = vec![
            vec![2.0, 1.0, 0.0],
            vec![1.0, 2.0, 0.0],
            vec![0.0, 0.0, 5.0],
        ];
        let pairs = symmetric_eigen(&a);
        let values: Vec<f64> = pairs.iter().map(|p| p.0).collect();
        assert!(close(values[0], 5.0) && close(values[1], 3.0) && close(values[2], 1.0));
        let v = &pairs[1].1;
        assert!(close(v[0].abs(), 0.5_f64.sqrt()) && close(v[0], v[1]));
    }

    #[test]
    fn eigenvalues_resolve_a_small_block_beside_a_large_one() {
        let a = vec![
            vec![1e16, 0.0, 0.0],
            vec![0.0, 1.0, 0.9],
            vec![0.0, 0.9, 1.0],
        ];
        let pairs = symmetric_eigen(&a);
        assert_eq!(pairs[0], (1e16, vec![1.0, 0.0, 0.0]));
        assert!(close(pairs[1].0, 1.9) && close(pairs[2].0, 0.1));
        let s = 0.5_f64.sqrt();
        assert!(close(pairs[1].1[1], s) && close(pairs[1].1[2], s));
        assert!(close(pairs[2].1[1], s) && close(pairs[2].1[2], -s));
    }

    #[test]
    fn eigenvectors_resolve_small_couplings_between_nearby_diagonals() {
        let u = f64::EPSILON;
        let s = 0.5_f64.sqrt();
        let r = 1.0 / 5.0_f64.sqrt();
        // The small blocks have equal diagonals or a diagonal gap of 3u
        // and coupling of 2u, which give an eigenvalue gap of 5u.
        for (diagonal, coupling, high, low, x, y) in [
            (1.0, 9e-16, 1.0 + 9e-16, 1.0 - 9e-16, s, s),
            (1.0 + 3.0 * u, 2.0 * u, 1.0 + 4.0 * u, 1.0 - u, r, 2.0 * r),
        ] {
            let a = vec![
                vec![1.0, coupling, 0.0, 0.0],
                vec![coupling, diagonal, 0.0, 0.0],
                vec![0.0, 0.0, 2.0, 0.1],
                vec![0.0, 0.0, 0.1, 2.0],
            ];
            let pairs = symmetric_eigen(&a);
            assert_eq!([pairs[2].0, pairs[3].0], [high, low]);
            assert!(close(pairs[2].1[0], x) && close(pairs[2].1[1], y));
            assert!(close(pairs[3].1[0], y) && close(pairs[3].1[1], -x));
        }
    }

    #[test]
    fn eigenvalues_keep_their_relative_accuracy_at_extreme_scales() {
        for scale in [1e154, 1e-170] {
            let a = vec![vec![2.0 * scale, scale], vec![scale, 2.0 * scale]];
            let pairs = symmetric_eigen(&a);
            assert!(close(pairs[0].0 / scale, 3.0));
            assert!(close(pairs[1].0 / scale, 1.0));
        }
    }

    #[test]
    fn jacobi_angle_handles_an_overflowing_gap_and_a_tiny_rotation() {
        let a = vec![vec![-1.2e308, 6e307], vec![6e307, 1.2e308]];
        let pairs = symmetric_eigen(&a);
        let magnitude = 1.2_f64.hypot(0.6);
        assert!(close(pairs[0].0 / 1e308, magnitude));
        assert!(close(pairs[1].0 / 1e308, -magnitude));

        let a = vec![vec![1e154, 1e-23], vec![1e-23, 0.0]];
        let pairs = symmetric_eigen(&a);
        assert!(close(pairs[1].0 / -1e-200, 1.0));
        assert!(close(pairs[0].1[1] / 1e-177, 1.0));
    }

    #[test]
    fn eigenvalues_include_zero_for_a_singular_matrix() {
        let a = vec![vec![4.0, -2.0], vec![-2.0, 1.0]];
        let pairs = symmetric_eigen(&a);
        assert!(close(pairs[0].0, 5.0) && close(pairs[1].0, 0.0));
        assert!(close(2.0 * pairs[1].1[0], pairs[1].1[1]));
    }
}

#[cfg(test)]
mod bit_tests {
    use super::{Matrix, multiply, sweep};

    /// The product and the sweep as they were written first, an element at a time.
    fn multiply_by_element(a: &Matrix, b: &Matrix) -> Matrix {
        let inner = b.len();
        let cols = b.first().map_or(0, Vec::len);
        a.iter()
            .map(|row| {
                (0..cols)
                    .map(|j| (0..inner).map(|k| row[k] * b[k][j]).sum())
                    .collect()
            })
            .collect()
    }

    fn sweep_by_element(m: &mut Matrix, k: usize) {
        let pivot = m[k][k];
        let n = m.len();
        for i in (0..n).filter(|&i| i != k) {
            for j in (0..n).filter(|&j| j != k) {
                m[i][j] -= m[i][k] * m[k][j] / pivot;
            }
        }
        for i in (0..n).filter(|&i| i != k) {
            m[i][k] /= pivot;
            m[k][i] /= -pivot;
        }
        m[k][k] = 1.0 / pivot;
    }

    /// Numbers of every size, from a fixed recurrence.
    fn matrix(rows: usize, cols: usize, seed: u64) -> Matrix {
        let mut state = seed;
        (0..rows)
            .map(|_| {
                (0..cols)
                    .map(|_| {
                        state = state
                            .wrapping_mul(6364136223846793005)
                            .wrapping_add(1442695040888963407);
                        ((state >> 11) as f64 / (1u64 << 53) as f64 - 0.5)
                            * 10f64.powi((state % 9) as i32 - 4)
                    })
                    .collect()
            })
            .collect()
    }

    fn same_bits(a: &Matrix, b: &Matrix) {
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b) {
            let (x, y): (Vec<u64>, Vec<u64>) = (
                x.iter().map(|v| v.to_bits()).collect(),
                y.iter().map(|v| v.to_bits()).collect(),
            );
            assert_eq!(x, y);
        }
    }

    #[test]
    fn the_product_has_the_bits_of_the_element_by_element_product() {
        for (r, i, c) in [(1, 1, 1), (3, 5, 4), (17, 9, 23), (40, 40, 40), (7, 30, 2)] {
            let (a, b) = (matrix(r, i, 3), matrix(i, c, 5));
            same_bits(&multiply(&a, &b), &multiply_by_element(&a, &b));
        }
        assert!(multiply(&Vec::new(), &Vec::new()).is_empty());
    }

    #[test]
    fn the_sweep_has_the_bits_of_the_element_by_element_sweep() {
        for n in [1, 2, 5, 31] {
            let mut by_rows = matrix(n, n, 11);
            let mut by_element = by_rows.clone();
            for k in (0..n).step_by(2).chain(0..n) {
                sweep(&mut by_rows, k);
                sweep_by_element(&mut by_element, k);
                same_bits(&by_rows, &by_element);
            }
        }
    }
}
