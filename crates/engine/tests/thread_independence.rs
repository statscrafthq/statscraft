//! Results do not depend on the threads or on the run. The same input gives the same JSON, to
//! the last bit, when it runs twice in a row (which also tells a hash map's order that came
//! through: each map has its own random order), and a .sav file is written and read the same on
//! a pool of 1, 2 or 8 threads: the file's bytes but for the time it was made, and the data and
//! the statistics read back. (The threads of ONEWAY's post hoc pairs are tested in the module
//! itself, on 1 to 64 threads.) Invented data.

use crate::common::COMMANDS;
use crate::common::DATA_5 as DATA;
use statscraft_engine::session::Session;
use std::path::PathBuf;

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

/// The JSON of a run, or its error: a command that fails every time must not count as repeatable.
fn json(source: &str) -> Result<String, String> {
    Session::default()
        .run(source, None)
        .map(|result| result.output_with(true, false, false))
        .map_err(|error| format!("{error:?}"))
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
        let first = json(&source);
        if let Err(error) = &first {
            different.push(format!("{command} fails: {error}"));
        } else if first != json(&source) {
            different.push(command.to_string());
        }
    }
    for test in [
        "TUKEY", "GH", "T2", "GT2", "GABRIEL", "C", "SNK", "DUNCAN", "SCHEFFE", "WALLER",
    ] {
        let source = format!("{MANY_GROUPS}ONEWAY y BY g /POSTHOC={test}.\n");
        let first = json(&source);
        if let Err(error) = &first {
            different.push(format!("ONEWAY {test} fails: {error}"));
        } else if first != json(&source) {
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
