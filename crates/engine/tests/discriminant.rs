//! DISCRIMINANT on synthetic data. The expected numbers come from an independent computation
//! from the raw values: group and pooled statistics by their definitions, Box's M by Box's
//! formulas, the canonical functions from the generalized symmetric eigenproblem of a general
//! numerical library, Fisher's functions and posteriors by the linear discriminant rule,
//! cross-validation by refitting without each case, the stepwise selection by trying every
//! variable at every step; weighted results by repeating each case as often as its weight. A
//! second statistics system's linear discriminant analysis agrees on the coefficients (up to
//! sign), the posteriors and the cross-validated table.

use crate::common::find_or_list as find;
use crate::common::values as cells_number;
use crate::common::{label, number};
use statscraft_data::Values;
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

/// Three groups of twelve; case 37 has group 4 (out of range), 38 no group, 39 misses x2.
const DATA: &str = "DATA LIST FREE /id g s w x1 x2 x3 x4.
BEGIN DATA.
1 1 1 1 6.6 1.4 3.8 5.2
2 2 1 2 4.9 5.6 3.6 3.9
3 3 1 1 7.2 7.8 5.4 6.5
4 1 1 2 4.6 3.2 4.5 6.6
5 2 1 1 7.3 3.9 2.4 4.9
6 3 1 2 5.7 5.8 6.9 4.6
7 1 1 1 7.0 1.8 5.8 6.0
8 2 1 2 6.9 4.4 5.1 5.2
9 3 1 1 6.0 6.0 5.0 5.6
10 1 1 2 5.1 3.2 4.1 5.3
11 2 1 1 8.1 4.7 4.8 5.8
12 3 1 2 6.4 7.8 4.1 5.3
13 1 1 1 3.9 0.5 2.7 5.2
14 2 1 2 8.6 4.3 6.0 5.0
15 3 1 1 5.2 5.7 3.6 4.5
16 1 1 2 4.9 3.0 3.7 8.1
17 2 1 1 7.0 4.9 7.3 6.6
18 3 1 2 5.7 5.6 6.4 5.7
19 1 1 1 4.4 3.2 3.9 5.3
20 2 1 2 9.9 4.2 3.6 5.9
21 3 1 1 5.6 6.7 5.3 5.9
22 1 1 2 4.8 1.7 3.7 5.5
23 2 1 1 7.0 3.8 1.9 5.6
24 3 1 2 7.9 5.4 5.8 6.5
25 1 1 1 5.9 4.9 5.0 5.7
26 2 1 2 8.5 3.8 3.3 4.8
27 3 1 1 7.0 6.5 5.4 6.0
28 1 2 2 3.6 2.2 3.4 5.0
29 2 2 1 7.0 2.0 2.9 6.4
30 3 2 2 3.6 7.7 3.6 5.5
31 1 2 1 4.8 2.9 4.6 7.4
32 2 2 2 6.8 3.9 3.6 4.9
33 3 2 1 6.6 4.3 4.4 5.1
34 1 2 2 6.7 3.6 5.4 8.2
35 2 2 1 6.6 4.6 3.0 1.7
36 3 2 2 8.1 4.8 2.3 7.2
37 4 1 1 6.1 4.2 4.4 5.5
38 . 1 1 5.2 3.3 4.1 6.2
39 2 1 1 6.6 . 4.0 5.0
END DATA.
";

fn run_on(engine: &mut Engine, source: &str) -> Vec<Table> {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut tables = Vec::new();
    for command in &commands {
        match engine.execute(&command.command) {
            Ok(more) => tables.extend(more),
            Err(error) => panic!("line {}: {error}", command.first_line),
        }
    }
    tables
}

fn run(syntax: &str) -> Vec<Table> {
    run_on(&mut Engine::default(), &format!("{DATA}{syntax}"))
}

/// The numbers after the row headers of the first row whose headers include `name`, from the
/// `nth` match on.
fn row_at(table: &Table, name: &str, nth: usize) -> Vec<f64> {
    let h = table.row_headers;
    let r = table
        .rows
        .iter()
        .filter(|r| r[..h].iter().any(|c| label(c) == name))
        .nth(nth)
        .unwrap_or_else(|| panic!("{}: no row {name}", table.title));
    r[h..]
        .iter()
        .map(|c| match c {
            Cell::Number(n) => *n,
            _ => f64::NAN,
        })
        .collect()
}

fn row(table: &Table, name: &str) -> Vec<f64> {
    row_at(table, name, 0)
}

fn assert_near(actual: &[f64], expected: &[f64], tolerance: f64, what: &str) {
    assert_eq!(actual.len(), expected.len(), "{what}: {actual:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert!(
            (a - e).abs() <= tolerance * e.abs().max(1.0),
            "{what}: ours {actual:?}, expected {expected:?}"
        );
    }
}

const ALL: &str = "DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 \
                   /STATISTICS=MEAN STDDEV UNIVF BOXM COEFF RAW TABLE CROSSVALID CORR COV.";

