//! IGRAPH: the numbers of its charts on small made-up workshop data, worked out by hand.

use crate::common::{close, labels, names};
use statscraft_engine::chart::{ChartKind, Grouping, Orientation, Statistic};
use statscraft_engine::plot::{At, AxisEnd, Plot, PlotPath, ReferenceLine};
use statscraft_engine::{Chart, Engine};
use statscraft_syntax::parse;

/// team (9 = unknown, user-missing), shift, pieces made, hours and the hall.
const DATA: &str = "DATA LIST LIST /team (F1) shift (A1) output (F4.0) hours (F4.1) hall (F1).
BEGIN DATA
1 a 10 1 1
1 a 14 2 1
1 b 20 3 2
1 b 22 4 2
2 a 6 1 1
2 a 8 2 2
2 b 30 3 1
2 b 26 4 2
2 b 25 2 1
9 a 40 5 1
END DATA.
VALUE LABELS team 1 'North' 2 'South' 9 'Unknown'.
MISSING VALUES team (9).
";

fn engine(source: &str) -> (Engine, Result<(), String>) {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in &commands {
        if let Err(e) = engine.execute(&command.command) {
            return (engine, Err(e.to_string()));
        }
    }
    (engine, Ok(()))
}

fn run(source: &str) -> Vec<Chart> {
    let (mut engine, result) = engine(&format!("{DATA}{source}"));
    result.unwrap_or_else(|e| panic!("{e}"));
    engine.take_charts()
}

fn one(source: &str) -> Chart {
    let mut charts = run(source);
    assert_eq!(charts.len(), 1, "{charts:?}");
    charts.remove(0)
}

fn error(source: &str) -> String {
    engine(&format!("{DATA}{source}")).1.expect_err("an error")
}

#[test]
fn full_interval_keeps_the_line_and_explains_the_missing_band() {
    let chart = one("IGR /X1=VAR(hours) /Y=VAR(output) /SCA /FIT MET=REG LIN INT(100).");
    assert!(matches!(chart.plot, Some(Plot::Points { lines, .. }) if lines.len() == 1));
    assert!(chart.footnote.unwrap().contains("no finite band"));
}

#[test]
fn labelled_target_on_stacked_bars() {
    let chart = one(
        "IGRAPH /X1=VAR(team) /Y=VAR(output) /COLOR=VAR(shift) STACK /BAR(SUM) /REF output 90 LAB=ON.",
    );
    assert_eq!(chart.grouping, Some(Grouping::Stacked));
    assert_eq!(chart.data_table().columns.last().unwrap(), "90");
}

#[test]
fn clustered_bar_of_means_with_color() {
    let chart = one(
        "IGRAPH /VIEWNAME='Bar Chart' /X1=VAR(team) TYPE=CATEGORICAL /Y=VAR(output) TYPE=SCALE \
         /COLOR=VAR(shift) TYPE=CATEGORICAL /COORDINATE=VERTICAL /X1LENGTH=3.0 /YLENGTH=3.0 \
         /CHARTLOOK='NONE' /CATORDER VAR(team) (ASCENDING VALUES OMITEMPTY) \
         /BAR(MEAN) KEY=ON SHAPE=RECTANGLE BASELINE=AUTO.",
    );
    assert_eq!(
        (chart.kind, chart.grouping, chart.orientation),
        (
            ChartKind::Bar,
            Some(Grouping::Clustered),
            Some(Orientation::Vertical)
        )
    );
    // the unknown team is user-missing and left out
    assert_eq!(labels(&chart), ["North", "South"]);
    assert_eq!(names(&chart), ["a", "b"]);
    // North a: 10, 14; South a: 6, 8; North b: 20, 22; South b: 30, 26, 25
    close(&chart.series[0].values, &[12.0, 7.0]);
    close(&chart.series[1].values, &[21.0, 27.0]);
    assert_eq!(chart.series[0].statistic, Statistic::Mean);
    assert_eq!(chart.outline.as_deref(), Some("Bar Chart"));
    assert_eq!(chart.title, "Mean of output by team by shift");
}

#[test]
fn appearance_keywords_are_named_in_one_warning() {
    let (engine, result) = engine(&format!(
        "{DATA}IGRAPH /X1=VAR(team) /Y=$count /X1LENGTH=3 /CHARTLOOK='NONE' /EFFECT=THREE \
         /BAR KEY=ON LABEL INSIDE N BASELINE=AUTO."
    ));
    result.unwrap();
    let warnings: Vec<&String> = engine
        .warnings()
        .iter()
        .filter(|w| w.starts_with("IGRAPH"))
        .collect();
    assert_eq!(
        warnings,
        [
            "IGRAPH: X1LENGTH, CHARTLOOK, EFFECT=THREE, LABEL, BASELINE only change the look of \
             the chart and are ignored"
        ]
    );
}

#[test]
fn stacked_counts_horizontal_and_titles() {
    let chart = one(
        "IGRAPH /X1=VAR(team) TYPE=CATEGORICAL TITLE='Team' /Y=$count TITLE='Workers' \
         /COLOR=VAR(shift) TYPE=CATEGORICAL TITLE='Shift' STACK /COORDINATE=HORIZONTAL \
         /TITLE='Workers\\nper team' /CAPTION='Made up.' /BAR.",
    );
    assert_eq!(chart.grouping, Some(Grouping::Stacked));
    assert_eq!(chart.orientation, Some(Orientation::Horizontal));
    close(&chart.series[0].values, &[2.0, 2.0]);
    close(&chart.series[1].values, &[2.0, 3.0]);
    assert_eq!(chart.series[0].statistic, Statistic::Count);
    assert_eq!(chart.title, "Workers per team");
    assert_eq!(chart.footnote.as_deref(), Some("Made up."));
    assert_eq!(chart.category_axis.title, "Team");
    assert_eq!(chart.value_axis.title, "Workers");
    assert_eq!(chart.legend.as_deref(), Some("Shift"));
    // NORMALIZE stacks to 100%
    let chart = one("IGRAPH /X1=VAR(team) /Y=$count /COLOR=VAR(shift) STACK /NORMALIZE /BAR.");
    assert_eq!(chart.grouping, Some(Grouping::Percent));
}

#[test]
fn pies_of_counts_and_sums() {
    let chart = one(
        "IGRAPH /SUMMARYVAR=$count /COLOR=VAR(team) TYPE=CATEGORICAL /PIE START 0 CW SLICE=INSIDE LABEL PCT N.",
    );
    assert_eq!(chart.kind, ChartKind::Pie);
    assert_eq!(labels(&chart), ["North", "South"]);
    close(&chart.series[0].values, &[4.0, 5.0]);
    // REPORT keeps the user-missing team as a slice
    let chart = one("IGRAPH /SUMMARYVAR=$count /COLOR=VAR(team) /MISSING=REPORT /PIE.");
    assert_eq!(labels(&chart), ["North", "South", "Unknown"]);
    close(&chart.series[0].values, &[4.0, 5.0, 1.0]);
    // INCLUDE makes it valid
    let chart = one("IGRAPH /SUMMARYVAR=$count /COLOR=VAR(team) /MISSING=INCLUDE /PIE.");
    close(&chart.series[0].values, &[4.0, 5.0, 1.0]);
    // sums of output: 66 and 95; with $PCT the shares of the 9 workers
    let chart = one("IGRAPH /SUMMARYVAR=VAR(output) /COLOR=VAR(team) /PIE (SUM).");
    close(&chart.series[0].values, &[66.0, 95.0]);
    let chart = one("IGRAPH /SUMMARYVAR=$pct /COLOR=VAR(team) /PIE.");
    close(&chart.series[0].values, &[400.0 / 9.0, 500.0 / 9.0]);
    // a pie per shift
    let charts = run("IGRAPH /SUMMARYVAR=$count /COLOR=VAR(team) /X1=VAR(shift) /PIE.");
    assert_eq!(charts.len(), 2);
    close(&charts[0].series[0].values, &[2.0, 2.0]);
    close(&charts[1].series[0].values, &[2.0, 3.0]);
    assert!(error("IGRAPH /SUMMARYVAR=VAR(output) /COLOR=VAR(team) /PIE.").contains("PIE (SUM)"));
}

#[test]
fn line_and_area_with_two_series() {
    let chart = one(
        "IGRAPH /X1=VAR(team) /Y=VAR(output) /COLOR=VAR(shift) /LINE(MEAN) STYLE=DOTLINE \
         DROPLINE=OFF INTERPOLATE=STRAIGHT BREAK=MISSING.",
    );
    assert_eq!(chart.kind, ChartKind::Line);
    assert_eq!(names(&chart), ["a", "b"]);
    close(&chart.series[0].values, &[12.0, 7.0]);
    close(&chart.series[1].values, &[21.0, 27.0]);
    // maxima by team: 22 and 30, the areas stacked
    let chart = one("IGRAPH /X1=VAR(team) /Y=VAR(output) /COLOR=VAR(shift) /AREA(MAXIMUM).");
    assert_eq!(
        (chart.kind, chart.grouping),
        (ChartKind::Area, Some(Grouping::Stacked))
    );
    close(&chart.series[0].values, &[14.0, 8.0]);
    close(&chart.series[1].values, &[22.0, 30.0]);
}

#[test]
fn summary_functions_of_igraph() {
    let values = |function: &str| {
        let chart = one(&format!(
            "IGRAPH /X1=VAR(team) /Y=VAR(output) /BAR({function})."
        ));
        chart.series[0].values.clone()
    };
    // North 10 14 20 22, South 6 8 30 26 25
    close(&values("FIRST"), &[10.0, 6.0]);
    close(&values("LAST"), &[22.0, 25.0]);
    close(&values("SUMAV"), &[66.0, 95.0]);
    close(
        &values("SUMSQ"),
        &[
            100.0 + 196.0 + 400.0 + 484.0,
            36.0 + 64.0 + 900.0 + 676.0 + 625.0,
        ],
    );
    close(&values("NGE(20)"), &[2.0, 3.0]);
    close(&values("NLE(10)"), &[1.0, 2.0]);
    close(&values("NEQ(26)"), &[0.0, 1.0]);
    close(&values("PGE(25)"), &[0.0, 60.0]);
    // squared deviations 91 and 496 over n - 1
    close(
        &values("SEMEAN"),
        &[
            (91.0f64 / 3.0).sqrt() / 2.0,
            (124.0f64).sqrt() / 5f64.sqrt(),
        ],
    );
    close(&values("PTILE(50)"), &[17.0, 25.0]);
}

#[test]
fn box_plot_with_outliers_and_extremes() {
    let source = "DATA LIST LIST /g (F1) v (F3.0).
BEGIN DATA
1 1
1 2
1 3
1 4
1 5
1 6
1 7
1 8
1 20
1 60
2 10
2 14
2 20
2 22
END DATA.
";
    let box_of = |extra: &str| {
        let (mut engine, result) = engine(&format!(
            "{source}IGRAPH /X1=VAR(g) TYPE=CATEGORICAL /Y=VAR(v) TYPE=SCALE /BOX {extra}."
        ));
        result.unwrap();
        let mut charts = engine.take_charts();
        assert_eq!(charts.len(), 1);
        let chart = charts.remove(0);
        assert_eq!(chart.kind, ChartKind::Boxplot);
        let Some(Plot::Boxes { boxes }) = chart.plot else {
            panic!()
        };
        boxes
    };
    let boxes = box_of("OUTLIERS=ON EXTREME=ON MEDIAN=ON WHISKER=T CAPWIDTH (45)");
    // group 1: hinges at depths 3, 5.5 and 8 give 3, 5.5 and 8; a box length is 5, so 20 lies
    // between 1.5 and 3 lengths above (outlier) and 60 further (extreme)
    let b = &boxes[0];
    assert_eq!(b.label, "1");
    assert_eq!(
        [
            b.lower_whisker,
            b.lower_hinge,
            b.median,
            b.upper_hinge,
            b.upper_whisker
        ],
        [1.0, 3.0, 5.5, 8.0, 8.0]
    );
    assert_eq!(b.n, 10.0);
    assert_eq!(
        (b.outliers[0].value, b.outliers[0].case.as_str()),
        (20.0, "9")
    );
    assert_eq!(
        (b.extremes[0].value, b.extremes[0].case.as_str()),
        (60.0, "10")
    );
    // group 2: hinges at depths 1.5, 2.5 and 3.5
    let b = &boxes[1];
    assert_eq!(
        [
            b.lower_whisker,
            b.lower_hinge,
            b.median,
            b.upper_hinge,
            b.upper_whisker
        ],
        [10.0, 12.0, 17.0, 21.0, 22.0]
    );
    let boxes = box_of("OUTLIERS=OFF EXTREME=OFF");
    assert!(boxes[0].outliers.is_empty() && boxes[0].extremes.is_empty());
    assert_eq!(boxes[0].upper_whisker, 8.0);
}

