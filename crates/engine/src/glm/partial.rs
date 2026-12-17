//! Type I and II comparisons of partial GLM designs. Pivot selection stays in Fit::sweep.
//! A later centering parent can change the pivots of earlier columns, so even a positive
//! difference of ranks does not establish that the models are nested.

use super::{Data, Effect, Fit, Matrix, design_row, remove_projections};

pub(super) struct Selection {
    kept: Vec<usize>,
    swept: Vec<bool>,
}

impl Selection {
    pub(super) fn new(fit: &Fit, order: &[usize]) -> Self {
        let (_, swept) = fit.sweep(order);
        let kept = order.iter().copied().filter(|&j| swept[j]).collect();
        Self { kept, swept }
    }

    fn loose(&self, fit: &Fit) -> bool {
        fit.centred.as_ref().is_some_and(|c| {
            self.kept
                .iter()
                .any(|&j| c.centre[j].is_some_and(|(p, _)| !self.swept[p]))
        })
    }
}

fn working_row(fit: &Fit, data: &Data, i: usize) -> Vec<f64> {
    let mut row = design_row(data, &fit.effects, i);
    if let Some(c) = &fit.centred {
        for (j, centre) in c.centre.iter().enumerate() {
            if let Some((parent, mean)) = *centre {
                row[j] -= mean * row[parent];
            }
        }
    }
    row.extend(data.y[i].iter().zip(&fit.shift).map(|(y, s)| y - s));
    row
}

/// Accumulate X'WY once for all comparisons. Two cases can cancel within
/// a cell but differ in their slope, so preserve the rounding remainder
/// of each weighted product as well as that of the sum.
fn response_products(fit: &Fit, data: &Data) -> Matrix {
    let mut products = vec![vec![0.0; fit.r]; fit.p];
    let mut corrections = products.clone();
    for i in (0..data.rows()).filter(|&i| data.w(i) > 0.0) {
        let w = data.w(i);
        let row = working_row(fit, data, i);
        let (x, y) = row.split_at(fit.p);
        for (j, &a) in x.iter().enumerate() {
            if a == 0.0 {
                continue;
            }
            let wa = w * a;
            let remainder = w.mul_add(a, -wa);
            for (k, &b) in y.iter().enumerate() {
                let product = wa * b;
                let old = products[j][k];
                let sum = old + product;
                let part = sum - old;
                corrections[j][k] += remainder * b
                    + wa.mul_add(b, -product)
                    + ((old - (sum - part)) + (product - part));
                products[j][k] = sum;
            }
        }
    }
    for (row, correction) in products.iter_mut().zip(corrections) {
        for (v, c) in row.iter_mut().zip(correction) {
            *v += c;
        }
    }
    products
}

/// Squared length of the full fitted projection for one dependent.
/// With an intercept, subtract each working column's weighted mean so
/// neither the constant coefficient nor the response shift enters the sum.
pub(super) fn model_ss(fit: &Fit, data: &Data, intercept: bool) -> f64 {
    let (b, g) = fit.working_model();
    let gram = fit.centred.as_ref().map_or(&fit.zwz, |c| &c.zwz);
    // The sweep used the response row of the Gram matrix. Apply just
    // the correction to those products through the retained inverse.
    let products = response_products(fit, data);
    let retained = (0..fit.p).filter(|&j| !fit.redundant[j]);
    let corrections: Vec<_> = retained
        .clone()
        .map(|j| (j, products[j][0] - gram[fit.p][j]))
        .filter(|&(_, delta)| delta != 0.0)
        .collect();
    let terms: Vec<_> = retained
        .filter(|&j| !intercept || j != 0)
        .map(|j| {
            let change: f64 = corrections.iter().map(|&(k, delta)| g[j][k] * delta).sum();
            let coefficient = b[j][0] + change;
            let mean = if intercept {
                gram[0][j] / gram[0][0]
            } else {
                0.0
            };
            (j, coefficient, mean)
        })
        .collect();
    let ss: f64 = (0..data.rows())
        .filter(|&i| data.w(i) > 0.0)
        .map(|i| {
            let row = working_row(fit, data, i);
            let fitted: f64 = terms.iter().map(|&(j, b, mean)| (row[j] - mean) * b).sum();
            data.w(i) * fitted * fitted
        })
        .sum();
    if ss.is_finite() {
        return ss;
    }
    // A tiny retained pivot can have an unrepresentable inverse even
    // when the response projection is finite. Use the same pivots directly.
    let kept: Vec<_> = (0..fit.p).filter(|&j| !fit.redundant[j]).collect();
    pivot_sscp(fit, &products, &kept, usize::from(intercept))[0][0]
}