#[test]
fn direct_entry_functions_and_classification() {
    let tables = run(ALL);
    let summary = find(&tables, "Analysis Case Processing Summary");
    assert_eq!(row(summary, "Valid"), [36.0, 100.0 * 36.0 / 39.0]);
    assert_eq!(row(summary, "Missing or out-of-range group codes")[0], 2.0);
    assert_eq!(
        row(summary, "At least one missing discriminating variable")[0],
        1.0
    );
    let stats = find(&tables, "Group Statistics");
    // group 2, x1: mean, deviation, valid N
    assert_near(
        &row_at(stats, "x1", 1),
        &[7.383333333333333, 1.2568599642350653, 12.0, 12.0],
        1e-12,
        "group 2 x1",
    );
    assert_near(
        &row_at(stats, "x4", 3),
        &[5.627777777777777, 1.1621681980827563, 36.0, 36.0],
        1e-12,
        "total x4",
    );
    let univ = find(&tables, "Tests of Equality of Group Means");
    assert_near(
        &row(univ, "x2"),
        &[
            0.33445539910690736,
            32.83393224944125,
            2.0,
            33.0,
            1.4176874147684e-08,
        ],
        1e-9,
        "univariate x2",
    );
    let pooled = find(&tables, "Pooled Within-Groups Matrices");
    assert_near(
        &row_at(pooled, "x1", 0),
        &[
            1.4532070707070706,
            -0.18505050505050494,
            0.32707070707070707,
            0.5310353535353535,
        ],
        1e-12,
        "pooled covariance",
    );
    assert_near(
        &row_at(pooled, "x4", 1),
        &[
            0.3983693483526168,
            0.032099966271534726,
            0.20719969093235888,
            1.0,
        ],
        1e-12,
        "pooled correlation",
    );
    let logdet = find(&tables, "Log Determinants");
    assert_near(
        &row(logdet, "1"),
        &[4.0, -1.026957757452688],
        1e-10,
        "log det 1",
    );
    assert_near(
        &row(logdet, "Pooled within-groups"),
        &[4.0, 0.8365086193004155],
        1e-10,
        "pooled log det",
    );
    let boxm = find(&tables, "Test Results");
    let values: Vec<f64> = boxm.rows.iter().map(|r| number(&r[2])).collect();
    assert_near(
        &values,
        &[
            32.71807083096961,
            1.3433160834082682,
            20.0,
            3909.0282813633016,
            0.13994143765058062,
        ],
        1e-8,
        "Box's M",
    );
    let eigen = find(&tables, "Eigenvalues");
    assert_near(
        &row(eigen, "1"),
        &[
            2.9138780839083385,
            78.25386063271817,
            78.25386063271817,
            0.8628435198705834,
        ],
        1e-10,
        "eigenvalue 1",
    );
    assert_near(
        &row(eigen, "2"),
        &[
            0.8097440611824016,
            21.746139367281828,
            100.0,
            0.668906329831645,
        ],
        1e-10,
        "eigenvalue 2",
    );
    let wilks = find(&tables, "Wilks' Lambda");
    assert_near(
        &row(wilks, "1 through 2"),
        &[
            0.14118077008657776,
            61.66799580016302,
            8.0,
            2.1917840004104653e-10,
        ],
        1e-9,
        "Wilks 1",
    );
    assert_near(
        &row(wilks, "2"),
        &[
            0.5525643219111586,
            18.685341127460035,
            3.0,
            0.0003175647160399631,
        ],
        1e-9,
        "Wilks 2",
    );
    let std = find(
        &tables,
        "Standardized Canonical Discriminant Function Coefficients",
    );
    let expected = [
        [0.7030585942833292, -0.7727891462392267],
        [0.9391442180504332, 0.4636078335177056],
        [-0.2600410771071125, 0.22287199608822303],
        [-0.4242655267516863, 0.5789572801173724],
    ];
    for (k, name) in ["x1", "x2", "x3", "x4"].iter().enumerate() {
        assert_near(&row(std, name), &expected[k], 1e-9, name);
    }
    let structure = find(&tables, "Structure Matrix");
    // ordered by the function of the largest correlation: x2 for 1, then x1, x4, x3 for 2
    let order: Vec<String> = structure.rows.iter().map(|r| label(&r[0])).collect();
    assert_eq!(order, ["x2", "x1", "x4", "x3"]);
    assert_near(
        &row(structure, "x2"),
        &[0.7504006367487801, 0.6566259039221685],
        1e-9,
        "structure x2",
    );
    assert_near(
        &row(structure, "x3"),
        &[0.07037662948972559, 0.31211648954752513],
        1e-9,
        "structure x3",
    );
    let raw = find(&tables, "Canonical Discriminant Function Coefficients");
    assert_near(
        &row(raw, "x1"),
        &[0.5832137713049457, -0.641057909065369],
        1e-9,
        "raw x1",
    );
    assert_near(
        &row(raw, "(Constant)"),
        &[-4.40495339255817, -1.548329852084209],
        1e-9,
        "constants",
    );
    let centroids = find(&tables, "Functions at Group Centroids");
    assert_near(
        &row(centroids, "1"),
        &[-2.279534971670981, 0.20130837067402108],
        1e-9,
        "centroid 1",
    );
    assert_near(
        &row(centroids, "3"),
        &[1.4704827713466209, 0.9400207346299474],
        1e-9,
        "centroid 3",
    );
    let fisher = find(&tables, "Classification Function Coefficients");
    assert_near(
        &row(fisher, "x4"),
        &[3.727361195397932, 1.8393847567406958, 2.675337413989151],
        1e-9,
        "Fisher x4",
    );
    assert_near(
        &row(fisher, "(Constant)"),
        &[-23.296026205953538, -33.18245948400689, -39.86302689802242],
        1e-9,
        "Fisher constants",
    );
    let priors = find(&tables, "Prior Probabilities for Groups");
    assert_near(&row(priors, "2"), &[1.0 / 3.0, 12.0, 12.0], 1e-12, "priors");
    let results = find(&tables, "Classification Results");
    // original counts, with the two ungrouped cases (37 and 38) classified as 2 and 1
    assert_eq!(row_at(results, "1", 0), [11.0, 0.0, 1.0, 12.0]);
    assert_eq!(row_at(results, "2", 0), [1.0, 9.0, 2.0, 12.0]);
    assert_eq!(row_at(results, "3", 0), [0.0, 2.0, 10.0, 12.0]);
    assert_eq!(row(results, "Ungrouped cases"), [1.0, 1.0, 0.0, 2.0]);
    assert_near(
        &row_at(results, "1", 1),
        &[100.0 * 11.0 / 12.0, 0.0, 100.0 / 12.0, 100.0],
        1e-12,
        "percent",
    );
    // cross-validated
    assert_eq!(row_at(results, "2", 2), [1.0, 9.0, 2.0, 12.0]);
    let caption = results.caption.clone().unwrap();
    assert!(
        caption.contains("83.3% of original grouped cases correctly classified")
            && caption.contains("83.3% of cross-validated"),
        "{caption}"
    );
}

#[test]
fn saved_scores_probabilities_and_classes() {
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!(
            "{DATA}VALUE LABELS g 1 'low' 2 'mid' 3 'high'.\n\
             DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /SAVE=CLASS SCORES PROBS \
             /ANALYSIS=x1 x2 /SAVE CLASS=cls SCORES=sc PROBS=pr /PRIORS=.5 .25 .25."
        ),
    );
    let data = engine.dataset().unwrap();
    let values = |name: &str| match data.variable(name).unwrap().values() {
        Values::Numeric(v) => (0..39).map(|i| v.get(i)).collect::<Vec<_>>(),
        Values::String(_) => panic!(),
    };
    let names: Vec<&str> = data.variables().map(|v| v.name()).collect();
    assert_eq!(
        names[8..16],
        [
            "DSC_1", "DSC1_1", "DSC2_1", "DSC1_2", "DSC2_2", "DSC3_2", "cls", "sc1"
        ]
    );
    let near = |a: Option<f64>, e: f64| assert!((a.unwrap() - e).abs() < 1e-9, "{a:?} {e}");
    near(values("DSC1_1")[0], -2.0976200937918463);
    near(values("DSC2_1")[0], -1.790935956864401);
    near(values("DSC1_2")[0], 0.9191476829224842);
    near(values("DSC3_2")[0], 0.0002807672617665338);
    assert_eq!(values("DSC_1")[0], Some(1.0));
    // the ungrouped cases are classified; case 39 misses x2 and gets nothing
    assert_eq!(values("DSC_1")[36], Some(2.0));
    assert_eq!(values("DSC_1")[37], Some(1.0));
    near(values("DSC2_2")[36], 0.5401253722324487);
    assert_eq!(values("DSC_1")[38], None);
    let class = data.variable("DSC_1").unwrap();
    assert_eq!(class.value_labels().len(), 3);
    assert_eq!(class.label(), Some("Predicted group for analysis 1"));
    // the second analysis has its own names; case 39 misses x2, used there too
    assert_eq!(values("cls")[38], None);
    assert!(data.variable("pr3").is_ok() && data.variable("sc2").is_ok());
}

#[test]
fn priors_and_separate_covariances_change_the_posteriors() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        &format!(
            "{DATA}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /PRIORS=.5 2*.25 \
             /SAVE=PROBS /STATISTICS=COEFF TABLE."
        ),
    );
    let fisher = find(&tables, "Classification Function Coefficients");
    assert_near(
        &row(fisher, "(Constant)"),
        &[-22.89056109784537, -33.47014155645867, -40.1507089704742],
        1e-9,
        "Fisher constants with priors",
    );
    let data = engine.dataset().unwrap();
    let p = |name: &str| match data.variable(name).unwrap().values() {
        Values::Numeric(v) => v.get(1).unwrap(),
        Values::String(_) => panic!(),
    };
    assert_near(
        &[p("DSC1_1"), p("DSC2_1"), p("DSC3_1")],
        &[0.005383664250156457, 0.2624143667277548, 0.7322019690220888],
        1e-9,
        "posterior of case 2",
    );
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!(
            "{DATA}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /SAVE=PROBS /CLASSIFY=SEPARATE."
        ),
    );
    let data = engine.dataset().unwrap();
    let p = |name: &str| match data.variable(name).unwrap().values() {
        Values::Numeric(v) => v.get(1).unwrap(),
        Values::String(_) => panic!(),
    };
    assert_near(
        &[p("DSC1_1"), p("DSC2_1"), p("DSC3_1")],
        &[
            0.004504779673455485,
            0.15829248841298876,
            0.8372027319135558,
        ],
        1e-9,
        "separate posterior of case 2",
    );
    // priors that do not sum to 1 are rescaled with a warning
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!(
            "{DATA}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /PRIORS=2 1 1 /STATISTICS=TABLE."
        ),
    );
    assert!(engine.warnings().iter().any(|w| w.contains("rescaled")));
}

