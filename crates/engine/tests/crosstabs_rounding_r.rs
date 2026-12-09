//! CROSSTABS on small invented tables where a row, a column or a stratum holds no cases once
//! the counts are made whole or once the statistic leaves it out. Expected values come from R
//! (`chisq.test`, `fisher.test`) or from the formulas of the algorithms reference written out
//! on the counts.

use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

fn run(data: &str, syntax: &str) -> (Vec<Table>, Vec<String>) {
    let mut engine = Engine::default();
    let (commands, errors) = parse(&format!("{data}{syntax}"));
    assert!(errors.is_empty(), "{errors:?}");
    let mut tables = Vec::new();
    for command in &commands {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error}", command.first_line),
        }
    }
    (tables, engine.warnings().to_vec())
}

/// The row headers of a table joined with " / ", an empty one carried from the row above.
fn row_keys(table: &Table) -> Vec<String> {
    let mut carried = vec![String::new(); table.row_headers];
    table
        .rows
        .iter()
        .map(|row| {
            for (slot, cell) in carried.iter_mut().zip(row) {
                let text = match cell {
                    Cell::Text(t) => t.clone(),
                    Cell::Number(n) => format!("{n}"),
                    Cell::Empty => String::new(),
                };
                if !text.is_empty() {
                    *slot = text;
                }
            }
            carried.join(" / ")
        })
        .collect()
}

fn table<'a>(tables: &'a [Table], title: &str) -> &'a Table {
    (tables.iter())
        .find(|t| t.title == title)
        .unwrap_or_else(|| panic!("no table {title}"))
}

/// Each expectation: the table title, the row, the column and the value (NaN: an empty cell).
fn check(tables: &[Table], expected: &[(&str, &str, &str, f64)]) {
    for (title, row, column, want) in expected {
        let t = table(tables, title);
        let r = row_keys(t)
            .iter()
            .position(|k| k == row)
            .unwrap_or_else(|| panic!("{title}: no row {row} in {:?}", row_keys(t)));
        let c = t
            .column_titles()
            .iter()
            .position(|k| k == column)
            .unwrap_or_else(|| panic!("{title}: no column {column} in {:?}", t.column_titles()));
        if want.is_nan() {
            assert_eq!(t.rows[r][c], Cell::Empty, "{title} / {row} / {column}");
            continue;
        }
        let Cell::Number(n) = &t.rows[r][c] else {
            panic!("{title} / {row} / {column}: {:?}", t.rows[r][c]);
        };
        assert!(
            (n - want).abs() <= 1e-8 + 1e-7 * want.abs(),
            "{title} / {row} / {column}: {n} is not {want}"
        );
    }
}

/// The row of x = 1 holds one case of weight 0.3, which /COUNT=CELL ROUND makes 0: the table
/// is the 2 x 2 one of x = 2 and 3. R (lab/oracles/crosstabs-a13/count_cell.R):
/// chisq.test(matrix(c(5, 1, 2, 6), 2)) with and without the correction, fisher.test, and
/// G2 = 2 sum f ln(f / E).
#[test]
fn a_row_rounded_to_no_cases_leaves_the_table() {
    let data = "DATA LIST FREE /x y w.
BEGIN DATA.
1 1 0.3
2 1 5
2 2 2
3 1 1
3 2 6
END DATA.
WEIGHT BY w.
";
    let (t, _) = run(
        data,
        "CROSSTABS /TABLES=x BY y /STATISTICS=CHISQ PHI /COUNT=CELL ROUND.",
    );
    let chi = "Chi-Square Tests: x by y";
    check(
        &t,
        &[
            (chi, "Pearson Chi-Square", "Value", 4.66666666667),
            (chi, "Pearson Chi-Square", "df", 1.0),
            (
                chi,
                "Pearson Chi-Square",
                "Asymptotic Sig. (2-tailed)",
                0.0307535612593,
            ),
            (chi, "Likelihood Ratio", "Value", 5.00402423538),
            (chi, "Likelihood Ratio", "df", 1.0),
            (
                chi,
                "Likelihood Ratio",
                "Asymptotic Sig. (2-tailed)",
                0.0252884549104,
            ),
            (chi, "Continuity Correction", "Value", 2.625),
            (
                chi,
                "Continuity Correction",
                "Asymptotic Sig. (2-tailed)",
                0.10519250512,
            ),
            (
                chi,
                "Fisher's Exact Test",
                "Exact Sig. (2-sided)",
                0.102564102564,
            ),
            (
                chi,
                "Fisher's Exact Test",
                "Exact Sig. (1-sided)",
                0.0512820512821,
            ),
            (chi, "N of Valid Cases", "Value", 14.0),
            (
                "Symmetric Measures: x by y",
                "Nominal by Nominal / Phi",
                "Value",
                0.57735026919,
            ),
        ],
    );
    // the crosstabulation lists the rows that keep cases only
    let rows = row_keys(table(&t, "x by y"));
    assert!(rows.iter().all(|r| !r.starts_with("1 /")), "{rows:?}");
}