#[test]
fn clustered_boxes_follow_catorder() {
    let chart = one("IGRAPH /X1=VAR(team) /Y=VAR(output) /COLOR=VAR(shift) \
         /CATORDER VAR(team) (DESCENDING VALUES) /BOX.");
    let Some(Plot::Boxes { boxes }) = &chart.plot else {
        panic!()
    };
    let cells: Vec<(&str, Option<&str>, f64)> = boxes
        .iter()
        .map(|b| (b.label.as_str(), b.group.as_deref(), b.median))
        .collect();
    assert_eq!(
        cells,
        [
            ("South", Some("a"), 7.0),
            ("South", Some("b"), 26.0),
            ("North", Some("a"), 12.0),
            ("North", Some("b"), 21.0)
        ]
    );
    assert_eq!(chart.legend.as_deref(), Some("shift"));
}

#[test]
fn error_bars_alone_and_on_bars() {
    let chart = one(
        "IGRAPH /X1=VAR(team) /Y=VAR(output) /ERRORBAR SD(2.0) CAPWIDTH (45) CAPSTYLE=T SYMBOL=ON.",
    );
    assert_eq!(chart.kind, ChartKind::ErrorBar);
    // North: mean 16.5, squares 91 over 3; South: mean 19, squares 496 over 4
    close(&chart.series[0].values, &[16.5, 19.0]);
    let bars = chart.error_bars.as_ref().unwrap();
    assert_eq!(bars.label, "2 SD");
    close(
        &bars.margins[0],
        &[2.0 * (91.0f64 / 3.0).sqrt(), 2.0 * 124f64.sqrt()],
    );
    // a 95% interval: t with 3 and 4 degrees of freedom times the standard error
    let chart = one("IGRAPH /X1=VAR(team) /Y=VAR(output) /ERRORBAR CI(95).");
    let margins = &chart.error_bars.as_ref().unwrap().margins[0];
    let want = [
        3.182446305284263 * (91.0f64 / 3.0).sqrt() / 2.0,
        2.7764451051977987 * 124f64.sqrt() / 5f64.sqrt(),
    ];
    assert!((margins[0] - want[0]).abs() < 1e-6 && (margins[1] - want[1]).abs() < 1e-6);
    // on a bar chart of means: one standard error
    let chart = one("IGRAPH /X1=VAR(team) /Y=VAR(output) /BAR(MEAN) /ERRORBAR SE(1).");
    assert_eq!(chart.kind, ChartKind::Bar);
    close(
        &chart.error_bars.as_ref().unwrap().margins[0],
        &[(91.0f64 / 3.0).sqrt() / 2.0, 124f64.sqrt() / 5f64.sqrt()],
    );
}

#[test]
fn histograms_of_counts_percentages_and_running_totals() {
    let source = "DATA LIST LIST /v (F2.0).
BEGIN DATA
1
2
2
3
7
8
END DATA.
";
    let histogram = |command: &str| {
        let (mut engine, result) = engine(&format!("{source}{command}"));
        result.unwrap();
        engine.take_charts().remove(0)
    };
    // 6 values: four bins by Sturges, width 1.75 moved to 2, from 0
    let chart = histogram(
        "IGRAPH /X1=VAR(v) TYPE=SCALE /Y=$count /HISTOGRAM SHAPE=HISTOGRAM CUM=OFF X1INTERVAL AUTO X1START=0 CURVE=ON.",
    );
    assert_eq!(chart.kind, ChartKind::Histogram);
    close(&chart.series[0].values, &[1.0, 3.0, 0.0, 1.0, 1.0]);
    assert!(chart.normal.is_some());
    let chart = histogram("IGRAPH /X1=VAR(v) /Y=$pct /HISTOGRAM.");
    let sixth = 100.0 / 6.0;
    close(&chart.series[0].values, &[sixth, 50.0, 0.0, sixth, sixth]);
    assert_eq!(chart.value_axis.title, "Percent");
    let chart = histogram("IGRAPH /X1=VAR(v) /Y=$pct /HISTOGRAM CUM.");
    close(
        &chart.series[0].values,
        &[sixth, 4.0 * sixth, 4.0 * sixth, 5.0 * sixth, 100.0],
    );
    assert_eq!(chart.value_axis.title, "Cumulative Percent");
    // bin settings change the counts, so their warning does not call them a matter of looks
    let (engine, result) = engine(&format!(
        "{source}IGRAPH /X1=VAR(v) /Y=$count /HISTOGRAM X1INTERVAL NUM=3 X1START=50."
    ));
    result.unwrap();
    let warnings: Vec<&String> = engine
        .warnings()
        .iter()
        .filter(|w| w.starts_with("IGRAPH"))
        .collect();
    assert_eq!(
        warnings,
        [
            "IGRAPH: X1INTERVAL, X1START are ignored: the histogram's bins are chosen as for FREQUENCIES"
        ]
    );
}

#[test]
fn scatter_with_fit_lines() {
    let source = "DATA LIST LIST /x (F2.0) y (F2.0) g (A1).
BEGIN DATA
1 3 p
2 5 p
3 4 q
4 8 q
END DATA.
";
    let scatter = |command: &str| {
        let (mut engine, result) = engine(&format!("{source}{command}"));
        result.unwrap();
        engine.take_charts().remove(0)
    };
    let lines = |chart: &Chart| match &chart.plot {
        Some(Plot::Points { lines, .. }) => lines.clone(),
        _ => panic!(),
    };
    let line = |intercept, slope, anchor| ReferenceLine {
        intercept,
        slope,
        anchor,
        anchor_correction: None,
    };
    // x mean 2.5, y mean 5; Sxx = 5, Sxy = 7: slope 1.4, intercept 1.5
    let chart = scatter(
        "IGRAPH /X1=VAR(x) TYPE=SCALE /Y=VAR(y) TYPE=SCALE /COORDINATE=VERTICAL /SCATTER COINCIDENT=NONE \
         /FITLINE METHOD=REGRESSION LINEAR LINE=TOTAL SPIKE=OFF.",
    );
    assert_eq!(chart.kind, ChartKind::Scatter);
    let got = lines(&chart);
    assert_eq!(got.len(), 1);
    assert!((got[0].slope - 1.4).abs() < 1e-12 && (got[0].intercept - 1.5).abs() < 1e-12);
    assert_eq!(chart.footnote.as_deref(), Some("Fit line: y = 1.5 + 1.4 x"));
    // a line per group: p through (1, 3) and (2, 5), q through (3, 4) and (4, 8)
    let chart = scatter(
        "IGRAPH /X1=VAR(x) /Y=VAR(y) /COLOR=VAR(g) /SCATTER /FITLINE METHOD=REGRESSION LINEAR LINE=MEFFECT.",
    );
    assert_eq!(
        lines(&chart),
        [
            line(1.0, 2.0, Some([1.5, 4.0])),
            line(-8.0, 4.0, Some([3.5, 6.0]))
        ]
    );
    // through the origin: 57 / 30; the mean of y: 5
    let chart = scatter("IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=ORIGIN LINEAR.");
    assert_eq!(lines(&chart), [line(0.0, 1.9, None)]);
    let chart = scatter("IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=MEAN.");
    assert_eq!(lines(&chart), [line(5.0, 0.0, None)]);
}

#[test]
fn panels_give_a_chart_per_hall() {
    let charts = run("IGRAPH /X1=VAR(shift) /Y=$count /PANEL VAR(hall) /BAR.");
    assert_eq!(charts.len(), 2);
    // hall 1: a a a b b a; hall 2: b b a b
    assert!(
        charts[0].title.ends_with("(hall = 1)"),
        "{}",
        charts[0].title
    );
    close(&charts[0].series[0].values, &[4.0, 2.0]);
    close(&charts[1].series[0].values, &[1.0, 3.0]);
}

#[test]
fn category_orders() {
    let order = |spec: &str| {
        let chart = one(&format!(
            "IGRAPH /X1=VAR(team) /Y=$count /COLOR=VAR(shift) /CATORDER VAR(team) ({spec}) /CATORDER VAR(shift) (DESCENDING) /BAR."
        ));
        let series: Vec<String> = chart.series.iter().map(|s| s.name.clone()).collect();
        (
            labels(&chart).join(" "),
            series.join(" "),
            chart.series[0].values.clone(),
        )
    };
    // counts: North 4, South 5; series b first
    assert_eq!(
        order("DESCENDING VALUES"),
        ("South North".into(), "b a".into(), vec![3.0, 2.0])
    );
    assert_eq!(
        order("ASCENDING COUNT"),
        ("North South".into(), "b a".into(), vec![2.0, 3.0])
    );
    assert_eq!(order("DESCENDING COUNT").0, "South North");
    assert_eq!(order("DESCENDING LABEL").0, "South North");
    assert_eq!(order("OCCURRENCE").0, "North South");
}

#[test]
fn cases_drawn_one_by_one() {
    let chart = one("IGRAPH /X1=$case /Y=VAR(output) /CASELABEL=VAR(shift) /BAR.");
    assert_eq!(chart.categories.len(), 10);
    assert_eq!(chart.categories[2].label, "b");
    assert_eq!(chart.series[0].values[2], 20.0);
}

#[test]
fn what_cannot_be_drawn_is_an_error() {
    // spikes go on a scatterplot of two axes; reference lines also on bars, lines and areas,
    // at a variable on an axis
    assert!(
        error("IGRAPH /X1=VAR(team) /Y=VAR(output) /BAR /SPIKE CENTROID.")
            .contains("this chart has none")
    );
    assert!(
        error("IGRAPH /COLOR=VAR(shift) /PIE /REFLINE output 20.")
            .contains("bar, line or area chart")
    );
    assert!(
        error("IGRAPH /X1=VAR(hours) /Y=VAR(output) /SCATTER /REFLINE hall 1.")
            .contains("neither X1 nor Y")
    );
    assert!(
        error("IGRAPH /X1=VAR(hours) /Y=VAR(output) /X2=VAR(hall) /SCATTER /SPIKE ORIGIN.")
            .contains("three axes")
    );
    assert!(
        error("IGRAPH /X1=VAR(hours) /Y=VAR(output) /SCATTER /SPIKE X2.").contains("three axes")
    );
    assert!(error("IGRAPH /X1=VAR(team) /Y=VAR(output) /BAR /PIE.").contains("mix of elements"));
    assert!(error("IGRAPH /X1=VAR(team) /Y=VAR(output) /X2=VAR(hall) /BAR.").contains("X2"));
    assert!(error("IGRAPH /X1=VAR(team) /Y=$count /BAR (MEAN).").contains("no summary function"));
    assert!(error("IGRAPH /X1=VAR(output) /Y=VAR(hours) /HISTOGRAM.").contains("$COUNT"));
    // no element: a warning and no chart
    let (mut engine, result) = engine(&format!("{DATA}IGRAPH /X1=VAR(team) /Y=VAR(output)."));
    result.unwrap();
    assert!(engine.take_charts().is_empty());
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("nothing is drawn"))
    );
}

/// x 1 to 4 with y 3, 5, 4, 8, in groups p (the first two) and q.
const FOUR: &str = "DATA LIST LIST /x (F2.0) y (F2.0) g (A1).
BEGIN DATA
1 3 p
2 5 p
3 4 q
4 8 q
END DATA.
";

/// The chart's paths and footnote.
fn paths_of(command: &str) -> (Vec<PlotPath>, String) {
    let (mut engine, result) = engine(&format!("{FOUR}{command}"));
    result.unwrap_or_else(|e| panic!("{e}"));
    let chart = engine.take_charts().remove(0);
    match chart.plot {
        Some(Plot::Points { paths, .. }) => (paths, chart.footnote.unwrap_or_default()),
        other => panic!("{other:?}"),
    }
}

fn xy(path: &PlotPath) -> Vec<[f64; 2]> {
    let value = |a: At| a.value().expect("a value, not an end of an axis");
    path.points
        .iter()
        .map(|[x, y]| [value(*x), value(*y)])
        .collect()
}

#[test]
fn bands_around_a_straight_fit() {
    // y = 1.5 + 1.4 x leaves residuals 0.1, 0.7, -1.7 and 0.9: 4.2 on 2 df, so s2 = 2.1. At
    // x = 1 the mean has 1/4 + (1 - 2.5)^2 / 5 = 0.7 times s2, a case 1.7 times; t(0.975, 2)
    // = 4.302652729911275
    let t = 4.302652729911275_f64;
    let (paths, note) = paths_of(
        "IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR \
         INTERVAL(95)=MEAN INDIVIDUAL.",
    );
    assert_eq!(paths.len(), 4);
    assert!(paths.iter().all(|p| p.thin && p.points.len() == 51));
    let at_one: Vec<f64> = paths.iter().map(|p| xy(p)[0][1]).collect();
    let (mean, case) = (t * (2.1f64 * 0.7).sqrt(), t * (2.1f64 * 1.7).sqrt());
    for (got, want) in at_one
        .iter()
        .zip([2.9 - mean, 2.9 + mean, 2.9 - case, 2.9 + case])
    {
        assert!((got - want).abs() < 1e-9, "{got} {want}");
    }
    // the band of the mean is narrowest at the mean of x, 2.5, where the fit is 5
    let upper = xy(&paths[1]);
    let middle = upper.iter().find(|p| (p[0] - 2.5).abs() < 1e-12).unwrap();
    assert!((middle[1] - 5.0 - t * (2.1f64 / 4.0).sqrt()).abs() < 1e-9);
    assert_eq!(
        note,
        "Fit line: y = 1.5 + 1.4 x, 95% bands for the mean and single cases"
    );
    // the mean of y, 5: squared deviations 4, 0, 1 and 9 on 3 df, s2 = 14 / 3; t(0.95, 3)
    let (paths, note) =
        paths_of("IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=MEAN INTERVAL(90).");
    assert_eq!(paths.len(), 2);
    let half = 2.3533634348018264 * (14.0f64 / 3.0 / 4.0).sqrt();
    assert!(
        xy(&paths[0])
            .iter()
            .all(|p| (p[1] - (5.0 - half)).abs() < 1e-9)
    );
    assert!(note.ends_with(", 90% bands for the mean"), "{note}");
    // two points per group leave no degrees of freedom for a regression line
    let (paths, note) = paths_of(
        "IGRAPH /X1=VAR(x) /Y=VAR(y) /COLOR=VAR(g) /SCATTER \
         /FITLINE METHOD=REGRESSION LINEAR LINE=MEFFECT INTERVAL.",
    );
    assert!(paths.is_empty());
    assert_eq!(
        note.matches("too few points for bands").count(),
        2,
        "{note}"
    );
}

