//! Parser tests of the data management commands.

use super::*;
use crate::test_util::{one, syntax_error as err, var};

fn range(first: &str, last: &str) -> VarItem {
    VarItem::Range(first.to_string(), last.to_string())
}

fn key(vars: Vec<VarItem>, descending: bool) -> SortKey {
    SortKey { vars, descending }
}

#[test]
fn count() {
    use RecodeInput as In;
    let source = "COUNT n = q1 TO q3 (1, 2 THRU 4) plan ('a' 'b')\n / gaps = q1 q2 (MISSING, sysmis, LO THRU -1).";
    assert_eq!(
        one(source),
        Command::Count(vec![
            Count {
                target: "n".into(),
                criteria: vec![
                    (
                        vec![range("q1", "q3")],
                        vec![
                            In::Value(Value::Number(1.0)),
                            In::Range(Bound::Number(2.0), Bound::Number(4.0))
                        ]
                    ),
                    (
                        vec![var("plan")],
                        vec![
                            In::Value(Value::String("a".into())),
                            In::Value(Value::String("b".into()))
                        ]
                    ),
                ],
            },
            Count {
                target: "gaps".into(),
                criteria: vec![(
                    vec![var("q1"), var("q2")],
                    vec![
                        In::Missing,
                        In::Sysmis,
                        In::Range(Bound::Lowest, Bound::Number(-1.0))
                    ]
                )],
            },
        ])
    );

    let error = err("COUNT n = q1 ().");
    assert_eq!(error.message, "unexpected ')'");
    assert_eq!(error.expected, ["a value", "a range", "MISSING", "SYSMIS"]);
    assert_eq!((error.span.line, error.span.column), (1, 15));
    assert_eq!(err("COUNT n = q1 (ELSE).").message, "unexpected word ELSE");
    assert_eq!(err("COUNT n q1 (1).").expected, ["'='"]);
    assert_eq!(err("COUNT n = (1).").expected, ["a variable name"]);
    assert_eq!(err("COUNT n = q1 (1) 5.").message, "unexpected number 5");
}

#[test]
fn sort_cases_accepts_an_outfile_and_default_passprotect() {
    one("SORT CASES id /OUT='ranked.sav' INDEX=YES SIZE=17 /PASS PASS=NONE.");
    assert_eq!(
        err("SORT CASES id /OUT='ranked.sav' INDEX=.").expected,
        ["NO", "YES"]
    );
    assert!(
        err("SORT CASES id /PASSPROTECT PASSWORD='mist'.")
            .message
            .contains("encrypt")
    );
}

#[test]
fn sort_cases() {
    let sort = |keys| Command::SortCases {
        keys,
        outfile: None,
        unused_index_options: vec![],
    };
    assert_eq!(
        one("SORT CASES BY region gender (D) age income (A) id."),
        sort(vec![
            key(vec![var("region"), var("gender")], true),
            key(vec![var("age"), var("income")], false),
            key(vec![var("id")], false),
        ])
    );
    assert_eq!(
        one("sort cases q1 to q5 (down) age (UP)."),
        sort(vec![
            key(vec![range("q1", "q5")], true),
            key(vec![var("age")], false),
        ])
    );
    let error = err("SORT CASES BY age (X).");
    assert_eq!(error.message, "unexpected word X");
    assert_eq!(error.expected, ["A", "D"]);
    assert_eq!(err("SORT CASES BY.").expected, ["a variable name"]);
    assert_eq!(err("SORT CASES BY age 5.").message, "unexpected number 5");
}

#[test]
fn rename_variables() {
    assert_eq!(
        one("RENAME VARIABLES (a b = b a) (v1 TO v3 = x1 TO x3)."),
        Command::RenameVariables(vec![
            (vec![var("a"), var("b")], vec![var("b"), var("a")]),
            (vec![range("v1", "v3")], vec![range("x1", "x3")]),
        ])
    );
    assert_eq!(
        one("rename var old = new old2 = new2."),
        Command::RenameVariables(vec![
            (vec![var("old")], vec![var("new")]),
            (vec![var("old2")], vec![var("new2")]),
        ])
    );
    let error = err("RENAME VARIABLES a b = c d.");
    assert_eq!(error.message, "unexpected word b");
    assert!(error.hint.unwrap().contains("(old1 old2 = new1 new2)"));
    assert_eq!(
        err("RENAME VARIABLES (a = 1x).").message,
        "invalid number 1x"
    );
    assert_eq!(err("RENAME VARIABLES (a = b.").expected, ["')'"]);
}

