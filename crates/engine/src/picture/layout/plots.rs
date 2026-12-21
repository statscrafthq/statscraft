//! The statistical plots that carry their data in `Chart::plot`: boxes, points with reference
//! lines, merges (dendrogram and icicle), node trees and the regions of a territorial map. A
//! stem-and-leaf display stays text.

use super::{
    Along, Anchor, Axis, Draw, Frame, GAP, LINE, PAD, SMALL, Unit, fit, label_lines, more_lines,
};
use crate::Cell;
use crate::chart::{Chart, ChartKind, Orientation};
use crate::picture::{Shape, text_width};
use crate::plot::{
    BoxSummary, CaseGroup, Merge, Plot, PlotPath, PointGroup, ReferenceLine, Region, TreeNode,
};

/// The plot below `top`; returns the y below it, or None when it shows as its data table.
pub(super) fn plot(d: &mut Draw, chart: &Chart, plot: &Plot, top: f32) -> Option<f32> {
    match plot {
        Plot::Boxes { boxes } => box_plot(d, chart, boxes, top),
        Plot::Points {
            groups,
            lines,
            z_axis: None,
            paths,
        } => points(d, chart, groups, lines, paths, top),
        Plot::Merges {
            items,
            order,
            merges,
            solutions,
        } => {
            let ok = order.len() == items.len()
                && order.iter().all(|&i| i < items.len())
                && merges
                    .iter()
                    .all(|m| m.left < items.len() && m.right < items.len());
            match (ok, chart.kind) {
                (false, _) => None,
                (true, ChartKind::Icicle) => icicle(d, chart, items, order, merges, solutions, top),
                (true, _) => dendrogram(d, chart, items, order, merges, top),
            }
        }
        Plot::Tree { nodes } => tree(d, nodes, top),
        Plot::Matrix { variables, groups } => matrix(d, chart, variables, groups, top),
        // shortcut: a stem-and-leaf display is text, and points with a third axis have no flat
        // drawing; both show as their data table until a drawing is asked for
        Plot::StemLeaf(_) | Plot::Points { .. } => None,
        Plot::Regions { regions } => territories(d, chart, regions, top),
    }
}

/// A territorial map: each region filled in a light tint of its color and outlined in it, over
/// the plane of the two axes; each center as a dot with the region's name beside it.
fn territories(d: &mut Draw, chart: &Chart, regions: &[Region], top: f32) -> Option<f32> {
    let corners = || regions.iter().flat_map(|r| &r.vertices);
    let (x_lo, x_hi) = range(corners().map(|v| v[0]))?;
    let (y_lo, y_hi) = range(corners().map(|v| v[1]))?;
    let colors = d.pal.series(regions.len());
    let names: Vec<&str> = regions.iter().map(|r| r.name.as_str()).collect();
    let top = d.swatches(chart.legend.as_deref(), &names, &colors, top);
    let x_axis = Axis::exact(x_lo, x_hi);
    let (frame, bottom) = Frame::new(
        d,
        chart,
        top,
        Along::Numbers(x_axis),
        Axis::exact(y_lo, y_hi),
        false,
    );
    let along = frame.along.as_ref()?;
    let at = |[x, y]: [f64; 2]| [along.at(x, frame.x0, frame.x1), frame.value(y)];
    for t in &along.ticks {
        let x = along.at(*t, frame.x0, frame.x1);
        d.line(vec![[x, frame.y0], [x, frame.y1]], 1.0, d.pal.rule);
    }
    for (region, &color) in regions.iter().zip(&colors) {
        let points: Vec<[f32; 2]> = region.vertices.iter().map(|v| at(*v)).collect();
        if points.len() < 3 {
            continue;
        }
        d.shapes.push(Shape::Polygon {
            points: points.clone(),
            fill: color.alpha(70),
        });
        let closed = points.iter().chain(points.first()).copied().collect();
        d.line(closed, 1.0, color);
    }
    let ink = d.pal.ink;
    for region in regions
        .iter()
        .filter(|r| r.center.iter().all(|v| v.is_finite()))
    {
        let center = at(region.center);
        d.shapes.push(Shape::Circle {
            center,
            radius: 3.5,
            fill: ink,
        });
        // a label beside a point stays one line, its break a space
        let name = super::single_line(&region.name);
        d.text(center[0] + 6.0, center[1], name, SMALL, ink, Anchor::Start);
    }
    Some(bottom)
}