/// The product can exceed the floating-point range even when the update
/// is finite. Share the pivot between the two factors in that case.
pub(super) fn sweep_product(a: f64, b: f64, pivot: f64) -> f64 {
    let product = a * b;
    if product.is_normal() || a == 0.0 || b == 0.0 {
        product / pivot
    } else {
        let norm = pivot.sqrt();
        (a / norm) * (b / norm)
    }
}

/// With an unchanged prefix and all centering parents present, the selected
/// columns have the same span in the working basis. Replay just the trailing
/// updates of their sweep, with no second pivot test. Each added pivot gives
/// one response projection, even when subtracting the two error matrices
/// would lose the entire effect.
fn pivot_sscp(fit: &Fit, products: &Matrix, kept: &[usize], prefix: usize) -> Matrix {
    let gram = fit.centred.as_ref().map_or(&fit.zwz, |c| &c.zwz);
    let mut rows: Matrix = kept
        .iter()
        .map(|&j| {
            kept.iter()
                .map(|&k| gram[j][k])
                .chain(products[j].iter().copied())
                .collect()
        })
        .collect();
    let mut ss = vec![vec![0.0; fit.r]; fit.r];
    for (i, &column) in kept.iter().enumerate() {
        let (done, rest) = rows.split_at_mut(i + 1);
        let pivot = &mut done[i];
        let size = pivot[i];
        for row in rest {
            let factor = row[i];
            if factor != 0.0 {
                // Replay the design with the arithmetic that selected its pivots.
                let (design, response) = row.split_at_mut(kept.len());
                for (v, &a) in design[i + 1..].iter_mut().zip(&pivot[i + 1..]) {
                    *v -= factor * a / size;
                }
                for (v, &a) in response.iter_mut().zip(&pivot[kept.len()..]) {
                    *v -= sweep_product(factor, a, size);
                }
            }
        }
        if i >= prefix {
            let norm = size.sqrt();
            let projection = &mut pivot[kept.len()..];
            for (v, &shift) in projection.iter_mut().zip(&fit.shift) {
                *v /= norm;
                if column == 0 {
                    *v = shift.mul_add(norm, *v);
                }
            }
            for (row, &a) in ss.iter_mut().zip(projection.iter()) {
                for (value, &b) in row.iter_mut().zip(projection.iter()) {
                    *value += a * b;
                }
            }
        }
    }
    ss
}

/// Compact coordinates from streaming Givens rotations of sqrt(W) [X_centered, Y].
/// Only design columns determine the rotations. No pivot is skipped for being small.
struct Coordinates {
    columns: Matrix,
    tolerance: f64,
}

impl Coordinates {
    fn new(fit: &Fit, data: &Data) -> Self {
        let p = fit.p;
        let mut columns = vec![vec![0.0; p]; p + fit.r];
        let mut rows = 0;
        for i in (0..data.rows()).filter(|&i| data.w(i) > 0.0) {
            rows += 1;
            let mut row = working_row(fit, data, i);
            let weight = data.w(i).sqrt();
            for v in &mut row {
                *v *= weight;
            }
            for k in 0..p {
                if row[k] == 0.0 {
                    continue;
                }
                let a: f64 = columns[k][k];
                let r = a.hypot(row[k]);
                let (cos, sin) = (a / r, row[k] / r);
                columns[k][k] = r;
                for j in k + 1..row.len() {
                    let x = columns[j][k];
                    columns[j][k] = cos.mul_add(x, sin * row[j]);
                    row[j] = cos.mul_add(row[j], -sin * x);
                }
            }
        }
        Self {
            columns,
            tolerance: f64::EPSILON * (rows + p) as f64,
        }
    }

