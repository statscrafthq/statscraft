//! From a chart to its shapes. Each kind has one layout function; `scene` picks it, and a kind
//! without one returns None, so it shows as its data table. The statistical plots that carry
//! their data in `Chart::plot` are laid out in `plots`.

mod plots;

use super::{Anchor, Color, Palette, Paper, Scene, Shape, text_width};
use crate::Cell;
use crate::chart::{Chart, ChartKind, Grouping, Orientation, Statistic};

const PAD: f32 = 12.0;
const TITLE: f32 = 15.0;
const SMALL: f32 = 11.0;
/// The height of a line of labels.
const LINE: f32 = 18.0;
/// The distance between the lines of one label broken by "\n".
const GAP: f32 = 13.0;

thread_local! {
    static WRITTEN: std::cell::RefCell<std::collections::HashSet<String>> = Default::default();
}

/// Scope literal values to one layout, including nested scene calls and early returns.
struct Written(std::collections::HashSet<String>);

impl Drop for Written {
    fn drop(&mut self) {
        WRITTEN.replace(std::mem::take(&mut self.0));
    }
}

fn literal(text: &str) -> bool {
    text.contains("\\n") && WRITTEN.with_borrow(|values| values.contains(text))
}

fn single_line(text: &str) -> String {
    if literal(text) {
        text.to_string()
    } else {
        crate::title_line(text)
    }
}

/// The lines of a label: "\n" in a variable or value label breaks it, as in tables.
fn label_lines(text: &str) -> Vec<String> {
    if literal(text) {
        return vec![text.to_string()];
    }
    crate::label_lines(text)
        .split('\n')
        .map(str::to_string)
        .collect()
}

/// The room the lines after the first of a label take.
fn more_lines(text: &str) -> f32 {
    (label_lines(text).len() - 1) as f32 * GAP
}

/// The width of a label's longest line.
fn label_width(text: &str, size: f32) -> f32 {
    (label_lines(text).iter())
        .map(|line| text_width(line, size))
        .fold(0.0, f32::max)
}

fn widest(labels: &[String]) -> f32 {
    labels
        .iter()
        .map(|l| label_width(l, SMALL))
        .fold(0.0, f32::max)
}

const MIN_WIDTH: f32 = 280.0;

/// The chart laid out `width` pixels wide, as tall as its kind needs; None for a kind that has
/// no layout yet or numbers that do not fit its kind.
pub fn scene(chart: &Chart, width: f32, paper: Paper) -> Option<Scene> {
    let _written = Written(WRITTEN.replace(chart.as_written.iter().cloned().collect()));
    let n = chart.categories.len();
    let fits =
        n > 0 && !chart.series.is_empty() && chart.series.iter().all(|s| s.values.len() == n);
    if chart.plot.is_none() && !fits {
        return None;
    }
    let width = width.max(MIN_WIDTH).round();
    let mut d = Draw {
        width,
        pal: Palette::of(paper),
        shapes: Vec::new(),
    };
    let mut top = d.title(&chart.title);
    if let Some(subtitle) = &chart.subtitle {
        top = d.footnote(Some(subtitle), top - 4.0) + 4.0;
    }
    let horizontal = chart.orientation == Some(Orientation::Horizontal);
    if chart.second_axis.is_some()
        && (chart.kind != ChartKind::Bar || (horizontal && chart.value_lines.is_empty()))
    {
        return None;
    }
    let bottom = match (&chart.plot, chart.kind) {
        (Some(plot), _) => plots::plot(&mut d, chart, plot, top)?,
        (None, ChartKind::Bar) => bars(&mut d, chart, top),
        (None, ChartKind::Line | ChartKind::Area | ChartKind::Difference) => {
            lines(&mut d, chart, top)
        }
        (
            None,
            ChartKind::ErrorBar | ChartKind::RangeBar | ChartKind::DropLine | ChartKind::HighLow,
        ) => spans(&mut d, chart, top),
        (None, ChartKind::Scatter) => scatter(&mut d, chart, top)?,
        (None, ChartKind::Histogram) => histogram(&mut d, chart, top)?,
        (None, ChartKind::Pie) => pie(&mut d, chart, top)?,
        // a kind without a layout here shows as its data table
        (None, _) => return None,
    };
    let bottom = d.footnote(chart.footnote.as_deref(), bottom);
    Some(Scene {
        width,
        height: (bottom + PAD).ceil(),
        background: d.pal.paper,
        shapes: d.shapes,
    })
}

struct Draw {
    width: f32,
    pal: Palette,
    shapes: Vec<Shape>,
}

impl Draw {
    fn text(&mut self, x: f32, y: f32, text: String, size: f32, color: Color, anchor: Anchor) {
        if !text.is_empty() {
            self.shapes.push(Shape::Text {
                x,
                y,
                text,
                size,
                color,
                anchor,
            });
        }
    }

    /// A label in its lines, each cut to `max`: the first at `y`, or the lines centred on `y`.
    fn label(&mut self, at: [f32; 2], text: &str, max: f32, anchor: Anchor, centred: bool) {
        let lines = label_lines(text);
        let first = match centred {
            true => at[1] - (lines.len() - 1) as f32 * GAP / 2.0,
            false => at[1],
        };
        for (i, line) in lines.iter().enumerate() {
            let line = fit(line, SMALL, max);
            let y = first + i as f32 * GAP;
            self.text(at[0], y, line, SMALL, self.pal.muted, anchor);
        }
    }

    /// A rectangle between two corners in any order.
    fn rect(&mut self, [x0, y0]: [f32; 2], [x1, y1]: [f32; 2], fill: Color) {
        let (w, h) = ((x1 - x0).abs(), (y1 - y0).abs());
        if w > 0.0 && h > 0.0 {
            self.shapes.push(Shape::Rect {
                x: x0.min(x1),
                y: y0.min(y1),
                w,
                h,
                fill,
            });
        }
    }

    fn line(&mut self, points: Vec<[f32; 2]>, width: f32, color: Color) {
        if points.len() > 1 {
            self.shapes.push(Shape::Line {
                points,
                width,
                color,
            });
        }
    }

    /// The title, wrapped; returns the y below it.
    fn title(&mut self, title: &str) -> f32 {
        let mut y = PAD;
        // a title stays one line where a label in it breaks, as table titles do
        for line in wrap(&crate::title_line(title), TITLE, self.width - 2.0 * PAD) {
            self.text(PAD, y + 10.0, line, TITLE, self.pal.ink, Anchor::Start);
            y += 20.0;
        }
        y + 4.0
    }

    /// The legend of several series: its title and a swatch with each name, in rows.
    fn legend(&mut self, chart: &Chart, colors: &[Color], top: f32) -> f32 {
        let names: Vec<&str> = chart.series.iter().map(|s| s.name.as_str()).collect();
        self.swatches(chart.legend.as_deref(), &names, colors, top)
    }

    /// A title and a swatch with each name, in rows; nothing for fewer than two names.
    fn swatches(&mut self, title: Option<&str>, names: &[&str], colors: &[Color], top: f32) -> f32 {
        if names.len() < 2 {
            return top;
        }
        let right = self.width - PAD;
        let (mut x, mut y) = (PAD, top);
        // every row as tall as the label with the most lines
        let tallest = (names.iter().copied().chain(title))
            .map(more_lines)
            .fold(0.0, f32::max);
        let row = LINE + tallest;
        if let Some(title) = title {
            let w = label_width(title, SMALL).min(right - PAD);
            self.label([x, y + row / 2.0], title, right - PAD, Anchor::Start, true);
            x += w + 12.0;
        }
        for (name, &color) in names.iter().zip(colors) {
            let w = 15.0 + label_width(name, SMALL).min(right - PAD - 15.0);
            if x + w > right && x > PAD {
                (x, y) = (PAD, y + row);
            }
            let mid = y + row / 2.0;
            self.rect([x, mid - 5.0], [x + 10.0, mid + 5.0], color);
            self.label(
                [x + 15.0, mid],
                name,
                right - PAD - 15.0,
                Anchor::Start,
                true,
            );
            x += w + 14.0;
        }
        y + row + 4.0
    }

    fn footnote(&mut self, footnote: Option<&str>, top: f32) -> f32 {
        let mut y = top;
        if let Some(footnote) = footnote {
            y += 4.0;
            for line in wrap(&crate::title_line(footnote), SMALL, self.width - 2.0 * PAD) {
                self.text(PAD, y + 7.5, line, SMALL, self.pal.muted, Anchor::Start);
                y += 15.0;
            }
        }
        y
    }
}

/// The text cut short with an ellipsis to fit `max` pixels.
/// A label broken by "\n" stays on one line here, the break a space.
fn fit(text: &str, size: f32, max: f32) -> String {
    let text = &single_line(text);
    if text_width(text, size) <= max {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let cut: String = chars.iter().collect::<String>().trim_end().to_string() + "\u{2026}";
        if text_width(&cut, size) <= max {
            return cut;
        }
    }
    String::new()
}

/// The text in lines no wider than `max`, broken between words.
fn wrap(text: &str, size: f32, max: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let longer = match line.is_empty() {
            true => word.to_string(),
            false => format!("{line} {word}"),
        };
        if line.is_empty() || text_width(&longer, size) <= max {
            line = longer;
        } else {
            lines.push(fit(&line, size, max));
            line = word.to_string();
        }
    }
    if !line.is_empty() {
        lines.push(fit(&line, size, max));
    }
    lines
}

