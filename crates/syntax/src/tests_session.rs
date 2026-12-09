//! Parsing of the session commands: SET, SHOW, PRESERVE, RESTORE, CACHE, CD, DATASET, USE,
//! DISPLAY and LIST.

use super::*;
use crate::test_util::{one, syntax_error};

fn err(source: &str) -> String {
    syntax_error(source).to_string()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn set_takes_subcommands_with_or_without_equals_and_slashes() {
    assert_eq!(
        one(
            "SET UNICODE=ON LOCALE='en_UK' /DECIMAL DOT FORMAT=F10.3 MIOUTPUT=[observed pooled] MXWARNS 5 TNUM BOTH."
        ),
        Command::Set(pairs(&[
            ("UNICODE", "ON"),
            ("LOCALE", "en_UK"),
            ("DECIMAL", "DOT"),
            ("FORMAT", "F10.3"),
            ("MIOUTPUT", "[OBSERVED POOLED]"),
            ("MXWARNS", "5"),
            ("TNUMBERS", "BOTH"),
        ]))
    );
    assert_eq!(
        err("SET WOBBLE=1."),
        "line 1, column 5: unknown SET subcommand WOBBLE"
    );
    assert!(err("SET.").contains("expected: a SET subcommand"));
}

#[test]
fn show_preserve_restore_cache_and_cd() {
    assert_eq!(
        one("SHOW LOCALE /N $VARS FORMAT."),
        Command::Show(vec![
            "LOCALE".into(),
            "N".into(),
            "$VARS".into(),
            "FORMAT".into()
        ])
    );
    assert_eq!(one("SHOW."), Command::Show(vec![]));
    // the keywords SHOW has beyond the SET subcommands
    assert_eq!(
        one("SHOW WEIGHT TMSRECORDING EXTENSIONS MXMEMORY."),
        Command::Show(
            ["WEIGHT", "TMSRECORDING", "EXTENSIONS", "MXMEMORY"]
                .map(String::from)
                .to_vec()
        )
    );
    // SHOW-only names shorten to three letters like the SET names
    assert_eq!(
        one("SHOW DIR VER ENV."),
        Command::Show(
            ["DIRECTORY", "VERSION", "ENVIRONMENT"]
                .map(String::from)
                .to_vec()
        )
    );
    assert_eq!(
        err("SHOW NONSENSE."),
        "line 1, column 6: unknown SHOW keyword NONSENSE"
    );
    // EXT starts both EXTENSIONS and EXTPATHS, so it names neither
    assert_eq!(
        err("SHOW EXT."),
        "line 1, column 6: unknown SHOW keyword EXT"
    );
    assert_eq!(one("PRESERVE."), Command::Preserve(vec![]));
    assert_eq!(
        one("PRESERVE LOCALE."),
        Command::Preserve(vec!["LOCALE".into()])
    );
    assert_eq!(
        one("RESTORE LOCALE."),
        Command::Restore(vec!["LOCALE".into()])
    );
    assert_eq!(one("CACHE."), Command::Cache);
    assert_eq!(one("CD '/data/2026'."), Command::Cd("/data/2026".into()));
    assert_eq!(one("CD data."), Command::Cd("data".into()));
}

#[test]
fn file_handle_and_handles_in_place_of_paths() {
    assert_eq!(
        one("FILE HANDLE wave /NAME='w2.sav' /MODE=CHAR /RECFORM=V /LRECL=200 /ENCODING='1257'."),
        Command::FileHandle {
            name: "wave".into(),
            path: "w2.sav".into(),
            encoding: Some("1257".into()),
            ignored: vec!["RECFORM".into(), "LRECL".into()],
        }
    );
    // the old form without a slash
    assert!(matches!(
        one("FILE HANDLE w NAME='x'."),
        Command::FileHandle { .. }
    ));
    assert!(err("FILE HANDLE w /NAME='x' /MODE=BINARY.").contains("binary"));
    assert!(err("FILE HANDLE w /MODE=360 /NAME='x'.").contains("MODE=360"));
    assert!(err("FILE HANDLE w.").contains("NAME"));
    assert!(matches!(one("GET FILE=wave."), Command::Get { file, .. } if file == "wave"));
    assert!(
        matches!(one("SAVE OUTFILE wave."), Command::Save { outfile, .. } if outfile == "wave")
    );
    assert!(matches!(one("INCLUDE lib."), Command::Insert { file, .. } if file == "lib"));
}

#[test]
fn dataset_commands() {
    let d = |c: DatasetCommand| Command::Dataset(c);
    assert_eq!(
        one("DATASET NAME base WINDOW=FRONT."),
        d(DatasetCommand::Name("base".into()))
    );
    assert_eq!(
        one("DATASET ACTIVATE base."),
        d(DatasetCommand::Activate("base".into()))
    );
    assert_eq!(
        one("DATASET COPY men WINDOW=HIDDEN."),
        d(DatasetCommand::Copy("men".into()))
    );
    assert_eq!(
        one("DATASET DECLARE out."),
        d(DatasetCommand::Declare("out".into()))
    );
    assert_eq!(one("DATASET CLOSE *."), d(DatasetCommand::Close(None)));
    assert_eq!(one("DATASET CLOSE ALL."), d(DatasetCommand::CloseAll));
    assert_eq!(
        one("DATASET CLOSE men."),
        d(DatasetCommand::Close(Some("men".into())))
    );
    assert_eq!(one("DATASET DISPLAY."), d(DatasetCommand::Display));
    assert!(err("DATASET ACTIVATE base WINDOW=MINIMIZED.").contains("expected: ASIS, FRONT"));
}

#[test]
fn use_takes_all_or_a_range_of_case_numbers() {
    assert_eq!(one("USE ALL."), Command::Use(None));
    assert_eq!(one("USE THRU."), Command::Use(None));
    assert_eq!(
        one("USE 3 THRU 10 /PERMANENT."),
        Command::Use(Some(UseRange {
            first: Some(CasePoint::Case(3)),
            last: Some(CasePoint::Case(10)),
            permanent: true
        }))
    );
    assert_eq!(
        one("USE FIRST THRU 5."),
        Command::Use(Some(UseRange {
            first: None,
            last: Some(CasePoint::Case(5)),
            permanent: false
        }))
    );
    assert_eq!(
        one("USE Y 2019 M 4 THRU YEAR 2020."),
        Command::Use(Some(UseRange {
            first: Some(CasePoint::Date(vec![
                (DateUnit::Year, 2019.0),
                (DateUnit::Month, 4.0)
            ])),
            last: Some(CasePoint::Date(vec![(DateUnit::Year, 2020.0)])),
            permanent: false
        }))
    );
    assert!(err("USE 3 THRU Y 2020.").contains("either by case numbers or by dates"));
    assert!(err("USE 9 THRU 2.").contains("the end of the range comes before its start"));
}

#[test]
fn display_and_list_forms() {
    let display = |what: &str, sorted, variables: Option<Vec<VarItem>>| {
        Command::Display(Display {
            what: what.into(),
            sorted,
            variables,
        })
    };
    let x = || Some(vec![VarItem::Name("x".into())]);
    assert_eq!(one("DISPLAY."), display("NAMES", false, None));
    assert_eq!(
        one("DISPLAY DICTIONARY /VARIABLES=x."),
        display("DICTIONARY", false, x())
    );
    assert_eq!(
        one("DISPLAY SORTED LABELS VARIABLES=x."),
        display("LABELS", true, x())
    );
    assert_eq!(one("DISPLAY VARIABLES=x."), display("NAMES", false, x()));
    assert_eq!(
        one("DISPLAY @ATTRIBUTES."),
        display("@ATTRIBUTES", false, None)
    );
    assert_eq!(
        one("DISPLAY FILE LABEL."),
        display("FILE LABEL", false, None)
    );
    assert_eq!(
        one("LIST."),
        Command::List(List {
            variables: None,
            from: 1,
            to: None,
            by: 1,
            numbered: false
        })
    );
    assert_eq!(
        one("LIST a b /CASES=FROM 2 TO 9 BY 3 /FORMAT=NUMBERED SINGLE."),
        Command::List(List {
            variables: Some(vec![VarItem::Name("a".into()), VarItem::Name("b".into())]),
            from: 2,
            to: Some(9),
            by: 3,
            numbered: true
        })
    );
    assert_eq!(
        one("LIST VARIABLES=ALL /CASES 100."),
        Command::List(List {
            variables: Some(vec![VarItem::All]),
            from: 1,
            to: Some(100),
            by: 1,
            numbered: false
        })
    );
}

/// FILE LABEL: free text or a quoted label, whose closing quote ends it (the rest of the
/// command is not part of the label); a label over 64 bytes is an error at the command.
#[test]
fn file_label_ends_at_the_closing_quote_and_holds_64_bytes() {
    assert_eq!(
        one("FILE LABEL Wave 3 panel."),
        Command::FileLabel("Wave 3 panel".into(), false)
    );
    assert_eq!(
        one("FILE LAB 'it''s quoted' trailing words."),
        Command::FileLabel("it's quoted".into(), true)
    );
    // an apostrophe closes the quoted label, and what follows is dropped without being read
    assert_eq!(
        one("FILE LABEL 'Wave's first round.'."),
        Command::FileLabel("Wave".into(), true)
    );
    assert_eq!(
        one("FILE LABEL \"Wave's first round\"."),
        Command::FileLabel("Wave's first round".into(), false)
    );
    let fits = format!("FILE LABEL {}.", "z".repeat(64));
    assert_eq!(one(&fits), Command::FileLabel("z".repeat(64), false));
    let long = format!("FILE LABEL {}.", "z".repeat(65));
    assert_eq!(
        syntax_error(&long).message,
        "the file label takes 65 bytes in UTF-8; a file label holds at most 64"
    );
}