    fn raw(&self, fit: &Fit, j: usize) -> Vec<f64> {
        let mut v = self.columns[j].clone();
        if let Some((p, mean)) = fit.centred.as_ref().and_then(|c| c.centre[j]) {
            for (x, &a) in v.iter_mut().zip(&self.columns[p]) {
                *x = mean.mul_add(a, *x);
            }
        }
        v
    }

    // When the selected indicators span unity, a complete block of group slopes
    // can be nearly dependent on their sum. Replace one loose slope by the sum of
    // loose slopes minus a common offset on their groups. Those indicators sum to
    // unity minus the already selected parents, so the raw span is unchanged.
    fn slope_sums(&self, fit: &Fit, selection: &Selection) -> Vec<Option<Vec<f64>>> {
        let mut sums = vec![None; fit.p];
        let Some(c) = &fit.centred else {
            return sums;
        };
        let complete = |e: &Effect| e.range().all(|j| selection.swept[j]);
        if !fit
            .effects
            .iter()
            .any(|e| e.covariates.is_empty() && complete(e))
        {
            return sums;
        }
        for e in &fit.effects {
            if e.factors.is_empty() || e.covariates.len() != 1 || !complete(e) {
                continue;
            }
            // Overall centering uses the intercept for every column. Only the
            // distinct cell parents of a naturally centered block partition unity.
            if !e
                .range()
                .all(|j| c.centre[j].is_some_and(|(p, _)| p != 0 || !fit.effects[0].is_intercept()))
            {
                continue;
            }
            let loose = e.range().filter_map(|j| {
                let (p, mean) = c.centre[j]?;
                (!selection.swept[p]).then_some((j, p, mean))
            });
            let Some((last, _, offset)) = loose.clone().next_back() else {
                continue;
            };
            let mut sum = vec![0.0; fit.p];
            for (j, p, mean) in loose {
                for (i, a) in sum.iter_mut().enumerate() {
                    *a += (mean - offset).mul_add(self.columns[p][i], self.columns[j][i]);
                }
            }
            sums[last] = Some(sum);
        }
        sums
    }

    fn basis(&self, fit: &Fit, selection: &Selection) -> Result<Basis, &'static str> {
        let mut basis = Basis::default();
        let mut sums = self.slope_sums(fit, selection);
        for &j in &selection.kept {
            // Centering within the selected span is an invertible change of basis.
            let v = sums[j].take().unwrap_or_else(|| {
                match fit.centred.as_ref().and_then(|c| c.centre[j]) {
                    Some((p, _)) if selection.swept[p] => self.columns[j].clone(),
                    _ => self.raw(fit, j),
                }
            });
            if !basis.add(v, self.tolerance)? {
                return Err("a selected direction could not be recovered");
            }
        }
        Ok(basis)
    }

    fn hypothesis(
        &self,
        fit: &Fit,
        before: &Selection,
        after: &Selection,
        effect: &Effect,
        gain: usize,
        changed: bool,
    ) -> Result<Matrix, &'static str> {
        let mut smaller = self.basis(fit, before)?;
        let larger = self.basis(fit, after)?;
        if changed && !larger.contains(&smaller) {
            return Err("the larger design does not contain the earlier selected space");
        }
        if gain == 0 {
            return Ok(vec![vec![0.0; fit.r]; fit.r]);
        }
        // For nested spaces H is the Gram matrix of P_after (I - P_before) Y.
        let mut added = Vec::new();
        for j in 0..fit.r {
            let mut y = self.columns[fit.p + j].clone();
            if !before.swept[0] && fit.shift[j] != 0.0 {
                for (v, &a) in y.iter_mut().zip(&self.columns[0]) {
                    *v = fit.shift[j].mul_add(a, *v);
                }
            }
            remove_projections(&mut y, &smaller.q);
            added.push(larger.q.iter().map(|q| dot(q, &y)).collect::<Vec<_>>());
        }
        if changed {
            // The additional span must be available from the tested columns themselves.
            // These may be aliased, so check the span without requiring every column.
            for j in effect.range() {
                smaller.add(self.raw(fit, j), self.tolerance)?;
            }
            if !smaller.contains(&larger) {
                return Err("the tested columns do not account for the added directions");
            }
        }
        Ok(added
            .iter()
            .map(|a| added.iter().map(|b| dot(a, b)).collect())
            .collect())
    }
}

