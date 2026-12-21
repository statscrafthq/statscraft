//! IGRAPH: the older chart command, run as the GRAPH chart that matches its variables and
//! elements, with boxes, fit lines, category orders and axis titles added here.
//!
//! Rules taken from the manual:
//! - BAR, LINE and AREA summarize Y (a variable with a summary function, or $COUNT or $PCT)
//!   by the categories of X1, a series per category of the COLOR or STYLE variable; STACK
//!   stacks the series. X1 = $CASE draws the value of every case, named by CASELABEL.
//! - PIE: a slice per category of COLOR, sized by SUMMARYVAR ($COUNT, $PCT, or a variable
//!   with a function); X1, Y and STACK give a pie per category.
//! - BOX: Tukey's boxes of Y; outliers lie 1.5 to 3 box lengths out, extremes further.
//! - ERRORBAR: means of Y with CI(level), SD(n) or SE(n) bars, alone or on a bar or line chart.
//! - HISTOGRAM: X1 binned, counted with Y = $COUNT or as percentages with $PCT; CUM adds up
//!   the bins, CURVE adds the normal curve.
//! - SCATTER: Y against X1, X2 a third axis, groups by COLOR or STYLE; FITLINE adds a least
//!   squares line, one through the origin, the mean of Y, or a local linear regression (LLR),
//!   over all points (TOTAL) or per group (MEFFECT). INTERVAL adds bands for the mean or for
//!   single cases around a straight fit; SPIKE=ON joins each point to its fit.
//! - REFLINE draws a line at a value of the X1 or Y variable, its label with LABEL=ON and
//!   spikes to it with SPIKE=ON. On a bar, line or area chart it lies across the value axis.
//!   SPIKE joins every point to an axis, the corner, the origin or the centroid of its group.
//! - PANEL: a chart per combination of the panel variables' categories. CATORDER orders the
//!   categories by value, label, count or first occurrence. COORDINATE=HORIZONTAL turns bars
//!   on their side. NORMALIZE stacks to 100%.
//!
//! Where the manual is silent:
//! - BAR, LINE and AREA without a function take the MEAN; COLOR or STYLE without CLUSTER or
//!   STACK cluster the bars. A COLOR variable without TYPE splits the chart unless it is a
//!   scale variable, whose colors are only a look.
//! - Fit lines go through the points drawn, each case once, unweighted, as GRAPH draws them.
//! - Bands: the t interval at the level with the residual degrees of freedom (n - 2 for a
//!   regression line, n - 1 through the origin or at the mean); a fit with none has no bands
//!   and says so in the footnote.
//! - LLR: at each x, the least squares line of the points weighted by the kernel, at a
//!   bandwidth of 1.06 min(sd, IQR / 1.34) n^(-1/5) of x times X1MULTIPLIER. The kernels are
//!   scaled to the variance of the normal one. CONSTRAINED gives every group the bandwidth of
//!   all points; FAST gives each its own. The curve breaks where no point has weight.
//! - In two dimensions FLOOR, the plane of X1 and X2, is the x axis, as X1 is. Spikes are
//!   drawn on a two-axis scatterplot only, reference lines also on bar, line and area charts.
//!   There REFLINE names the Y variable, whose summary the value axis shows (a line at a
//!   category of X1 is not drawn), takes no SPIKE=ON, as there are no points, and does not go
//!   with NORMALIZE, whose axis is in percentages.
//! - MISSING takes the keywords of GRAPH; by default a case missing on any variable of the
//!   chart is left out.

use super::{Class, Context, category, class_of, distinct, numeric, valid};
use crate::chart::{self, Axis, Chart, ChartKind, Grouping, Orientation, Statistic};
use crate::correlations::{exponent, scale};
use crate::descriptives::case_weights;
use crate::examine::{Distribution, short};
use crate::expr::scaled_sum;
use crate::matrix::Product;
use crate::matrix_functions::unit_scale;
use crate::plot::{At, AxisEnd, BoxSummary, Mark, Plot, PlotPath, Point, ReferenceLine};
use crate::{Cell, Engine, Error, Table};
use statscraft_data::{Dataset, Measure, Value, Variable};
use statscraft_syntax::{
    Graph, GraphChart, GraphData, GraphFunction as F, GraphPanel, GraphSummary, Igraph,
    IgraphBands, IgraphElement as E, IgraphFit, IgraphKernel, IgraphOrder, IgraphOrderBy,
    IgraphRole, IgraphSpike, IgraphVar, VarItem,
};
use std::borrow::Cow;

fn fail<T>(message: impl Into<String>) -> Result<T, Error> {
    Err(Error(format!("IGRAPH: {}", message.into())))
}

fn name_of(role: Option<&IgraphRole>) -> Option<&str> {
    match role.map(|r| &r.var) {
        Some(IgraphVar::Var(name)) => Some(name),
        _ => None,
    }
}

/// A title, subtitle or caption, its `\n` line breaks as spaces.
fn joined(text: &Option<String>) -> Option<String> {
    text.as_ref()
        .map(|t| t.split("\\n").collect::<Vec<_>>().join(" "))
}

/// The GRAPH command of an IGRAPH command and what is added to its charts.
struct Plan {
    graph: Graph,
    /// The legend variable that splits the chart, if any.
    legend: Option<String>,
    /// The element that draws the chart.
    main: E,
    fit: Vec<E>,
    reflines: Vec<Refline>,
    spike: Option<IgraphSpike>,
}

/// A REFLINE on the plot: across at a y value, or upright at an x value.
struct Refline {
    upright: bool,
    value: f64,
    label: Option<String>,
    spike: bool,
}

/// The summary of Y for a bar, line or area chart: $COUNT and $PCT take no function, a
/// variable takes MEAN unless one is given.
fn y_summary(c: &Igraph, function: Option<F>, what: &str) -> Result<GraphSummary, Error> {
    let summary = |function, variables| GraphSummary {
        function,
        variables,
    };
    match (c.y.as_ref().map(|r| &r.var), function) {
        (Some(IgraphVar::Count | IgraphVar::Pct), Some(_)) => fail(format!(
            "{what} takes no summary function when Y is $COUNT or $PCT"
        )),
        (Some(IgraphVar::Count), None) => Ok(summary(F::Count, Vec::new())),
        (Some(IgraphVar::Pct), None) => Ok(summary(F::Pct, Vec::new())),
        (Some(IgraphVar::Var(name)), function) => {
            let function = function.unwrap_or(F::Mean);
            if c.y.as_ref().and_then(|r| r.scale) == Some(false) && function != F::Mode {
                return fail(format!("a categorical Y takes only MODE on {what}"));
            }
            Ok(summary(function, vec![VarItem::Name(name.clone())]))
        }
        (Some(IgraphVar::Case), _) => fail("$CASE goes on X1"),
        (None, _) => fail(format!("{what} needs Y: a variable, $COUNT or $PCT")),
    }
}

/// The variable a role must hold.
fn needed<'a>(role: Option<&'a IgraphRole>, what: &str) -> Result<&'a str, Error> {
    match name_of(role) {
        Some(name) => Ok(name),
        None => fail(format!("{what} needs a variable")),
    }
}

