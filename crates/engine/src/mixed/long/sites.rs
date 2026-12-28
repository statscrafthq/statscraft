use super::{Scaled, coordinate_order, line_gap, on_line};

const MAX_EXTRA: usize = 4;

// Any eligible line contains a pair among the first six distinct sites.
// With ten sites it must contain at least six, so two such lines would
// share at least two sites and coincide.
fn extra_sites(coords: &[Vec<f64>], cases: &[usize]) -> Option<Vec<usize>> {
    let mut sample: Vec<(usize, usize)> = Vec::new();
    let mut tail = cases.iter().copied();
    for i in tail.by_ref() {
        if let Some((_, n)) = sample.iter_mut().find(|(j, _)| coords[*j] == coords[i]) {
            *n += 1;
        } else {
            sample.push((i, 1));
            if sample.len() == 2 * MAX_EXTRA + 2 {
                break;
            }
        }
    }

    // For small sets prefer fewer off-line measurements on a tie. This
    // preserves the choice when a single case could be separated before.
    let prefix = &sample[..sample.len().min(MAX_EXTRA + 2)];
    let mut best = None;
    for (i, &(a, _)) in prefix.iter().enumerate() {
        for &(b, _) in &prefix[i + 1..] {
            let mut cost = (0, 0);
            for &(j, count) in &sample {
                if j != a && j != b && !on_line(coords, &[a, b, j]) {
                    cost.0 += 1;
                    cost.1 += count;
                    if cost.0 > MAX_EXTRA {
                        break;
                    }
                }
            }
            if cost.0 <= MAX_EXTRA && best.is_none_or(|(prev, _, _)| cost < prev) {
                best = Some((cost, a, b));
            }
        }
    }
    let (_, a, b) = best?;
    let mut sites = Vec::new();
    for i in sample.into_iter().map(|(i, _)| i).chain(tail) {
        if sites.iter().any(|&j| coords[j] == coords[i]) || on_line(coords, &[a, b, i]) {
            continue;
        }
        if sites.len() == MAX_EXTRA {
            return None;
        }
        sites.push(i);
    }
    Some(sites)
}

