//! A data file whose header or dictionary was changed in a way that still reads: every field of
//! the header and the dictionary of a file the engine wrote is set to each of the extreme values
//! (see damaged_files.rs), and whatever file still opens is given to commands that take every
//! variable. Each must end with a result or an error that names the trouble: no panic, no run of
//! a minute, no one allocation the file's size does not support, no NaN or infinity in a cell or
//! a message. Invented data (the four cases of damaged_files.rs).

use crate::damaged_files::{good_files, mutants, temp_dir, watched};
use crate::degenerate_data::problems;
use statscraft_data::Dataset;
use statscraft_engine::session::Session;
use std::path::Path;

/// Commands that name no variable, so they fit whatever the file's dictionary says.
const COMMANDS: &[&str] = &[
    "DISPLAY DICTIONARY.",
    "DESCRIPTIVES ALL.",
    "FREQUENCIES ALL.",
    "CORRELATIONS ALL.",
    "CODEBOOK ALL.",
    "LIST ALL.",
    "SUMMARIZE /TABLES=ALL.",
    "SAVE OUTFILE='altered_out.zsav' /ZCOMPRESSED.",
    "GET FILE='altered_out.zsav'.\nDISPLAY DICTIONARY.",
    "SAVE TRANSLATE OUTFILE='altered_out.csv' /TYPE=CSV /FIELDNAMES /REPLACE.",
];

/// Runs the commands on the dataset, each from the dataset as it was read.
fn meet_the_commands(dir: &Path, data: Dataset) -> Result<(), String> {
    let mut found = Vec::new();
    for command in COMMANDS {
        let mut session = Session::with_dataset(Some(data.clone()));
        session.set_base_dir(Some(dir.to_path_buf()));
        // an error that names the trouble is an answer; what is checked is what the run says
        let source = format!("CD '{}'.\n{command}", dir.display());
        if let Ok(result) = session.run(&source, None) {
            let _ = result.output(true, false);
            let _ = result.output(false, false);
            for item in &result.commands {
                for table in &item.tables {
                    found.extend(
                        problems(table)
                            .into_iter()
                            .map(|f| format!("{command}: {f}")),
                    );
                }
            }
        }
    }
    if found.is_empty() {
        Ok(())
    } else {
        Err(found.join("; "))
    }
}

/// The mutants of `file` (one of the good files) at every `step`th offset meet the commands.
fn altered_file_meets_the_commands(file: &str, step: usize) {
    let dir = temp_dir(&format!("altered-{file}"));
    good_files(&dir);
    let path = dir.join("altered.sav");
    let mut troubles = Vec::new();
    let mut opened = 0;
    let good = std::fs::read(dir.join(file)).unwrap();
    for (label, bytes) in mutants(&good, 1800, 64, step) {
        std::fs::write(&path, &bytes).unwrap();
        let Ok(data) = Dataset::read_sav(&path) else {
            continue;
        };
        opened += 1;
        // a SAVE that fails must not leave the file of the last mutant for the next GET
        let _ = std::fs::remove_file(dir.join("altered_out.zsav"));
        let work = dir.clone();
        // the commands write files with buffers of their own (4 MB): what is watched for is
        // a size of 64 MB or more, which the four cases of the file cannot ask for
        // the problems in the commands' tables are troubles as much as a hang or a panic
        if let Err(trouble) = watched(&format!("{file} {label}"), 1 << 20, move || {
            meet_the_commands(&work, data)
        })
        .and_then(|found| found.map_err(|found| format!("{file} {label}: {found}")))
        {
            troubles.push(trouble);
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(opened > 20, "only {opened} altered files opened");
    assert!(
        troubles.is_empty(),
        "{} troubles of {opened} files that opened, the first ones:\n{}",
        troubles.len(),
        troubles
            .iter()
            .take(25)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn a_plain_sav_that_still_reads_after_its_header_is_changed_meets_the_commands() {
    altered_file_meets_the_commands("good_plain.sav", 4);
}

#[test]
fn a_compressed_sav_that_still_reads_after_its_header_is_changed_meets_the_commands() {
    altered_file_meets_the_commands("good.sav", 12);
}

#[test]
fn a_zsav_that_still_reads_after_its_header_is_changed_meets_the_commands() {
    altered_file_meets_the_commands("good.zsav", 12);
}