/// The GRAPH command of an IGRAPH command, with the notes the run needs; None when there is
/// no chart element.
fn plan(c: &Igraph, data: &Dataset, ignored: &mut Vec<String>) -> Result<Option<Plan>, Error> {
    let (mut main, mut bars, mut fit, mut extra) = (None, None, Vec::new(), false);
    for element in &c.elements {
        match element {
            E::ErrorBar(interval) if bars.is_none() => bars = Some(*interval),
            E::FitLine { .. } => fit.push(element.clone()),
            E::ErrorBar(_) => extra = true,
            _ if main.is_none() => main = Some(element.clone()),
            _ => extra = true,
        }
    }
    let fits = matches!(
        (&main, bars.is_some(), !fit.is_empty()),
        (_, false, false)
            | (Some(E::Bar(_) | E::Line(_)) | None, true, false)
            | (Some(E::Scatter), false, true)
    );
    if extra || !fits {
        return fail(
            "this mix of elements cannot be drawn: a chart takes one of BAR, LINE, AREA, PIE, \
             BOX, ERRORBAR, HISTOGRAM and SCATTER, with ERRORBAR also on a bar or line chart and \
             FITLINE on a scatterplot",
        );
    }
    let Some(main) = main.or(bars.map(E::ErrorBar)) else {
        return Ok(None);
    };
    if !fit.is_empty() && c.x2.is_some() {
        return fail("a fit line over three axes cannot be drawn");
    }
    // the legend variable: COLOR or STYLE, categorical
    let mut legend: Option<(String, bool)> = None;
    for (what, role) in [("COLOR", &c.color), ("STYLE", &c.style)] {
        let Some(role) = role else { continue };
        let IgraphVar::Var(name) = &role.var else {
            return fail(format!("{what} takes a variable"));
        };
        let variable = data.variable(name)?;
        let scale = role
            .scale
            .unwrap_or(!variable.is_string() && variable.measure() == Measure::Scale);
        if scale {
            ignored.push(format!("{what} TYPE=SCALE"));
            continue;
        }
        let stack = role.stack == Some(true);
        match &legend {
            Some((other, _)) if !other.eq_ignore_ascii_case(name) => {
                return fail(
                    "COLOR and STYLE name different variables; the chart takes one legend variable",
                );
            }
            Some((_, stacked)) => legend = Some((name.clone(), stack || *stacked)),
            None => legend = Some((name.clone(), stack)),
        }
    }
    if c.size.is_some() {
        ignored.push("SIZE".into());
    }
    let (legend_name, stacked) = match &legend {
        Some((name, stacked)) => (Some(name.clone()), *stacked),
        None => (None, false),
    };
    let three = matches!(main, E::Scatter) && c.x2.is_some();
    if c.x2.is_some() && !three {
        return fail("X2, a third axis, is drawn on a scatterplot only");
    }
    if c.three && !three {
        ignored.push("COORDINATE=THREE".into());
    }
    if c.horizontal && !matches!(main, E::Bar(_) | E::Line(_) | E::Area(_)) {
        ignored.push("COORDINATE=HORIZONTAL".into());
    }
    let x1 = c.x1.as_ref().map(|r| &r.var);
    if matches!(x1, Some(IgraphVar::Count | IgraphVar::Pct)) {
        return fail("$COUNT and $PCT go on Y");
    }
    let mut by: Vec<String> = name_of(c.x1.as_ref())
        .into_iter()
        .map(String::from)
        .collect();
    by.extend(legend_name.clone());
    let mut panel = GraphPanel {
        columns: c.panel.clone(),
        rows: Vec::new(),
    };
    let what = match &main {
        E::Bar(_) => "BAR",
        E::Line(_) => "LINE",
        E::Area(_) => "AREA",
        _ => "",
    };
    let data_of = |function| -> Result<GraphData, Error> {
        if x1 == Some(&IgraphVar::Case) {
            let y = needed(
                c.y.as_ref(),
                &format!("{what} of every case (X1 = $CASE): Y"),
            )?;
            return Ok(GraphData::Values {
                variables: vec![VarItem::Name(y.into())],
                by: c.case_label.clone(),
            });
        }
        Ok(GraphData::Summary {
            functions: vec![y_summary(c, function, what)?],
            by: by.clone(),
        })
    };
    let chart = match &main {
        E::Bar(function) => GraphChart::Bar {
            stacked,
            data: data_of(*function)?,
        },
        E::Line(function) => GraphChart::Line {
            area: false,
            data: data_of(*function)?,
        },
        E::Area(function) => GraphChart::Line {
            area: true,
            data: data_of(*function)?,
        },
        E::Pie(function) => {
            let Some(slices) = legend_name.clone() else {
                return fail("PIE needs a categorical COLOR or STYLE variable for its slices");
            };
            let summary = match (c.summary_var.as_ref().map(|r| &r.var), function) {
                (None | Some(IgraphVar::Count), None) => GraphSummary {
                    function: F::Count,
                    variables: Vec::new(),
                },
                (Some(IgraphVar::Pct), None) => GraphSummary {
                    function: F::Pct,
                    variables: Vec::new(),
                },
                (Some(IgraphVar::Var(name)), Some(function)) => GraphSummary {
                    function: *function,
                    variables: vec![VarItem::Name(name.clone())],
                },
                (Some(IgraphVar::Var(_)), None) => {
                    return fail(
                        "PIE needs a summary function, such as PIE (SUM), for a SUMMARYVAR variable",
                    );
                }
                _ => return fail("PIE takes a summary function only with a SUMMARYVAR variable"),
            };
            // a pie per category of X1, STACK and Y
            panel
                .columns
                .extend(name_of(c.x1.as_ref()).map(String::from));
            panel.columns.extend(c.stack.clone());
            panel.rows.extend(name_of(c.y.as_ref()).map(String::from));
            GraphChart::Pie(GraphData::Summary {
                functions: vec![summary],
                by: vec![slices],
            })
        }
        E::Box { outliers, extremes } => GraphChart::Boxes {
            variable: needed(c.y.as_ref(), "BOX: Y")?.into(),
            by,
            outliers: *outliers,
            extremes: *extremes,
        },
        E::ErrorBar(interval) => GraphChart::ErrorBar {
            interval: *interval,
            variables: vec![VarItem::Name(needed(c.y.as_ref(), "ERRORBAR: Y")?.into())],
            by,
        },
        E::Histogram { cumulative, curve } => {
            if legend.is_some() {
                return fail(
                    "a histogram takes no COLOR or STYLE variable; PANEL gives one per group",
                );
            }
            if *cumulative && *curve {
                return fail("a cumulative histogram takes no normal curve");
            }
            if matches!(
                c.y.as_ref().map(|r| &r.var),
                Some(IgraphVar::Var(_) | IgraphVar::Case)
            ) {
                return fail("HISTOGRAM counts its cases: Y is $COUNT or $PCT");
            }
            GraphChart::Histogram {
                variable: needed(c.x1.as_ref(), "HISTOGRAM: X1")?.into(),
                normal: *curve,
            }
        }
        _ => {
            let x = needed(c.x1.as_ref(), "SCATTER: X1")?.to_string();
            let y = needed(c.y.as_ref(), "SCATTER: Y")?.to_string();
            let names = c.point_label.clone();
            match name_of(c.x2.as_ref()) {
                Some(z) => GraphChart::Xyz {
                    x,
                    y,
                    z: z.into(),
                    control: legend_name.clone(),
                    names,
                },
                None => GraphChart::Scatter {
                    x,
                    y,
                    control: legend_name.clone(),
                    names,
                },
            }
        }
    };
    let interval = match main {
        E::Bar(_) | E::Line(_) => bars,
        _ => None,
    };
    let graph = Graph {
        title: joined(&c.title).into_iter().collect(),
        subtitle: joined(&c.subtitle),
        footnote: joined(&c.caption).into_iter().collect(),
        chart,
        listwise: c.listwise,
        report: c.report,
        include: c.include,
        template: false,
        panel: (!panel.columns.is_empty() || !panel.rows.is_empty()).then_some(panel),
        interval,
    };
    let marks = c.refline.is_some() || c.spike.is_some();
    let scatter = matches!(main, E::Scatter);
    // a bar, line or area chart takes reference lines across its value axis
    let summary = matches!(main, E::Bar(_) | E::Line(_) | E::Area(_));
    if c.spike.is_some() && !scatter {
        return fail("SPIKE joins the points of a scatterplot, and this chart has none");
    }
    if c.refline.is_some() && !scatter && !summary {
        return fail("REFLINE is drawn on a scatterplot and on a bar, line or area chart");
    }
    if (marks && c.x2.is_some()) || c.spike == Some(IgraphSpike::X2) {
        return fail("reference lines and spikes over three axes (X2) cannot be drawn");
    }
    if summary && c.refline.is_some() && c.normalize {
        return fail(
            "REFLINE gives a value of Y, and NORMALIZE turns the axis into percentages of the \
             stack, so the line would have no place on it",
        );
    }
    let mut reflines = Vec::new();
    if let Some(line) = &c.refline {
        let on = |role| name_of(role).is_some_and(|n: &str| n.eq_ignore_ascii_case(&line.variable));
        let axes = [
            (false, on(c.y.as_ref())),
            (true, on(c.x1.as_ref()) && scatter),
        ];
        if summary && !axes[0].1 {
            return fail(format!(
                "REFLINE names {}; on a bar, line or area chart it names the Y variable, whose \
                 summary the value axis shows",
                line.variable
            ));
        }
        if summary && line.spike {
            return fail(
                "SPIKE=ON of REFLINE joins points to the line; a bar, line or area chart has none",
            );
        }
        if !axes.iter().any(|(_, on)| *on) {
            return fail(format!(
                "REFLINE names {}, which is on neither X1 nor Y",
                line.variable
            ));
        }
        if (axes[0].1 && c.y.as_ref().and_then(|r| r.scale) == Some(false))
            || (axes[1].1 && c.x1.as_ref().and_then(|r| r.scale) == Some(false))
        {
            return fail("REFLINE needs a numeric scale, not a categorical position");
        }
        let variable = data.variable(&line.variable)?;
        let label = line.label.then(|| {
            variable
                .value_labels()
                .iter()
                .find(|(v, _)| *v == Value::Number(line.value))
                .map(|(_, label)| label.clone())
                .unwrap_or_else(|| line.value.to_string())
        });
        for (upright, _) in axes.into_iter().filter(|(_, on)| *on) {
            reflines.push(Refline {
                upright,
                value: line.value,
                label: label.clone(),
                spike: line.spike,
            });
        }
    }
    Ok(Some(Plan {
        graph,
        legend: legend_name,
        main,
        fit,
        reflines,
        spike: c.spike,
    }))
}

