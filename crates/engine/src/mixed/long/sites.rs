use super::{Scaled, coordinate_order, line_gap, on_line};

/// Positions in the subject, with the line in coordinate order and the extra case separate.
pub(in crate::mixed) fn layout(coords: &[Vec<f64>], cases: &[usize]) -> Option<super::Layout> {
    if on_line(coords, cases) {
        return Some((coordinate_order(coords, cases), None));
    }

    // Any line covering all but one case must contain two vertices of this triangle.
    let first = cases[0];
    let b = cases.iter().position(|&i| coords[i] != coords[first])?;
    let c = (b + 1..cases.len()).find(|&i| !on_line(coords, &[first, cases[b], cases[i]]))?;
    for extra in [c, b, 0] {
        let mut line = cases.to_vec();
        line.remove(extra);
        if !on_line(coords, &line) {
            continue;
        }
        let mut order = coordinate_order(coords, &line);
        // Keep the first occurrence as the anchor for coincident measurements.
        for ties in order.chunk_by_mut(|&i, &j| coords[line[i]] == coords[line[j]]) {
            ties.sort_unstable();
        }
        for i in &mut order {
            *i += usize::from(*i >= extra);
        }
        return Some((order, Some(extra)));
    }
    None
}

/// All measurements at one position have the same nearest distinct neighbor.
pub(in crate::mixed) fn nearest(
    coords: &[Vec<f64>],
    cases: &[usize],
    (order, extra): &super::Layout,
    unit: f64,
    near: &mut Vec<f64>,
) {
    let at = |i: usize| &coords[cases[i]];
    let gap = |i, j| (line_gap(at(i), at(j)) / Scaled::new(unit)).value(0);
    let mut left = None;
    let mut closest = f64::INFINITY;
    let mut runs = order.chunk_by(|&i, &j| at(i) == at(j)).peekable();
    while let Some(run) = runs.next() {
        let right = runs.peek().map(|next| gap(run[0], next[0]));
        let across = extra.map(|i| gap(run[0], i));
        if let Some(d) = across {
            closest = closest.min(d);
        }
        if let Some(d) = left.into_iter().chain(right).chain(across).reduce(f64::min) {
            near.extend(std::iter::repeat_n(d, run.len()));
        }
        left = right;
    }
    if extra.is_some() {
        near.push(closest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_extra_measurement_in_any_position_keeps_local_indices_and_ties() {
        let coords = [
            vec![8.0, 9.0, -12.0],
            vec![8.0, 0.0, 0.0],
            vec![8.0, 3.0, -4.0],
            vec![8.0, -0.0, 0.0],
            vec![8.0, 3.0, -4_f64.next_up()],
        ];
        for extra in 0..=4 {
            let mut cases = vec![3, 1, 0, 2];
            cases.insert(extra, 4);
            let (order, point) = layout(&coords, &cases).unwrap();
            assert_eq!(point, Some(extra));
            assert_eq!(
                order.iter().map(|&i| cases[i]).collect::<Vec<_>>(),
                [3, 1, 2, 0]
            );
        }
    }

    #[test]
    fn repeated_off_line_measurements_cannot_share_the_extra_case() {
        let tiny = f64::from_bits(1);
        let mut coords = [-f64::MAX, 0.0, f64::MAX, tiny, tiny].map(|x| vec![x, -x]);
        let cases = [0, 1, 2, 3, 4];
        assert_eq!(layout(&coords, &cases).unwrap().1, None);
        coords[3][1] = 0.0;
        assert_eq!(layout(&coords, &cases).unwrap().1, Some(3));
        coords[4][1] = 0.0;
        assert!(layout(&coords, &cases).is_none());
    }

    #[test]
    fn nearest_counts_ties_and_the_extra_case_in_working_units() {
        let coords = [
            vec![12.0, 0.0],
            vec![0.0, 3.0],
            vec![4.0, 0.0],
            vec![0.0, -0.0],
            vec![0.0, 0.0],
        ];
        let cases = [2, 4, 1, 0, 3];
        let line = layout(&coords, &cases).unwrap();
        let mut near = vec![17.0];
        nearest(&coords, &cases, &line, 2.0, &mut near);
        assert_eq!(near, [17.0, 1.5, 1.5, 2.0, 4.0, 1.5]);
    }
}
