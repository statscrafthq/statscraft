//! CTABLES on the survey fixtures. The expected numbers agree with the reference program on
//! the same files (see reference_ctables.rs).

use crate::common::fixture;
use statscraft_data::{Dataset, Measure};
use statscraft_engine::{Cell, Engine, Table, format_value};
use statscraft_syntax::parse;

fn run_on(engine: &mut Engine, source: &str) -> Result<Vec<Table>, String> {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut tables = Vec::new();
    for c in &commands {
        tables.extend(engine.execute(&c.command).map_err(|e| e.to_string())?);
    }
    Ok(tables)
}

fn run(file: &str, source: &str) -> Table {
    run_all(file, source).remove(0)
}

fn run_all(file: &str, source: &str) -> Vec<Table> {
    let mut engine = Engine::default();
    let source = format!("GET FILE='{}'.\n{source}", fixture(file));
    run_on(&mut engine, &source).unwrap()
}

fn all_numbers(t: &Table) -> Vec<Vec<Option<f64>>> {
    (0..t.rows.len()).map(|r| numbers(t, r)).collect()
}

// Layers (Command Syntax Reference, CTABLES, TABLE subcommand and the summary functions table;
// Custom Tables manual, "Layers" and "Percentages"): `rows BY columns BY layers` gives a table for
// every layer category, nested layers a table for every combination, stacked layers one for every
// category of each. Within a layer every percentage but TABLEPCT is taken as if the layer were
// the whole table: LAYERPCT is the percentage of the layer, LAYERROWPCT and LAYERCOLPCT run across
// the subtables of the layer. TABLEPCT is of the whole table, all layers together.
const LAYERED: &str = "[COUNT, COLPCT, ROWPCT, SUBTABLEPCT, LAYERPCT, LAYERROWPCT, LAYERCOLPCT]";

#[test]
fn a_layer_is_the_table_of_its_cases() {
    for file in ["survey_basic.sav", "survey_basic_phpwriter.sav"] {
        let layers = run_all(
            file,
            &format!("CTABLES /TABLE q5_2 > gender {LAYERED} BY region BY q5_1."),
        );
        assert_eq!(layers.len(), 2);
        for (k, layer) in layers.iter().enumerate() {
            let alone = run(
                file,
                &format!(
                    "SELECT IF q5_1 = {k}.\nCTABLES /TABLE q5_2 > gender {LAYERED} BY region."
                ),
            );
            assert_eq!(all_numbers(layer), all_numbers(&alone), "{file} layer {k}");
            assert_eq!(
                (&layer.columns, &layer.rows.len()),
                (&alone.columns, &alone.rows.len())
            );
        }
        let label = ["Not selected", "Selected"];
        for (layer, label) in layers.iter().zip(label) {
            assert!(
                layer.title.starts_with("Custom Tables (Q5. "),
                "{}",
                layer.title
            );
            assert!(
                layer.title.ends_with(&format!("Phone: {label})")),
                "{}",
                layer.title
            );
        }
    }
}

#[test]
fn table_percentages_run_over_all_layers_and_a_total_layer_is_the_whole_table() {
    let tables = run_all(
        "survey_basic.sav",
        "CTABLES /TABLE gender [TABLEPCT, LAYERPCT, COLPCT] BY region BY q5_1 > q5_2\n\
         /CATEGORIES VARIABLES=q5_2 TOTAL=YES.",
    );
    // two categories of q5_1 by two of q5_2 and its total
    assert_eq!(tables.len(), 6);
    assert!(
        tables[2].title.ends_with("Email: Total)"),
        "{}",
        tables[2].title
    );
    let sum = |picked: &[usize], column: usize| -> f64 {
        picked
            .iter()
            .flat_map(|&t| (0..3).map(move |r| (t, r)))
            .map(|(t, r)| {
                numbers(&tables[t], r)
                    .iter()
                    .skip(column)
                    .step_by(3)
                    .flatten()
                    .sum::<f64>()
            })
            .sum()
    };
    // TABLEPCT adds up to 100 over the four layers of plain categories, LAYERPCT in each (the
    // cells are rounded to 6 decimals)
    assert!((sum(&[0, 1, 3, 4], 0) - 100.0).abs() < 1e-4);
    for t in [0, 1, 2, 3, 4, 5] {
        assert!((sum(&[t], 1) - 100.0).abs() < 1e-4, "layer {t}");
    }
    // the total of q5_2 within q5_1 = 0 is the layer q5_1 = 0 of a table without q5_2
    let outer = run_all(
        "survey_basic.sav",
        "CTABLES /TABLE gender [TABLEPCT, LAYERPCT, COLPCT] BY region BY q5_1.",
    );
    assert_eq!(all_numbers(&tables[2]), all_numbers(&outer[0]));
    assert_eq!(all_numbers(&tables[5]), all_numbers(&outer[1]));
}

#[test]
fn stacked_layers_and_summaries_in_the_layers() {
    let tables = run_all(
        "survey_basic.sav",
        "CTABLES /TABLE gender BY region BY q5_1 + q5_2.",
    );
    assert_eq!(tables.len(), 4);
    assert!(
        tables[2].title.contains("Email: Not selected"),
        "{}",
        tables[2].title
    );
    // SLABELS POSITION=LAYER: a table for every summary, in the layers' order
    let plain = run(
        "survey_basic.sav",
        "CTABLES /TABLE gender [COUNT, COLPCT] BY region.",
    );
    let tables = run_all(
        "survey_basic.sav",
        "CTABLES /TABLE gender [COUNT, COLPCT] BY region /SLABELS POSITION=LAYER.",
    );
    assert_eq!(tables.len(), 2);
    assert_eq!(tables[1].title, "Custom Tables (Column %)");
    for (s, table) in tables.iter().enumerate() {
        assert_eq!(table.columns.len(), 2 + 5);
        for r in 0..3 {
            let every: Vec<Option<f64>> =
                numbers(&plain, r).into_iter().skip(s).step_by(2).collect();
            assert_eq!(numbers(table, r), every, "summary {s} row {r}");
        }
    }
}

#[test]
fn tests_run_in_every_layer() {
    let tables = run_all(
        "survey_basic.sav",
        "CTABLES /TABLE gender BY region BY q5_1 /SIGTEST TYPE=CHISQUARE.",
    );
    let titles: Vec<&str> = tables.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(titles.len(), 4, "{titles:?}");
    assert!(titles[1].starts_with("Pearson Chi-Square Tests (Q5. "));
    for k in 0..2 {
        let alone = run_all(
            "survey_basic.sav",
            &format!(
                "SELECT IF q5_1 = {k}.\nCTABLES /TABLE gender BY region /SIGTEST TYPE=CHISQUARE."
            ),
        );
        // chi-square, df and significance
        assert_eq!(
            tables[2 * k + 1].rows[0][2..5],
            alone[1].rows[0][2..5],
            "layer {k}"
        );
    }
}

// CLABELS ROWLABELS=OPPOSITE and COLLABELS=OPPOSITE (CLABELS subcommand and Figure 26): the
// categories of the innermost variable of one axis move to the other, where they count as its
// innermost variable, also for the percentages (in Figure 26 the row percentages add up to 100
// across the moved categories). So a moved table holds the numbers of a table that has that
// variable nested innermost on the other axis, crossed with a constant.
#[test]
fn moved_category_labels_count_as_the_innermost_variable_of_the_other_axis() {
    let summaries = "[COUNT, ROWPCT, COLPCT, SUBTABLEPCT, TABLEPCT]";
    let moved = run(
        "survey_basic.sav",
        &format!("CTABLES /TABLE (q5_1 + q5_2) {summaries} BY gender /CLABELS ROWLABELS=OPPOSITE."),
    );
    assert_eq!(moved.rows.len(), 2);
    assert_eq!(
        moved.column_groups[1],
        ["Gender", "Male", "Not selected"],
        "the categories go inside the column categories, outside the summaries"
    );
    for (row, q5) in ["q5_1", "q5_2"].into_iter().enumerate() {
        let nested = run(
            "survey_basic.sav",
            &format!("COMPUTE one = 1.\nCTABLES /TABLE one {summaries} BY gender > {q5}."),
        );
        assert_eq!(numbers(&moved, row), numbers(&nested, 0), "{q5}");
    }

    let moved = run(
        "survey_basic.sav",
        &format!(
            "CTABLES /TABLE gender BY (q5_1 + q5_2) {summaries} /CLABELS COLLABELS=OPPOSITE /SLABELS POSITION=ROW."
        ),
    );
    assert_eq!(moved.columns.len(), moved.row_headers + 2);
    for (column, q5) in ["q5_1", "q5_2"].into_iter().enumerate() {
        let nested = run(
            "survey_basic.sav",
            &format!(
                "COMPUTE one = 1.\nCTABLES /TABLE gender > {q5} BY one {summaries} /SLABELS POSITION=ROW."
            ),
        );
        assert_eq!(moved.rows.len(), nested.rows.len());
        for row in 0..nested.rows.len() {
            assert_eq!(
                numbers(&moved, row)[column],
                numbers(&nested, row)[0],
                "{q5} {row}"
            );
        }
    }
}