/// The categories of a variable in the order CATORDER asks for: the value of each with its
/// label.
fn order_of(
    data: &Dataset,
    shown: &crate::shown::Shown,
    order: &IgraphOrder,
) -> Result<Vec<(Cell, String)>, Error> {
    let variable = data.variable(&order.variable)?;
    let weights = case_weights(data)?;
    // (key, weighted count, first case)
    let mut seen: Vec<(super::Key, f64, usize)> = Vec::new();
    for case in 0..data.case_count() {
        let Some(key) = class_of(&variable, case, true).key else {
            continue;
        };
        let w = weights.as_ref().map_or(1.0, |w| w[case]).max(0.0);
        match seen.iter_mut().find(|s| s.0 == key) {
            Some(s) => s.1 += w,
            None => seen.push((key, w, case)),
        }
    }
    let label = |key: &super::Key| shown.value(&variable, key);
    seen.sort_by(|a, b| match order.by {
        IgraphOrderBy::Value => a.0.compare(&b.0),
        IgraphOrderBy::Label => label(&a.0).cmp(&label(&b.0)),
        IgraphOrderBy::Count => a.1.total_cmp(&b.1).then_with(|| a.0.compare(&b.0)),
        IgraphOrderBy::Occurrence => a.2.cmp(&b.2),
    });
    if order.descending {
        seen.reverse();
    }
    Ok(seen
        .into_iter()
        .map(|(key, ..)| {
            let text = label(&key);
            let cell = match key {
                super::Key::Number(n) => Cell::Number(n),
                super::Key::Text(t) => Cell::Text(t),
            };
            (cell, text)
        })
        .collect())
}

/// Reorders `items` by the rank of each; unranked ones go last in their order.
fn permute<T: Clone>(items: &mut Vec<T>, rank: &[usize]) {
    let mut index: Vec<usize> = (0..items.len()).collect();
    index.sort_by_key(|&i| rank.get(i).copied().unwrap_or(usize::MAX));
    *items = index.iter().map(|&i| items[i].clone()).collect();
}

/// Puts the categories, series or boxes of `variable` in the order of `list`.
fn reorder(chart: &mut Chart, variable: &str, list: &[(Cell, String)], plan: &Plan) {
    let rank = |cell: &Cell| {
        list.iter()
            .position(|(c, _)| c == cell)
            .unwrap_or(usize::MAX)
    };
    let label_rank = |text: &str| {
        list.iter()
            .position(|(_, l)| l == text)
            .unwrap_or(usize::MAX)
    };
    let is = |name: Option<&str>| name.is_some_and(|n| n.eq_ignore_ascii_case(variable));
    if let Some(Plot::Boxes { boxes }) = &mut chart.plot {
        let by_x = is(chart.category_axis.variable.as_deref());
        let by_legend = is(plan.legend.as_deref());
        let ranks: Vec<usize> = boxes
            .iter()
            .map(|b| match (by_x, by_legend) {
                (true, _) => label_rank(&b.label),
                (_, true) => b.group.as_deref().map_or(usize::MAX, label_rank),
                _ => 0,
            })
            .collect();
        permute(boxes, &ranks);
        return;
    }
    if is(chart.category_axis.variable.as_deref()) && !chart.categories.is_empty() {
        let ranks: Vec<usize> = chart.categories.iter().map(|c| rank(&c.value)).collect();
        permute(&mut chart.categories, &ranks);
        for series in &mut chart.series {
            permute(&mut series.values, &ranks);
        }
        if let Some(bars) = &mut chart.error_bars {
            for list in bars.margins.iter_mut().chain(bars.lower.iter_mut()) {
                permute(list, &ranks);
            }
        }
    }
    if chart
        .series
        .iter()
        .any(|s| is(s.variable.as_deref()) && s.value != Cell::Empty)
    {
        let ranks: Vec<usize> = chart.series.iter().map(|s| rank(&s.value)).collect();
        permute(&mut chart.series, &ranks);
        if let Some(bars) = &mut chart.error_bars {
            permute(&mut bars.margins, &ranks);
            if bars.lower.len() == ranks.len() {
                permute(&mut bars.lower, &ranks);
            }
        }
    }
}

// Keep straight fit moments in binary units so rounding a prediction cannot
// erase a small residual. Local fits need these units only across wide ranges.
mod wide {
    use super::{Coordinate, IgraphFit, Point, exponent, scale};
    use num_bigint::{BigInt, Sign};

    const UNIT: i32 = f64::MIN_EXP - f64::MANTISSA_DIGITS as i32;

    fn needed(values: impl Iterator<Item = f64>) -> bool {
        let (mut lo, mut hi) = (i32::MAX, i32::MIN);
        for v in values.filter(|&v| v != 0.0) {
            let e = exponent(v);
            lo = lo.min(e);
            hi = hi.max(e);
            if hi - lo > f64::MANTISSA_DIGITS as i32 {
                return true;
            }
        }
        false
    }

    pub(super) fn wide_range(points: &[&Point]) -> bool {
        needed(points.iter().map(|p| p.y)) || needed(points.iter().map(|p| p.x))
    }

    fn parts(v: f64) -> (i128, usize) {
        let e = exponent(v) - 52;
        (scale(v, -e) as i128, (e - UNIT) as usize)
    }

    fn units(v: f64) -> BigInt {
        let (m, shift) = parts(v);
        BigInt::from(m) << shift
    }

    // Round the quotient once, including when its last bit is subnormal.
    fn ratio(n: BigInt, d: &BigInt, shift: i32) -> f64 {
        if n == BigInt::ZERO {
            return 0.0;
        }
        let (a, b) = (n.magnitude(), d.magnitude());
        let e = a.bits() as i32 - b.bits() as i32;
        let below = (a << (-e).max(0) as usize) < (b << e.max(0) as usize);
        let unit = (shift + e - i32::from(below) - 52).max(UNIT);
        let a = a << (shift - unit).max(0) as usize;
        let b = b << (unit - shift).max(0) as usize;
        let q = &a / &b;
        let twice = (a - &q * &b) << 1usize;
        let round = twice > b || (twice == b && q.bit(0));
        let v = scale((u64::try_from(q).unwrap() + u64::from(round)) as f64, unit);
        if n.sign() == Sign::Minus { -v } else { v }
    }

    // The common binary unit cancels between squared distances and bandwidth squared.
    pub(super) fn distance_difference(a: f64, b: f64, x: f64) -> BigInt {
        let (a, b) = (units(a), units(b));
        (&a - &b) * (a + b - (units(x) << 1usize))
    }

    pub(super) fn normal_weight(a: f64, b: f64, x: f64, h: f64) -> f64 {
        let h = units(h);
        (-ratio(distance_difference(a, b, x), &(&h * &h), -1)).exp()
    }

    pub(super) fn mean(values: impl ExactSizeIterator<Item = f64> + Clone) -> f64 {
        if needed(values.clone()) {
            let n = BigInt::from(values.len());
            ratio(values.map(units).sum(), &n, UNIT)
        } else {
            Coordinate::new(values.map(|v| (v, 1.0)), false).mean()
        }
    }

    pub(super) struct Line {
        intercept: BigInt,
        slope: BigInt,
        denominator: BigInt,
    }