#[test]
fn delete_variables_and_weight() {
    assert_eq!(
        one("DELETE VARIABLES tmp q1 TO q3."),
        Command::DeleteVariables(vec![var("tmp"), range("q1", "q3")])
    );
    assert_eq!(err("DELETE VARIABLES.").expected, ["a variable name"]);
    assert_eq!(
        err("DELETE VARIABLES a /b.").expected,
        ["a variable name", "end of command"]
    );

    assert_eq!(one("WEIGHT BY w."), Command::Weight(Some("w".into())));
    assert_eq!(one("weight w."), Command::Weight(Some("w".into())));
    assert_eq!(one("WEIGHT OFF."), Command::Weight(None));
    assert_eq!(one("WEIGHT BY off."), Command::Weight(Some("off".into())));
    assert_eq!(err("WEIGHT BY.").expected, ["a variable name"]);
    assert_eq!(err("WEIGHT BY a b.").message, "unexpected word b");
}

#[test]
fn aggregate() {
    use AggregateFunction as F;
    let source = "AGGREGATE /OUTFILE=* MODE=ADDVARIABLES /BREAK=region gender (D)
  /mean_income 'Mean income' = MEAN(income) /n = N /lo hi = min(age q1)
  /m1 TO m3 = SUM(v1 TO v3).";
    let targets = |names: &[&str]| -> Vec<(VarItem, Option<String>)> {
        names.iter().map(|name| (var(name), None)).collect()
    };
    assert_eq!(
        one(source),
        Command::Aggregate(Aggregate {
            outfile: None,
            add_variables: true,
            overwrite: false,
            document: false,
            presorted: false,
            columnwise: false,
            breaks: vec![key(vec![var("region"), var("gender")], true)],
            aggregations: vec![
                Aggregation {
                    targets: vec![(var("mean_income"), Some("Mean income".into()))],
                    function: F::Mean,
                    sources: vec![var("income")],
                    values: vec![],
                    include_missing: false,
                },
                Aggregation {
                    targets: targets(&["n"]),
                    function: F::N,
                    sources: vec![],
                    values: vec![],
                    include_missing: false,
                },
                Aggregation {
                    targets: targets(&["lo", "hi"]),
                    function: F::Min,
                    sources: vec![var("age"), var("q1")],
                    values: vec![],
                    include_missing: false,
                },
                Aggregation {
                    targets: vec![(range("m1", "m3"), None)],
                    function: F::Sum,
                    sources: vec![range("v1", "v3")],
                    values: vec![],
                    include_missing: false,
                },
            ],
        })
    );
    let Command::Aggregate(to_file) =
        one("AGGREGATE OUTFILE='groups.sav' MODE=REPLACE /nu = NU(age) /missing = NMISS(age).")
    else {
        panic!("not AGGREGATE");
    };
    assert_eq!(to_file.outfile.as_deref(), Some("groups.sav"));
    assert!(!to_file.add_variables && to_file.breaks.is_empty());
    assert_eq!(to_file.aggregations[1].targets, targets(&["missing"]));
    assert_eq!(to_file.aggregations[1].function, F::Nmiss);
    let Command::Aggregate(over) =
        one("AGGREGATE OUTFILE=* MODE=ADDVARIABLES OVERWRITE=YES /DOCUMENT /BREAK=g /x = MEAN(x).")
    else {
        panic!("not AGGREGATE");
    };
    assert!(over.add_variables && over.overwrite && over.document);
    assert!(!to_file.overwrite && !to_file.document);
    assert_eq!(
        err("AGGREGATE OUTFILE=* OVERWRITE=MAYBE /x = MEAN(x).").expected,
        ["YES", "NO"]
    );
}