// HIDESMALLCOUNTS (Command Syntax Reference, CTABLES): a count below the cutoff shows as "<n",
// one equal to it stays; with weights the weighted value decides. We hide every summary shown in
// the count format (COUNT, VALIDN, TOTALN, RESPONSES and their unweighted forms), and nothing else.
#[test]
fn small_counts_show_as_less_than_the_cutoff() {
    let summaries = "[COUNT, UCOUNT, COLPCT, ROWPCT]";
    for file in ["survey_basic.sav", "survey_basic_phpwriter.sav"] {
        let shown = run(
            file,
            &format!("CTABLES /TABLE gender {summaries} BY region."),
        );
        let hidden = run(
            file,
            &format!("CTABLES /HIDESMALLCOUNTS COUNT=10 /TABLE gender {summaries} BY region."),
        );
        let mut hid = 0;
        for (row, (all, some)) in shown.rows.iter().zip(&hidden.rows).enumerate() {
            for c in shown.row_headers..all.len() {
                let counted = (c - shown.row_headers) % 4 < 2;
                match (&all[c], &some[c]) {
                    (Cell::Number(v), Cell::Text(t)) if counted && *v < 10.0 => {
                        assert_eq!(t, "<10");
                        hid += 1;
                    }
                    (a, b) => assert_eq!(a, b, "{file} row {row} column {c}"),
                }
            }
        }
        assert!(hid > 0, "{file}: some count is small");
    }
}

/// A computed category's count is a count shown in the table, so HIDESMALLCOUNTS hides it as
/// well: otherwise `[1]` would show the hidden count again. Counts by hand: g = 1 has 2 and 1
/// cases in b = 1 and 2, g = 2 has 1 and 5; [2] - [1] is -1 and 4, [1] + [2] is 3 and 6.
#[test]
fn small_counts_stay_hidden_in_computed_categories() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        "DATA LIST FREE / g b.
BEGIN DATA
1 1  1 1  1 2  2 1  2 2  2 2  2 2  2 2  2 2
END DATA.
CTABLES /HIDESMALLCOUNTS COUNT=3
  /PCOMPUTE &a=EXPR([1]) /PCOMPUTE &d=EXPR([2]-[1]) /PCOMPUTE &s=EXPR([1]+[2])
  /TABLE g [COUNT] BY b /CATEGORIES VARIABLES=g [1, 2, &a, &d, &s].",
    )
    .unwrap();
    let t = &tables[0];
    let shown = |r: usize| -> Vec<String> {
        t.rows[r][t.row_headers..]
            .iter()
            .map(|c| match c {
                Cell::Number(n) => n.to_string(),
                Cell::Text(text) => text.clone(),
                other => panic!("not a count: {other:?}"),
            })
            .collect()
    };
    assert_eq!(shown(0), ["<3", "<3"]);
    assert_eq!(shown(1), ["<3", "5"]);
    // the computed rows: [1], [2] - [1], [1] + [2]
    assert_eq!(shown(2), ["<3", "<3"]);
    assert_eq!(shown(3), ["<3", "4"]);
    assert_eq!(shown(4), ["3", "6"]);
}

// Computed categories (Command Syntax Reference, PCOMPUTE and PPROPERTIES): for every summary the
// value of &name is its expression over the same summary of the categories it names; a range
// adds up the listed categories in it, TOTAL is the total. Totals and tests leave computed
// categories out. HIDESOURCECATS=YES hides the categories used, which still count.
#[test]
fn computed_categories_combine_the_summaries_of_their_categories() {
    let data = Dataset::read_sav(fixture("survey_basic.sav")).unwrap();
    let (gender, q1) = (raw(&data, "gender"), raw(&data, "q1_satisfaction"));
    let t = run(
        "survey_basic.sav",
        "CTABLES /PCOMPUTE &top = EXPR([4] + [5])\n\
         /PCOMPUTE &net = EXPR([4 THRU 5] - [1 THRU 2])\n\
         /PCOMPUTE &ratio = EXPR(([5] - [1]) / TOTAL * 100)\n\
         /PPROPERTIES &top LABEL='Top two' FORMAT=COUNT F8.1 COLPCT PCT8.2\n\
         /TABLE q1_satisfaction [COUNT, COLPCT] BY gender\n\
         /CATEGORIES VARIABLES=q1_satisfaction [1, 2, 3, 4, 5, &top, &net, &ratio] TOTAL=YES.",
    );
    let labels: Vec<&str> = t.rows.iter().map(|r| text(&r[1])).collect();
    assert_eq!(
        labels[5..],
        [
            "Top two",
            "[4 THRU 5] - [1 THRU 2]",
            "([5] - [1]) / TOTAL * 100",
            "Total"
        ]
    );
    for g in 0..3 {
        let count = |k: f64| {
            (0..data.case_count())
                .filter(|&i| gender[i] == Some(g as f64 + 1.0) && q1[i] == Some(k))
                .count() as f64
        };
        let total: f64 = (1..=5).map(|k| count(f64::from(k))).sum();
        let pct = |n: f64| ((100.0 * n / total) * 1e6).round() / 1e6;
        let column = |row: usize| numbers(&t, row)[2 * g..2 * g + 2].to_vec();
        let top = count(4.0) + count(5.0);
        assert_eq!(column(5), [Some(top), Some(pct(top))], "gender {g}");
        let net = top - count(1.0) - count(2.0);
        let net_pct = pct(top) - pct(count(1.0)) - pct(count(2.0));
        assert_eq!(column(6)[0], Some(net));
        assert!((column(6)[1].unwrap() - net_pct).abs() < 1e-5);
        // the total counts the categories, not the computed ones
        assert_eq!(column(8)[0], Some(total));
        let ratio = (count(5.0) - count(1.0)) / total * 100.0;
        assert!((column(7)[0].unwrap() - ratio).abs() < 1e-5);
    }
    assert_eq!(
        (t.formats[5][2].as_str(), t.formats[5][3].as_str()),
        ("F8.1", "PCT8.2")
    );
    assert_eq!(t.formats[6][2], "F40.0");

    // beside a scale variable: the difference of the means
    let t = run(
        "survey_basic.sav",
        "CTABLES /PCOMPUTE &d = EXPR([2] - [1]) /TABLE age [MEAN, COUNT] BY gender\n\
         /CATEGORIES VARIABLES=gender [1, 2, &d].",
    );
    let row = numbers(&t, 0);
    assert!((row[4].unwrap() - (row[2].unwrap() - row[0].unwrap())).abs() < 1e-5);
    assert_eq!(row[5], Some(row[3].unwrap() - row[1].unwrap()));
}

#[test]
fn hidden_sources_still_count_and_tests_leave_computed_categories_out() {
    let shown = run(
        "survey_basic.sav",
        "CTABLES /TABLE region BY gender /CATEGORIES VARIABLES=region TOTAL=YES.",
    );
    let t = run(
        "survey_basic.sav",
        "CTABLES /PCOMPUTE &north = EXPR([1] / TOTAL * 100)\n\
         /PPROPERTIES &north LABEL='North share' HIDESOURCECATS=YES\n\
         /TABLE region BY gender /CATEGORIES VARIABLES=region [1, 2, 3, 4, 5, &north] TOTAL=YES.",
    );
    // North and the total are hidden; the share uses them
    let labels: Vec<&str> = t.rows.iter().map(|r| text(&r[1])).collect();
    assert_eq!(labels, ["South", "East", "West", "Central", "North share"]);
    for g in 0..3 {
        let share = numbers(&shown, 0)[g].unwrap() / numbers(&shown, 5)[g].unwrap() * 100.0;
        assert!((numbers(&t, 4)[g].unwrap() - share).abs() < 1e-5);
    }
    let chi_square = |pcompute: &str, item: &str| {
        let tables = run_all(
            "survey_basic.sav",
            &format!(
                "CTABLES {pcompute}/TABLE q1_satisfaction BY gender /SIGTEST TYPE=CHISQUARE\n\
                 /CATEGORIES VARIABLES=q1_satisfaction [1, 2, 3, 4, 5{item}]."
            ),
        );
        format!("{:?}", &tables[1].rows[..])
    };
    assert_eq!(
        chi_square("", ""),
        chi_square("/PCOMPUTE &top = EXPR([4] + [5]) ", ", &top")
    );
}

#[test]
fn computed_category_mistakes_are_named() {
    let mut engine = Engine::default();
    let source = format!("GET FILE='{}'.", fixture("survey_basic.sav"));
    run_on(&mut engine, &source).unwrap();
    for (syntax, message) in [
        (
            "CTABLES /TABLE gender /CATEGORIES VARIABLES=gender [1, 2, &x].",
            "&x is not defined by a /PCOMPUTE subcommand",
        ),
        (
            "CTABLES /PCOMPUTE &x = EXPR([3] - [1]) /TABLE gender /CATEGORIES VARIABLES=gender [1, 2, &x].",
            "the category [3] is not in the explicit category list of gender",
        ),
        (
            "CTABLES /PCOMPUTE &x = EXPR([1] / TOTAL) /TABLE gender /CATEGORIES VARIABLES=gender [1, 2, &x].",
            "TOTAL needs TOTAL=YES for gender",
        ),
        (
            "CTABLES /PCOMPUTE &x = EXPR(['a']) /TABLE gender /CATEGORIES VARIABLES=gender [1, &x].",
            "gender is numeric",
        ),
        (
            "CTABLES /PCOMPUTE &x = EXPR([1]) /PPROPERTIES &x HIDESOURCECATS=YES\n\
             /TABLE gender BY region /CATEGORIES VARIABLES=gender [1, 2, &x] /SIGTEST TYPE=CHISQUARE.",
            "HIDESOURCECATS=YES cannot go with significance tests",
        ),
    ] {
        let e = run_on(&mut engine, syntax).unwrap_err();
        assert!(e.contains(message), "{syntax}: {e}");
    }
}