    impl Line {
        pub(super) fn straight(
            points: &[&Point],
            method: IgraphFit,
            bands: bool,
        ) -> (Self, (f64, i32)) {
            let [mut x, mut y, mut xx, mut xy, mut yy] = [const { BigInt::ZERO }; 5];
            for p in points {
                // Multiply the two 53-bit significands before shifting into common units.
                let (b, j) = parts(p.y);
                y += BigInt::from(b) << j;
                if bands {
                    yy += BigInt::from(b * b) << (2 * j);
                }
                if method != IgraphFit::Mean {
                    let (a, i) = parts(p.x);
                    x += BigInt::from(a) << i;
                    xx += BigInt::from(a * a) << (2 * i);
                    xy += BigInt::from(a * b) << (i + j);
                }
            }
            let line = if method == IgraphFit::Origin {
                Self {
                    intercept: BigInt::ZERO,
                    slope: xy.clone(),
                    denominator: xx,
                }
            } else {
                Self::centered(
                    BigInt::from(points.len()),
                    x,
                    &y,
                    xx,
                    &xy,
                    BigInt::from(1),
                    BigInt::ZERO,
                )
            };
            let residual = if bands {
                // The fitted values are orthogonal to the residuals.
                let sum = yy * &line.denominator - y * &line.intercept - xy * &line.slope;
                line.scaled_square(sum, UNIT)
            } else {
                (0.0, 0)
            };
            (line, residual)
        }

        pub(super) fn fit<'a>(
            rows: impl Iterator<Item = (&'a Point, f64)>,
            site: f64,
            mass: f64,
        ) -> Self {
            let site = units(site);
            let [mut w, mut x, mut y, mut xx, mut xy] = [const { BigInt::ZERO }; 5];
            // Relative weights off the nearest site share a factor. Cancel it
            // from the slope equation even when it rounds to zero.
            let (one, mass) = if mass == 1.0 {
                (BigInt::from(1), BigInt::from(1))
            } else {
                (units(1.0), units(mass))
            };
            for (p, weight) in rows {
                let a = units(p.x) - &site;
                let b = units(p.y);
                let weight = units(weight);
                let level = &weight * if a == BigInt::ZERO { &one } else { &mass };
                w += &level;
                y += level * &b;
                let wx = weight * &a;
                xx += &wx * a;
                xy += &wx * b;
                x += wx;
            }
            Self::centered(w, x, &y, xx, &xy, mass, site)
        }

        fn centered(
            w: BigInt,
            x: BigInt,
            y: &BigInt,
            xx: BigInt,
            xy: &BigInt,
            mass: BigInt,
            site: BigInt,
        ) -> Self {
            let mx = mass * &x;
            let denominator = &w * &xx - &mx * &x;
            if denominator == BigInt::ZERO {
                return Self {
                    intercept: y.clone(),
                    slope: BigInt::ZERO,
                    denominator: w,
                };
            }
            let slope = w * xy - x * y;
            let intercept = y * xx - mx * xy - &slope * site;
            Self {
                intercept,
                slope,
                denominator,
            }
        }

        pub(super) fn at(&self, x: f64, shift: i32) -> f64 {
            ratio(
                &self.intercept + &self.slope * units(x),
                &self.denominator,
                UNIT + shift,
            )
        }

        // Keep the exponent of the square root separate until the width is added.
        fn scaled_square(&self, numerator: BigInt, unit: i32) -> (f64, i32) {
            if numerator == BigInt::ZERO {
                return (0.0, 0);
            }
            let shift = (self.denominator.bits() as i32 - numerator.bits() as i32) / 2;
            (ratio(numerator, &self.denominator, 2 * shift), shift - unit)
        }

        pub(super) fn origin_leverage(&self, x: f64, individual: bool) -> (f64, i32) {
            let (m, shift) = parts(x);
            let mut square = BigInt::from(m * m) << (2 * shift);
            if individual {
                square += &self.denominator;
            }
            self.scaled_square(square, 0)
        }

        // Combine the scaled interval width with the prediction before rounding.
        pub(super) fn adjusted(&self, x: f64, offset: f64, shift: i32) -> f64 {
            if !offset.is_finite() {
                return offset;
            }
            let prediction = &self.intercept + &self.slope * units(x);
            let sum = (prediction << shift.max(0) as usize)
                + ((units(offset) * &self.denominator) << (-shift).max(0) as usize);
            ratio(sum, &self.denominator, UNIT - shift.max(0))
        }

        pub(super) fn slope(&self, shift: i32) -> f64 {
            ratio(self.slope.clone(), &self.denominator, shift)
        }
    }
}

/// Keep the mean in two parts so a narrow spread survives a large translation.
/// For data spanning zero, sum the signed values directly to retain cancellation.
struct Coordinate {
    scale: f64,
    base: f64,
    offset: f64,
}

impl Coordinate {
    fn new(values: impl Iterator<Item = (f64, f64)> + Clone, origin: bool) -> Self {
        let (lo, hi) = values
            .clone()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), (v, _)| {
                (lo.min(v), hi.max(v))
            });
        let scale = unit_scale(lo.abs().max(hi.abs()));
        let base = if origin {
            0.0
        } else {
            0.0_f64.clamp(lo, hi) * scale
        };
        let offset = if origin {
            0.0
        } else {
            let total = scaled_sum(values.clone().map(|(_, w)| w));
            scaled_sum(values.map(|(v, w)| (v * scale - base) * w)) / total
        };
        Self {
            scale,
            base,
            offset,
        }
    }

    fn delta(&self, value: f64) -> f64 {
        (value * self.scale - self.base) - self.offset
    }

    fn deviation(&self, value: f64) -> Product {
        Product::new(value * self.scale)
            .minus(Product::new(self.base))
            .minus(Product::new(self.offset))
    }

    fn mean(&self) -> f64 {
        (self.base + self.offset) / self.scale
    }
}

// Keep the low parts of the deviations when opposing responses cancel.
fn cross<'a>(
    points: impl Iterator<Item = (&'a Point, f64)>,
    x: &Coordinate,
    y: &Coordinate,
) -> f64 {
    points
        .fold(Product::default(), |sum, (p, w)| {
            sum.plus(
                x.deviation(p.x)
                    .times(y.deviation(p.y))
                    .times(Product::new(w)),
            )
        })
        .0
}

fn equation_number(value: f64) -> String {
    let plain = value.to_string();
    let scientific = format!("{value:e}");
    if scientific.len() < plain.len()
        && (value.fract() != 0.0 || plain.trim_start_matches('-').len() > 17)
    {
        scientific
    } else {
        plain
    }
}

fn equation(line: &ReferenceLine, span: [f64; 2], predict: impl Fn(f64) -> f64) -> String {
    let m = equation_number(line.slope);
    let Some([a, b]) = line.anchor else {
        return format!("y = {} + {m} x", equation_number(line.intercept));
    };
    let close = |v: f64, w: f64| (v.next_down()..=v.next_up()).contains(&w);
    let compact = short(line.intercept)
        .parse::<f64>()
        .expect("formatted intercept");
    let intercept = if close(line.intercept, compact) && compact != 0.0 {
        compact
    } else {
        line.intercept
    };
    // Check the printed terms before adding them. Cancellation can be hidden
    // by rounding the product or by evaluating the sum as a fused operation.
    let centered = [span[0], a, span[1]].into_iter().any(|x| {
        let term = line.slope * x;
        let y = intercept + term;
        let fitted = predict(x);
        y.abs() < intercept.abs().min(term.abs())
            || !close(fitted, y)
            || (y != fitted && b + line.slope * (x - a) == fitted && span.contains(&a))
    });
    // Suppress roundoff below the decimal precision of the rise, not the height.
    let significant = |v: f64| format!("{:.*e}", f64::DIGITS as usize - 1, v);
    let correction = line.anchor_correction.filter(|&c| {
        span.iter().any(|&x| {
            let rise = line.slope * (x - a);
            significant(rise) != significant(rise + c)
        })
    });
    if let Some(c) = correction {
        format!(
            "y = {} + ({} + {m} (x - {}))",
            equation_number(b),
            equation_number(c),
            equation_number(a)
        )
    } else if centered {
        format!(
            "y = {} + {m} (x - {})",
            equation_number(b),
            equation_number(a)
        )
    } else {
        format!("y = {} + {m} x", equation_number(intercept))
    }
}