#[test]
fn aggregate_period_counts_user_missing_values() {
    let Command::Aggregate(a) = one(
        "AGGREGATE OUTFILE=* /BREAK=g /s = SUM.(x) /lo = PGT.(x, 30) /f = FIRST.(x) /n = N. /nm = NMISS. (x) /plain = MEAN(x).",
    ) else {
        panic!("not AGGREGATE");
    };
    let flags: Vec<bool> = a.aggregations.iter().map(|g| g.include_missing).collect();
    assert_eq!(flags, [true, true, true, true, true, false]);
    assert!(a.aggregations[3].sources.is_empty());
    assert_eq!(a.aggregations[1].values.len(), 1);
    // the period also goes with the name when a tab or nothing stands before the slash
    let Command::Aggregate(b) = one("AGGREGATE OUTFILE=* /BREAK=g /n = N.\t/m = NU./k = N(x).")
    else {
        panic!("not AGGREGATE");
    };
    let flags: Vec<bool> = b.aggregations.iter().map(|g| g.include_missing).collect();
    assert_eq!(flags, [true, true, false]);
    // a period on a word that is no function of AGGREGATE stays an error, and so does one in
    // another command
    assert!(
        err("AGGREGATE OUTFILE=* /BREAK=g /s = SUM..(x).")
            .message
            .contains("unexpected character")
    );
    // only the name of a function takes the period: a variable followed by one is an error
    assert!(
        err("AGGREGATE OUTFILE=* /BREAK=g. /n = N(x).")
            .message
            .contains("unexpected character")
    );
    assert!(
        err("AGGREGATE OUTFILE=* /BREAK=g /n = SUM(x.).")
            .message
            .contains("unexpected character")
    );
    assert!(
        err("FREQUENCIES VARIABLES=a b. /FORMAT=NOTABLE.")
            .message
            .contains("unexpected character")
    );
    assert!(
        err("DESCRIPTIVES VARIABLES=a.(x) /STATISTICS=MEAN.")
            .message
            .contains("unexpected character")
    );
}

#[test]
fn aggregate_errors() {
    let error = err("AGGREGATE /OUTFILE=* /BREAK=g /p = PCT(age, 40).");
    assert_eq!(error.message, "aggregate function PCT is not supported");
    assert_eq!((error.span.line, error.span.column), (1, 36));
    assert!(error.expected.contains(&"MEDIAN".to_string()));
    let Command::Aggregate(c) =
        one("AGGREGATE /OUTFILE=* /BREAK=g /p = PGT(age, 40) /q = CIN(name 'a' 'm').")
    else {
        panic!()
    };
    assert_eq!(c.aggregations[0].values, [Value::Number(40.0)]);
    assert_eq!(
        c.aggregations[1].values,
        [Value::String("a".into()), Value::String("m".into())]
    );
    assert!(
        err("AGGREGATE /OUTFILE=* /p = FIN(age, 40).")
            .expected
            .contains(&"a value".to_string())
    );

    let Command::Aggregate(c) =
        one("AGGREGATE /OUTFILE=* /MISSING=COLUMNWISE /PRESORTED /BREAK=g /m = MEAN(a).")
    else {
        panic!()
    };
    assert!(c.columnwise && c.presorted);
    assert_eq!(
        err("AGGREGATE /OUTFILE=* MODE=FAST /m = N.").expected,
        ["ADDVARIABLES", "REPLACE"]
    );
    assert_eq!(err("AGGREGATE /OUTFILE=* /m = MEAN.").expected, ["'('"]);
    assert_eq!(
        err("AGGREGATE /OUTFILE=* /BREAK=g.").expected,
        ["/target = FUNCTION(variable)"]
    );
    assert_eq!(
        err("AGGREGATE /OUTFILE=* /m MEAN(a).").message,
        "unexpected '('"
    );
    assert_eq!(
        err("AGGREGATE /OUTFILE=* /m = MEAN(a) n = N.").expected,
        ["'/'", "end of command"]
    );
}