#[test]
fn spikes_join_the_points_to_their_fit() {
    let (paths, _) = paths_of(
        "IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR SPIKE=ON.",
    );
    let got: Vec<Vec<[f64; 2]>> = paths.iter().map(xy).collect();
    let fit = |x: f64| 1.5 + 1.4 * x;
    assert_eq!(got.len(), 4);
    for (spike, (x, y)) in got
        .iter()
        .zip([(1.0, 3.0), (2.0, 5.0), (3.0, 4.0), (4.0, 8.0)])
    {
        assert_eq!(spike[0], [x, y]);
        assert_eq!(spike[1][0], x);
        assert!((spike[1][1] - fit(x)).abs() < 1e-12);
    }
}

fn check_bandwidth(note: &str, prefix: &str, iqr: f64, n: f64) {
    let h: f64 = note
        .split_once(&format!("{prefix}bandwidth "))
        .unwrap_or_else(|| panic!("{note}"))
        .1
        .split_whitespace()
        .next()
        .unwrap()
        .trim_end_matches([',', ';', '.'])
        .parse()
        .unwrap();
    let expected = 1.06 * iqr / 1.34 * n.powf(-0.2);
    assert!((h / expected - 1.0).abs() < 1e-14, "{note} {expected}");
}

#[test]
fn the_bandwidth_label_preserves_the_computed_spread() {
    for mode in ["FAST", "CONSTRAINED"] {
        for span in [4e-6, 1.51e-6, 0.0111, 3.0, 1e100] {
            let chart = one(&format!(
                "DATA LIST FREE /x y.\nBEGIN DATA\n0 2\n{span:e} 5\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR BANDWIDTH={mode}."
            ));
            check_bandwidth(&chart.footnote.unwrap(), "normal kernel, ", span / 2.0, 2.0);
        }
    }
}

#[test]
fn a_local_linear_regression_follows_the_points() {
    // on points that lie on a line every local fit is that line: y = 2x + 1. x 1 to 5 has an
    // SD of 1.58 and quartiles 2 and 4 (IQR / 1.34 = 1.49), so h = 1.06 * 1.49 * 5^-0.2
    let (mut engine, result) = engine(
        "DATA LIST LIST /x y.\nBEGIN DATA\n1 3\n2 5\n3 7\n4 9\n5 11\nEND DATA.\n\
         IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR.",
    );
    result.unwrap();
    let chart = engine.take_charts().remove(0);
    let Some(Plot::Points { paths, lines, .. }) = &chart.plot else {
        panic!()
    };
    assert!(lines.is_empty());
    assert_eq!(paths.len(), 1);
    let curve = xy(&paths[0]);
    assert_eq!(curve.len(), 101);
    assert_eq!((curve[0][0], curve[100][0]), (1.0, 5.0));
    assert!(
        curve
            .iter()
            .all(|[x, y]| (y - (2.0 * x + 1.0)).abs() < 1e-9)
    );
    check_bandwidth(
        chart.footnote.as_deref().unwrap(),
        "Fit line: local linear regression, normal kernel, ",
        2.0,
        5.0,
    );
    // a narrow Epanechnikov kernel (h = 0.1 * 0.89925) reaches one point at a time: the curve
    // breaks into a flat piece at each point's y
    let (paths, _) = paths_of(
        "IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR EPANECHNIKOV X1MULTIPLIER=0.1.",
    );
    assert_eq!(paths.len(), 4);
    for (piece, (x, y)) in paths
        .iter()
        .zip([(1.0, 3.0), (2.0, 5.0), (3.0, 4.0), (4.0, 8.0)])
    {
        let piece = xy(piece);
        assert!(piece.len() > 1);
        assert!(
            piece
                .iter()
                .all(|p| (p[0] - x).abs() < 0.21 && (p[1] - y).abs() < 1e-12)
        );
    }
    // FAST gives each group the bandwidth of its own x, CONSTRAINED that of all points
    let (_, note) = paths_of(
        "IGRAPH /X1=VAR(x) /Y=VAR(y) /COLOR=VAR(g) /SCATTER /FITLINE METHOD=LLR LINE=MEFFECT.",
    );
    check_bandwidth(
        &note,
        "p: local linear regression, normal kernel, ",
        0.5,
        2.0,
    );
    let (_, note) = paths_of(
        "IGRAPH /X1=VAR(x) /Y=VAR(y) /COLOR=VAR(g) /SCATTER \
         /FITLINE METHOD=LLR UNIFORM BANDWIDTH=CONSTRAINED LINE=MEFFECT.",
    );
    check_bandwidth(
        &note,
        "q: local linear regression, uniform kernel, ",
        1.5,
        4.0,
    );
}

#[test]
fn a_local_linear_regression_weighs_the_points_near_each_x() {
    // all four points, h = 0.89925; the curve at grid steps 0, 25, 50, 75 and 100 (x = 1, 1.75,
    // 2.5, 3.25, 4), checked against a weighted least squares fit with the kernel weights
    let at = [0, 25, 50, 75, 100];
    for (kernel, expected) in [
        (
            "NORMAL",
            [
                3.14323325920212,
                4.08396241697413,
                4.72502334292577,
                5.75045234536219,
                7.73488300218703,
            ],
        ),
        (
            "EPANECHNIKOV",
            [
                3.03006052711683,
                3.9602695402454,
                4.82099708493064,
                5.89955076625767,
                7.94989912147195,
            ],
        ),
    ] {
        let (paths, _) = paths_of(&format!(
            "IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR({kernel})."
        ));
        let curve = xy(&paths[0]);
        for (i, y) in at.into_iter().zip(expected) {
            assert!(
                (curve[i][1] - y).abs() < 1e-9,
                "{kernel} at {i}: {:?}",
                curve[i]
            );
        }
    }
    // the uniform kernel reaches 1.56 to each side: two points at the ends, all four between
    let (paths, _) = paths_of("IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR(UNIFORM).");
    let curve = xy(&paths[0]);
    for (i, y) in [(0, 3.0), (50, 5.0), (100, 8.0)] {
        assert!((curve[i][1] - y).abs() < 1e-9, "{:?}", curve[i]);
    }
}

#[test]
fn a_constrained_bandwidth_is_shared_by_the_panels() {
    // a panel per group: FAST gives p its own bandwidth, CONSTRAINED that of all four points
    let notes = |bandwidth: &str| -> Vec<String> {
        let (mut engine, result) = engine(&format!(
            "{FOUR}IGRAPH /X1=VAR(x) /Y=VAR(y) /PANEL VAR(g) /SCATTER \
             /FITLINE METHOD=LLR BANDWIDTH={bandwidth}."
        ));
        result.unwrap();
        (engine.take_charts().into_iter())
            .map(|c| c.footnote.unwrap_or_default())
            .collect()
    };
    let fast = notes("FAST");
    assert_eq!(fast.len(), 2);
    for note in fast {
        check_bandwidth(&note, "normal kernel, ", 0.5, 2.0);
    }
    let constrained = notes("CONSTRAINED");
    assert_eq!(constrained.len(), 2);
    for note in constrained {
        check_bandwidth(&note, "normal kernel, ", 1.5, 4.0);
    }
    // a group of one point gets no line, and the footnote says so
    let chart = one(
        "DATA LIST LIST /x y (2F2.0) g (A1).\nBEGIN DATA\n1 3 p\n2 5 p\n3 4 q\nEND DATA.\n\
         IGRAPH /X1=VAR(x) /Y=VAR(y) /COLOR=VAR(g) /SCATTER /FITLINE METHOD=REGRESSION LINEAR LINE=MEFFECT.",
    );
    let note = chart.footnote.unwrap_or_default();
    assert!(note.contains("p: y = 1 + 2 x"), "{note}");
    assert!(
        note.contains("q: too few points or x values for a fit"),
        "{note}"
    );
}

#[test]
fn reference_lines_and_spikes() {
    let (low, high) = (At::End(AxisEnd::Low), At::End(AxisEnd::High));
    let v = At::Value;
    let (paths, _) = paths_of(
        "VALUE LABELS y 6 'goal'.\n\
         IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /REFLINE y 6 LABEL=ON SPIKE=ON.",
    );
    // across at y = 6 with its label, four spikes up or down to it, then upright at x = 2.5
    assert_eq!(paths.len(), 5);
    assert_eq!(paths[0].points, [[low, v(6.0)], [high, v(6.0)]]);
    assert_eq!(paths[0].label.as_deref(), Some("goal"));
    assert!(!paths[0].thin);
    assert_eq!(paths[2].points, [[v(2.0), v(5.0)], [v(2.0), v(6.0)]]);
    assert!(paths[2].thin);
    let (paths, _) =
        paths_of("IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /REFLINE y 6 /REFLINE VAR(x) 2.5 LABEL=ON.");
    assert_eq!(paths.len(), 1);
    assert_eq!(paths[0].points, [[v(2.5), low], [v(2.5), high]]);
    assert_eq!(paths[0].label.as_deref(), Some("2.5"));
    // the centroid of p is (1.5, 4), of q (3.5, 6)
    let (paths, _) =
        paths_of("IGRAPH /X1=VAR(x) /Y=VAR(y) /COLOR=VAR(g) /SCATTER /SPIKE CENTROID.");
    let ends: Vec<[At; 2]> = paths.iter().map(|p| p.points[1]).collect();
    assert_eq!(
        ends,
        [
            [v(1.5), v(4.0)],
            [v(1.5), v(4.0)],
            [v(3.5), v(6.0)],
            [v(3.5), v(6.0)]
        ]
    );
    for (to, end) in [
        ("X1", [v(1.0), low]),
        ("FLOOR", [v(1.0), low]),
        ("Y", [low, v(3.0)]),
        ("CORNER", [low, low]),
        ("ORIGIN", [v(0.0), v(0.0)]),
    ] {
        let (paths, _) = paths_of(&format!(
            "IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /SPIKE {to}."
        ));
        assert_eq!(paths.len(), 4, "{to}");
        assert_eq!(paths[0].points, [[v(1.0), v(3.0)], end], "{to}");
    }
}

#[test]
fn a_reference_line_across_bars_lines_and_areas() {
    use statscraft_engine::chart::ValueLine;
    // the mean output of North is 16.5, of South 19.0; the line at 18 lies between them
    for element in ["BAR", "LINE", "AREA"] {
        let chart = one(&format!(
            "IGRAPH /X1=VAR(team) TYPE=CATEGORICAL /Y=VAR(output) /{element} (MEAN) \
             /REFLINE output 18 LABEL=ON."
        ));
        assert_eq!(
            chart.value_lines,
            [ValueLine {
                value: 18.0,
                label: Some("18".into())
            }],
            "{element}"
        );
        // the data table carries the line as a column of its value
        let table = chart.data_table();
        assert_eq!(table.columns.last().map(String::as_str), Some("18"));
        assert!(
            table
                .rows
                .iter()
                .all(|r| r.last() == Some(&statscraft_engine::Cell::Number(18.0)))
        );
    }
    // without LABEL the line has no text; COORDINATE=HORIZONTAL keeps it on the value axis
    let chart = one(
        "IGRAPH /X1=VAR(team) /Y=VAR(output) /COORDINATE=HORIZONTAL /BAR (MEAN) /REFLINE VAR(output) 18.",
    );
    assert_eq!(
        chart.value_lines,
        [ValueLine {
            value: 18.0,
            label: None
        }]
    );
    for (source, says) in [
        ("/BAR (MEAN) /REFLINE team 1", "names the Y variable"),
        (
            "/Y=VAR(output) TYPE=CATEGORICAL /BAR(MODE) /REFLINE output 8",
            "categorical position",
        ),
        ("/BAR (MEAN) /REFLINE output 18 SPIKE=ON", "has none"),
        (
            "/COLOR=VAR(shift) /BAR (MEAN) /NORMALIZE /REFLINE output 18",
            "NORMALIZE",
        ),
    ] {
        let message = error(&format!("IGRAPH /X1=VAR(team) /Y=VAR(output) {source}."));
        assert!(message.contains(says), "{source}: {message}");
    }
}

