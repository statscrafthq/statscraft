//! ALSCAL on synthetic proximities. The expected S-stress values are minima found by a
//! general-purpose optimizer (used as a black box) of S-stress written directly as a function
//! of the coordinates: at the ratio level one minus the squared cosine of the squared
//! distances and the squared data, at the ordinal level one minus the share of the squared
//! distances that their monotone regression on the data keeps, started from classical
//! scaling. Exact cases: distances of points in a plane are recovered with S-stress 0.

use crate::common::JUDGES;
use crate::common::run as run_on;
use crate::common::{number, table};
use statscraft_engine::{Cell, Engine, Table};
use statscraft_syntax::parse;

/// Eight made-up places: their straight-line distances with some noise, rounded.
const PLACES: &str = "DATA LIST FREE /o1 TO o8.
BEGIN DATA.
0 4.92 4.54 3.93 1.74 6.96 1.91 1.98
4.92 0 4.9 1.61 4.51 10.63 3.82 4.64
4.54 4.9 0 4.62 6.57 5.91 5.6 2.8
3.93 1.61 4.62 0 2.63 10.83 1.89 2.62
1.74 4.51 6.57 2.63 0 8.17 0.84 3.13
6.96 10.63 5.91 10.83 8.17 0 10.55 7.51
1.91 3.82 5.6 1.89 0.84 10.55 0 2.03
1.98 4.64 2.8 2.62 3.13 7.51 2.03 0
END DATA.
";

const TIGHT: &str = "CONVERGE(0) ITER(5000) STRESSMIN(0)";

fn run(data: &str, syntax: &str) -> Vec<Table> {
    run_on(&mut Engine::default(), &format!("{data}{syntax}"))
}

/// The last S-stress of an iteration history.
fn sstress(tables: &[Table], title: &str) -> f64 {
    let rows = &table(tables, title).rows;
    number(&rows[rows.len() - 1][1])
}

fn distance(z: &[Vec<f64>], i: usize, j: usize) -> f64 {
    z[i].iter()
        .zip(&z[j])
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f64>()
        .sqrt()
}

fn coordinates(tables: &[Table], title: &str) -> Vec<Vec<f64>> {
    table(tables, title)
        .rows
        .iter()
        .map(|r| r[1..].iter().map(number).collect())
        .collect()
}

#[test]
fn ratio_level_in_one_to_three_dimensions_matches_the_oracle() {
    let tables = run(
        PLACES,
        &format!("ALSCAL VARIABLES=o1 TO o8 /LEVEL=RATIO /CRITERIA=DIMENS(1,3) {TIGHT}."),
    );
    for (p, expected, ratio) in [
        (3, 0.0955766469312, 1.12924538),
        (2, 0.102447767905, 1.12861516),
        (1, 0.207845498174, 1.872254479),
    ] {
        let got = sstress(&tables, &format!("Iteration History ({p} Dimensions)"));
        assert!((got - expected).abs() < 1e-9, "{p}: {got}");
        let z = coordinates(&tables, &format!("Stimulus Coordinates ({p} Dimensions)"));
        let r = distance(&z, 0, 1) / distance(&z, 0, 2);
        assert!((r - ratio).abs() < 1e-6, "{p}: {r}");
    }
}

#[test]
fn ordinal_level_matches_the_oracle() {
    let tables = run(
        PLACES,
        &format!("ALSCAL VARIABLES=o1 TO o8 /CRITERIA={TIGHT}."),
    );
    let got = sstress(&tables, "Iteration History");
    assert!((got - 0.0245250511136).abs() < 1e-9, "{got}");
    let fit = &table(&tables, "Stress and Squared Correlation (RSQ) in Distances").rows[0];
    assert!(number(&fit[1]) > 0.0 && number(&fit[2]) > 0.99);
}