#[test]
fn mrsets_subcommands_in_order() {
    let source = "MRSETS /MDGROUP NAME=$ch LABEL='Channels' CATEGORYLABELS=VARLABELS\n\
                  VARIABLES=q5_1 TO q5_5 VALUE=1 LABEL='Last wins'\n\
                  /MCGROUP NAME=$prov VARIABLES=m1 m2, m3\n\
                  /MDGROUP VALUE='yes' VARIABLES=s1 s2 NAME=$s\n\
                  /DELETE NAME=[$a, $b] /DISPLAY NAME=ALL /DELETE NAME=ALL /DISPLAY NAME=[$ch].";
    let group = |name: &str, label: Option<&str>, variables, value| {
        Mrsets::Define(MrsetsGroup {
            name: name.into(),
            label: label.map(str::to_string),
            variables,
            value,
            counted_value_labels: false,
            label_from_variables: false,
        })
    };
    assert_eq!(
        one(source),
        Command::Mrsets(vec![
            group(
                "$ch",
                Some("Last wins"),
                vec![range("q5_1", "q5_5")],
                Some(Value::Number(1.0))
            ),
            group("$prov", None, vec![var("m1"), var("m2"), var("m3")], None),
            group(
                "$s",
                None,
                vec![var("s1"), var("s2")],
                Some(Value::String("yes".into()))
            ),
            Mrsets::Delete(Some(vec!["$a".into(), "$b".into()])),
            Mrsets::Display(None),
            Mrsets::Delete(None),
            Mrsets::Display(Some(vec!["$ch".into()])),
        ])
    );
    // the first slash may be left out
    assert!(matches!(
        one("MRSETS DISPLAY NAME=ALL."),
        Command::Mrsets(list) if list == [Mrsets::Display(None)]
    ));
}

#[test]
fn mrsets_label_settings() {
    let source = "MRSETS /MDGROUP NAME=$ch CATEGORYLABELS=COUNTEDVALUES LABELSOURCE=VARLABEL\n\
                  VARIABLES=a b VALUE=1\n\
                  /MDGROUP NAME=$d CATEGORYLABELS=COUNTEDVALUES CATEGORYLABELS=VARLABELS VARIABLES=a b VALUE=1.";
    let Command::Mrsets(list) = one(source) else {
        panic!("not MRSETS");
    };
    let flags: Vec<(bool, bool)> = list
        .iter()
        .map(|m| match m {
            Mrsets::Define(g) => (g.counted_value_labels, g.label_from_variables),
            _ => panic!("not a definition"),
        })
        .collect();
    // the last CATEGORYLABELS wins
    assert_eq!(flags, [(true, true), (false, false)]);
}

#[test]
fn mrsets_mistakes() {
    for (source, message) in [
        (
            "MRSETS /MDGROUP NAME=ch VARIABLES=a b VALUE=1.",
            "set name ch does not start with $",
        ),
        (
            "MRSETS /MDGROUP NAME=$ch VARIABLES=a b.",
            "/MDGROUP needs VALUE=",
        ),
        (
            "MRSETS /MCGROUP NAME=$ch.",
            "/MCGROUP needs VARIABLES=varlist",
        ),
        (
            "MRSETS /MCGROUP VARIABLES=a b.",
            "/MCGROUP needs NAME=$name",
        ),
        (
            "MRSETS /MCGROUP NAME=$ch VARIABLES=a b VALUE=1.",
            "unexpected word VALUE",
        ),
        ("MRSETS /DISPLAY NAME=$ch.", "unexpected word $ch"),
        (
            "MRSETS /DELETE NAME=[x].",
            "set name x does not start with $",
        ),
        ("MRSETS.", "unexpected end of command"),
        (
            "MRSETS /MDGROUP NAME=$ch LABELSOURCE=VARLABEL VARIABLES=a b VALUE=1.",
            "LABELSOURCE=VARLABEL needs CATEGORYLABELS=COUNTEDVALUES",
        ),
        (
            "MRSETS /MDGROUP NAME=$ch LABEL='x' LABELSOURCE=VARLABEL CATEGORYLABELS=COUNTEDVALUES VARIABLES=a b VALUE=1.",
            "LABEL and LABELSOURCE exclude each other",
        ),
        (
            "MRSETS /MCGROUP NAME=$ch CATEGORYLABELS=COUNTEDVALUES VARIABLES=a b.",
            "unexpected word CATEGORYLABELS",
        ),
    ] {
        let e = err(source);
        assert!(e.message.starts_with(message), "{source}: {}", e.message);
    }
    assert!(help(Some("MRSETS")).unwrap().contains("MCGROUP"));
}