#[test]
fn irregular_shifted_x_keeps_local_fits_and_straight_bands() {
    // Weighted least squares and t intervals computed on the offsets 1, 2, 5, 9.
    for offset in [0_i64, 1_000_000_000_000] {
        let data = format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n{} 7\n{} 1\n{} 8\n{} 11\nEND DATA.\n",
            offset + 1,
            offset + 2,
            offset + 5,
            offset + 9
        );
        let curves = |spec: &str| {
            let chart = one(&format!(
                "{data}IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE {spec}."
            ));
            let Some(Plot::Points { paths, .. }) = chart.plot else {
                panic!()
            };
            paths
        };
        for (kernel, expected) in [
            (
                "NORMAL",
                [4.427819022060064, 7.337670833226932, 11.04812819003496],
            ),
            ("EPANECHNIKOV", [4.270818073510856, 7.279305470165489, 11.0]),
            ("UNIFORM", [4.115384615384616, 7.393548387096774, 11.0]),
        ] {
            let curve = xy(&curves(&format!("METHOD=LLR {kernel}"))[0]);
            for (i, y) in [0, 50, 100].into_iter().zip(expected) {
                assert!((curve[i][1] - y).abs() < 1e-10, "{kernel} {:?}", curve[i]);
            }
        }
        let bands = curves("METHOD=REGRESSION LINEAR INTERVAL=MEAN INDIVIDUAL SPIKE=ON");
        assert!((xy(&bands[0])[1][1] - 3.961290322580645).abs() < 1e-10);
        for (path, y) in bands[4..].iter().zip([
            -0.30712425459165,
            15.0942210287852,
            -9.44345383025534,
            24.23055060444889,
        ]) {
            assert!((xy(path)[25][1] - y).abs() < 1e-8);
        }
    }
}

#[test]
fn shared_bandwidth_is_local_to_the_split_and_uses_each_drawn_case_once() {
    let (mut e, result) = engine(
        "DATA LIST FREE /batch panel x y w.\nBEGIN DATA\n\
    1 1 1 3 1\n1 1 2 5 9\n1 2 3 4 2\n1 2 4 8 1\n1 2 90 2 0\n\
    2 1 10 3 1\n2 1 20 5 1\n2 2 30 4 1\n2 2 40 8 1\nEND DATA.\n\
    WEIGHT BY w.\nSPLIT FILE BY batch.\n\
    IGR /PAN panel /X1=VAR(x) /Y=VAR(y) /SCA /FIT MET=LLR BAN=CON /FIT MET=MEA.",
    );
    result.unwrap();
    let charts = e.take_charts();
    assert_eq!(charts.len(), 4);
    for (i, c) in charts.iter().enumerate() {
        let note = c.footnote.as_deref().unwrap();
        check_bandwidth(note, "normal kernel, ", if i < 2 { 1.5 } else { 15.0 }, 4.0);
        let Some(Plot::Points { lines, paths, .. }) = &c.plot else {
            panic!()
        };
        assert_eq!(paths[0].points.len(), 101);
        assert_eq!(lines[0].intercept, if i % 2 == 0 { 4.0 } else { 6.0 });
    }
}

#[test]
fn constant_x_and_disconnected_smoothers_explain_missing_curves() {
    let chart = one(
        "DATA LIST FREE /x y.\nBEGIN DATA\n7 2\n7 5\n7 9\nEND DATA.\n\
    IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR /FITLINE METHOD=REGRESSION LINEAR.",
    );
    assert_eq!(chart.footnote.unwrap().matches("too few points").count(), 2);
    let (paths, note) = paths_of(
        "IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR UNIFORM X1MULTIPLIER=0.00001.",
    );
    assert!(
        paths.is_empty() && note.contains("no connected fit"),
        "{note}"
    );
    let (paths, _) = paths_of(
        "IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR NORMAL X1MULTIPLIER=0.00001.",
    );
    assert_eq!(xy(&paths[0])[50], [2.5, 4.5]);
}

#[test]
fn ignored_mark_options_are_named() {
    let (e, result) = engine(&format!(
        "{FOUR}IGR /X1=VAR(x) /Y=VAR(y) /SCA /REF y 9 COL=OFF STY=ON /SPI CEN=MEF /FIT MET=LLR X2M=2."
    ));
    result.unwrap();
    for keyword in [
        "REFLINE COLOR",
        "REFLINE STYLE",
        "CENTROID=MEFFECT",
        "X2MULTIPLIER",
    ] {
        assert!(
            e.warnings().iter().any(|w| w.contains(keyword)),
            "{keyword}"
        );
    }
}

#[test]
fn compact_support_gaps_between_grid_samples_split_the_curve() {
    for (kernel, multiplier) in [("UNIFORM", "0.318"), ("EPANECHNIKOV", "0.2463")] {
        let (paths, _) = paths_of(&format!(
            "IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR {kernel} X1MULTIPLIER={multiplier}."
        ));
        // Both radii lie between .495 and .496. Only the gap at 2.5 hits a grid point.
        assert_eq!(paths.len(), 4, "{kernel}");
        assert_eq!(paths.iter().map(|p| p.points.len()).sum::<usize>(), 100);
        for (i, path) in paths.iter().enumerate() {
            assert!(
                xy(path)
                    .iter()
                    .all(|[x, _]| (x - (i + 1) as f64).abs() < 0.496)
            );
        }
    }
}

#[test]
fn translated_straight_fit_keeps_its_endpoints() {
    use statscraft_engine::picture::{Paper, Shape, scene};
    for (middle, last, slope) in [(3, 5, 1.0), (4, 7, 1.5)] {
        let (mut engine, result) = engine(&format!(
            "DATA LIST FREE /x y.
BEGIN DATA
10000000000000000 1
10000000000000002 {middle}
10000000000000004 {last}
END DATA.
IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR."
        ));
        result.unwrap();
        let chart = engine.take_charts().remove(0);
        let json = serde_json::to_string(&chart).unwrap();
        let restored: Chart = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, chart);
        let spec = restored.vega_lite();
        let ends = &spec["layer"][1]["data"]["values"];
        assert_eq!(ends[0]["y"], 1.0);
        assert_eq!(ends[1]["y"], f64::from(last));
        let picture = scene(&restored, 640.0, Paper::Light).unwrap();
        let dots: Vec<_> = picture
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle { center, .. } => Some(*center),
                _ => None,
            })
            .collect();
        assert!(picture.shapes.iter().any(
            |s| matches!(s, Shape::Line {points,width:1.5,..} if points == &[dots[0],dots[2]])
        ));
        assert_eq!(
            chart.footnote.unwrap(),
            format!("Fit line: y = {middle} + {slope} (x - 10000000000000002)")
        );
    }
}

fn scaled_fit(x: f64, y: f64, fit: &str) -> Chart {
    one(&format!(
        "{FOUR}COMPUTE x=x*{x:e}.\nCOMPUTE y=y*{y:e}.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD={fit}."
    ))
}

#[test]
fn straight_fits_keep_predictions_and_bands_in_extreme_units() {
    for x in [1e-200, 1.0, 1e200] {
        for y in [1e-200, 1.0, 1e200] {
            for (method, slope, first, upper) in [
                ("REGRESSION LINEAR", 1.4, 2.9, 8.11668919467569),
                ("ORIGIN LINEAR", 1.9, 1.9, 2.70089809013437),
                ("MEAN", 0.0, 5.0, 8.43743488185831),
            ] {
                let chart = scaled_fit(x, y, &format!("{method} SPIKE=ON INTERVAL=MEAN"));
                let Some(Plot::Points { lines, paths, .. }) = &chart.plot else {
                    panic!()
                };
                let note = chart.footnote.as_ref().unwrap();
                assert!(!note.contains("inf") && !note.contains("NaN"), "{note}");
                let expected = slope * y / x;
                if slope != 0.0 && (!expected.is_finite() || expected == 0.0) {
                    assert!(lines.is_empty());
                    let line = xy(paths.iter().find(|p| !p.thin).unwrap());
                    assert!(
                        (line[0][1] / y - first).abs() < 1e-12
                            && (line[1][1] / y - first - 3.0 * slope).abs() < 1e-12
                    );
                    assert!(note.contains("x") && note.contains("y"));
                } else {
                    assert_eq!(lines.len(), 1, "{method} {x:e} {y:e} {note}");
                    if slope != 0.0 {
                        assert!((lines[0].slope / expected - 1.0).abs() < 1e-12);
                        assert!(!note.contains("+ 0 x"), "{note}");
                    }
                }
                let thin: Vec<_> = paths.iter().filter(|p| p.thin).collect();
                assert_eq!(thin.len(), 6);
                for (i, p) in thin[..4].iter().enumerate() {
                    assert!(
                        (xy(p)[1][1] / y - first - i as f64 * slope).abs() < 1e-12,
                        "{note}"
                    );
                }
                assert!((xy(thin[5])[0][1] / y - upper).abs() < 1e-9, "{note}");
                let json = serde_json::to_string(&chart).unwrap();
                assert_eq!(serde_json::from_str::<Chart>(&json).unwrap(), chart);
            }
        }
    }
}

#[test]
fn local_fits_keep_their_shape_in_extreme_units() {
    for x in [1e-200, 1e200] {
        for y in [1e-200, 1.0, 1e200] {
            for (kernel, expected) in [
                ("NORMAL", 3.143233259202124),
                ("EPANECHNIKOV", 3.030060527116828),
                ("UNIFORM", 3.0),
            ] {
                let chart = scaled_fit(x, y, &format!("LLR {kernel} SPIKE=ON"));
                let Some(Plot::Points { paths, .. }) = &chart.plot else {
                    panic!()
                };
                assert_eq!(paths.len(), 5);
                assert_eq!(paths[0].points.len(), 101);
                for got in [xy(&paths[0])[0][1], xy(&paths[1])[1][1]] {
                    assert!(
                        (got / y - expected).abs() < 1e-12,
                        "{kernel} {x:e} {y:e} {got:e}"
                    );
                }
                let json = serde_json::to_string(&chart).unwrap();
                assert_eq!(serde_json::from_str::<Chart>(&json).unwrap(), chart);
            }
        }
    }
}

#[test]
fn cancellation_keeps_the_mean_centroid_and_center_of_a_fit() {
    for values in [
        "10000000000000000 -10000000000000000 2 2",
        "2 10000000000000000 2 -10000000000000000",
        "-10000000000000000 2 2 10000000000000000",
    ] {
        let rows = values
            .split_whitespace()
            .map(|y| format!("0 {y}\n"))
            .collect::<String>();
        let chart = |command: &str| {
            one(&format!(
                "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}-1 1\n1 1\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /{command}."
            ))
        };
        for method in ["MEAN", "REGRESSION LINEAR"] {
            let Some(Plot::Points { lines, .. }) = chart(&format!("FITLINE METHOD={method}")).plot
            else {
                panic!()
            };
            assert_eq!(lines[0].intercept, 1.0);
        }
        let Some(Plot::Points { paths, .. }) = chart("SPIKE CENTROID").plot else {
            panic!()
        };
        assert_eq!(xy(&paths[0])[1], [0.0, 1.0]);
        let Some(Plot::Points { paths, .. }) =
            chart("FITLINE METHOD=LLR UNIFORM X1MULTIPLIER=0.1 SPIKE=ON").plot
        else {
            panic!()
        };
        assert_eq!(xy(paths.iter().find(|p| p.thin).unwrap())[1][1], 1.0);
    }
}

#[test]
fn repeated_grid_locations_do_not_make_a_connected_curve() {
    let chart = one("DATA LIST FREE /x y.
BEGIN DATA
10000000000000000 1
10000000000000002 4
10000000000000000 7
10000000000000002 10
END DATA.
IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR UNIFORM X1MULTIPLIER=0.01.");
    let Some(Plot::Points { paths, .. }) = chart.plot else {
        panic!()
    };
    assert!(paths.is_empty());
    assert!(chart.footnote.unwrap().contains("no connected fit"));
}

#[test]
fn opposing_responses_preserve_the_slope() {
    for fit in ["REGRESSION LINEAR", "LLR UNIFORM X1MULTIPLIER=10"] {
        let chart = one(&format!(
            "DATA LIST FREE /x y.
BEGIN DATA
-1 10000000000000000
1 2
-1 -10000000000000000
1 2
END DATA.
IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD={fit} SPIKE=ON."
        ));
        let Some(Plot::Points { paths, .. }) = chart.plot else {
            panic!()
        };
        let spikes: Vec<_> = paths
            .iter()
            .filter(|p| p.thin)
            .map(|p| xy(p)[1][1])
            .collect();
        assert_eq!(spikes, [0.0, 2.0, 0.0, 2.0]);
    }
}

#[test]
fn an_overflowing_intercept_keeps_finite_endpoints_and_reports_missing_marks() {
    let fit = |rows| {
        one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR SPIKE=ON INTERVAL=MEAN."
        ))
    };
    let chart = fit("10000000000000000 0\n10000000000000002 2e300\n10000000000000004 4e300");
    let Some(Plot::Points { lines, paths, .. }) = &chart.plot else {
        panic!()
    };
    assert!(lines.is_empty());
    assert_eq!(xy(&paths[0]), [[1e16, 0.0], [1e16 + 4.0, 4e300]]);
    assert_eq!(paths.len(), 6);
    let chart = fit("1 -1.7e308\n2 1.7e308\n3 1.7e308");
    let Some(Plot::Points { lines, paths, .. }) = &chart.plot else {
        panic!()
    };
    assert!(lines.is_empty());
    assert_eq!(paths.len(), 3);
    assert!(!paths[0].thin && paths[1..].iter().all(|p| p.thin));
    let segment = xy(&paths[0]);
    assert_eq!(segment[0][0], 1.0);
    assert!((segment[1][0] - 8.0 / 3.0).abs() < 1e-12);
    assert_eq!(segment[1][1], 1.7e308);
    let note = chart.footnote.as_ref().unwrap();
    for missing in ["predictions", "spikes", "band values"] {
        assert!(note.contains(missing), "{note}");
    }
    let json = serde_json::to_string(&chart).unwrap();
    assert_eq!(serde_json::from_str::<Chart>(&json).unwrap(), chart);
}