/// The second rater used one value only, so the table has one column; kappa works on the
/// square table over both raters' values, a column of zeros added for value 2:
/// [[3, 0], [2, 0]]. Observed agreement 3/5, chance agreement (3 * 5 + 2 * 0) / 25 = 3/5, so
/// kappa = (3/5 - 3/5) / (1 - 3/5) = 0.
#[test]
fn kappa_of_a_rater_who_used_one_value() {
    let data = "DATA LIST FREE /first second.
BEGIN DATA.
1 1
1 1
1 1
2 1
2 1
END DATA.
";
    let (t, _) = run(data, "CROSSTABS first BY second /STATISTICS=KAPPA.");
    let symmetric = "Symmetric Measures: first by second";
    check(
        &t,
        &[(symmetric, "Measure of Agreement / Kappa", "Value", 0.0)],
    );
}

/// Three strata of 2 x 2 tables; the third has no case in the first row, so Breslow-Day and
/// Tarone leave it out and their degrees of freedom are the two strata used less one. R
/// (lab/oracles/crosstabs-a13/breslow_day.R): theta_MH = 2.25 (as mantelhaen.test), each
/// fitted first cell found with uniroot, B = sum (f - fitted)^2 / V, Tarone = B - (sum (f -
/// fitted))^2 / sum V.
#[test]
fn breslow_day_counts_only_the_strata_it_uses() {
    let data = "DATA LIST FREE /x y z w.
BEGIN DATA.
1 1 1 3
1 2 1 2
2 1 1 1
2 2 1 4
1 1 2 2
1 2 2 3
2 1 2 2
2 2 2 3
2 1 3 2
2 2 3 3
END DATA.
WEIGHT BY w.
";
    let (t, _) = run(data, "CROSSTABS x BY y BY z /STATISTICS=CMH(1).");
    let homogeneity = "Tests of Homogeneity of the Odds Ratio: x by y by z";
    let sig = "Asymptotic Significance (2-sided)";
    check(
        &t,
        &[
            (homogeneity, "Breslow-Day", "Chi-Squared", 0.874023228732),
            (homogeneity, "Breslow-Day", "df", 1.0),
            (homogeneity, "Breslow-Day", sig, 0.349843911514),
            (homogeneity, "Tarone's", "Chi-Squared", 0.872513684966),
            (homogeneity, "Tarone's", "df", 1.0),
            (homogeneity, "Tarone's", sig, 0.350260353134),
            (
                "Mantel-Haenszel Common Odds Ratio Estimate: x by y by z",
                "Estimate",
                "Value",
                2.25,
            ),
        ],
    );
    // without layers there is one stratum and nothing to test its odds ratio against
    let (t, _) = run(data, "CROSSTABS x BY y /STATISTICS=CMH(1).");
    let homogeneity = "Tests of Homogeneity of the Odds Ratio: x by y";
    check(
        &t,
        &[
            (homogeneity, "Breslow-Day", "Chi-Squared", f64::NAN),
            (homogeneity, "Breslow-Day", "df", f64::NAN),
            (homogeneity, "Tarone's", "Chi-Squared", f64::NAN),
        ],
    );
}