fn dot(x: &[f64], y: &[f64]) -> f64 {
    x.iter().zip(y).map(|(a, b)| a * b).sum()
}

fn norm(x: &[f64]) -> f64 {
    x.iter().fold(0.0_f64, |sum, &a| sum.hypot(a))
}

#[derive(Default)]
struct Basis {
    q: Matrix,
    errors: Vec<f64>,
}

impl Basis {
    // Propagate only the uncertainty of directions used in this projection. A distant
    // nearly dependent column must not hide a missing direction in another block.
    fn residual(&self, v: &mut [f64], mut error: f64) -> (f64, f64) {
        for _ in 0..2 {
            for (q, &bound) in self.q.iter().zip(&self.errors) {
                let coefficient = dot(q, v);
                error += coefficient.abs() * bound;
                for (a, &b) in v.iter_mut().zip(q) {
                    *a = (-coefficient).mul_add(b, *a);
                }
            }
        }
        (norm(v), error)
    }

    fn add(&mut self, mut v: Vec<f64>, tolerance: f64) -> Result<bool, &'static str> {
        let length = norm(&v);
        if length == 0.0 {
            return Ok(false);
        }
        for a in &mut v {
            *a /= length;
        }
        let (size, error) = self.residual(&mut v, tolerance);
        if !size.is_finite() || !error.is_finite() || error >= 1.0 {
            return Err("rounding uncertainty prevents recovery of the selected space");
        }
        if size <= error {
            return Ok(false);
        }
        for a in &mut v {
            *a /= size;
        }
        self.q.push(v);
        self.errors.push(error / size);
        Ok(true)
    }

    fn contains(&self, other: &Self) -> bool {
        other.q.iter().zip(&other.errors).all(|(q, &bound)| {
            let (size, error) = self.residual(&mut q.clone(), bound);
            error < 1.0 && size <= error
        })
    }
}

/// A cross-product and the low part lost when rounding it to f64.
#[derive(Clone, Copy, Default)]
struct Product(f64, f64);

impl Product {
    fn new(x: f64) -> Self {
        Self(x, 0.0)
    }

    fn parts(a: f64, b: f64) -> Self {
        let sum = a + b;
        let part = sum - a;
        Self(sum, (a - (sum - part)) + (b - part))
    }

    fn plus(self, rhs: Self) -> Self {
        let sum = Self::parts(self.0, rhs.0);
        Self::parts(sum.0, sum.1 + (self.1 + rhs.1))
    }

    fn minus(self, rhs: Self) -> Self {
        self.plus(Self(-rhs.0, -rhs.1))
    }

    fn times(self, rhs: Self) -> Self {
        let product = self.0 * rhs.0;
        let error = self.0.mul_add(rhs.0, -product);
        Self::parts(product, error + (self.0 * rhs.1 + self.1 * rhs.0))
    }

    fn quotient(self, rhs: Self) -> Self {
        let q = self.0 / rhs.0;
        let remainder = self.minus(rhs.times(Self::new(q)));
        Self::parts(q, remainder.0 / rhs.0)
    }
}

