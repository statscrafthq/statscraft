//! Splitting a syntax file skips work that cannot change the result: the tokens of a line no
//! macro or command reads, reading a command's start twice, tokenizing a whole line for its first
//! words. Each must give what the longer way gives, on every kind of line.

use crate::macros::{Kind, tokenize, tokenize_first};
use crate::preprocess::TOKENS_ALWAYS;
use crate::split::{READ_STARTS_AGAIN, split_commands};

/// Lines and files of every kind a source can hold.
fn corpus() -> Vec<String> {
    let mut sources: Vec<String> = [
        "COMPUTE x = 1.",
        "compute x = 1.\nIF (x > 2) y = 3.\nEXECUTE.",
        "* a comment.\nCOMPUTE x = 1.",
        "COMMENT a comment\n that goes on.\nCOMPUTE x = 1.",
        "COM x = 1.",
        "DOCUMENT a note\n\n over two paragraphs.\nCOMPUTE x = 1.",
        "TITLE 'a title'.\nSUBTITLE \"another\".\nFILE LABEL some label.",
        "DEFINE !m (a = !TOKENS(1))\nCOMPUTE !a = 1.\n!ENDDEFINE.\n!m a = y.\n!m a = z.",
        "DEFINE !m ()\nCOMPUTE q = 1.\n!ENDDEFINE.\n!OFFEXPAND.\n!m.\n!ONEXPAND.\n!m.",
        "!OFFEXPAND.\nCOMPUTE x = 1.\n!ONEXPAND.",
        "SET DECIMAL=COMMA.\nCOMPUTE x = 1,5.\nSET DECIMAL=DOT.",
        "SET MPRINT=YES.\nDEFINE !m ()\nCOMPUTE q = 1.\n!ENDDEFINE.\n!m.",
        "PRESERVE.\nSET WIDTH=80.\nRESTORE.",
        "CD '/tmp'.\nFILE HANDLE h /NAME='x.sav'.\nGET FILE=h.",
        "INCLUDE 'missing.sps'.\nCOMPUTE x = 1.",
        "BEGIN DATA\n1 2\n3 4\nEND DATA.\nLIST.",
        "DATA LIST FREE / a b.\nBEGIN DATA\n1 2\nEND DATA.",
        "BEGIN PROGRAM PYTHON3.\nprint(1)\nEND PROGRAM.\nLIST.",
        "COMPUTE s = 'it''s'.\nCOMPUTE t = \"a \"\"b\"\"\".",
        "COMPUTE s = 'runs\nover lines'.\nLIST.",
        "COMPUTE x = 1\n\nCOMPUTE y = 2.\n",
        "COMPUTE x = 1.\n\n\n\nCOMPUTE y = 2.",
        "  COMPUTE x = 1.\n+ COMPUTE y = 2.\n- COMPUTE z = 3.\n. COMPUTE w = 4.",
        "COMPUTE x = 1. COMPUTE y = 2.",
        "FREQUENCIES VARIABLES=a b c /STATISTICS=MEAN.",
        "T-TEST GROUPS=g(1,2) /VARIABLES=a.",
        "2SLS y WITH x /INSTRUMENTS=z.",
        "NOTACOMMAND x y z.\nCOMPUTE x = 1.",
        "FINISH.\nCOMPUTE x = 1.",
        "COMPUTE x = 1 /* inline */ + 2.\n/* block\n comment */ COMPUTE y = 1.",
        "COMPUTE x = 'unterminated.\nLIST.",
        "IF (!x = 1) y = 2.",
        "COMPUTE x = 1 ! 2.",
        "",
        "\n\n",
        "   ",
        ".",
        "*",
        "* c",
        "ADD CASE.\nEXECUTE.",
        "BEGIN GPL\nSOURCE: s = userSource(id(\"x\"))\nEND GPL.",
        "BEGIN CHART\n{}\nEND CHART.",
        "DO IF x = 1.\nCOMPUTE y = 1.\nELSE.\nCOMPUTE y = 2.\nEND IF.",
        "LOOP #i = 1 TO 3.\nCOMPUTE x = #i.\nEND LOOP.",
        "DO REPEAT v = a b c.\nCOMPUTE v = 1.\nEND REPEAT.",
        "MATRIX.\nCOMPUTE m = {1, 2; 3, 4}.\nEND MATRIX.",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    sources.push(include_str!("../../../docs/sample/make-survey.sps").to_string());
    // every source again with Windows line ends, and with a macro defined before it
    let crlf: Vec<String> = sources.iter().map(|s| s.replace('\n', "\r\n")).collect();
    let defined: Vec<String> = sources
        .iter()
        .map(|s| format!("DEFINE !k ()\nCOMPUTE k = 1.\n!ENDDEFINE.\n{s}"))
        .collect();
    sources.extend(crlf);
    sources.extend(defined);
    sources
}

#[test]
fn skipping_work_that_changes_nothing_splits_every_source_as_the_long_way_does() {
    let sources = corpus();
    assert!(sources.len() > 130);
    let split = |source: &str| format!("{:?}", split_commands(source));
    // Sets both switches of this thread and puts them back when dropped, a panic included.
    struct Long;
    impl Long {
        fn on(on: bool) -> Self {
            TOKENS_ALWAYS.set(on);
            READ_STARTS_AGAIN.set(on);
            Long
        }
    }
    impl Drop for Long {
        fn drop(&mut self) {
            TOKENS_ALWAYS.set(false);
            READ_STARTS_AGAIN.set(false);
        }
    }
    let short: Vec<String> = sources.iter().map(|s| split(s)).collect();
    let long: Vec<String> = {
        let _long = Long::on(true);
        sources.iter().map(|s| split(s)).collect()
    };
    for (i, (a, b)) in short.iter().zip(&long).enumerate() {
        assert_eq!(a, b, "source {i}: {:?}", sources[i]);
    }
}

/// The words of a line as they were read: the whole line tokenized, the first three kept.
fn words_whole(line: &str) -> Vec<String> {
    tokenize(line, false)
        .into_iter()
        .take_while(|t| t.kind == Kind::Id)
        .take(3)
        .map(|t| t.text.to_uppercase())
        .collect()
}

#[test]
fn the_first_tokens_are_the_first_tokens_of_the_whole_line() {
    // the corpus holds each source three times (plain, Windows line ends, after a macro
    // definition), which gives the same lines again: each distinct line once
    let mut lines: std::collections::BTreeSet<String> = corpus()
        .iter()
        .flat_map(|s| s.lines().map(String::from).collect::<Vec<_>>())
        .collect();
    lines.extend(
        [
            "a b c d e",
            "a 'b c' d",
            "1a b",
            "a.b c",
            "a . b",
            "a/b",
            "# $x @y",
            "é b c",
            "\"q\" a b",
            "!a b c",
            "a 'unterminated b",
        ]
        .map(String::from),
    );
    for line in &lines {
        for limit in 1..=5 {
            let first = tokenize_first(line, false, limit);
            let whole = tokenize(line, false);
            let want = &whole[..limit.min(whole.len())];
            assert_eq!(first.as_slice(), want, "{line:?} limit {limit}");
        }
        let first: Vec<String> = tokenize_first(line, false, 3)
            .into_iter()
            .take_while(|t| t.kind == Kind::Id)
            .take(3)
            .map(|t| t.text.to_uppercase())
            .collect();
        assert_eq!(first, words_whole(line), "{line:?}");
    }
}
