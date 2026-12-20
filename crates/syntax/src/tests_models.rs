//! Parser tests of REGRESSION and RELIABILITY.

use super::*;
use crate::test_util::{one, syntax_error as err, var};

fn regression(source: &str) -> Regression {
    match one(source) {
        Command::Regression(r) => *r,
        other => panic!("{other:?}"),
    }
}

fn reliability(source: &str) -> Reliability {
    match one(source) {
        Command::Reliability(r) => *r,
        other => panic!("{other:?}"),
    }
}

#[test]
fn regression_outfile_covb_or_corb() {
    let r = regression("REGRESSION /DEPENDENT=y /METHOD=ENTER a /OUTFILE COVB('c.sav').");
    assert_eq!(
        r.outfile,
        Some(RegressionOutfile {
            correlations: false,
            target: "c.sav".into()
        })
    );
    let r = regression("REGRESSION /DEPENDENT=y /METHOD=ENTER a /OUTFILE=CORB(corr).");
    assert_eq!(
        r.outfile,
        Some(RegressionOutfile {
            correlations: true,
            target: "corr".into()
        })
    );
    assert_eq!(r.model_file, None);
}

#[test]
fn regression_outfile_model_or_parameter_next_to_covb_or_corb_and_the_last_one_applies() {
    let r = regression(
        "REGRESSION /DEPENDENT=y /METHOD=ENTER a /OUTFILE=COVB('c.sav') MODEL('m.json').",
    );
    assert!(
        err("REGRESSION /DEPENDENT=y /OUT MOD('early') /METHOD=ENTER a.")
            .message
            .contains("last METHOD")
    );
    assert_eq!(r.outfile.map(|o| o.target).as_deref(), Some("c.sav"));
    assert_eq!(r.model_file, Some(("m.json".into(), true)));
    let r = regression("REGRESSION /DEPENDENT=y /METHOD=ENTER a /OUTFILE PARAMETER('p.json').");
    assert_eq!(r.outfile, None);
    assert_eq!(r.model_file, Some(("p.json".into(), false)));
    // only the last OUTFILE is used, so an earlier one leaves nothing behind
    let r = regression(
        "REGRESSION /DEPENDENT=y /METHOD=ENTER a /OUTFILE=CORB(corr) /OUTFILE=PARA('p.json').",
    );
    assert_eq!(r.outfile, None);
    assert_eq!(r.model_file, Some(("p.json".into(), false)));
    for (source, says) in [
        ("/OUTFILE=MODEL('a') PARAMETER('b').", "MODEL or PARAMETER"),
        ("/OUTFILE=COVB('a') CORB('b').", "COVB or CORB"),
        ("/OUTFILE=MODEL('a') MODEL('b').", "MODEL or PARAMETER"),
    ] {
        let source = format!("REGRESSION /DEPENDENT=y /METHOD=ENTER a {source}");
        assert!(err(&source).message.contains(says), "{source}");
    }
    assert!(
        err("REGRESSION /DEPENDENT=y /METHOD=ENTER a /OUTFILE=.")
            .expected
            .iter()
            .any(|e| e == "MODEL")
    );
}

