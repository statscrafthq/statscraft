//! GGRAPH: the numbers of its charts on a small made-up orchard harvest, with a weight,
//! missing values in both roles and the MISSING and REPORTMISSING options.

use crate::common::{labels, names, run};
use statscraft_engine::chart::{ChartKind, Grouping, Orientation, Statistic};
use statscraft_engine::plot::Plot;
use statscraft_engine::{Cell, Chart, Engine};
use statscraft_syntax::parse;

/// field (9 = unknown, user-missing; one case system-missing), crop (a apple, p pear), the
/// yield in crates (one missing), the rain in centimeters and a weight (2 for the third case).
const DATA: &str = "DATA LIST LIST /field (F1) crop (A1) yield (F5.1) rain (F4.1) wt (F2).
BEGIN DATA
1 a 10 2 1
1 p 14 3 1
1 a 12 4 2
2 a 20 5 1
2 p 8 1 1
3 p 6 2 1
3 a . 3 1
9 a 30 6 1
. p 16 7 1
END DATA.
VALUE LABELS field 1 'North' 2 'South' 3 'East' 9 'Unknown' /crop 'a' 'Apple' 'p' 'Pear'.
MISSING VALUES field (9).
VARIABLE LEVEL field crop (NOMINAL) yield rain (SCALE).
WEIGHT BY wt.
";