#[test]
fn extreme_units_leave_room_to_draw_a_fitted_line() {
    use statscraft_engine::picture::{Paper, Shape, scene};
    for (x, y) in [(1e200, 1e-200), (1e-200, 1e200)] {
        let chart = scaled_fit(x, y, "REGRESSION LINEAR");
        let picture = scene(&chart, 640.0, Paper::Light).unwrap();
        let mut dots = Vec::new();
        let mut ends = Vec::new();
        for shape in picture.shapes {
            match shape {
                Shape::Circle { center, .. } => dots.push(center),
                Shape::Line {
                    width: 1.5, points, ..
                } => ends = points,
                _ => {}
            }
        }
        assert_eq!(dots.len(), 4);
        assert_eq!(ends.len(), 2);
        assert!(dots.windows(2).all(|p| p[0][0] < p[1][0]), "{dots:?}");
        for [x, y] in dots.into_iter().chain(ends) {
            assert!(x > 0.0 && x < picture.width && y > 0.0 && y < picture.height);
        }
    }
}

#[test]
fn distant_extremes_do_not_change_local_quartile_spacings() {
    for (xs, spread) in [
        ("0 1 2 3 1e20", 2.0),
        ("3 2 1 0 -1e20", 2.0),
        ("1e20 0 1 2 3 -1e20", 2.5),
        (
            "10000000000000000 10000000000000002 10000000000000004 10000000000000006 10000000000000008 1e100",
            5.0,
        ),
    ] {
        let rows: String = xs.split_whitespace().map(|x| format!("{x} 1\n")).collect();
        let n = xs.split_whitespace().count() as f64;
        for kind in ["FAST", "CONSTRAINED"] {
            let chart = one(&format!(
                "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}END DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR UNIFORM BANDWIDTH={kind} SPIKE=ON."
            ));
            let note = chart.footnote.unwrap();
            check_bandwidth(&note, "uniform kernel, ", spread, n);
        }
    }
}

#[test]
fn translated_responses_preserve_both_rendered_endpoints() {
    use statscraft_engine::picture::{Paper, Shape, scene};
    for (x, span, rise) in [
        (0, 2, 2),
        (0, 4, 6),
        (10_000_000_000_000_000_i64, 4, 6),
        (10_000_000_000_000_000, 4, -6),
    ] {
        let y = 10_000_000_000_000_000_i64;
        let a = format!("{x} {y}");
        let b = format!("{} {}", x + span, y + rise);
        for rows in [format!("{a}\n{b}"), format!("{b}\n{a}")] {
            let chart = one(&format!(
                "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR SPIKE=ON."
            ));
            let json = serde_json::to_string(&chart).unwrap();
            let restored: Chart = serde_json::from_str(&json).unwrap();
            assert_eq!(restored, chart);
            let Some(Plot::Points { paths, .. }) = &chart.plot else {
                panic!()
            };
            for spike in paths.iter().filter(|p| p.thin) {
                let v = xy(spike);
                assert_eq!(v[0], v[1]);
            }
            let spec = restored.vega_lite();
            let ends = &spec["layer"][1]["data"]["values"];
            assert_eq!(ends[0]["y"], y as f64, "{rows}");
            assert_eq!(ends[1]["y"], (y + rise) as f64, "{rows}");
            let scene = scene(&restored, 640.0, Paper::Light).unwrap();
            let mut dots: Vec<_> = scene
                .shapes
                .iter()
                .filter_map(|s| match s {
                    Shape::Circle { center, .. } => Some(*center),
                    _ => None,
                })
                .collect();
            dots.sort_by(|a, b| a[0].total_cmp(&b[0]));
            assert!(
                scene
                    .shapes
                    .iter()
                    .any(|s| matches!(s,Shape::Line{points,width:1.5,..} if *points==dots)),
                "{rows} {dots:?}"
            );
            let note = chart.footnote.unwrap();
            assert!(
                note.contains(&format!("+ {} ", rise as f64 / span as f64)),
                "{note}"
            );
        }
    }
}

#[test]
fn wide_kernel_distances_keep_linear_predictions_at_every_grid_point() {
    for method in [
        "NORMAL",
        "UNIFORM X1MULTIPLIER=2",
        "EPANECHNIKOV X1MULTIPLIER=2",
    ] {
        let chart = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n-1e308 -1\n1e308 1\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR {method} SPIKE=ON."
        ));
        let Some(Plot::Points { paths, .. }) = &chart.plot else {
            panic!()
        };
        assert_eq!(paths.len(), 3);
        assert_eq!(paths[0].points.len(), 101);
        for [x, y] in paths.iter().flat_map(xy) {
            assert!((y - x / 1e308).abs() < 1e-12, "{method} {x} {y}");
        }
        let json = serde_json::to_string(&chart).unwrap();
        assert_eq!(serde_json::from_str::<Chart>(&json).unwrap(), chart);
    }
}

#[test]
fn the_picture_keeps_the_whole_wide_smoother() {
    use statscraft_engine::picture::{Paper, Shape, scene};
    let chart = one(
        "DATA LIST FREE /x y.\nBEGIN DATA\n-1e308 -1\n1e308 1\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR.",
    );
    let picture = scene(&chart, 640.0, Paper::Light).unwrap();
    assert!(picture.shapes.iter().any(|s|matches!(s,Shape::Line{points,width:1.5,..} if points.len()==101 && points.windows(2).all(|p|p[0][0]<p[1][0]))));
}

#[test]
fn noisy_translated_responses_keep_the_fractional_height_at_the_anchor() {
    use statscraft_engine::picture::{Paper, Shape, scene};
    for indices in [[0, 1, 2, 3], [3, 2, 1, 0]] {
        let rows: String = indices
            .iter()
            .map(|&x| {
                format!(
                    "{x} {}\n",
                    10_000_000_000_000_000_i64 + if x == 3 { 4 } else { 0 }
                )
            })
            .collect();
        let chart = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}END DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR SPIKE=ON."
        ));
        let json = serde_json::to_string(&chart).unwrap();
        let restored: Chart = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, chart);
        let spec = restored.vega_lite();
        let ends = &spec["layer"][1]["data"]["values"];
        assert_eq!(ends[0]["y"], 1e16);
        assert_eq!(ends[1]["y"], 1e16 + 2.0);
        let Some(Plot::Points { paths, .. }) = &chart.plot else {
            panic!()
        };
        for (i, p) in indices.iter().zip(paths) {
            assert_eq!(xy(p)[1][1], if *i < 2 { 1e16 } else { 1e16 + 2.0 });
        }
        assert_eq!(
            chart.footnote.as_deref(),
            Some("Fit line: y = 10000000000000000 + (1 + 1.2 (x - 1.5))")
        );
        let picture = scene(&restored, 640.0, Paper::Light).unwrap();
        let mut dots: Vec<_> = picture
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle { center, .. } => Some(*center),
                _ => None,
            })
            .collect();
        dots.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let line = picture
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Line {
                    width: 1.5, points, ..
                } => Some(points),
                _ => None,
            })
            .unwrap();
        // The fit crosses the bottom at x = 2/3.
        let fraction = (line[0][0] - dots[0][0]) / (dots[3][0] - dots[0][0]);
        assert!((fraction - 2.0 / 9.0).abs() < 1e-6);
        assert_eq!(line[0][1], dots[0][1]);
        assert!((line[1][1] - (dots[0][1] + dots[3][1]) / 2.0).abs() < 1e-4);
    }
}

#[test]
fn ordinary_fit_notes_do_not_expose_roundoff() {
    let chart = one("DATA LIST FREE /x y.
BEGIN DATA
0 1
1 5
2 7
3 7
4 2
END DATA.
IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR.");
    assert_eq!(chart.footnote.as_deref(), Some("Fit line: y = 3.6 + 0.4 x"));
}

#[test]
fn translated_limits_round_after_adding_the_half_width() {
    // At three sites the mean is 2/3 above the base and its upper limit is 3.53510182 above it.
    for sign in [1.0, -1.0] {
        for (fit, values, expected) in [
            ("MEAN", vec![0, 0, 2], [[-2.0, 4.0, -6.0, 6.0]; 3]),
            (
                "REGRESSION LINEAR",
                vec![0, 0, 0, 4],
                [
                    [-6.0, 4.0, -10.0, 8.0],
                    [-2.0, 4.0, -6.0, 8.0],
                    [-2.0, 8.0, -6.0, 12.0],
                ],
            ),
        ] {
            let rows: String = values
                .iter()
                .enumerate()
                .map(|(i, v)| format!("{i} {}\n", sign * (1e16 + f64::from(*v))))
                .collect();
            let chart = one(&format!(
                "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}END DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD={fit} INTERVAL=MEAN INDIVIDUAL."
            ));
            let Some(Plot::Points { paths, .. }) = chart.plot else {
                panic!()
            };
            assert_eq!(paths.len(), 4);
            for (i, want) in [0, 25, 50].into_iter().zip(expected) {
                for (j, offset) in want.into_iter().enumerate() {
                    let k = if sign > 0.0 { j } else { j ^ 1 };
                    assert_eq!(
                        xy(&paths[k])[i][1],
                        sign * (1e16 + offset),
                        "{fit} {sign} {i} {j}"
                    );
                }
            }
        }
    }
}

fn visible_fit(chart: &Chart) -> [[f64; 2]; 2] {
    let layer = &chart.vega_lite()["layer"][1];
    [0, 1].map(|i| {
        ["x", "y"].map(|axis| {
            if layer["mark"]["type"] == "rule" {
                layer["encoding"][format!("{axis}{}", ["", "2"][i])]["datum"]
                    .as_f64()
                    .unwrap()
            } else {
                layer["data"]["values"][i][axis].as_f64().unwrap()
            }
        })
    })
}

fn fitted_ends(chart: &Chart) -> [f64; 2] {
    visible_fit(chart).map(|p| p[1])
}

#[test]
fn finite_extreme_axes_keep_the_points_and_fit_inside_the_picture() {
    use statscraft_engine::picture::{Paper, Shape, chart_svg, scene};
    for (x, y) in [
        (1e308, 1.0),
        (1.7e308, 1.0),
        (1.0, 1.7e308),
        (1.7e308, 1.7e308),
    ] {
        for (fit, sign) in [
            ("MEAN", 1.0),
            ("REGRESSION LINEAR", 1.0),
            ("REGRESSION LINEAR", -1.0),
        ] {
            let rows: String = [1.0, 0.0, -1.0]
                .iter()
                .map(|v| format!("{:e} {:e}\n", v * x, v * sign * y))
                .collect();
            let chart = one(&format!(
                "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}END DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD={fit} SPIKE=ON."
            ));
            let svg = chart_svg(&chart, Paper::Light).unwrap();
            assert!(
                !svg.contains("NaN") && !svg.contains("inf"),
                "{fit} {x:e} {y:e}"
            );
            let scene = scene(&chart, 640.0, Paper::Light).unwrap();
            let mut dots = Vec::new();
            let mut ends = Vec::new();
            for shape in scene.shapes {
                match shape {
                    Shape::Circle { center, .. } => dots.push(center),
                    Shape::Line {
                        points, width: 1.5, ..
                    } => ends = points,
                    _ => {}
                }
            }
            assert_eq!(dots.len(), 3);
            assert_eq!(ends.len(), 2, "{fit} {x:e} {y:e}");
            for (end, i) in ends.iter().zip([2, 0]) {
                let j = if fit == "MEAN" { 1 } else { i };
                assert!(
                    (end[0] - dots[i][0]).abs() < 0.01 && (end[1] - dots[j][1]).abs() < 0.01,
                    "{fit} {x:e} {y:e} {dots:?} {ends:?}"
                );
            }
            let Some(Plot::Points { paths, .. }) = &chart.plot else {
                panic!()
            };
            let spikes: Vec<_> = paths
                .iter()
                .filter(|p| p.thin)
                .map(|p| xy(p)[1][1])
                .collect();
            assert_eq!(fitted_ends(&chart), [spikes[2], spikes[0]]);
        }
    }
}

#[test]
fn a_nonzero_anchor_can_be_more_than_one_float_range_from_an_endpoint() {
    use statscraft_engine::picture::{Paper, Shape, scene};
    for rows in [
        "-1.7e308 1\n1.7e308 -1\n1.7e308 -1",
        "1.7e308 -1\n1.7e308 -1\n-1.7e308 1",
    ] {
        let chart = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR SPIKE=ON."
        ));
        let Some(Plot::Points { paths, .. }) = &chart.plot else {
            panic!()
        };
        let mut fitted: Vec<_> = paths.iter().filter(|p| p.thin).map(|p| xy(p)[1]).collect();
        fitted.sort_by(|a, b| a[0].total_cmp(&b[0]));
        assert_eq!(fitted_ends(&chart), [fitted[0][1], fitted[2][1]]);
        let picture = scene(&chart, 640.0, Paper::Light).unwrap();
        let mut dots: Vec<_> = picture
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle { center, .. } => Some(*center),
                _ => None,
            })
            .collect();
        dots.sort_by(|a, b| a[0].total_cmp(&b[0]));
        dots.dedup();
        assert_eq!(dots.len(), 2);
        assert!(
            picture
                .shapes
                .iter()
                .any(|s| matches!(s,Shape::Line{points,width:1.5,..} if *points==dots))
        );
    }
}