#[test]
fn regression_defaults_and_the_pasted_dialog_syntax() {
    let r = regression("REGRESSION /DEPENDENT=y /METHOD=ENTER a b.");
    assert_eq!(r.variables, None);
    assert_eq!(r.statistics, RegressionStatistics::DEFAULTS);
    assert_eq!(r.criteria, RegressionCriteria::default());
    assert_eq!(r.missing, RegressionMissing::Listwise);
    assert_eq!(
        r.methods,
        [RegressionMethod {
            kind: MethodKind::Enter,
            subsets: Vec::new(),
            variables: vec![var("a"), var("b")]
        }]
    );
    let r = regression(
        "REGRESSION\n  /DESCRIPTIVES MEAN STDDEV CORR SIG N\n  /MISSING LISTWISE\n  \
         /STATISTICS COEFF OUTS CI(99) R ANOVA COLLIN TOL CHANGE ZPP\n  /CRITERIA=PIN(.05) POUT(.10)\n  \
         /NOORIGIN\n  /DEPENDENT y\n  /METHOD=ENTER a b\n  /SCATTERPLOT=(*ZRESID ,*ZPRED)\n  \
         /RESIDUALS DURBIN HISTOGRAM(ZRESID) NORMPROB(ZRESID)\n  /CASEWISE PLOT(ZRESID) OUTLIERS(3)\n  \
         /SAVE PRED ZPRED COOK LEVER.",
    );
    let s = r.statistics;
    assert!(s.coeff && s.outs && s.r && s.anova && s.collin && s.tol && s.change && s.zpp);
    assert_eq!(s.ci, Some(99.0));
    assert!(!s.bcov && !s.f);
    let d = r.descriptives.unwrap();
    assert!(d.mean && d.stddev && d.corr && d.sig && d.n && !d.cov);
    assert!(r.residuals.as_ref().unwrap().durbin);
    assert_eq!(r.casewise.as_ref().unwrap().limit, 3.0);
    assert_eq!(
        r.save,
        [
            (TempVar::Pred, None),
            (TempVar::Zpred, None),
            (TempVar::Cook, None),
            (TempVar::Lever, None)
        ]
    );
    assert_eq!(
        r.scatterplots,
        [(
            PlotVariable::Temp(TempVar::Zresid),
            PlotVariable::Temp(TempVar::Zpred)
        )]
    );
    assert_eq!(
        (r.histograms, r.normprobs),
        (vec![TempVar::Zresid], vec![TempVar::Zresid])
    );
    let r = regression(
        "REGRESSION /DEP=y /METHOD=ENTER a b /SCAT (y, *SRE) (*PRE a) /PARTIAL /RESID HIST(PRED SDR) \
         /TEMPLATE='x.sgt'.",
    );
    assert_eq!(
        r.scatterplots,
        [
            (
                PlotVariable::Variable("y".into()),
                PlotVariable::Temp(TempVar::Sresid)
            ),
            (
                PlotVariable::Temp(TempVar::Pred),
                PlotVariable::Variable("a".into())
            )
        ]
    );
    assert_eq!(r.partial, Some(Vec::new()));
    assert_eq!(r.histograms, [TempVar::Pred, TempVar::Sdresid]);
    assert!(r.normprobs.is_empty() && r.template);
    let r = regression("REGRESSION /DEP=y /METHOD=ENTER a b /PARTIALPLOT b.");
    assert_eq!(r.partial, Some(vec![var("b")]));
    assert!(
        one_err("REGRESSION /DEP=y /METHOD=ENTER a /SCATTERPLOT (*COOK, *DFBETA).")
            .contains("cannot be used in SCATTERPLOT")
    );
    assert!(
        one_err("REGRESSION /DEP=y /METHOD=ENTER a /RESIDUALS NORMPROB(MAHAL).")
            .contains("cannot be used in NORMPROB")
    );
}

fn one_err(source: &str) -> String {
    crate::parse(source)
        .1
        .first()
        .map(|e| e.message.clone())
        .unwrap_or_default()
}

#[test]
fn regression_abbreviations_and_methods_without_the_method_keyword() {
    let r = regression(
        "REGR VAR=y a b c /STAT=DEF BCOV /CRIT=FIN(4) FOUT TOL(.01) MAXSTEPS(5) CIN(90) \
         /ORIG /DEP=y /ENT a /STEP b c /BACK /MISS=PAIR INCL /REGWGT=w.",
    );
    assert_eq!(
        r.variables,
        Some(vec![var("y"), var("a"), var("b"), var("c")])
    );
    assert!(r.statistics.bcov && r.statistics.r);
    assert_eq!(r.criteria.entry, Criterion::F(4.0));
    assert_eq!(r.criteria.removal, Criterion::F(2.71));
    assert_eq!(r.criteria.tolerance, 0.01);
    assert_eq!(r.criteria.max_steps, Some(5));
    assert_eq!(r.criteria.cin, 90.0);
    assert!(r.origin && r.include);
    assert_eq!(r.missing, RegressionMissing::Pairwise);
    assert_eq!(r.regwgt.as_deref(), Some("w"));
    let kinds: Vec<MethodKind> = r.methods.iter().map(|m| m.kind).collect();
    assert_eq!(
        kinds,
        [
            MethodKind::Enter,
            MethodKind::Stepwise,
            MethodKind::Backward
        ]
    );
    assert!(r.methods[2].variables.is_empty());
    // several methods in one METHOD subcommand
    let r = regression("REGRESSION /DEPENDENT=y /METHOD=ENTER a FORWARD b c.");
    assert_eq!(r.methods.len(), 2);
    assert_eq!(r.methods[1].variables, [var("b"), var("c")]);
}