/// The lowest and highest finite value.
fn range(values: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    let (lo, hi) = values
        .filter(|v| v.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
    (lo <= hi).then_some((lo, hi))
}

/// A box per label, the boxes of a label side by side when they belong to groups: the box
/// from hinge to hinge with the median across it, whiskers with caps, outliers as dots and
/// extremes as amber dots, each with its case.
fn box_plot(d: &mut Draw, chart: &Chart, boxes: &[BoxSummary], top: f32) -> Option<f32> {
    let mut labels: Vec<String> = Vec::new();
    let mut groups: Vec<&str> = Vec::new();
    for b in boxes {
        if !labels.contains(&b.label) {
            labels.push(b.label.clone());
        }
        if let Some(group) = &b.group
            && !groups.contains(&group.as_str())
        {
            groups.push(group);
        }
    }
    let values = boxes.iter().flat_map(|b| {
        let marks = b.outliers.iter().chain(&b.extremes).map(|m| m.value);
        [b.lower_whisker, b.upper_whisker].into_iter().chain(marks)
    });
    let (lo, hi) = range(values)?;
    let colors = d.pal.series(groups.len().max(1));
    let top = d.swatches(chart.legend.as_deref(), &groups, &colors, top);
    let axis = Axis::new(lo, hi, chart.value_axis.maximum, Unit::Plain);
    let n = labels.len();
    let (frame, bottom) = Frame::new(d, chart, top, Along::Bands(labels.clone()), axis, false);
    let slots = groups.len().max(1);
    let (muted, amber) = (d.pal.muted, d.pal.amber);
    for b in boxes {
        let i = labels.iter().position(|l| *l == b.label).unwrap_or(0);
        let j = b
            .group
            .as_deref()
            .and_then(|g| groups.iter().position(|x| *x == g))
            .unwrap_or(0);
        let (b0, b1) = frame.band(i.min(n - 1));
        let room = (b1 - b0) * 0.8;
        let slot = room / slots as f32;
        let start = b0 + (b1 - b0 - room) / 2.0 + slot * j as f32;
        let (a, z) = (start + slot * 0.15, start + slot * 0.85);
        let mid = (a + z) / 2.0;
        let cap = (z - a) / 4.0;
        let y = |v: f64| frame.value(v);
        let (fill, median) = match groups.is_empty() {
            true => (d.pal.ramp[1], d.pal.ramp[0]),
            false => (colors[j], d.pal.ink),
        };
        for (from, to) in [
            (b.lower_whisker, b.lower_hinge),
            (b.upper_hinge, b.upper_whisker),
        ] {
            d.line(vec![[mid, y(from)], [mid, y(to)]], 1.0, muted);
        }
        for end in [b.lower_whisker, b.upper_whisker] {
            d.line(vec![[mid - cap, y(end)], [mid + cap, y(end)]], 1.0, muted);
        }
        d.rect([a, y(b.lower_hinge)], [z, y(b.upper_hinge)], fill);
        d.line(vec![[a, y(b.median)], [z, y(b.median)]], 2.0, median);
        for (marks, color, radius) in [(&b.outliers, d.pal.ramp[0], 3.0), (&b.extremes, amber, 3.5)]
        {
            for m in marks.iter().filter(|m| m.value.is_finite()) {
                d.shapes.push(Shape::Circle {
                    center: [mid, y(m.value)],
                    radius,
                    fill: color,
                });
                let case = m.case.clone();
                d.text(mid + 6.0, y(m.value), case, SMALL, muted, Anchor::Start);
            }
        }
    }
    Some(bottom)
}

/// The part of a reference line inside the axes' ranges, with x as a fraction of the plot width.
fn clip(line: &ReferenceLine, x: &Axis, y: &Axis) -> Option<[[f64; 2]; 2]> {
    let [a, b, correction] = line.origin();
    let m = line.slope;
    if m == 0.0 {
        let height = b + correction;
        return (y.lo..=y.hi)
            .contains(&height)
            .then_some([[0.0, height], [1.0, height]]);
    }
    // A common power of two preserves the slope and leaves room for both
    // subtractions in a crossing, including the anchor correction.
    let scale = if [
        x.hi - x.lo,
        x.lo - a,
        x.hi - a,
        (y.lo - b) - correction,
        (y.hi - b) - correction,
    ]
    .iter()
    .all(|v| v.is_finite())
    {
        1.0
    } else {
        0.25
    };
    let left = x.lo * scale - a * scale;
    let right = x.hi * scale - a * scale;
    let crossing = |height: f64| ((height * scale - b * scale) - correction * scale) / m;
    let (p, q) = (crossing(y.lo), crossing(y.hi));
    let from = left.max(p.min(q));
    let to = right.min(p.max(q));
    // Adding the origin back can round a crossing to a different pixel.
    let span = x.hi * scale - x.lo * scale;
    let point = |dx| {
        // Evaluating a rounded crossing again can overflow at the last finite height.
        let height = if dx == p {
            y.lo
        } else if dx == q {
            y.hi
        } else {
            (b * scale + (correction * scale + m * dx)) / scale
        };
        [(dx - left) / span, height]
    };
    (from < to && b.is_finite() && m.is_finite()).then(|| [point(from), point(to)])
}

/// Points in groups with their reference lines, such as a normal Q-Q plot with the line of
/// the normal distribution; a point's label beside it when there are few.
fn points(
    d: &mut Draw,
    chart: &Chart,
    groups: &[PointGroup],
    lines: &[ReferenceLine],
    paths: &[PlotPath],
    top: f32,
) -> Option<f32> {
    let all = || groups.iter().flat_map(|g| &g.points);
    let (x_lo, x_hi) = crate::plot::point_range(groups, paths, 0)?;
    let (y_lo, y_hi) = crate::plot::point_range(groups, paths, 1)?;
    let [x_lo, x_hi] = if chart.kind == ChartKind::Scatter
        && x_lo == x_hi
        && x_lo != 0.0
        && lines.iter().any(|line| line.slope != 0.0)
    {
        crate::plot::constant_span(x_lo, &chart.category_axis)
    } else {
        [x_lo, x_hi]
    };
    let colors = d.pal.series(groups.len());
    let names: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
    // confidence ellipses are named on the plot, not in a legend
    let top = match chart.kind {
        ChartKind::ConfidenceEllipse => top,
        _ => d.swatches(chart.legend.as_deref(), &names, &colors, top),
    };
    let axis = |lo, hi, settings: &crate::chart::Axis| {
        let minimum = settings
            .minimum
            .filter(|&m| chart.kind == ChartKind::Scatter && m <= lo);
        let mut axis = Axis::new(minimum.unwrap_or(lo), hi, settings.maximum, Unit::Plain);
        if let Some(m) = minimum.filter(|&m| m < axis.hi) {
            axis.lo = m;
            axis.ticks.retain(|&t| t >= m);
        }
        axis
    };
    let x_axis = axis(x_lo, x_hi, &chart.category_axis);
    let y_axis = axis(y_lo, y_hi, &chart.value_axis);
    let (frame, bottom) = Frame::new(d, chart, top, Along::Numbers(x_axis), y_axis, false);
    let along = frame.along.as_ref()?;
    let at = |[x, y]: [f64; 2]| [along.at(x, frame.x0, frame.x1), frame.value(y)];
    for t in &along.ticks {
        let x = along.at(*t, frame.x0, frame.x1);
        d.line(vec![[x, frame.y0], [x, frame.y1]], 1.0, d.pal.rule);
    }
    // a ROC curve's colors include amber, so its diagonal is quiet
    let line_color = match chart.kind {
        ChartKind::Roc => d.pal.neutral,
        _ => d.pal.amber,
    };
    for line in lines {
        if let Some(ends) = clip(line, along, &frame.value) {
            let pixels =
                ends.map(|[x, y]| [frame.x0 + (frame.x1 - frame.x0) * x as f32, frame.value(y)]);
            d.line(pixels.to_vec(), 1.5, line_color);
        }
    }
    let (value_lo, value_hi) = (frame.value.lo, frame.value.hi);
    for path in paths {
        let points: Vec<[f32; 2]> = path
            .points
            .iter()
            .map(|[x, y]| at([x.or_ends(along.lo, along.hi), y.or_ends(value_lo, value_hi)]))
            .filter(|[x, y]| x.is_finite() && y.is_finite())
            .collect();
        let (width, color) = match path.thin {
            true => (1.0, d.pal.neutral),
            false => (1.5, line_color),
        };
        if let (Some(label), Some(&end)) = (&path.label, points.last()) {
            frame.reference_label(d, end, label);
        }
        d.line(points, width, color);
    }
    let labelled = all().filter(|p| p.label.is_some()).count() <= 40;
    // a line chart of points (survival curves): each group is a path through its points in
    // order, and only a labelled point, such as a censored time, gets a mark, an upright tick
    let curve = chart.kind == ChartKind::Line;
    for (group, &color) in groups.iter().zip(&colors) {
        if chart.kind == ChartKind::ConfidenceEllipse {
            // the contour as a path, its point marked and named
            let path = group
                .points
                .iter()
                .skip(1)
                .map(|p| at([p.x, p.y]))
                .collect();
            d.line(path, 1.5, color);
            if let Some(first) = group.points.first() {
                let center = at([first.x, first.y]);
                d.shapes.push(Shape::Circle {
                    center,
                    radius: 3.0,
                    fill: color.alpha(220),
                });
                if let Some(label) = first
                    .label
                    .as_deref()
                    .map(super::single_line)
                    .filter(|_| labelled)
                {
                    let muted = d.pal.muted;
                    d.text(
                        center[0] + 6.0,
                        center[1],
                        label,
                        SMALL,
                        muted,
                        Anchor::Start,
                    );
                }
            }
            continue;
        }
        if matches!(chart.kind, ChartKind::Roc | ChartKind::Line) {
            let path = group.points.iter().map(|p| at([p.x, p.y])).collect();
            d.line(path, 2.0, color);
        }
        for p in group
            .points
            .iter()
            .filter(|p| p.x.is_finite() && p.y.is_finite())
        {
            let center = at([p.x, p.y]);
            if curve {
                if p.label.is_some() {
                    let [x, y] = center;
                    d.line(vec![[x, y - 5.0], [x, y + 5.0]], 1.5, color);
                }
                continue;
            }
            d.shapes.push(Shape::Circle {
                center,
                radius: 3.0,
                fill: color.alpha(220),
            });
            if let Some(label) = p
                .label
                .as_deref()
                .map(super::single_line)
                .filter(|_| labelled)
            {
                let muted = d.pal.muted;
                d.text(
                    center[0] + 6.0,
                    center[1],
                    label,
                    SMALL,
                    muted,
                    Anchor::Start,
                );
            }
        }
    }
    Some(bottom)
}

/// A scatterplot matrix: a square cell for each pair of variables, the row's variable up and
/// the column's across, so the cells below the diagonal mirror those above it. The diagonal
/// names the variables; the ticks of a row are on the left, those of a column at the bottom.
fn matrix(
    d: &mut Draw,
    chart: &Chart,
    variables: &[crate::chart::Axis],
    groups: &[CaseGroup],
    top: f32,
) -> Option<f32> {
    let n = variables.len();
    let all = || groups.iter().flat_map(|g| &g.cases);
    let axes: Vec<Axis> = (0..n)
        .map(|v| {
            let (lo, hi) = range(all().filter_map(|c| c.values.get(v).copied()))?;
            Some(Axis::new(lo, hi, None, Unit::Plain))
        })
        .collect::<Option<_>>()?;
    let colors = d.pal.series(groups.len());
    let names: Vec<&str> = groups.iter().map(|g| g.name.as_str()).collect();
    let top = d.swatches(chart.legend.as_deref(), &names, &colors, top) + 4.0;
    let room = (d.width - 2.0 * PAD) / n as f32;
    let labels: Vec<_> = axes.iter().map(|axis| axis.labels(room)).collect();
    let widest = labels
        .iter()
        .flatten()
        .map(|l| text_width(l, SMALL))
        .fold(0.0f32, f32::max);
    let (gap, x0) = (6.0, PAD + widest + 6.0);
    let side = ((d.width - PAD - x0 - gap * (n - 1) as f32) / n as f32).max(20.0);
    let start = |k: usize| k as f32 * (side + gap);
    let (rule, muted, ink) = (d.pal.rule, d.pal.muted, d.pal.ink);
    let labelled = all().filter(|c| c.label.is_some()).count() <= 40;
    // a tick label that would run into the one before it, at the meeting of two cells, is left
    // out
    let mut last_y = f32::MIN;
    for r in 0..n {
        let (y0, y1) = (top + start(r), top + start(r) + side);
        for (t, label) in axes[r].ticks.iter().zip(&labels[r]).rev() {
            let y = axes[r].at(*t, y1, y0);
            if y - last_y >= LINE * 0.75 {
                d.text(x0 - 6.0, y, label.clone(), SMALL, muted, Anchor::End);
                last_y = y;
            }
        }
        for c in 0..n {
            let (cx0, cx1) = (x0 + start(c), x0 + start(c) + side);
            let corners = vec![[cx0, y0], [cx1, y0], [cx1, y1], [cx0, y1], [cx0, y0]];
            d.line(corners, 1.0, rule);
            if r == c {
                // the variable's label in its lines, centred in its cell
                let parts = label_lines(&variables[r].title);
                let first = (y0 + y1) / 2.0 - (parts.len() - 1) as f32 * GAP / 2.0;
                for (i, part) in parts.iter().enumerate() {
                    let part = fit(part, SMALL, side - 8.0);
                    let y = first + i as f32 * GAP;
                    d.text((cx0 + cx1) / 2.0, y, part, SMALL, ink, Anchor::Middle);
                }
                continue;
            }
            for (group, &color) in groups.iter().zip(&colors) {
                for case in &group.cases {
                    let (Some(&vx), Some(&vy)) = (case.values.get(c), case.values.get(r)) else {
                        continue;
                    };
                    if !vx.is_finite() || !vy.is_finite() {
                        continue;
                    }
                    let center = [axes[c].at(vx, cx0, cx1), axes[r].at(vy, y1, y0)];
                    d.shapes.push(Shape::Circle {
                        center,
                        radius: 2.5,
                        fill: color.alpha(220),
                    });
                    if let Some(label) = case
                        .label
                        .as_deref()
                        .map(super::single_line)
                        .filter(|_| labelled)
                    {
                        d.text(
                            center[0] + 5.0,
                            center[1],
                            label,
                            SMALL,
                            muted,
                            Anchor::Start,
                        );
                    }
                }
            }
        }
    }
    let bottom = top + start(n) - gap;
    let mut last_x = f32::MIN;
    for c in 0..n {
        let (cx0, cx1) = (x0 + start(c), x0 + start(c) + side);
        for (t, label) in axes[c].ticks.iter().zip(&labels[c]) {
            let x = axes[c].at(*t, cx0, cx1);
            d.line(vec![[x, bottom], [x, bottom + 4.0]], 1.0, muted);
            let half = text_width(label, SMALL) / 2.0;
            if x - half >= last_x + 4.0 {
                d.text(
                    x,
                    bottom + 12.0,
                    label.clone(),
                    SMALL,
                    muted,
                    Anchor::Middle,
                );
                last_x = x + half;
            }
        }
    }
    Some(bottom + 12.0 + LINE / 2.0)
}

/// The labels of the items down the left, in their order, and where that column ends.
fn item_labels(d: &mut Draw, labels: &[&str], y: &dyn Fn(usize) -> f32) -> f32 {
    let widest = labels
        .iter()
        // each label on its one line of the row, a break a space
        .map(|l| text_width(&super::single_line(l), SMALL))
        .fold(0.0f32, f32::max)
        .min(d.width * 0.35);
    let right = PAD + widest;
    for (p, label) in labels.iter().enumerate() {
        let label = fit(label, SMALL, widest);
        d.text(right, y(p), label, SMALL, d.pal.muted, Anchor::End);
    }
    right
}

/// The height of a row per item: less when there are many.
fn item_row(n: usize) -> f32 {
    if n > 40 { 12.0 } else { 16.0 }
}

/// The clustering as a tree lying on its side: the items down the left in the plot's order,
/// each join a vertical line at the rescaled distance (0 to 25) where its clusters combine.
fn dendrogram(
    d: &mut Draw,
    chart: &Chart,
    items: &[String],
    order: &[usize],
    merges: &[Merge],
    top: f32,
) -> Option<f32> {
    let row = item_row(items.len());
    let y0 = top + 4.0;
    let y = |p: usize| y0 + row * (p as f32 + 0.5);
    let labels: Vec<&str> = order.iter().map(|&i| items[i].as_str()).collect();
    let x0 = item_labels(d, &labels, &y) + 8.0;
    let x1 = d.width - PAD - 8.0;
    let y1 = y0 + row * items.len() as f32;
    let axis = Axis::exact(0.0, 25.0);
    let x = |h: f64| axis.at(h, x0, x1);
    let (rule, muted) = (d.pal.rule, d.pal.muted);
    for t in axis.ticks.clone() {
        d.line(vec![[x(t), y0], [x(t), y1]], 1.0, rule);
        d.text(
            x(t),
            y1 + 10.0,
            format!("{t}"),
            SMALL,
            muted,
            Anchor::Middle,
        );
    }
    let position = |i: usize| order.iter().position(|&o| o == i).unwrap_or(0);
    // every cluster: the y of its line and the height it was formed at
    let mut place: Vec<(f32, f64)> = (0..items.len()).map(|i| (y(position(i)), 0.0)).collect();
    let petrol = d.pal.ramp[0];
    for m in merges {
        let (a, b) = (place[m.left], place[m.right]);
        let h = m.rescaled.clamp(0.0, 25.0);
        d.line(
            vec![[x(a.1), a.0], [x(h), a.0], [x(h), b.0], [x(b.1), b.0]],
            1.5,
            petrol,
        );
        place[m.left] = ((a.0 + b.0) / 2.0, h);
    }
    let title = &chart.category_axis.title;
    let below = y1 + 10.0 + LINE;
    d.label(
        [(x0 + x1) / 2.0, below],
        title,
        x1 - x0,
        Anchor::Middle,
        false,
    );
    Some(below + LINE / 2.0 + more_lines(title))
}

/// For every number of clusters the plot shows, from one up, the cluster of each item in the
/// plot's order, as an index that only says which items share a cluster.
fn cluster_levels(
    n: usize,
    order: &[usize],
    merges: &[Merge],
    solutions: &[usize],
) -> Vec<(usize, Vec<usize>)> {
    let mut cluster: Vec<usize> = (0..n).collect();
    let mut levels = Vec::new();
    for (step, m) in merges.iter().enumerate() {
        let (keep, gone) = (cluster[m.left], cluster[m.right]);
        cluster
            .iter_mut()
            .filter(|c| **c == gone)
            .for_each(|c| *c = keep);
        let k = n - step - 1;
        if k >= 1 && (solutions.is_empty() || solutions.contains(&k)) {
            levels.push((k, order.iter().map(|&i| cluster[i]).collect()));
        }
    }
    levels.reverse();
    levels
}

/// The clusters at every number of clusters: a bar over each run of items that share a
/// cluster. Vertical: the items across, one cluster at the top and more below; horizontal: the
/// items down the left, one cluster at the left and more to the right.
fn icicle(
    d: &mut Draw,
    chart: &Chart,
    items: &[String],
    order: &[usize],
    merges: &[Merge],
    solutions: &[usize],
    top: f32,
) -> Option<f32> {
    let n = items.len();
    let levels = cluster_levels(n, order, merges, solutions);
    if levels.is_empty() {
        return None;
    }
    let labels: Vec<&str> = order.iter().map(|&i| items[i].as_str()).collect();
    let (muted, petrol) = (d.pal.muted, d.pal.ramp[0]);
    let vertical = chart.orientation != Some(Orientation::Horizontal);
    // runs of one cluster within a level: (first item, last item)
    let runs = |state: &[usize]| {
        let mut runs = Vec::new();
        let mut start = 0;
        for p in 1..=state.len() {
            if p == state.len() || state[p] != state[start] {
                runs.push((start, p - 1));
                start = p;
            }
        }
        runs
    };
    // the title of the numbers of clusters: above them when they run down the left, below
    // them when they run along the bottom
    let title = &chart.category_axis.title;
    let room = d.width - 2.0 * PAD;
    let y0 = match vertical {
        true => {
            d.label([PAD, top + LINE / 2.0], title, room, Anchor::Start, false);
            top + LINE + 4.0 + more_lines(title)
        }
        false => top + 4.0,
    };
    if vertical {
        let widest = text_width(&levels[levels.len() - 1].0.to_string(), SMALL);
        let x0 = PAD + widest + 8.0;
        let x1 = d.width - PAD;
        let slot = (x1 - x0) / n as f32;
        let h = if levels.len() > 30 { 10.0 } else { 16.0 };
        for (l, (k, state)) in levels.iter().enumerate() {
            let y = y0 + h * l as f32;
            d.text(
                x0 - 8.0,
                y + h / 2.0,
                k.to_string(),
                SMALL,
                muted,
                Anchor::End,
            );
            for (a, b) in runs(state) {
                let from = [x0 + slot * a as f32 + 1.0, y + 1.0];
                d.rect(
                    from,
                    [x0 + slot * (b + 1) as f32 - 1.0, y + h - 1.0],
                    petrol,
                );
            }
        }
        let y1 = y0 + h * levels.len() as f32;
        let k = (28.0 / slot).ceil().max(1.0) as usize;
        let mut taller = 0.0f32;
        for (p, label) in labels.iter().enumerate().step_by(k) {
            let x = x0 + slot * (p as f32 + 0.5);
            d.label(
                [x, y1 + 10.0],
                label,
                slot * k as f32 - 4.0,
                Anchor::Middle,
                false,
            );
            taller = taller.max(more_lines(label));
        }
        return Some(y1 + LINE + 4.0 + taller);
    }
    let row = item_row(n);
    let y = |p: usize| y0 + row * (p as f32 + 0.5);
    let x0 = item_labels(d, &labels, &y) + 8.0;
    let x1 = d.width - PAD;
    let w = (x1 - x0) / levels.len() as f32;
    let y1 = y0 + row * n as f32;
    let k = (24.0 / w).ceil().max(1.0) as usize;
    for (l, (count, state)) in levels.iter().enumerate() {
        let x = x0 + w * l as f32;
        for (a, b) in runs(state) {
            let from = [x + 1.0, y0 + row * a as f32 + 1.0];
            d.rect(from, [x + w - 1.0, y0 + row * (b + 1) as f32 - 1.0], petrol);
        }
        if l % k == 0 {
            let text = count.to_string();
            d.text(x + w / 2.0, y1 + 10.0, text, SMALL, muted, Anchor::Middle);
        }
    }
    let below = y1 + 10.0 + LINE;
    d.label([(x0 + x1) / 2.0, below], title, room, Anchor::Middle, false);
    Some(below + LINE / 2.0 + more_lines(title))
}

fn cell_text(name: &str, value: &Cell) -> String {
    match value {
        Cell::Number(v) if v.fract() == 0.0 => format!("{name}: {v:.0}"),
        // a significance below 1 keeps three decimals
        Cell::Number(v) if v.abs() < 1.0 => format!("{name}: {v:.3}"),
        Cell::Number(v) => format!("{name}: {v:.2}"),
        Cell::Text(t) => format!("{name}: {t}"),
        Cell::Empty => name.to_string(),
    }
}

/// A tree of nodes from the root down: each node a box with its number and statistics, its
/// leaves side by side and a parent over the middle of its children, joined by elbow lines
/// with the split that leads to each child above it.
fn tree(d: &mut Draw, nodes: &[TreeNode], top: f32) -> Option<f32> {
    let index = |id: usize| nodes.iter().position(|n| n.id == id);
    let children: Vec<Vec<usize>> = nodes
        .iter()
        .map(|n| {
            (0..nodes.len())
                .filter(|&k| nodes[k].parent == Some(n.id))
                .collect()
        })
        .collect();
    // the root first and every other node after its parent, so one pass finds the depths
    let mut depth = vec![0usize; nodes.len()];
    for (i, node) in nodes.iter().enumerate() {
        if let Some(p) = node.parent {
            let p = index(p).filter(|&p| p < i)?;
            depth[i] = depth[p] + 1;
        }
    }
    let leaves = children.iter().filter(|c| c.is_empty()).count().max(1);
    let text: Vec<Vec<String>> = nodes
        .iter()
        .map(|n| {
            let mut lines = vec![format!("Node {}", n.id)];
            lines.extend(n.statistics.iter().map(|(name, v)| cell_text(name, v)));
            lines
        })
        .collect();
    let widest = text
        .iter()
        .flatten()
        .map(|l| text_width(l, SMALL))
        .fold(0.0f32, f32::max);
    let room = d.width - 2.0 * PAD;
    let slot = (widest + 28.0).min(room / leaves as f32);
    let box_width = slot - 10.0;
    let line = 14.0;
    let box_height = |i: usize| text[i].len() as f32 * line + 8.0;
    let tallest = (0..nodes.len()).map(box_height).fold(0.0f32, f32::max);
    let level = tallest + 40.0;
    // leaves left to right in the order of the tree, parents over their children
    let mut x = vec![0.0f32; nodes.len()];
    let mut next = 0.0;
    fn place(i: usize, x: &mut [f32], next: &mut f32, children: &[Vec<usize>]) {
        if children[i].is_empty() {
            x[i] = *next;
            *next += 1.0;
            return;
        }
        for &k in &children[i] {
            place(k, x, next, children);
        }
        x[i] = children[i].iter().map(|&k| x[k]).sum::<f32>() / children[i].len() as f32;
    }
    if !nodes.is_empty() {
        place(0, &mut x, &mut next, &children);
    }
    let left = PAD + (room - slot * leaves as f32) / 2.0;
    let center = |i: usize| left + slot * (x[i] + 0.5);
    let box_top = |i: usize| top + 8.0 + level * depth[i] as f32;
    let (ink, muted, rule, tint) = (d.pal.ink, d.pal.muted, d.pal.rule, d.pal.tint);
    for (i, node) in nodes.iter().enumerate() {
        let (cx, y) = (center(i), box_top(i));
        if let Some(p) = node.parent.and_then(index) {
            let below = box_top(p) + box_height(p);
            let elbow = below + 10.0;
            let edge = vec![[center(p), below], [center(p), elbow], [cx, elbow], [cx, y]];
            d.line(edge, 1.0, muted);
            let split = fit(&node.split, SMALL, slot - 4.0);
            // on paper, so the edge does not run through the words
            let half = text_width(&split, SMALL) / 2.0 + 3.0;
            if !split.is_empty() {
                d.rect([cx - half, y - 16.0], [cx + half, y - 2.0], d.pal.paper);
            }
            d.text(cx, y - 9.0, split, SMALL, muted, Anchor::Middle);
        }
        let (a, z) = (cx - box_width / 2.0, cx + box_width / 2.0);
        let bottom = y + box_height(i);
        d.rect([a, y], [z, bottom], tint);
        d.line(
            vec![[a, y], [z, y], [z, bottom], [a, bottom], [a, y]],
            1.0,
            rule,
        );
        for (k, line_text) in text[i].iter().enumerate() {
            let t = fit(line_text, SMALL, box_width - 8.0);
            let color = if k == 0 { ink } else { muted };
            d.text(
                cx,
                y + 4.0 + line * (k as f32 + 0.5),
                t,
                SMALL,
                color,
                Anchor::Middle,
            );
        }
    }
    let bottom = (0..nodes.len())
        .map(|i| box_top(i) + box_height(i))
        .fold(top, f32::max);
    Some(bottom + 4.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::{Axis as ChartAxis, Tier};
    use crate::picture::{Paper, scene};
    use crate::plot::{Mark, Point};

    fn plot_chart(kind: ChartKind, plot: Plot) -> Chart {
        Chart {
            group_size: None,
            value_lines: Vec::new(),
            as_written: Vec::new(),
            kind,
            tier: Tier::Statistical,
            orientation: None,
            grouping: None,
            title: "Waiting minutes".into(),
            subtitle: None,
            footnote: None,
            category_axis: ChartAxis {
                title: "Depot".into(),
                format: String::new(),
                maximum: None,
                minimum: None,
                variable: None,
            },
            value_axis: ChartAxis {
                title: "Minutes".into(),
                format: String::new(),
                maximum: None,
                minimum: None,
                variable: None,
            },
            legend: None,
            categories: Vec::new(),
            series: Vec::new(),
            normal: None,
            error_bars: None,
            second_axis: None,
            plot: Some(plot),
            outline: None,
            hidden: false,
        }
    }

    fn texts(scene: &crate::picture::Scene) -> Vec<&str> {
        scene
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_box_spans_its_hinges_with_the_median_across() {
        let b = BoxSummary {
            label: "North".into(),
            group: None,
            n: 9.0,
            lower_whisker: 2.0,
            lower_hinge: 4.0,
            median: 5.0,
            upper_hinge: 8.0,
            upper_whisker: 10.0,
            outliers: vec![Mark {
                value: 16.0,
                case: "7".into(),
            }],
            extremes: vec![Mark {
                value: 23.0,
                case: "3".into(),
            }],
        };
        let chart = plot_chart(ChartKind::Boxplot, Plot::Boxes { boxes: vec![b] });
        let s = scene(&chart, 500.0, Paper::Light).unwrap();
        let light = crate::picture::Palette::of(Paper::Light);
        let body = s
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Rect { y, h, fill, .. } if *fill == light.ramp[1] => Some((*y, *h)),
                _ => None,
            })
            .unwrap();
        let median = s
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Line { points, width, .. } if *width == 2.0 => Some(points[0][1]),
                _ => None,
            })
            .unwrap();
        // hinges 4 and 8, median 5: a quarter of the way up the box
        assert!(((body.0 + body.1 - median) / body.1 - 0.25).abs() < 1e-4);
        let dots: Vec<Color> = s
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle { fill, .. } => Some(*fill),
                _ => None,
            })
            .collect();
        assert_eq!(dots, [light.ramp[0], light.amber]);
        assert!(texts(&s).contains(&"7") && texts(&s).contains(&"3"));
    }

    use crate::picture::Color;

    #[test]
    fn a_reference_line_is_cut_to_the_plot() {
        let x = Axis::new(0.0, 10.0, None, Unit::Plain);
        let y = Axis::new(0.0, 5.0, None, Unit::Plain);
        let line = ReferenceLine {
            anchor: None,
            anchor_correction: None,
            intercept: 0.0,
            slope: 1.0,
        };
        // y = x leaves the plot at the top, where y is 5
        assert_eq!(clip(&line, &x, &y), Some([[0.0, 0.0], [0.5, 5.0]]));
        let shifted = Axis::new(1e16, 1e16 + 4.0, None, Unit::Plain);
        let falling = ReferenceLine {
            anchor: Some([1e16 + 2.0, 2.0]),
            anchor_correction: None,
            intercept: 2e16 + 6.0,
            slope: -2.0,
        };
        assert_eq!(
            clip(&falling, &shifted, &y),
            Some([[0.125, 5.0], [0.75, 0.0]])
        );
        let flat = ReferenceLine {
            anchor: None,
            anchor_correction: None,
            intercept: 9.0,
            slope: 0.0,
        };
        assert_eq!(clip(&flat, &x, &y), None);
        let points = Plot::Points {
            groups: vec![PointGroup {
                name: "wait".into(),
                points: (0..5)
                    .map(|i| Point {
                        x: i as f64,
                        y: i as f64 * 1.1,
                        z: None,
                        label: None,
                    })
                    .collect(),
            }],
            lines: vec![line],
            z_axis: None,
            paths: Vec::new(),
        };
        let s = scene(
            &plot_chart(ChartKind::NormalQq, points),
            500.0,
            Paper::Light,
        )
        .unwrap();
        let circles = s
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Circle { .. }));
        assert_eq!(circles.count(), 5);
    }

    #[test]
    fn paths_are_drawn_to_the_axis_ends_with_their_labels() {
        use crate::plot::{At, AxisEnd, PlotPath};
        let points: Vec<Point> = (1..=4)
            .map(|i| Point {
                x: i as f64,
                y: i as f64,
                z: None,
                label: None,
            })
            .collect();
        let plot = |paths: Vec<PlotPath>| Plot::Points {
            groups: vec![PointGroup {
                name: "rate".into(),
                points: points.clone(),
            }],
            lines: Vec::new(),
            z_axis: None,
            paths,
        };
        let (low, high, v) = (At::End(AxisEnd::Low), At::End(AxisEnd::High), At::Value);
        // across the plot at y = 9, beyond the points, and a spike from (2, 2) down to the axis
        let paths = vec![
            PlotPath {
                points: vec![[low, v(9.0)], [high, v(9.0)]],
                label: Some("goal".into()),
                thin: false,
            },
            PlotPath {
                points: vec![[v(2.0), v(2.0)], [v(2.0), low]],
                label: None,
                thin: true,
            },
        ];
        let lines = |s: &crate::picture::Scene| -> Vec<Vec<[f32; 2]>> {
            s.shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Line { points, .. } => Some(points.clone()),
                    _ => None,
                })
                .collect()
        };
        let chart = plot_chart(ChartKind::Scatter, plot(paths.clone()));
        let bare = scene(
            &plot_chart(ChartKind::Scatter, plot(Vec::new())),
            500.0,
            Paper::Light,
        );
        let drawn = scene(&chart, 500.0, Paper::Light).unwrap();
        let (before, after) = (lines(&bare.unwrap()), lines(&drawn));
        // the axis reaches 9 now, so the grid may differ: the two paths are the last lines
        assert!(after.len() >= before.len() + 2);
        let across = &after[after.len() - 2];
        let spike = &after[after.len() - 1];
        // the line runs across level; the spike runs straight down from its point to the axis
        assert!(across[1][0] > across[0][0] && across[0][1] == across[1][1]);
        assert!(spike[0][0] == spike[1][0] && spike[1][1] > spike[0][1]);
        // the label of the line that ends at the right side stays inside the plot
        assert!(drawn.shapes.iter().any(|s| matches!(s,
            Shape::Text { text, x, anchor: Anchor::End, .. } if text == "goal" && *x < across[1][0])));
        // Vega-Lite: a rule from the left edge to the right one, and down to the bottom
        let spec = serde_json::to_string(&chart.vega_lite()).unwrap();
        assert!(spec.contains(r#""x2":{"value":"width"}"#), "{spec}");
        assert!(spec.contains(r#""y2":{"value":"height"}"#), "{spec}");
        assert!(spec.contains(r#""text":{"value":"goal"}"#), "{spec}");
    }

    fn merges() -> (Vec<String>, Vec<usize>, Vec<Merge>) {
        let items = ["a", "b", "c", "d"].map(String::from).to_vec();
        let merge = |left, right, rescaled| Merge {
            left,
            right,
            height: rescaled,
            rescaled,
        };
        // a and b first, then c and d, then the two pairs
        let merges = vec![merge(0, 1, 1.0), merge(2, 3, 5.0), merge(0, 2, 25.0)];
        (items, vec![0, 1, 2, 3], merges)
    }

    #[test]
    fn icicle_levels_say_which_items_share_a_cluster() {
        let (_, order, merges) = merges();
        let levels = cluster_levels(4, &order, &merges, &[]);
        let shown: Vec<(usize, Vec<usize>)> = levels;
        assert_eq!(shown[0], (1, vec![0, 0, 0, 0]));
        assert_eq!(shown[1], (2, vec![0, 0, 2, 2]));
        assert_eq!(shown[2], (3, vec![0, 0, 2, 3]));
        assert_eq!(cluster_levels(4, &order, &merges, &[2]).len(), 1);
    }

    #[test]
    fn a_dendrogram_joins_at_the_rescaled_distance() {
        let (items, order, merges) = merges();
        let plot = Plot::Merges {
            items,
            order,
            merges,
            solutions: Vec::new(),
        };
        let s = scene(
            &plot_chart(ChartKind::Dendrogram, plot),
            500.0,
            Paper::Light,
        )
        .unwrap();
        let petrol = crate::picture::Palette::of(Paper::Light).ramp[0];
        let joins: Vec<f32> = s
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line { points, color, .. } if *color == petrol => Some(points[1][0]),
                _ => None,
            })
            .collect();
        assert_eq!(joins.len(), 3);
        // 1, 5 and 25 on a 0 to 25 axis
        let per = (joins[2] - joins[0]) / 24.0;
        assert!((joins[1] - joins[0] - 4.0 * per).abs() < 0.01);
        assert!(texts(&s).contains(&"a"));
    }

    #[test]
    fn a_tree_puts_parents_over_the_middle_of_their_children() {
        let node = |id, parent, split: &str| TreeNode {
            id,
            parent,
            split: split.into(),
            statistics: vec![("n".into(), Cell::Number(10.0))],
        };
        let nodes = vec![
            node(0, None, ""),
            node(1, Some(0), "plan = 1"),
            node(2, Some(0), "plan = 2; 3"),
        ];
        let s = scene(
            &plot_chart(ChartKind::TreeDiagram, Plot::Tree { nodes }),
            500.0,
            Paper::Light,
        )
        .unwrap();
        let tint = crate::picture::Palette::of(Paper::Light).tint;
        let boxes: Vec<(f32, f32)> = s
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { x, w, fill, .. } if *fill == tint => Some((*x + w / 2.0, *w)),
                _ => None,
            })
            .collect();
        assert_eq!(boxes.len(), 3);
        assert!((boxes[0].0 - (boxes[1].0 + boxes[2].0) / 2.0).abs() < 0.01);
        let t = texts(&s);
        assert!(t.contains(&"Node 2") && t.contains(&"plan = 2; 3") && t.contains(&"n: 10"));
    }

    #[test]
    fn a_territorial_map_fills_each_region_and_names_its_center() {
        // the box from (-4, -2) to (4, 2) split at x = 1 between two groups
        let region = |name: &str, center, vertices: Vec<[f64; 2]>| Region {
            name: name.into(),
            center,
            vertices,
        };
        let regions = vec![
            region(
                "Walk",
                [-2.0, 0.5],
                vec![[-4.0, -2.0], [1.0, -2.0], [1.0, 2.0], [-4.0, 2.0]],
            ),
            region(
                "Cycle",
                [3.0, -1.0],
                vec![[1.0, -2.0], [4.0, -2.0], [4.0, 2.0], [1.0, 2.0]],
            ),
            // a group that wins nowhere has no polygon, only its center
            region("Bus", [0.0, 0.0], Vec::new()),
        ];
        let chart = plot_chart(ChartKind::TerritorialMap, Plot::Regions { regions });
        for paper in [Paper::Light, Paper::Dark] {
            let s = scene(&chart, 500.0, paper).unwrap();
            let polygons: Vec<&Vec<[f32; 2]>> = s
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Polygon { points, fill } if fill.a == 70 => Some(points),
                    _ => None,
                })
                .collect();
            assert_eq!(polygons.len(), 2);
            // the regions fill the plot from edge to edge, the border five eighths across
            let (left, right) = (polygons[0][0][0], polygons[1][1][0]);
            let border = polygons[0][1][0];
            assert!((border - left - 0.625 * (right - left)).abs() < 0.01);
            assert_eq!(polygons[1][0][0], border);
            let ink = crate::picture::Palette::of(paper).ink;
            let centers = s
                .shapes
                .iter()
                .filter(|s| matches!(s, Shape::Circle { fill, .. } if *fill == ink));
            assert_eq!(centers.count(), 3);
            let t = texts(&s);
            assert!(t.contains(&"Walk") && t.contains(&"Cycle") && t.contains(&"Bus"));
        }
    }

    #[test]
    fn a_scatterplot_matrix_draws_each_case_in_every_cell_off_the_diagonal() {
        let axis = |title: &str| ChartAxis::titled(title);
        let case = |values: [f64; 3]| crate::plot::CaseValues {
            values: values.to_vec(),
            label: None,
        };
        let plot = Plot::Matrix {
            variables: vec![axis("Speed"), axis("Load"), axis("Heat")],
            groups: vec![CaseGroup {
                name: String::new(),
                // the last case misses Load, so it shows only in the two cells of Speed and Heat
                cases: vec![
                    case([1.0, 4.0, 7.0]),
                    case([2.0, 6.0, 5.0]),
                    case([3.0, f64::NAN, 9.0]),
                ],
            }],
        };
        let s = scene(&plot_chart(ChartKind::Scatter, plot), 600.0, Paper::Light).unwrap();
        let dots = s
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Circle { .. }))
            .count();
        assert_eq!(dots, 2 * 6 + 2);
        let texts = texts(&s);
        for name in ["Speed", "Load", "Heat"] {
            assert!(texts.contains(&name), "{texts:?}");
        }
    }

    #[test]
    fn matrix_labels_break_in_their_cell_and_point_labels_stay_one_line() {
        let axis = |title: &str| ChartAxis::titled(title);
        let case = |values: [f64; 2], label: &str| crate::plot::CaseValues {
            values: values.to_vec(),
            label: Some(label.into()),
        };
        let plot = Plot::Matrix {
            variables: vec![axis("Top \\n speed"), axis("Load")],
            groups: vec![CaseGroup {
                name: String::new(),
                cases: vec![case([1.0, 4.0], "Unit \\n one"), case([2.0, 6.0], "Two")],
            }],
        };
        let s = scene(&plot_chart(ChartKind::Scatter, plot), 600.0, Paper::Light).unwrap();
        let texts = texts(&s);
        for line in ["Top", "speed", "Unit one"] {
            assert!(texts.contains(&line), "{line}: {texts:?}");
        }
        assert!(texts.iter().all(|t| !t.contains('\\')), "{texts:?}");
    }

    #[test]
    fn a_survival_curve_is_drawn_in_flat_and_upright_strokes_with_censored_ticks() {
        // two events, at 2 and 5, and a censored time at 3, corners doubled as KM gives them
        let p = |x: f64, y: f64, censored: bool| Point {
            x,
            y,
            z: None,
            label: censored.then(|| "Censored".to_string()),
        };
        let points = vec![
            p(0.0, 1.0, false),
            p(2.0, 1.0, false),
            p(2.0, 0.75, false),
            p(3.0, 0.75, true),
            p(5.0, 0.75, false),
            p(5.0, 0.25, false),
            p(6.0, 0.25, false),
        ];
        let plot = Plot::Points {
            groups: vec![PointGroup {
                name: "Plan".into(),
                points,
            }],
            lines: Vec::new(),
            z_axis: None,
            paths: Vec::new(),
        };
        let s = scene(&plot_chart(ChartKind::Line, plot), 600.0, Paper::Light).unwrap();
        let strokes: Vec<&Vec<[f32; 2]>> = s
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line { points, width, .. } if *width >= 1.5 => Some(points),
                _ => None,
            })
            .collect();
        // the curve and one tick
        assert_eq!(strokes.len(), 2);
        for stroke in &strokes {
            for w in stroke.windows(2) {
                let flat = (w[0][1] - w[1][1]).abs() < 1e-3;
                let upright = (w[0][0] - w[1][0]).abs() < 1e-3;
                assert!(flat || upright, "{w:?}");
            }
        }
        assert_eq!(strokes[1].len(), 2);
        assert!(!s.shapes.iter().any(|s| matches!(s, Shape::Circle { .. })));
    }

    #[test]
    fn a_stem_and_leaf_display_stays_a_table() {
        let plot = Plot::StemLeaf(crate::plot::StemLeaf {
            stem_width: 10.0,
            each_leaf: 1.0,
            low_extremes: None,
            lines: Vec::new(),
            high_extremes: None,
        });
        assert!(scene(&plot_chart(ChartKind::StemLeaf, plot), 500.0, Paper::Light).is_none());
    }
}
