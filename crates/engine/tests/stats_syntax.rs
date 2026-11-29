//! The statistics commands given broken syntax: a command cut short, with a word dropped, doubled,
//! swapped or replaced by a random one, an unterminated quote, a number too large for any field,
//! a subcommand repeated, dropped or unknown, a list that is empty. The seeds are some 190
//! commands written for the tests of these procedures; STATS_SYNTAX_EXTRA=file.json adds more
//! seeds (a JSON array of strings) from outside the repository. Each mutant must end in a result or a
//! clear error within the time limit, never in a panic, with no one allocation of a size the
//! input does not call for, and after an error the active dataset is the one the run began
//! with (the allocations are watched by the allocator of damaged_files.rs, one run at a time).
//! STATS_SYNTAX_MUTANTS=n gives each seed n mutants (20 by default).

use crate::damaged_files::{BIGGEST, ONE_AT_A_TIME, WATCHING};
use statscraft_data::Dataset;
use statscraft_engine::session::Session;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

/// The most one allocation may ask for in a run on 30 cases.
pub(crate) const BIG: usize = 256 << 20;

/// A xorshift sequence: the same mutants on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// The words a mutant may put in.
const WORDS: &[&str] = &[
    "BY",
    "WITH",
    "TO",
    "THRU",
    "ALL",
    "NONE",
    "LOWEST",
    "HIGHEST",
    "MISSING",
    "INCLUDE",
    "EXCLUDE",
    "LISTWISE",
    "PAIRWISE",
    "x",
    "y",
    "z",
    "g",
    "h",
    "b",
    "o",
    "s",
    "w",
    "nosuch",
    "#t",
    "$sysmis",
    "/",
    "(",
    ")",
    "=",
    ",",
    ".",
    "'",
    "\"",
    "(1,3)",
    "(0,1)",
    "(1)",
    "(D)",
    "F8.2",
    "A0",
    "F0",
    "99999999999999999999",
    "1e999",
    "-1",
    "0",
    "4294967296",
    "2147483648",
    "0.0000000001",
    "0.5",
    "1000000",
    "/MISSING=",
    "/STATISTICS=ALL",
    "/PRINT=ALL",
    "/PLOT=ALL",
    "/CRITERIA=",
    "/METHOD=",
    "/MODEL=",
    "/DESIGN=",
    "/SAVE=",
    "/OUTFILE=*",
    "/NOSUCH=1",
    "/POSTHOC=ALL",
    "MXITER(0)",
    "MXITER(99999999)",
    "CIN(0)",
    "CIN(100)",
    "CIN(200)",
    "ALPHA(0)",
    "ALPHA(1)",
    "**",
    "+",
    "-",
    "AND",
    "OR",
    "NOT",
];