#[test]
fn compact_curves_cover_clusters_missed_by_the_global_grid() {
    for kernel in ["UNIFORM", "EPANECHNIKOV"] {
        for (xs, multiplier, starts) in [
            (vec![0, 1, 2, 3, 10000], 1.0, vec![0]),
            (vec![-10000, 0, 1, 2, 3], 1.0, vec![0]),
            (vec![-10000, 0, 1, 2, 3, 20000], 1.0, vec![0]),
            (
                vec![22, 1, -10000, 0, 3, 21, 23, 1, 2, 20000, 20],
                0.1,
                vec![0, 20],
            ),
        ] {
            let rows: String = xs.iter().map(|x| format!("{x} {}\n", 3 * x + 2)).collect();
            let chart = one(&format!(
                "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}END DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR {kernel} X1MULTIPLIER={multiplier}."
            ));
            let Some(Plot::Points { paths, .. }) = chart.plot else {
                panic!()
            };
            assert_eq!(paths.len(), starts.len(), "{kernel} {xs:?}");
            for (p, start) in paths.iter().zip(starts) {
                let v = xy(p);
                assert_eq!(v.len(), 101);
                assert_eq!(v[0][0], f64::from(start));
                assert_eq!(v[100][0], f64::from(start + 3));
                assert!(v.windows(2).all(|p| p[0][0] < p[1][0]));
                assert!(v.iter().all(|[x, y]| (y - (3.0 * x + 2.0)).abs() < 1e-10));
            }
        }
    }
}

#[test]
fn a_subnormal_slope_must_reproduce_the_fitted_endpoints() {
    let high = 2f64.powi(1023);
    for method in ["ORIGIN LINEAR", "REGRESSION LINEAR"] {
        for sign in [1.0, -1.0] {
            for (x, y, exact) in [(1e308, 3e-16, false), (high, 2f64.powi(-51), true)] {
                let chart = one(&format!(
                    "DATA LIST FREE /x y.\nBEGIN DATA\n0 0\n{x:e} {:e}\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD={method} SPIKE=ON.",
                    sign * y
                ));
                let Some(Plot::Points { lines, paths, .. }) = &chart.plot else {
                    panic!()
                };
                let note = chart.footnote.as_ref().unwrap();
                if exact {
                    assert_eq!(lines.len(), 1, "{note}");
                    assert_eq!(lines[0].slope, sign * f64::from_bits(1));
                    assert_eq!(paths.len(), 2);
                } else {
                    assert!(lines.is_empty(), "{note}");
                    assert_eq!(paths.len(), 3);
                    assert!(!paths[0].thin);
                    assert_eq!(xy(&paths[0])[1], xy(paths.last().unwrap())[1]);
                    assert!(note.contains("precision"), "{note}");
                }
                assert_eq!(xy(paths.last().unwrap())[1][1], sign * y);
                assert_eq!(fitted_ends(&chart), [0.0, sign * y]);
            }
        }
    }
}

#[test]
fn subnormal_rise_on_neighboring_large_coordinates() {
    let x = 2f64.powi(1023);
    let next = x.next_up();
    for rise in [0.75, -0.75].map(|v| v * 2f64.powi(-103)) {
        let chart = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n{next:e} {rise:e}\n{x:e} 0\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR SPIKE=ON."
        ));
        assert_eq!(fitted_ends(&chart), [0.0, rise]);
    }
}

#[test]
fn scatter_corner_spikes_use_the_inherited_bounds() {
    use statscraft_engine::picture::{Paper, Shape, scene};
    let mut chart = one(
        "DATA LIST FREE /x y.\nBEGIN DATA\n20 40\n22 42\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /SPIKE CORNER.",
    );
    for (lo, hi) in [(0.0, 50.0), (3.25, 44.75)] {
        chart.category_axis.minimum = Some(lo);
        chart.category_axis.maximum = Some(hi);
        chart.value_axis.minimum = Some(lo);
        chart.value_axis.maximum = Some(hi);
        let picture = scene(&chart, 640.0, Paper::Light).unwrap();
        let dots: Vec<_> = picture
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Circle { center, .. } => Some(*center),
                _ => None,
            })
            .collect();
        let spike = picture
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Line { points, .. } if points[0] == dots[0] => Some(points),
                _ => None,
            })
            .unwrap();
        for (axis, value) in [20.0, 40.0].into_iter().enumerate() {
            let delta = dots[1][axis] - dots[0][axis];
            assert!(
                ((dots[0][axis] - spike[1][axis]) / delta - ((value - lo) / 2.0) as f32).abs()
                    < 1e-4
            );
        }
    }
}

fn narrow_normal(rows: &str, multiplier: &str) -> Vec<PlotPath> {
    let chart = one(&format!(
        "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}END DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR NORMAL X1MULTIPLIER={multiplier} SPIKE=ON."
    ));
    let Some(Plot::Points { paths, .. }) = chart.plot else {
        panic!()
    };
    assert_eq!(paths[0].points.len(), 101);
    paths
}

#[test]
fn narrow_normal_weights_preserve_a_line_and_site_means() {
    // At a quarter of the span the first multiplier gives a relative weight of exp(-743).
    for multiplier in ["0.053273413525523075", "0.01", "1e-150", "1e-310", "1e-323"] {
        for (rows, base, slope) in [
            ("0 0\n1 1\n", 0.0, 1.0),
            ("1 7\n0 0\n1 3\n0 2\n", 1.0, 4.0),
            ("0 0\n1 3\n3 9\n7 21\n", 0.0, 3.0),
        ] {
            let paths = narrow_normal(rows, multiplier);
            assert_eq!(paths.len(), 1 + rows.lines().count());
            for [x, y] in xy(&paths[0])
                .into_iter()
                .chain(paths[1..].iter().map(|p| xy(p)[1]))
            {
                assert!(
                    (y - (base + slope * x)).abs() < 1e-12,
                    "{multiplier} {x} {y}"
                );
            }
        }
    }
}

#[test]
fn narrow_normal_fits_follow_the_nearest_distinct_sites() {
    for shift in [0_i64, 10_000_000_000_000_000] {
        for order in [[0, 1, 2], [2, 1, 0]] {
            let rows: String = order
                .iter()
                .map(|&i| format!("{} {}\n", shift + 100 * i as i64, [1, 9, 5][i]))
                .collect();
            let paths = narrow_normal(&rows, "1e-150");
            for [x, y] in xy(&paths[0]) {
                let t = (x - shift as f64) / 100.0;
                let expected = if t <= 1.0 {
                    1.0 + 8.0 * t
                } else {
                    9.0 - 4.0 * (t - 1.0)
                };
                assert!((y - expected).abs() < 1e-12, "{x} {y}");
            }
            for (p, i) in paths[1..].iter().zip(order) {
                assert_eq!(xy(p)[1][1], [1.0, 9.0, 5.0][i]);
            }
        }
    }
}

#[test]
fn normal_weights_distinguish_close_sites_from_far_away() {
    for sign in [1., -1.] {
        let mut rows = [(0., 1), (1., 8), (2., 3), (3., 7), (1e20, 5)];
        for _ in 0..2 {
            let input: String = rows
                .iter()
                .map(|(x, y)| format!("{:e} {y}\n", sign * x))
                .collect();
            let paths = narrow_normal(&input, "1");
            // At distance 1e18, only the nearest two distinct sites contribute to the slope.
            let [x, y] = xy(&paths[0])[if sign > 0. { 1 } else { 99 }];
            assert!((y / (4. * x.abs() - 5.) - 1.).abs() < 1e-12, "{x} {y}");
            rows.reverse();
        }
    }
}

#[test]
fn origin_bands_at_zero_keep_only_individual_variation() {
    for (lo, hi) in [(-1., 2.), (-2., 1.), (-1., 1.), (-1e-20, 2.), (-2., 1e-20)] {
        let chart = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n{lo:e} 0\n0 3\n{hi:e} 0\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=ORIGIN LINEAR INTERVAL=MEAN INDIVIDUAL."
        ));
        let Some(Plot::Points { paths, .. }) = chart.plot else {
            panic!()
        };
        assert_eq!(paths.len(), 4);
        for (i, p) in paths.iter().enumerate() {
            let edge = xy(p);
            assert_eq!(edge.len(), 51);
            assert_eq!([edge[0][0], edge[50][0]], [lo, hi]);
            assert!(edge.windows(2).all(|pair| pair[0][0] < pair[1][0]));
            let y = edge.iter().find(|p| p[0] == 0.).expect("origin")[1];
            if i < 2 {
                assert_eq!(y, 0.);
            } else {
                let half = 3.0 * 0.95 / (1.0 - 0.95_f64.powi(2)).sqrt();
                assert!((y - if i == 2 { -half } else { half }).abs() < 1e-10);
            }
        }
    }
}

#[test]
fn origin_fit_and_intervals_span_a_constant_predictor() {
    for x in [2.0_f64, -2.0] {
        let span = [x - x.abs() / 2.0, x + x.abs() / 2.0];
        for bands in ["", " INTERVAL=MEAN INDIVIDUAL"] {
            let mut chart = one(&format!(
                "DATA LIST FREE /x y.\nBEGIN DATA\n{x} 1\n{x} 3\n{x} 5\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=ORIGIN LINEAR{bands}."
            ));
            let spec = chart.vega_lite();
            let line = &spec["layer"][1]["data"]["values"];
            for (i, t) in span.into_iter().enumerate() {
                assert_eq!(line[i]["x"], t);
                assert_eq!(line[i]["y"], 3.0 * t / x);
            }
            if !bands.is_empty() {
                chart.category_axis.minimum = Some(x - 0.5);
                chart.category_axis.maximum = Some(x + 0.5);
                let spec = chart.vega_lite();
                let line = &spec["layer"][1]["data"]["values"];
                assert_eq!(line[0]["x"], span[0]);
                assert_eq!(line[1]["x"], span[1]);
            }
            let Some(Plot::Points { paths, .. }) = chart.plot else {
                panic!()
            };
            assert_eq!(paths.len(), if bands.is_empty() { 0 } else { 4 });
            for (i, p) in paths.iter().enumerate() {
                let edge = xy(p);
                assert_eq!(edge.len(), 51);
                assert_eq!([edge[0][0], edge[50][0]], span);
                for [t, y] in edge {
                    let extra = if i < 2 { 0.0 } else { 1.0 };
                    let critical = 0.95 * (2.0 / (1.0 - 0.95_f64.powi(2))).sqrt();
                    let half = critical * 2.0 * (extra + (t / x).powi(2) / 3.0).sqrt();
                    assert!(
                        (y - 3.0 * t / x - if i % 2 == 0 { -half } else { half }).abs() < 1e-10
                    );
                }
            }
        }
    }
}

#[test]
fn constant_origin_groups_share_the_chart_extent() {
    let chart = one(
        "DATA LIST FREE /x y g.\nBEGIN DATA\n2 1 1\n2 3 1\n-4 4 2\n-4 6 2\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /COLOR=VAR(g) /SCATTER /FITLINE METHOD=ORIGIN LINEAR LINE=MEFFECT INTERVAL.",
    );
    let Some(Plot::Points { paths, .. }) = chart.plot else {
        panic!()
    };
    assert_eq!(paths.len(), 4);
    for p in paths {
        let edge = xy(&p);
        assert_eq!([edge[0][0], edge[50][0]], [-4.0, 2.0]);
    }
}