#[test]
fn moving_labels_needs_the_same_categories_and_no_tests() {
    let mut engine = Engine::default();
    let source = format!("GET FILE='{}'.", fixture("survey_basic.sav"));
    run_on(&mut engine, &source).unwrap();
    let e = run_on(
        &mut engine,
        "CTABLES /TABLE q5_1 + region /CLABELS ROWLABELS=OPPOSITE.",
    )
    .unwrap_err();
    assert!(
        e.contains("q5_1 and region have different categories"),
        "{e}"
    );
    let e = run_on(
        &mut engine,
        "CTABLES /TABLE q5_1 + q5_2 BY gender /CLABELS ROWLABELS=OPPOSITE /SIGTEST TYPE=CHISQUARE.",
    )
    .unwrap_err();
    assert!(
        e.contains("not available when category labels are moved"),
        "{e}"
    );
}

fn text(cell: &Cell) -> &str {
    match cell {
        Cell::Text(t) => t,
        other => panic!("not text: {other:?}"),
    }
}

/// The numbers of one row, rounded to 6 decimals; None for an empty cell.
fn numbers(t: &Table, row: usize) -> Vec<Option<f64>> {
    t.rows[row][t.row_headers..]
        .iter()
        .map(|c| match c {
            Cell::Number(n) => Some((n * 1e6).round() / 1e6),
            // FORMAT MISSING: a statistic that cannot be computed shows a period
            Cell::Empty => None,
            Cell::Text(t) if t == "." => None,
            other => panic!("not a number: {other:?}"),
        })
        .collect()
}

#[test]
fn one_way_counts() {
    let t = run("survey_basic.sav", "CTABLES /TABLE gender.");
    assert_eq!(t.title, "Custom Tables");
    assert_eq!(t.row_headers, 2);
    assert_eq!(t.columns, ["", "", "Count"]);
    let labels: Vec<&str> = t.rows.iter().map(|r| text(&r[1])).collect();
    assert_eq!(
        labels,
        ["Male", "Female", "Other or prefer to self-describe"]
    );
    assert_eq!(text(&t.rows[2][0]), "Gender");
    let counts: Vec<Option<f64>> = (0..3).flat_map(|r| numbers(&t, r)).collect();
    assert_eq!(counts, [Some(106.0), Some(88.0), Some(6.0)]);
    assert_eq!(t.formats[0][2], "F40.0");
}

#[test]
fn two_way_counts_with_header_levels() {
    let t = run("survey_basic.sav", "CTABLES /TABLE gender BY region.");
    assert_eq!(t.columns.len(), 7);
    assert_eq!(t.columns[2], "Count");
    assert_eq!(t.column_groups[2], ["Region of residence", "North"]);
    assert_eq!(t.column_groups[6], ["Region of residence", "Central"]);
    assert_eq!(numbers(&t, 0), [23.0, 23.0, 15.0, 27.0, 18.0].map(Some));
    // an empty labelled category shows zero
    assert_eq!(numbers(&t, 2), [0.0, 1.0, 2.0, 0.0, 3.0].map(Some));
}

#[test]
fn nesting_and_stacking() {
    let t = run("survey_basic.sav", "CTABLES /TABLE gender > region.");
    assert_eq!((t.row_headers, t.rows.len()), (4, 15));
    let labels: Vec<&str> = t.rows[5][..4].iter().map(text).collect();
    assert_eq!(labels, ["Gender", "Female", "Region of residence", "North"]);
    assert_eq!(numbers(&t, 5), [Some(11.0)]);

    let t = run("survey_basic.sav", "CTABLES /TABLE gender + region.");
    assert_eq!((t.row_headers, t.rows.len()), (2, 8));
    assert_eq!(text(&t.rows[3][0]), "Region of residence");
    assert_eq!(numbers(&t, 3), [Some(34.0)]);
}

#[test]
fn totals_and_percentages() {
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE gender [COUNT, COLPCT.COUNT, ROWPCT.COUNT] BY region\n\
         /CATEGORIES VARIABLES=gender region TOTAL=YES.",
    );
    assert_eq!(t.rows.len(), 4);
    assert_eq!(text(&t.rows[3][1]), "Total");
    assert_eq!(t.column_groups.last().unwrap()[1], "Total");
    // Male: North count, column %, row %, ..., Total count, column %, row %. A total column has
    // column percentages and a total row has row percentages (the manual's Figure 25 shows the
    // column percentages of a Total column): their base is every category of the totaled
    // variable.
    let male = numbers(&t, 0);
    assert_eq!(&male[..3], [Some(23.0), Some(67.647059), Some(21.698113)]);
    assert_eq!(&male[15..], [Some(106.0), Some(53.0), Some(100.0)]);
    let total = numbers(&t, 3);
    assert_eq!(&total[..3], [Some(34.0), Some(100.0), Some(17.0)]);
    assert_eq!(&total[15..], [Some(200.0), Some(100.0), Some(100.0)]);
    assert_eq!(total[15], Some(200.0));
    assert_eq!(t.formats[0][3], "PCT40.1");
    assert_eq!(format_value(67.647059, &t.formats[0][3], false), "67.6%");
}

#[test]
fn missing_categories_and_valid_percentages() {
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE q1_satisfaction [COUNT, COLPCT.COUNT, COLPCT.VALIDN] BY gender\n\
         /CATEGORIES VARIABLES=q1_satisfaction MISSING=INCLUDE TOTAL=YES.",
    );
    assert_eq!(text(&t.rows[5][1]), "Don't know");
    let male: Vec<Option<f64>> = (0..8).map(|r| numbers(&t, r)[1]).collect();
    assert_eq!(male[0], Some(4.716981));
    // the valid percentage leaves out the user-missing categories
    assert_eq!(numbers(&t, 0)[2], Some(5.208333));
    assert_eq!(numbers(&t, 5)[2], Some(0.0));
    assert_eq!(numbers(&t, 7)[..3], [Some(106.0), Some(100.0), Some(100.0)]);
}

#[test]
fn scale_summary_by_category() {
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE monthly_spend [MEAN, MEDIAN, VALIDN, MISSING, COUNT] BY region.",
    );
    assert_eq!(t.row_headers, 1);
    assert_eq!(text(&t.rows[0][0]), "Average monthly spend (EUR)");
    let north = &numbers(&t, 0)[..5];
    assert_eq!(
        north[1..],
        [Some(190.38), Some(30.0), Some(4.0), Some(34.0)]
    );
    assert_eq!(
        format_value(north[0].unwrap(), &t.formats[0][1], false),
        "191.14"
    );
    assert_eq!(t.formats[0][1], "F8.2");

    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE age [MEAN, STDDEV, MODE] BY gender.",
    );
    assert_eq!(
        numbers(&t, 0)[..3],
        [Some(51.311321), Some(19.770282), Some(73.0)]
    );
    // a statistic in the variable's format, F3.0
    assert_eq!(format_value(51.311321, &t.formats[0][1], false), "51");
}

#[test]
fn stacked_scale_variables_share_summary_columns() {
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE age [MEAN, COUNT] + monthly_spend [MEAN F8.1, VALIDN] BY gender.",
    );
    let leaves: Vec<&str> = t.columns[1..4].iter().map(String::as_str).collect();
    assert_eq!(leaves, ["Mean", "Count", "Valid N"]);
    assert_eq!(numbers(&t, 0)[..3], [Some(51.311321), Some(106.0), None]);
    assert_eq!(numbers(&t, 1)[1..3], [None, Some(97.0)]);
    assert_eq!(
        (t.formats[0][1].as_str(), t.formats[1][1].as_str()),
        ("F3.0", "F8.1")
    );
}

// The weighted counts equal those of FREQUENCIES on the same file, which agree with the reference
// program: Male 132.3074, Female 119.3866, Other 8.2401. Case weights are not rounded.
#[test]
fn weighted_counts_use_the_case_weights_as_they_are() {
    let t = run(
        "survey_basic_phpwriter.sav",
        "CTABLES /TABLE gender [COUNT, UCOUNT].",
    );
    let close = |got: Option<f64>, want: f64| (got.unwrap() - want).abs() < 5e-5;
    for (row, (weighted, cases)) in [(132.3074, 106.0), (119.3866, 88.0), (8.2401, 6.0)]
        .into_iter()
        .enumerate()
    {
        let cells = numbers(&t, row);
        assert!(close(cells[0], weighted), "{cells:?}");
        assert_eq!(cells[1], Some(cases));
    }

    // weighted mean and median differ from the unweighted ones
    let t = run(
        "survey_basic_phpwriter.sav",
        "CTABLES /TABLE age [MEAN, UMEAN, VALIDN, UVALIDN] BY gender.",
    );
    let cells = numbers(&t, 0);
    assert!(close(cells[2], 132.3074), "{cells:?}");
    assert_eq!(cells[3], Some(106.0));
    assert_ne!(cells[0], cells[1]);
}