fn tokens(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut word = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() || matches!(c, '_' | '#' | '$' | '@') {
            word.push(c);
        } else {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            out.push(c.to_string());
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// One mutant of `seed`: how it was made, and the text.
fn mutate(seed: &str, rng: &mut Rng) -> (String, String) {
    let mut toks = tokens(seed);
    if toks.is_empty() {
        return ("empty".into(), String::new());
    }
    let how = rng.below(13);
    let at = rng.below(toks.len());
    let name = match how {
        0 => {
            let cut = rng.below(seed.len().max(1));
            let cut = (0..=cut)
                .rev()
                .find(|&i| seed.is_char_boundary(i))
                .unwrap_or(0);
            return ("cut".into(), seed[..cut].to_string());
        }
        1 => {
            toks.remove(at);
            "drop"
        }
        2 => {
            let t = toks[at].clone();
            toks.insert(at, t);
            "double"
        }
        3 => {
            toks[at] = WORDS[rng.below(WORDS.len())].to_string();
            "replace"
        }
        4 => {
            let w = WORDS[rng.below(WORDS.len())].to_string();
            toks.insert(at, w);
            "insert"
        }
        5 => {
            let next = (at + 1).min(toks.len() - 1);
            toks.swap(at, next);
            "swap"
        }
        6 => {
            toks.insert(
                at,
                ["'", "\"", "(", ")", "[", "{"][rng.below(6)].to_string(),
            );
            "bracket"
        }
        7 => {
            for t in toks
                .iter_mut()
                .filter(|t| t.chars().all(|c| c.is_ascii_digit()))
            {
                *t = ["99999999999999999999999", "4294967296", "2147483648", "0"][rng.below(4)]
                    .into();
            }
            "huge"
        }
        8 => {
            // a subcommand said twice
            let parts: Vec<&str> = seed.split('/').collect();
            if parts.len() > 1 {
                let k = 1 + rng.below(parts.len() - 1);
                let mut again = parts.clone();
                again.insert(k, parts[k]);
                return ("repeated subcommand".into(), again.join("/"));
            }
            return (
                "unterminated".into(),
                format!("{} '", seed.trim_end_matches('.')),
            );
        }
        9 => {
            // a subcommand dropped
            let parts: Vec<&str> = seed.split('/').collect();
            if parts.len() > 1 {
                let k = 1 + rng.below(parts.len() - 1);
                let mut fewer = parts.clone();
                fewer.remove(k);
                let mut text = fewer.join("/");
                if !text.trim_end().ends_with('.') {
                    text.push('.');
                }
                return ("dropped subcommand".into(), text);
            }
            toks.remove(at);
            "drop"
        }
        10 => {
            // an unknown subcommand before the end
            let text = seed.trim_end().trim_end_matches('.');
            return (
                "unknown subcommand".into(),
                format!("{text} /NOSUCH=1 ALL."),
            );
        }
        11 => {
            // a list that is empty: every word between a BY or WITH and the next slash gone
            let mut out = Vec::new();
            let mut skipping = false;
            for t in &toks {
                if skipping && (t == "/" || t == ".") {
                    skipping = false;
                }
                if !skipping {
                    out.push(t.clone());
                }
                if t == "BY" || t == "WITH" || t == "=" {
                    skipping = true;
                }
            }
            return ("empty list".into(), out.concat());
        }
        _ => {
            return (
                "unterminated".into(),
                format!("{} '{}", seed.trim_end_matches('.'), "text"),
            );
        }
    };
    (name.to_string(), toks.concat())
}

fn base() -> Session {
    let mut session = Session::default();
    session.run(BASE, None).unwrap_or_else(|e| panic!("{e:?}"));
    session
}

/// What a run of `source` came to.
enum Ended {
    Ok,
    Error,
    Panic(String),
    Big(usize),
    Hang,
}

/// Runs `source` on the base dataset on a thread with the stack of a run's thread (2 MiB, as the
/// window's worker has); the dataset after an error must be the one before.
fn run_on_base(source: String, limit: Duration) -> Ended {
    let (send, receive) = mpsc::channel();
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // the watch counts one run at a time (the reads of damaged_files.rs use it too)
                let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
                let mut session = base();
                let before: Dataset = session.dataset().unwrap().clone();
                WATCHING.with(|w| w.set(true));
                BIGGEST.store(0, Ordering::Relaxed);
                let ended = match session.run(&source, None) {
                    Ok(_) => Ended::Ok,
                    Err(errors) => {
                        let text = errors
                            .iter()
                            .map(|e| e.text())
                            .collect::<Vec<_>>()
                            .join("; ");
                        match session.dataset() {
                            Some(after) if *after == before => Ended::Error,
                            _ => Ended::Panic(format!("the dataset changed after: {text}")),
                        }
                    }
                };
                WATCHING.with(|w| w.set(false));
                match BIGGEST.load(Ordering::Relaxed) {
                    size if size > BIG => Ended::Big(size),
                    _ => ended,
                }
            }));
            let ended = result.unwrap_or_else(|panic| {
                let text = panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                Ended::Panic(format!("panic: {text}"))
            });
            let _ = send.send(ended);
        })
        .unwrap();
    receive.recv_timeout(limit).unwrap_or(Ended::Hang)
}

fn shown(source: &str) -> String {
    source.replace('\n', " / ").chars().take(160).collect()
}

fn troubles(inputs: Vec<(String, String)>, limit: Duration) -> Vec<String> {
    let mut out = Vec::new();
    for (label, source) in inputs {
        if std::env::var("STATS_SYNTAX_TRACE").is_ok() {
            eprintln!("@@ {label}: {}", shown(&source));
        }
        match run_on_base(source.clone(), limit) {
            Ended::Ok | Ended::Error => {}
            Ended::Panic(text) => out.push(format!("{label}: {text}: {}", shown(&source))),
            Ended::Big(size) => out.push(format!(
                "{label}: one allocation of {} MB: {}",
                size >> 20,
                shown(&source)
            )),
            Ended::Hang => {
                out.push(format!(
                    "{label}: no end within {limit:?}: {}",
                    shown(&source)
                ));
                // the thread still runs: stop here rather than pile more on
                break;
            }
        }
    }
    out
}