#[test]
fn aggregate_without_outfile_adds_variables_to_the_active_dataset() {
    for source in [
        "AGGREGATE /BREAK=region /m = MEAN(age).",
        "AGGREGATE BREAK=region /m = MEAN(age).",
    ] {
        let Command::Aggregate(a) = one(source) else {
            panic!("not AGGREGATE");
        };
        assert_eq!(
            (a.outfile, a.add_variables, a.breaks.len()),
            (None, true, 1),
            "{source}"
        );
    }
}

#[test]
fn export_import_and_get_translate() {
    let rename = FileOption::Rename(vec![(
        vec![range("v1", "v3")],
        vec![var("id"), var("sex"), var("age")],
    )]);
    assert_eq!(
        one(
            "EXPORT OUTFILE='new.por' /RENAME=(v1 TO v3=id, sex, age) /MAP /TYPE=TAPE\n /UNSELECTED=DELETE /DIGITS=4."
        ),
        Command::Export(Export {
            outfile: "new.por".into(),
            options: vec![rename.clone(), FileOption::Map],
            digits: Some(4),
            delete_unselected: true,
        })
    );
    assert_eq!(
        one(
            "IMPORT TYPE=COMM /FILE='new.por' /DROP=dept TO division /MAP /RENAME name=lname /MAP."
        ),
        Command::Import(Import {
            file: "new.por".into(),
            options: vec![
                FileOption::Drop(vec![range("dept", "division")]),
                FileOption::Map,
                FileOption::Rename(vec![(vec![var("name")], vec![var("lname")])]),
                FileOption::Map,
            ],
        })
    );
    assert_eq!(
        one("GET TRANSLATE FILE='project.tab' /FIELDNAMES /RANGE=D3..J279 /KEEP=a b."),
        Command::GetTranslate(GetTranslate {
            file: "project.tab".into(),
            source: TranslateSource::Tab,
            field_names: true,
            range: Some((2, 3, 278, 9)),
            options: vec![FileOption::Keep(vec![var("a"), var("b")])],
        })
    );
    let Command::GetTranslate(xls) = one("GET TRANSLATE FILE='old' /TYPE=XLS /RANGE='A1:K14'.")
    else {
        panic!()
    };
    assert_eq!(
        (xls.source, xls.range),
        (TranslateSource::Xls, Some((0, 0, 13, 10)))
    );
    let Command::GetTranslate(dbf) = one("get tra file='ADDRESS.DBF' /drop=phoneno, entry /map.")
    else {
        panic!()
    };
    assert_eq!(dbf.source, TranslateSource::Dbf);

    assert_eq!(
        one("GET STATA FILE='panel.dta' /ENCODING='windows-1257'."),
        Command::GetStata(GetStata {
            file: "panel.dta".into(),
            encoding: Some("windows-1257".into()),
        })
    );
    assert_eq!(
        err("GET STATA /ENCODING='x'.").message,
        "GET STATA needs FILE='name'"
    );
    let Command::SaveTranslate(dta) =
        one("SAVE TRANSLATE OUTFILE='out.dta' /VERSION=12 /EDITION=SE /MAP.")
    else {
        panic!()
    };
    assert_eq!(
        (dta.kind, dta.stata_version, dta.stata_se, dta.options),
        (TranslateType::Stata, 12, true, vec![FileOption::Map])
    );
    let Command::SaveTranslate(dta) = one("SAVE TRANSLATE OUTFILE='out' /TYPE=STATA.") else {
        panic!()
    };
    assert_eq!((dta.stata_version, dta.stata_se), (14, false));
    let Command::SaveTranslate(dta) = one("SAVE TRANSLATE OUTFILE='old.dta' /VERSION=5.") else {
        panic!()
    };
    assert_eq!(dta.stata_version, 5);
    for (syntax, kind) in [
        (
            "SAVE TRANSLATE OUTFILE='a.dbf' /TYPE=DB3.",
            TranslateType::Dbase3,
        ),
        (
            "SAVE TRANSLATE OUTFILE='a.dbf' /TYPE=db4.",
            TranslateType::Dbase4,
        ),
    ] {
        let Command::SaveTranslate(dbf) = one(syntax) else {
            panic!()
        };
        assert_eq!(dbf.kind, kind);
    }

    assert_eq!(err("EXPORT /MAP.").message, "EXPORT needs OUTFILE='name'");
    assert_eq!(
        err("EXPORT OUTFILE='a.por' /DIGITS=0.").expected,
        ["a number of digits from 1 to 16"]
    );
    assert_eq!(
        err("IMPORT FILE='a.por' /COMPRESSED.").message,
        "unknown subcommand COMPRESSED of IMPORT"
    );
    let refused = err("GET TRANSLATE FILE='project.wk1'.").message;
    assert!(
        refused.starts_with(
            "GET TRANSLATE /TYPE=WK1 is not supported; Statscraft reads TYPE=TAB, DBF and XLS"
        ),
        "{refused}"
    );
    assert_eq!(
        err("GET TRANSLATE FILE='x.oct' /TYPE=SLK.")
            .message
            .split(';')
            .next(),
        Some("GET TRANSLATE /TYPE=SLK is not supported")
    );
    assert_eq!(
        err("GET TRANSLATE FILE='data.csv'.").message,
        "GET TRANSLATE needs /TYPE=TAB, DBF or XLS for a file with this extension"
    );
    assert!(
        err("GET TRANSLATE FILE='a.xls' /RANGE=sales.")
            .message
            .contains("range names are not supported")
    );
}