/// Local indices in coordinate order on the line, then grouped by extra site.
pub(in crate::mixed) fn layout(coords: &[Vec<f64>], cases: &[usize]) -> Option<super::Layout> {
    if on_line(coords, cases) {
        return Some((coordinate_order(coords, cases), Vec::new()));
    }
    let sites = extra_sites(coords, cases)?;
    let mut groups = vec![Vec::new(); sites.len()];
    let mut line = Vec::new();
    let mut local = Vec::new();
    for (i, &j) in cases.iter().enumerate() {
        if let Some(k) = sites.iter().position(|&s| coords[s] == coords[j]) {
            groups[k].push(i);
        } else {
            line.push(j);
            local.push(i);
        }
    }
    let mut order = coordinate_order(coords, &line);
    for ties in order.chunk_by_mut(|&i, &j| coords[line[i]] == coords[line[j]]) {
        ties.sort_unstable();
    }
    for i in &mut order {
        *i = local[*i];
    }
    Some((order, groups.into_iter().flatten().collect()))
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
    let groups: Vec<_> = extra.chunk_by(|&i, &j| at(i) == at(j)).collect();
    let mut closest = [f64::INFINITY; MAX_EXTRA];
    let mut left = None;
    let mut runs = order.chunk_by(|&i, &j| at(i) == at(j)).peekable();
    while let Some(run) = runs.next() {
        let right = runs.peek().map(|next| gap(run[0], next[0]));
        let across = groups.iter().zip(&mut closest).map(|(group, best)| {
            let d = gap(run[0], group[0]);
            *best = best.min(d);
            d
        });
        if let Some(d) = left.into_iter().chain(right).chain(across).reduce(f64::min) {
            near.extend(std::iter::repeat_n(d, run.len()));
        }
        left = right;
    }
    for (i, group) in groups.iter().enumerate() {
        for (j, other) in groups.iter().enumerate().take(i) {
            let d = gap(group[0], other[0]);
            closest[i] = closest[i].min(d);
            closest[j] = closest[j].min(d);
        }
    }
    for (group, d) in groups.iter().zip(closest) {
        near.extend(std::iter::repeat_n(d, group.len()));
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
            assert_eq!(point, [extra]);
            assert_eq!(
                order.iter().map(|&i| cases[i]).collect::<Vec<_>>(),
                [3, 1, 2, 0]
            );
        }
    }

    #[test]
    fn subnormal_bend_and_signed_zero_keep_exact_site_membership() {
        let tiny = f64::from_bits(1);
        let mut coords = [-f64::MAX, 0.0, f64::MAX, tiny, tiny].map(|x| vec![x, -x]);
        let cases = [0, 1, 2, 3, 4];
        assert!(layout(&coords, &cases).unwrap().1.is_empty());
        coords[3][1] = 0.0;
        assert_eq!(layout(&coords, &cases).unwrap().1, [3]);
        coords[4][1] = -0.0;
        assert_eq!(layout(&coords, &cases).unwrap().1, [3, 4]);
    }

    #[test]
    fn a_triangle_still_separates_a_single_case_when_possible() {
        let coords = [vec![0.0, 0.0], vec![0.0, 5.0], vec![1.0, 1.0]];
        for (cases, extra) in [([0, 1, 2, 2], 1), ([0, 1, 2, 1], 2), ([0, 1, 1, 2], 3)] {
            assert_eq!(layout(&coords, &cases).unwrap().1, [extra]);
        }
    }

    #[test]
    fn four_extra_sites_in_every_prefix_order_keep_all_ties_and_distances() {
        fn check(coords: &[Vec<f64>], cases: &mut [usize], k: usize) {
            if k < 6 {
                for i in k..6 {
                    cases.swap(i, k);
                    check(coords, cases, k + 1);
                    cases.swap(i, k);
                }
                return;
            }
            let cases = &*cases;
            let line = layout(coords, cases).unwrap();
            let (order, extra) = &line;
            assert_eq!(
                order.iter().map(|&i| cases[i]).collect::<Vec<_>>(),
                [0, 11, 1, 6, 7, 8, 9]
            );
            let expected: Vec<_> = cases[..6]
                .iter()
                .filter(|&&c| c >= 2)
                .flat_map(|&c| (0..cases.len()).filter(move |&i| coords[cases[i]] == coords[c]))
                .collect();
            assert_eq!(*extra, expected);
            let mut near = Vec::new();
            nearest(coords, cases, &line, 2.0, &mut near);
            assert_eq!(near.len(), cases.len());
            assert_eq!(near.iter().sum::<f64>() / near.len() as f64, 17.5 / 13.0);
        }
        let coords = [
            vec![0.0, 0.0],
            vec![4.0, 0.0],
            vec![0.0, 3.0],
            vec![0.0, 4.0],
            vec![8.0, 6.0],
            vec![8.0, 8.0],
            vec![8.0, 0.0],
            vec![12.0, 0.0],
            vec![16.0, 0.0],
            vec![20.0, 0.0],
            vec![-0.0, 3.0],
            vec![-0.0, 0.0],
            vec![8.0, 6.0],
            vec![1.0, f64::from_bits(1)],
        ];
        let mut cases: Vec<_> = (0..coords.len()).collect();
        check(&coords, &mut cases[..13], 0);
        assert!(layout(&coords, &cases).is_none());
    }

    #[test]
    fn seven_points_on_a_parabola_need_five_extra_sites_even_with_ties() {
        let coords = [0., 1., 2., 3., 4., 5., 6.].map(|x| vec![x, x * x]);
        let cases = [4, 4, 0, 4, 2, 0, 6, 1, 4, 3, 5];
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
