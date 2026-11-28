//! Results do not depend on the threads or on the run. The same input gives the same JSON, to
//! the last bit, when it runs twice in a row (which also tells a hash map's order that came
//! through: each map has its own random order), and a .sav file is written and read the same on
//! a pool of 1, 2 or 8 threads: the file's bytes but for the time it was made, and the data and
//! the statistics read back. (The threads of ONEWAY's post hoc pairs are tested in the module
//! itself, on 1 to 64 threads.) Invented data.

use statscraft_engine::session::Session;
use std::path::PathBuf;

const DATA: &str = "\
DATA LIST FREE /g h x z y b o s w.
BEGIN DATA
1 1 8.65 4.74 14.77 0 1 1 1
2 1 7.68 3.68 14.04 1 2 2 2
3 1 6.36 1.54 11.42 0 3 3 3
1 2 5.65 0.79 9.31 1 4 4 1
2 2 4.45 1.97 9.12 0 1 1 2
3 2 8.6 2.72 10.92 1 2 2 3
1 1 4.56 1.34 9.62 0 3 3 1
2 1 4.72 1.59 10.34 1 4 4 2
3 1 4.04 4.46 8.35 0 1 1 3
1 2 2.89 0.12 6.96 1 2 2 1
2 2 3.6 0.68 3.47 0 3 3 2
3 2 6.4 0.91 12.73 1 4 4 3
1 1 8.15 3.98 13.26 0 1 1 1
2 1 7.1 3.95 9.87 1 2 2 2
3 1 3.83 4.9 10.86 0 3 3 3
1 2 7.03 3.58 12.03 1 4 4 1
2 2 4.69 2.65 6.82 0 1 1 2
3 2 5.01 4.16 11.63 1 2 2 3
1 1 3.83 4.41 9.74 0 3 3 1
2 1 5.54 4.6 10.27 1 4 4 2
3 1 6.79 2.43 13.78 0 1 1 3
1 2 6.6 0.83 13.03 1 2 2 1
2 2 8.26 1.34 15.61 0 3 3 2
3 2 8.66 3.53 15.11 1 4 4 3
1 1 5.03 2.59 8.68 0 1 1 1
2 1 3.49 1.04 7.16 1 2 2 2
3 1 5.1 4.67 11.1 0 3 3 3
1 2 7.56 3.63 12.46 1 4 4 1
2 2 8.26 0.96 14.49 0 1 1 2
3 2 6.22 1.37 12.34 1 2 2 3
END DATA.
VALUE LABELS g 1 'a' 2 'b' 3 'c'.
";