/// Tick values in steps of 1, 2 or 5 times a power of ten, about `count` of them, the first at
/// or below `lo` and the last at or above `hi`; steps of at least 1 when `whole`.
pub(crate) fn ticks(lo: f64, hi: f64, count: usize, whole: bool) -> Vec<f64> {
    let (lo, hi) = match hi > lo {
        true => (lo, hi),
        false if lo == 0.0 => (0.0, 1.0),
        false if lo.abs() / 2.0 == 0.0 => (lo.next_down(), lo.next_up()),
        false => (
            (lo - lo.abs() / 2.0).max(f64::MIN),
            (hi + hi.abs() / 2.0).min(f64::MAX),
        ),
    };
    let raw = if (hi - lo).is_finite() {
        (hi - lo) / count as f64
    } else {
        hi / count as f64 - lo / count as f64
    };
    if raw == 0.0 {
        return vec![lo, hi];
    }
    let power = 10f64.powf(raw.log10().floor());
    if power == 0.0 {
        return vec![lo, hi];
    }
    let step = [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * power)
        .find(|s| *s >= raw * (1.0 - 1e-9))
        .unwrap_or(10.0 * power);
    let step = if whole { step.max(1.0) } else { step };
    // A step smaller than the spacing of adjacent values cannot give distinct ticks.
    if !step.is_finite() || lo + step == lo || hi - step == hi {
        return vec![lo, hi];
    }
    let first = (lo / step + 1e-9).floor() as i64;
    let last = (hi / step - 1e-9).ceil() as i64;
    // a decimal more than the step has, so 0.6 is not 0.6000000000000001
    let decimals = (-step.log10().floor()).max(0.0) as usize + 1;
    let mut ticks: Vec<_> = (first..=last)
        .map(|k| {
            let tick = k as f64 * step;
            if tick.is_finite() {
                format!("{tick:.decimals$}")
                    .parse()
                    .expect("formatted tick")
            } else if k < 0 {
                lo
            } else {
                hi
            }
        })
        .collect();
    ticks.dedup();
    if ticks.len() < 2 { vec![lo, hi] } else { ticks }
}

/// What the numbers on an axis are.
#[derive(Clone, Copy, PartialEq)]
enum Unit {
    Plain,
    /// Counts without fractions: no tick between two whole numbers.
    Whole,
    Percent,
}

/// A numeric axis: the range it shows and its ticks.
struct Axis {
    lo: f64,
    hi: f64,
    ticks: Vec<f64>,
    percent: bool,
}

impl Axis {
    /// Ticks around `lo` to `hi`, the range widened to the outer ticks; a `maximum` at or above
    /// `hi` is the top instead.
    fn new(lo: f64, hi: f64, maximum: Option<f64>, unit: Unit) -> Axis {
        let top = maximum.filter(|m| *m >= hi);
        let mut ticks = ticks(lo, top.unwrap_or(hi), 5, unit == Unit::Whole);
        let (lo, hi) = match top {
            Some(m) => {
                ticks.retain(|t| *t <= m || *t <= m * (1.0 + 1e-9));
                (ticks[0].min(lo), m)
            }
            None => (ticks[0], ticks[ticks.len() - 1]),
        };
        Axis {
            lo,
            hi,
            ticks,
            percent: unit == Unit::Percent,
        }
    }

    /// Exactly `lo` to `hi`, with the ticks that fall inside.
    fn exact(lo: f64, hi: f64) -> Axis {
        let mut ticks = ticks(lo, hi, 6, false);
        let tolerance = 1e-9 * hi - 1e-9 * lo;
        ticks.retain(|t| *t >= lo - tolerance && *t <= hi + tolerance);
        Axis {
            lo,
            hi: if hi > lo { hi } else { lo + 1.0 },
            ticks,
            percent: false,
        }
    }

    /// Where `v` falls between `a` (at the bottom of the range) and `b` (at its top).
    fn at(&self, v: f64, a: f32, b: f32) -> f32 {
        let span = self.hi - self.lo;
        let fraction = if span.is_finite() {
            (v - self.lo) / span
        } else {
            (v * 0.5 - self.lo * 0.5) / (self.hi * 0.5 - self.lo * 0.5)
        };
        a + (b - a) * fraction as f32
    }

    fn labels(&self, room: f32) -> Vec<String> {
        let step = match self.ticks.len() {
            0 | 1 => 1.0,
            _ => self.ticks[1] - self.ticks[0],
        };
        let decimals = (0..6)
            .find(|d| {
                let scaled = step * 10f64.powi(*d);
                (scaled - scaled.round()).abs() < 1e-6 * scaled.abs().max(1.0)
            })
            .unwrap_or(6) as usize;
        let suffix = if self.percent { "%" } else { "" };
        let fixed: Vec<_> = self
            .ticks
            .iter()
            .map(|&t| if t.abs() < step * 1e-6 { 0.0 } else { t })
            .map(|t| format!("{t:.decimals$}{suffix}"))
            .collect();
        let distinct = |labels: &[String]| {
            self.ticks
                .windows(2)
                .zip(labels.windows(2))
                .all(|(ts, ls)| ts[0] == ts[1] || ls[0] != ls[1])
        };
        let fixed_width = widest(&fixed);
        let accurate =
            distinct(&fixed) && !fixed.iter().any(|label| label == "-0" || label == "-0%");
        if accurate && fixed_width <= room {
            return fixed;
        }
        // Keep the decimal place of the step even when the ticks share leading digits.
        let scientific: Vec<_> = self
            .ticks
            .iter()
            .map(|&t| {
                if t == 0.0 {
                    return format!("0{suffix}");
                }
                if step <= 0.0
                    || t.is_subnormal()
                    || t.abs().log10().floor() == f64::MAX_10_EXP as f64
                {
                    return format!("{t:e}{suffix}");
                }
                let digits = (t.abs().log10().floor() - step.log10().floor()).max(0.0) as usize;
                format!("{t:.digits$e}{suffix}")
            })
            .collect();
        let scientific = if distinct(&scientific) {
            scientific
        } else {
            self.ticks
                .iter()
                .map(|t| {
                    if *t == 0.0 {
                        format!("0{suffix}")
                    } else {
                        format!("{t:e}{suffix}")
                    }
                })
                .collect()
        };
        if accurate && fixed_width <= widest(&scientific) {
            fixed
        } else {
            scientific
        }
    }
}

/// What runs along the category axis: one band per category, or numbers.
enum Along {
    Bands(Vec<String>),
    Numbers(Axis),
}

/// The plot area of a chart with categories or numbers along one axis and values along the
/// other, with its gridlines, tick labels and axis titles drawn.
struct Frame {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    horizontal: bool,
    bands: usize,
    along: Option<Axis>,
    value: Axis,
}