#[test]
fn scatter_limits_include_observations_and_reference_marks() {
    let mut chart = one(
        "DATA LIST FREE /x y.\nBEGIN DATA\n20 40\n22 42\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /REFLINE y 60 /SPIKE CORNER.",
    );
    let Some(Plot::Points { paths, .. }) = &mut chart.plot else {
        panic!()
    };
    paths.push(PlotPath {
        points: [AxisEnd::Low, AxisEnd::High]
            .map(|end| [At::Value(60.0), At::End(end)])
            .to_vec(),
        label: None,
        thin: false,
    });
    for (lo, hi) in [(21.0, 21.5), (19.25, 30.0), (21.0, 65.75), (19.25, 65.75)] {
        chart.category_axis.minimum = Some(lo);
        chart.category_axis.maximum = Some(hi);
        chart.value_axis.minimum = Some(lo + 20.0);
        chart.value_axis.maximum = Some(hi + 20.0);
        let spec = chart.vega_lite();
        for (axis, offset) in [("x", 0.0), ("y", 20.0)] {
            let scale = &spec["layer"][0]["encoding"][axis]["scale"];
            assert_eq!(
                scale["domainMin"].as_f64(),
                (lo <= 20.0).then_some(lo + offset)
            );
            assert_eq!(
                scale["domainMax"].as_f64(),
                (hi + offset >= 60.0).then_some(hi + offset)
            );
        }
    }
}

#[test]
fn bandwidth_multiplier_precedes_rounding_to_the_input_units() {
    for mode in ["FAST", "CONSTRAINED"] {
        for kernel in ["NORMAL", "UNIFORM", "EPANECHNIKOV"] {
            for (v, m, expected) in [
                ("5e-324", "1e100", 1.7011778875742618e-224),
                ("1e-320", "1e100", 3.443184044450306e-221),
                ("1e-100", "1e308", 3.4432223772160134e207),
                ("1e300", "1e-310", 3.4432223772160134e-11),
            ] {
                let chart = one(&format!(
                    "DATA LIST FREE /x y.\nBEGIN DATA\n0 0\n{v} 1\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR {kernel} BANDWIDTH={mode} X1MULTIPLIER={m}."
                ));
                let note = chart.footnote.unwrap();
                let h = note
                    .split("bandwidth ")
                    .nth(1)
                    .unwrap()
                    .split(',')
                    .next()
                    .unwrap()
                    .parse::<f64>()
                    .unwrap();
                assert!(
                    (h / expected - 1.0).abs() < 1e-12,
                    "{mode} {kernel} {v} {note}"
                );
                if v != "1e300" {
                    let Some(Plot::Points { paths, .. }) = chart.plot else {
                        panic!()
                    };
                    assert_eq!(paths.len(), 1);
                    let curve = xy(&paths[0]);
                    let span = v.parse::<f64>().unwrap();
                    assert_eq!([curve[0][0], curve.last().unwrap()[0]], [0.0, span]);
                    assert!(curve.iter().all(|[x, y]| (y - x / span).abs() < 1e-12));
                }
            }
        }
    }
}

#[test]
fn constant_origin_keeps_scaled_predictions_and_rejects_zero() {
    for x in [-1e200, 1e200] {
        let c = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n{x:e} 1e-200\n{x:e} 3e-200\n{x:e} 5e-200\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=ORIGIN LINEAR."
        ));
        let Some(Plot::Points { paths, .. }) = c.plot else {
            panic!()
        };
        let ends = xy(&paths[0]);
        assert!(ends[0][0] < ends[1][0]);
        for [a, b] in ends {
            assert!((b / 1e-200 - 3.0 * (a / x)).abs() < 1e-12);
        }
    }
    let chart = one(
        "DATA LIST FREE /x y.\nBEGIN DATA\n0 1\n0 3\n0 5\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=ORIGIN LINEAR INTERVAL.",
    );
    assert!(chart.footnote.unwrap().contains("too few points"));
}

#[test]
fn subnormal_standard_deviation_is_scaled_before_rounding() {
    let c = one(
        "DATA LIST FREE /x y.\nBEGIN DATA\n5e-324 1\n0 0\n0 0\n0 0\n0 0\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR NORMAL X1MULTIPLIER=1e100.",
    );
    let note = c.footnote.unwrap();
    let h = note
        .split("bandwidth ")
        .nth(1)
        .unwrap()
        .parse::<f64>()
        .unwrap();
    let expected = (f64::from_bits(1) * 1e100) * 1.06 * 5.0_f64.powf(-0.7);
    assert!((h / expected - 1.0).abs() < 1e-12);
}

#[test]
fn overflowing_fit_end_meets_the_response_boundary() {
    for step in [1.0, 0.5, -1.0, -0.5] {
        for sign in [1.0, -1.0] {
            let rows: String = [-1.0, 1.0, 1.0]
                .iter()
                .enumerate()
                .map(|(i, y)| {
                    let x = if step > 0.0 {
                        i as f64 * step
                    } else {
                        (i as f64 - 2.0) * step
                    };
                    format!("{x} {:e}\n", y * sign * 1.7e308)
                })
                .collect();
            let c = one(&format!(
                "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}END DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR SPIKE=ON."
            ));
            let ends = visible_fit(&c);
            let note = c.footnote.as_deref().unwrap();
            assert!(
                note.contains("outside the numeric range") && !note.contains("no visible line"),
                "{note}"
            );
            for (i, [x, y]) in ends.into_iter().enumerate() {
                let t = if step > 0.0 { x / step } else { 2.0 + x / step };
                let want = if (i == 0) == (step > 0.0) {
                    0.0
                } else {
                    5.0 / 3.0
                };
                assert!(
                    (t - want).abs() < 1e-12
                        && (sign * y / 1.7e308 - (want - 2.0 / 3.0)).abs() < 1e-12,
                    "{ends:?}"
                );
            }
            let json = serde_json::to_string(&c).unwrap();
            assert_eq!(serde_json::from_str::<Chart>(&json).unwrap(), c);
        }
    }
}

#[test]
fn both_overflowing_ends_keep_the_crossing() {
    for step in [1.0, 0.5] {
        let rows: String = [-2.0_f64, -1.0, 1.0, 2.0]
            .iter()
            .map(|x| format!("{} {:e}\n", x * step, x.signum() * 1.7e308))
            .collect();
        let c = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}END DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR."
        ));
        for ([x, y], sign) in visible_fit(&c).into_iter().zip([-1.0, 1.0]) {
            assert_eq!(y, sign * 1.7e308);
            assert!((x / step - sign * 5.0 / 3.0).abs() < 1e-12);
        }
    }
}

#[test]
fn imported_line_crossings_use_the_anchor_and_correction() {
    let mut c = one(
        "DATA LIST FREE /x y.\nBEGIN DATA\n-3 -1e308\n3 1e308\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER.",
    );
    let Some(Plot::Points { lines, .. }) = &mut c.plot else {
        panic!()
    };
    lines.push(ReferenceLine {
        intercept: 0.0,
        slope: -1e308,
        anchor: Some([0.5, -0.75e308]),
        anchor_correction: Some(0.25e308),
    });
    let restored = serde_json::from_str::<Chart>(&serde_json::to_string(&c).unwrap()).unwrap();
    for ([x, y], sign) in visible_fit(&restored).into_iter().zip([-1.0, 1.0]) {
        assert!((x - sign).abs() < 1e-12);
        assert_eq!(y, -sign * 1e308);
    }
}

#[test]
fn picture_keeps_the_exact_boundary_at_a_crossing() {
    use statscraft_engine::picture::{Paper, chart_svg};
    let mut c = one(&format!(
        "DATA LIST FREE /x y.\nBEGIN DATA\n-3 -{0:e}\n3 {0:e}\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER.",
        f64::MAX
    ));
    let Some(Plot::Points { lines, .. }) = &mut c.plot else {
        panic!()
    };
    lines.push(ReferenceLine {
        intercept: 0.0,
        slope: 1.7e308,
        anchor: Some([0.5, 0.5 * 1.7e308 - 0.1e308]),
        anchor_correction: Some(0.1e308),
    });
    let svg = chart_svg(&c, Paper::Light).unwrap();
    assert!(!svg.contains("inf") && !svg.contains("NaN"));
}

#[test]
fn crossing_remains_visible_when_the_observed_response_is_constant() {
    let mut chart = one(
        "DATA LIST FREE /x y.\nBEGIN DATA\n-3 1\n3 1\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER.",
    );
    let Some(Plot::Points { lines, .. }) = &mut chart.plot else {
        panic!()
    };
    lines.push(ReferenceLine {
        intercept: 0.0,
        slope: 1e308,
        anchor: None,
        anchor_correction: None,
    });
    let ends = visible_fit(&chart);
    assert_eq!(ends.map(|p| p[1]), [0.5, 1.5]);
    assert!(ends[0][0] < ends[1][0]);
}

#[test]
fn printed_regression_equations_preserve_the_observed_rise() {
    for (start, width) in [
        (1_000_000_000_000_i64, 128),
        (1_000_000_000_000, 3),
        (1_000_000_000, 1_000_001),
        (0, 3),
    ] {
        for sign in [1, -1] {
            let a = sign * start;
            let b = sign * (start + width);
            for rows in [format!("{a} 1\n{b} 2"), format!("{b} 2\n{a} 1")] {
                let c = one(&format!(
                    "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR."
                ));
                let note = c.footnote.unwrap();
                let numbers: Vec<_> = note
                    .split_whitespace()
                    .filter_map(|s| s.trim_end_matches(')').parse::<f64>().ok())
                    .collect();
                let (base, slope, anchor) = match numbers.as_slice() {
                    [base, slope] => (*base, *slope, 0.0),
                    [base, slope, anchor] => (*base, *slope, *anchor),
                    _ => panic!("{note}"),
                };
                for (x, y) in [(a, 1.0), (b, 2.0)] {
                    assert!(
                        (base + slope * (x as f64 - anchor) - y).abs() <= f64::EPSILON * y,
                        "{note}"
                    );
                }
            }
        }
    }
}

#[test]
fn printed_origin_and_mean_retain_small_nonzero_terms() {
    for (method, rows, expected) in [
        ("ORIGIN LINEAR", "128 1\n256 2", 1.0 / 128.0),
        ("ORIGIN LINEAR", "1000001 1\n2000002 2", 1.0 / 1000001.0),
        ("MEAN", "0 1.4e-6\n1 1.4e-6", 1.4e-6),
        ("REGRESSION LINEAR", "0 -1.4e-6\n1 -1.4e-6", -1.4e-6),
    ] {
        let c = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD={method}."
        ));
        let note = c.footnote.unwrap();
        let term = note
            .split_whitespace()
            .nth(if method == "ORIGIN LINEAR" { 6 } else { 4 })
            .unwrap()
            .parse::<f64>()
            .unwrap();
        assert!((term / expected - 1.0).abs() <= f64::EPSILON, "{note}");
    }
}

#[test]
fn centroids_and_means_keep_small_remainders_after_cancellation() {
    for values in [
        vec![1e300, -1e300, 1e-100],
        vec![-1e-100, 1e300, -1e300],
        vec![1e308, 1e-310, -1e308],
        vec![1e308, 1e308, 1e-100, -1e308, -1e308],
    ] {
        let expected = values
            .iter()
            .copied()
            .find(|v: &f64| v.abs() < 1.0)
            .unwrap()
            / values.len() as f64;
        let rows = values
            .iter()
            .map(|v| format!("{v:e} {v:e}\n"))
            .collect::<String>();
        let chart = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}END DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=MEAN SPIKE=ON /SPIKE CENTROID."
        ));
        let Some(Plot::Points { lines, paths, .. }) = chart.plot else {
            panic!()
        };
        assert_eq!(lines[0].intercept, expected);
        assert_eq!(paths.len(), 2 * values.len());
        assert!(paths.iter().all(|p| xy(p)[1][1] == expected));
        assert_eq!(
            paths.iter().filter(|p| xy(p)[1][0] == expected).count(),
            values.len()
        );
    }
}

#[test]
fn tiny_site_means_survive_large_residuals() {
    for method in [
        "REGRESSION LINEAR",
        "ORIGIN LINEAR",
        "LLR NORMAL",
        "LLR NORMAL X1MULTIPLIER=0.01",
        "LLR EPANECHNIKOV X1MULTIPLIER=10",
        "LLR UNIFORM X1MULTIPLIER=10",
        "LLR UNIFORM X1MULTIPLIER=0.01",
    ] {
        let chart = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n1 1e300\n2 -1e300\n1 3e-100\n2 6e-100\n2 1e300\n1 -1e300\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD={method} SPIKE=ON."
        ));
        let Some(Plot::Points { lines, paths, .. }) = chart.plot else {
            panic!()
        };
        if !method.starts_with("LLR") {
            assert_eq!(lines[0].slope, 1e-100);
            assert_eq!(lines[0].intercept, 0.0);
        }
        assert_eq!(paths.iter().filter(|p| p.thin).count(), 6);
        for path in paths {
            for [x, y] in xy(&path).into_iter().skip(usize::from(path.thin)) {
                let site = if method.starts_with("LLR UNIFORM X1MULTIPLIER=0.") {
                    x.round()
                } else {
                    x
                };
                assert!((y / 1e-100 - site).abs() < 1e-12, "{method} {x} {y}");
            }
        }
    }
}