#[test]
fn weights_count_as_repeated_cases() {
    let tables = run(&format!("WEIGHT BY w.\n{ALL}"));
    let eigen = find(&tables, "Eigenvalues");
    assert_near(
        &row(eigen, "1"),
        &[
            3.538138327662894,
            79.8851516106771,
            79.8851516106771,
            0.8829752681610459,
        ],
        1e-10,
        "weighted eigenvalue",
    );
    let univ = find(&tables, "Tests of Equality of Group Means");
    assert_near(
        &row(univ, "x4"),
        &[
            0.8112978123460414,
            5.931121361293073,
            2.0,
            51.0,
            0.004831675680795532,
        ],
        1e-9,
        "weighted univariate",
    );
    let boxm = find(&tables, "Test Results");
    let values: Vec<f64> = boxm.rows.iter().map(|r| number(&r[2])).collect();
    assert_near(
        &values,
        &[
            55.69945230629214,
            2.465924913483964,
            20.0,
            9336.439448876008,
            0.0002846235815819628,
        ],
        1e-8,
        "weighted Box's M",
    );
    let raw = find(&tables, "Canonical Discriminant Function Coefficients");
    assert_near(
        &row(raw, "(Constant)"),
        &[-4.4919325106197805, -2.8362543224719445],
        1e-9,
        "weighted constants",
    );
    let results = find(&tables, "Classification Results");
    assert_eq!(row_at(results, "2", 0), [1.0, 14.0, 3.0, 18.0]);
    let stats = find(&tables, "Group Statistics");
    assert_eq!(row_at(stats, "x1", 0)[2..], [12.0, 18.0]);
}

#[test]
fn stepwise_wilks_enters_x2_x1_x4() {
    let tables =
        run("DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /METHOD=WILKS /STATISTICS=FPAIR.");
    let steps = find(&tables, "Variables Entered/Removed");
    let entered: Vec<String> = steps.rows.iter().map(|r| label(&r[1])).collect();
    assert_eq!(entered, ["x2", "x1", "x4"]);
    let lambdas: Vec<f64> = steps.rows.iter().map(|r| number(&r[3])).collect();
    assert_near(
        &lambdas,
        &[0.3344553991069075, 0.20885891591048542, 0.15036701796728522],
        1e-10,
        "lambda by step",
    );
    let wilks = find(&tables, "Wilks' Lambda");
    // the last step: Rao's F with 6 and 62 degrees of freedom
    let last = &wilks.rows[2];
    assert_near(
        &last[6..9].iter().map(number).collect::<Vec<_>>(),
        &[16.314637577682536, 6.0, 62.0],
        1e-9,
        "Rao's F",
    );
    let not_in = find(&tables, "Variables Not in the Analysis");
    let last = not_in.rows.last().unwrap();
    assert_eq!(label(&last[1]), "x3");
    assert_near(
        &[number(&last[4]), number(&last[5])],
        &[0.9760091131824281, 0.14118077008657776],
        1e-9,
        "x3 at the end",
    );
    let inside = find(&tables, "Variables in the Analysis");
    let x1 = inside
        .rows
        .iter()
        .rev()
        .find(|r| label(&r[1]) == "x1")
        .unwrap();
    assert!((number(&x1[3]) - 14.110771643739783).abs() < 1e-8);
    // the canonical functions use the three variables
    let std = find(
        &tables,
        "Standardized Canonical Discriminant Function Coefficients",
    );
    assert_eq!(std.rows.len(), 3);
    let structure = find(&tables, "Structure Matrix");
    assert!(
        structure
            .caption
            .as_ref()
            .unwrap()
            .contains("Not used in the analysis: x3")
    );
    assert!(
        tables
            .iter()
            .any(|t| t.title == "Pairwise Group Comparisons")
    );
}

#[test]
fn the_other_criteria_choose_the_first_variable() {
    // with one variable each criterion is a function of its group separation: all pick x2
    for (method, value) in [
        ("MAHAL", 2.0622891011876057),
        ("MAXMINF", 12.373734607125634),
        ("MINRESID", 1.4639822780560767),
        ("RAO", 65.66786449888248),
    ] {
        let tables = run(&format!(
            "DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /METHOD={method} /MAXSTEPS=1."
        ));
        let steps = find(&tables, "Variables Entered/Removed");
        assert_eq!(steps.rows.len(), 1, "{method}");
        assert_eq!(label(&steps.rows[0][1]), "x2", "{method}");
        assert!((number(&steps.rows[0][3]) - value).abs() < 1e-9, "{method}");
    }
    // inclusion levels: x3 forced in first (even level), x4 never (level 0)
    let tables = run(
        "DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /ANALYSIS=x3(2) x1 x2(1) x4(0) /METHOD=WILKS /HISTORY=NONE.",
    );
    assert!(
        !tables
            .iter()
            .any(|t| t.title == "Variables Entered/Removed")
    );
    let std = find(
        &tables,
        "Standardized Canonical Discriminant Function Coefficients",
    );
    let names: Vec<String> = std.rows.iter().map(|r| label(&r[0])).collect();
    assert!(names.contains(&"x3".to_string()) && !names.contains(&"x4".to_string()));
    // a high FIN enters nothing
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!("{DATA}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /METHOD=WILKS /FIN=100."),
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("entered no variable"))
    );
}

#[test]
fn select_and_classify_options() {
    let tables =
        run("DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /SELECT=s(1) /STATISTICS=TABLE.");
    let summary = find(&tables, "Analysis Case Processing Summary");
    assert_eq!(row(summary, "Valid")[0], 27.0);
    assert_eq!(row(summary, "Unselected")[0], 9.0);
    let results: Vec<&Table> = tables
        .iter()
        .filter(|t| t.title == "Classification Results")
        .collect();
    assert_eq!(results.len(), 2);
    assert!(
        results[1]
            .caption
            .as_ref()
            .unwrap()
            .starts_with("Cases Not Selected")
    );
    // the unselected cases: three per group
    let total: f64 = (1..=3)
        .map(|g| row_at(results[1], &g.to_string(), 0)[3])
        .sum();
    assert_eq!(total, 9.0);
    // UNCLASSIFIED classifies only the two cases without a group in range
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!(
            "{DATA}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /SAVE=CLASS /CLASSIFY=UNCLASSIFIED MEANSUB."
        ),
    );
    let data = engine.dataset().unwrap();
    let Values::Numeric(v) = data.variable("DSC_1").unwrap().values() else {
        panic!()
    };
    let classified: Vec<usize> = (0..39).filter(|&i| v.get(i).is_some()).collect();
    assert_eq!(classified, [36, 37]);
}

