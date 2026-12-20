//! Parser tests of IGRAPH.

use super::*;
use crate::test_util::err;

fn igraph(source: &str) -> Igraph {
    let (mut parsed, errors) = parse(source);
    assert!(errors.is_empty(), "{source}: {errors:?}");
    assert_eq!(parsed.len(), 1, "{source}");
    match parsed.remove(0).command {
        Command::Igraph(igraph) => *igraph,
        other => panic!("{other:?}"),
    }
}

#[test]
fn roles_and_a_bar_of_means() {
    let g = igraph(
        "IGRAPH /VIEWNAME='Bars' /X1 = VAR(region) TYPE = CATEGORICAL TITLE='Region' \
         /Y = VAR(sales) TYPE = SCALE (MIN=0 MAX=50) /COLOR = VAR(kind) TYPE = CATEGORICAL \
         LEGEND=ON STACK /COORDINATE = HORIZONTAL /X1LENGTH=3.0 /CHARTLOOK='NONE' \
         /CATORDER VAR(region) (DESCENDING COUNT OMITEMPTY) /BAR(MEAN) KEY=ON SHAPE=RECTANGLE \
         BASELINE=AUTO.",
    );
    assert_eq!(g.viewname.as_deref(), Some("Bars"));
    let x1 = g.x1.unwrap();
    assert_eq!(
        (x1.var, x1.scale, x1.title.as_deref()),
        (IgraphVar::Var("region".into()), Some(false), Some("Region"))
    );
    let y = g.y.unwrap();
    assert_eq!((y.scale, y.max), (Some(true), Some(50.0)));
    assert_eq!(g.color.unwrap().stack, Some(true));
    assert!(g.horizontal);
    assert_eq!(
        g.orders,
        [IgraphOrder {
            variable: "region".into(),
            by: IgraphOrderBy::Count,
            descending: true,
        }]
    );
    assert_eq!(g.elements, [IgraphElement::Bar(Some(GraphFunction::Mean))]);
    assert_eq!(
        g.ignored,
        ["MIN", "X1LENGTH", "CHARTLOOK", "SHAPE", "BASELINE"]
    );
    assert!(g.listwise && !g.report && !g.include);
}

#[test]
fn built_in_dimensions_and_functions_with_numbers() {
    let g = igraph("IGRAPH /X1=VAR(a) /Y=$count /BAR LABEL INSIDE N.");
    assert_eq!(g.y.unwrap().var, IgraphVar::Count);
    assert_eq!(g.elements, [IgraphElement::Bar(None)]);
    let g =
        igraph("IGRAPH /SUMMARYVAR=$pct /COLOR=VAR(a) /PIE START 180 CW SLICE=INSIDE LABEL PCT N.");
    assert_eq!(g.summary_var.unwrap().var, IgraphVar::Pct);
    for (text, function) in [
        ("NGT(5)", GraphFunction::Ngt(5.0)),
        ("PIN(1, 4)", GraphFunction::Pin(1.0, 4.0)),
        ("PTILE(90)", GraphFunction::Ptile(90.0)),
        ("SUM", GraphFunction::Sum),
        ("SUMSQ", GraphFunction::Sumsq),
        ("MED", GraphFunction::Median),
    ] {
        let g = igraph(&format!("IGRAPH /X1=VAR(a) /Y=VAR(b) /LINE ({text})."));
        assert_eq!(g.elements, [IgraphElement::Line(Some(function))], "{text}");
    }
    assert!(err("IGRAPH /Y=VAR(b) /BAR (NIN(5, 1)).").contains("lower bound first"));
}

#[test]
fn element_keywords() {
    let g = igraph(
        "IGRAPH /X1=VAR(a) /Y=VAR(b) /BOX OUTLIERS=OFF EXTREME=ON MEDIAN=ON WHISKER=T \
         CAPWIDTH (45) /ERRORBAR SE(2.0) DIRECTION BOTH CAPSTYLE=NONE.",
    );
    assert_eq!(
        g.elements,
        [
            IgraphElement::Box {
                outliers: false,
                extremes: true
            },
            IgraphElement::ErrorBar(GraphInterval::Se(2.0)),
        ]
    );
    let g = igraph("IGRAPH /X1=VAR(a) /Y=$pct /HISTOGRAM CUM X1INTERVAL WIDTH=5 CURVE=OFF.");
    assert_eq!(
        g.elements,
        [IgraphElement::Histogram {
            cumulative: true,
            curve: false
        }]
    );
    assert_eq!(g.ignored, ["X1INTERVAL"]);
    let g = igraph(
        "IGRAPH /X1=VAR(a) /Y=VAR(b) /POINTLABEL=VAR(id) ALL /SCATTER COINCIDENT=JITTER \
         /FITLINE METHOD=ORIGIN LINEAR LINE=TOTAL MEFFECT SPIKE=OFF.",
    );
    assert_eq!(g.point_label.as_deref(), Some("id"));
    assert_eq!(
        g.elements,
        [
            IgraphElement::Scatter,
            IgraphElement::FitLine {
                method: IgraphFit::Origin,
                total: true,
                groups: true,
                bands: None,
                spike: false,
            }
        ]
    );
    assert!(err("IGRAPH /Y=VAR(b) /ERRORBAR CI(120).").contains("between 0 and 100"));
    err("IGRAPH /Y=VAR(b) /BAR FOO.");
}