/// Integer mode with a row range of 10,000 values: the table lists the four values that occur,
/// says why in a warning, and the columns keep every value of their short range.
#[test]
fn a_long_integer_range_lists_the_values_that_occur() {
    let data = "DATA LIST FREE /zip g.
BEGIN DATA.
10001 1
10001 2
10002 1
15000 1
19999 1
END DATA.
";
    let (t, warnings) = run(
        data,
        "CROSSTABS VARIABLES=zip(10000,19999) g(1,3) /TABLES=zip BY g /STATISTICS=CHISQ.",
    );
    let rows = row_keys(table(&t, "zip by g"));
    let shown: Vec<&str> = (rows.iter())
        .map(|r| r.split(" / ").next().unwrap())
        .collect();
    assert_eq!(shown, ["10001", "10002", "15000", "19999", "Total"]);
    check(
        &t,
        &[
            ("zip by g", "10001 / Count", "g / 1", 1.0),
            ("zip by g", "10001 / Count", "g / 2", 1.0),
            ("zip by g", "10001 / Count", "g / 3", 0.0),
            ("zip by g", "Total / Count", "Total", 5.0),
        ],
    );
    assert!(
        (warnings.iter()).any(|w| w.contains("zip") && w.contains("10000 values")),
        "{warnings:?}"
    );
}

/// METHOD=MC estimates gamma, the symmetric lambda and the McNemar-Bowker test of a 3 x 3 table,
/// and METHOD=EXACT gives all three an exact significance without a warning.
#[test]
fn method_gives_gamma_lambda_and_bowker_a_significance() {
    let data = "DATA LIST FREE /a b.
BEGIN DATA.
1 1
1 2
2 2
2 3
3 3
3 1
1 1
2 2
END DATA.
";
    let statistics = "/STATISTICS=GAMMA LAMBDA MCNEMAR";
    let (tables, warnings) = run(
        data,
        &format!("CROSSTABS a BY b {statistics} /METHOD=EXACT."),
    );
    assert!(warnings.is_empty(), "{warnings:?}");
    for (title, name) in [
        ("Symmetric Measures", "Gamma"),
        ("Directional Measures", "Lambda"),
    ] {
        let t = (tables.iter())
            .find(|t| t.title.starts_with(title))
            .unwrap_or_else(|| panic!("no table {title}"));
        let at = (t.column_titles().iter())
            .position(|c| c == "Exact Significance")
            .expect("exact column");
        let row = (t.rows.iter())
            .find(|row| row.iter().any(|c| c == &Cell::Text(name.into())))
            .unwrap_or_else(|| panic!("no row {name}"));
        assert!(
            matches!(row[at], Cell::Number(p) if (0.0..=1.0).contains(&p)),
            "{name}: {row:?}"
        );
    }
    // the McNemar-Bowker line of the chi-square table has its exact significance
    let chi = (tables.iter())
        .find(|t| t.title.starts_with("Chi-Square Tests"))
        .expect("chi-square table");
    let at = chi
        .column_titles()
        .iter()
        .position(|c| c == "Exact Sig. (2-sided)");
    let bowker = (chi.rows.iter())
        .find(|row| row.contains(&Cell::Text("McNemar-Bowker Test".into())))
        .expect("McNemar-Bowker row");
    assert!(
        matches!(bowker[at.expect("column")], Cell::Number(_)),
        "{bowker:?}"
    );
    for method in ["EXACT", "MC SAMPLES(200)"] {
        let (_, warnings) = run(
            data,
            &format!("CROSSTABS a BY b /STATISTICS=CHISQ BTAU /METHOD={method}."),
        );
        assert!(
            warnings.iter().all(|w| !w.contains("gives no")),
            "{warnings:?}"
        );
    }
    let (tables, warnings) = run(
        data,
        &format!("CROSSTABS a BY b {statistics} /METHOD=MC SAMPLES(200)."),
    );
    assert!(
        warnings.iter().all(|w| !w.contains("gives no")),
        "{warnings:?}"
    );
    // each of the three has a Monte Carlo significance with its interval in [0, 1]
    let shown = |title: &str, name: &str, first: &str| -> Vec<f64> {
        let t = (tables.iter())
            .find(|t| t.title.starts_with(title))
            .unwrap_or_else(|| panic!("no table {title}"));
        let start = t
            .column_titles()
            .iter()
            .position(|c| c == first)
            .expect("column");
        let row = (t.rows.iter())
            .find(|row| row.iter().any(|c| c == &Cell::Text(name.into())))
            .unwrap_or_else(|| panic!("no row {name}"));
        (row[start..start + 3].iter())
            .map(|c| match c {
                Cell::Number(n) => *n,
                other => panic!("{name}: {other:?}"),
            })
            .collect()
    };
    for (title, name, first) in [
        (
            "Symmetric Measures",
            "Gamma",
            "Monte Carlo Significance / Significance",
        ),
        (
            "Directional Measures",
            "Lambda",
            "Monte Carlo Significance / Significance",
        ),
        (
            "Chi-Square Tests",
            "McNemar-Bowker Test",
            "Monte Carlo Sig. (2-sided) / Significance",
        ),
    ] {
        let v = shown(title, name, first);
        assert!(
            v.iter().all(|x| (0.0..=1.0).contains(x)) && v[1] <= v[0] && v[0] <= v[2],
            "{name}: {v:?}"
        );
    }
}