#[test]
fn regression_statistics_all_and_save_names() {
    let r = regression(
        "REGRESSION /STATISTICS=ALL /DEPENDENT=y /METHOD=ENTER a \
         /SAVE=PRED(p) DFBETA(d) FITS /CASEWISE=ALL SRE MAH COOK SDR /RESID=DEFAULT ID(id).",
    );
    let s = r.statistics;
    assert!(s.selection && s.xtx && s.ses && !s.label && s.bcov && !s.f);
    assert_eq!(s.ci, Some(95.0));
    assert_eq!(r.save[0], (TempVar::Pred, Some("p".to_string())));
    assert_eq!(r.save[1], (TempVar::Dfbeta, Some("d".to_string())));
    assert!(r.save.contains(&(TempVar::Covratio, None)));
    let c = r.casewise.unwrap();
    assert!(c.all && !c.dependent);
    assert_eq!(
        c.listed,
        [
            TempVar::Sresid,
            TempVar::Mahal,
            TempVar::Cook,
            TempVar::Sdresid
        ]
    );
    let residuals = r.residuals.unwrap();
    assert_eq!(residuals.outliers, [TempVar::Zresid]);
    assert_eq!(residuals.id.as_deref(), Some("id"));
}

#[test]
fn regression_casewise_defaults_test_without_method_and_label() {
    // DEFAULTS keeps the dependent, PRED and RESID, and the named variables join them
    let r = regression(
        "REGRESSION /DEPENDENT=y /METHOD=ENTER a /CASEWISE=DEFAULTS ALL SRE, MAH COOK SDR.",
    );
    let c = r.casewise.unwrap();
    assert!(c.all && c.dependent);
    assert_eq!(
        c.listed,
        [
            TempVar::Pred,
            TempVar::Resid,
            TempVar::Sresid,
            TempVar::Mahal,
            TempVar::Cook,
            TempVar::Sdresid
        ]
    );
    // TEST is a method like the others, so the word METHOD may be left out before it
    let r = regression("REGRESSION /DEPENDENT=y /ENTER c /TEST(a b)(b).");
    assert_eq!(r.methods.len(), 2);
    assert_eq!(r.methods[1].kind, MethodKind::Test);
    assert_eq!(
        r.methods[1].subsets,
        [vec![var("a"), var("b")], vec![var("b")]]
    );
    // LABEL is noted only when it is named, not through ALL
    let r = regression("REGRESSION /STATISTICS=DEFAULTS LABEL /DEPENDENT=y /METHOD=ENTER a.");
    assert!(r.statistics.label && r.statistics.coeff);
}