#[test]
fn bands_smoothers_reference_lines_and_spikes() {
    let fit = |source: &str| match igraph(source).elements.pop() {
        Some(IgraphElement::FitLine {
            method,
            bands,
            spike,
            ..
        }) => (method, bands, spike),
        other => panic!("{source}: {other:?}"),
    };
    // a level in parentheses, both bands, and spikes to the line
    let (method, bands, spike) = fit("IGRAPH /X1=VAR(a) /Y=VAR(b) /SCATTER \
         /FITLINE METHOD=MEAN INTERVAL(90)=MEAN INDIVIDUAL SPIKE=ON.");
    assert_eq!(method, IgraphFit::Mean);
    assert_eq!(
        bands,
        Some(IgraphBands {
            level: 90.0,
            mean: true,
            individual: true
        })
    );
    assert!(spike);
    // without a level the bands are 95%, without MEAN or INDIVIDUAL those of the mean
    let (_, bands, spike) = fit("IGRAPH /X1=VAR(a) /Y=VAR(b) /SCATTER /FITLINE INTERVAL.");
    assert_eq!(
        bands,
        Some(IgraphBands {
            level: 95.0,
            mean: true,
            individual: false
        })
    );
    assert!(!spike);
    // the smoother's settings before or after the method, the kernel with or without brackets
    let llr = |kernel, constrained, multiplier| IgraphFit::Llr {
        kernel,
        constrained,
        multiplier,
    };
    let (method, ..) = fit("IGRAPH /X1=VAR(a) /Y=VAR(b) /SCATTER \
         /FITLINE BANDWIDTH=CONSTRAINED METHOD=LLR UNIFORM X1MULTIPLIER=0.5.");
    assert_eq!(method, llr(IgraphKernel::Uniform, true, 0.5));
    let (method, ..) = fit(
        "IGRAPH /X1=VAR(a) /Y=VAR(b) /SCATTER /FITLINE METHOD=LLR(EPANECHNIKOV) BANDWIDTH=FAST.",
    );
    assert_eq!(method, llr(IgraphKernel::Epanechnikov, false, 1.0));
    let (method, ..) = fit("IGRAPH /X1=VAR(a) /Y=VAR(b) /SCATTER /FITLINE METHOD=LLR.");
    assert_eq!(method, llr(IgraphKernel::Normal, false, 1.0));
    let g = igraph(
        "IGRAPH /X1=VAR(a) /Y=VAR(b) /SCATTER /FITLINE METHOD=LLR X2MULTIPLIER=3 \
         /REFLINE b -2.5 LABEL=ON COLOR=ON /REFLINE VAR(a) 10 SPIKE=ON STYLE=OFF \
         /SPIKE CENTROID=TOTAL.",
    );
    assert_eq!(
        g.ignored,
        [
            "X2MULTIPLIER",
            "REFLINE COLOR",
            "REFLINE STYLE",
            "CENTROID=TOTAL"
        ]
    );
    assert_eq!(
        g.refline,
        Some(IgraphRefline {
            variable: "a".into(),
            value: 10.0,
            label: false,
            spike: true
        })
    );
    assert_eq!(g.spike, Some(IgraphSpike::Centroid));
    let spike = |to: &str| {
        igraph(&format!(
            "IGRAPH /X1=VAR(a) /Y=VAR(b) /SPIKE {to} /SCATTER."
        ))
        .spike
    };
    assert_eq!(spike("X1"), Some(IgraphSpike::X1));
    assert_eq!(spike("=CORNER"), Some(IgraphSpike::Corner));
    assert_eq!(spike("FLOOR"), Some(IgraphSpike::Floor));
    for (source, says) in [
        ("/FITLINE INTERVAL(101)", "through 100"),
        ("/FITLINE INTERVAL(40)=INDIVIDUAL", "from 50"),
        ("/FITLINE METHOD=LLR INTERVAL", "not with LLR"),
        (
            "/FITLINE X1MULTIPLIER=2",
            "X1MULTIPLIER goes with METHOD=LLR",
        ),
        ("/FITLINE METHOD=LLR X1MULTIPLIER=0", "above 0"),
        ("/FITLINE METHOD=NONE SPIKE=ON", "nothing to go with"),
        ("/SPIKE CENTROID=ALL", "unexpected word ALL"),
        ("/SPIKE MIDDLE", "unexpected word MIDDLE"),
        ("/REFLINE b", "unexpected end of command"),
        ("/REFLINE b 3 WIDTH=ON", "unexpected word WIDTH"),
    ] {
        let message = err(&format!("IGRAPH /X1=VAR(a) /Y=VAR(b) /SCATTER {source}."));
        assert!(message.contains(says), "{source}: {message}");
    }
}

#[test]
fn panels_missing_and_texts() {
    let g = igraph(
        "igraph /x1=var(a) /y=$count /panel var(p) q /missing=variablewise report include \
         /title='One\\nTwo' /subtitle='Sub' /caption='Note' /bar.",
    );
    assert_eq!(g.panel, ["p", "q"]);
    assert!(!g.listwise && g.report && g.include);
    assert_eq!(g.title.as_deref(), Some("One\\nTwo"));
    assert_eq!(
        (g.subtitle.as_deref(), g.caption.as_deref()),
        (Some("Sub"), Some("Note"))
    );
    // an empty IGRAPH parses
    assert!(igraph("IGRAPH.").elements.is_empty());
}