// CLASSIFY=UNSELECTED classifies the unselected cases only: no table for the selected ones
// (no NaN percentage), and the processing summary puts the selected cases on their own row,
// not on the missing-variable row. UNCLASSIFIED classifies ungrouped cases only, so there is
// no percentage of grouped cases correctly classified.
#[test]
fn classify_unselected_and_unclassified_leave_out_what_they_do_not_classify() {
    let tables = run(
        "DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /SELECT=s(1) /CLASSIFY=UNSELECTED /STATISTICS=TABLE.",
    );
    let results: Vec<&Table> = tables
        .iter()
        .filter(|t| t.title == "Classification Results")
        .collect();
    assert_eq!(results.len(), 1);
    let caption = results[0].caption.clone().unwrap_or_default();
    assert!(
        caption.starts_with("Cases Not Selected") && !caption.contains("NaN"),
        "{caption}"
    );
    let summary = find(&tables, "Classification Processing Summary");
    assert_eq!(
        row(summary, "At least one missing discriminating variable")[0],
        0.0
    );
    let processed = row(summary, "Processed")[0];
    let left_out = row(summary, "Selected cases (CLASSIFY=UNSELECTED)")[0];
    let note = summary.caption.as_deref().unwrap();
    assert!(note.ends_with("0 among the unselected cases."), "{note}");
    assert_eq!(left_out + row(summary, "Used in Output")[0], processed);
    let tables = run(
        "DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /CLASSIFY=UNCLASSIFIED /STATISTICS=TABLE.",
    );
    let results = find(&tables, "Classification Results");
    let caption = results.caption.clone().unwrap_or_default();
    assert!(
        !caption.contains("NaN") && !caption.contains("correctly classified"),
        "{caption}"
    );
    let summary = find(&tables, "Classification Processing Summary");
    assert_eq!(
        row(summary, "At least one missing discriminating variable")[0],
        0.0
    );
    assert_eq!(
        row(summary, "Grouped cases (CLASSIFY=UNCLASSIFIED)")[0],
        37.0
    );
    assert_eq!(row(summary, "Used in Output")[0], 2.0);
}

// Without SELECT every case is selected, so CLASSIFY=UNSELECTED classifies none: no
// classification tables, and a warning says why.
#[test]
fn classify_unselected_without_select_shows_no_classification() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        &format!(
            "{DATA}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /SAVE CLASS=cls \
             /CLASSIFY=UNSELECTED /STATISTICS=TABLE CROSSVALID /PLOT=CASES COMBINED SEPARATE MAP."
        ),
    );
    assert!(
        tables.iter().all(|t| t.title != "Classification Results"
            && t.title != "Classification Processing Summary"
            && t.title != "Casewise Statistics"),
        "{:?}",
        tables.iter().map(|t| &t.title).collect::<Vec<_>>()
    );
    assert!(engine.dataset().unwrap().variable_index("cls").is_none());
    assert_eq!(engine.take_charts().len(), 1); // The territorial map needs no cases.
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("CLASSIFY=UNSELECTED without SELECT leaves no case to classify")),
        "{:?}",
        engine.warnings()
    );
}

#[test]
fn unselected_warns_when_only_a_later_analysis_requests_save_without_select() {
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!(
            "{DATA}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 \
             /ANALYSIS=x1 x2 /ANALYSIS=x3 x4 /SAVE CLASS=out /CLASSIFY=UNSELECTED."
        ),
    );
    assert!(engine.dataset().unwrap().variable_index("out").is_none());
    assert_eq!(engine.warnings().len(), 1);
    assert!(engine.warnings()[0].contains("UNSELECTED without SELECT"));
}

#[test]
fn crossvalid_respects_the_cases_chosen_for_classification() {
    for (select, class, ids) in [
        ("/SELECT=s(1)", "UNSELECTED", 28..=36),
        ("", "UNCLASSIFIED", 37..=38),
    ] {
        let mut engine = Engine::default();
        let source = format!("{DATA}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 {select}");
        let tables = run_on(
            &mut engine,
            &format!(
                "{source} /ANALYSIS=x1 x2 /ANALYSIS=x3 x4 /CLASSIFY={class} \
                 /STATISTICS=TABLE CROSSVALID /PLOT=CASES."
            ),
        );
        let warnings: Vec<_> = engine
            .warnings()
            .iter()
            .filter(|w| w.contains("CROSSVALID"))
            .collect();
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains(class));
        let results: Vec<_> = tables
            .iter()
            .filter(|t| t.title == "Classification Results")
            .collect();
        assert_eq!(results.len(), 2);
        for t in results {
            assert_eq!(label(&t.rows[0][0]), "Original");
            assert!(t.rows.iter().all(|r| label(&r[0]) != "Cross-validated"));
            let note = t.caption.as_deref().unwrap();
            assert!(!note.to_lowercase().contains("cross"));
            if class == "UNSELECTED" {
                assert!(note.starts_with("Cases Not Selected"));
            }
        }
        let cases: Vec<_> = tables
            .iter()
            .filter(|t| t.title == "Casewise Statistics")
            .collect();
        assert_eq!(cases.len(), 2);
        for t in cases {
            assert_eq!(t.row_headers, 1);
            assert_eq!(t.columns.len(), 12);
            assert!(
                t.rows
                    .iter()
                    .map(|r| number(&r[0]))
                    .eq(ids.clone().map(f64::from))
            );
        }
        let mut engine = Engine::default();
        let tables = run_on(
            &mut engine,
            &format!(
                "{source} /ANALYSIS=x1 x2 /METHOD=WILKS /FIN=100 /ANALYSIS=x3 x4 \
                 /CLASSIFY={class} /STATISTICS=CROSSVALID."
            ),
        );
        assert!(
            engine
                .warnings()
                .iter()
                .any(|w| w.contains("analysis 1 entered no variable"))
        );
        assert!(engine.warnings().iter().any(|w| w.contains("CROSSVALID")));
        assert!(
            tables
                .iter()
                .all(|t| !t.title.starts_with("Classification"))
        );
    }
}

#[test]
fn errors() {
    let mut engine = Engine::default();
    let (commands, _) = parse(&format!(
        "{DATA}DISCRIMINANT GROUPS=g(1,1) /VARIABLES=x1 x2.\n"
    ));
    let last = commands.last().unwrap();
    let mut result = Ok(Vec::new());
    for c in &commands {
        result = engine.execute(&c.command);
    }
    let _ = last;
    assert!(result.unwrap_err().to_string().contains("two groups"));
}

#[test]
fn casewise_listing_adds_the_cross_validated_rows() {
    let tables = run("DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 \
                      /STATISTICS=CROSSVALID /PLOT=CASES(6).");
    let t = find(&tables, "Casewise Statistics");
    assert_eq!(t.rows.len(), 12);
    assert_eq!(label(&t.rows[0][0]), "Original");
    assert_eq!(label(&t.rows[6][0]), "Cross-validated");
    // R, the rule refitted without each case (MASS::lda with CV=TRUE agrees on the class and
    // the highest posterior to 1e-15): case, actual, highest group, its posterior and squared
    // distance, second group, its posterior and squared distance
    let want = [
        (
            1.0,
            "1",
            "1",
            0.834126289052715,
            5.52022950880264,
            "2",
            0.16543054486511535,
            8.75589626555221,
        ),
        (
            2.0,
            "2",
            "3**",
            0.889851008674512,
            3.49145234038044,
            "2",
            0.10725715917225577,
            7.72310181029921,
        ),
        (
            3.0,
            "3",
            "3",
            0.989629228027513,
            4.57627465629617,
            "2",
            0.01037018052848938,
            13.69306650633551,
        ),
        (
            4.0,
            "1",
            "1",
            0.997772834405225,
            1.04351766482275,
            "3",
            0.00128470137756124,
            14.35351632327911,
        ),
        (
            5.0,
            "2",
            "2",
            0.951060991237800,
            1.87124998122744,
            "3",
            0.04703642524766947,
            7.88456175615641,
        ),
        (
            6.0,
            "3",
            "3",
            0.741364385671167,
            7.72101784857316,
            "2",
            0.24033818803599907,
            9.97390825794568,
        ),
    ];
    for (i, w) in want.iter().enumerate() {
        let r = &t.rows[6 + i];
        assert_eq!(number(&r[1]), w.0);
        assert_eq!(label(&r[2]), w.1);
        assert_eq!(label(&r[3]), w.2);
        assert!(matches!(r[4], Cell::Empty) && matches!(r[5], Cell::Empty));
        assert_near(
            &[number(&r[6]), number(&r[7]), number(&r[9]), number(&r[10])],
            &[w.3, w.4, w.6, w.7],
            1e-9,
            "cross-validated case",
        );
        assert_eq!(label(&r[8]), w.5);
        assert!(r[11..].iter().all(|c| matches!(c, Cell::Empty)));
    }
    // without CROSSVALID the table keeps its old shape
    let plain = run("DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /PLOT=CASES(6).");
    let t = find(&plain, "Casewise Statistics");
    assert_eq!(t.rows.len(), 6);
    assert_eq!(t.columns.len(), 12);
}

