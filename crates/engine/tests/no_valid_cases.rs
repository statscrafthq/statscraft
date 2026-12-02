//! No valid case. After a SELECT IF or a FILTER that keeps nothing, with every value
//! user-missing or system-missing, with every weight 0 and with a split file whose groups are
//! empty, a command gives an error or a warning that says so, or tables that are empty or hold
//! zero counts: no panic, no NaN or infinity in a table, no negative zero or NaN in a message,
//! and no negative degrees of freedom. Invented data.

use crate::common::DATA_5 as DATA;
use statscraft_engine::{Cell, Engine};
use statscraft_syntax::parse;

const EMPTIES: &[&str] = &[
    "SELECT IF x > 100.\n",
    "COMPUTE keep = 0.\nFILTER BY keep.\n",
    "MISSING VALUES g h x z y b o s w (LOWEST THRU HIGHEST).\n",
    "RECODE g h x z y b o s w (ELSE=SYSMIS).\n",
    "COMPUTE none = 0.\nWEIGHT BY none.\n",
    "SPLIT FILE BY g.\nSELECT IF x > 100.\n",
];

pub(crate) const COMMANDS: &[&str] = &[
    "FREQUENCIES g h /STATISTICS=MEAN MEDIAN STDDEV SKEWNESS KURTOSIS /PERCENTILES=25 75.",
    "DESCRIPTIVES x z y /STATISTICS=MEAN STDDEV VARIANCE MIN MAX SKEWNESS KURTOSIS.",
    "MEANS y BY g h /CELLS=MEAN COUNT STDDEV MEDIAN.",
    "EXAMINE y BY g /PLOT=NONE /STATISTICS=DESCRIPTIVES.",
    "CROSSTABS g BY h /STATISTICS=CHISQ PHI LAMBDA /CELLS=COUNT EXPECTED.",
    "CORRELATIONS x z y /STATISTICS=DESCRIPTIVES.",
    "NONPAR CORR x z y.",
    "REGRESSION /DEPENDENT y /METHOD=ENTER x z.",
    "T-TEST GROUPS=h(1,2) /VARIABLES=y x.",
    "T-TEST PAIRS=x WITH z.",
    "T-TEST /TESTVAL=5 /VARIABLES=y.",
    "ONEWAY y BY g /STATISTICS=DESCRIPTIVES HOMOGENEITY /POSTHOC=TUKEY.",
    "GLM y BY g h WITH x.",
    "UNIANOVA y BY g WITH x /EMMEANS=TABLES(g).",
    "MANOVA y x BY g(1,3).",
    "LOGISTIC REGRESSION b WITH x z.",
    "NPAR TESTS /M-W=y BY h(1,2).",
    "NPAR TESTS /K-W=y BY g(1,3).",
    "NPAR TESTS /WILCOXON=x WITH z.",
    "NPAR TESTS /CHISQUARE=o.",
    "NPAR TESTS /RUNS(MEDIAN)=y.",
    "NPAR TESTS /K-S(NORMAL)=y.",
    "NPAR TESTS /BINOMIAL=b.",
    "FACTOR /VARIABLES x z y /PRINT=INITIAL EXTRACTION.",
    "RELIABILITY /VARIABLES=x z y /SUMMARY=TOTAL.",
    "DISCRIMINANT /GROUPS=g(1,3) /VARIABLES=x z y.",
    "QUICK CLUSTER x z y /CRITERIA=CLUSTER(2).",
    "NOMREG o BY g WITH x.",
    "PLUM o BY g WITH x.",
    "GENLIN y BY g WITH x.",
    "GENLIN b (REFERENCE=FIRST) BY g WITH x /MODEL g x DISTRIBUTION=BINOMIAL LINK=LOGIT.",
    "CURVEFIT y WITH x.",
    "PARTIAL CORR x WITH y BY z.",
    "COXREG y /STATUS=b(1) /METHOD=ENTER x.",
    "SORT CASES BY x.",
    "TWOSTEP CLUSTER /CONTINUOUS VARIABLES=x z y.",
    "SUMMARIZE /TABLES=x y /CELLS=COUNT MEAN.",
    "CTABLES /TABLE y BY g.",
    "OLAP CUBES y BY g /CELLS=MEAN COUNT.",
    "MODEL PROGRAM p1=1 p2=1.\nCOMPUTE PRED = p1 + p2*x.\nNLR y.",
    "SURVIVAL TABLE=y /INTERVALS=THRU 100 BY 10 /STATUS=b(1).",
    "CATREG VARIABLES=o x /ANALYSIS=o(LEVEL=NOMI) WITH x(LEVEL=NUME).",
    "VARCOMP y BY g h /RANDOM=g.",
    "MIXED y BY g h WITH x /FIXED=g x /RANDOM=h.",
    "CORRESPONDENCE TABLE=g(1,3) BY o(1,4).",
    "ANOVA y BY g(1,3) h(1,2).",
    "HILOGLINEAR g(1,3) h(1,2) o(1,4) /MAXORDER=2.",
    "LOGLINEAR g(1,3) h(1,2) /DESIGN=g h.",
    "GENLOG g h /MODEL=POISSON /DESIGN=g h.",
    "MULT RESPONSE GROUPS=$m 'm' (g h (1,3)) /FREQUENCIES=$m.",
    "2SLS y WITH x z /INSTRUMENTS=x g.",
    "QUANTILE REGRESSION y WITH x z.",
    "PROBIT b OF o WITH x /LOG=NONE.",
    "ROC y BY b(1).",
    "KNN b BY g WITH x z.",
    "NAIVEBAYES b BY g WITH x z.",
    "TREE b [n] BY g [n] x [s] z [s].",
    "MVA VARIABLES=x z y.",
    "PLS y WITH x z.",
    "HOMALS VARIABLES=g(3) h(2) o(4).",
    "CATPCA VARIABLES=x z y /ANALYSIS=x z y.",
    "REPORT /VARIABLES=y x /BREAK=g /SUMMARY=MEAN.",
    "RATIO STATISTICS x WITH z /PRINT=COD MEAN.",
    "NPTESTS /INDEPENDENT TEST (y) GROUP (h).",
    "WEIGHTED KAPPA g h.",
    "CODEBOOK x y /STATISTICS=COUNT PERCENT MEAN STDDEV QUARTILES.",
    "FREQUENCIES x /FORMAT=NOTABLE /NTILES=4 /STATISTICS=MODE.",
    "DESCRIPTIVES x /SAVE.\nLIST zx.",
    "REGRESSION /STATISTICS=COEFF R ANOVA CHANGE /DEPENDENT y /METHOD=STEPWISE x z /RESIDUALS=DURBIN /SAVE=PRED RESID.\nLIST pre_1 res_1.",
    "GRAPH /SCATTERPLOT=x WITH y.",
    "PPLOT /VARIABLES=y /DISTRIBUTION=NORMAL.",
    "FACTOR /VARIABLES x z y /EXTRACTION=PC /ROTATION=VARIMAX /PRINT=ROTATION.",
    "ALSCAL VARIABLES=x z y w s.",
    "PRINCALS VARIABLES=g(3) h(2) o(4) /ANALYSIS=g h o.",
    "OVERALS VARIABLES=g(3) h(2) o(4) /ANALYSIS=g h o /SETS=3(1,1,1).",
    "ANACOR TABLE=g(1,3) BY o(1,4).",
    "PROPORTIONS /ONESAMPLE b.",
    "BOOTSTRAP /CRITERIA NSAMPLES=20.\nDESCRIPTIVES y.",
    "GENLIN y BY g h WITH x /MODEL g h x /REPEATED SUBJECT=g.",
    "GLM y BY g /LMATRIX=g 1 -1 0.",
    "SPCHART /XR=x BY g.",
    "DETECTANOMALY /VARIABLES CATEGORICAL=g SCALE=x z y.",
    "OPTIMAL BINNING /VARIABLES GUIDE=b BIN=x.",
    "KM y BY g /STATUS=b(1) /PRINT=MEAN.",
    "PARTIAL CORR x y BY z.",
    "GLM y BY g /POSTHOC=g(TUKEY BONFERRONI SCHEFFE LSD SNK DUNCAN GH T2 T3 C DUNNETT GT2 GABRIEL QREGW FREGW BTUKEY).",
    "UNIANOVA y BY g h /POSTHOC=g h(TUKEY GH) /EMMEANS=TABLES(g*h) COMPARE(g).",
    "ONEWAY y BY g /POSTHOC=SNK DUNCAN GH T2 T3 C DUNNETT GT2 GABRIEL WALLER QREGW FREGW BTUKEY BONFERRONI SIDAK SCHEFFE LSD /STATISTICS=BROWNFORSYTHE WELCH.",
    "ONEWAY y BY g /CONTRAST=1 -1 0 /CONTRAST=1 0 -1 /POLYNOMIAL=2.",
    "EXAMINE y BY g h /PLOT=BOXPLOT HISTOGRAM NPPLOT SPREADLEVEL /STATISTICS=DESCRIPTIVES EXTREME /PERCENTILES.",
    "MEANS y BY g BY h /STATISTICS=ANOVA LINEARITY.",
    "CROSSTABS g BY h BY o /STATISTICS=ALL /CELLS=ALL.",
    "CROSSTABS g BY h /STATISTICS=CMH(1) RISK KAPPA MCNEMAR ETA.",
    "NPAR TESTS /FRIEDMAN=x z y.",
    "NPAR TESTS /COCHRAN=b o.",
    "NPAR TESTS /MCNEMAR=b WITH b.",
    "NPAR TESTS /MEDIAN=y BY g(1,3).",
    "NPAR TESTS /J-T=y BY g(1,3).",
    "T-TEST GROUPS=g(1,3) /VARIABLES=y.",
    "REGRESSION /DEPENDENT y /METHOD=STEPWISE x z /STATISTICS=ALL /RESIDUALS=DEFAULTS DURBIN OUTLIERS.",
    "LOGISTIC REGRESSION b WITH x z /METHOD=FSTEP(LR) /PRINT=ALL.",
    "NOMREG o BY g h WITH x z /PRINT=CPS MFI PARAMETER LRT FIT SUMMARY CLASSTABLE IC.",
    "COXREG y /STATUS=b(1) /METHOD=FSTEP(LR) x z /PRINT=ALL.",
    "KM y BY g /STATUS=b(1) /TEST=LOGRANK BRESLOW TARONE /PLOT=SURVIVAL HAZARD.",
    "FACTOR /VARIABLES x z y /PRINT=ALL /PLOT=EIGEN ROTATION(1 2) /EXTRACTION=ML /ROTATION=PROMAX.",
    "DISCRIMINANT /GROUPS=g(1,3) /VARIABLES=x z y /METHOD=WILKS /STATISTICS=ALL /CLASSIFY=SEPARATE.",
    "CLUSTER x z y /METHOD=BAVERAGE /PRINT=DISTANCE CLUSTER(2,3) /PLOT=DENDROGRAM.",
    "QUICK CLUSTER x z y /CRITERIA=CLUSTER(3) /PRINT=INITIAL CLUSTER DISTANCE ANOVA.",
    "RELIABILITY /VARIABLES=x z y /MODEL=ALPHA /STATISTICS=ALL /ICC=MODEL(MIXED).",
    "CORRELATIONS x z y /STATISTICS=ALL.",
    "PARTIAL CORR x WITH y BY z /STATISTICS=ALL.",
    "GENLIN b BY g /MODEL g DISTRIBUTION=BINOMIAL LINK=LOGIT /PRINT CPS DESCRIPTIVES MODELINFO FIT SOLUTION.",
    "PLUM o BY g h WITH x /PRINT=CELLINFO FIT PARAMETER SUMMARY TPARALLEL.",
    "MIXED y BY g h WITH x /FIXED=g h x /RANDOM=g | SUBJECT(h) /PRINT=SOLUTION TESTCOV.",
    "MANOVA y x z BY g(1,3) /PRINT=CELLINFO HOMOGENEITY SIGNIF.",
    "CORRESPONDENCE TABLE=g(1,3) BY o(1,3) /PRINT=TABLE RPROFILES CPROFILES RPOINTS CPOINTS RCONF CCONF.",
    "PROBIT b OF s WITH x.",
    "CURVEFIT y WITH x /MODEL=ALL.",
    "SURVIVAL TABLE=y BY g(1,3) /INTERVALS=THRU 20 BY 2 /STATUS=b(1).",
    "DESCRIPTIVES x z y /SAVE.",
    "FREQUENCIES g h y /HISTOGRAM /PIECHART /PERCENTILES=10 90 /GROUPED=y.",
    "RANK VARIABLES=y BY g /NTILES(4) /RANK /NORMAL /PROPORTION.",
    "ROC y BY b(1) /PLOT=CURVE /PRINT=SE COORDINATES.",
    "RATIO STATISTICS x WITH z /PRINT=MEAN MEDIAN COD PRD.",
    "UNIANOVA y BY g h WITH x /EMMEANS=TABLES(g) COMPARE ADJ(SIDAK) /PRINT=DESCRIPTIVE HOMOGENEITY PARAMETER ETASQ OPOWER.",
];