fn engine(source: &str) -> (Engine, Result<(), String>) {
    let (commands, errors) = parse(&format!("{DATA}{source}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    for command in &commands {
        if let Err(e) = engine.execute(&command.command) {
            return (engine, Err(e.to_string()));
        }
    }
    (engine, Ok(()))
}

/// The chart of the last command, with its warnings.
fn chart(source: &str) -> (Chart, Vec<String>) {
    let (mut engine, result) = engine(source);
    result.unwrap_or_else(|e| panic!("{e}"));
    let warnings = engine.warnings().to_vec();
    let mut charts = engine.take_charts();
    assert_eq!(charts.len(), 1, "{charts:?}");
    (charts.remove(0), warnings)
}

fn one(source: &str) -> Chart {
    chart(source).0
}

fn error(source: &str) -> String {
    engine(source).1.expect_err("an error")
}

/// GGRAPH with the dataset "h" of `variables`, then a program reading it with `rest`.
fn program(variables: &str, rest: &str) -> String {
    format!(
        "GGRAPH /GRAPHDATASET NAME=\"h\" VARIABLES={variables}\n /GRAPHSPEC SOURCE=INLINE.\n\
         BEGIN GPL\nSOURCE: s=userSource(id(\"h\"))\n{rest}\nEND GPL.\n"
    )
}

fn close(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{got:?} against {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!(
            (g - w).abs() < 1e-9 || (g.is_nan() && w.is_nan()),
            "{got:?} against {want:?}"
        );
    }
}

const FIELD: &str = "DATA: field=col(source(s), name(\"field\"), unit.category())";
const CROP: &str = "DATA: crop=col(source(s), name(\"crop\"), unit.category())";

#[test]
fn gplfile_and_inline_specs_run_in_order_using_the_current_folder() {
    let dir = tempfile::tempdir().unwrap();
    let gpl = format!(
        "SOURCE: s=userSource(id(\"h\"))\n{FIELD}\nDATA: n=col(source(s), name(\"COUNT\"))\nELEMENT: interval(position(field*n))"
    );
    std::fs::write(dir.path().join("bars.gpl"), &gpl).unwrap();
    let source = format!(
        "CD '{}'.
FILE HANDLE draw /NAME='bars.gpl'.
GGRAPH /GRAPHDATASET NAME=\"h\" VARIABLES=field COUNT()
 /GRAPHSPEC SOURCE=GPLFILE('draw') LABEL='First'
 /GRAPHSPEC SOURCE=INLINE LABEL='Middle'
 /GRAPHSPEC SOURCE=GPLFILE('bars.gpl') LABEL='Last'.
BEGIN GPL
{gpl}
END GPL.",
        dir.path().display()
    );
    let (mut engine, result) = engine(&source);
    result.unwrap();
    assert!(engine.warnings().is_empty(), "{:?}", engine.warnings());
    let charts = engine.take_charts();
    assert_eq!(charts.len(), 3);
    for (chart, outline) in charts.iter().zip(["First", "Middle", "Last"]) {
        assert_eq!(chart.outline.as_deref(), Some(outline));
        close(&chart.series[0].values, &[4.0, 2.0, 2.0]);
    }

    let source = format!(
        "CD '{}'.
GGRAPH /GRAPHDATASET NAME=\"h\" VARIABLES=field COUNT()
 /GRAPHSPEC SOURCE=GPLFILE('absent.gpl').",
        dir.path().display()
    );
    let message = error(&source);
    assert!(message.contains("absent.gpl"), "{message}");
    for suffix in ["/.", "/"] {
        let invalid = source.replace(
            "GPLFILE('absent.gpl')",
            &format!("GPLFILE('bars.gpl') /GRAPHSPEC SOURCE=GPLFILE('bars.gpl{suffix}')"),
        );
        let message = error(&invalid);
        assert!(
            message.contains("cannot read") && message.contains("bars.gpl"),
            "{message}"
        );
    }
}

#[test]
fn named_graph_sources_keep_their_own_weights_and_ignore_active_views() {
    let setup = "IF field=3 wt=0.
EXECUTE.
DATASET NAME archive.
NEW FILE.
DATA LIST FREE / code shard keep.
BEGIN DATA
7 1 0
8 2 0
END DATA.
DATASET NAME live.
SPLIT FILE SEPARATE BY shard.
";
    let previous = "BEGIN GPL
SOURCE: p=userSource(id(\"old\"))
DATA: field=col(source(p), name(\"field\"), unit.category())
DATA: count=col(source(p), name(\"COUNT\"))
GUIDE: text.title(label(\"Archive\"))
ELEMENT: interval(position(field*count))
END GPL.
";
    let current = "BEGIN GPL
SOURCE: s=userSource(id(\"new\"))
DATA: code=col(source(s), name(\"code\"), unit.category())
DATA: count=col(source(s), name(\"COUNT\"))
ELEMENT: interval(position(code*count))
END GPL.
";
    let archived = "/GRAPHDATASET NAME=\"old\" DATASET=archive VARIABLES=field COUNT()";
    for (filter, live, count) in [("", false, 1), ("", true, 3), ("FILTER BY keep.", true, 1)] {
        let command = if live {
            format!(
                "GGRAPH {archived}
 /GRAPHDATASET NAME=\"new\" DATASET=live VARIABLES=code COUNT()
 /GRAPHSPEC SOURCE=INLINE /GRAPHSPEC SOURCE=INLINE.
{previous}{current}"
            )
        } else {
            format!("GGRAPH {archived} /GRAPHSPEC SOURCE=INLINE.\n{previous}")
        };
        let (mut e, result) = engine(&format!("{setup}{filter}\n{command}"));
        result.unwrap();
        let charts = e.take_charts();
        assert_eq!(charts.len(), count, "{filter}: {charts:?}");
        assert_eq!(charts[0].title, "Archive");
        close(&charts[0].series[0].values, &[4.0, 2.0, 0.0]);
        for chart in &charts[1..] {
            assert!(chart.title.contains("shard"), "{}", chart.title);
            close(&chart.series[0].values, &[1.0]);
        }
    }

    let unknown = format!(
        "GGRAPH {} /GRAPHSPEC SOURCE=INLINE.\n{previous}",
        archived.replace("DATASET=archive", "DATASET=unknown")
    );
    assert!(error(&unknown).contains("unknown"));
}

const ACTIVE_PASS_DATA: &str = "DATASET NAME archive.
NEW FILE.
DATA LIST FREE / serial shard mass.
BEGIN DATA
78 1 11
79 2 5
80 3 19
END DATA.
SPLIT FILE SEPARATE BY shard.
WEIGHT BY mass.
";

fn pass_graph(mixed: bool) -> String {
    let (active, block) = if mixed {
        (
            "/GRAPHDATASET NAME='live' VARIABLES=serial COUNT() /GRAPHSPEC SOURCE=INLINE",
            "BEGIN GPL
SOURCE: a=userSource(id(\"live\"))
DATA: x=col(source(a), name(\"serial\"), unit.category())
DATA: n=col(source(a), name(\"COUNT\"))
ELEMENT: interval(position(x*n))
END GPL.",
        )
    } else {
        ("", "")
    };
    format!(
        "GGRAPH /GRAPHDATASET NAME='old' DATASET=archive VARIABLES=field COUNT()
 /GRAPHSPEC SOURCE=INLINE {active}.
BEGIN GPL
SOURCE: a=userSource(id(\"old\"))
DATA: x=col(source(a), name(\"field\"), unit.category())
DATA: n=col(source(a), name(\"COUNT\"))
ELEMENT: interval(position(x*n))
END GPL.
{block}"
    )
}

fn ordered_graph(sources: [&str; 2], first_invalid: bool, second_invalid: bool) -> String {
    let uses = |source| sources.contains(&source);
    let active = if uses("live") {
        "/GRAPHDATASET NAME='live' DATASET=current VARIABLES=serial COUNT()"
    } else {
        ""
    };
    let named = if uses("old") {
        "/GRAPHDATASET NAME='old' DATASET=archive VARIABLES=field COUNT()"
    } else {
        ""
    };
    let block = |source: &str, position: &str, invalid: bool| {
        let column = match (invalid, source) {
            (true, _) => format!("absent_{position}"),
            (false, "live") => "serial".to_string(),
            _ => "field".to_string(),
        };
        format!(
            "BEGIN GPL
SOURCE: a=userSource(id(\"{source}\"))
DATA: x=col(source(a), name(\"{column}\"), unit.category())
DATA: n=col(source(a), name(\"COUNT\"))
ELEMENT: interval(position(x*n), label(n))
END GPL."
        )
    };
    let first = block(sources[0], "first", first_invalid);
    let second = block(sources[1], "second", second_invalid);
    format!(
        "GGRAPH {active} {named}
 /GRAPHSPEC SOURCE=INLINE LABEL='First' /GRAPHSPEC SOURCE=INLINE LABEL='Second'.
{first}
{second}"
    )
}

#[test]
fn graph_failure_keeps_completed_charts_and_warnings() {
    for sources in [
        ["live", "live"],
        ["old", "old"],
        ["live", "old"],
        ["old", "live"],
    ] {
        let command = ordered_graph(sources, false, true);
        let (mut e, result) = engine(&format!(
            "{ACTIVE_PASS_DATA}DATASET NAME current.
SPLIT FILE OFF.
{command}"
        ));
        let error = result.unwrap_err();
        assert!(error.contains("absent_second"), "{sources:?}: {error}");
        let charts = e.take_charts();
        assert_eq!(charts.len(), 1, "{sources:?}");
        assert_eq!(charts[0].outline.as_deref(), Some("First"));
        let counts = if sources[0] == "live" {
            [11.0, 5.0, 19.0]
        } else {
            [4.0, 2.0, 2.0]
        };
        close(&charts[0].series[0].values, &counts);
        assert!(
            e.warnings()
                .iter()
                .any(|w| w.contains("label is not supported"))
        );
    }
}

#[test]
fn graph_failure_reports_the_first_invalid_specification() {
    for sources in [
        ["live", "live"],
        ["old", "old"],
        ["live", "old"],
        ["old", "live"],
    ] {
        let command = ordered_graph(sources, true, true);
        let (mut e, result) = engine(&format!(
            "{ACTIVE_PASS_DATA}DATASET NAME current.
SPLIT FILE OFF.
{command}"
        ));
        let error = result.unwrap_err();
        assert!(error.contains("absent_first"), "{sources:?}: {error}");
        assert!(e.take_charts().is_empty(), "{sources:?}");
    }
}

#[test]
fn graph_failure_builds_each_dataset_when_its_specification_needs_it() {
    for first_invalid in [false, true] {
        let command = ordered_graph(["live", "old"], first_invalid, false).replace(
            "VARIABLES=field COUNT()",
            "VARIABLES=absent_dataset COUNT()",
        );
        let (mut e, result) = engine(&format!(
            "{ACTIVE_PASS_DATA}DATASET NAME current.\nSPLIT FILE OFF.\n{command}"
        ));
        let error = result.unwrap_err();
        let wanted = if first_invalid {
            "absent_first"
        } else {
            "absent_dataset"
        };
        assert!(error.contains(wanted), "{error}");
        assert_eq!(e.take_charts().len(), usize::from(!first_invalid));
    }
}

#[test]
fn mixed_graph_keeps_split_order_and_continues_after_a_group_error() {
    let command = ordered_graph(["live", "old"], false, false).replace(
        "VARIABLES=serial COUNT()",
        "VARIABLES=serial COUNT() DATAFILTER=serial(VALUES=78 80 UNLABELED=EXCLUDE)",
    );
    let (mut e, result) = engine(&format!(
        "{ACTIVE_PASS_DATA}DATASET NAME current.
{command}"
    ));
    result.unwrap();
    let charts = e.take_charts();
    assert_eq!(charts.len(), 3);
    for (chart, outline, counts) in [
        (&charts[0], "First", &[11.0][..]),
        (&charts[1], "Second", &[4.0, 2.0, 2.0][..]),
        (&charts[2], "First", &[19.0][..]),
    ] {
        assert_eq!(chart.outline.as_deref(), Some(outline));
        close(&chart.series[0].values, counts);
    }
    assert!(charts[0].title.contains("shard = 1"));
    assert!(!charts[1].title.contains("shard"));
    assert!(charts[2].title.contains("shard = 3"));
    assert!(
        e.warnings()
            .iter()
            .any(|w| w.contains("shard = 2") && w.contains("no row"))
    );
    let notices: Vec<u32> = e
        .warnings()
        .iter()
        .filter(|w| w.contains("label is not supported"))
        .map(|w| {
            w.split_once("line ")
                .unwrap()
                .1
                .split_once(':')
                .unwrap()
                .0
                .parse()
                .unwrap()
        })
        .collect();
    assert_eq!(notices.len(), 2, "{:?}", e.warnings());
    assert!(notices[0] < notices[1], "{notices:?}");
}

#[test]
fn a_stopped_graph_keeps_the_completed_named_chart() {
    let mut session = statscraft_engine::session::Session::default();
    session
        .run(&format!("{DATA}{ACTIVE_PASS_DATA}"), None)
        .unwrap();
    let graph = pass_graph(true).replace("name(\"serial\")", "name(\"absent\")");
    let errors = session.run(&graph, None).unwrap_err();
    assert!(errors[0].message.contains("absent"));
    let result = session.stopped_result(errors).unwrap();
    let last = result.commands.last().unwrap();
    assert!(last.tables.is_empty());
    assert_eq!(last.charts.len(), 1);
    close(&last.charts[0].series[0].values, &[4.0, 2.0, 2.0]);
}

#[test]
fn named_graph_pass_consumes_temporary_selection() {
    for mixed in [false, true] {
        let (mut e, result) = engine(ACTIVE_PASS_DATA);
        result.unwrap();
        run(
            &mut e,
            "TEMPORARY.
SELECT IF serial=79.
COMPUTE previous=LAG(serial).",
        );
        run(&mut e, &pass_graph(mixed));
        let charts = e.take_charts();
        assert_eq!(charts.len(), 1 + usize::from(mixed));
        assert!(!charts[0].title.contains("shard"));
        close(&charts[0].series[0].values, &[4.0, 2.0, 2.0]);
        if mixed {
            assert_eq!(charts[1].categories[0].value, Cell::Number(79.0));
            close(&charts[1].series[0].values, &[5.0]);
        }

        let tables = run(
            &mut e,
            "SPLIT FILE OFF.
LIST serial.",
        );
        let serials = tables[0]
            .rows
            .iter()
            .map(|r| match &r[0] {
                Cell::Text(text) => text.trim().parse::<f64>().unwrap(),
                cell => panic!("expected a listed serial, got {cell:?}"),
            })
            .collect::<Vec<_>>();
        close(&serials, &[78.0, 79.0, 80.0]);
        assert!(e.dataset().unwrap().variable("previous").is_err());
    }
}

#[test]
fn named_graph_pass_runs_deferred_work_and_reports_errors_before_drawing() {
    for mixed in [false, true] {
        let (mut e, result) = engine(ACTIVE_PASS_DATA);
        result.unwrap();
        run(&mut e, "COMPUTE previous=LAG(serial).");
        run(&mut e, &pass_graph(mixed));
        let previous = e.dataset().unwrap().variable("previous").unwrap();
        assert_eq!(
            previous.numeric().unwrap().iter().collect::<Vec<_>>(),
            [None, Some(78.0), Some(79.0)],
        );

        let source = format!(
            "{ACTIVE_PASS_DATA}COMPUTE broken=LAG(absent).
{}",
            pass_graph(mixed)
        );
        let (mut failed, result) = engine(&source);
        let message = result.unwrap_err();
        assert!(
            message.contains("transformations") && message.contains("absent"),
            "{message}"
        );
        assert!(failed.take_charts().is_empty());
    }
}

#[test]
fn datafilter_preserves_spelling_and_combines_repeated_clauses() {
    let setup = "NEW FILE.
DATA LIST LIST / token (A5) tier (F1) gain (F2) mass (F1).
BEGIN DATA
001 1 4 2
1 1 6 3
ALL 1 8 4
001 2 10 5
free 1 12 6
001 . 14 7
001 3 16 8
END DATA.
VALUE LABELS token '001' 'Padded' '1' 'Plain' 'ALL' 'Literal'.
MISSING VALUES tier (3).
WEIGHT BY mass.
";
    let graph = |filters: &str| {
        one(&format!(
            "{setup}{}",
            program(
                &format!("token COUNT() MEAN(gain)[NAME='v'] {filters}"),
                "DATA: code=col(source(s), name(\"token\"))
DATA: n=col(source(s), name(\"COUNT\"))
DATA: v=col(source(s), name(\"v\"))
ELEMENT: interval(position(code*n))
ELEMENT: interval(position(code*v))",
            )
        ))
    };
    let chart = graph(
        "DATAFILTER=token(VALUES=001 'ALL' UNLABELED=EXCLUDE)
 DATAFILTER=tier(VALUES=01 UNLABELED=EXCLUDE)",
    );
    assert_eq!(labels(&chart), ["Padded", "Literal"]);
    close(&chart.series[0].values, &[9.0, 4.0]);
    close(&chart.series[1].values, &[106.0 / 9.0, 8.0]);

    let chart = graph("DATAFILTER=token(VALUES=ALL)");
    assert_eq!(labels(&chart), ["free"]);
    close(&chart.series[0].values, &[6.0]);

    let chart = graph("DATAFILTER=token(VALUES=ALL UNLABELED=EXCLUDE)");
    assert_eq!(labels(&chart), ["Padded", "Plain", "Literal"]);
    close(&chart.series[0].values, &[22.0, 3.0, 4.0]);
}

#[test]
fn datafilter_keeps_the_spelling_of_do_repeat_literals() {
    let setup = "NEW FILE.
DATA LIST LIST / code (A8) mass (F1).
BEGIN DATA
001 4
1 2
-003 6
-3 3
-0 7
0 8
1e+1 5
10 9
END DATA.
WEIGHT BY mass.
";
    let graph = |value: &str| {
        program(
            &format!("code COUNT() DATAFILTER=code(VALUES={value} UNLABELED=EXCLUDE)"),
            "DATA: code=col(source(s), name(\"code\"))
DATA: n=col(source(s), name(\"COUNT\"))
ELEMENT: interval(position(code*n))",
        )
    };
    for (literal, expected, weight) in [
        ("001", "001", 4.0),
        ("-003", "-003", 6.0),
        ("-0", "-0", 7.0),
        ("1e+1", "1e+1", 5.0),
        ("001 TO 001", "1", 2.0),
    ] {
        let direct = one(&format!("{setup}{}", graph(expected)));
        assert_eq!(labels(&direct), [expected]);
        close(&direct.series[0].values, &[weight]);

        let (mut e, result) = engine(setup);
        result.unwrap();
        let tables = run(
            &mut e,
            &format!(
                "DO REPEAT pick={literal}.
{}END REPEAT PRINT.",
                graph("pick")
            ),
        );
        let charts = e.take_charts();
        assert_eq!(charts.len(), 1);
        assert_eq!(labels(&charts[0]), [expected]);
        close(&charts[0].series[0].values, &[weight]);
        let Cell::Text(expanded) = &tables[0].rows[0][0] else {
            panic!("expected generated syntax")
        };
        let printed = expected
            .strip_prefix('-')
            .map_or_else(|| expected.to_string(), |n| format!("- {n}"));
        assert!(
            expanded.contains(&format!("VALUES = {printed} UNLABELED")),
            "{expanded}"
        );
    }

    let nested = one(&format!(
        "{setup}DO REPEAT outer=001.
DO REPEAT inner=outer.
{}END REPEAT.
END REPEAT.",
        graph("inner")
    ));
    close(&nested.series[0].values, &[4.0]);
}

const RESPONSES: &str = "NEW FILE.
DATA LIST FREE / d1 d2 a b c d mass y.
BEGIN DATA
1 1 11 11 31 32 2 10
1 0 11 12 31 31 3 20
0 1 12 12 32 33 4 30
0 0 . . 31 32 7 40
0 0 11 11 . . 9 50
END DATA.
VALUE LABELS d1 1 'Green' /d2 1 'Blue' /a 11 'Tin' 12 'Copper'
 /b 11 'Other label' /c 31 'Near' 32 'Middle' /d 33 'Far'.
WEIGHT BY mass.
MRSETS /MCGROUP NAME=$first VARIABLES=a b /MCGROUP NAME=$second VARIABLES=c d
 /MDGROUP NAME=$chosen VARIABLES=d1 d2 VALUE=1 CATEGORYLABELS=COUNTEDVALUES.
";

#[test]
fn response_combinations_stream_weighted_counts_and_keep_observations() {
    let graph = |stat: &str, name: &str| {
        one(&format!(
            "{RESPONSES}{}",
            program(
                &format!("$first[NAME='metal'] $second {stat}"),
                &format!(
                    "DATA: a=col(source(s), name(\"metal\"))
DATA: b=col(source(s), name(\"$second\"))
DATA: n=col(source(s), name(\"{name}\"))
ELEMENT: interval(position(a*n), color(b))"
                ),
            )
        ))
    };
    let nan = f64::NAN;
    for (stat, name, want) in [
        ("COUNT()", "COUNT", [[5.0, 3.0], [2.0, 4.0], [nan, 4.0]]),
        (
            "RESPONSES()",
            "RESPONSES",
            [[5.0, 3.0], [2.0, 4.0], [nan, 4.0]],
        ),
        (
            "RESPONSES(NODUP)",
            "RESPONSES_NODUP",
            [[5.0, 3.0], [2.0, 4.0], [nan, 4.0]],
        ),
        (
            "RESPONSES(DUP)",
            "RESPONSES_DUP",
            [[10.0, 6.0], [4.0, 8.0], [nan, 8.0]],
        ),
        (
            "MEAN(y)",
            "MEAN_y",
            [[16.0, 20.0], [10.0, 30.0], [nan, 30.0]],
        ),
        (
            "MEDIAN(y)",
            "MEDIAN_y",
            [[20.0, 20.0], [10.0, 30.0], [nan, 30.0]],
        ),
    ] {
        let chart = graph(stat, name);
        assert_eq!(labels(&chart), ["Tin", "Copper"]);
        assert_eq!(names(&chart), ["Near", "Middle", "Far"]);
        for (series, want) in chart.series.iter().zip(want) {
            close(&series.values, &want);
        }
    }
    let chart = one(&format!(
        "{RESPONSES}{}",
        program(
            "$first $second COUNTCI(90)[HIGH='h' LOW='l'] CASELIMIT=1",
            "DATA: a=col(source(s), name(\"$first\"))
DATA: n=col(source(s), name(\"COUNTCI_90\"))
DATA: h=col(source(s), name(\"h\"))
DATA: l=col(source(s), name(\"l\"))
ELEMENT: interval(position(a*n))
ELEMENT: interval(position(region.spread.range(a*(l+h))))",
        )
    ));
    close(&chart.series[0].values, &[5.0]);
    let bars = chart.error_bars.as_ref().unwrap();
    // Independent beta quantiles: 5 weighted cases among all 18 response combinations.
    assert!((5.0 - bars.lower[0][0] - 2.44841820).abs() < 1e-6);
    assert!((5.0 + bars.margins[0][0] - 8.43701343).abs() < 1e-6);

    let chart = one(&format!(
        "{RESPONSES}{}",
        program(
            "$chosen RESPONSES()",
            "DATA: d=col(source(s), name(\"$chosen\"))
DATA: n=col(source(s), name(\"RESPONSES\"))
ELEMENT: interval(position(d*n))",
        )
    ));
    assert_eq!(labels(&chart), ["Green", "Blue"]);
    close(&chart.series[0].values, &[5.0, 6.0]);
}

#[test]
fn response_counts_keep_every_case_when_only_one_group_is_drawn() {
    let source = format!(
        "NEW FILE.
DATA LIST FREE / a b c d mass.
BEGIN DATA
{}END DATA.
WEIGHT BY mass.
MRSETS /MCGROUP NAME=$first VARIABLES=a b /MCGROUP NAME=$second VARIABLES=c d.
{}",
        "11 12 31 32 2\n".repeat(4096),
        program(
            "$first $second COUNT() CASELIMIT=1",
            "DATA: a=col(source(s), name(\"$first\"))
DATA: n=col(source(s), name(\"COUNT\"))
ELEMENT: interval(position(a*n))",
        )
    );
    let chart = one(&source);
    close(&chart.series[0].values, &[8192.0]);
}

#[test]
fn response_set_errors_name_the_unsupported_use() {
    let template = |vars: &str| format!("{RESPONSES}{}", program(vars, ""));
    assert!(error(&template("$absent COUNT()")).contains("unknown multiple response set"));
    assert!(error(&template("$chosen RESPONSES(DUP)")).contains("dichotomy set"));
}

#[test]
fn simple_bar_of_counts_weighs_cases_and_leaves_out_missing_fields() {
    let source = program(
        "field COUNT()",
        &format!(
            "{FIELD}\nDATA: count=col(source(s), name(\"COUNT\"))\n\
             GUIDE: axis(dim(1), label(\"Field\"))\nGUIDE: axis(dim(2), label(\"Crates\"))\n\
             GUIDE: text.title(label(\"Harvest\"))\n\
             SCALE: linear(dim(2), include(0))\n\
             ELEMENT: interval(position(field*count), shape.interior(shape.square))"
        ),
    );
    let (chart, warnings) = chart(&source);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        (chart.kind, chart.grouping),
        (ChartKind::Bar, Some(Grouping::Clustered))
    );
    assert_eq!(chart.title, "Harvest");
    assert_eq!(
        (
            chart.category_axis.title.as_str(),
            chart.value_axis.title.as_str()
        ),
        ("Field", "Crates")
    );
    assert_eq!(labels(&chart), ["North", "South", "East"]);
    assert_eq!(chart.series.len(), 1);
    assert_eq!(chart.series[0].statistic, Statistic::Count);
    // North weighs 1 + 1 + 2
    close(&chart.series[0].values, &[4.0, 2.0, 2.0]);
    // REPORTMISSING makes the user-missing field a category; system-missing stays out
    let reported = one(&source.replace("COUNT()", "COUNT() REPORTMISSING=YES"));
    assert_eq!(labels(&reported), ["North", "South", "East", "Unknown"]);
    assert!(reported.categories[3].missing);
    close(&reported.series[0].values, &[4.0, 2.0, 2.0, 1.0]);
    // at the scale level a variable reports no missing values
    let scale = source.replace(
        "field COUNT()",
        "field[LEVEL=SCALE] COUNT() REPORTMISSING=YES",
    );
    assert_eq!(labels(&one(&scale)), ["North", "South", "East"]);
}

#[test]
fn clustered_bar_of_means_with_color() {
    let source = program(
        "field crop MEAN(yield)",
        &format!(
            "{FIELD}\n{CROP}\nDATA: mean=col(source(s), name(\"MEAN_yield\"))\n\
             COORD: rect(dim(1,2), cluster(3,0))\n\
             GUIDE: legend(aesthetic(aesthetic.color.interior), label(\"Crop\"))\n\
             ELEMENT: interval(position(crop*mean*field), color.interior(crop))"
        ),
    );
    let chart = one(&source);
    assert_eq!(chart.kind_text(), "Clustered bar chart");
    assert_eq!(labels(&chart), ["North", "South", "East"]);
    assert_eq!(names(&chart), ["Apple", "Pear"]);
    assert_eq!(chart.legend.as_deref(), Some("Crop"));
    assert_eq!(chart.value_axis.title, "Mean of yield");
    assert_eq!(chart.series[0].statistic, Statistic::Mean);
    // North apples: 10 and 12 twice; East apples have no valid yield
    close(&chart.series[0].values, &[34.0 / 3.0, 20.0, f64::NAN]);
    close(&chart.series[1].values, &[14.0, 8.0, 6.0]);
    // COORD transpose lays the bars across
    let across = one(&source.replace("cluster(3,0)", "cluster(3,0), transpose()"));
    assert_eq!(across.orientation, Some(Orientation::Horizontal));
}

#[test]
fn missing_follows_listwise_or_variablewise() {
    let rest = format!(
        "{FIELD}\nDATA: count=col(source(s), name(\"COUNT\"))\n\
         ELEMENT: interval(position(field*count))"
    );
    // listwise: the East case without a yield leaves COUNT too
    let listwise = one(&program("field COUNT() MEAN(yield)", &rest));
    close(&listwise.series[0].values, &[4.0, 2.0, 1.0]);
    let variablewise = one(&program(
        "field COUNT() MEAN(yield) MISSING=VARIABLEWISE",
        &rest,
    ));
    close(&variablewise.series[0].values, &[4.0, 2.0, 2.0]);
}

#[test]
fn stacked_bar_of_counts() {
    let chart = one(&program(
        "field crop COUNT()",
        &format!(
            "{FIELD}\n{CROP}\nDATA: count=col(source(s), name(\"COUNT\"))\n\
             ELEMENT: interval.stack(position(field*count), color(crop))"
        ),
    ));
    assert_eq!(chart.kind_text(), "Stacked bar chart");
    assert_eq!(names(&chart), ["Apple", "Pear"]);
    assert_eq!(chart.legend.as_deref(), Some("crop"));
    close(&chart.series[0].values, &[3.0, 1.0, 1.0]);
    close(&chart.series[1].values, &[1.0, 1.0, 1.0]);
}

#[test]
fn line_of_means_and_lines_named_by_color() {
    let chart = one(&program(
        "field MEAN(rain) MEDIAN(rain)[NAME=\"mid\"]",
        &format!(
            "{FIELD}\nDATA: mean=col(source(s), name(\"MEAN_rain\"))\n\
             DATA: mid=col(source(s), name(\"mid\"))\n\
             ELEMENT: line(position(field*mean), color(\"Mean\"), missing.wings())\n\
             ELEMENT: line(position(field*mid), color(\"Median\"))"
        ),
    ));
    assert_eq!(chart.kind, ChartKind::Line);
    assert_eq!(names(&chart), ["Mean", "Median"]);
    // North: 2, 3 and 4 twice
    close(&chart.series[0].values, &[13.0 / 4.0, 3.0, 2.5]);
    close(&chart.series[1].values, &[3.5, 3.0, 2.5]);
    assert_eq!(chart.title, "Mean of rain by field");
}

// GPTILE: the percentile of values taken as the midpoints of their intervals, interpolated on the
// cumulative weights; North holds 2, 3 and 4 (twice), the cumulative weights at the midpoints
// are 0.5, 1.5 and 3 of 4, so half the total (2) is a third of the way from 3 to 4.
#[test]
fn grouped_percentile_interpolates_the_midpoints() {
    let chart = one(&program(
        "field GPTILE(rain, 50)[NAME=\"gp\"]",
        &format!(
            "{FIELD}\nDATA: gp=col(source(s), name(\"gp\"))\n\
             ELEMENT: line(position(field*gp), missing.wings())"
        ),
    ));
    close(&chart.series[0].values, &[10.0 / 3.0, 3.0, 2.5]);
}

#[test]
fn scatter_plot_of_cases_grouped_by_color() {
    let chart = one(&program(
        "rain yield crop",
        &format!(
            "{CROP}\nDATA: rain=col(source(s), name(\"rain\"))\n\
             DATA: yield=col(source(s), name(\"yield\"))\n\
             ELEMENT: point(position(rain*yield), color(crop))"
        ),
    ));
    assert_eq!(chart.kind, ChartKind::Scatter);
    let Some(Plot::Points { groups, .. }) = &chart.plot else {
        panic!("{:?}", chart.plot);
    };
    let points =
        |g: usize| -> Vec<(f64, f64)> { groups[g].points.iter().map(|p| (p.x, p.y)).collect() };
    assert_eq!(groups.len(), 2);
    assert_eq!(
        (groups[0].name.as_str(), groups[1].name.as_str()),
        ("Apple", "Pear")
    );
    // every case is a row, missing fields included; the apple without a yield is left out
    assert_eq!(
        points(0),
        [(2.0, 10.0), (4.0, 12.0), (5.0, 20.0), (6.0, 30.0)]
    );
    assert_eq!(
        points(1),
        [(3.0, 14.0), (1.0, 8.0), (2.0, 6.0), (7.0, 16.0)]
    );
    assert_eq!(chart.legend.as_deref(), Some("crop"));
}

#[test]
fn histogram_from_a_summary_of_bins_with_its_normal_curve() {
    let (chart, warnings) = chart(&program(
        "yield",
        "DATA: yield=col(source(s), name(\"yield\"))\n\
         GUIDE: axis(dim(2), label(\"Frequency\"))\n\
         ELEMENT: interval(position(summary.count(bin.rect(yield))))\n\
         ELEMENT: line(position(density.normal(yield)))",
    ));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(chart.kind, ChartKind::Histogram);
    // 9 weighted values from 6 to 30: five bins of 4.8, rounded to 5, from 5
    assert_eq!(
        labels(&chart),
        [
            "5 to under 10",
            "10 to under 15",
            "15 to under 20",
            "20 to under 25",
            "25 to under 30",
            "30 to under 35"
        ]
    );
    close(&chart.series[0].values, &[2.0, 4.0, 1.0, 1.0, 0.0, 1.0]);
    assert_eq!(chart.value_axis.title, "Frequency");
    let normal = chart.normal.expect("normal curve");
    close(
        &[normal.mean, normal.total],
        &[
            (6.0 + 8.0 + 10.0 + 24.0 + 14.0 + 16.0 + 20.0 + 30.0) / 9.0,
            9.0,
        ],
    );
}

#[test]
fn summaries_in_the_program_and_a_pie() {
    // unaggregated data summed up by the program: the mean rain by crop
    let means = one(&program(
        "crop rain",
        &format!(
            "{CROP}\nDATA: rain=col(source(s), name(\"rain\"))\n\
             ELEMENT: interval(position(summary.mean(crop*rain)))"
        ),
    ));
    // apples 2, 4 twice, 5, 3, 6; pears 3, 1, 2, 7
    close(&means.series[0].values, &[24.0 / 6.0, 13.0 / 4.0]);
    let pie = one(&program(
        "field COUNT()",
        &format!(
            "{FIELD}\nDATA: count=col(source(s), name(\"COUNT\"))\nCOORD: polar.theta(startAngle(0))\n\
             ELEMENT: interval.stack(position(summary.percent(count)), color(field))"
        ),
    ));
    assert_eq!(pie.kind, ChartKind::Pie);
    assert_eq!(labels(&pie), ["North", "South", "East"]);
    close(&pie.series[0].values, &[50.0, 25.0, 25.0]);
}

#[test]
fn separate_variables_become_rows() {
    let chart = one(&program(
        "MEAN(yield) MEAN(rain) TRANSFORM=VARSTOCASES(SUMMARY=\"m\" INDEX=\"v\")",
        "DATA: v=col(source(s), name(\"v\"), unit.category())\n\
         DATA: m=col(source(s), name(\"m\"))\nELEMENT: interval(position(v*m))",
    ));
    assert_eq!(labels(&chart), ["Mean of yield", "Mean of rain"]);
    // listwise: the case without a yield leaves both means
    close(&chart.series[0].values, &[128.0 / 9.0, 34.0 / 9.0]);
}

#[test]
fn unsupported_statements_warn_and_the_chart_is_drawn() {
    let (chart, warnings) = chart(&program(
        "field COUNT()",
        &format!(
            "{FIELD}\nDATA: count=col(source(s), name(\"COUNT\"))\n\
             PAGE: begin(scale(400px,300px))\n\
             GUIDE: form.line(position(*,2))\n\
             ELEMENT: interval(position(field*count), label(count))\n\
             ELEMENT: edge(position(field*count))"
        ),
    ));
    close(&chart.series[0].values, &[4.0, 2.0, 2.0]);
    assert_eq!(
        warnings,
        [
            "GGRAPH: line 23: PAGE is not supported and is skipped",
            "GGRAPH: line 24: GUIDE could not be read and is skipped",
            "GGRAPH: line 25: ELEMENT interval: label is not supported and is skipped",
            "GGRAPH: line 26: ELEMENT edge is not supported and is skipped",
        ]
    );
}

#[test]
fn charts_that_cannot_be_drawn_are_errors() {
    let no_element = program(
        "field COUNT()",
        &format!("{FIELD}\nELEMENT: edge(position(field))"),
    );
    assert_eq!(
        error(&no_element),
        "GGRAPH: the chart program has no ELEMENT that can be drawn; see the warnings"
    );
    let unknown = program("field COUNT()", "DATA: x=col(source(s), name(\"nope\"))");
    assert_eq!(
        error(&unknown),
        "GGRAPH: line 21: graph dataset \"h\" has no column \"nope\""
    );
    assert_eq!(
        error("BEGIN GPL\nELEMENT: point(position(a*b))\nEND GPL."),
        "BEGIN GPL belongs right after a GGRAPH command with GRAPHSPEC SOURCE=INLINE"
    );
}

/// The values of the series of a dataset's column drawn as points by field.
fn column(variables: &str, name: &str) -> Vec<f64> {
    one(&program(
        variables,
        &format!(
            "{FIELD}\nDATA: v=col(source(s), name(\"{name}\"))\n\
             ELEMENT: point(position(field*v))"
        ),
    ))
    .series[0]
        .values
        .clone()
}

#[test]
fn mean_interval_has_a_value_and_two_ends() {
    // North counts 10, 14 and 12 twice (n = 4), South 20 and 8, East only 6; t quantiles of 3 and
    // 1 degrees of freedom, checked in R
    let vars = "field MEANCI(yield, 95)[NAME=\"m\" HIGH=\"hi\" LOW=\"lo\"]";
    close(&column(vars, "m"), &[12.0, 14.0, 6.0]);
    // East has no interval, so it has no point at its ends
    close(&column(vars, "hi"), &[14.598456527250, 90.237228417048]);
    close(&column(vars, "lo"), &[9.401543472750, -62.237228417048]);
    // without qualifiers the names are the function's, with _HIGH and _LOW after them
    let hi = column("field MEANCI(yield, 90)", "MEANCI_yield_90_HIGH");
    close(&hi[..1], &[13.921513198196]);
    // k standard deviations and k standard errors: sd 1.632993161855, se 0.816496580928
    let sd = 1.632993161855;
    let hi = column("field MEANSD(yield, 2)", "MEANSD_yield_2_HIGH");
    close(&hi[..1], &[12.0 + 2.0 * sd]);
    let lo = column("field MEANSE(yield, 3)", "MEANSE_yield_3_LOW");
    close(&lo[..1], &[12.0 - 3.0 * sd / 2.0]);
}

#[test]
fn interval_element_draws_the_error_bars_of_the_points() {
    let chart = one(&program(
        "field MEANCI(yield, 95)[NAME=\"m\" HIGH=\"hi\" LOW=\"lo\"]",
        &format!(
            "{FIELD}\nDATA: m=col(source(s), name(\"m\"))\n\
             DATA: hi=col(source(s), name(\"hi\"))\nDATA: lo=col(source(s), name(\"lo\"))\n\
             ELEMENT: point(position(field*m))\n\
             ELEMENT: interval(position(region.spread.range(field*(lo+hi))), shape(shape.ibeam))"
        ),
    ));
    assert_eq!(chart.kind_text(), "Simple error bar chart");
    let bars = chart.error_bars.as_ref().expect("error bars");
    assert_eq!(bars.label, "95% CI");
    close(
        &bars.margins[0],
        &[2.598456527250, 76.237228417048, f64::NAN],
    );
    close(&bars.lower[0], &[2.598456527250, 76.237228417048, f64::NAN]);
    // the order of the two ends does not matter, and a bar can sit on bars
    let chart = one(&program(
        "field MEANCI(yield, 95)[NAME=\"m\" HIGH=\"hi\" LOW=\"lo\"]",
        &format!(
            "{FIELD}\nDATA: m=col(source(s), name(\"m\"))\n\
             DATA: hi=col(source(s), name(\"hi\"))\nDATA: lo=col(source(s), name(\"lo\"))\n\
             ELEMENT: interval(position(field*m))\n\
             ELEMENT: interval(position(region.spread.range(field*(hi+lo))))"
        ),
    ));
    assert_eq!(chart.kind_text(), "Simple bar chart");
    close(
        &chart.error_bars.as_ref().expect("error bars").margins[0],
        &[2.598456527250, 76.237228417048, f64::NAN],
    );
    // an interval element alone has no value to surround
    let message = error(&program(
        "field MEANCI(yield, 95)[NAME=\"m\" HIGH=\"hi\" LOW=\"lo\"]",
        &format!(
            "{FIELD}\nDATA: m=col(source(s), name(\"m\"))\n\
             DATA: hi=col(source(s), name(\"hi\"))\nDATA: lo=col(source(s), name(\"lo\"))\n\
             ELEMENT: interval(position(region.spread.range(field*(lo+hi))))"
        ),
    ));
    assert!(
        message.contains("add a point, bar or line ELEMENT"),
        "{message}"
    );
}

#[test]
fn separate_functions_with_intervals_become_rows_with_low_and_high_columns() {
    // 9 valid cases of yield (weights counted): mean 14.2222, t(8) interval checked in R; the
    // mean of rain has no interval, so its ends are missing
    let vars = "MEANCI(yield, 95) MEAN(rain) \
                TRANSFORM=VARSTOCASES(SUMMARY=\"m\" INDEX=\"k\" HIGH=\"up\" LOW=\"down\")";
    let rows = |name: &str| {
        one(&program(
            vars,
            &format!(
                "DATA: k=col(source(s), name(\"k\"), unit.category())\n\
                 DATA: v=col(source(s), name(\"{name}\"))\nELEMENT: point(position(k*v))"
            ),
        ))
        .series[0]
            .values
            .clone()
    };
    close(&rows("m"), &[14.222222222222, 3.777777777778]);
    close(&rows("up"), &[19.788803718338]);
    close(&rows("down"), &[8.655640726106]);
}

#[test]
fn median_and_count_intervals_agree_with_the_error_bars_of_graph() {
    // GRAPH's bars give how far each end lies below and above the value
    let graph = one("GRAPH /BAR(SIMPLE)=MEDIAN(yield) BY field /INTERVAL CI(90).");
    let bars = graph.error_bars.as_ref().expect("bars");
    let value = &graph.series[0].values;
    let up: Vec<f64> = (0..3).map(|k| value[k] + bars.margins[0][k]).collect();
    let down: Vec<f64> = (0..3).map(|k| value[k] - bars.lower[0][k]).collect();
    close(
        &column("field MEDIANCI(yield, 90)", "MEDIANCI_yield_90"),
        value,
    );
    close(
        &column("field MEDIANCI(yield, 90)", "MEDIANCI_yield_90_HIGH"),
        &up,
    );
    close(
        &column("field MEDIANCI(yield, 90)", "MEDIANCI_yield_90_LOW"),
        &down,
    );
    // COUNT of the cases of each field, a share of all the cases counted
    let graph = one("GRAPH /BAR(SIMPLE)=COUNT BY field /INTERVAL CI(95).");
    let bars = graph.error_bars.as_ref().expect("bars");
    let value = &graph.series[0].values;
    close(&column("field COUNTCI(95)", "COUNTCI_95"), value);
    let up: Vec<f64> = (0..3).map(|k| value[k] + bars.margins[0][k]).collect();
    let down: Vec<f64> = (0..3).map(|k| value[k] - bars.lower[0][k]).collect();
    close(&column("field COUNTCI(95)", "COUNTCI_95_HIGH"), &up);
    close(&column("field COUNTCI(95)", "COUNTCI_95_LOW"), &down);
}