/// R (check on the 36 analysis cases): the functions with V' W V = I, the standardized
/// coefficients V sqrt(diag W), the structure W V / sqrt(diag W), and a varimax K from
/// varimax(normalize = FALSE) on the Kaiser-normalized rows (rows divided by the root of the
/// squared multiple correlation for the coefficients, by the root of the row sum of squares for
/// the structure); columns ordered by the variance of the rotated function, each with a positive
/// column sum.
#[test]
fn rotation_of_the_coefficients_matches_varimax_in_r() {
    let tables = run("DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /ROTATE=COEFF.");
    let k = find(&tables, "Rotation Transformation Matrix");
    assert_near(
        &row(k, "Function 1"),
        &[0.858990511295, 0.511991505306],
        1e-6,
        "K row 1",
    );
    assert_near(
        &row(k, "Function 2"),
        &[0.511991505306, -0.858990511295],
        1e-6,
        "K row 2",
    );
    assert_near(
        &row(k, "% of Variance"),
        &[63.4411920814, 36.5588079186],
        1e-6,
        "variance shares",
    );
    let d = find(
        &tables,
        "Rotated Standardized Canonical Discriminant Function Coefficients",
    );
    for (name, want) in [
        ("x1", [0.2082591831068, 1.0237785718565]),
        ("x2", [1.0440792445971, 0.0825991319451]),
        ("x3", [-0.1092642490142, -0.3245837523825]),
        ("x4", [-0.0680188523942, -0.7145391557569]),
    ] {
        assert_near(&row(d, name), &want, 1e-6, name);
    }
    let r = find(&tables, "Rotated Structure Matrix");
    for (name, want) in [
        ("x1", [0.00872218443658, 0.658559717966]),
        ("x2", [0.98077391160875, -0.179836669348]),
        ("x3", [0.22025384826278, -0.232072866469]),
        ("x4", [0.02582061257914, -0.371299377055]),
    ] {
        assert_near(&row(r, name), &want, 1e-6, name);
    }
    // the unrotated tables are still there and unchanged
    let plain = find(&tables, "Structure Matrix");
    assert_near(
        &row(plain, "x1"),
        &[0.3446692550039, -0.561230864515],
        1e-6,
        "structure",
    );
}

#[test]
fn rotation_of_the_structure_matches_varimax_in_r() {
    let tables = run("DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /ROTATE=STRUCTURE.");
    let k = find(&tables, "Rotation Transformation Matrix");
    assert_near(
        &row(k, "Function 1"),
        &[0.78322536957, 0.62173790335],
        1e-6,
        "K row 1",
    );
    assert_near(
        &row(k, "% of Variance"),
        &[56.4103477595, 43.5896522405],
        1e-6,
        "variance shares",
    );
    let d = find(
        &tables,
        "Rotated Standardized Canonical Discriminant Function Coefficients",
    );
    assert_near(
        &row(d, "x2"),
        &[1.0238041396500, 0.220792140331],
        1e-6,
        "x2",
    );
    let r = find(&tables, "Rotated Structure Matrix");
    assert_near(
        &row(r, "x2"),
        &[0.9959820288329, -0.047733547704],
        1e-6,
        "x2 structure",
    );
    // the structure table comes before the coefficients for STRUCTURE
    let at = |title: &str| tables.iter().position(|t| t.title == title).unwrap();
    assert!(
        at("Rotated Structure Matrix")
            < at("Rotated Standardized Canonical Discriminant Function Coefficients")
    );
    // ROTATE=NONE gives none of these
    let none = run("DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /ROTATE=NONE.");
    assert!(none.iter().all(|t| !t.title.contains("Rotat")));
}

fn cells_text(engine: &Engine, name: &str) -> Vec<String> {
    let data = engine.dataset().unwrap();
    match data.variable(name).unwrap().values() {
        Values::String(v) => (0..data.case_count())
            .map(|k| v.get(k).trim().to_string())
            .collect(),
        Values::Numeric(_) => panic!("{name} is numeric"),
    }
}

// R on the 36 analysis cases: group means, and the pooled within-groups deviations
// sqrt(diag(W) / (n - g)) and correlations cov2cor(W).
#[test]
fn matrix_out_holds_the_group_counts_means_and_the_pooled_deviations_and_correlations() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        &format!("{DATA}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /MATRIX=OUT(*)."),
    );
    // the analysis is shown as usual
    assert!(
        tables
            .iter()
            .any(|t| t.title == "Group Statistics" || t.title == "Wilks' Lambda")
    );
    let names: Vec<String> = engine
        .dataset()
        .unwrap()
        .variable_names()
        .map(str::to_string)
        .collect();
    assert_eq!(names, ["ROWTYPE_", "g", "VARNAME_", "x1", "x2", "x3", "x4"]);
    assert_eq!(
        cells_text(&engine, "ROWTYPE_"),
        [
            "N", "N", "N", "COUNT", "COUNT", "COUNT", "MEAN", "MEAN", "MEAN", "STDDEV", "CORR",
            "CORR", "CORR", "CORR"
        ]
    );
    let group = cells_number(&engine, "g");
    assert_eq!(
        group,
        [
            Some(1.0),
            Some(2.0),
            Some(3.0),
            Some(1.0),
            Some(2.0),
            Some(3.0),
            Some(1.0),
            Some(2.0),
            Some(3.0),
            None,
            None,
            None,
            None,
            None
        ]
    );
    let x1 = cells_number(&engine, "x1");
    let near = |a: Option<f64>, b: f64| (a.unwrap() - b).abs() < 1e-9;
    assert!(near(x1[0], 12.0) && near(x1[5], 12.0));
    assert!(near(x1[7], 7.383333333333333) && near(x1[8], 6.25));
    assert!(near(x1[9], 1.205490385987));
    assert!(near(x1[10], 1.0) && near(cells_number(&engine, "x2")[10], -0.1429916950971));
    assert!(near(cells_number(&engine, "x4")[9], 1.105792827693));
    assert!(near(cells_number(&engine, "x4")[12], 0.2071996909324));
    assert_eq!(
        cells_text(&engine, "VARNAME_")[10..],
        ["x1", "x2", "x3", "x4"]
    );
}

/// With BOXM, GCOV or SEPARATE the STDDEV and CORR records are those of each group's own cases,
/// carrying the group value: R's sd and cor of the cases of each group.
#[test]
fn matrix_out_with_boxm_holds_the_groups_own_deviations_and_correlations() {
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!(
            "{DATA}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /STATISTICS=BOXM /MATRIX=OUT(*)."
        ),
    );
    let types = cells_text(&engine, "ROWTYPE_");
    assert_eq!(types.iter().filter(|t| *t == "STDDEV").count(), 3);
    assert_eq!(types.iter().filter(|t| *t == "CORR").count(), 12);
    let groups = cells_number(&engine, "g");
    assert!(groups.iter().skip(9).all(Option::is_some), "{groups:?}");
    assert!(
        !engine
            .warnings()
            .iter()
            .any(|w| w.contains("pooled STDDEV")),
        "{:?}",
        engine.warnings()
    );
}