#[test]
fn titles_and_explicit_categories() {
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE region /CATEGORIES VARIABLES=region [3, 1, 5] TOTAL=YES\n\
         /TITLES TITLE='Regions' CAPTION='Three of five' CORNER='Base: all'.",
    );
    assert_eq!(t.title, "Regions");
    assert_eq!(t.caption.as_deref(), Some("Three of five"));
    assert_eq!(t.columns[0], "Base: all");
    let labels: Vec<&str> = t.rows.iter().map(|r| text(&r[1])).collect();
    assert_eq!(labels, ["East", "North", "Central", "Total"]);
    assert_eq!(numbers(&t, 3), [Some(110.0)]);
}

// Summary formats (Command Syntax Reference, CTABLES, "Formats for Summaries"): NEGPAREN puts
// parentheses around negative numbers, NEQUAL writes "N=" before the number, PAREN puts every
// number in parentheses and PCTPAREN adds a percent sign inside them. DOT swaps the roles of
// period and comma, N fills the width with leading zeros, E writes scientific notation.
#[test]
fn summary_formats_of_the_ctables_kind() {
    let t = run(
        "survey_basic.sav",
        "COMPUTE neg = age - 50.\n\
         CTABLES /TABLE neg [S][MEAN NEGPAREN9.2, SUM PAREN9.1, VALIDN NEQUAL5, MINIMUM PCTPAREN9.1] BY gender.",
    );
    let shown = |t: &Table, r: usize| -> Vec<String> {
        (t.row_headers..t.rows[r].len())
            .map(|c| match &t.rows[r][c] {
                Cell::Number(n) => format_value(*n, &t.formats[r][c], false),
                Cell::Empty => String::new(),
                other => text(other).to_string(),
            })
            .collect()
    };
    // male mean age 51.31 (106 cases), female 50.43, other 48.67 (minimum 34)
    assert_eq!(shown(&t, 0)[..4], ["1.31", "(139.0)", "N=106", "(-32.0%)"]);
    assert_eq!(shown(&t, 0)[8..], ["(1.33)", "(-8.0)", "N=6", "(-16.0%)"]);
    let tables = run_all(
        "survey_basic.sav",
        "CTABLES /TABLE monthly_spend [SUM DOT12.1, VALIDN N5, MEAN E10.3] BY gender\n\
         /PCOMPUTE &mf=EXPR([1] + [2]) /PPROPERTIES &mf FORMAT=COUNT NEQUAL6 COLPCT PCTPAREN8.1\n\
         /TABLE gender [COUNT, COLPCT] /CATEGORIES VARIABLES=gender [1, 2, &mf, 3].",
    );
    assert_eq!(
        shown(&tables[0], 0),
        [
            "16.978,8",
            "00097",
            "1.750E+002",
            "15.702,2",
            "00078",
            "2.013E+002",
            "1.242,3",
            "00006",
            "2.070E+002"
        ]
    );
    assert_eq!(shown(&tables[1], 2), ["N=194", "(97.0%)"]);
    // a summary given twice is two columns, each in its own format
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE gender [COUNT NEQUAL5, COUNT PAREN6] + region [COUNT].",
    );
    assert_eq!(t.columns[2..], ["Count", "Count"]);
    assert_eq!(shown(&t, 0), ["N=106", "(106)"]);
    assert_eq!(shown(&t, 3)[0], "34");
}

// TITLES symbols (Command Syntax Reference, CTABLES, TITLES subcommand): )DATE is today's date,
// )TIME the time, )TABLE the table expression without levels and summaries, with variable labels
// for names. Only upper case is a symbol.
#[test]
fn title_symbols_stand_for_the_date_the_time_and_the_table() {
    let t = run(
        "survey_basic.sav",
        "CTABLES /VLABELS VARIABLES=gender DISPLAY=NAME\n\
         /TABLE (gender + plan) > age [S][MEAN F8.1] BY region [C] BY q5_1\n\
         /TITLES TITLE=')TABLE' CAPTION='At )TIME on )DATE' ')table' CORNER='k )TABLE'.",
    );
    let expression = "(Gender + Current subscription plan) > Age in years BY Region of residence \
                      BY Q5. Which of these channels have you used to contact us? Phone";
    assert!(
        t.title.starts_with(&format!("{expression} (")),
        "{}",
        t.title
    );
    assert_eq!(t.column_groups[0][0], format!("k {expression}"));
    let caption = t.caption.unwrap();
    let (stamp, rest) = caption.split_once('\n').unwrap();
    assert_eq!(rest, ")table");
    let shape: String = stamp
        .chars()
        .map(|c| if c.is_ascii_digit() { '9' } else { c })
        .collect();
    assert_eq!(shape, "At 99:99:99 on 9999-99-99");

    // empty axes keep their BY; a stack inside a nest gets parentheses, a nest in a stack none
    for (table, expected) in [
        ("BY region", "BY Region of residence"),
        ("gender BY BY region", "Gender BY BY Region of residence"),
        (
            "gender > age + region",
            "Gender > Age in years + Region of residence",
        ),
        (
            "gender > (age + region)",
            "Gender > (Age in years + Region of residence)",
        ),
    ] {
        let t = run(
            "survey_basic.sav",
            &format!("CTABLES /TABLE {table} /TITLES TITLE=')TABLE'."),
        );
        assert!(t.title.starts_with(expected), "{table}: {}", t.title);
    }
}

#[test]
fn an_unknown_level_is_guessed_from_the_values() {
    let mut data = Dataset::read_sav(fixture("survey_basic.sav")).unwrap();
    data.set_measure("region", Measure::Unknown).unwrap();
    data.set_measure("age", Measure::Unknown).unwrap();
    let mut engine = Engine::with_dataset(Some(data));
    let t = run_on(&mut engine, "CTABLES /TABLE region + age.")
        .unwrap()
        .remove(0);
    // region has five whole values and is categorical, age has many and is scale
    assert_eq!(t.rows.len(), 6);
    assert_eq!(t.columns[2..], ["Count", "Mean"]);
}

#[test]
fn errors_name_the_variable_and_the_fix() {
    let mut engine = Engine::default();
    let load = format!("GET FILE='{}'.\n", fixture("survey_basic.sav"));
    let mut fails = |syntax: &str| run_on(&mut engine, &format!("{load}{syntax}")).unwrap_err();
    let e = fails("CTABLES /TABLE gender [MEAN] BY region.");
    assert!(
        e.contains("MEAN applies only to scale variables") && e.contains("gender [S]"),
        "{e}"
    );
    let e = fails("CTABLES /TABLE nope BY region.");
    assert!(e.contains("unknown variable nope"), "{e}");
    let e = fails("CTABLES /TABLE age > monthly_spend.");
    assert!(e.contains("stack them with +"), "{e}");
    let e = fails("CTABLES /TABLE plan [S].");
    assert!(e.contains("string variable"), "{e}");
}

#[test]
fn percentiles_use_the_averaged_empirical_distribution() {
    // values 1 to 4: a percentile that falls on a whole case is the mean of two neighbours
    let t = run(
        "survey_basic.sav",
        "SELECT IF resp_id <= 1004.\nCOMPUTE x = resp_id - 1000.\n\
         CTABLES /TABLE x [S] [PTILE 25, PTILE 30, MEDIAN, PTILE 75, PTILE 100].",
    );
    assert_eq!(numbers(&t, 0), [1.5, 2.0, 2.5, 3.5, 4.0].map(Some));

    // weights 1, 1 and 0.5: the median is at 1.25 of 2.5, inside the second value
    let t = run(
        "survey_basic.sav",
        "SELECT IF resp_id <= 1003.\nCOMPUTE x = resp_id - 1000.\nCOMPUTE w = 1.\n\
         IF (x = 3) w = 0.5.\nWEIGHT BY w.\nCTABLES /TABLE x [S] [MEDIAN, PTILE 40].",
    );
    assert_eq!(numbers(&t, 0), [2.0, 1.5].map(Some));
}

#[test]
fn a_case_without_weight_is_left_out_also_unweighted() {
    let t = run(
        "survey_basic.sav",
        "COMPUTE w = 1.\nIF (gender = 1) w = 0.\nWEIGHT BY w.\nCTABLES /TABLE gender [COUNT, UCOUNT].",
    );
    assert_eq!(numbers(&t, 0), [0.0, 0.0].map(Some));
    assert_eq!(numbers(&t, 1), [88.0, 88.0].map(Some));
}