const COMMANDS: &[&str] = &[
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
    "MODEL PROGRAM a=1 b=1.\nCOMPUTE PRED = a + b*x.\nNLR y WITH x /PRED PRED.",
    "SURVIVAL TABLE=y /INTERVALS=THRU 100 BY 10 /STATUS=b(1).",
    "CATREG VARIABLES=o x /ANALYSIS=o(LEVEL=NOMINAL) x(LEVEL=NUMERIC) /DISCRETIZATION=x(NONE).",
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
    "CODEBOOK x y /STATISTICS=ALL.",
    "FREQUENCIES x /FORMAT=NOTABLE /NTILES=4 /STATISTICS=MODE.",
    "DESCRIPTIVES x /SAVE.\nLIST zx.",
    "REGRESSION /STATISTICS=COEFF R ANOVA CHANGE /DEPENDENT y /METHOD=STEPWISE x z /RESIDUALS=DURBIN /SAVE=PRED RESID.\nLIST pre_1 res_1.",
    "GRAPH /SCATTERPLOT=x WITH y.",
    "PPLOT /VARIABLES=y /DISTRIBUTION=NORMAL.",
    "FACTOR /VARIABLES x z y /EXTRACTION=PC /ROTATION=VARIMAX /PRINT=ROTATION.",
    "ALSCAL x z y.",
    "PRINCALS VARIABLES=g(3) h(2) o(4) /ANALYSIS=g h o.",
    "OVERALS VARIABLES=g(3) h(2) o(4) /ANALYSIS=g h o /SETS=3(1,1,1).",
    "ANACOR TABLE=g(1,3) BY o(1,4).",
    "PROPORTIONS b.",
    "BOOTSTRAP.\nDESCRIPTIVES y.",
    "GENLIN y BY g h WITH x /MODEL g h x /REPEATED SUBJECT=g.",
    "GLM y BY g /LMATRIX=g 1 -1 0.",
    "MANOVA y x WITH z BY g(1,3).",
    "SPCHART.",
    "DETECTANOMALY /VARIABLES CATEGORICAL=g CONTINUOUS=x z y.",
    "OPTIMAL BINNING /VARIABLES GUIDE=b BIN=x.",
    "KM y BY g /STATUS=b(1) /PRINT=MEAN.",
    "PARTIAL CORR x y BY z.",
    "GLM y BY g /POSTHOC=g(TUKEY BONFERRONI SCHEFFE LSD SNK DUNCAN GH T2 T3 C DUNNETT GT2 GABRIEL WALLER QREGW FREGW TUKEYB).",
    "UNIANOVA y BY g h /POSTHOC=g h(TUKEY GH) /EMMEANS=TABLES(g*h) COMPARE(g).",
    "ONEWAY y BY g /POSTHOC=SNK DUNCAN GH T2 T3 C DUNNETT GT2 GABRIEL WALLER QREGW FREGW TUKEYB BONFERRONI SIDAK SCHEFFE LSD /STATISTICS=BROWNFORSYTHE WELCH.",
    "ONEWAY y BY g /CONTRAST=1 -1 0 /CONTRAST=1 0 -1 /POLYNOMIAL=2.",
    "EXAMINE y BY g h /PLOT=BOXPLOT HISTOGRAM NPPLOT SPREADLEVEL /STATISTICS=DESCRIPTIVES EXTREME /PERCENTILES.",
    "MEANS y BY g BY h /STATISTICS=ANOVA LINEARITY.",
    "CROSSTABS g BY h BY o /STATISTICS=ALL /CELLS=ALL.",
    "CROSSTABS g BY h /STATISTICS=CMH(1) RISK KAPPA MCNEMAR ETA.",
    "NPAR TESTS /FRIEDMAN=x z y.",
    "NPAR TESTS /COCHRAN=b o.",
    "NPAR TESTS /MCNEMAR=b WITH b.",
    "NPAR TESTS /MEDIAN=y BY g(1,3).",
    "NPAR TESTS /JONCKHEERE=y BY g(1,3).",
    "T-TEST GROUPS=g(1,3) /VARIABLES=y.",
    "REGRESSION /DEPENDENT y /METHOD=STEPWISE x z /STATISTICS=ALL /RESIDUALS=ALL.",
    "LOGISTIC REGRESSION b WITH x z /METHOD=FSTEP(LR) /PRINT=ALL.",
    "NOMREG o BY g h WITH x z /PRINT=ALL.",
    "COXREG y /STATUS=b(1) /METHOD=FSTEP(LR) x z /PRINT=ALL.",
    "KM y BY g /STATUS=b(1) /TEST=LOGRANK BRESLOW TARONE /PLOT=SURVIVAL HAZARD.",
    "FACTOR /VARIABLES x z y /PRINT=ALL /PLOT=EIGEN ROTATION(1 2) /EXTRACTION=ML /ROTATION=PROMAX.",
    "DISCRIMINANT /GROUPS=g(1,3) /VARIABLES=x z y /METHOD=WILKS /STATISTICS=ALL /CLASSIFY=SEPARATE.",
    "CLUSTER x z y /METHOD=AVERAGE /PRINT=DISTANCE CLUSTER(2,3) /PLOT=DENDROGRAM.",
    "QUICK CLUSTER x z y /CRITERIA=CLUSTER(3) /PRINT=ALL.",
    "RELIABILITY /VARIABLES=x z y /MODEL=ALPHA /STATISTICS=ALL /ICC=MODEL(MIXED).",
    "CORRELATIONS x z y /STATISTICS=ALL.",
    "PARTIAL CORR x WITH y BY z /STATISTICS=ALL.",
    "GENLIN b BY g /MODEL g DISTRIBUTION=BINOMIAL LINK=LOGIT /PRINT=ALL.",
    "PLUM o BY g h WITH x /PRINT=ALL.",
    "MIXED y BY g h WITH x /FIXED=g h x /RANDOM=g | SUBJECT(h) /PRINT=SOLUTION TESTCOV.",
    "MANOVA y x z BY g(1,3) /PRINT=ALL.",
    "CORRESPONDENCE TABLE=g(1,3) BY o(1,3) /PRINT=ALL.",
    "PROBIT b OF s WITH x.",
    "CURVEFIT y WITH x /MODEL=ALL.",
    "SURVIVAL TABLE=y BY g(1,3) /INTERVALS=THRU 20 BY 2 /STATUS=b(1).",
    "DESCRIPTIVES x z y /SAVE.",
    "FREQUENCIES g h y /HISTOGRAM /BARCHART /PIECHART /PERCENTILES=10 90 /GROUPED=y.",
    "RANK VARIABLES=y BY g /NTILES(4) /RANK /NORMAL /PROPORTION.",
    "ROC y BY b(1) /PLOT=CURVE /PRINT=SE COORDINATES.",
    "RATIO STATISTICS x WITH z /PRINT=ALL.",
    "UNIANOVA y BY g h WITH x /EMMEANS=TABLES(g) COMPARE ADJ(SIDAK) /PRINT=ALL.",
];