/// An analysis of within-cell matrix materials equals the analysis of the cases, with Box's M,
/// the covariance matrices of the groups and the classification by separate covariances.
#[test]
fn within_cell_matrix_materials_give_the_separate_group_analysis() {
    let options = "/STATISTICS=MEAN STDDEV BOXM GCOV COEFF TABLE /CLASSIFY=SEPARATE /PRIORS=SIZE";
    let path = matrix_path("within");
    let mut engine = Engine::default();
    let on_cases = run_on(
        &mut engine,
        &format!(
            "{DATA}WEIGHT BY w.\nDISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 {options}
             /MATRIX=OUT('{path}')."
        ),
    );
    let from_matrix = run_on(
        &mut engine,
        &format!("DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 {options} /MATRIX=IN('{path}')."),
    );
    let mut compared = 0;
    for title in [
        "Log Determinants",
        "Test Results",
        "Covariance Matrices",
        "Classification Results",
        "Eigenvalues",
        "Wilks' Lambda",
        "Group Statistics",
    ] {
        let (a, b) = (find(&on_cases, title), find(&from_matrix, title));
        let (a, b) = (cells_of(a), cells_of(b));
        assert_eq!(a.len(), b.len(), "{title}");
        for (ra, rb) in a.iter().zip(&b) {
            for (ca, cb) in ra.iter().zip(rb) {
                match (ca, cb) {
                    (Ok(x), Ok(y)) => assert!((x - y).abs() <= 1e-7 * x.abs().max(1.0), "{title}"),
                    _ => assert_eq!(ca, cb, "{title}"),
                }
            }
        }
        compared += 1;
    }
    assert_eq!(compared, 7);
}

/// Every cell of a table, as text for the words and the number for the numbers.
fn cells_of(table: &Table) -> Vec<Vec<Result<f64, String>>> {
    table
        .rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|c| match c {
                    Cell::Number(n) => Ok(*n),
                    other => Err(label(other)),
                })
                .collect()
        })
        .collect()
}

/// An analysis of the matrix a run wrote gives the tables of the run on the cases: the tables
/// that need cases (the case summary, the classification) are not made, the rest agree.
#[test]
fn an_analysis_from_matrix_materials_equals_the_analysis_of_the_cases() {
    let options = "/STATISTICS=MEAN UNIVF COEFF RAW CORR COV TCOV FPAIR /PRIORS=SIZE";
    for (weight, method) in [
        ("", "/METHOD=DIRECT"),
        ("WEIGHT BY w.\n", "/METHOD=DIRECT"),
        ("WEIGHT BY w.\n", "/METHOD=WILKS /HISTORY"),
        ("", "/METHOD=MAHAL /PIN=0.2 /POUT=0.3"),
        ("WEIGHT BY w.\n", "/METHOD=RAO"),
    ] {
        let mut engine = Engine::default();
        let on_cases = run_on(
            &mut engine,
            &format!(
                "{DATA}{weight}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 {method} {options}
                 /MATRIX=OUT(*)."
            ),
        );
        let from_matrix = run_on(
            &mut engine,
            &format!(
                "DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 {method} {options} /MATRIX=IN(*)."
            ),
        );
        assert!(
            from_matrix
                .iter()
                .all(|t| t.title != "Analysis Case Processing Summary")
        );
        assert!(from_matrix.len() > 6, "{method}");
        // the tables come in the same order, without the ones that need cases
        let reference: Vec<&Table> = on_cases
            .iter()
            .filter(|t| t.title != "Analysis Case Processing Summary")
            .collect();
        assert_eq!(reference.len(), from_matrix.len(), "{method}");
        let mut compared = 0;
        for (table, reference) in from_matrix.iter().zip(reference) {
            assert_eq!(table.title, reference.title, "{method}");
            // the standard deviations of a group are the pooled ones when the matrix is
            if table.title == "Group Statistics" {
                continue;
            }
            let (a, b) = (cells_of(reference), cells_of(table));
            assert_eq!(a.len(), b.len(), "{method}: {}", table.title);
            for (ra, rb) in a.iter().zip(&b) {
                for (ca, cb) in ra.iter().zip(rb) {
                    match (ca, cb) {
                        (Ok(x), Ok(y)) => assert!(
                            (x - y).abs() <= 1e-8 * x.abs().max(1.0),
                            "{method}: {}: {x} against {y}",
                            table.title
                        ),
                        _ => assert_eq!(ca, cb, "{method}: {}", table.title),
                    }
                }
            }
            compared += 1;
        }
        assert!(compared > 5, "{method}: {compared} tables compared");
    }
}

fn matrix_path(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("statscraft-disc-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("m.sav").display().to_string()
}

/// A matrix file of another dataset classifies the cases of the active dataset by its functions:
/// the matrix of the very cases classifies them as the analysis of those cases does.
#[test]
fn a_matrix_file_classifies_the_active_dataset() {
    let path = matrix_path("classify");
    let options = "/STATISTICS=TABLE /PRIORS=SIZE";
    let mut engine = Engine::default();
    let on_cases = run_on(
        &mut engine,
        &format!(
            "{DATA}WEIGHT BY w.\nDISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 {options}
             /MATRIX=OUT('{path}')."
        ),
    );
    let from_matrix = run_on(
        &mut engine,
        &format!("DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 {options} /MATRIX=IN('{path}')."),
    );
    let mut compared = 0;
    for title in [
        "Classification Processing Summary",
        "Prior Probabilities for Groups",
        "Classification Results",
        "Wilks' Lambda",
        "Eigenvalues",
    ] {
        let (a, b) = (find(&on_cases, title), find(&from_matrix, title));
        let (a, b) = (cells_of(a), cells_of(b));
        assert_eq!(a.len(), b.len(), "{title}");
        for (ra, rb) in a.iter().zip(&b) {
            for (ca, cb) in ra.iter().zip(rb) {
                match (ca, cb) {
                    (Ok(x), Ok(y)) => assert!((x - y).abs() <= 1e-8 * x.abs().max(1.0), "{title}"),
                    _ => assert_eq!(ca, cb, "{title}"),
                }
            }
        }
        compared += 1;
    }
    assert_eq!(compared, 5);
}

#[test]
fn matrix_input_is_checked() {
    let path = matrix_path("checks");
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!("{DATA}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /MATRIX=OUT('{path}')."),
    );
    let fails = |engine: &mut Engine, source: &str| {
        let (commands, errors) = parse(source);
        assert!(errors.is_empty(), "{errors:?}");
        engine
            .execute(&commands[0].command)
            .unwrap_err()
            .to_string()
    };
    for (source, text) in [
        (
            format!(
                "DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /STATISTICS=CROSSVALID /MATRIX=IN('{path}')."
            ),
            "no cases to leave out",
        ),
        (
            format!(
                "DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /STATISTICS=BOXM /MATRIX=IN('{path}')."
            ),
            "own covariance matrices",
        ),
        (
            format!("DISCRIMINANT GROUPS=s(1,3) /VARIABLES=x1 TO x4 /MATRIX=IN('{path}')."),
            "not between ROWTYPE_ and VARNAME_",
        ),
        (
            format!("DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /MATRIX=IN('{path}.nope')."),
            "",
        ),
    ] {
        let message = fails(&mut engine, &source);
        assert!(message.contains(text), "{source}: {message}");
    }
}