/// Integer mode with MISSING=REPORT: the bar chart takes the user-missing value 9 that occurs,
/// marked, and none of the empty values 3 to 8 of the range.
#[test]
fn the_bar_chart_of_report_shows_user_missing_values() {
    let source = "DATA LIST FREE /a b.
BEGIN DATA.
1 1
1 2
2 1
9 1
9 2
9 2
END DATA.
MISSING VALUES a (9).
CROSSTABS VARIABLES=a(1,9) b(1,2) /TABLES=a BY b /MISSING=REPORT /BARCHART.";
    let mut engine = Engine::default();
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    for command in &commands {
        engine.execute(&command.command).unwrap();
    }
    let charts = engine.take_charts();
    let chart = &charts[0];
    let values: Vec<&Cell> = chart.categories.iter().map(|c| &c.value).collect();
    assert_eq!(
        values,
        [&Cell::Number(1.0), &Cell::Number(2.0), &Cell::Number(9.0)]
    );
    let missing: Vec<bool> = chart.categories.iter().map(|c| c.missing).collect();
    assert_eq!(missing, [false, false, true]);
    assert!(chart.categories[2].label.ends_with("(missing)"));
    let counts: Vec<&[f64]> = chart.series.iter().map(|s| &s.values[..]).collect();
    assert_eq!(counts, [&[1.0, 1.0, 1.0][..], &[1.0, 0.0, 2.0][..]]);
}