#[test]
fn indscal_matches_the_oracle() {
    let tables = run(
        JUDGES,
        &format!("ALSCAL VARIABLES=a1 TO a7 /LEVEL=RATIO /MODEL=INDSCAL /CRITERIA={TIGHT}."),
    );
    let got = sstress(&tables, "Iteration History");
    assert!((got - 0.120964109186).abs() < 1e-8, "{got}");
    // the weights of one dimension over the other, relative between the judges, are fixed by
    // the data: the oracle's are 3.9699754, 0.2531404 and 0.5974620 (its first dimension is
    // our second)
    let w = &table(&tables, "Subject Weights").rows;
    let ratio = |k: usize| number(&w[k][2]) / number(&w[k][1]);
    assert!((ratio(0) / ratio(1) - 3.9699754 / 0.2531404).abs() < 1e-3);
    assert!((ratio(2) / ratio(1) - 0.5974620 / 0.2531404).abs() < 1e-4);
    let averaged = &table(&tables, "Stress and Squared Correlation (RSQ) in Distances").rows[3];
    assert_eq!(averaged[0], Cell::Text("Averaged".into()));
}

#[test]
fn exact_distances_are_recovered_at_every_level() {
    let points = [
        (0.0, 0.0),
        (4.0, 1.0),
        (1.0, 5.0),
        (6.0, 4.0),
        (2.0, 2.5),
        (5.0, 7.0),
    ];
    let mut data = String::from("DATA LIST FREE /p1 TO p6.\nBEGIN DATA.\n");
    for a in points {
        let row: Vec<String> = points
            .iter()
            .map(|b: &(f64, f64)| {
                ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2))
                    .sqrt()
                    .to_string()
            })
            .collect();
        data.push_str(&row.join(" "));
        data.push('\n');
    }
    data.push_str("END DATA.\n");
    for level in ["RATIO", "INTERVAL", "ORDINAL"] {
        let tables = run(
            &data,
            &format!("ALSCAL VARIABLES=p1 TO p6 /LEVEL={level} /CRITERIA={TIGHT}."),
        );
        let got = sstress(&tables, "Iteration History");
        assert!(got < 1e-6, "{level}: {got}");
        if level != "ORDINAL" {
            let z = coordinates(&tables, "Stimulus Coordinates");
            let r = distance(&z, 0, 1) / distance(&z, 0, 2);
            assert!(
                (r - 17f64.sqrt() / 26f64.sqrt()).abs() < 1e-6,
                "{level}: {r}"
            );
        }
    }
}

#[test]
fn coordinates_are_centered_principal_axes_with_mean_square_one() {
    let tables = run(PLACES, "ALSCAL VARIABLES=o1 TO o8 /PLOT.");
    let z = coordinates(&tables, "Stimulus Coordinates");
    let ss: f64 = z.iter().flatten().map(|v| v * v).sum();
    assert!((ss - 16.0).abs() < 1e-9);
    let cross: f64 = z.iter().map(|r| r[0] * r[1]).sum();
    assert!(cross.abs() < 1e-9);
    assert!(z[0][0] > 0.0 && z[0][1] > 0.0);
    // the default stops early: at most 30 iterations
    assert!(table(&tables, "Iteration History").rows.len() <= 30);
}

#[test]
fn a_proximities_matrix_and_the_outfile() {
    let mut engine = Engine::default();
    run_on(
        &mut engine,
        "DATA LIST FREE /x y.\nBEGIN DATA.\n0 0\n4 1\n1 5\n6 4\n2 2.5\n5 7\nEND DATA.\n\
         PROXIMITIES x y /PRINT=NONE /MATRIX=OUT(*).\n\
         DATASET NAME dist.\nDATASET DECLARE conf.\n\
         ALSCAL /MATRIX=IN(*) /LEVEL=RATIO /CRITERIA=CONVERGE(0) ITER(500) STRESSMIN(0) /OUTFILE=conf.\n\
         DATASET ACTIVATE conf.\n",
    );
    let data = engine.dataset().unwrap();
    let names: Vec<&str> = data.variable_names().collect();
    assert_eq!(names, ["TYPE_", "DIMENS", "MATNUM", "DIM1", "DIM2"]);
    assert_eq!(data.case_count(), 6);
}

#[test]
fn matrix_input_takes_the_items_that_variables_names() {
    let tables = run_on(
        &mut Engine::default(),
        "DATA LIST FREE /x y.\nBEGIN DATA.\n0 0\n4 1\n1 5\n6 4\n2 2.5\n5 7\nEND DATA.\n\
         PROXIMITIES x y /PRINT=NONE /MATRIX=OUT(*).\n\
         ALSCAL VARIABLES=VAR1 TO VAR4 VAR6 /MATRIX=IN(*) /LEVEL=RATIO.\n",
    );
    assert_eq!(coordinates(&tables, "Stimulus Coordinates").len(), 5);
}