/// The normal reference bandwidth of the x values, 1.06 min(sd, IQR / 1.34) n^(-1/5); the
/// standard deviation alone when the quartiles are equal. None when x does not vary.
fn bandwidth(points: &[&Point], multiplier: f64) -> Option<f64> {
    if points.len() < 2 {
        return None;
    }
    let axis = Coordinate::new(points.iter().map(|p| (p.x, 1.0)), false);
    let mut x: Vec<_> = points.iter().map(|p| p.x).collect();
    let n = x.len() as f64;
    let sd = (x.iter().map(|&v| axis.delta(v).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    x.sort_by(f64::total_cmp);
    // Integrate the spacings between the two fractional ranks. An outlier may
    // put the mean so far away that centering erases the entire middle half.
    let (a, b) = ((n - 1.0) * 0.25, (n - 1.0) * 0.75);
    let (lo, hi) = (a.floor() as usize, b.ceil() as usize);
    let quartile_scale = unit_scale(x[lo].abs().max(x[hi].abs()));
    let iqr = scaled_sum((lo..hi).map(|i| {
        let fraction = b.min((i + 1) as f64) - a.max(i as f64);
        fraction * (x[i + 1] * quartile_scale - x[i] * quartile_scale)
    }));
    // Restore the spread and multiplier exponents together, rounding only the final width.
    let m = unit_scale(multiplier);
    let factor = 1.06 * n.powf(-0.2) * (multiplier * m);
    let width = |spread, units| scale(spread * factor, -exponent(m) - exponent(units));
    let h = width(sd, axis.scale);
    (sd > 0.0).then(|| {
        if iqr > 0.0 {
            h.min(width(iqr / 1.34, quartile_scale))
        } else {
            h
        }
    })
}

fn within_support(h: f64, kernel: IgraphKernel) -> impl Fn(f64, f64, f64) -> bool {
    let scale = unit_scale(h).min(1.0);
    let radius = match kernel {
        IgraphKernel::Uniform => 3f64.sqrt() * (h * scale),
        IgraphKernel::Epanechnikov => 5f64.sqrt() * (h * scale),
        IgraphKernel::Normal => f64::INFINITY,
    };
    move |a, b, radii| {
        let span = (b * scale - a * scale).abs();
        // Only the uniform kernel has positive weight at a touching endpoint.
        span < radii * radius || (span == radii * radius && kernel != IgraphKernel::Epanechnikov)
    }
}

/// A Gaussian has positive weight at every site. Normalize the other sites
/// separately so their common weight can cancel from the slope even if it underflows.
fn normal_fit(points: &[&Point], x0: f64, h: f64, exact: bool) -> Option<f64> {
    let distance = |x: f64| (x - x0).abs();
    let compare = |&a: &f64, &b: &f64| {
        distance(a).total_cmp(&distance(b)).then_with(|| {
            if a == b {
                return std::cmp::Ordering::Equal;
            }
            wide::distance_difference(a, b, x0)
                .cmp(&num_bigint::BigInt::ZERO)
                .then_with(|| a.total_cmp(&b))
        })
    };
    let site = points.iter().map(|p| p.x).min_by(compare)?;
    let second = points
        .iter()
        .map(|p| p.x)
        .filter(|&x| x != site)
        .min_by(compare)?;
    let relative = |x: f64, nearest: f64| {
        if x == nearest {
            return 1.0;
        }
        let (d, near) = (distance(x), distance(nearest));
        // On the same side subtract the sites directly. Across the center,
        // close distances may cancel even when the sites are far apart.
        let same_side = (x < x0) == (nearest < x0);
        if !d.is_finite() || (!same_side && near >= d * 0.5) {
            return wide::normal_weight(x, nearest, x0, h);
        }
        let gap = if same_side {
            (x - nearest).abs()
        } else {
            d - near
        };
        let sum = d / h + near / h;
        if !sum.is_finite() && gap < h {
            return wide::normal_weight(x, nearest, x0, h);
        }
        (-0.5 * (gap / h) * sum).exp()
    };
    let mass = relative(second, site);
    let samples: Vec<_> = points
        .iter()
        .filter_map(|&p| {
            let w = if p.x == site {
                1.0
            } else {
                relative(p.x, second)
            };
            (w > 0.0).then_some((p, w))
        })
        .collect();
    if exact {
        return Some(wide::Line::fit(samples.into_iter(), site, mass).at(x0, 0));
    }
    let weighted = samples
        .iter()
        .map(|&(p, w)| (p, if p.x == site { 1.0 } else { mass * w }));
    let x_scale = unit_scale(samples.iter().map(|(p, _)| p.x.abs()).fold(0.0, f64::max));
    let anchor = Coordinate {
        scale: x_scale,
        base: site * x_scale,
        offset: 0.0,
    };
    let x = Coordinate {
        offset: scaled_sum(weighted.clone().map(|(p, w)| anchor.delta(p.x) * w))
            / scaled_sum(weighted.clone().map(|(_, w)| w)),
        ..anchor
    };
    let y = Coordinate::new(weighted.clone().map(|(p, w)| (p.y, w)), false);

    // In a centered cross product the first factor can be shifted by any constant.
    // Using the nearest x makes all terms at that site zero.
    let others = samples.iter().copied().filter(|(p, _)| p.x != site);
    let sxx = scaled_sum(
        others
            .clone()
            .map(|(p, w)| w * anchor.delta(p.x) * x.delta(p.x)),
    );
    let sxy = cross(others, &anchor, &y);
    local_prediction(weighted, &y, sxy / sxx * x.delta(x0))
        .or_else(|| Some(wide::Line::fit(samples.into_iter(), site, mass).at(x0, 0)))
}

// Recompute with integer moments if opposing terms can cancel the fitted height.
fn local_prediction<'a>(
    rows: impl Iterator<Item = (&'a Point, f64)>,
    y: &Coordinate,
    rise: f64,
) -> Option<f64> {
    let value = y.base + (y.offset + rise);
    if !value.is_finite() || value.abs() < (y.base + y.offset).abs().min(rise.abs()) {
        return None;
    }
    if y.base == 0.0 {
        let (mut positive, mut negative, mut total) = (0.0, 0.0, 0.0);
        for (p, w) in rows {
            let term = p.y * y.scale * w;
            positive += term.max(0.0);
            negative -= term.min(0.0);
            total += w;
        }
        if value.abs() * total < positive.min(negative) {
            return None;
        }
    }
    Some(value / y.scale)
}

/// The local linear fit at `x0`: the least squares line of the points weighted by the kernel
/// at bandwidth `h`, evaluated at `x0`; the weighted mean where the weighted x do not vary.
/// None where no point has weight.
fn local_fit(points: &[&Point], x0: f64, h: f64, kernel: IgraphKernel, exact: bool) -> Option<f64> {
    if kernel == IgraphKernel::Normal {
        return normal_fit(points, x0, h, exact);
    }
    // Scale before subtracting opposite extremes, keeping the bandwidth and
    // compact radii in the same units as the distances.
    let scale = unit_scale(h).min(1.0);
    let h = h * scale;
    let distance_to = |x: f64| (x * scale - x0 * scale).abs();
    let weights = points
        .iter()
        .map(|p| {
            let d = distance_to(p.x);
            match kernel {
                IgraphKernel::Normal => unreachable!(),
                IgraphKernel::Epanechnikov => {
                    let radius = 5f64.sqrt() * h;
                    if d >= radius {
                        0.0
                    } else {
                        ((radius - d) / radius) * (1.0 + d / radius)
                    }
                }
                IgraphKernel::Uniform => f64::from(u8::from(d <= 3f64.sqrt() * h)),
            }
        })
        .collect::<Vec<_>>();
    if !weights.iter().any(|&w| w > 0.0) {
        return None;
    }
    let active = points
        .iter()
        .zip(weights.iter().copied())
        .filter(|&(_, w)| w > 0.0);
    if exact {
        return Some(wide::Line::fit(active.map(|(&p, w)| (p, w)), 0.0, 1.0).at(x0, 0));
    }
    let x = Coordinate::new(active.clone().map(|(p, w)| (p.x, w)), false);
    let y = Coordinate::new(active.clone().map(|(p, w)| (p.y, w)), false);
    let sxx = scaled_sum(active.clone().map(|(p, w)| w * x.delta(p.x).powi(2)));
    let rows = active.map(|(&p, w)| (p, w));
    let rise = if sxx == 0.0 {
        0.0
    } else {
        cross(rows.clone(), &x, &y) / sxx * x.delta(x0)
    };
    local_prediction(rows.clone(), &y, rise)
        .or_else(|| Some(wide::Line::fit(rows, 0.0, 1.0).at(x0, 0)))
}

fn x_span(points: &[&Point]) -> [f64; 2] {
    points
        .iter()
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], p| {
            [lo.min(p.x), hi.max(p.x)]
        })
}

fn grid([lo, hi]: [f64; 2], count: usize) -> Vec<f64> {
    (0..=count)
        .map(|i| {
            if i == count {
                hi
            } else if (hi - lo).is_finite() {
                lo + (hi - lo) * (i as f64 / count as f64)
            } else {
                let t = i as f64 / count as f64;
                (1.0 - t) * lo + t * hi
            }
        })
        .collect()
}

fn path(points: Vec<[f64; 2]>, thin: bool) -> PlotPath {
    PlotPath {
        points: points
            .into_iter()
            .map(|[x, y]| [At::Value(x), At::Value(y)])
            .collect(),
        label: None,
        thin,
    }
}

