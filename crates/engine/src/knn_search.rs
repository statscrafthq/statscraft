//! The nearest rows of a pool to a query row, for KNN.
//!
//! The answer is exactly the first `k` of all the pool's rows sorted by distance and then by
//! row number: the distance of every row that is looked at is worked out by the same code as
//! always (the caller's `distance`), and rows are compared by that value and their number, a
//! total order, so nothing depends on how the search went. What changes is how many rows are
//! looked at. A k-d tree over the predictors' columns lets whole boxes of rows be passed over
//! when the nearest point of the box is already farther than the k-th best row so far. Many
//! columns (a factor with many categories is one column per category) make boxes useless, and
//! a small pool is not worth a tree: both are searched row by row, with a selection of the `k`
//! best instead of a sort of all of them.

use std::cmp::Ordering;

/// More columns than this and a tree passes over too little to pay for itself.
const MAX_DIMENSIONS: usize = 12;
/// A pool smaller than this is searched row by row.
const MIN_POOL: usize = 128;
/// Rows kept in a leaf of the tree.
const LEAF: usize = 16;
/// How much less than the exact lower bound a box must be farther than the k-th best row to be
/// passed over: rounding in the two sums could otherwise skip a row that ties with it.
const SLACK: f64 = 1e-9;

/// What the search needs from the coded rows.
pub(crate) struct Points<'a> {
    /// Every row's coded values.
    pub x: &'a [Vec<f64>],
    /// The columns that count in the distance and the weight of each (weight 0 left out).
    pub dims: Vec<(usize, f64)>,
    /// City block distance, else Euclidean.
    pub city: bool,
}

struct Node {
    /// The range of `Tree::order` this node holds.
    start: usize,
    end: usize,
    /// Two children, or none for a leaf.
    children: Option<(usize, usize)>,
    /// The least and the greatest value of each of the tree's columns among the node's rows.
    low: Vec<f64>,
    high: Vec<f64>,
}

/// The rows of a pool in a tree, or just in a list.
pub(crate) struct Finder<'a, F: Fn(usize, usize) -> f64> {
    points: Points<'a>,
    pool: Vec<usize>,
    distance: F,
    nodes: Vec<Node>,
    order: Vec<usize>,
}

fn by_distance(a: &(usize, f64), b: &(usize, f64)) -> Ordering {
    a.1.total_cmp(&b.1).then(a.0.cmp(&b.0))
}

impl<'a, F: Fn(usize, usize) -> f64> Finder<'a, F> {
    /// A finder over `pool`; `distance(a, b)` is the distance of two rows.
    pub fn new(points: Points<'a>, pool: &[usize], distance: F) -> Self {
        let mut finder = Finder {
            points,
            pool: pool.to_vec(),
            distance,
            nodes: Vec::new(),
            order: pool.to_vec(),
        };
        let tree = !finder.points.dims.is_empty()
            && finder.points.dims.len() <= MAX_DIMENSIONS
            && pool.len() >= MIN_POOL
            // a missing value would make a box's edges meaningless
            && pool.iter().all(|&r| {
                finder
                    .points
                    .dims
                    .iter()
                    .all(|&(c, _)| finder.points.x[r][c].is_finite())
            });
        if tree {
            let n = pool.len();
            finder.build(0, n);
        } else {
            finder.order.clear();
        }
        finder
    }