impl Frame {
    /// Draws the frame below `top`; returns it and the y below its labels.
    fn new(
        d: &mut Draw,
        chart: &Chart,
        top: f32,
        along: Along,
        value: Axis,
        horizontal: bool,
    ) -> (Frame, f32) {
        let (muted, rule) = (d.pal.muted, d.pal.rule);
        // the room the extra lines of the tallest category label take
        let taller = |labels: &[String]| labels.iter().map(|l| more_lines(l)).fold(0.0, f32::max);
        let right = d.width - PAD;
        let available = right - PAD - 8.0;
        let (bands, labels, along) = match along {
            Along::Bands(labels) => (labels.len(), labels, None),
            Along::Numbers(axis) => (
                0,
                axis.labels(available / axis.ticks.len() as f32),
                Some(axis),
            ),
        };
        let horizontal = horizontal && along.is_none();
        if horizontal {
            let category_width = widest(&labels).min(d.width * 0.35);
            let x0 = PAD + category_width + 8.0;
            let value_labels = value.labels((right - x0) / value.ticks.len() as f32);
            let x1 = right - widest(&value_labels[value_labels.len() - 1..]) / 2.0;
            let title = &chart.category_axis.title;
            d.label(
                [PAD, top + LINE / 2.0],
                title,
                right - PAD,
                Anchor::Start,
                false,
            );
            let mut y0 = top + LINE + 4.0 + more_lines(title);
            if let Some(second) = &chart.second_axis {
                d.label([right, y0], &second.title, right - PAD, Anchor::End, false);
                y0 += 2.0 * LINE + more_lines(&second.title);
            }
            let band = match chart.grouping {
                Some(Grouping::Stacked | Grouping::Percent) => 24.0,
                _ => (chart.series.len() as f32 * 12.0 + 10.0).clamp(20.0, 56.0),
            };
            // a band holds every line of its label
            let band = band.max(taller(&labels) + LINE);
            let y1 = y0 + band * bands as f32;
            let frame = Frame {
                x0,
                y0,
                x1,
                y1,
                horizontal,
                bands,
                along: None,
                value,
            };
            for (t, label) in frame.value.ticks.iter().zip(value_labels) {
                let x = frame.value.at(*t, x0, x1);
                d.line(vec![[x, y0], [x, y1]], 1.0, rule);
                d.text(x, y1 + 10.0, label, SMALL, muted, Anchor::Middle);
            }
            for (i, label) in labels.iter().enumerate() {
                let (b0, b1) = frame.band(i);
                let at = [x0 - 8.0, (b0 + b1) / 2.0];
                d.label(at, label, category_width, Anchor::End, true);
            }
            let title = &chart.value_axis.title;
            let below = y1 + 10.0 + LINE;
            d.label(
                [(x0 + x1) / 2.0, below],
                title,
                x1 - x0,
                Anchor::Middle,
                false,
            );
            return (frame, below + LINE / 2.0 + more_lines(title));
        }
        let x1 = match &along {
            Some(_) => right - widest(&labels[labels.len().saturating_sub(1)..]) / 2.0,
            // the labels of a second axis on the right
            None if chart.second_axis.is_some() => right - widest(&["100.0%".into()]) - 8.0,
            None => right,
        };
        let value_labels = value.labels(x1 - PAD - 8.0);
        let x0 = PAD + widest(&value_labels) + 8.0;
        let title = &chart.value_axis.title;
        let half = (right - PAD) / 2.0;
        d.label([PAD, top + LINE / 2.0], title, half, Anchor::Start, false);
        let mut extra = more_lines(title);
        if let Some(second) = &chart.second_axis {
            d.label(
                [right, top + LINE / 2.0],
                &second.title,
                half,
                Anchor::End,
                false,
            );
            extra = extra.max(more_lines(&second.title));
        }
        let y0 = top + LINE + 10.0 + extra;
        let below_labels = taller(&labels);
        let y1 = y0 + (d.width * 0.42).clamp(140.0, 340.0);
        let frame = Frame {
            x0,
            y0,
            x1,
            y1,
            horizontal,
            bands,
            along,
            value,
        };
        for (t, label) in frame.value.ticks.iter().zip(value_labels) {
            let y = frame.value.at(*t, y1, y0);
            d.line(vec![[x0, y], [x1, y]], 1.0, rule);
            d.text(x0 - 6.0, y, label, SMALL, muted, Anchor::End);
        }
        match &frame.along {
            Some(axis) => {
                for (t, label) in axis.ticks.iter().zip(labels) {
                    let x = axis.at(*t, x0, x1);
                    d.line(vec![[x, y1], [x, y1 + 4.0]], 1.0, muted);
                    d.text(x, y1 + 12.0, label, SMALL, muted, Anchor::Middle);
                }
            }
            None => {
                let slot = (x1 - x0) / bands as f32;
                // every k-th label when the bands are too narrow for a few characters each
                let k = (28.0 / slot).ceil().max(1.0) as usize;
                for (i, label) in labels.iter().enumerate().step_by(k) {
                    let (b0, b1) = frame.band(i);
                    let at = [(b0 + b1) / 2.0, y1 + 10.0];
                    d.label(at, label, slot * k as f32 - 4.0, Anchor::Middle, false);
                }
            }
        }
        // the category axis title below the lines of the tallest category label
        let title = &chart.category_axis.title;
        let below = y1 + 12.0 + LINE + below_labels;
        d.label(
            [(x0 + x1) / 2.0, below],
            title,
            x1 - x0,
            Anchor::Middle,
            false,
        );
        (frame, below + LINE / 2.0 + more_lines(title))
    }

    /// Band `i` along the category axis, from its start to its end in pixels.
    fn band(&self, i: usize) -> (f32, f32) {
        let (a, b) = match self.horizontal {
            true => (self.y0, self.y1),
            false => (self.x0, self.x1),
        };
        let slot = (b - a) / self.bands as f32;
        (a + slot * i as f32, a + slot * (i + 1) as f32)
    }

    /// Where a value falls along the value axis, in pixels.
    fn value(&self, v: f64) -> f32 {
        match self.horizontal {
            true => self.value.at(v, self.x0, self.x1),
            false => self.value.at(v, self.y1, self.y0),
        }
    }

    /// A point from its place along the category axis and its value in pixels.
    fn point(&self, along: f32, value: f32) -> [f32; 2] {
        match self.horizontal {
            true => [value, along],
            false => [along, value],
        }
    }

    fn reference_label(&self, d: &mut Draw, [x, y]: [f32; 2], label: &str) {
        let w = label_width(label, SMALL);
        let (at, anchor, room) = if x + 4.0 + w <= self.x1 {
            (x + 4.0, Anchor::Start, self.x1 - x - 4.0)
        } else {
            let at = (x - 4.0).max(self.x0 + w).min(self.x1);
            (at, Anchor::End, at - self.x0)
        };
        let y = if y - 2.0 * SMALL < self.y0 {
            y + SMALL
        } else {
            y - SMALL
        };
        d.label([at, y], label, room, anchor, false);
    }

    /// The chart's reference lines across the plot at their values, each with its label at
    /// the end; a value off the axis (on a 100% stacked chart) is not drawn.
    fn value_lines(&self, d: &mut Draw, chart: &Chart) {
        let (a, b) = match self.horizontal {
            true => (self.y0, self.y1),
            false => (self.x0, self.x1),
        };
        for line in &chart.value_lines {
            if !(self.value.lo..=self.value.hi).contains(&line.value) {
                continue;
            }
            let at = self.value(line.value);
            let color = d.pal.amber;
            d.line(vec![self.point(a, at), self.point(b, at)], 1.5, color);
            if let Some(label) = &line.label {
                self.reference_label(d, self.point(b, at), label);
            }
        }
    }

    /// The zero line over the marks, or the bottom of the plot when zero is not in it.
    fn baseline(&self, d: &mut Draw) {
        let zero = match self.value.lo <= 0.0 && self.value.hi >= 0.0 {
            true => self.value(0.0),
            false => self.value(self.value.lo),
        };
        let line = match self.horizontal {
            true => vec![[zero, self.y0], [zero, self.y1]],
            false => vec![[self.x0, zero], [self.x1, zero]],
        };
        d.line(line, 1.0, d.pal.muted);
    }
}

fn finite(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

/// Each series' values, as shares of their category's total in percent for a 100% chart.
fn shown_values(chart: &Chart) -> Vec<Vec<f64>> {
    let values: Vec<Vec<f64>> = chart
        .series
        .iter()
        .map(|s| s.values.iter().copied().map(finite).collect())
        .collect();
    if chart.grouping != Some(Grouping::Percent) {
        return values;
    }
    let totals: Vec<f64> = (0..chart.categories.len())
        .map(|i| values.iter().map(|s| s[i].max(0.0)).sum())
        .collect();
    values
        .iter()
        .map(|s| {
            s.iter()
                .zip(&totals)
                .map(|(v, t)| {
                    if *t > 0.0 {
                        100.0 * v.max(0.0) / t
                    } else {
                        0.0
                    }
                })
                .collect()
        })
        .collect()
}

/// Percentages, whole counts or other numbers.
fn unit(chart: &Chart) -> Unit {
    let percent = chart.grouping == Some(Grouping::Percent)
        || chart.value_axis.format.starts_with("PCT")
        || chart
            .series
            .iter()
            .all(|s| s.statistic == Statistic::Percent);
    let whole = chart
        .series
        .iter()
        .all(|s| s.statistic == Statistic::Count && s.values.iter().all(|v| v.fract() == 0.0));
    match (percent, whole) {
        (true, _) => Unit::Percent,
        (false, true) => Unit::Whole,
        (false, false) => Unit::Plain,
    }
}

fn stacked(chart: &Chart) -> bool {
    matches!(chart.grouping, Some(Grouping::Stacked | Grouping::Percent))
}

/// The lowest and highest value the marks reach, with zero for the marks that stand on it:
/// stacked marks reach the sums of their positive and of their negative values.
fn value_range(chart: &Chart, values: &[Vec<f64>]) -> (f64, f64) {
    let floating = matches!(
        chart.kind,
        ChartKind::ErrorBar | ChartKind::RangeBar | ChartKind::DropLine | ChartKind::HighLow
    );
    let (mut lo, mut hi) = match floating {
        true => (f64::INFINITY, f64::NEG_INFINITY),
        false => (0.0f64, 0.0f64),
    };
    for i in 0..chart.categories.len() {
        let column = values.iter().map(|s| s[i]);
        match stacked(chart) {
            true => {
                hi = hi.max(column.clone().filter(|v| *v > 0.0).sum());
                lo = lo.min(column.filter(|v| *v < 0.0).sum());
            }
            false => column
                .filter(|v| v.is_finite())
                .for_each(|v| (lo, hi) = (lo.min(v), hi.max(v))),
        }
        for [a, b] in error_bars(chart, i).map(|(_, bar)| bar) {
            (lo, hi) = (lo.min(a), hi.max(b));
        }
    }
    // the reference lines show too; a 100% stacked chart keeps its axis from 0 to 100
    for line in chart.value_lines.iter().filter(|l| l.value.is_finite()) {
        (lo, hi) = (lo.min(line.value), hi.max(line.value));
    }
    match lo <= hi {
        true => (lo, hi),
        false => (0.0, 0.0),
    }
}

/// The error bars at category `i` with their series; none on stacked marks, where a bar
/// around a share of the stack would mislead.
fn error_bars(chart: &Chart, i: usize) -> impl Iterator<Item = (usize, [f64; 2])> + '_ {
    let n = if stacked(chart) {
        0
    } else {
        chart.series.len()
    };
    (0..n).filter_map(move |j| chart.error_bar(j, i).map(|bar| (j, bar)))
}