#[test]
fn regression_errors() {
    let r =
        regression("REGRESSION /DEPENDENT=y /METHOD=ENTER c /METHOD=TEST(a b)(b) /METHOD=ENTER d.");
    let test = &r.methods[1];
    assert_eq!(test.kind, MethodKind::Test);
    assert_eq!(test.variables, [var("a"), var("b"), var("b")]);
    assert_eq!(test.subsets, [vec![var("a"), var("b")], vec![var("b")]]);
    assert_eq!(r.methods.len(), 3);
    assert!(
        err("REGRESSION /DEPENDENT=y /METHOD=TEST a b.")
            .expected
            .contains(&"(varlist)".to_string())
    );
    assert!(
        err("REGRESSION /DEPENDENT=y /METHOD=TEST().")
            .expected
            .contains(&"a variable name".to_string())
    );
    assert!(
        err("REGRESSION /METHOD=ENTER a.")
            .expected
            .contains(&"/DEPENDENT=varlist".to_string())
    );
    assert!(
        err("REGRESSION /DEPENDENT=y.")
            .expected
            .contains(&"/METHOD=ENTER varlist".to_string())
    );
    assert_eq!(
        err("REGRESSION /DEPENDENT=y /DEPENDENT=z /METHOD=ENTER a.").message,
        "DEPENDENT can be given only once"
    );
    assert_eq!(
        err("REGRESSION /DEPENDENT=y /METHOD=ENTER a /SAVE=MCIN(m).").message,
        "MCIN and ICIN save two variables each and take no name"
    );
    assert_eq!(
        err("REGRESSION /DEPENDENT=y /METHOD=ENTER a /CASEWISE=PLOT(COOK).").message,
        "COOK cannot be used in CASEWISE PLOT"
    );
    assert!(
        err("REGRESSION /DEPENDENT=y /METHOD=REMOVE.")
            .hint
            .is_some()
    );
    assert_eq!(
        err("REGRESSION /CRITERIA=PIN(2) /DEPENDENT=y /METHOD=ENTER a.").message,
        "a probability must lie above 0 and at most 1, got 2"
    );
}

#[test]
fn reliability_defaults_and_keywords() {
    let r = reliability("RELIABILITY /VARIABLES=a b c.");
    assert_eq!(r.variables, [var("a"), var("b"), var("c")]);
    assert_eq!(r.model, ReliabilityModel::Alpha);
    assert_eq!(r.scale, None);
    assert_eq!(r.anova, None);
    assert_eq!(r.summary, ReliabilitySummary::default());
    let r = reliability(
        "RELIABILITY\n  /VARIABLES=a b c d\n  /SCALE('ALL VARIABLES') ALL\n  /MODEL=SPLIT(2)\n  \
         /STATISTICS=DESCRIPTIVE SCALE CORR COV ANOVA FRIEDMAN TUKEY HOTELLING\n  \
         /SUMMARY=TOTAL MEANS VARIANCE COV CORR\n  /ICC=MODEL(RANDOM) TYPE(ABSOLUTE) CIN=90 TESTVAL=0.5\n  \
         /METHOD=COVARIANCE /MISSING=INCLUDE.",
    );
    assert_eq!(
        r.scale,
        Some(("ALL VARIABLES".to_string(), vec![VarItem::All]))
    );
    assert_eq!(r.model, ReliabilityModel::Split(Some(2)));
    assert!(r.descriptive && r.scale_statistics && r.correlations && r.covariances);
    assert!(r.tukey && r.hotelling && r.covariance_method && r.include);
    assert_eq!(r.anova, Some(AnovaTest::Friedman));
    assert_eq!(
        r.summary,
        ReliabilitySummary {
            means: true,
            variances: true,
            covariances: true,
            correlations: true,
            total: true
        }
    );
    assert_eq!(
        r.icc,
        Some(Icc {
            model: IccModel::Random,
            absolute: true,
            level: 90.0,
            test_value: 0.5
        })
    );
    // FRIEDMAN without ANOVA counts for nothing; statistics add up over subcommands
    let r = reliability("RELI VAR=a b /STAT=COCHRAN /STAT=DESC /SUMM=ALL /ICC.");
    assert_eq!(r.anova, None);
    assert!(r.descriptive && r.summary.total && r.summary.correlations);
    assert_eq!(r.icc.unwrap().model, IccModel::Mixed);
    let r = reliability("RELIABILITY /VARIABLES=a b /STATISTICS=ALL /MODEL=STRICTPARALLEL.");
    assert_eq!(r.anova, Some(AnovaTest::F));
    assert!(r.tukey && r.hotelling);
    assert_eq!(r.model, ReliabilityModel::StrictParallel);
}