/// PAT-17. Two strata of five cases with weight 0.15 (0.75 each): Cochran's chi-square needs
/// only both rows and columns filled, Mantel-Haenszel's also a stratum of total weight above 1
/// (its variance divides by n - 1), so its row is empty and a warning says why.
#[test]
fn mantel_haenszel_without_a_stratum_above_one_says_why_it_is_empty() {
    let data = "DATA LIST FREE /a b g.
BEGIN DATA
1 1 1  1 2 1  2 1 1  2 2 1  2 2 1  1 1 2  1 2 2  2 1 2  2 2 2  1 1 2
END DATA.
COMPUTE w = 0.15.
WEIGHT BY w.
";
    let (t, warnings) = run(data, "CROSSTABS a BY b BY g /STATISTICS=CMH(1).");
    let table = t
        .iter()
        .find(|t| t.title == "Tests of Conditional Independence: a by b by g")
        .expect("the independence tests");
    assert!(
        matches!(table.rows[0][1], Cell::Number(_)),
        "{:?}",
        table.rows[0]
    );
    assert!(
        table.rows[1][1..].iter().all(|c| matches!(c, Cell::Empty)),
        "{:?}",
        table.rows[1]
    );
    assert!(
        warnings.iter().any(|w| w.contains(
            "no Mantel-Haenszel chi-square for a by b by g: every stratum with both rows and both columns filled has a total weight of 1 or less"
        )),
        "{warnings:?}"
    );
    assert!(
        !warnings.iter().any(|w| w.contains("no Cochran's")),
        "{warnings:?}"
    );
}

/// A stratum of four cases of weight 0.2 (0.8 in all) next to one of weight 7: Mantel-Haenszel's
/// chi-square is computed from the larger stratum and a warning says it left one out.
#[test]
fn mantel_haenszel_names_the_strata_it_leaves_out() {
    let data = "DATA LIST FREE /a b g w.
BEGIN DATA
1 1 1 2  1 2 1 1  2 1 1 1  2 2 1 3  1 1 2 0.2  1 2 2 0.2  2 1 2 0.2  2 2 2 0.2
END DATA.
WEIGHT BY w.
";
    let (t, warnings) = run(data, "CROSSTABS a BY b BY g /STATISTICS=CMH(1).");
    let table = t
        .iter()
        .find(|t| t.title == "Tests of Conditional Independence: a by b by g")
        .expect("the independence tests");
    assert!(
        matches!(table.rows[1][1], Cell::Number(_)),
        "{:?}",
        table.rows[1]
    );
    assert!(
        warnings.iter().any(|w| w.contains(
            "the Mantel-Haenszel chi-square for a by b by g leaves out 1 stratum with a total weight of 1 or less"
        )),
        "{warnings:?}"
    );
}

/// Empty homogeneity tests and an empty common odds ratio say why in their table notes: with
/// no layer there is a single stratum, and two strata that each lack a cell of the main
/// diagonal give a common odds ratio of 0 (whose log, and so every test built on it, is not
/// defined).
#[test]
fn empty_homogeneity_tests_and_odds_ratio_give_their_reason() {
    let data = "DATA LIST FREE /a b g w.
BEGIN DATA
1 2 1 2  2 1 1 3  2 2 1 1  1 1 2 2  1 2 2 1  2 1 2 1
END DATA.
WEIGHT BY w.
";
    let caption = |t: &[Table], title: &str| -> String {
        t.iter()
            .find(|t| t.title == title)
            .and_then(|t| t.caption.clone())
            .unwrap_or_default()
    };
    let (t, _) = run(data, "CROSSTABS a BY b /STATISTICS=CMH(1).");
    assert!(
        caption(&t, "Tests of Homogeneity of the Odds Ratio: a by b")
            .contains("one stratum has nothing to be compared with"),
        "{t:?}"
    );
    let (t, _) = run(data, "CROSSTABS a BY b BY g /STATISTICS=CMH(1).");
    assert!(
        caption(
            &t,
            "Mantel-Haenszel Common Odds Ratio Estimate: a by b by g"
        )
        .contains("The estimate is empty: no stratum has both cells of its main diagonal filled"),
        "{t:?}"
    );
    assert!(
        caption(&t, "Tests of Homogeneity of the Odds Ratio: a by b by g")
            .contains("measured from the common odds ratio, which is empty"),
        "{t:?}"
    );
}