/// An error bar along the value axis at `along`, with a cap `cap` pixels wide at each end.
fn whisker(d: &mut Draw, frame: &Frame, along: f32, [lo, hi]: [f64; 2], cap: f32, color: Color) {
    let (a, b) = (frame.value(lo), frame.value(hi));
    d.line(
        vec![frame.point(along, a), frame.point(along, b)],
        1.0,
        color,
    );
    for end in [a, b] {
        let half = cap / 2.0;
        d.line(
            vec![
                frame.point(along - half, end),
                frame.point(along + half, end),
            ],
            1.0,
            color,
        );
    }
}

fn labels(chart: &Chart) -> Vec<String> {
    chart.categories.iter().map(|c| c.label.clone()).collect()
}

fn value_axis(chart: &Chart, values: &[Vec<f64>]) -> Axis {
    let (lo, hi) = value_range(chart, values);
    // a bottom the command set, shared by the charts of several groups
    let lo = chart.value_axis.minimum.map_or(lo, |m| lo.min(m));
    let maximum = match chart.grouping {
        Some(Grouping::Percent) => None,
        _ => chart.value_axis.maximum,
    };
    let mut axis = Axis::new(lo, hi, maximum, unit(chart));
    if chart.grouping == Some(Grouping::Percent) {
        (axis.lo, axis.hi) = (0.0, 100.0);
        axis.ticks.retain(|t| (0.0..=100.0).contains(t));
    }
    axis
}

/// The chart without the series of its second axis, the last one.
fn first_axis(chart: &Chart) -> Chart {
    let mut first = chart.clone();
    if first.second_axis.is_some() {
        first.series.pop();
        if let Some(bars) = &mut first.error_bars {
            bars.margins.truncate(first.series.len());
        }
    }
    first
}

/// The last series uses the second scale on the right or above horizontal bars.
fn second_line(d: &mut Draw, frame: &Frame, chart: &Chart, color: Color) {
    let (Some(second), Some(series)) = (&chart.second_axis, chart.series.last()) else {
        return;
    };
    let finite: Vec<f64> = series
        .values
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .collect();
    let hi = finite.iter().copied().fold(0.0, f64::max);
    let lo = finite.iter().copied().fold(0.0, f64::min);
    let unit = match second.format.starts_with("PCT") {
        true => Unit::Percent,
        false => Unit::Plain,
    };
    let axis = Axis::new(
        second.minimum.map_or(lo, |m| lo.min(m)),
        hi,
        second.maximum,
        unit,
    );
    let at = |v| {
        if frame.horizontal {
            axis.at(v, frame.x0, frame.x1)
        } else {
            axis.at(v, frame.y1, frame.y0)
        }
    };
    let muted = d.pal.muted;
    let room = if frame.horizontal {
        (frame.x1 - frame.x0) / axis.ticks.len() as f32
    } else {
        d.width - frame.x1 - 6.0
    };
    for (t, label) in axis.ticks.iter().zip(axis.labels(room)) {
        let y = at(*t);
        if frame.horizontal {
            d.line(vec![[y, frame.y0], [y, frame.y0 - 4.0]], 1.0, muted);
            d.text(
                y.min(d.width - PAD - label_width(&label, SMALL) / 2.0),
                frame.y0 - 12.0,
                label,
                SMALL,
                muted,
                Anchor::Middle,
            );
            continue;
        }
        d.line(vec![[frame.x1, y], [frame.x1 + 4.0, y]], 1.0, muted);
        d.text(frame.x1 + 6.0, y, label, SMALL, muted, Anchor::Start);
    }
    let points: Vec<[f32; 2]> = series
        .values
        .iter()
        .enumerate()
        .filter(|(_, v)| v.is_finite())
        .map(|(i, v)| {
            let (b0, b1) = frame.band(i);
            frame.point((b0 + b1) / 2.0, at(*v))
        })
        .collect();
    d.line(points.clone(), 2.0, color);
    for center in points {
        d.shapes.push(Shape::Circle {
            center,
            radius: 3.0,
            fill: color,
        });
    }
}

/// Bars, vertical or horizontal, side by side or stacked; a line on a second axis over them.
fn bars(d: &mut Draw, whole: &Chart, top: f32) -> f32 {
    let colors = d.pal.series(whole.series.len());
    let top = d.legend(whole, &colors, top);
    let first = first_axis(whole);
    let chart = &first;
    let values = shown_values(chart);
    let axis = value_axis(chart, &values);
    let horizontal = chart.orientation == Some(Orientation::Horizontal);
    let (frame, bottom) = Frame::new(d, chart, top, Along::Bands(labels(chart)), axis, horizontal);
    let n = chart.series.len();
    let zero = frame.value(0.0);
    for i in 0..chart.categories.len() {
        let (b0, b1) = frame.band(i);
        let group = (b1 - b0) * if n > 1 && !stacked(chart) { 0.8 } else { 0.7 };
        let g0 = b0 + (b1 - b0 - group) / 2.0;
        let (mut positive, mut negative) = (0.0, 0.0);
        for (j, series) in values.iter().enumerate() {
            let v = series[i];
            if stacked(chart) {
                let from = if v >= 0.0 { positive } else { negative };
                if v >= 0.0 {
                    positive += v
                } else {
                    negative += v
                }
                let (v0, v1) = (frame.value(from), frame.value(from + v));
                d.rect(frame.point(g0, v0), frame.point(g0 + group, v1), colors[j]);
            } else {
                let width = group / n as f32;
                // a hairline between bars side by side
                let gap = if n > 1 && width > 4.0 { 0.5 } else { 0.0 };
                let a = g0 + width * j as f32 + gap;
                let b = a + width - 2.0 * gap;
                d.rect(
                    frame.point(a, zero),
                    frame.point(b, frame.value(v)),
                    colors[j],
                );
                if let Some(bar) = chart.error_bar(j, i) {
                    let ink = d.pal.ink;
                    whisker(
                        d,
                        &frame,
                        (a + b) / 2.0,
                        bar,
                        ((b - a) * 0.4).min(12.0),
                        ink,
                    );
                }
            }
        }
    }
    frame.baseline(d);
    frame.value_lines(d, chart);
    second_line(d, &frame, whole, colors[colors.len() - 1]);
    bottom
}

/// Marks that float over a span at each category: points with error bars, range bars between
/// pairs of series, or points joined by a line from the lowest to the highest (drop-line and
/// high-low charts). Several series or pairs sit side by side within the band.
fn spans(d: &mut Draw, chart: &Chart, top: f32) -> f32 {
    let n = chart.series.len();
    let colors = d.pal.series(n);
    let range = chart.kind == ChartKind::RangeBar;
    let top = match range {
        true => {
            let names: Vec<String> = chart
                .series
                .chunks(2)
                .map(|pair| {
                    let names: Vec<&str> = pair.iter().map(|s| s.name.as_str()).collect();
                    names.join(" to ")
                })
                .collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let pair_colors: Vec<Color> = colors.iter().step_by(2).copied().collect();
            d.swatches(chart.legend.as_deref(), &names, &pair_colors, top)
        }
        false => d.legend(chart, &colors, top),
    };
    let values: Vec<Vec<f64>> = chart.series.iter().map(|s| s.values.clone()).collect();
    let axis = value_axis(chart, &values);
    let (frame, bottom) = Frame::new(d, chart, top, Along::Bands(labels(chart)), axis, false);
    let ink = d.pal.ink;
    // the marks side by side in a band: series, or pairs of a range bar chart
    let slots = match chart.kind {
        ChartKind::RangeBar => n / 2,
        ChartKind::ErrorBar => n,
        _ => chart.group_size.map_or(1, |k| n / k),
    };
    // the series a line from lowest to highest joins: a group of a grouped high-low chart
    let members = chart.group_size.unwrap_or(n).max(1);
    for i in 0..chart.categories.len() {
        let (b0, b1) = frame.band(i);
        let group = (b1 - b0) * if slots > 1 { 0.8 } else { 0.6 };
        let width = group / slots as f32;
        let at = |k: usize| b0 + (b1 - b0 - group) / 2.0 + width * (k as f32 + 0.5);
        let column: Vec<f64> = values.iter().map(|v| v[i]).collect();
        if range {
            for (k, pair) in column.chunks(2).enumerate() {
                if pair.iter().all(|v| v.is_finite()) {
                    let half = width * 0.4;
                    let (v0, v1) = (frame.value(pair[0]), frame.value(pair[1]));
                    d.rect([at(k) - half, v0], [at(k) + half, v1], colors[2 * k]);
                }
            }
            continue;
        }
        if chart.kind != ChartKind::ErrorBar {
            for (k, joined) in column.chunks(members).enumerate() {
                let finite: Vec<f64> = joined.iter().copied().filter(|v| v.is_finite()).collect();
                if finite.len() > 1 {
                    let lo = finite.iter().copied().fold(f64::INFINITY, f64::min);
                    let hi = finite.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    d.line(
                        vec![[at(k), frame.value(lo)], [at(k), frame.value(hi)]],
                        1.5,
                        ink,
                    );
                }
            }
        }
        for (j, v) in column.iter().enumerate() {
            let x = match chart.kind {
                ChartKind::ErrorBar => at(j),
                _ => at(j / members),
            };
            if let Some(bar) = chart.error_bar(j, i) {
                whisker(d, &frame, x, bar, (width * 0.4).min(12.0), colors[j]);
            }
            if v.is_finite() {
                d.shapes.push(Shape::Circle {
                    center: [x, frame.value(*v)],
                    radius: 3.5,
                    fill: colors[j],
                });
            }
        }
    }
    frame.value_lines(d, chart);
    bottom
}