#[test]
fn a_matrix_that_is_the_dataset_has_no_cases_to_classify() {
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!("{DATA}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /MATRIX=OUT(*)."),
    );
    let tables = run_on(
        &mut engine,
        "DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /STATISTICS=TABLE /MATRIX=IN(*).",
    );
    assert!(
        tables
            .iter()
            .all(|t| !t.title.starts_with("Classification R"))
    );
    assert!(
        tables
            .iter()
            .all(|t| t.title != "Classification Processing Summary")
    );
    assert!(tables.iter().any(|t| t.title == "Eigenvalues"));
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("no cases to classify")),
        "{:?}",
        engine.warnings()
    );
}

/// A variable that is constant in a group has no correlations there: the record holds 1 on the
/// diagonal and 0 elsewhere, not a missing value, so the matrix reads back.
#[test]
fn a_constant_variable_in_a_group_leaves_no_missing_correlation() {
    let data = "DATA LIST FREE / g x1 x2.
BEGIN DATA
1 1.0 3 1 2.0 3 1 4.0 3 1 3.0 3
2 5.0 1 2 6.0 4 2 4.0 2 2 7.0 5
3 2.0 6 3 3.0 2 3 1.0 5 3 4.0 8
END DATA.
";
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!(
            "{data}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 x2 /STATISTICS=GCOV /MATRIX=OUT(*)."
        ),
    );
    for name in ["x1", "x2"] {
        assert!(
            cells_number(&engine, name)
                .iter()
                .all(|v| v.is_none_or(f64::is_finite))
        );
    }
    let tables = run_on(
        &mut engine,
        "DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 x2 /STATISTICS=GCOV /MATRIX=IN(*).",
    );
    assert!(tables.iter().any(|t| t.title == "Eigenvalues"));
}

/// Two groups of five and one case in group 3, invented.
const SMALL: &str = "DATA LIST FREE / g x y.
BEGIN DATA
1 2.0 3.1
1 3.0 2.2
1 4.0 4.5
1 5.0 3.9
1 3.5 5.0
2 6.0 6.2
2 7.0 5.1
2 8.0 7.4
2 6.5 8.0
2 7.5 6.9
";

fn numbers_from(row: &[Cell], at: &[usize]) -> Vec<f64> {
    at.iter()
        .map(|&i| match &row[i] {
            Cell::Number(n) => *n,
            _ => f64::NAN,
        })
        .collect()
}

#[test]
fn cross_validation_leaves_out_a_group_that_the_left_out_case_empties() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        &format!(
            "{SMALL}3 4.0 9.0\nEND DATA.\nDISCRIMINANT GROUPS=g(1,3) /VARIABLES=x y \
             /STATISTICS=TABLE CROSSVALID /PLOT=CASES."
        ),
    );
    // R (lab/oracles/fix-discrim-audit/precise.R): without case 11 only groups 1 and 2 are
    // left; its squared distances under their pooled rule are 23.54 and 20.61, so it goes to 2
    let t = find(&tables, "Casewise Statistics");
    let row = &t.rows[21];
    assert_eq!(label(&row[0]), "");
    assert_eq!(label(&row[3]), "2**");
    assert_eq!(label(&row[8]), "1");
    assert_near(
        &numbers_from(row, &[1, 6, 7, 9, 10]),
        &[
            11.0,
            0.812540975776788,
            20.6094545454545,
            0.187459024223212,
            23.5426666666667,
        ],
        1e-9,
        "case 11 cross-validated",
    );
    let caption = find(&tables, "Classification Results")
        .caption
        .clone()
        .unwrap();
    assert!(
        caption.contains("90.9% of cross-validated grouped cases correctly classified"),
        "{caption}"
    );
    assert!(engine.warnings().is_empty(), "{:?}", engine.warnings());

    // with two groups, leaving out the lone case of group 3 leaves one group: no rule, so the
    // case is left out of the cross-validated results with a warning
    let tables = run_on(
        &mut engine,
        &format!(
            "{}3 4.0 9.0\nEND DATA.\nDISCRIMINANT GROUPS=g(2,3) /VARIABLES=x y \
             /STATISTICS=TABLE CROSSVALID.",
            SMALL.replace("\n1 ", "\n0 ")
        ),
    );
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("case 11 cannot be cross-validated")),
        "{:?}",
        engine.warnings()
    );
    // the five cases of group 2 are the whole cross-validated count
    let t = find(&tables, "Classification Results");
    let total: f64 = t
        .rows
        .iter()
        .skip_while(|r| label(&r[0]) != "Cross-validated")
        .take(2)
        .map(|r| *numbers_from(r, &[r.len() - 1]).first().unwrap())
        .sum();
    assert_eq!(total, 5.0, "{:?}", t.rows);
}

#[test]
fn include_keeps_a_missing_group_code_out_of_the_analysis() {
    let tables = run_on(
        &mut Engine::default(),
        &format!(
            "{SMALL}3 4.0 9.0\n3 5.0 8.0\n3 3.0 7.5\nEND DATA.\nMISSING VALUES g (3).\n\
             DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x y /MISSING=INCLUDE."
        ),
    );
    // R (lab/oracles/w2a-discriminant-audit/include_group.R): groups 1 and 2 alone give one
    // function with eigenvalue 4.792538
    let t = find(&tables, "Eigenvalues");
    assert_eq!(t.rows.len(), 1);
    assert!(
        (row(t, "1")[0] - 4.792538).abs() < 1e-6,
        "{:?}",
        row(t, "1")
    );
}

#[test]
fn separate_covariances_use_the_functions_a_singular_group_keeps() {
    let mut engine = Engine::default();
    let tables = run_on(
        &mut engine,
        &format!(
            "{SMALL}3 4.0 9.0\n3 5.0 8.0\nEND DATA.\nDISCRIMINANT GROUPS=g(1,3) /VARIABLES=x y \
             /CLASSIFY=SEPARATE /PLOT=CASES."
        ),
    );
    // R (lab/oracles/fix-discrim-audit/precise.R): the two cases of group 3 give a rank 1
    // covariance of the functions, so that group uses function 1 alone
    assert!(
        engine
            .warnings()
            .iter()
            .any(|w| w.contains("singular in group 3, so function 2 is left out")),
        "{:?}",
        engine.warnings()
    );
    let t = find(&tables, "Casewise Statistics");
    let want = [
        (5, "2", 0.759656275887300, "3", 0.192193228246914),
        (6, "3**", 0.708329450671523, "2", 0.286888587349303),
    ];
    for (r, top, p1, second, p2) in want {
        let row = &t.rows[r];
        assert_eq!(label(&row[2]), top);
        assert_eq!(label(&row[7]), second);
        assert_near(&numbers_from(row, &[5, 8]), &[p1, p2], 1e-9, "posteriors");
    }
    // case 11 belongs to group 3: one degree of freedom there, squared distance 0.5
    assert_near(
        &numbers_from(&t.rows[10], &[4, 5, 6]),
        &[1.0, 0.999997804566248, 0.5],
        1e-9,
        "case 11",
    );
}