/// A starting configuration of 8 places that is not the default start: the iterations from it
/// reach the minimum the oracle found for the default start (ratio level, two dimensions).
#[test]
fn a_configuration_file_starts_the_iterations() {
    let config = "DATA LIST FREE /TYPE_ (A8) DIM1 DIM2.
BEGIN DATA.
CON 2 1
CON -1 3
CON 3 -2
CON -2 1
CON 1 1
CON -3 -3
CON 0 2
CON 1 -1
END DATA.
DATASET NAME start.
";
    let tables = run(
        &format!("{config}{PLACES}"),
        &format!(
            "ALSCAL VARIABLES=o1 TO o8 /LEVEL=RATIO /FILE=start CONFIG(INITIAL) /CRITERIA={TIGHT}."
        ),
    );
    let got = sstress(&tables, "Iteration History");
    assert!((got - 0.102447767905).abs() < 1e-9, "{got}");
    // the same without naming the part to read: the model's default is the configuration
    let again = run(
        &format!("{config}{PLACES}"),
        &format!("ALSCAL VARIABLES=o1 TO o8 /LEVEL=RATIO /FILE=start /CRITERIA={TIGHT}."),
    );
    assert!((sstress(&again, "Iteration History") - got).abs() < 1e-12);
}

/// The OUTFILE of a run is a file to start the next one from: at its minimum the first
/// iteration does not move, so the S-stress is the same and few iterations are needed.
#[test]
fn the_outfile_of_a_run_starts_the_next_at_its_minimum() {
    let mut engine = Engine::default();
    let first = run_on(
        &mut engine,
        &format!(
            "{PLACES}DATASET DECLARE conf.\nALSCAL VARIABLES=o1 TO o8 /LEVEL=RATIO /CRITERIA={TIGHT} /OUTFILE=conf.\n"
        ),
    );
    let second = run_on(
        &mut engine,
        &format!("ALSCAL VARIABLES=o1 TO o8 /LEVEL=RATIO /FILE=conf /CRITERIA={TIGHT}."),
    );
    let (a, b) = (
        sstress(&first, "Iteration History"),
        sstress(&second, "Iteration History"),
    );
    assert!((a - b).abs() < 1e-12, "{a} {b}");
    let steps = |t: &[Table]| table(t, "Iteration History").rows.len();
    assert!(
        steps(&second) < steps(&first),
        "{} {}",
        steps(&second),
        steps(&first)
    );
}

/// INDSCAL starts its weights from the SUB rows of the file too.
#[test]
fn the_outfile_of_indscal_gives_weights_as_well() {
    let mut engine = Engine::default();
    let first = run_on(
        &mut engine,
        &format!(
            "{JUDGES}DATASET DECLARE conf.\nALSCAL VARIABLES=a1 TO a7 /LEVEL=RATIO /MODEL=INDSCAL /CRITERIA={TIGHT} /OUTFILE=conf.\n"
        ),
    );
    let second = run_on(
        &mut engine,
        &format!(
            "ALSCAL VARIABLES=a1 TO a7 /LEVEL=RATIO /MODEL=INDSCAL /FILE=conf CONFIG SUBJWGHT /CRITERIA={TIGHT}."
        ),
    );
    let (a, b) = (
        sstress(&first, "Iteration History"),
        sstress(&second, "Iteration History"),
    );
    assert!((a - b).abs() < 1e-9, "{a} {b}");
    let steps = |t: &[Table]| table(t, "Iteration History").rows.len();
    assert!(
        steps(&second) < steps(&first),
        "{} {}",
        steps(&second),
        steps(&first)
    );
}