#[test]
fn a_count_without_cases_is_zero_also_beside_a_scale_variable() {
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE gender > monthly_spend [MEAN, COUNT] BY region.",
    );
    // nobody of the third gender lives in the North: no mean, a count of 0
    assert_eq!(numbers(&t, 2)[..2], [None, Some(0.0)]);
    let t = run(
        "survey_basic.sav",
        "CTABLES /FORMAT EMPTY=BLANK /TABLE gender > monthly_spend [MEAN, COUNT] BY region.",
    );
    assert_eq!(numbers(&t, 2)[..2], [None, None]);
}

#[test]
fn the_level_of_new_variables_follows_the_default_rules() {
    let t = run(
        "survey_basic.sav",
        "COMPUTE small = region.\nCOMPUTE big = region + 10.\nCOMPUTE day = region.\n\
         FORMATS day (DATE11).\nCTABLES /TABLE small + big + day.",
    );
    // few whole numbers are categorical, unless none is below 10 or the format is a date
    assert_eq!(t.rows.len(), 7);
    assert_eq!(t.columns[2..], ["Count", "Mean"]);
}

#[test]
fn a_value_named_twice_takes_its_last_place() {
    let labels =
        |t: &Table| -> Vec<String> { t.rows.iter().map(|r| text(&r[1]).to_string()).collect() };
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE region /CATEGORIES VARIABLES=region [1, 3, 1].",
    );
    assert_eq!(labels(&t), ["East", "North"]);
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE region /CATEGORIES VARIABLES=region [3, 1 THRU 5].",
    );
    let labels = labels(&t);
    assert_eq!(labels.len(), 5);
    assert_eq!((labels[0].as_str(), labels[2].as_str()), ("North", "East"));
}

// The total of a variable is the area of all its categories, so the Total block of an outer
// variable holds the same numbers as the table without that variable, percentages included.
#[test]
fn the_total_of_an_outer_variable_is_the_table_without_it() {
    let summaries = "[COUNT, COLPCT, ROWPCT, SUBTABLEPCT, TABLEPCT, LAYERCOLPCT]";
    let nested = run(
        "survey_basic.sav",
        &format!(
            "CTABLES /TABLE region > gender {summaries} BY q5_1\n\
             /CATEGORIES VARIABLES=region q5_1 TOTAL=YES."
        ),
    );
    let flat = run(
        "survey_basic.sav",
        &format!("CTABLES /TABLE gender {summaries} BY q5_1 /CATEGORIES VARIABLES=q5_1 TOTAL=YES."),
    );
    assert_eq!(nested.rows.len(), 18);
    for g in 0..3 {
        assert_eq!(numbers(&nested, 15 + g), numbers(&flat, g), "gender {g}");
    }
}

/// The raw values of a numeric variable; None for system-missing, user-missing codes kept.
fn raw(data: &Dataset, name: &str) -> Vec<Option<f64>> {
    data.variable(name)
        .unwrap()
        .numeric()
        .unwrap()
        .iter()
        .collect()
}

fn percent(part: usize, whole: usize) -> Option<f64> {
    Some((100.0 * part as f64 / whole as f64 * 1e6).round() / 1e6)
}

// Missing values in summaries (Command Syntax Reference, CTABLES, Table 31, page 491): a case whose
// value is user-missing and not shown, or system-missing, counts in TOTALN and the .TOTALN
// percentages but not in COUNT; a case whose valid value an explicit list leaves out is not in the
// table at all, not even in TOTALN.
#[test]
fn hidden_missing_values_count_in_totaln_but_values_left_out_do_not() {
    let data = Dataset::read_sav(fixture("survey_basic.sav")).unwrap();
    let (gender, q1) = (raw(&data, "gender"), raw(&data, "q1_satisfaction"));
    let n = data.case_count();
    let count = |f: &dyn Fn(usize) -> bool| (0..n).filter(|&i| f(i)).count();
    let shown = |i: usize| q1[i].is_some_and(|v| v <= 3.0);
    let in_table = |i: usize| shown(i) || q1[i].is_some_and(|v| v >= 98.0);
    assert!(
        count(&|i| in_table(i) && !shown(i)) > 0,
        "the fixture has hidden missing values"
    );

    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE q1_satisfaction [COUNT, COLPCT, COLPCT.TOTALN, TABLEPCT.TOTALN] BY gender\n\
         /CATEGORIES VARIABLES=q1_satisfaction [1, 2, 3] TOTAL=YES.",
    );
    let all = count(&in_table);
    for (row, k) in [1.0, 2.0, 3.0].into_iter().enumerate() {
        for g in 0..3 {
            let is_g = |i: usize| gender[i] == Some(g as f64 + 1.0);
            let cell = count(&|i| is_g(i) && q1[i] == Some(k));
            let expected = [
                Some(cell as f64),
                percent(cell, count(&|i| is_g(i) && shown(i))),
                percent(cell, count(&|i| is_g(i) && in_table(i))),
                percent(cell, all),
            ];
            assert_eq!(
                numbers(&t, row)[g * 4..g * 4 + 4],
                expected,
                "row {row} gender {g}"
            );
        }
    }
    // the total row counts the shown values; its Total N, the base of the .TOTALN
    // percentages, holds the hidden missing ones as well
    for g in 0..3 {
        let is_g = |i: usize| gender[i] == Some(g as f64 + 1.0);
        let (valid, total) = (
            count(&|i| is_g(i) && shown(i)),
            count(&|i| is_g(i) && in_table(i)),
        );
        let expected = [
            Some(valid as f64),
            Some(100.0),
            Some(100.0),
            percent(total, all),
        ];
        assert_eq!(
            numbers(&t, 3)[g * 4..g * 4 + 4],
            expected,
            "total, gender {g}"
        );
    }

    // TOTALN of a scale variable in the total of the categorical variable
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE age [COUNT, TOTALN, VALIDN] BY q1_satisfaction\n\
         /CATEGORIES VARIABLES=q1_satisfaction [1, 2, 3] TOTAL=YES.",
    );
    let (valid, total) = (count(&shown) as f64, all as f64);
    assert_eq!(numbers(&t, 0)[9..], [Some(valid), Some(total), Some(valid)]);

    // system-missing values of a categorical variable in the columns count in the row's TOTALN
    let q6 = raw(&data, "q6_mention1");
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE gender [COUNT, ROWPCT.TOTALN] BY q6_mention1 [C]\n\
         /CATEGORIES VARIABLES=q6_mention1 TOTAL=YES.",
    );
    for g in 0..3 {
        let is_g = |i: usize| gender[i] == Some(g as f64 + 1.0);
        let row = numbers(&t, g);
        for k in 0..6 {
            let cell = count(&|i| is_g(i) && q6[i] == Some(k as f64 + 1.0));
            assert_eq!(
                row[k * 2 + 1],
                percent(cell, count(&is_g)),
                "gender {g} q6 {k}"
            );
        }
        let valid = count(&|i| is_g(i) && q6[i].is_some());
        assert_eq!(row[12..], [Some(valid as f64), Some(100.0)]);
    }
}