#[test]
fn autorecode_templates_are_saved_and_applied() {
    let Command::Autorecode(a) = one(
        "AUTORECODE VARIABLES=v /INTO w /APPLY TEMPLATE='t.sat' /SAVE TEMPLATE='u.sat' /PRINT.",
    ) else {
        panic!("not an AUTORECODE")
    };
    assert_eq!(a.apply.as_deref(), Some("t.sat"));
    assert_eq!(a.save.as_deref(), Some("u.sat"));
    assert!(a.print);
    let Command::Autorecode(a) = one("AUTORECODE VARIABLES=v /INTO w.") else {
        panic!("not an AUTORECODE")
    };
    assert_eq!((a.apply, a.save), (None, None));
}

#[test]
fn get_data_from_an_openstatspec_database() {
    let Command::GetData(get) = one(
        "GET DATA /TYPE=OPENSTATSPEC /DATABASE=SQLITE 'panel/waves.db' /DATASET=wave_2 \
         /ALLOWLOSS=YES.",
    ) else {
        panic!("not GET DATA");
    };
    let source = get.database.expect("a database source");
    assert_eq!(source.kind, DatabaseKind::Sqlite);
    assert_eq!(source.location, "panel/waves.db");
    assert_eq!(source.dataset, "wave_2");
    assert!(source.allow_loss);
    let Command::GetData(get) = one("GET DATA /TYPE=OPENSTATSPEC /DATASET='wave_2' \
         /DATABASE=DOLT 'mysql://analyst@db.example:3306/panel'.")
    else {
        panic!("not GET DATA");
    };
    let source = get.database.unwrap();
    assert_eq!(source.kind, DatabaseKind::Dolt);
    assert!(!source.allow_loss);

    for url in [
        "postgres://analyst:hunter2@db.example/panel",
        "postgres://db.example/panel?user=analyst&password=hunter2",
    ] {
        let e = err(&format!(
            "GET DATA /TYPE=OPENSTATSPEC /DATABASE=POSTGRES '{url}' /DATASET=wave_2."
        ));
        assert!(
            e.message.contains("STATSCRAFT_DB_PASSWORD"),
            "{}",
            e.message
        );
    }
    let e = err("GET DATA /TYPE=OPENSTATSPEC /DATABASE=SQLITE 'a.db' /DATASET=w /FILE='x.csv'.");
    assert!(e.message.contains("FILE does not apply"), "{}", e.message);
    let e = err("GET DATA /TYPE=TXT /FILE='x.csv' /DATASET=w /VARIABLES=a F1.");
    assert!(
        e.message.contains("DATASET does not apply"),
        "{}",
        e.message
    );
    let e = err("GET DATA /TYPE=OPENSTATSPEC /DATABASE=SQLITE 'a.db'.");
    assert!(e.message.contains("/DATASET"), "{}", e.message);
}