#[test]
fn outfile_missing_predictors_use_analysis_means_in_function_order() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("model");
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        &format!(
            "{DATA}WEIGHT BY w.\nDISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 \
         /ANALYSIS=x4 x2 /SAVE SCORES=sc PROBS=pr /OUTFILE MODEL('{}') /CLASSIFY=MEANSUB.",
            file.display()
        ),
    );
    let model: serde_json::Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    assert_eq!(model["meansub"], true);
    assert_eq!(model["variables"], serde_json::json!(["x4", "x2"]));
    let num = |v: &serde_json::Value| v.as_f64().unwrap();
    let means = &model["means"];
    assert_near(
        &[num(&means[0]), num(&means[1])],
        &[305.8 / 54.0, 236.0 / 54.0],
        1e-10,
        "analysis means",
    );
    let scores: Vec<_> = model["functions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let b = &f["coefficients"];
            num(&f["constant"]) + num(&b[0]) * 5.0 + num(&b[1]) * num(&means[1])
        })
        .collect();
    let saved = |name| crate::common::values(&engine, name)[38].unwrap();
    assert_near(&scores, &[saved("sc1"), saved("sc2")], 1e-10, "scores");
    let mut probs: Vec<_> = (0..3)
        .map(|j| {
            let d: f64 = scores
                .iter()
                .enumerate()
                .map(|(k, x)| (x - num(&model["centroids"][j][k])).powi(2))
                .sum();
            num(&model["priors"][j]) * (-d / 2.0).exp()
        })
        .collect();
    let total: f64 = probs.iter().sum();
    for p in &mut probs {
        *p /= total;
    }
    assert_near(
        &probs,
        &[saved("pr1"), saved("pr2"), saved("pr3")],
        1e-10,
        "saved probabilities",
    );
    assert_near(
        &probs,
        &[0.09778644697653645, 0.781172726656528, 0.12104082636693561],
        1e-9,
        "pooled distances in the two original variables",
    );
}

#[test]
fn skipped_outfile_block_reserves_its_path() {
    let temp = tempfile::tempdir().unwrap();
    let keep = temp.path().join("keep.json");
    std::fs::write(&keep, "keep").unwrap();
    let source = format!(
        "{DATA}CD '{}'.\nDISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 \
         /METHOD=WILKS /FIN=100 /OUTFILE MODEL('keep.json') \
         /ANALYSIS=x1 x2 /OUTFILE MODEL('./keep.json')",
        temp.path().display()
    );
    let result = crate::common::execute_all(&mut Engine::default(), &format!("{source}."));
    assert!(
        std::fs::read(&keep).unwrap() == b"keep",
        "block overwrote sentinel: {result:?}"
    );
    assert!(result.unwrap_err().contains("same file"));

    run_on(
        &mut Engine::default(),
        &format!("{source} /OUTFILE MODEL('other.json')."),
    );
    assert_eq!(std::fs::read_to_string(keep).unwrap(), "keep");
    let model: serde_json::Value =
        serde_json::from_slice(&std::fs::read(temp.path().join("other.json")).unwrap()).unwrap();
    assert_eq!(model["analysis"], 2);
}

/// OUTFILE MODEL writes each analysis block as a JSON model file. Scoring case 2 from the file
/// alone (the functions, centroids and priors; with SEPARATE the inverse covariance matrices and
/// determinants of the functions) gives the independent posteriors of the test above. Under
/// SPLIT FILE OUTFILE is an error, as the manual says.
#[test]
fn outfile_model_scores_a_case_as_the_analysis_does() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    run(&format!(
        "CD '{}'.\n\
         DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /PRIORS=.5 2*.25 \
         /OUTFILE MODEL('pooled.json') /ANALYSIS=x1 x2 /OUTFILE MODEL='second.json'.\n\
         DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /OUTFILE MODEL('separate.json') \
         /CLASSIFY=SEPARATE.",
        dir.display()
    ));
    let read = |name: &str| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(dir.join(name)).unwrap()).unwrap()
    };
    let numbers = |v: &serde_json::Value| -> Vec<f64> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect()
    };
    let case2 = [4.9, 5.6, 3.6, 3.9];
    let posterior = |model: &serde_json::Value| -> Vec<f64> {
        let scores: Vec<f64> = model["functions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| {
                let b = numbers(&f["coefficients"]);
                f["constant"].as_f64().unwrap()
                    + b.iter().zip(&case2).map(|(b, x)| b * x).sum::<f64>()
            })
            .collect();
        let priors = numbers(&model["priors"]);
        let weights: Vec<f64> = model["centroids"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(j, centroid)| {
                let d: Vec<f64> = numbers(centroid)
                    .iter()
                    .zip(&scores)
                    .map(|(c, s)| s - c)
                    .collect();
                let (chi, det) = match model["classify"].as_str().unwrap() {
                    "pooled" => (d.iter().map(|v| v * v).sum::<f64>(), 1.0),
                    _ => {
                        let group = &model["separate"][j];
                        let inverse: Vec<Vec<f64>> = group["inverse"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(numbers)
                            .collect();
                        let chi = (0..d.len())
                            .map(|a| {
                                (0..d.len())
                                    .map(|b| d[a] * inverse[a][b] * d[b])
                                    .sum::<f64>()
                            })
                            .sum::<f64>();
                        (chi, group["determinant"].as_f64().unwrap())
                    }
                };
                priors[j] * (-chi / 2.0).exp() / det.sqrt()
            })
            .collect();
        let sum: f64 = weights.iter().sum();
        weights.iter().map(|w| w / sum).collect()
    };
    let keep = dir.join("keep.json");
    std::fs::write(&keep, "keep").unwrap();
    let error = crate::common::run_error(&format!(
        "{DATA}CD '{}'.\nDISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 \
         /OUTFILE MODEL('keep.json') /ANALYSIS=x1 x2 /OUTFILE MODEL='./keep.json'.",
        dir.display()
    ));
    assert!(error.contains("same file"), "{error}");
    std::fs::create_dir(dir.join("folder")).unwrap();
    let error = crate::common::run_error(&format!(
        "{DATA}CD '{}'.\nDISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 \
         /OUTFILE MODEL('ok.json') /ANALYSIS=x1 x2 /OUTFILE MODEL='folder'.",
        dir.display()
    ));
    assert!(
        error.contains("cannot write") && error.contains("folder"),
        "{error}"
    );
    assert_eq!(read("ok.json")["analysis"], 1);
    let mut empty = Engine::default();
    run_on(
        &mut empty,
        &format!(
            "{DATA}DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /METHOD=WILKS /FIN=100 /OUTFILE MODEL('{}').",
            keep.display()
        ),
    );
    assert!(
        empty
            .warnings()
            .iter()
            .any(|w| w.contains("OUTFILE is not written"))
    );
    assert_eq!(std::fs::read_to_string(keep).unwrap(), "keep");
    let pooled = read("pooled.json");
    assert_eq!(pooled["format"], "statscraft-discriminant-model");
    assert_eq!(pooled["analysis"], 1);
    assert_eq!(pooled["groups"]["variable"], "g");
    assert_eq!(
        pooled["groups"]["values"],
        serde_json::json!([1.0, 2.0, 3.0])
    );
    assert_eq!(
        pooled["variables"],
        serde_json::json!(["x1", "x2", "x3", "x4"])
    );
    assert_eq!(pooled["classify"], "pooled");
    assert_eq!(pooled["meansub"], false);
    assert!(pooled.get("means").is_none());
    assert_near(
        &posterior(&pooled),
        &[0.005383664250156457, 0.2624143667277548, 0.7322019690220888],
        1e-9,
        "posterior of case 2 from the file",
    );
    let second = read("second.json");
    assert_eq!(second["analysis"], 2);
    assert_eq!(second["variables"], serde_json::json!(["x1", "x2"]));
    let separate = read("separate.json");
    assert_eq!(separate["classify"], "separate");
    assert_near(
        &posterior(&separate),
        &[
            0.004504779673455485,
            0.15829248841298876,
            0.8372027319135558,
        ],
        1e-9,
        "separate posterior of case 2 from the file",
    );
    let (commands, errors) = parse(&format!(
        "{DATA}SORT CASES BY s.\nSPLIT FILE BY s.\n\
         DISCRIMINANT GROUPS=g(1,3) /VARIABLES=x1 TO x4 /OUTFILE MODEL('{}').",
        dir.join("split.json").display()
    ));
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let error = commands
        .iter()
        .find_map(|c| engine.execute(&c.command).err())
        .expect("an error");
    assert!(error.0.contains("SPLIT FILE"), "{}", error.0);
    assert!(!dir.join("split.json").exists());
}