/// The spikes from the points to their place on a fit, at the same x.
fn spikes_to(points: &[&Point], mut at: impl FnMut(f64) -> Option<f64>) -> Vec<PlotPath> {
    points
        .iter()
        .filter_map(|p| Some(path(vec![[p.x, p.y], [p.x, at(p.x)?]], true)))
        .collect()
}

/// What a fit adds over a set of points: its straight line, the paths of a smoother, bands
/// and spikes, and the words of the footnote.
struct Fitted {
    line: Option<ReferenceLine>,
    paths: Vec<PlotPath>,
    note: String,
}

/// The fit over `points`; `shared` is the bandwidth all groups share under
/// BANDWIDTH=CONSTRAINED. None where the fit is undefined.
fn fitted(
    method: IgraphFit,
    bands: Option<IgraphBands>,
    spike: bool,
    points: &[&Point],
    shared: Option<f64>,
    chart_span: [f64; 2],
    limits: [f64; 2],
) -> Option<Fitted> {
    if let IgraphFit::Llr {
        kernel,
        constrained,
        multiplier,
    } = method
    {
        let h = match constrained {
            true => shared?,
            false => bandwidth(points, multiplier)?,
        };
        if !h.is_finite() || h <= 0.0 {
            return Some(Fitted {
                line: None,
                paths: Vec::new(),
                note: "bandwidth outside the numeric range, no fit".into(),
            });
        }
        if points.iter().all(|p| p.x == points[0].x) {
            return None;
        }
        let mut paths = Vec::new();
        let mut xs = grid(x_span(points), 100);
        xs.dedup();
        let mut unavailable = false;
        let exact = wide::wide_range(points);
        let mut at = |part: &[&Point], x| {
            local_fit(part, x, h, kernel, exact).filter(|v| {
                unavailable |= !v.is_finite();
                v.is_finite()
            })
        };
        let within = within_support(h, kernel);
        let mut ordered = Cow::Borrowed(points);
        if kernel != IgraphKernel::Normal {
            ordered.to_mut().sort_by(|a, b| a.x.total_cmp(&b.x));
        }
        for part in ordered.chunk_by(|a, b| within(a.x, b.x, 2.0)) {
            let lo = part[0].x;
            let hi = part[part.len() - 1].x;
            let mut samples = Cow::Borrowed(xs.as_slice());
            if kernel != IgraphKernel::Normal {
                let start = xs.partition_point(|&x| x < lo && !within(x, lo, 1.0));
                let end = xs.partition_point(|&x| x <= hi || within(x, hi, 1.0));
                samples = Cow::Borrowed(&xs[start..end]);
                // A distant point can leave an entire cluster between grid positions.
                if lo != hi && samples.len() < 2 {
                    let mut local = grid([lo, hi], 100);
                    local.dedup();
                    samples = Cow::Owned(local);
                }
            }
            let mut run = Vec::new();
            for &x in samples.iter() {
                if let Some(y) = at(part, x) {
                    run.push([x, y]);
                } else if run.len() > 1 {
                    paths.push(path(std::mem::take(&mut run), false));
                } else {
                    run.clear();
                }
            }
            if run.len() > 1 {
                paths.push(path(run, false));
            }
        }
        let missing = if paths.is_empty() {
            ", no connected fit at this bandwidth"
        } else {
            ""
        };
        if spike {
            paths.extend(spikes_to(points, |x| at(points, x)));
        }
        let range = if unavailable {
            ", some fitted values outside the numeric range"
        } else {
            ""
        };
        let name = match kernel {
            IgraphKernel::Normal => "normal",
            IgraphKernel::Epanechnikov => "Epanechnikov",
            IgraphKernel::Uniform => "uniform",
        };
        return Some(Fitted {
            line: None,
            paths,
            note: format!(
                "local linear regression, {name} kernel, bandwidth {}{missing}{range}",
                equation_number(h)
            ),
        });
    }
    let n = points.len() as f64;
    points.first()?;
    let origin = method == IgraphFit::Origin;
    let regression = method == IgraphFit::Regression;
    let mut span = x_span(points);
    if origin && span[0] == span[1] {
        span = chart_span;
    }
    let x_axis = Coordinate::new(points.iter().map(|p| (p.x, 1.0)), origin);
    let dx = |x| x_axis.delta(x);
    let sxx = scaled_sum(points.iter().map(|p| dx(p.x).powi(2)));
    if (regression || origin) && sxx == 0.0 {
        return None;
    }
    let (exact, (residual, residual_shift)) = wide::Line::straight(points, method, bands.is_some());
    let predict = |x| exact.at(x, 0);
    let center = x_axis.mean();
    let [a, b] = span.map(|x| predict(x).abs());
    let y_scale = if a.max(b).is_finite() {
        unit_scale(a.max(b))
    } else {
        unit_scale(points.iter().map(|p| p.y.abs()).fold(0.0, f64::max))
    };
    let height = exact.at(center, exponent(y_scale));
    let shift = exponent(x_axis.scale) - exponent(y_scale);
    let slope = exact.slope(-shift);
    let raw_slope = exact.slope(0);
    let intercept = exact.at(0.0, exponent(y_scale));
    let loses_precision = raw_slope.is_subnormal() && {
        let rounded = scale(raw_slope, -shift);
        span.iter().any(|&x| {
            (height + rounded * (x * x_axis.scale - center * x_axis.scale)) / y_scale != predict(x)
        })
    };
    let raw_intercept = predict(0.0);
    let representable = |v: f64, raw: f64| raw.is_finite() && (raw != 0.0 || v == 0.0);
    let mut paths = Vec::new();
    let (line, mut note) = if !loses_precision
        && representable(slope, raw_slope)
        && representable(intercept, raw_intercept)
    {
        let mut line = ReferenceLine {
            intercept: raw_intercept,
            slope: raw_slope,
            anchor: regression.then(|| [center, predict(center)]),
            anchor_correction: None,
        };
        if regression {
            // The rounded mean height can lose the rise of the whole line.
            let ends = span;
            if ends.iter().any(|&x| line.at(x) != predict(x)) {
                let exact_end = ends
                    .iter()
                    .map(|&x| [x, predict(x)])
                    .find(|&[a, b]| ends.iter().all(|&x| b + raw_slope * (x - a) == predict(x)));
                if let Some(end) = exact_end {
                    line.anchor = Some(end);
                } else {
                    let low = exact.adjusted(center, -predict(center), 0);
                    if low.is_finite() && low != 0.0 {
                        line.anchor_correction = Some(low);
                    }
                }
            }
        }
        let mut note = equation(&line, span, predict);
        if chart_span.iter().any(|&x| !line.at(x).is_finite()) {
            note.push_str(", some predictions outside the numeric range");
            if line.segment(chart_span, limits).is_none() {
                note.push_str(", no visible line");
            }
        }
        (Some(line), note)
    } else {
        let reason = if loses_precision {
            "slope loses precision in the original units"
        } else {
            "coefficients outside the numeric range"
        };
        let mut note = format!(
            "y * {:e} = {:e} + {slope:e} (x * {:e} - {:e}), {reason}",
            y_scale,
            height,
            x_axis.scale,
            center * x_axis.scale
        );
        let ends = span.map(|x| [x, predict(x)]);
        if ends.iter().any(|p| !p[1].is_finite()) {
            note.push_str(", some predictions outside the numeric range");
        }
        if let Some(segment) = crate::plot::finite_segment(ends, limits, |y| {
            (center * x_axis.scale + (y * y_scale - height) / slope) / x_axis.scale
        }) {
            paths.push(path(segment.to_vec(), false));
        } else {
            note.push_str(", no visible line");
        }
        (None, note)
    };
    if spike {
        let spikes = spikes_to(points, |x| Some(predict(x)).filter(|y| y.is_finite()));
        if spikes.len() != points.len() {
            note.push_str(", some spikes outside the numeric range");
        }
        paths.extend(spikes);
    }
    if let Some(bands) = bands {
        let df = if regression { n - 2.0 } else { n - 1.0 };
        let s2 = residual / df;
        if bands.level == 100.0 {
            note.push_str(", no finite band at 100%");
        } else if df <= 0.0 {
            note.push_str(", too few points for bands");
        } else if !s2.is_finite() {
            note.push_str(", residual variance outside the numeric range, no bands");
        } else {
            let t = crate::dist::t_quantile((100.0 - bands.level) / 200.0, df);
            let mut xs = grid(span, 50);
            // The mean band of a line through zero has a corner at the origin.
            if origin && span[0] < 0.0 && span[1] > 0.0 {
                let right = xs.partition_point(|&x| x < 0.0);
                let nearest = if -xs[right - 1] < xs[right] {
                    right - 1
                } else {
                    right
                };
                xs[nearest.clamp(1, 49)] = 0.0;
            }
            let mut missing = false;
            for (wanted, individual) in [(bands.mean, false), (bands.individual, true)] {
                if !wanted {
                    continue;
                }
                for side in [-1.0, 1.0] {
                    let edge: Vec<_> = xs
                        .iter()
                        .map(|&x| {
                            let (factor, shift) = if origin {
                                exact.origin_leverage(x, individual)
                            } else {
                                let leverage = if regression {
                                    1.0 / n + dx(x).powi(2) / sxx
                                } else {
                                    1.0 / n
                                };
                                (leverage + f64::from(individual), 0)
                            };
                            let half = t * (s2 * factor).sqrt();
                            let y = exact.adjusted(x, side * half, residual_shift + shift);
                            [x, y]
                        })
                        .collect();
                    if edge.iter().any(|p| !p[1].is_finite()) {
                        for run in edge
                            .split(|p| !p[1].is_finite())
                            .filter(|run| run.len() > 1)
                        {
                            paths.push(path(run.to_vec(), true));
                        }
                        missing = true;
                        continue;
                    }
                    let mut edge = path(edge, true);
                    if xs[0] == xs[50] && method == IgraphFit::Mean {
                        edge.points[0][0] = At::End(AxisEnd::Low);
                        edge.points[50][0] = At::End(AxisEnd::High);
                    }
                    paths.push(edge);
                }
            }
            if missing {
                note.push_str(", some band values outside the numeric range");
            }
            let which = match (bands.mean, bands.individual) {
                (true, true) => "the mean and single cases",
                (true, false) => "the mean",
                _ => "single cases",
            };
            note.push_str(&format!(", {}% bands for {which}", bands.level));
        }
    }
    Some(Fitted { line, paths, note })
}