#[test]
fn reliability_errors() {
    assert!(
        err("RELIABILITY /VARIABLES=a b /MODEL=KAPPA.")
            .expected
            .contains(&"OMEGA".to_string())
    );
    assert_eq!(
        err("RELIABILITY /VARIABLES=a b /SCALE(x) a /SCALE(y) b.").message,
        "SCALE can be given only once"
    );
    assert_eq!(
        err("RELIABILITY /VARIABLES=a b /ICC=CIN=100.").message,
        "CIN must lie between 0 and 100, got 100"
    );
    assert_eq!(
        err("RELIABILITY /VARIABLES=a b /MODEL=SPLIT(1.5).").message,
        "SPLIT takes a positive whole number of items, got 1.5"
    );
}

#[test]
fn regression_select_reads_a_condition_and_residuals_separate_or_pooled() {
    use crate::{SelectRelation, SelectValue};
    let r = regression("REGRESSION SELECT sex EQ 'M' /VARIABLES=a b /DEPENDENT=b /METHOD=ENTER a.");
    let select = r.select.expect("a selection");
    assert_eq!(select.variable, "sex");
    assert_eq!(select.relation, SelectRelation::Eq);
    assert_eq!(select.value, SelectValue::Text("M".into()));
    let r = regression("REGRESSION /DEPENDENT=y /METHOD=ENTER a /SELECT=g GE -1.5.");
    assert_eq!(
        r.select.map(|s| (s.relation, s.value)),
        Some((SelectRelation::Ge, SelectValue::Number(-1.5)))
    );
    assert!(
        regression("REGRESSION /DEPENDENT=y /METHOD=ENTER a.")
            .select
            .is_none()
    );
    let pooled = |text: &str| regression(text).residuals.expect("residuals").pooled;
    assert!(!pooled(
        "REGRESSION /DEPENDENT=y /METHOD=ENTER a /RESIDUALS=DURBIN."
    ));
    assert!(pooled(
        "REGRESSION /DEPENDENT=y /METHOD=ENTER a /RESIDUALS=DURBIN POOLED."
    ));
    assert!(pooled(
        "REGRESSION /DEPENDENT=y /METHOD=ENTER a /RESIDUALS=DURBIN SIZE(POOLED)."
    ));
    assert!(!pooled(
        "REGRESSION /DEPENDENT=y /METHOD=ENTER a /RESIDUALS=POOLED SEPARATE."
    ));
    assert!(
        err("REGRESSION /DEPENDENT=y /METHOD=ENTER a /SELECT=g IS 1.")
            .expected
            .contains(&"EQ".to_string())
    );
}

#[test]
fn regression_matrix_reads_in_and_out_with_or_without_the_equals_sign() {
    let r = regression(
        "REGRESSION MATRIX IN('a.sav') OUT(*) /VARIABLES=y x /DEPENDENT=y /METHOD=ENTER x.",
    );
    assert_eq!(r.matrix.input, Some(Some("a.sav".to_string())));
    assert_eq!(r.matrix.output, Some(None));
    let r = regression("REGRESSION /MATRIX=OUT(d) /VARIABLES=y x /DEPENDENT=y /METHOD=ENTER x.");
    assert_eq!(r.matrix.output, Some(Some("d".to_string())));
}

#[test]
fn regression_matrix_must_come_first() {
    let e = err("REGRESSION /VARIABLES=y x /MATRIX=IN(*) /DEPENDENT=y /METHOD=ENTER x.");
    assert!(e.message.contains("first subcommand"), "{e:?}");
    let e = err("REGRESSION MATRIX IN(*) IN(*) /DEPENDENT=y /METHOD=ENTER x.");
    assert!(e.message.contains("only once"), "{e:?}");
}

#[test]
fn reliability_matrix_takes_in_out_and_noprint() {
    let r = match one("RELIABILITY /VARIABLES=a b c /MATRIX=IN('m.sav') OUT(*) NOPRINT.") {
        Command::Reliability(r) => r,
        other => panic!("{other:?}"),
    };
    assert_eq!(r.matrix.input, Some(Some("m.sav".to_string())));
    assert_eq!(r.matrix.output, Some(None));
    assert!(r.matrix.noprint);
    let e = err("RELIABILITY /VARIABLES=a b c /MATRIX=NONE.");
    assert!(e.expected.contains(&"NOPRINT".to_string()), "{e:?}");
}