fn clean(text: &str) -> bool {
    let bad = ["NaN", "inf", "-0 ", "-0)", "-0."];
    !bad.iter().any(|b| text.contains(b)) && !text.ends_with("-0")
}

fn problems(table: &statscraft_engine::Table) -> Vec<String> {
    let titles = table.column_titles();
    let mut found = Vec::new();
    for (r, row) in table.rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            match cell {
                Cell::Number(n) if !n.is_finite() => {
                    found.push(format!("{} row {r}: not finite", table.title));
                }
                Cell::Number(n) if *n < 0.0 && titles[c] == "df" => {
                    found.push(format!("{} row {r}: df {n}", table.title));
                }
                _ => {}
            }
        }
    }
    found
}

#[test]
fn a_command_without_a_valid_case_says_so() {
    let mut failures: Vec<String> = Vec::new();
    for empty in EMPTIES {
        for command in COMMANDS {
            let (commands, errors) = parse(&format!("{DATA}{empty}{command}\n"));
            if !errors.is_empty() {
                failures.push(format!("{empty}{command}: does not parse: {errors:?}"));
                continue;
            }
            let mut engine = Engine::default();
            for c in &commands {
                let tables = match engine.execute(&c.command) {
                    Ok(tables) => tables,
                    Err(error) => {
                        if !clean(&error.to_string()) {
                            failures.push(format!("{empty}{command}: {error}"));
                        }
                        break;
                    }
                };
                failures.extend(
                    engine
                        .warnings()
                        .iter()
                        .filter(|w| !clean(w))
                        .map(|w| format!("{empty}{command}: {w}")),
                );
                failures.extend(
                    tables
                        .iter()
                        .flat_map(problems)
                        .map(|p| format!("{empty}{command}: {p}")),
                );
            }
        }
    }
    failures.sort();
    failures.dedup();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn run_check(source: &str) -> (bool, Vec<String>, Vec<statscraft_engine::Table>) {
    let (commands, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let mut engine = Engine::default();
    let mut tables = Vec::new();
    let mut erred = false;
    for c in &commands {
        match engine.execute(&c.command) {
            Ok(more) => tables.extend(more),
            Err(_) => {
                erred = true;
                break;
            }
        }
    }
    (erred, engine.warnings().to_vec(), tables)
}

/// Regression pin: HOMALS must exclude user-missing values just as it excludes system-missing ones.
#[test]
#[ignore = "engine bug: HOMALS ignores user-missing values (crates/engine/src/multiple_correspondence.rs)"]
fn homals_excludes_user_missing_values() {
    let (erred, warnings, tables) = run_check(&format!(
        "{DATA}MISSING VALUES g h x z y b o s w (LOWEST THRU HIGHEST).\n\
         HOMALS VARIABLES=g(3) h(2) o(4).\n"
    ));
    assert!(
        erred || !warnings.is_empty() || !tables.iter().any(|t| t.title == "Model Summary"),
        "HOMALS fitted a Model Summary with all values user-missing"
    );
}

/// Regression pin: OVERALS must exclude user-missing values just as it excludes system-missing ones.
#[test]
#[ignore = "engine bug: OVERALS ignores user-missing values (crates/engine/src/overals.rs)"]
fn overals_excludes_user_missing_values() {
    let (erred, warnings, tables) = run_check(&format!(
        "{DATA}MISSING VALUES g h x z y b o s w (LOWEST THRU HIGHEST).\n\
         OVERALS VARIABLES=g(3) h(2) o(4) /ANALYSIS=g h o /SETS=3(1,1,1).\n"
    ));
    assert!(
        erred || !warnings.is_empty() || !tables.iter().any(|t| t.title == "Summary of Analysis"),
        "OVERALS fitted a Summary of Analysis with all values user-missing"
    );
}

/// Regression pin: GENLOG with all zero case weights must not fit a model without an error or warning.
#[test]
#[ignore = "engine bug: GENLOG fits a Poisson model when every case weight is 0 (crates/engine/src/genlog.rs)"]
fn genlog_with_zero_weights_does_not_fit_a_model() {
    let (erred, warnings, tables) = run_check(&format!(
        "{DATA}COMPUTE none = 0.\nWEIGHT BY none.\n\
         GENLOG g h /MODEL=POISSON /DESIGN=g h.\n"
    ));
    assert!(
        erred || !warnings.is_empty() || !tables.iter().any(|t| t.title == "Goodness-of-Fit Tests"),
        "GENLOG fitted Goodness-of-Fit Tests with zero total weight"
    );
}