/// The bandwidth that every group and panel of the command shares under
/// BANDWIDTH=CONSTRAINED: that of all the points of its charts, times X1MULTIPLIER.
fn shared_bandwidth(charts: &[Chart], fit: &E) -> Option<f64> {
    let E::FitLine {
        method:
            IgraphFit::Llr {
                constrained: true,
                multiplier,
                ..
            },
        ..
    } = fit
    else {
        return None;
    };
    let all: Vec<&Point> = (charts.iter())
        .filter_map(|c| match &c.plot {
            Some(Plot::Points { groups, .. }) => Some(groups),
            _ => None,
        })
        .flatten()
        .flat_map(|g| &g.points)
        .collect();
    bandwidth(&all, *multiplier)
}

/// Adds the fit lines to a scatterplot, with a footnote that gives each, and names the groups
/// where no line can be fitted.
fn add_fit(chart: &mut Chart, fit: &E, shared: Option<f64>) {
    let E::FitLine {
        method,
        total,
        groups: by_group,
        bands,
        spike,
    } = fit
    else {
        return;
    };
    let Some(Plot::Points {
        groups,
        lines,
        paths,
        ..
    }) = &mut chart.plot
    else {
        return;
    };
    // METHOD=NONE asks for no line
    if *method == IgraphFit::None {
        return;
    }
    let all: Vec<&Point> = groups.iter().flat_map(|g| &g.points).collect();
    let limits = crate::plot::response_range(groups, paths, &chart.value_axis);
    let mut chart_span = x_span(&all);
    if chart_span[0] == chart_span[1] && chart_span[0] != 0.0 {
        chart_span = crate::plot::constant_span(chart_span[0], &chart.category_axis);
    }
    let mut notes = Vec::new();
    let mut add = |name: Option<&str>, points: &[&Point]| {
        let note = match limits
            .and_then(|limits| fitted(*method, *bands, *spike, points, shared, chart_span, limits))
        {
            Some(fit) => {
                lines.extend(fit.line);
                paths.extend(fit.paths);
                fit.note
            }
            None => "too few points or x values for a fit".into(),
        };
        notes.push(match name {
            Some(name) => format!("{name}: {note}"),
            None => note,
        });
    };
    if *total || groups.len() == 1 {
        add(None, &all);
    }
    if *by_group && groups.len() > 1 {
        for group in groups.iter() {
            add(Some(&group.name), &group.points.iter().collect::<Vec<_>>());
        }
    }
    if !notes.is_empty() {
        let note = format!("Fit line: {}", notes.join("; "));
        chart.footnote = Some(match chart.footnote.take() {
            Some(given) => format!("{}. {note}", given.trim_end_matches('.')),
            None => note,
        });
    }
}

/// The reference lines, the spikes to them and the SPIKE subcommand's spikes: to the low end
/// of an axis (X1 and FLOOR to the x axis, Y to the y axis), to the corner of both, to the
/// origin, or to the centroid of the point's group.
fn add_marks(chart: &mut Chart, reflines: &[Refline], spike: Option<IgraphSpike>) {
    let Some(Plot::Points { groups, paths, .. }) = &mut chart.plot else {
        return;
    };
    let low = At::End(AxisEnd::Low);
    let v = At::Value;
    for line in reflines {
        let ends = match line.upright {
            true => [
                [v(line.value), low],
                [v(line.value), At::End(AxisEnd::High)],
            ],
            false => [
                [low, v(line.value)],
                [At::End(AxisEnd::High), v(line.value)],
            ],
        };
        paths.push(PlotPath {
            points: ends.to_vec(),
            label: line.label.clone(),
            thin: false,
        });
        if line.spike {
            for p in groups.iter().flat_map(|g| &g.points) {
                let to = match line.upright {
                    true => [v(line.value), v(p.y)],
                    false => [v(p.x), v(line.value)],
                };
                paths.push(PlotPath {
                    points: vec![[v(p.x), v(p.y)], to],
                    label: None,
                    thin: true,
                });
            }
        }
    }
    let Some(spike) = spike else {
        return;
    };
    for group in groups.iter() {
        if group.points.is_empty() {
            continue;
        }
        let centroid = std::cell::LazyCell::new(|| {
            [
                v(wide::mean(group.points.iter().map(|p| p.x))),
                v(wide::mean(group.points.iter().map(|p| p.y))),
            ]
        });
        for p in &group.points {
            let to = match spike {
                IgraphSpike::X1 | IgraphSpike::Floor => [v(p.x), low],
                IgraphSpike::Y => [low, v(p.y)],
                IgraphSpike::Corner => [low, low],
                IgraphSpike::Origin => [v(0.0), v(0.0)],
                IgraphSpike::Centroid => *centroid,
                // refused in the plan: spikes to X2 need a third axis
                IgraphSpike::X2 => continue,
            };
            paths.push(PlotPath {
                points: vec![[v(p.x), v(p.y)], to],
                label: None,
                thin: true,
            });
        }
    }
}

/// A histogram of percentages and its running total, as $PCT and CUM ask.
fn histogram(chart: &mut Chart, percent: bool, cumulative: bool) {
    let Some(series) = chart.series.first_mut() else {
        return;
    };
    let total: f64 = series.values.iter().sum();
    if percent && total > 0.0 {
        for v in &mut series.values {
            *v *= 100.0 / total;
        }
        series.statistic = Statistic::Percent;
        series.name = "Percent".into();
        chart.value_axis.title = "Percent".into();
        chart.value_axis.format = chart::PERCENT_FORMAT.into();
        if let Some(normal) = &mut chart.normal {
            normal.total = 100.0;
        }
    }
    if cumulative {
        let mut running = 0.0;
        for v in &mut series.values {
            running += *v;
            *v = running;
        }
        series.name = format!("Cumulative {}", series.name);
        chart.value_axis.title = format!("Cumulative {}", chart.value_axis.title);
    }
}