    /// Builds the node of `order[start..end]`, returning its number.
    fn build(&mut self, start: usize, end: usize) -> usize {
        let dims = self.points.dims.clone();
        let mut low = vec![f64::INFINITY; dims.len()];
        let mut high = vec![f64::NEG_INFINITY; dims.len()];
        for &r in &self.order[start..end] {
            for (d, &(c, _)) in dims.iter().enumerate() {
                let v = self.points.x[r][c];
                low[d] = low[d].min(v);
                high[d] = high[d].max(v);
            }
        }
        // split on the column with the widest weighted spread, at the median row
        let widest = (0..dims.len())
            .max_by(|&a, &b| {
                let (wa, wb) = (
                    dims[a].1 * (high[a] - low[a]),
                    dims[b].1 * (high[b] - low[b]),
                );
                wa.total_cmp(&wb).then(b.cmp(&a))
            })
            .unwrap_or(0);
        let spread = high[widest] - low[widest];
        let id = self.nodes.len();
        self.nodes.push(Node {
            start,
            end,
            children: None,
            low,
            high,
        });
        if end - start > LEAF && spread > 0.0 {
            let column = dims[widest].0;
            let x = self.points.x;
            let middle = start + (end - start) / 2;
            self.order[start..end].select_nth_unstable_by(middle - start, |&a, &b| {
                x[a][column].total_cmp(&x[b][column]).then(a.cmp(&b))
            });
            let left = self.build(start, middle);
            let right = self.build(middle, end);
            self.nodes[id].children = Some((left, right));
        }
        id
    }

    /// The least a row inside `node` can be from `query`, as the distance is measured.
    fn lower_bound(&self, node: &Node, query: &[f64]) -> f64 {
        let mut sum = 0.0;
        for (d, &(c, w)) in self.points.dims.iter().enumerate() {
            let gap = (node.low[d] - query[c])
                .max(query[c] - node.high[d])
                .max(0.0);
            sum += w * if self.points.city { gap } else { gap * gap };
        }
        if self.points.city { sum } else { sum.sqrt() }
    }

    /// Whether the pool went into a tree (else it is searched row by row).
    #[cfg(test)]
    pub fn has_tree(&self) -> bool {
        !self.nodes.is_empty()
    }

    /// The `k` rows of the pool nearest to row `q`, `q` itself left out; equal distances keep
    /// row order.
    pub fn nearest(&self, q: usize, k: usize) -> Vec<(usize, f64)> {
        if k == 0 {
            return Vec::new();
        }
        if self.nodes.is_empty() {
            return self.scan(q, k);
        }
        let mut best: Vec<(usize, f64)> = Vec::with_capacity(k + 1);
        self.search(0, q, k, &mut best);
        best
    }

    fn search(&self, id: usize, q: usize, k: usize, best: &mut Vec<(usize, f64)>) {
        let node = &self.nodes[id];
        match node.children {
            None => {
                for &r in &self.order[node.start..node.end] {
                    if r == q {
                        continue;
                    }
                    let item = (r, (self.distance)(q, r));
                    if best.len() < k || by_distance(&item, &best[k - 1]) == Ordering::Less {
                        let at = best.partition_point(|b| by_distance(b, &item) == Ordering::Less);
                        best.insert(at, item);
                        best.truncate(k);
                    }
                }
            }
            Some((left, right)) => {
                let query = &self.points.x[q];
                let bounds = [
                    self.lower_bound(&self.nodes[left], query),
                    self.lower_bound(&self.nodes[right], query),
                ];
                let order = if bounds[0] <= bounds[1] {
                    [(left, bounds[0]), (right, bounds[1])]
                } else {
                    [(right, bounds[1]), (left, bounds[0])]
                };
                for (child, bound) in order {
                    if best.len() == k && bound * (1.0 - SLACK) > best[k - 1].1 {
                        continue;
                    }
                    self.search(child, q, k, best);
                }
            }
        }
    }

    /// Row by row: every distance, the `k` least by selection, those sorted.
    fn scan(&self, q: usize, k: usize) -> Vec<(usize, f64)> {
        let mut all: Vec<(usize, f64)> = self
            .pool
            .iter()
            .filter(|&&r| r != q)
            .map(|&r| (r, (self.distance)(q, r)))
            .collect();
        if k < all.len() {
            all.select_nth_unstable_by(k.saturating_sub(1), by_distance);
            all.truncate(k);
        }
        all.sort_by(by_distance);
        all
    }
}
