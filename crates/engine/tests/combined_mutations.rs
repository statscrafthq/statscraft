//! The data side and the syntax side together: the commands of the other tests, each mutated
//! the way the syntax fuzzer does (tokens dropped, repeated, swapped, cut, wrong types, huge
//! numbers), run on the base data after one of the changes of the degenerate-data test (a
//! constant variable, one case, zero weights, text for numbers, dates beyond the calendar and
//! the rest). Each run must end with a result or an error that names the trouble: no panic, no
//! run of 30 seconds or more, no one allocation of 256 MB or more, no NaN or infinity in a
//! cell or a message (the checks of the degenerate-data test).
//!
//! The default test takes every sixth command with one mutant on two changes each, in about a
//! minute. COMBINED_ALL=1 runs every command with COMBINED_VARIANTS mutants (default 2) on
//! COMBINED_CHANGES changes (default 3) each, chosen by the generator, and takes a quarter of
//! an hour: `cargo test -p statscraft-engine --test engine -- --ignored --nocapture combined`.

use crate::degenerate_data::{DATA, Ended, run, shown};
use crate::no_valid_cases::COMMANDS;
use crate::robustness::{Rng, mutate, vocabulary};
use crate::stats_syntax::valid_seeds;
use std::time::Duration;

fn number(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn go(every: usize, variants: usize, changes: usize) {
    let mut commands: Vec<&str> = COMMANDS.to_vec();
    for seed in valid_seeds() {
        if !commands.contains(&seed) {
            commands.push(seed);
        }
    }
    let words = vocabulary();
    let mut rng = Rng(0x00c0_ffee_5eed_0001);
    let mut failures = Vec::new();
    let mut runs = 0;
    'all: for (k, command) in commands.iter().enumerate() {
        // the neural network takes minutes in a debug build on its own
        if command.starts_with("MLP") {
            continue;
        }
        let mut inputs = vec![command.to_string()];
        for _ in 0..variants {
            inputs.push(mutate(command, &words, &mut rng));
        }
        for input in inputs {
            // a name repeated a thousand times is a matrix of a thousand rows (FACTOR takes 14
            // seconds in a release build for it, the cube of the size); the size of inputs is
            // the job of the syntax fuzzer, what is asked here is the data
            if input.len() > 1500 {
                continue;
            }
            // the generator advances for every command, so a thinner run keeps the same pairs
            let picks: Vec<usize> = (0..changes).map(|_| rng.below(DATA.len())).collect();
            if k % every != 0 {
                continue;
            }
            for at in picks {
                let (name, transform) = DATA[at];
                let source = format!("{transform}{input}\n");
                runs += 1;
                match run(source.clone(), Duration::from_secs(30), false) {
                    Ended::Fine(found) => failures.extend(
                        found
                            .into_iter()
                            .map(|f| format!("[{name}] {f}: {}", shown(&source))),
                    ),
                    Ended::Hang => {
                        failures.push(format!("[{name}] no end within 30 s: {}", shown(&source)));
                        // the thread is still running: stop here rather than start more beside it
                        break 'all;
                    }
                }
            }
        }
    }
    failures.sort();
    failures.dedup();
    assert!(
        failures.is_empty(),
        "{} troubles in {runs} runs:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn mutated_commands_meet_changed_data() {
    go(6, 1, 2);
}

#[test]
#[ignore = "a quarter of an hour; run by hand"]
fn every_mutated_command_meets_changed_data() {
    let every = if std::env::var("COMBINED_ALL").is_ok() {
        1
    } else {
        6
    };
    go(
        every,
        number("COMBINED_VARIANTS", 2),
        number("COMBINED_CHANGES", 3),
    );
}