// Effective base weights (Command Syntax Reference, CTABLES, WEIGHT subcommand, page 504, and the
// E functions, pages 486-488; Algorithms, CTABLES, "Weights" and the effective base of a
// category, e = w^2 / q with q the sum of squared weights): /WEIGHT VARIABLE weights every
// summary instead of the WEIGHT command's variable. ECOUNT, EVALIDN and ETOTALN are the
// effective bases of COUNT, VALIDN and TOTALN; without /WEIGHT they equal those. SEMEAN uses the
// variance adjusted to the effective base, over the effective base.
#[test]
fn effective_base_summaries_from_the_raw_weights() {
    let file = "survey_basic.sav";
    let data = Dataset::read_sav(fixture(file)).unwrap();
    let (gender, region, weight) = (
        raw(&data, "gender"),
        raw(&data, "region"),
        raw(&data, "weight"),
    );
    let q2 = data.variable("q2_recommend").unwrap();
    let recommend: Vec<Option<f64>> = raw(&data, "q2_recommend")
        .into_iter()
        .map(|v| v.filter(|v| !q2.is_user_missing(*v)))
        .collect();
    let n = data.case_count();
    let w = |i: usize| weight[i].filter(|w| *w > 0.0);
    let round = |x: f64| Some((x * 1e6).round() / 1e6);
    let t = run(
        file,
        "CTABLES /WEIGHT VARIABLE=weight /TABLE gender [COUNT, ECOUNT, UCOUNT] BY region.",
    );
    for g in 0..3 {
        for r in 0..5 {
            let cell: Vec<f64> = (0..n)
                .filter(|&i| gender[i] == Some(g as f64 + 1.0) && region[i] == Some(r as f64 + 1.0))
                .filter_map(w)
                .collect();
            let sum: f64 = cell.iter().sum();
            let squares: f64 = cell.iter().map(|w| w * w).sum();
            let e = if squares > 0.0 {
                sum * sum / squares
            } else {
                0.0
            };
            assert_eq!(
                numbers(&t, g)[r * 3..r * 3 + 3],
                [round(sum), round(e), Some(cell.len() as f64)],
                "gender {g} region {r}"
            );
        }
    }
    // /WEIGHT takes the place of the WEIGHT command's variable
    let replaced = run(
        file,
        "WEIGHT BY age.\nCTABLES /WEIGHT VARIABLE=weight /TABLE gender [COUNT, ECOUNT, UCOUNT] BY region.",
    );
    assert_eq!(all_numbers(&replaced), all_numbers(&t));
    // without /WEIGHT the E functions are the plain ones, weighted by the WEIGHT command
    let plain = run(
        file,
        "WEIGHT BY weight.\nCTABLES /TABLE q2_recommend [COUNT, ECOUNT, VALIDN, EVALIDN, TOTALN, ETOTALN] BY gender.",
    );
    for g in 0..3 {
        let row = numbers(&plain, 0);
        let k = g * 6;
        assert_eq!(
            (row[k + 1], row[k + 3], row[k + 5]),
            (row[k], row[k + 2], row[k + 4])
        );
    }

    let s = run(
        file,
        "CTABLES /WEIGHT VARIABLE=weight\n\
         /TABLE q2_recommend [MEAN, SEMEAN, VALIDN, EVALIDN, ETOTALN, ECOUNT] BY gender.",
    );
    for g in 0..3 {
        let is_g = |i: usize| gender[i] == Some(g as f64 + 1.0) && w(i).is_some();
        let all: Vec<f64> = (0..n).filter(|&i| is_g(i)).filter_map(w).collect();
        let valid: Vec<(f64, f64)> = (0..n)
            .filter(|&i| is_g(i))
            .filter_map(|i| Some((recommend[i]?, w(i)?)))
            .collect();
        let base = |ws: &[f64]| {
            let sum: f64 = ws.iter().sum();
            sum * sum / ws.iter().map(|w| w * w).sum::<f64>()
        };
        let weights: Vec<f64> = valid.iter().map(|v| v.1).collect();
        let total: f64 = weights.iter().sum();
        let mean = valid.iter().map(|(x, w)| x * w).sum::<f64>() / total;
        let deviations: f64 = valid.iter().map(|(x, w)| w * (x - mean).powi(2)).sum();
        let e = base(&weights);
        let semean = (deviations / (total - total / e) / e).sqrt();
        let row = numbers(&s, 0);
        let got = &row[g * 6..g * 6 + 6];
        assert!((got[0].unwrap() - mean).abs() < 1e-5, "{got:?} {mean}");
        assert!((got[1].unwrap() - semean).abs() < 1e-5, "{got:?} {semean}");
        assert_eq!(got[2], round(total));
        assert_eq!(got[3], round(e));
        assert_eq!(got[4], round(base(&all)));
        assert_eq!(got[5], round(base(&all)));
        assert!(all.len() > valid.len(), "the fixture has missing values");
    }

    // unit weights: every effective base is the number of cases
    let ones = run(
        file,
        "COMPUTE one = 1.\nCTABLES /WEIGHT VARIABLE=one /TABLE gender [ECOUNT, UCOUNT] BY region.",
    );
    for g in 0..3 {
        let row = numbers(&ones, g);
        for r in 0..5 {
            assert_eq!(row[r * 2], row[r * 2 + 1]);
        }
    }
    let e = run_on(
        &mut Engine::default(),
        &format!(
            "GET FILE='{}'.\nCTABLES /WEIGHT VARIABLE=plan /TABLE gender.",
            fixture(file)
        ),
    )
    .unwrap_err();
    assert!(e.contains("must be numeric"), "{e}");
}

// CLABELS ROWLABELS=LAYER and COLLABELS=LAYER (CLABELS subcommand, page 492): the categories of
// the innermost row (column) variable become layers. The moved variable then counts as a layer
// variable, so every layer is the table of its category, as when the variable stands in the
// layers itself; the reference program agrees on the first layer (reference_ctables.rs).
#[test]
fn category_labels_moved_to_the_layers_are_layers_of_their_own() {
    let file = "survey_basic.sav";
    let summaries = "[COUNT, COLPCT, ROWPCT, TABLEPCT]";
    let moved = run_all(
        file,
        &format!("CTABLES /TABLE gender {summaries} BY region /CLABELS ROWLABELS=LAYER."),
    );
    let layered = run_all(
        file,
        &format!("CTABLES /TABLE BY region {summaries} BY gender."),
    );
    assert_eq!(moved.len(), 3);
    for (m, l) in moved.iter().zip(&layered) {
        assert_eq!(all_numbers(m), all_numbers(l));
        assert_eq!(m.title, l.title);
        assert_eq!(m.rows.len(), 1);
    }
    assert_eq!(moved[1].title, "Custom Tables (Gender: Female)");

    let moved = run_all(
        file,
        &format!("CTABLES /TABLE gender BY region {summaries} /CLABELS COLLABELS=LAYER."),
    );
    let layered = run_all(
        file,
        &format!("CTABLES /TABLE gender {summaries} BY BY region."),
    );
    assert_eq!(moved.len(), 5);
    for (m, l) in moved.iter().zip(&layered) {
        assert_eq!(all_numbers(m), all_numbers(l));
        assert_eq!(m.title, l.title);
    }

    // stacked variables with the same categories share the layers, named by the category
    let stacked = run_all(
        file,
        "CTABLES /TABLE q5_1 + q5_2 [COUNT] BY gender /CLABELS ROWLABELS=LAYER.",
    );
    let plain = run(file, "CTABLES /TABLE q5_1 + q5_2 [COUNT] BY gender.");
    assert_eq!(stacked.len(), 2);
    assert_eq!(stacked[0].title, "Custom Tables (Not selected)");
    for (k, layer) in stacked.iter().enumerate() {
        assert_eq!(layer.rows.len(), 2);
        // q5_1's and q5_2's rows of category k in the plain table
        assert_eq!(numbers(layer, 0), numbers(&plain, k));
        assert_eq!(numbers(layer, 1), numbers(&plain, 2 + k));
    }
}

// An empty row axis (TABLE subcommand, Figure 28: /TABLE BY HAPPY): the categories and their
// summaries are in the columns, in one row without a row label.
#[test]
fn a_table_without_rows_has_its_categories_in_the_columns() {
    let file = "survey_basic.sav";
    let across = run(file, "CTABLES /TABLE BY region [COUNT, ROWPCT].");
    let down = run(file, "CTABLES /TABLE region [COUNT, COLPCT].");
    assert_eq!(across.row_headers, 0);
    assert_eq!(across.rows.len(), 1);
    let flat: Vec<Option<f64>> = all_numbers(&down).into_iter().flatten().collect();
    assert_eq!(numbers(&across, 0), flat);
    // with layers only, a single cell per layer
    let layers = run_all(file, "CTABLES /TABLE BY BY region.");
    assert_eq!(layers.len(), 5);
    let counts: Vec<Option<f64>> = layers.iter().flat_map(|t| numbers(t, 0)).collect();
    let column: Vec<Option<f64>> = all_numbers(&down).iter().map(|r| r[0]).collect();
    assert_eq!(counts, column);
}

// SMISSING LISTWISE (SMISSING subcommand, page 503): within a table, a case missing on one scale
// variable is missing on all of them, so their summaries rest on the same cases. A table here is
// what the manual's example makes of it: the sections with the same categorical variables. A
// case so left out still counts in COUNT and TOTALN, as a missing value does.
#[test]
fn listwise_missing_values_leave_a_case_out_of_every_scale_variable() {
    let file = "survey_basic.sav";
    let data = Dataset::read_sav(fixture(file)).unwrap();
    let valid = |name: &str| -> Vec<Option<f64>> {
        let variable = data.variable(name).unwrap();
        raw(&data, name)
            .into_iter()
            .map(|v| v.filter(|v| !variable.is_user_missing(*v)))
            .collect()
    };
    let (spend, recommend, gender) = (
        valid("monthly_spend"),
        valid("q2_recommend"),
        raw(&data, "gender"),
    );
    let n = data.case_count();
    let summaries = "[MEAN F12.6, VALIDN, COUNT, MISSING]";
    let t = run(
        file,
        &format!(
            "CTABLES /SMISSING LISTWISE /TABLE (monthly_spend + q2_recommend) {summaries} BY gender."
        ),
    );
    let both = |i: usize| spend[i].is_some() && recommend[i].is_some();
    assert!((0..n).any(|i| spend[i].is_some() != recommend[i].is_some()));
    for (row, values) in [&spend, &recommend].into_iter().enumerate() {
        for g in 0..3 {
            let members: Vec<usize> = (0..n)
                .filter(|&i| gender[i] == Some(g as f64 + 1.0))
                .collect();
            let kept: Vec<f64> = members
                .iter()
                .filter(|&&i| both(i))
                .map(|&i| values[i].unwrap())
                .collect();
            let mean = kept.iter().sum::<f64>() / kept.len() as f64;
            let got = &numbers(&t, row)[g * 4..g * 4 + 4];
            assert!((got[0].unwrap() - mean).abs() < 1e-6, "{got:?} {mean}");
            let (count, valid) = (members.len() as f64, kept.len() as f64);
            assert_eq!(got[1..], [Some(valid), Some(count), Some(count - valid)]);
        }
    }
    // a section with other categorical variables is a table of its own: q2_recommend nested in
    // region keeps every case valid on it, as without LISTWISE
    let tables = |smissing: &str| {
        run(
            file,
            &format!(
                "CTABLES {smissing} /TABLE (q2_recommend {summaries} > region)\n\
                 + (monthly_spend + q2_recommend) {summaries} > gender."
            ),
        )
    };
    let (listwise, variable) = (tables("/SMISSING LISTWISE"), tables(""));
    assert_eq!(all_numbers(&listwise)[..5], all_numbers(&variable)[..5]);
    assert_ne!(all_numbers(&listwise)[5..], all_numbers(&variable)[5..]);
}