/// Lines with a dot at each value, or areas, stacked when the chart says so.
fn lines(d: &mut Draw, chart: &Chart, top: f32) -> f32 {
    let colors = d.pal.series(chart.series.len());
    let top = d.legend(chart, &colors, top);
    let values = shown_values(chart);
    let axis = value_axis(chart, &values);
    let horizontal = chart.orientation == Some(Orientation::Horizontal);
    let (frame, bottom) = Frame::new(d, chart, top, Along::Bands(labels(chart)), axis, horizontal);
    let n = chart.categories.len();
    let centers: Vec<f32> = (0..n)
        .map(|i| {
            let (b0, b1) = frame.band(i);
            (b0 + b1) / 2.0
        })
        .collect();
    let area = chart.kind == ChartKind::Area;
    if let (ChartKind::Difference, [a, b]) = (chart.kind, &values[..]) {
        // the area between the two lines, in the first series' color
        let at = |s: &[f64]| -> Vec<[f32; 2]> {
            (0..n)
                .map(|i| frame.point(centers[i], frame.value(s[i])))
                .collect()
        };
        d.shapes.push(Shape::Band {
            upper: at(a),
            lower: at(b),
            fill: colors[0].alpha(90),
        });
    }
    let mut below = vec![0.0; n];
    for (j, series) in values.iter().enumerate() {
        let base: Vec<f64> = match area && stacked(chart) {
            true => below.clone(),
            false => vec![0.0; n],
        };
        let upper: Vec<[f32; 2]> = (0..n)
            .map(|i| frame.point(centers[i], frame.value(base[i] + series[i])))
            .collect();
        if area {
            let lower = (0..n)
                .map(|i| frame.point(centers[i], frame.value(base[i])))
                .collect();
            let fill = match stacked(chart) {
                true => colors[j],
                // areas over each other let the ones behind show through
                false => colors[j].alpha(90),
            };
            d.shapes.push(Shape::Band {
                upper: upper.clone(),
                lower,
                fill,
            });
            d.line(upper, 1.5, colors[j]);
        } else {
            // a missing value breaks the line and has no point, such as the first moving range
            let raw = &chart.series[j].values;
            let shown: Vec<Option<[f32; 2]>> = (0..n)
                .map(|i| {
                    raw.get(i)
                        .is_some_and(|v| v.is_finite())
                        .then_some(upper[i])
                })
                .collect();
            for run in shown.split(Option::is_none) {
                d.line(run.iter().flatten().copied().collect(), 2.0, colors[j]);
            }
            if n <= 40 {
                for point in shown.into_iter().flatten() {
                    d.shapes.push(Shape::Circle {
                        center: point,
                        radius: 3.0,
                        fill: colors[j],
                    });
                }
            }
        }
        below.iter_mut().zip(series).for_each(|(b, v)| *b += v);
    }
    for (i, &center) in centers.iter().enumerate() {
        for (j, bar) in error_bars(chart, i) {
            whisker(d, &frame, center, bar, 8.0, colors[j]);
        }
    }
    frame.baseline(d);
    frame.value_lines(d, chart);
    bottom
}

/// The x value of each category: its number, or its label read as one.
fn x_values(chart: &Chart) -> Option<Vec<f64>> {
    chart
        .categories
        .iter()
        .map(|c| match &c.value {
            Cell::Number(x) if x.is_finite() => Some(*x),
            _ => c.label.trim().parse().ok(),
        })
        .collect()
}

/// A dot per category and series, at the category's x value.
fn scatter(d: &mut Draw, chart: &Chart, top: f32) -> Option<f32> {
    let xs = x_values(chart)?;
    let colors = d.pal.series(chart.series.len());
    let top = d.legend(chart, &colors, top);
    let ys: Vec<f64> = chart
        .series
        .iter()
        .flat_map(|s| s.values.iter().copied().filter(|v| v.is_finite()))
        .collect();
    let range = |v: &[f64]| {
        let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        (lo, hi)
    };
    let (x_lo, x_hi) = range(&xs);
    let (y_lo, y_hi) = range(&ys);
    if !y_lo.is_finite() {
        return None;
    }
    let x_axis = Axis::new(x_lo, x_hi, None, Unit::Plain);
    let y_axis = Axis::new(y_lo, y_hi, chart.value_axis.maximum, unit(chart));
    let (frame, bottom) = Frame::new(d, chart, top, Along::Numbers(x_axis), y_axis, false);
    let along = frame.along.as_ref()?;
    for t in &along.ticks {
        let x = along.at(*t, frame.x0, frame.x1);
        d.line(vec![[x, frame.y0], [x, frame.y1]], 1.0, d.pal.rule);
    }
    for (series, &color) in chart.series.iter().zip(&colors) {
        for (x, y) in xs.iter().zip(&series.values) {
            if y.is_finite() {
                d.shapes.push(Shape::Circle {
                    center: [
                        along.at(*x, frame.x0, frame.x1),
                        frame.value.at(*y, frame.y1, frame.y0),
                    ],
                    radius: 3.5,
                    fill: color.alpha(220),
                });
            }
        }
    }
    Some(bottom)
}

/// Bars over the bins, touching, with the normal curve over them when the chart has one.
fn histogram(d: &mut Draw, chart: &Chart, top: f32) -> Option<f32> {
    let bins: Vec<[f64; 2]> = chart
        .categories
        .iter()
        .map(|c| c.bin)
        .collect::<Option<_>>()?;
    let counts: Vec<f64> = chart.series[0].values.iter().copied().map(finite).collect();
    let (lo, hi) = (bins[0][0], bins[bins.len() - 1][1]);
    let width = bins[0][1] - bins[0][0];
    let density = |x: f64, n: &crate::chart::NormalCurve| {
        let z = (x - n.mean) / n.std_dev;
        n.total * width * (-z * z / 2.0).exp() / (n.std_dev * (2.0 * std::f64::consts::PI).sqrt())
    };
    let peak = chart.normal.as_ref().map_or(0.0, |n| density(n.mean, n));
    let top_count = counts.iter().copied().fold(peak, f64::max);
    let value = Axis::new(0.0, top_count, chart.value_axis.maximum, unit(chart));
    let along = Along::Numbers(Axis::exact(lo, hi));
    let (frame, bottom) = Frame::new(d, chart, top, along, value, false);
    let x_axis = frame.along.as_ref()?;
    let x = |v: f64| x_axis.at(v, frame.x0, frame.x1);
    let fill = d.pal.ramp[0];
    for (bin, count) in bins.iter().zip(&counts) {
        // a hairline of paper between bars
        let (a, b) = (x(bin[0]) + 0.5, x(bin[1]) - 0.5);
        d.rect([a, frame.value(0.0)], [b, frame.value(*count)], fill);
    }
    frame.baseline(d);
    if let Some(normal) = &chart.normal {
        let steps = 120;
        let curve = (0..=steps)
            .map(|k| {
                let v = lo + (hi - lo) * k as f64 / steps as f64;
                [x(v), frame.value(density(v, normal).min(frame.value.hi))]
            })
            .collect();
        d.line(curve, 2.0, d.pal.amber);
    }
    Some(bottom)
}