impl Engine {
    pub(crate) fn igraph(&mut self, command: &Igraph) -> Result<Vec<Table>, Error> {
        let mut ignored = command.ignored.clone();
        let data = self.active()?;
        let Some(plan) = plan(command, data, &mut ignored)? else {
            self.warn(
                "IGRAPH: no chart element (such as BAR or SCATTER) is given; nothing is drawn",
            );
            return Ok(Vec::new());
        };
        let shown = self.shown();
        let orders: Vec<(String, Vec<(Cell, String)>)> = command
            .orders
            .iter()
            .map(|o| Ok((o.variable.clone(), order_of(data, &shown, o)?)))
            .collect::<Result<_, Error>>()?;
        let start = self.charts.len();
        self.graph(&plan.graph)
            .map_err(|e| crate::graph::errorbar_error(e, "IGRAPH"))?;
        let legend_title = [&command.color, &command.style]
            .into_iter()
            .flatten()
            .find_map(|r| r.title.clone());
        let mut normalized = false;
        let fits: Vec<_> = plan
            .fit
            .iter()
            .map(|fit| (fit, shared_bandwidth(&self.charts[start..], fit)))
            .collect();
        for chart in &mut self.charts[start..] {
            if let Some(name) = &command.viewname {
                chart.outline = Some(name.clone());
            }
            if let Some(x1) = &command.x1 {
                if let Some(title) = &x1.title {
                    chart.category_axis.title = title.clone();
                }
                if x1.max.is_some() && chart.plot.is_some() {
                    chart.category_axis.maximum = x1.max;
                }
            }
            if let Some(y) = &command.y {
                if let Some(title) = &y.title {
                    chart.value_axis.title = title.clone();
                }
                chart.value_axis.maximum = y.max.or(chart.value_axis.maximum);
            }
            if let (Some(title), Some(_)) = (&legend_title, &chart.legend) {
                chart.legend = Some(title.clone());
            }
            if command.horizontal
                && chart.orientation.is_some()
                && chart.kind != ChartKind::Histogram
            {
                chart.orientation = Some(Orientation::Horizontal);
            }
            if command.normalize
                && chart.series.len() > 1
                && matches!(chart.kind, ChartKind::Bar | ChartKind::Area)
            {
                chart.grouping = Some(Grouping::Percent);
                normalized = true;
            }
            if let E::Histogram { cumulative, .. } = plan.main {
                let percent = command.y.as_ref().map(|r| &r.var) == Some(&IgraphVar::Pct);
                histogram(chart, percent, cumulative);
            }
            for &(fit, shared) in &fits {
                add_fit(chart, fit, shared);
            }
            add_marks(chart, &plan.reflines, plan.spike);
            if chart.plot.is_none() {
                chart.value_lines = (plan.reflines.iter())
                    .map(|line| chart::ValueLine {
                        value: line.value,
                        label: line.label.clone(),
                    })
                    .collect();
            }
            for (variable, list) in &orders {
                reorder(chart, variable, list, &plan);
            }
        }
        if command.normalize && !normalized {
            ignored.push("NORMALIZE".into());
        }
        let mut names: Vec<String> = Vec::new();
        for name in ignored {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names.retain(|name| {
            if name == "X2MULTIPLIER" {
                self.warn("IGRAPH: X2MULTIPLIER has no effect on a two-dimensional plot");
            } else if name.starts_with("CENTROID=") {
                self.warn(format!(
                    "IGRAPH: {name} is ignored. Spikes end at the group means."
                ));
            } else {
                return true;
            }
            false
        });
        // the bin settings change the counts, not only the look: they get their own warning
        let (binning, names): (Vec<String>, Vec<String>) = names
            .into_iter()
            .partition(|n| n == "X1INTERVAL" || n == "X1START");
        if !binning.is_empty() {
            self.warn(format!(
                "IGRAPH: {} {} ignored: the histogram's bins are chosen as for FREQUENCIES",
                binning.join(", "),
                if binning.len() == 1 { "is" } else { "are" }
            ));
        }
        if !names.is_empty() {
            self.warn(format!(
                "IGRAPH: {} only change the look of the chart and are ignored",
                names.join(", ")
            ));
        }
        Ok(Vec::new())
    }
}

impl Context<'_> {
    /// Boxes of a variable per category of up to two variables, the second telling apart the
    /// boxes of a cluster.
    pub(super) fn boxes(
        &self,
        name: &str,
        by: &[String],
        outliers: bool,
        extremes: bool,
    ) -> Result<Chart, Error> {
        let include = self.command.include;
        let y = numeric(self.data, name, "BOX")?;
        let by_vars: Vec<Variable> = by
            .iter()
            .map(|name| self.data.variable(name))
            .collect::<Result<_, _>>()?;
        // (classes, value, weight, case)
        let mut records: Vec<(Vec<Class>, f64, f64, usize)> = Vec::new();
        for case in 0..self.data.case_count() {
            let w = self.weight(case);
            if w <= 0.0 {
                continue;
            }
            let classes: Vec<Class> = by_vars.iter().map(|v| class_of(v, case, include)).collect();
            if !self.command.report && classes.iter().any(|c| c.missing) {
                continue;
            }
            if let Some(value) = valid(&y, case, include) {
                records.push((classes, value, w, case));
            }
        }
        if records.is_empty() {
            return fail("no valid cases to chart");
        }
        let levels = |k: usize| -> Vec<Option<Class>> {
            match k < by_vars.len() {
                true => distinct(records.iter().filter_map(|r| r.0.get(k)))
                    .into_iter()
                    .map(Some)
                    .collect(),
                false => vec![None],
            }
        };
        let mut boxes = Vec::new();
        for row in levels(0) {
            for column in levels(1) {
                let mut cell: Vec<(f64, f64, usize)> = records
                    .iter()
                    .filter(|r| r.0.first() == row.as_ref() && r.0.get(1) == column.as_ref())
                    .map(|r| (r.1, r.2, r.3))
                    .collect();
                cell.sort_by(|a, b| a.0.total_cmp(&b.0));
                let pairs: Vec<(f64, f64)> = cell.iter().map(|c| (c.0, c.1)).collect();
                let Some([q1, median, q3]) = Distribution::new(&pairs).hinges() else {
                    continue;
                };
                // Tukey's fences, as EXAMINE draws them
                let step = 1.5 * (q3 - q1);
                let (mut low, mut high) = (q1, q3);
                let (mut out, mut far) = (Vec::new(), Vec::new());
                for &(value, _, case) in &cell {
                    let mark = Mark {
                        value,
                        case: (self.case_numbers.map_or(case, |n| n[case]) + 1).to_string(),
                    };
                    let beyond = |k: f64| {
                        (value > q3 && value >= q3 + k * step)
                            || (value < q1 && value <= q1 - k * step)
                    };
                    if beyond(2.0) {
                        far.push(mark);
                    } else if beyond(1.0) {
                        out.push(mark);
                    } else {
                        (low, high) = (low.min(value), high.max(value));
                    }
                }
                boxes.push(BoxSummary {
                    label: match &row {
                        Some(class) => category(&by_vars[0], class, &self.shown).label,
                        None => self.shown.variable(&y),
                    },
                    group: column
                        .as_ref()
                        .map(|c| category(&by_vars[1], c, &self.shown).label),
                    n: pairs.iter().map(|p| p.1).sum(),
                    lower_whisker: low,
                    lower_hinge: q1,
                    median,
                    upper_hinge: q3,
                    upper_whisker: high,
                    outliers: if outliers { out } else { Vec::new() },
                    extremes: if extremes { far } else { Vec::new() },
                });
            }
        }
        let made = std::iter::once(format!("Boxplot of {}", self.outline.variable(&y)))
            .chain(by_vars.iter().map(|v| self.outline.variable(v)))
            .collect::<Vec<_>>()
            .join(" by ");
        let x = match by_vars.first() {
            Some(v) => self.axis(v, true),
            None => Axis::titled(String::new()),
        };
        let mut chart = Chart::plot(
            ChartKind::Boxplot,
            self.title(made),
            x,
            self.axis(&y, true),
            Plot::Boxes { boxes },
        );
        chart.legend = by_vars.get(1).map(|v| self.shown.variable(v));
        Ok(chart)
    }
}

#[test]
fn compact_support_tracks_touching_and_overlapping_neighborhoods() {
    for (kernel, root) in [
        (IgraphKernel::Uniform, 3f64.sqrt()),
        (IgraphKernel::Epanechnikov, 5f64.sqrt()),
    ] {
        let cases = [2.0, 0.0, 5.0, 1.0, 2.0, 3.0].map(|x| Point {
            x,
            y: 1.0,
            z: None,
            label: None,
        });
        let points: Vec<_> = cases.iter().collect();
        let h = 1.0 / root;
        let joins = within_support(h, kernel);
        let at_touch = local_fit(&points, 4.0, h, kernel, false);
        if kernel == IgraphKernel::Uniform {
            assert!(joins(3.0, 5.0, 2.0));
            assert_eq!(at_touch, Some(1.0));
        } else {
            assert!(!joins(3.0, 5.0, 2.0));
            assert_eq!(at_touch, None);
        }
        assert!(!within_support(0.9 * h, kernel)(3.0, 5.0, 2.0));
    }
}