/// ln Gamma by the Lanczos approximation (g = 7, nine coefficients).
fn ln_gamma(x: f64) -> f64 {
    const C: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let x = x - 1.0;
    let t = x + 7.5;
    let a = C[1..]
        .iter()
        .enumerate()
        .fold(C[0], |a, (i, c)| a + c / (x + i as f64 + 1.0));
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// The regularized incomplete beta function by its continued fraction (modified Lentz).
fn incomplete_beta(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 || x >= 1.0 {
        return x.clamp(0.0, 1.0);
    }
    if x > (a + 1.0) / (a + b + 2.0) {
        return 1.0 - incomplete_beta(b, a, 1.0 - x);
    }
    let front =
        (ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp() / a;
    let tiny = 1e-300;
    let (mut c, mut d) = (1.0, 1.0 - (a + b) * x / (a + 1.0));
    d = 1.0 / if d.abs() < tiny { tiny } else { d };
    let mut f = d;
    for m in 1..500 {
        let m = f64::from(m);
        for numerator in [
            m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m)),
            -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0)),
        ] {
            d = 1.0 + numerator * d;
            d = 1.0 / if d.abs() < tiny { tiny } else { d };
            c = 1.0 + numerator / c;
            c = if c.abs() < tiny { tiny } else { c };
            f *= c * d;
        }
        if (c * d - 1.0).abs() < 1e-15 {
            break;
        }
    }
    front * f
}

/// The p quantile of Beta(a, b), by bisection.
fn beta_quantile(p: f64, a: f64, b: f64) -> f64 {
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..200 {
        let mid = (low + high) / 2.0;
        if incomplete_beta(a, b, mid) < p {
            low = mid;
        } else {
            high = mid;
        }
    }
    (low + high) / 2.0
}

/// The t value exceeded with probability `upper` by Student's t with `df` degrees of freedom:
/// the upper tail is I(df / (df + t^2); df / 2, 1 / 2) / 2.
fn t_quantile(upper: f64, df: f64) -> f64 {
    let (mut low, mut high) = (0.0, 1e3);
    for _ in 0..200 {
        let mid = (low + high) / 2.0;
        if incomplete_beta(df / 2.0, 0.5, df / (df + mid * mid)) / 2.0 > upper {
            low = mid;
        } else {
            high = mid;
        }
    }
    (low + high) / 2.0
}

fn close(got: Option<f64>, want: f64) {
    let got = got.unwrap_or_else(|| panic!("no value where {want} was expected"));
    assert!(
        (got - want).abs() <= 2e-6 * want.abs().max(1.0),
        "{got} vs {want}"
    );
}

// Confidence limits and standard errors (CTABLES, "Confidence intervals and standard error",
// page 478; CRITERIA CILEVEL, page 497; Algorithms, CTABLES, "Means and Sums", "Counts and
// Percentages" and "Percentiles"): a proportion has the limits of the Jeffreys Beta interval,
// on rounded weights with the WEIGHT command and on the effective base with /WEIGHT; a mean and
// a sum the t interval; a percentile the percentiles at the limits of the share below it.
#[test]
fn confidence_limits_and_standard_errors_from_the_raw_values() {
    let file = "survey_basic_phpwriter.sav";
    let data = Dataset::read_sav(fixture(file)).unwrap();
    let (gender, region, age, weight) = (
        raw(&data, "gender"),
        raw(&data, "region"),
        raw(&data, "age"),
        raw(&data, "weight"),
    );
    let n = data.case_count();
    let alpha: f64 = 0.10;
    let cells =
        "[COUNT, COUNT.LCL, COUNT.UCL, COUNT.SE, COLPCT, COLPCT.LCL, COLPCT.UCL, COLPCT.SE]";
    for (setup, weighted, effective) in [
        ("WEIGHT OFF.\nCTABLES", false, false),
        ("WEIGHT BY weight.\nCTABLES", true, false),
        ("WEIGHT OFF.\nCTABLES /WEIGHT VARIABLE=weight", true, true),
    ] {
        let w = |i: usize| if weighted { weight[i].unwrap() } else { 1.0 };
        let t = run(
            file,
            &format!("{setup} /TABLE gender {cells} BY region /CRITERIA CILEVEL=90."),
        );
        // the Beta limits and standard error of the proportion part / whole
        let limits = |part: f64, whole: f64, squares: f64| -> [f64; 3] {
            let p = part / whole;
            let ((a, b), size) = if effective {
                let e = whole * whole / squares;
                ((e * p + 0.5, e * (1.0 - p) + 0.5), e)
            } else {
                (
                    (part.round() + 0.5, whole.round() - part.round() + 0.5),
                    whole.round(),
                )
            };
            // a proportion of 0 or 1 is its own limit on that side
            [
                if a <= 0.5 {
                    0.0
                } else {
                    beta_quantile(alpha / 2.0, a, b)
                },
                if b <= 0.5 {
                    1.0
                } else {
                    beta_quantile(1.0 - alpha / 2.0, a, b)
                },
                (p * (1.0 - p) / size).sqrt(),
            ]
        };
        let sum = |f: &dyn Fn(usize) -> bool, power: i32| -> f64 {
            (0..n).filter(|&i| f(i)).map(|i| w(i).powi(power)).sum()
        };
        let all = |_: usize| true;
        for g in 0..3 {
            for r in 0..5 {
                let in_column = |i: usize| region[i] == Some(r as f64 + 1.0);
                let in_cell = |i: usize| in_column(i) && gender[i] == Some(g as f64 + 1.0);
                let part = sum(&in_cell, 1);
                let got = &numbers(&t, g)[r * 8..r * 8 + 8];
                // a count's area is the table
                let [low, high, error] = limits(part, sum(&all, 1), sum(&all, 2));
                let table = if effective {
                    sum(&all, 1)
                } else {
                    sum(&all, 1).round()
                };
                close(got[1], table * low);
                close(got[2], table * high);
                close(got[3], table * error);
                let [low, high, error] = limits(part, sum(&in_column, 1), sum(&in_column, 2));
                close(got[5], 100.0 * low);
                close(got[6], 100.0 * high);
                close(got[7], 100.0 * error);
                assert!(got[5] <= got[4] && got[4] <= got[6], "{setup} {got:?}");
            }
        }

        // means and sums
        let m = run(
            file,
            &format!(
                "{setup} /TABLE age [MEAN, MEAN.LCL, MEAN.UCL, MEAN.SE, SUM, SUM.LCL, SUM.UCL, SUM.SE] BY gender\n\
                 /CRITERIA CILEVEL=90."
            ),
        );
        for g in 0..3 {
            let members: Vec<(f64, f64)> = (0..n)
                .filter(|&i| gender[i] == Some(g as f64 + 1.0))
                .map(|i| (age[i].unwrap(), w(i)))
                .collect();
            let total: f64 = members.iter().map(|m| m.1).sum();
            let sum_x: f64 = members.iter().map(|(x, w)| x * w).sum();
            let mean = sum_x / total;
            let ss: f64 = members.iter().map(|(x, w)| w * (x - mean).powi(2)).sum();
            let (size, variance) = if effective {
                let e = total * total / members.iter().map(|m| m.1 * m.1).sum::<f64>();
                (e, ss / (total - total / e))
            } else {
                (total.round(), ss / (total - 1.0))
            };
            let row = numbers(&m, 0);
            let got = &row[g * 8..g * 8 + 8];
            if size <= 1.0 {
                continue;
            }
            let t = t_quantile(alpha / 2.0, size - 1.0);
            let se = (variance / size).sqrt();
            close(got[1], mean - t * se);
            close(got[2], mean + t * se);
            close(got[3], se);
            let se_sum = if effective {
                total * se
            } else {
                (size * variance).sqrt()
            };
            close(got[5], sum_x - t * se_sum);
            close(got[6], sum_x + t * se_sum);
            close(got[7], se_sum);
        }
    }

    // a median's limits are the percentiles at the limits of the share of cases at or below it
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE age [MEDIAN, MEDIAN.LCL, MEDIAN.UCL].",
    );
    let ages: Vec<f64> = raw(&data, "age").into_iter().flatten().collect();
    let median = numbers(&t, 0)[0].unwrap();
    let below = ages.iter().filter(|a| **a <= median).count() as f64;
    let total = ages.len() as f64;
    let at = |level: f64| {
        let share = beta_quantile(level, below + 0.5, total - below + 0.5);
        let p = run(
            "survey_basic.sav",
            &format!("CTABLES /TABLE age [PTILE {}].", 100.0 * share),
        );
        numbers(&p, 0)[0]
    };
    assert_eq!(numbers(&t, 0)[1], at(0.025));
    assert_eq!(numbers(&t, 0)[2], at(0.975));
    assert!(numbers(&t, 0)[1] < Some(median) && Some(median) < numbers(&t, 0)[2]);

    let e = run_on(
        &mut Engine::default(),
        &format!(
            "GET FILE='{}'.\nCTABLES /TABLE $q5 [COUNT.LCL].",
            fixture(file)
        ),
    )
    .unwrap_err();
    assert!(e.contains("multiple response sets do not have"), "{e}");
}

