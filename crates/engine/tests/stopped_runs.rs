//! A run that stops at an error keeps the output of the commands before it, as a syntax file
//! that stops at an error does: their tables and the files they wrote stay, while the run's
//! changes to the data are dropped.

use statscraft_engine::session::Session;

#[test]
fn a_run_that_stops_keeps_the_tables_and_files_of_the_commands_before_the_error() {
    let dir = std::env::temp_dir().join(format!("statscraft-stopped-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut s = Session::default();
    s.set_base_dir(Some(dir.clone()));
    let source = format!(
        "CD '{}'.
DATA LIST LIST /x.
BEGIN DATA
1
2
END DATA.
LIST.
SAVE OUTFILE='before.sav'.
SORT CASES BY x (D) /OUTFILE='sorted.sav'.
COMPUTE y = x * 2.
DESCRIPTIVES nothing.
LIST.",
        dir.display()
    );
    let errors = s.run(&source, None).unwrap_err();
    assert_eq!(errors[0].line, Some(11));
    let stopped = s.take_stopped();
    let names: Vec<&str> = stopped.commands.iter().map(|c| c.name.as_str()).collect();
    // the commands before the error, in order, and none after it
    assert_eq!(names.last(), Some(&"COMPUTE"), "{names:?}");
    assert!(!names.contains(&"DESCRIPTIVES"), "{names:?}");
    let list = stopped.commands.iter().find(|c| c.name == "LIST").unwrap();
    assert_eq!(list.tables.len(), 1);
    assert_eq!(list.tables[0].rows.len(), 2);
    assert_eq!(stopped.saved_data_files, ["before.sav", "sorted.sav"]);
    assert!(dir.join("before.sav").exists());
    assert!(dir.join("sorted.sav").exists());
    // the data changes of the run are dropped, and taking the record empties it
    assert!(s.dataset().is_none());
    assert!(s.take_stopped().commands.is_empty());
    // a run that does not fail leaves nothing stopped
    s.run("DATA LIST LIST /z.\nBEGIN DATA\n1\nEND DATA.", None)
        .unwrap();
    assert!(s.take_stopped().commands.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}