#[test]
fn a_configuration_file_is_checked() {
    let fails = |source: &str| {
        let (commands, errors) = parse(source);
        assert!(errors.is_empty(), "{errors:?}");
        let mut engine = Engine::default();
        for command in &commands {
            if let Err(e) = engine.execute(&command.command) {
                return e.to_string();
            }
        }
        panic!("no error");
    };
    let few = "DATA LIST FREE /TYPE_ (A8) DIM1 DIM2.\nBEGIN DATA.\nCON 1 2\nCON 3 4\nEND DATA.\nDATASET NAME few.\n";
    assert!(
        fails(&format!(
            "{few}{PLACES}ALSCAL VARIABLES=o1 TO o8 /FILE=few."
        ))
        .contains("2 configuration rows")
    );
    let one =
        "DATA LIST FREE /TYPE_ (A8) DIM1.\nBEGIN DATA.\nCON 1\nEND DATA.\nDATASET NAME one.\n";
    assert!(
        fails(&format!(
            "{one}{PLACES}ALSCAL VARIABLES=o1 TO o8 /FILE=one."
        ))
        .contains("no variable DIM2")
    );
}

/// Six objects with whole-number dissimilarities, invented.
const SIX: &str = "DATA LIST FREE / a b c d e f.
BEGIN DATA
0 3 4 6 7 8
3 0 2 5 6 9
4 2 0 3 4 7
6 5 3 0 2 4
7 6 4 2 0 3
8 9 7 4 3 0
END DATA.
";

#[test]
fn polynomial_levels_do_not_depend_on_the_unit() {
    // a polynomial of the squared data spans the same functions in every unit, so the data in
    // metres or kilometres give the same S-stress; before, from about 1000 on, the fit failed and
    // the disparities became the distances: S-stress 0 and RSQ 1
    for level in [
        "INTERVAL(1)",
        "INTERVAL(2)",
        "RATIO(2)",
        "INTERVAL(4)",
        "RATIO(4)",
    ] {
        let base = sstress(
            &run(
                SIX,
                &format!("ALSCAL VARIABLES=a TO f /LEVEL={level} /CRITERIA={TIGHT}."),
            ),
            "Iteration History",
        );
        assert!(base > 1e-8, "{level}: {base}");
        for unit in ["0.01", "1000", "1E7", "1E-7"] {
            let got = sstress(
                &run(
                    SIX,
                    &format!(
                        "DO REPEAT v = a TO f.\nCOMPUTE v = v * {unit}.\nEND REPEAT.\n\
                         ALSCAL VARIABLES=a TO f /LEVEL={level} /CRITERIA={TIGHT}."
                    ),
                ),
                "Iteration History",
            );
            assert!(
                (got - base).abs() < (1e-6 * base).max(1e-10),
                "{level} times {unit}: {got} against {base}"
            );
        }
    }
}

#[test]
fn constant_data_get_constant_disparities_under_interval() {
    // five objects all one apart: the polynomial fit of a constant is a constant, the same as
    // the ordinal level with ties kept, not the distances themselves (S-stress 0)
    let data = "DATA LIST FREE / a b c d e.
BEGIN DATA
0 1 1 1 1
1 0 1 1 1
1 1 0 1 1
1 1 1 0 1
1 1 1 1 0
END DATA.
";
    let interval = sstress(
        &run(
            data,
            &format!("ALSCAL VARIABLES=a TO e /LEVEL=INTERVAL /CRITERIA={TIGHT}."),
        ),
        "Iteration History",
    );
    let ordinal = sstress(
        &run(
            data,
            &format!("ALSCAL VARIABLES=a TO e /LEVEL=ORDINAL /CRITERIA={TIGHT}."),
        ),
        "Iteration History",
    );
    assert!(ordinal > 0.1, "{ordinal}");
    assert!(
        (interval - ordinal).abs() < 1e-6,
        "{interval} against {ordinal}"
    );
}

#[test]
fn noulb_and_constrain_change_nothing_and_say_so() {
    let plain = run(SIX, &format!("ALSCAL VARIABLES=a TO f /CRITERIA={TIGHT}."));
    let mut engine = Engine::default();
    let flagged = run_on(
        &mut engine,
        &format!("{SIX}ALSCAL VARIABLES=a TO f /CRITERIA=NOULB CONSTRAIN {TIGHT}."),
    );
    assert_eq!(
        sstress(&plain, "Iteration History"),
        sstress(&flagged, "Iteration History")
    );
    let warnings = engine.warnings();
    for keyword in ["NOULB", "CONSTRAIN"] {
        assert!(
            warnings
                .iter()
                .any(|w| w.starts_with(&format!("ALSCAL: {keyword} changes nothing"))),
            "{warnings:?}"
        );
    }
}