// TOTALS (Command Syntax Reference, CTABLES, "Specifying Summaries"): the totals and subtotals of
// the variable that carries the summaries show the TOTALS functions, its categories the others;
// the summary columns are both lists, the categories' first. A function of scale variables in
// TOTALS summarizes the categorical variable's own values. Expected values are the counts of the
// fixture worked out by hand (and the same as the reference program's).
#[test]
fn totals_have_summaries_of_their_own() {
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE q1_satisfaction [COUNT TOTALS [MEAN, STDDEV, VALIDN]]\n\
         /CATEGORIES VARIABLES=q1_satisfaction [1, 2, SUBTOTAL='Low', 3, 4, 5, SUBTOTAL='High'] TOTAL=YES.",
    );
    assert_eq!(
        t.columns[2..],
        ["Count", "Mean", "Std Deviation", "Valid N"]
    );
    assert_eq!(numbers(&t, 0), [Some(8.0), None, None, None]);
    // Low: 8 cases of 1 and 24 of 2
    let low_sd = ((6.0f64 / 31.0).sqrt() * 1e6).round() / 1e6;
    assert_eq!(numbers(&t, 2), [None, Some(1.75), Some(low_sd), Some(32.0)]);
    assert_eq!(text(&t.rows[6][1]), "High");
    assert_eq!(numbers(&t, 7)[3], Some(179.0));
    // the total of gender in each region: the mean and median of the gender codes
    let t = run(
        "survey_basic.sav",
        "CTABLES /TABLE gender [COUNT, COLPCT TOTALS [COUNT, MEAN, MEDIAN 'Med']] BY region\n\
         /CATEGORIES VARIABLES=gender TOTAL=YES.",
    );
    assert_eq!(t.columns[2..6], ["Count", "Column %", "Mean", "Med"]);
    let north_mean = ((45.0f64 / 34.0) * 1e6).round() / 1e6;
    assert_eq!(
        numbers(&t, 3)[..4],
        [Some(34.0), None, Some(north_mean), Some(1.0)]
    );
    assert_eq!(
        numbers(&t, 0)[..4],
        [Some(23.0), Some(67.647059), None, None]
    );
    // East: 15 men, 13 women and 2 others, so the median lies between 1 and 2
    assert_eq!(numbers(&t, 3)[11], Some(1.5));

    let fails = |source: &str| {
        let source = format!("GET FILE='{}'.\n{source}", fixture("survey_basic.sav"));
        run_on(&mut Engine::default(), &source).unwrap_err()
    };
    let e = fails("CTABLES /TABLE age [MEAN TOTALS [COUNT]] BY gender.");
    assert!(e.contains("age is a scale variable"), "{e}");
    let e =
        fails("CTABLES /TABLE plan [COUNT TOTALS [MEAN]] /CATEGORIES VARIABLES=plan TOTAL=YES.");
    assert!(e.contains("string variable"), "{e}");
}

// )LABEL[n] in a computed category's label (PPROPERTIES): the label of the nth category written
// in the list, a range as its two ends.
#[test]
fn computed_labels_name_listed_categories() {
    let t = run(
        "survey_basic.sav",
        "CTABLES /PCOMPUTE &x = EXPR([1] + [2])\n\
         /PPROPERTIES &x LABEL=\")LABEL[1] and )LABEL[2], then )LABEL[4] ()LABEL[3])\"\n\
         /TABLE region /CATEGORIES VARIABLES=region [1, 2, SUBTOTAL='Sub', 3 THRU 5, &x].",
    );
    assert_eq!(
        text(&t.rows[6][1]),
        "North and South, then East THRU Central (Sub)"
    );
    assert_eq!(numbers(&t, 6), [Some(81.0)]);
    let source = format!(
        "GET FILE='{}'.\nCTABLES /PCOMPUTE &x = EXPR([1]) /PPROPERTIES &x LABEL=')LABEL[4]'\n\
         /TABLE region /CATEGORIES VARIABLES=region [1, 2, &x].",
        fixture("survey_basic.sav")
    );
    let e = run_on(&mut Engine::default(), &source).unwrap_err();
    assert!(e.contains(")LABEL[4] names item 4"), "{e}");
}

// Stacked variables on both axes make a section for every pair; the categories of each case
// are worked out once per variable and cases with the same categories are added together, so
// every cell must still hold exactly its own cases and their weights.
#[test]
fn stacked_variables_count_every_pair_of_their_cases() {
    let n = 3000;
    let a = |k: usize, i: usize| {
        (!i.is_multiple_of(11) || k > 0).then(|| 1 + (i * (k + 1) + i / 7) % 3)
    };
    let b = |j: usize, i: usize| 1 + (i * (j + 2) / 3) % 2;
    let w = |i: usize| 0.5 + (i % 4) as f64 * 0.5;
    let mut source = String::from("DATA LIST FREE /a1 a2 a3 a4 b1 b2 b3 w.\nBEGIN DATA\n");
    for i in 0..n {
        for k in 0..4 {
            source.push_str(&a(k, i).map_or(".".into(), |v| v.to_string()));
            source.push(' ');
        }
        for j in 0..3 {
            source.push_str(&format!("{} ", b(j, i)));
        }
        source.push_str(&format!("{}\n", w(i)));
    }
    source.push_str("END DATA.\nWEIGHT BY w.\nCTABLES /TABLE a1 + a2 + a3 + a4 BY ");
    source.push_str("b1 [COUNT, UCOUNT] + b2 [COUNT, UCOUNT] + b3 [COUNT, UCOUNT].");
    let t = run_on(&mut Engine::default(), &source).unwrap().remove(0);
    assert_eq!(t.rows.len(), 12);
    for k in 0..4 {
        for r in 1..=3 {
            let row = numbers(&t, k * 3 + r - 1);
            for j in 0..3 {
                for c in 1..=2 {
                    let cases: Vec<usize> = (0..n)
                        .filter(|&i| a(k, i) == Some(r) && b(j, i) == c)
                        .collect();
                    let weighted: f64 = cases.iter().map(|&i| w(i)).sum();
                    let at = j * 4 + (c - 1) * 2;
                    assert_eq!(
                        row[at..at + 2],
                        [Some(weighted), Some(cases.len() as f64)],
                        "a{} = {r}, b{} = {c}",
                        k + 1,
                        j + 1
                    );
                }
            }
        }
    }
}

// Weights and Rounding (Custom Tables manual): fractional weights are used as they are, but a
// standard error rounds the weight of its cell. The values 4, 5, 6 weigh 1, 2 and 0.5: the mean
// is 17 / 3.5 and the variance (1 (4 - m)^2 + 2 (5 - m)^2 + 0.5 (6 - m)^2) / 2.5, while the
// standard error of the mean divides that variance by the rounded weight 4.
#[test]
fn the_standard_error_of_a_mean_rounds_the_cell_weight() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        "DATA LIST FREE /x w.\nBEGIN DATA\n4 1\n5 2\n6 0.5\nEND DATA.\nWEIGHT BY w.\n\
         CTABLES /TABLE x [S][MEAN, VARIANCE, SEMEAN, MEAN.SE].",
    )
    .unwrap();
    let row = numbers(&tables[0], 0);
    let mean: f64 = 17.0 / 3.5;
    let variance =
        ((4.0 - mean).powi(2) + 2.0 * (5.0 - mean).powi(2) + 0.5 * (6.0 - mean).powi(2)) / 2.5;
    let error = (variance / 4.0).sqrt();
    for (got, want) in row.iter().zip([mean, variance, error, error]) {
        // numbers() keeps six decimals
        assert!((got.unwrap() - want).abs() < 1e-6, "{row:?}");
    }
}

#[test]
fn column_width_keywords_warn_that_they_change_nothing() {
    let source = "DATA LIST FREE / a.\nBEGIN DATA\n1 2 2\nEND DATA.\n";
    let mut engine = Engine::default();
    let plain = run_on(&mut engine, &format!("{source}CTABLES /TABLE a [COUNT].")).unwrap();
    assert!(engine.warnings().is_empty(), "{:?}", engine.warnings());
    let widths = run_on(
        &mut engine,
        &format!("{source}CTABLES /FORMAT MINCOLWIDTH=40 UNITS=CM /TABLE a [COUNT]."),
    )
    .unwrap();
    assert_eq!(engine.warnings().len(), 1, "{:?}", engine.warnings());
    let warning = &engine.warnings()[0];
    assert!(
        warning.contains("MINCOLWIDTH, UNITS") && warning.contains("not change the output"),
        "{warning}"
    );
    assert_eq!(plain[0].rows, widths[0].rows);
}