/// The seeds that are valid commands (the others are broken syntax of their own).
pub(crate) fn valid_seeds() -> Vec<&'static str> {
    SEEDS
        .iter()
        .copied()
        .filter(|seed| statscraft_syntax::parse(seed).1.is_empty())
        .collect()
}

/// Starts of seeds whose own run is too slow for a debug build to mutate 20 times over (the
/// network fitting takes minutes); a mutant of these is tested by the release-mode runs by hand.
const SLOW_SEEDS: &[&str] = &["MLP y (MLEVEL=N)"];

/// Seeds from outside the repository: STATS_SYNTAX_EXTRA names a JSON array of strings.
fn extra_seeds() -> Vec<&'static str> {
    let Ok(path) = std::env::var("STATS_SYNTAX_EXTRA") else {
        return Vec::new();
    };
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let seeds: Vec<String> = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
    seeds
        .into_iter()
        .map(|seed| &*Box::leak(seed.into_boxed_str()))
        .collect()
}

fn seeds_to_mutate() -> Vec<&'static str> {
    valid_seeds()
        .into_iter()
        .chain(extra_seeds())
        .filter(|seed| !SLOW_SEEDS.iter().any(|slow| seed.starts_with(slow)))
        .collect()
}

#[test]
fn most_of_the_seeds_are_valid_commands() {
    // a mutant of a seed that is already broken tests the same things, but the mutants of the
    // valid ones are the point
    let valid = valid_seeds();
    assert!(
        valid.len() * 10 >= SEEDS.len() * 8,
        "{} of {}",
        valid.len(),
        SEEDS.len()
    );
}