pub(super) struct Comparisons<'a> {
    fit: &'a Fit,
    data: &'a Data,
    coordinates: std::cell::OnceCell<Coordinates>,
    products: std::cell::OnceCell<Matrix>,
    full: std::cell::OnceCell<Result<Basis, &'static str>>,
}

impl<'a> Comparisons<'a> {
    pub(super) fn new(fit: &'a Fit, data: &'a Data) -> Self {
        Self {
            fit,
            data,
            coordinates: std::cell::OnceCell::new(),
            products: std::cell::OnceCell::new(),
            full: std::cell::OnceCell::new(),
        }
    }

    pub(super) fn compatible(
        &self,
        before: &Selection,
        after: &Selection,
        e: usize,
        warnings: &mut Vec<String>,
    ) -> bool {
        let label = &self.fit.effects[e].label;
        match self.outside_full(before, after) {
            Ok(true) => {
                warnings.push(format!(
                    "GLM cannot use the automatic hypothesis for {label} because an added direction lies outside the retained full model. The partial comparison remains available."
                ));
                return false;
            }
            Ok(false) => {}
            Err(reason) => warnings.push(format!(
                "GLM could not verify the full-model hypothesis for {label} because {reason}."
            )),
        }
        true
    }

    pub(super) fn automatic(
        &self,
        before: &Selection,
        after: &Selection,
        e: usize,
        sstype: u8,
        warnings: &mut Vec<String>,
    ) -> Matrix {
        let label = &self.fit.effects[e].label;
        let l = if sstype == 1 {
            self.fit.type1(e)
        } else {
            self.fit.type2(e)
        };
        if l.iter().any(|row| !self.fit.automatic_estimable(row)) {
            if let Some(precise) = self.precise_rows(before, after) {
                return precise;
            }
            warnings.push(format!(
                "GLM could not reproduce the automatic contrast for {label} at working precision."
            ));
        }
        l
    }