const MANY_GROUPS: &str = "DATA LIST FREE /g y.
BEGIN DATA
1 -0.84
1 1.02
1 0.95
2 -0.12
2 0.66
2 -0.54
3 -0.12
3 4.87
3 -0.75
4 -1.53
4 1.36
4 1.81
5 -1.27
5 -4.17
5 -0.88
6 0.65
6 1.89
6 -3.06
7 1.64
7 1.26
7 0.92
8 1.87
8 -0.1
8 0.31
9 1.33
9 3.14
9 1.28
10 1.82
10 3.01
10 0.75
11 4.64
11 2.08
11 -1.23
12 2.79
12 3.19
12 4.77
13 2.27
13 2.87
13 3.33
14 3.88
14 7.76
14 1.72
15 1.06
15 2.16
15 1.29
16 3.07
16 2.16
16 3.84
17 0.53
17 5.24
17 1.49
18 2.1
18 3.56
18 2.08
19 4.81
19 3.6
19 4.83
20 6.21
20 4.41
20 1.37
21 1.74
21 4.55
21 2.44
22 5.76
22 4.29
22 2.66
23 4.16
23 4.67
23 3.05
24 2.65
24 2.8
24 2.67
25 6.58
25 4.76
25 6.47
26 4.74
26 6.64
26 4.42
27 7.47
27 7.4
27 7.42
28 6.57
28 6.11
28 4.96
29 6.18
29 4.87
29 7.35
30 3.81
30 5.92
30 3.14
31 4.33
31 4.69
31 6.39
32 6.43
32 4.2
32 7.78
33 5.11
33 6.34
33 7.9
34 6.38
34 6.24
34 7.45
35 9.8
35 7.4
35 8.62
36 7.65
36 7.86
36 7.33
37 9.87
37 7.38
37 9.34
38 7.93
38 7.08
38 6.25
39 5.38
39 6.26
39 5.61
40 4.24
40 10.47
40 8.84
END DATA.
";

fn json(source: &str) -> Option<String> {
    Session::default()
        .run(source, None)
        .ok()
        .map(|result| result.output_with(true, false, false))
}

#[test]
fn a_second_run_gives_the_same_json() {
    let mut different = Vec::new();
    for command in COMMANDS {
        if [
            "OUTFILE",
            "SAVE ",
            "GET ",
            "EXPORT",
            "IMPORT",
            "BOOTSTRAP",
            "SAMPLE",
        ]
        .iter()
        .any(|w| command.contains(w))
        {
            continue;
        }
        let source = format!("{DATA}{command}\n");
        if json(&source) != json(&source) {
            different.push(command.to_string());
        }
    }
    for test in [
        "TUKEY", "GH", "T2", "GT2", "GABRIEL", "C", "SNK", "DUNCAN", "SCHEFFE", "WALLER",
    ] {
        let source = format!("{MANY_GROUPS}ONEWAY y BY g /POSTHOC={test}.\n");
        if json(&source) != json(&source) {
            different.push(format!("ONEWAY {test}"));
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("statscraft-threads-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 12,000 cases, over the 5,000 from which the writer shares the rows among the threads.
const MAKE: &str = "INPUT PROGRAM.
STRING s (A6).
LOOP #i = 1 TO 12000.
COMPUTE x = SIN(#i) * 100.
COMPUTE g = MOD(#i, 7).
COMPUTE n = #i.
COMPUTE s = CONCAT('k', STRING(MOD(#i, 5), F1)).
END CASE.
END LOOP.
END FILE.
END INPUT PROGRAM.
";

/// The bytes of a .sav file but those of the date and time its header holds.
fn without_the_time(mut bytes: Vec<u8>) -> Vec<u8> {
    // 4 (magic) + 60 (product) + 4 + 4 + 4 + 4 + 4 + 8 (bias) = 92, then 9 bytes of date and 8 of time
    for byte in &mut bytes[92..109] {
        *byte = 0;
    }
    bytes
}

#[test]
fn a_sav_file_is_the_same_on_1_2_and_8_threads() {
    let dir = temp_dir("sav");
    let mut session = Session::default();
    session
        .run(
            &format!("CD '{}'.\n{MAKE}SAVE OUTFILE='source.sav'.\nSAVE OUTFILE='source.zsav' /ZCOMPRESSED.", dir.display()),
            None,
        )
        .expect("the source files");
    let mut reference: Option<(Vec<u8>, Vec<u8>, String)> = None;
    for threads in [1, 2, 8] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let (written, zwritten, shown) = pool.install(|| {
            let mut session = Session::default();
            let source = format!(
                "CD '{dir}'.\nGET FILE='source.sav'.\nSAVE OUTFILE='again.sav'.\nSAVE OUTFILE='again.zsav' /ZCOMPRESSED.\n\
                 GET FILE='again.zsav'.\nDESCRIPTIVES x n g.\nFREQUENCIES s /FORMAT=NOTABLE /STATISTICS=MEAN.\n\
                 MEANS x BY s.\nLIST /CASES=FROM 11990 TO 12000.",
                dir = dir.display()
            );
            let result = session.run(&source, None).expect("read and write");
            (
                std::fs::read(dir.join("again.sav")).unwrap(),
                std::fs::read(dir.join("again.zsav")).unwrap(),
                result.output_with(true, false, false),
            )
        });
        let found = (without_the_time(written), without_the_time(zwritten), shown);
        match &reference {
            None => reference = Some(found),
            Some(first) => {
                assert!(first.0 == found.0, "the .sav file on {threads} threads");
                assert!(first.1 == found.1, "the .zsav file on {threads} threads");
                assert!(first.2 == found.2, "the tables on {threads} threads");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