#[test]
fn interval_labels_and_widths_preserve_the_upper_tail() {
    for level in [100_f64.next_down(), 99.9999999, 95.0, 50.0000001, 50.0] {
        let chart = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n0 1\n1 3\n2 5\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=MEAN INTERVAL({level})=MEAN INDIVIDUAL."
        ));
        let Some(Plot::Points { paths, .. }) = chart.plot else {
            panic!()
        };
        assert_eq!(paths.len(), 4);
        // Invert the two-sided probability for two degrees of freedom.
        let t = level * (2.0 / ((100.0 - level) * (100.0 + level))).sqrt();
        for (path, factor) in paths.iter().zip([-1.0, 1.0, -2.0, 2.0]) {
            let half = factor * t * (4.0_f64 / 3.0).sqrt();
            assert!(
                ((xy(path)[0][1] - 3.0) / half - 1.0).abs() < 1e-10,
                "{level}"
            );
        }
        assert!(chart.footnote.unwrap().contains(&format!("{level}% bands")));
    }
}

#[test]
fn the_equation_scale_follows_the_fit_when_residuals_are_much_larger() {
    for method in ["ORIGIN LINEAR", "REGRESSION LINEAR"] {
        let chart = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n1e300 1e300\n1e300 -1e300\n1e300 3e-100\n2e300 1e300\n2e300 -1e300\n2e300 6e-100\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD={method} SPIKE=ON INTERVAL=MEAN INDIVIDUAL."
        ));
        let Some(Plot::Points { lines, paths, .. }) = chart.plot else {
            panic!()
        };
        assert!(lines.is_empty());
        assert_eq!(xy(&paths[0]), [[1e300, 1e-100], [2e300, 2e-100]]);
        assert_eq!(paths.len(), 11);
        assert!(
            chart
                .footnote
                .unwrap()
                .contains("coefficients outside the numeric range")
        );
        for edge in &paths[7..] {
            assert!(
                xy(edge)
                    .iter()
                    .all(|p| p[1].is_finite() && p[1].abs() > 1e299)
            );
        }
    }
}

#[test]
fn the_scaled_equation_uses_the_same_anchor_as_its_height() {
    let chart = one("DATA LIST FREE /x y.
BEGIN DATA
1e300 1e300
1e300 -1e300
1e300 3e-100
1.0000000000000002e300 1e300
1.0000000000000002e300 -1e300
1.0000000000000002e300 6e-100
END DATA.
IGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR.");
    let note = chart.footnote.unwrap();
    let terms: Vec<f64> = note
        .split_whitespace()
        .filter_map(|s| s.trim_end_matches([')', ',']).parse().ok())
        .collect();
    let [ys, b, m, xs, a] = terms[..] else {
        panic!("{note}")
    };
    for (x, y) in [(1e300, 1e-100), (1e300_f64.next_up(), 2e-100)] {
        assert!(
            ((b + m * (x * xs - a)) / ys / y - 1.0).abs() < 1e-14,
            "{note}"
        );
    }
}

#[test]
fn wide_fit_residuals_keep_the_fraction_below_the_rounded_height() {
    for (method, xs, index, offsets) in [
        ("MEAN", vec![1.0, 1e20], 0, [-12., 14., -22., 24.]),
        (
            "REGRESSION LINEAR",
            vec![1.0, 1.0, 1e20],
            0,
            [-12., 14., -22., 24.],
        ),
        ("ORIGIN LINEAR", vec![1.0, 1.0, 0.0], 50, [-2., 4., -4., 6.]),
    ] {
        for sign in [1.0, -1.0] {
            let mut rows: Vec<_> = xs
                .iter()
                .zip([1e16, 1e16 + 2.0, if index == 0 { 1e16 } else { 1e-20 }])
                .map(|(x, y)| format!("{x:e} {:e}\n", sign * y))
                .collect();
            for _ in 0..2 {
                let chart = one(&format!(
                    "DATA LIST FREE /x y.\nBEGIN DATA\n{}END DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD={method} INTERVAL=MEAN INDIVIDUAL.",
                    rows.concat()
                ));
                let Some(Plot::Points { paths, .. }) = chart.plot else {
                    panic!()
                };
                assert_eq!(paths.len(), 4);
                for (i, p) in paths.iter().enumerate() {
                    let want = offsets[if sign > 0.0 { i } else { i ^ 1 }];
                    assert_eq!(sign * xy(p)[index][1] - 1e16, want, "{method} {rows:?}");
                }
                rows.reverse();
            }
        }
    }
}

#[test]
fn a_large_exactly_fitted_point_does_not_set_the_scale_of_the_errors() {
    for small in [1.0, 1e-200] {
        let chart = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n0 -{small:e}\n0 {small:e}\n1 1e300\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR INTERVAL=MEAN INDIVIDUAL."
        ));
        let Some(Plot::Points { paths, .. }) = chart.plot else {
            panic!()
        };
        assert_eq!(paths.len(), 4);
        // SSE is twice the squared small response. At zero the leverage is one half.
        for (p, factor) in paths.iter().zip([-1.0, 1.0, -3_f64.sqrt(), 3_f64.sqrt()]) {
            assert!((xy(p)[0][1] / small - 12.706204736174705 * factor).abs() < 1e-10);
        }
    }
}

#[test]
fn nearly_straight_fits_keep_the_same_predictions_with_and_without_bands() {
    let a = 1e16;
    for (method, rows, index, height, sse, leverage) in [
        ("ORIGIN LINEAR", vec![(1, a), (1, a + 2.)], 25, 1., 2., 0.5),
        (
            "ORIGIN LINEAR",
            vec![(1, a + 2.), (2, 2. * a)],
            0,
            0.4,
            3.2,
            0.2,
        ),
        (
            "REGRESSION LINEAR",
            vec![(1, a), (1, a + 2.), (2, 2. * a)],
            0,
            1.,
            2.,
            0.5,
        ),
        (
            "REGRESSION LINEAR",
            vec![(0, 0.), (1, a + 2.), (2, 2. * a)],
            0,
            2. / 3.,
            8. / 3.,
            5. / 6.,
        ),
    ] {
        for sign in [1.0, -1.0] {
            let mut data: Vec<_> = rows
                .iter()
                .map(|(x, y)| format!("{x} {:e}\n", sign * y))
                .collect();
            for _ in 0..2 {
                let fit = |bands: &str| {
                    one(&format!(
                        "DATA LIST FREE /x y.\nBEGIN DATA\n{}END DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD={method} SPIKE=ON{bands}.",
                        data.concat()
                    ))
                };
                let plain = fit("");
                let chart = fit(" INTERVAL=MEAN INDIVIDUAL");
                let Some(Plot::Points { lines, paths, .. }) = &chart.plot else {
                    panic!()
                };
                let Some(Plot::Points {
                    lines: before,
                    paths: spikes,
                    ..
                }) = &plain.plot
                else {
                    panic!()
                };
                assert_eq!(lines, before);
                if method == "REGRESSION LINEAR" && rows[0].0 == 1 {
                    assert!(plain.footnote.as_deref().unwrap().ends_with("(x - 1)"));
                }
                assert!(
                    chart
                        .footnote
                        .unwrap()
                        .starts_with(&plain.footnote.unwrap())
                );
                assert_eq!(&paths[..spikes.len()], spikes);
                assert_eq!(paths.len(), spikes.len() + 4);
                let base = if rows[0].0 == 0 { 0.0 } else { a };
                for (i, p) in paths[spikes.len()..].iter().enumerate() {
                    let half = 12.706204736174705 * f64::sqrt(sse * (leverage + (i / 2) as f64));
                    let expected =
                        sign * base + (sign * height + if i % 2 == 0 { -half } else { half });
                    assert!(
                        (xy(p)[index][1] - expected).abs() < 1e-10,
                        "{method} {data:?}"
                    );
                }
                data.reverse();
            }
        }
    }
}

#[test]
fn a_small_intercept_survives_the_rise_to_the_first_site() {
    for step in [1e16, 1.0] {
        let u = if step == 1.0 { f64::EPSILON } else { 2.0 };
        let chart = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n0 0\n1 {}\n2 {}\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=REGRESSION LINEAR SPIKE=ON.",
            step + u,
            2. * step
        ));
        let Some(Plot::Points { lines, paths, .. }) = &chart.plot else {
            panic!()
        };
        assert_eq!(lines[0].intercept, u / 3.);
        assert_eq!(xy(&paths[0])[1][1], u / 3.);
        assert_eq!(fitted_ends(&chart)[0], u / 3.);
    }
}

#[test]
fn origin_mean_limits_retain_small_leverage() {
    let t = 12.706204736174705;
    for (small, large, response, width) in [
        (1., 1e200, 1e200, 1.),
        (1e-200, 1e200, 1e200, 1e-200),
        (1e-280, 1e240, 1e270, 1e-250),
        (0., 1e200, 1e200, 0.),
    ] {
        for sign in [1., -1.] {
            let mut rows = [
                format!("{:e} {response:e}", sign * small),
                format!("{:e} 0", sign * large),
            ];
            for _ in 0..2 {
                let chart = one(&format!(
                    "DATA LIST FREE /x y.\nBEGIN DATA\n{}\n{}\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=ORIGIN LINEAR INTERVAL=MEAN INDIVIDUAL.",
                    rows[0], rows[1]
                ));
                let Some(Plot::Points { paths, .. }) = chart.plot else {
                    panic!()
                };
                let edges: Vec<_> = paths.iter().filter(|p| p.thin).collect();
                assert_eq!(edges.len(), 4);
                for (p, w) in edges.iter().zip([-width, width, -response, response]) {
                    let got = xy(p)[if sign > 0.0 { 0 } else { 50 }][1];
                    if w == 0.0 {
                        assert_eq!(got, 0.0);
                    } else {
                        assert!((got / w - t).abs() < 1e-11, "{rows:?} {got} {w}");
                    }
                }
                rows.reverse();
            }
        }
    }
}

#[test]
fn origin_groups_keep_finite_limits_at_distant_chart_ends() {
    for sign in [1., -1.] {
        for residual in [1e-200, 0.] {
            let chart = one(&format!(
                "DATA LIST FREE /x y g.\nBEGIN DATA\n{a:e} {residual:e} 1\n{a:e} -{residual:e} 1\n{b:e} 0 2\n{b:e} 0 2\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /COLOR=VAR(g) /SCATTER /FITLINE METHOD=ORIGIN LINEAR LINE=MEFFECT INTERVAL=MEAN INDIVIDUAL.",
                a = sign * 1e-200,
                b = sign * 1e200
            ));
            let Some(Plot::Points { paths, .. }) = chart.plot else {
                panic!()
            };
            assert_eq!(paths.len(), 8);
            assert!(!chart.footnote.unwrap().contains("outside"));
            for (i, p) in paths.iter().enumerate() {
                assert_eq!(p.points.len(), 51);
                let got = xy(p)[if sign > 0.0 { 50 } else { 0 }][1];
                if residual == 0.0 || i >= 4 {
                    assert_eq!(got, 0.0);
                } else {
                    let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                    assert!((got / 1e200 - side * 12.706204736174705).abs() < 1e-11);
                }
            }
        }
    }
}

#[test]
fn local_linear_fits_keep_the_zero_end_of_a_steep_line() {
    for method in [
        "NORMAL X1MULTIPLIER=0.25",
        "NORMAL X1MULTIPLIER=0.35",
        "UNIFORM X1MULTIPLIER=5",
        "EPANECHNIKOV X1MULTIPLIER=5",
    ] {
        for sign in [1.0, -1.0] {
            for start in [0, 7] {
                let rows = [0, 1, 1, 2]
                    .map(|i| format!("{} {:e}\n", start + i, sign * (2 - i) as f64 * 1e300))
                    .concat();
                let c = one(&format!(
                    "DATA LIST FREE /x y.\nBEGIN DATA\n{rows}END DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR {method} SPIKE=ON."
                ));
                let Some(Plot::Points { paths, .. }) = c.plot else {
                    panic!()
                };
                assert_eq!(paths.len(), 5);
                for path in paths {
                    for [x, y] in xy(&path).into_iter().skip(usize::from(path.thin)) {
                        let want = sign * ((start + 2) as f64 - x);
                        if want == 0.0 {
                            assert_eq!(y, 0.0, "{method} {x}");
                        } else {
                            assert!((y / 1e300 / want - 1.0).abs() < 1e-12, "{method} {x} {y}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn narrow_normal_fits_keep_tiny_nonzero_site_means() {
    for (a, b) in [(0, 1), (8, 7), (-1, 0)] {
        let c = one(&format!(
            "DATA LIST FREE /x y.\nBEGIN DATA\n{a} 1e300\n{b} 1e-200\n{b} 3e-200\nEND DATA.\nIGRAPH /X1=VAR(x) /Y=VAR(y) /SCATTER /FITLINE METHOD=LLR NORMAL X1MULTIPLIER=0.25 SPIKE=ON."
        ));
        let Some(Plot::Points { paths, .. }) = c.plot else {
            panic!()
        };
        assert_eq!(paths.len(), 4);
        for p in paths {
            for [x, y] in xy(&p).into_iter().skip(usize::from(p.thin)) {
                if x == b as f64 {
                    assert_eq!(y, 2e-200);
                }
            }
        }
    }
}