    /// For nested partial fits, (I - P_before) Q_after spans exactly the
    /// added directions. Only those directions must belong to the full fit.
    /// An adjustment outside the full fit need not invalidate the test.
    fn outside_full(&self, before: &Selection, after: &Selection) -> Result<bool, &'static str> {
        let fit = self.fit;
        if after.kept.iter().all(|&j| !fit.redundant[j])
            || fit.type2_spans(
                &fit.redundant.iter().map(|&r| !r).collect::<Vec<_>>(),
                &after.swept,
            )
        {
            return Ok(false);
        }
        let coords = self
            .coordinates
            .get_or_init(|| Coordinates::new(fit, self.data));
        let full = self
            .full
            .get_or_init(|| {
                // Use the fitted coordinates for all retained columns, including
                // slopes whose centering parent is a sum of retained indicators.
                let mut basis = Basis::default();
                for j in (0..fit.p).filter(|&j| !fit.redundant[j]) {
                    if !basis.add(coords.columns[j].clone(), coords.tolerance)? {
                        return Err("a retained full-model direction could not be recovered");
                    }
                }
                Ok(basis)
            })
            .as_ref()
            .map_err(|&reason| reason)?;
        let smaller = coords.basis(fit, before)?;
        let larger = coords.basis(fit, after)?;
        for (mut v, bound) in larger.q.into_iter().zip(larger.errors) {
            let (size, error) = smaller.residual(&mut v, bound);
            if !size.is_finite() || !error.is_finite() || error >= 1.0 {
                return Err("rounding uncertainty prevents checking the added directions");
            }
            if size <= error {
                continue;
            }
            // Both the vector and its uncertainty still have the scale
            // of the original unit column. Propagate that bound through
            // the full basis before comparing the two norms.
            let (outside, error) = full.residual(&mut v, error);
            if !outside.is_finite() || !error.is_finite() || error >= 1.0 {
                return Err("rounding uncertainty prevents checking the added directions");
            }
            if outside > error {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Recompute X_added' W (I - P_before) X with compensated products
    /// if a compatible row has lost digits. A one-ulp error in a cell
    /// coefficient can be multiplied by a large aliased slope during
    /// estimability checks. Use only the already selected partial pivots.
    fn precise_rows(&self, before: &Selection, after: &Selection) -> Option<Matrix> {
        if !after.kept.starts_with(&before.kept) {
            return None;
        }
        let mut rows = vec![vec![Product::default(); self.fit.p]; after.kept.len()];
        for i in 0..self.data.rows() {
            let w = self.data.w(i);
            if w > 0.0 {
                let x = self.fit.row(self.data, i);
                for (&j, row) in after.kept.iter().zip(&mut rows) {
                    let a = Product::new(w).times(Product::new(x[j]));
                    for (entry, &b) in row.iter_mut().zip(&x) {
                        *entry = entry.plus(a.times(Product::new(b)));
                    }
                }
            }
        }
        for (i, &j) in before.kept.iter().enumerate() {
            let (done, rest) = rows.split_at_mut(i + 1);
            let pivot = &done[i];
            if pivot[j].0 <= 0.0 {
                return None;
            }
            for row in rest {
                let multiplier = row[j].quotient(pivot[j]);
                for (value, &term) in row.iter_mut().zip(pivot) {
                    *value = value.minus(multiplier.times(term));
                }
                row[j] = Product::default();
            }
        }
        rows.iter()
            .zip(&after.kept)
            .skip(before.kept.len())
            .map(|(row, &j)| {
                let diagonal = row[j];
                if !diagonal.0.is_finite() || diagonal.0 <= 0.0 {
                    return None;
                }
                let l: Vec<_> = row.iter().map(|v| v.0).collect();
                if self.fit.automatic_estimable(&l) {
                    return Some(l);
                }
                // Unit coefficients on different free parameters give
                // equivalent contrasts but round differently in f64. Start
                // with the largest to avoid unnecessary magnification.
                let mut scales: Vec<_> = row
                    .iter()
                    .zip(&self.fit.redundant)
                    .filter_map(|(&value, &alias)| (!alias && value.0 != 0.0).then_some(value))
                    .collect();
                scales.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
                scales.into_iter().find_map(|scale| {
                    let unit: Vec<_> = row.iter().map(|v| v.quotient(scale).0).collect();
                    self.fit.automatic_estimable(&unit).then_some(unit)
                })
            })
            .collect()
    }

    fn compare(
        &self,
        before: &Selection,
        after: &Selection,
        effect: &Effect,
    ) -> Result<(Matrix, f64), &'static str> {
        let gain = after
            .kept
            .len()
            .checked_sub(before.kept.len())
            .ok_or("the selected rank decreased")?;
        if gain > effect.cells.len() {
            return Err("the rank gain exceeds the number of tested columns");
        }
        let changed = before.kept.iter().any(|&j| !after.swept[j])
            || after
                .kept
                .iter()
                .any(|&j| !before.swept[j] && !effect.range().contains(&j));
        let ss = if changed || before.loose(self.fit) || after.loose(self.fit) {
            self.coordinates
                .get_or_init(|| Coordinates::new(self.fit, self.data))
                .hypothesis(self.fit, before, after, effect, gain, changed)?
        } else if gain == 0 {
            vec![vec![0.0; self.fit.r]; self.fit.r]
        } else {
            let products = self
                .products
                .get_or_init(|| response_products(self.fit, self.data));
            pivot_sscp(self.fit, products, &after.kept, before.kept.len())
        };
        Ok((ss, gain as f64))
    }

    pub(super) fn test(
        &self,
        before: &Selection,
        after: &Selection,
        effect: &Effect,
        warnings: &mut Vec<String>,
    ) -> (Matrix, f64) {
        self.compare(before, after, effect).unwrap_or_else(|reason| {
            warnings.push(format!(
                "GLM cannot test {} (ranks {} to {}) because {reason}. Its comparison is unavailable.",
                effect.label, before.kept.len(), after.kept.len()
            ));
            (vec![vec![f64::NAN; self.fit.r]; self.fit.r], f64::NAN)
        })
    }
}