/// The slices of the first series, clockwise from twelve o'clock, with a legend of labels and
/// shares beside the pie, or below it when the picture is narrow.
fn pie(d: &mut Draw, chart: &Chart, top: f32) -> Option<f32> {
    let values: Vec<f64> = chart.series[0]
        .values
        .iter()
        .map(|v| finite(*v).max(0.0))
        .collect();
    let total: f64 = values.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let mut colors = d.pal.series(values.len());
    for (color, category) in colors.iter_mut().zip(&chart.categories) {
        if category.missing {
            *color = d.pal.muted;
        }
    }
    let room = d.width - 2.0 * PAD;
    let narrow = room < 460.0;
    let radius = match narrow {
        true => (room * 0.35).clamp(50.0, 120.0),
        false => (room * 0.22).clamp(60.0, 140.0),
    };
    let center = [PAD + radius, top + 8.0 + radius];
    let mut angle = 0.0f32;
    for (v, &fill) in values.iter().zip(&colors) {
        let sweep = (std::f64::consts::TAU * v / total) as f32;
        if sweep > 0.0 {
            d.shapes.push(Shape::Wedge {
                center,
                radius,
                start: angle,
                end: angle + sweep,
                fill,
                edge: d.pal.paper,
            });
        }
        angle += sweep;
    }
    let (x, mut y) = match narrow {
        true => (PAD, center[1] + radius + 12.0),
        false => (PAD + 2.0 * radius + 28.0, top + 8.0),
    };
    let right = d.width - PAD;
    let title = &chart.category_axis.title;
    if !title.is_empty() {
        d.label([x, y + LINE / 2.0], title, right - x, Anchor::Start, false);
        y += LINE + more_lines(title);
    }
    for ((category, v), &color) in chart.categories.iter().zip(&values).zip(&colors) {
        // a label broken by "\n" makes its row taller
        let row = LINE + more_lines(&category.label);
        let mid = y + row / 2.0;
        let share = format!("{:.1}%", 100.0 * v / total);
        let room = right - x - 15.0 - text_width("100.0%", SMALL) - 10.0;
        d.rect([x, mid - 5.0], [x + 10.0, mid + 5.0], color);
        let parts = label_lines(&category.label);
        let first = mid - (parts.len() - 1) as f32 * GAP / 2.0;
        for (i, line) in parts.iter().enumerate() {
            let line = fit(line, SMALL, room);
            d.text(
                x + 15.0,
                first + i as f32 * GAP,
                line,
                SMALL,
                d.pal.ink,
                Anchor::Start,
            );
        }
        d.text(right, mid, share, SMALL, d.pal.muted, Anchor::End);
        y += row;
    }
    Some(y.max(center[1] + radius) + 8.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::{Axis as ChartAxis, Category, ErrorBars, NormalCurve, Series, Tier};

    pub(crate) fn chart(kind: ChartKind, grouping: Option<Grouping>, series: &[&[f64]]) -> Chart {
        let n = series[0].len();
        Chart {
            group_size: None,
            value_lines: Vec::new(),
            as_written: Vec::new(),
            kind,
            tier: Tier::Presentation,
            orientation: Some(Orientation::Vertical),
            grouping,
            title: "Fruit eaten per week".into(),
            subtitle: None,
            footnote: None,
            category_axis: ChartAxis {
                title: "Fruit".into(),
                format: String::new(),
                maximum: None,
                minimum: None,
                variable: None,
            },
            value_axis: ChartAxis {
                title: "Count".into(),
                format: "F8.0".into(),
                maximum: None,
                minimum: None,
                variable: None,
            },
            legend: (series.len() > 1).then(|| "Household".into()),
            categories: (0..n)
                .map(|i| Category {
                    label: format!("Kind {}", i + 1),
                    value: Cell::Number(i as f64 + 1.0),
                    missing: false,
                    bin: None,
                })
                .collect(),
            series: series
                .iter()
                .enumerate()
                .map(|(j, values)| Series {
                    name: format!("Group {}", j + 1),
                    statistic: Statistic::Count,
                    variable: None,
                    value: Cell::Empty,
                    values: values.to_vec(),
                })
                .collect(),
            normal: None,
            error_bars: None,
            second_axis: None,
            plot: None,
            outline: None,
            hidden: false,
        }
    }

    /// The bars: rectangles in a series color, without the legend's swatches.
    fn bars_of(scene: &Scene, colors: &[Color]) -> Vec<(f32, f32, f32, f32, Color)> {
        scene
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { x, y, w, h, fill } if colors.contains(fill) && *w > 10.5 => {
                    Some((*x, *y, *w, *h, *fill))
                }
                _ => None,
            })
            .collect()
    }

    /// Upright lines of width 1 in `color`: the stems of error bars, top and bottom y.
    fn stems(scene: &Scene, color: Color) -> Vec<(f32, f32)> {
        scene
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line {
                    points,
                    width,
                    color: c,
                } if *width == 1.0 && *c == color && points[0][0] == points[1][0] => Some((
                    points[0][1].min(points[1][1]),
                    points[0][1].max(points[1][1]),
                )),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn error_bars_reach_their_half_length_on_both_sides_of_the_value() {
        let mut c = chart(ChartKind::Line, None, &[&[10.0, 20.0]]);
        c.error_bars = Some(ErrorBars {
            label: "95% CI".into(),
            margins: vec![vec![2.0, 25.0]],
            lower: Vec::new(),
        });
        let s = scene(&c, 600.0, Paper::Light).unwrap();
        let petrol = Palette::of(Paper::Light).ramp[0];
        let bars = stems(&s, petrol);
        assert_eq!(bars.len(), 2);
        let length = |(top, bottom): (f32, f32)| bottom - top;
        assert!((length(bars[1]) / length(bars[0]) - 12.5).abs() < 1e-3);
        // each dot sits in the middle of its bar
        let dots: Vec<f32> = s
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle { center, .. } => Some(center[1]),
                _ => None,
            })
            .collect();
        for (dot, (top, bottom)) in dots.iter().zip(&bars) {
            assert!((dot - (top + bottom) / 2.0).abs() < 0.01);
        }
        // the axis reaches the top of the longer bar, 45, and the bottom of it, -5
        let labels: Vec<&str> = s
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(
            labels.contains(&"50") && labels.contains(&"-10"),
            "{labels:?}"
        );
        // bars carry theirs in ink; stacked marks none
        c.kind = ChartKind::Bar;
        let ink = Palette::of(Paper::Dark).ink;
        assert_eq!(stems(&scene(&c, 600.0, Paper::Dark).unwrap(), ink).len(), 2);
        c.grouping = Some(Grouping::Stacked);
        assert!(stems(&scene(&c, 600.0, Paper::Dark).unwrap(), ink).is_empty());
    }

    fn circles(scene: &Scene) -> Vec<[f32; 2]> {
        scene
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle { center, .. } => Some(*center),
                _ => None,
            })
            .collect()
    }

    fn texts(scene: &Scene) -> Vec<&str> {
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
    fn error_bar_points_sit_side_by_side_off_zero() {
        let mut c = chart(ChartKind::ErrorBar, None, &[&[50.0, 60.0], &[52.0, 58.0]]);
        c.error_bars = Some(ErrorBars {
            label: "2 SE".into(),
            margins: vec![vec![1.0, 2.0], vec![1.0, 1.0]],
            lower: Vec::new(),
        });
        let s = scene(&c, 600.0, Paper::Light).unwrap();
        let dots = circles(&s);
        assert_eq!(dots.len(), 4);
        // the two series of a category apart along the axis, each on its whisker
        assert!(dots[1][0] > dots[0][0] + 10.0);
        let petrol = Palette::of(Paper::Light).ramp[0];
        assert_eq!(stems(&s, petrol).len(), 2);
        // the axis does not reach down to zero
        assert!(!texts(&s).contains(&"0"), "{:?}", texts(&s));
    }

    #[test]
    fn range_bars_float_between_their_pair() {
        let c = chart(ChartKind::RangeBar, None, &[&[10.0, 30.0], &[20.0, 35.0]]);
        let s = scene(&c, 600.0, Paper::Light).unwrap();
        let petrol = Palette::of(Paper::Light).ramp[0];
        let bars = bars_of(&s, &[petrol]);
        assert_eq!(bars.len(), 2);
        // 10 units tall against 5
        assert!((bars[0].3 / bars[1].3 - 2.0).abs() < 1e-3);
    }

    #[test]
    fn drop_lines_join_the_lowest_and_highest_points() {
        let c = chart(
            ChartKind::DropLine,
            None,
            &[&[10.0, 30.0], &[20.0, 35.0], &[15.0, 32.0]],
        );
        let s = scene(&c, 600.0, Paper::Light).unwrap();
        assert_eq!(circles(&s).len(), 6);
        let ink = Palette::of(Paper::Light).ink;
        let joins: Vec<&Vec<[f32; 2]>> = s
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Line {
                    points,
                    width,
                    color,
                } if *width == 1.5 && *color == ink => Some(points),
                _ => None,
            })
            .collect();
        assert_eq!(joins.len(), 2);
        // from 10 to 20 and from 30 to 35: twice as long
        let length = |p: &Vec<[f32; 2]>| (p[0][1] - p[1][1]).abs();
        assert!((length(joins[0]) / length(joins[1]) - 2.0).abs() < 1e-3);
    }

    #[test]
    fn a_difference_chart_fills_between_its_lines() {
        let c = chart(ChartKind::Difference, None, &[&[10.0, 30.0], &[20.0, 25.0]]);
        let s = scene(&c, 600.0, Paper::Light).unwrap();
        let bands = s
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Band { .. }))
            .count();
        assert_eq!(bands, 1);
    }

    #[test]
    fn a_line_on_the_second_axis_reaches_its_own_scale() {
        let mut c = chart(ChartKind::Bar, None, &[&[30.0, 10.0], &[75.0, 100.0]]);
        c.series[1].statistic = Statistic::Percent;
        c.second_axis = Some(ChartAxis {
            title: "Cumulative Percent".into(),
            format: "PCT8.1".into(),
            maximum: Some(100.0),
            minimum: None,
            variable: None,
        });
        let s = scene(&c, 600.0, Paper::Light).unwrap();
        let colors = Palette::of(Paper::Light).series(2);
        // one bar per category: the line's series has none
        assert_eq!(bars_of(&s, &colors).len(), 2);
        let dots = circles(&s);
        assert_eq!(dots.len(), 2);
        let labels = texts(&s);
        assert!(labels.contains(&"100%") && labels.contains(&"Cumulative Percent"));
        // 100 on the right axis is the top of the plot; the first bar, 30 of 30, reaches it too
        let top = bars_of(&s, &colors)[0].1;
        assert!((dots[1][1] - top).abs() < 0.5, "{dots:?} {top}");
        // Horizontal bars with a secondary series normally use the native chart.
        c.orientation = Some(Orientation::Horizontal);
        assert!(scene(&c, 600.0, Paper::Light).is_none());
        c.value_lines.push(crate::chart::ValueLine {
            value: 20.0,
            label: Some("Target".into()),
        });
        let s = scene(&c, 600.0, Paper::Light).unwrap();
        let bars = bars_of(&s, &colors);
        assert!(texts(&s).contains(&"Target"));
        assert!((circles(&s)[1][0] - bars[0].0 - bars[0].2).abs() < 0.5);
    }

    #[test]
    fn ticks_are_steps_of_one_two_or_five() {
        assert_eq!(
            ticks(0.0, 37.0, 5, false),
            vec![0.0, 10.0, 20.0, 30.0, 40.0]
        );
        assert_eq!(
            ticks(0.0, 100.0, 5, false),
            vec![0.0, 20.0, 40.0, 60.0, 80.0, 100.0]
        );
        assert_eq!(
            ticks(-3.0, 7.0, 5, false),
            vec![-4.0, -2.0, 0.0, 2.0, 4.0, 6.0, 8.0]
        );
        assert_eq!(
            ticks(0.0, 0.9, 5, false),
            vec![0.0, 0.2, 0.4, 0.6, 0.8, 1.0]
        );
        assert_eq!(ticks(0.0, 0.3, 5, false), vec![0.0, 0.1, 0.2, 0.3]);
        assert_eq!(
            ticks(1200.0, 1350.0, 5, false),
            vec![1200.0, 1250.0, 1300.0, 1350.0]
        );
        // whole counts: no half steps
        assert_eq!(ticks(0.0, 2.0, 5, true), vec![0.0, 1.0, 2.0]);
        assert_eq!(ticks(0.0, 2.0, 5, false), vec![0.0, 0.5, 1.0, 1.5, 2.0]);
        // nothing to span: zero to one, or half the value around it
        assert_eq!(
            ticks(0.0, 0.0, 5, false),
            vec![0.0, 0.2, 0.4, 0.6, 0.8, 1.0]
        );
        assert_eq!(ticks(4.0, 4.0, 5, false), vec![2.0, 3.0, 4.0, 5.0, 6.0]);
    }

    #[test]
    fn smallest_tick_spacings_keep_distinct_finite_bounds() {
        let u = f64::from_bits(1);
        for (lo, hi) in [
            (0., u),
            (-u, 0.),
            (-u, u),
            (u, 2. * u),
            (0., 5. * u),
            (u, u),
            (-u, -u),
            (1., 1_f64.next_up()),
            (f64::MAX.next_down(), f64::MAX),
        ] {
            let axis = Axis::new(lo, hi, None, Unit::Plain);
            assert!(axis.lo <= lo && hi <= axis.hi && axis.lo < axis.hi);
            assert!(axis.ticks.len() >= 2 && axis.ticks.windows(2).all(|p| p[0] < p[1]));
            for (tick, label) in axis.ticks.iter().zip(axis.labels(100.0)) {
                assert!(tick.is_finite() && axis.at(*tick, 0., 1.).is_finite());
                assert_eq!(label.parse::<f64>().unwrap(), *tick);
            }
            if lo != hi && hi - lo <= 5. * u {
                assert_eq!(axis.ticks, [lo, hi]);
            }
        }
    }

    #[test]
    fn outer_ticks_stop_at_finite_bounds() {
        for limit in [1.7e308, f64::MAX] {
            let axis = Axis::new(-limit, limit, None, Unit::Plain);
            assert_eq!((axis.lo, axis.hi), (-limit, limit));
            for (tick, label) in axis.ticks.iter().zip(axis.labels(100.0)) {
                assert!(tick.is_finite());
                assert_eq!(label.parse::<f64>().unwrap(), *tick);
            }
            for value in [-limit, limit] {
                let single = Axis::new(value, value, None, Unit::Plain);
                assert!(single.lo.is_finite() && single.hi.is_finite());
                assert!(single.lo <= value && single.hi >= value && single.lo < single.hi);
            }
        }
    }

    #[test]
    fn tick_labels_carry_the_step_s_decimals_and_a_percent_sign() {
        let axis = Axis::new(0.0, 0.9, None, Unit::Plain);
        assert_eq!(
            axis.labels(100.0),
            ["0.0", "0.2", "0.4", "0.6", "0.8", "1.0"]
        );
        let axis = Axis::new(0.0, 47.0, None, Unit::Percent);
        assert_eq!(
            axis.labels(100.0),
            ["0%", "10%", "20%", "30%", "40%", "50%"]
        );
        assert_eq!(axis.labels(1.0), axis.labels(100.0));
        // a maximum from the syntax is the top; the ticks stop at it
        let axis = Axis::new(0.0, 37.0, Some(45.0), Unit::Whole);
        assert_eq!((axis.lo, axis.hi), (0.0, 45.0));
        assert_eq!(axis.ticks, vec![0.0, 10.0, 20.0, 30.0, 40.0]);
    }

    #[test]
    fn scientific_ticks_keep_distinct_values_and_percent_signs() {
        let tiny = Axis::new(0.0, 4e-200, None, Unit::Percent);
        assert_eq!(
            tiny.labels(100.0),
            ["0%", "1e-200%", "2e-200%", "3e-200%", "4e-200%"]
        );
        let close = Axis::new(1.001e-200, 1.005e-200, None, Unit::Plain);
        let labels = close.labels(100.0);
        assert!(
            labels.windows(2).all(|pair| pair[0] != pair[1]),
            "{labels:?}"
        );
    }

    #[test]
    fn bars_stand_on_zero_in_proportion_to_their_values() {
        let c = chart(
            ChartKind::Bar,
            Some(Grouping::Clustered),
            &[&[10.0, 20.0, 35.0]],
        );
        let scene = scene(&c, 600.0, Paper::Light).unwrap();
        let petrol = Palette::of(Paper::Light).ramp[0];
        let bars = bars_of(&scene, &[petrol]);
        assert_eq!(bars.len(), 3);
        let bottom = bars[0].1 + bars[0].3;
        for &(x, y, w, h, _) in &bars {
            assert!((y + h - bottom).abs() < 0.01, "all stand on the zero line");
            assert!((w - bars[0].2).abs() < 0.01, "all equally wide");
            let _ = x;
        }
        // the axis runs 0 to 40, so 10 is a quarter of the way up
        let full = bars[2].3 / 35.0 * 40.0;
        assert!((bars[0].3 - full / 4.0).abs() < 0.01);
        assert!((bars[1].3 - full / 2.0).abs() < 0.01);
        assert!(bars[0].0 < bars[1].0 && bars[1].0 < bars[2].0);
    }

    #[test]
    fn clustered_bars_sit_side_by_side_within_their_band() {
        let c = chart(
            ChartKind::Bar,
            Some(Grouping::Clustered),
            &[&[4.0, 6.0], &[8.0, 2.0]],
        );
        let scene = scene(&c, 600.0, Paper::Light).unwrap();
        let colors = Palette::of(Paper::Light).series(2);
        let bars = bars_of(&scene, &colors);
        assert_eq!(bars.len(), 4);
        // category 1: series 1 then series 2, touching but for a hairline
        let (a, b) = (bars[0], bars[1]);
        assert_eq!((a.4, b.4), (colors[0], colors[1]));
        assert!((a.0 + a.2 + 1.0 - b.0).abs() < 0.01);
        assert!((b.3 - 2.0 * a.3).abs() < 0.01, "8 is twice 4");
    }

    #[test]
    fn stacked_bars_reach_the_sum_of_their_values() {
        let c = chart(
            ChartKind::Bar,
            Some(Grouping::Stacked),
            &[&[10.0, 30.0], &[20.0, 10.0]],
        );
        let scene = scene(&c, 600.0, Paper::Light).unwrap();
        let colors = Palette::of(Paper::Light).series(2);
        let bars = bars_of(&scene, &colors);
        assert_eq!(bars.len(), 4);
        let (first, second) = (bars[0], bars[1]);
        // the second segment starts where the first ends, at the same x and width
        assert!((second.1 + second.3 - first.1).abs() < 0.01);
        assert_eq!((first.0, first.2), (second.0, second.2));
        // 10 + 20 = 30 and 30 + 10 = 40: the second column is a third taller
        let column = |i: usize| bars[2 * i].3 + bars[2 * i + 1].3;
        assert!((column(1) / column(0) - 4.0 / 3.0).abs() < 1e-4);
    }

    #[test]
    fn hundred_percent_bars_fill_the_plot() {
        let c = chart(
            ChartKind::Bar,
            Some(Grouping::Percent),
            &[&[1.0, 30.0], &[3.0, 10.0]],
        );
        let scene = scene(&c, 600.0, Paper::Light).unwrap();
        let colors = Palette::of(Paper::Light).series(2);
        let bars = bars_of(&scene, &colors);
        let column = |i: usize| bars[2 * i].3 + bars[2 * i + 1].3;
        assert!((column(0) - column(1)).abs() < 0.01);
        // a quarter and three quarters
        assert!((bars[0].3 / column(0) - 0.25).abs() < 1e-4);
        assert!((bars[2].3 / column(1) - 0.75).abs() < 1e-4);
    }

    #[test]
    fn a_value_line_crosses_the_plot_at_its_value() {
        use crate::chart::ValueLine;
        let mut c = chart(
            ChartKind::Bar,
            Some(Grouping::Clustered),
            &[&[10.0, 20.0, 35.0]],
        );
        c.value_lines = vec![ValueLine {
            value: 30.0,
            label: Some("target".into()),
        }];
        let scene = scene(&c, 600.0, Paper::Light).unwrap();
        let palette = Palette::of(Paper::Light);
        let bars = bars_of(&scene, &[palette.ramp[0]]);
        let amber: Vec<&Vec<[f32; 2]>> = (scene.shapes.iter())
            .filter_map(|s| match s {
                Shape::Line { points, color, .. } if *color == palette.amber => Some(points),
                _ => None,
            })
            .collect();
        assert_eq!(amber.len(), 1);
        let line = amber[0];
        // level, from the left of the first bar's band to the right of the last one's
        assert_eq!(line[0][1], line[1][1]);
        assert!(line[0][0] < bars[0].0 && line[1][0] > bars[2].0 + bars[2].2);
        // on the axis from 0 to 40, 30 lies three quarters up
        let bottom = bars[0].1 + bars[0].3;
        let full = bars[2].3 / 35.0 * 40.0;
        assert!((bottom - line[0][1] - full * 0.75).abs() < 0.01);
        assert!(texts(&scene).contains(&"target"));
        // lying bars: the line stands upright at its value
        c.orientation = Some(Orientation::Horizontal);
        let scene = super::scene(&c, 600.0, Paper::Light).unwrap();
        let upright = scene.shapes.iter().any(|s| {
            matches!(s, Shape::Line { points, color, .. }
                if *color == palette.amber && points[0][0] == points[1][0] && points[0][1] != points[1][1])
        });
        assert!(upright);
        // Vega-Lite: the marks and a rule at 30 on the value channel, in a layer each
        let spec = serde_json::to_string(&c.vega_lite()).unwrap();
        assert!(spec.contains(r#""reference":30.0"#), "{spec}");
        assert!(spec.contains(r#""type":"rule""#), "{spec}");
        // a 100% stacked chart's scale runs to 1, so 30 percent is 0.3 there
        c.grouping = Some(Grouping::Percent);
        let spec = serde_json::to_string(&c.vega_lite()).unwrap();
        assert!(spec.contains(r#""reference":0.3"#), "{spec}");
    }

    #[test]
    fn horizontal_bars_grow_to_the_right() {
        let mut c = chart(ChartKind::Bar, Some(Grouping::Clustered), &[&[10.0, 20.0]]);
        c.orientation = Some(Orientation::Horizontal);
        let scene = scene(&c, 600.0, Paper::Light).unwrap();
        let petrol = Palette::of(Paper::Light).ramp[0];
        let bars: Vec<_> = scene
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { x, y, w, h, fill } if *fill == petrol => Some((*x, *y, *w, *h)),
                _ => None,
            })
            .collect();
        assert_eq!(bars.len(), 2);
        assert_eq!(bars[0].0, bars[1].0, "both start at zero");
        assert!((bars[1].2 - 2.0 * bars[0].2).abs() < 0.01);
        assert!(bars[0].1 < bars[1].1, "the first category on top");
    }

    #[test]
    fn pie_slices_have_angles_in_proportion_and_close_the_circle() {
        let c = chart(ChartKind::Pie, None, &[&[1.0, 2.0, 0.0, 5.0]]);
        let scene = scene(&c, 600.0, Paper::Light).unwrap();
        let wedges: Vec<(f32, f32)> = scene
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Wedge { start, end, .. } => Some((*start, *end)),
                _ => None,
            })
            .collect();
        // the empty slice is left out
        assert_eq!(wedges.len(), 3);
        let tau = std::f32::consts::TAU;
        assert_eq!(wedges[0].0, 0.0);
        assert!((wedges[0].1 - tau / 8.0).abs() < 1e-5);
        assert!((wedges[1].1 - wedges[1].0 - tau / 4.0).abs() < 1e-5);
        assert!((wedges[2].1 - tau).abs() < 1e-5);
        let shares: Vec<&str> = scene
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, .. } if text.ends_with('%') => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(shares, ["12.5%", "25.0%", "0.0%", "62.5%"]);
    }

    #[test]
    fn the_normal_curve_peaks_at_the_mean_scaled_to_the_bars() {
        let mut c = chart(ChartKind::Histogram, None, &[&[2.0, 6.0, 2.0]]);
        for (i, category) in c.categories.iter_mut().enumerate() {
            category.bin = Some([i as f64 * 10.0, (i + 1) as f64 * 10.0]);
        }
        c.normal = Some(NormalCurve {
            mean: 15.0,
            std_dev: 5.0,
            total: 10.0,
        });
        let scene = scene(&c, 600.0, Paper::Light).unwrap();
        let curve = scene
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Line { points, .. } if points.len() == 121 => Some(points.clone()),
                _ => None,
            })
            .expect("a curve");
        let petrol = Palette::of(Paper::Light).ramp[0];
        let bars = bars_of(&scene, &[petrol]);
        assert_eq!(bars.len(), 3);
        // the bars touch but for a hairline and span the curve's range
        assert!((bars[0].0 + bars[0].2 + 1.0 - bars[1].0).abs() < 0.01);
        assert!((curve[0][0] - (bars[0].0 - 0.5)).abs() < 0.01);
        // height at the mean: 10 cases x width 10 x density 1/(5 sqrt(2 pi)) = 7.98
        let middle = curve[60];
        let bottom = bars[1].1 + bars[1].3;
        let per_case = bars[1].3 / 6.0;
        let peak = 100.0 / (5.0 * (2.0 * std::f32::consts::PI).sqrt());
        assert!(((bottom - middle[1]) / per_case - peak).abs() < 0.01);
    }

    #[test]
    fn a_scatter_plot_needs_numbers_for_x() {
        let mut c = chart(ChartKind::Scatter, None, &[&[3.0, 5.0, 4.0]]);
        let scene_of = |c: &Chart| scene(c, 600.0, Paper::Light);
        let dots = |s: Scene| {
            s.shapes
                .iter()
                .filter(|s| matches!(s, Shape::Circle { .. }))
                .count()
        };
        assert_eq!(dots(scene_of(&c).unwrap()), 3);
        c.categories[1].value = Cell::Text("many".into());
        c.categories[1].label = "many".into();
        assert!(scene_of(&c).is_none());
    }

    #[test]
    fn series_colors_run_from_petrol_to_amber() {
        let light = Palette::of(Paper::Light);
        assert_eq!(light.series(1), vec![Color::hex(0x0B4F5C)]);
        assert_eq!(
            light.series(2),
            vec![Color::hex(0x0B4F5C), Color::hex(0xC98318)]
        );
        assert_eq!(light.series(4), light.ramp.to_vec());
        // an odd count has a neutral middle; more than four shade each side
        let three = light.series(3);
        assert_eq!(three, vec![light.ramp[0], light.neutral, light.ramp[3]]);
        let six = light.series(6);
        assert_eq!(six[1], light.ramp[0].mix(light.ramp[1], 0.5));
        assert_eq!(
            (six[2], six[3], six[5]),
            (light.ramp[1], light.ramp[2], light.ramp[3])
        );
    }

    #[test]
    fn long_labels_are_cut_and_titles_wrap() {
        let long = "A label much too long to fit the room it has been given here";
        let cut = fit(long, SMALL, 80.0);
        assert!(cut.ends_with('\u{2026}') && text_width(&cut, SMALL) <= 80.0);
        let lines = wrap(long, SMALL, 120.0);
        assert!(lines.len() > 2);
        assert!(lines.iter().all(|l| text_width(l, SMALL) <= 120.0));
        assert_eq!(lines.join(" "), long);
    }

    #[test]
    fn labels_break_where_they_say_and_titles_stay_one_line() {
        // "\n" in a category label, a series name, the axis titles and the chart title
        let breaking = |kind: ChartKind, horizontal: bool| {
            let mut c = chart(kind, None, &[&[3.0, 5.0], &[4.0, 2.0]]);
            if horizontal {
                c.orientation = Some(Orientation::Horizontal);
            }
            c.title = "Fruit \\n eaten".into();
            c.categories[0].label = "Kind \\n one".into();
            c.series[0].name = "Group \\n one".into();
            c.category_axis.title = "Fruit \\n kind".into();
            c.value_axis.title = "Count \\n of cases".into();
            c
        };
        let cases = [
            (ChartKind::Bar, false),
            (ChartKind::Bar, true),
            (ChartKind::Line, false),
            (ChartKind::Pie, false),
        ];
        for (kind, horizontal) in cases {
            let c = breaking(kind, horizontal);
            let s = scene(&c, 600.0, Paper::Light).unwrap();
            let t = texts(&s);
            assert!(t.iter().all(|t| !t.contains('\\')), "{kind:?}: {t:?}");
            assert!(t.contains(&"Fruit eaten"), "{kind:?}: {t:?}");
            for line in ["Kind", "one", "kind"] {
                assert!(t.contains(&line), "{kind:?} {line}: {t:?}");
            }
            if kind != ChartKind::Pie {
                for line in ["Group", "of cases"] {
                    assert!(t.contains(&line), "{kind:?} {line}: {t:?}");
                }
            }
            // the broken labels take room: the scene is taller than with plain labels (a pie's
            // legend beside it is shorter than the pie)
            if kind == ChartKind::Pie {
                continue;
            }
            let plain = scene(
                &chart(kind, None, &[&[3.0, 5.0], &[4.0, 2.0]]),
                600.0,
                Paper::Light,
            );
            let plain = match horizontal {
                false => plain.unwrap(),
                true => {
                    let mut c = chart(kind, None, &[&[3.0, 5.0], &[4.0, 2.0]]);
                    c.orientation = Some(Orientation::Horizontal);
                    scene(&c, 600.0, Paper::Light).unwrap()
                }
            };
            assert!(s.height > plain.height, "{kind:?}");
        }
    }
}