/// The mutants write files by relative name (OUTFILE, SAVE, EXPORT), so the real run is the same
/// test in a child process whose working folder is a temporary one.
#[test]
fn broken_statistics_syntax_gives_an_error_and_leaves_the_dataset() {
    if std::env::var("STATS_SYNTAX_CHILD").is_ok() {
        mutate_everything();
        return;
    }
    let folder = std::env::temp_dir().join(format!("stats_syntax_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "stats_syntax::broken_statistics_syntax_gives_an_error_and_leaves_the_dataset",
            "--nocapture",
        ])
        .env("STATS_SYNTAX_CHILD", "1")
        .current_dir(&folder)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn mutate_everything() {
    let mut rng = Rng(0x57a7_0001);
    let per_seed = std::env::var("STATS_SYNTAX_MUTANTS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20);
    let mut inputs = Vec::new();
    for seed in seeds_to_mutate() {
        inputs.push(("seed".to_string(), seed.to_string()));
        for _ in 0..per_seed {
            inputs.push(mutate(seed, &mut rng));
        }
    }
    let found = troubles(inputs, Duration::from_secs(30));
    assert!(
        found.is_empty(),
        "{} troubles:\n{}",
        found.len(),
        found.join("\n")
    );
}
pub(crate) const BASE: &str = "DATA LIST FREE /g h x z y b o s w.\nBEGIN DATA\n1 1 8.65 4.74 14.77 0 1 1 1\n2 1 7.68 3.68 14.04 1 2 2 2\n3 1 6.36 1.54 11.42 0 3 3 3\n1 2 5.65 0.79 9.31 1 4 4 1\n2 2 4.45 1.97 9.12 0 1 1 2\n3 2 8.6 2.72 10.92 1 2 2 3\n1 1 4.56 1.34 9.62 0 3 3 1\n2 1 4.72 1.59 10.34 1 4 4 2\n3 1 4.04 4.46 8.35 0 1 1 3\n1 2 2.89 0.12 6.96 1 2 2 1\n2 2 3.6 0.68 3.47 0 3 3 2\n3 2 6.4 0.91 12.73 1 4 4 3\n1 1 8.15 3.98 13.26 0 1 1 1\n2 1 7.1 3.95 9.87 1 2 2 2\n3 1 3.83 4.9 10.86 0 3 3 3\n1 2 7.03 3.58 12.03 1 4 4 1\n2 2 4.69 2.65 6.82 0 1 1 2\n3 2 5.01 4.16 11.63 1 2 2 3\n1 1 3.83 4.41 9.74 0 3 3 1\n2 1 5.54 4.6 10.27 1 4 4 2\n3 1 6.79 2.43 13.78 0 1 1 3\n1 2 6.6 0.83 13.03 1 2 2 1\n2 2 8.26 1.34 15.61 0 3 3 2\n3 2 8.66 3.53 15.11 1 4 4 3\n1 1 5.03 2.59 8.68 0 1 1 1\n2 1 3.49 1.04 7.16 1 2 2 2\n3 1 5.1 4.67 11.1 0 3 3 3\n1 2 7.56 3.63 12.46 1 4 4 1\n2 2 8.26 0.96 14.49 0 1 1 2\n3 2 6.22 1.37 12.34 1 2 2 3\nEND DATA.\nVALUE LABELS g 1 'a' 2 'b' 3 'c'.\n";
const SEEDS: &[&str] = &[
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
    "SURVIVAL TABLE=y /INTERVALS=THRU 100 BY 10 /STATUS=b(1).",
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
    "FREQUENCIES x /FORMAT=NOTABLE /NTILES=4 /STATISTICS=MODE.",
    "DESCRIPTIVES x /SAVE.\nLIST zx.",
    "REGRESSION /STATISTICS=COEFF R ANOVA CHANGE /DEPENDENT y /METHOD=STEPWISE x z /RESIDUALS=DURBIN /SAVE=PRED RESID.\nLIST pre_1 res_1.",
    "GRAPH /SCATTERPLOT=x WITH y.",
    "PPLOT /VARIABLES=y /DISTRIBUTION=NORMAL.",
    "FACTOR /VARIABLES x z y /EXTRACTION=PC /ROTATION=VARIMAX /PRINT=ROTATION.",
    "PRINCALS VARIABLES=g(3) h(2) o(4) /ANALYSIS=g h o.",
    "OVERALS VARIABLES=g(3) h(2) o(4) /ANALYSIS=g h o /SETS=3(1,1,1).",
    "ANACOR TABLE=g(1,3) BY o(1,4).",
    "GENLIN y BY g h WITH x /MODEL g h x /REPEATED SUBJECT=g.",
    "GLM y BY g /LMATRIX=g 1 -1 0.",
    "OPTIMAL BINNING /VARIABLES GUIDE=b BIN=x.",
    "KM y BY g /STATUS=b(1) /PRINT=MEAN.",
    "PARTIAL CORR x y BY z.",
    "GLM y BY g /POSTHOC=g(TUKEY BONFERRONI SCHEFFE LSD SNK DUNCAN GH T2 T3 C DUNNETT GT2 GABRIEL QREGW FREGW TUKEYB).",
    "UNIANOVA y BY g h /POSTHOC=g h(TUKEY GH) /EMMEANS=TABLES(g*h) COMPARE(g).",
    "ONEWAY y BY g /POSTHOC=SNK DUNCAN GH T2 T3 C DUNNETT GT2 GABRIEL QREGW FREGW BONFERRONI SIDAK SCHEFFE LSD /STATISTICS=BROWNFORSYTHE WELCH.",
    "ONEWAY y BY g /CONTRAST=1 -1 0 /CONTRAST=1 0 -1 /POLYNOMIAL=2.",
    "EXAMINE y BY g h /PLOT=BOXPLOT HISTOGRAM NPPLOT SPREADLEVEL /STATISTICS=DESCRIPTIVES EXTREME /PERCENTILES.",
    "MEANS y BY g BY h /STATISTICS=ANOVA LINEARITY.",
    "CROSSTABS g BY h BY o /STATISTICS=ALL /CELLS=ALL.",
    "CROSSTABS g BY h /STATISTICS=CMH(1) RISK KAPPA MCNEMAR ETA.",
    "NPAR TESTS /FRIEDMAN=x z y.",
    "NPAR TESTS /COCHRAN=b o.",
    "NPAR TESTS /MCNEMAR=b WITH b.",
    "NPAR TESTS /MEDIAN=y BY g(1,3).",
    "T-TEST GROUPS=g(1,3) /VARIABLES=y.",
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
/// STATS_SYNTAX_SCAN=1 times every seed alone and prints those that take over 3 seconds.
#[test]
#[ignore = "manual tool: set STATS_SYNTAX_SCAN=1 and run with --ignored to time every seed"]
fn scan_for_slow_seeds() {
    if std::env::var("STATS_SYNTAX_SCAN").is_err() {
        return;
    }
    for seed in seeds_to_mutate() {
        let started = std::time::Instant::now();
        let ended = run_on_base(seed.to_string(), Duration::from_secs(20));
        if started.elapsed() > Duration::from_secs(3) {
            eprintln!("SLOW {:?}: {}", started.elapsed(), shown(seed));
        }
        if matches!(ended, Ended::Hang) {
            // the thread still holds the run lock, so every later seed would wait for it
            break;
        }
    }
}
