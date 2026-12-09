//! Parser tests of GENLIN.

use super::*;
use crate::test_util::{err, syntax_error};

fn genlin(source: &str) -> Genlin {
    let (mut parsed, errors) = parse(source);
    assert!(errors.is_empty(), "{source}: {errors:?}");
    assert_eq!(parsed.len(), 1, "{source}");
    match parsed.remove(0).command {
        Command::Genlin(g) => *g,
        other => panic!("{other:?}"),
    }
}

#[test]
fn genlin_alone_fits_a_normal_intercept_model_with_the_default_output() {
    let g = genlin("GENLIN weight.");
    assert_eq!(
        g.response,
        GenlinResponse::Dependent {
            name: "weight".into(),
            reference: GenlinReference::Last,
            order: GenlinOrder::Ascending
        }
    );
    assert!(g.effects.is_empty() && g.intercept);
    assert_eq!(g.distribution, GenlinDistribution::Normal);
    assert_eq!(g.link, GenlinLink::Identity);
    assert_eq!(g.criteria, GenlinCriteria::default());
    assert_eq!(g.criteria.method, GenlinMethod::Fisher(1));
    assert_eq!(g.print, GenlinPrint::default());
    assert!(g.print.solution && !g.print.exponentiated && !g.print.covb);
}

#[test]
fn genlin_response_options_factors_and_covariates() {
    let g = genlin(
        "GENLIN passed (REFERENCE=FIRST) BY school class (ORDER=DESCENDING) WITH hours
  /MODEL school class hours school*hours DISTRIBUTION=BINOMIAL LINK=PROBIT INTERCEPT=NO.",
    );
    assert!(matches!(
        g.response,
        GenlinResponse::Dependent {
            reference: GenlinReference::First,
            ..
        }
    ));
    assert_eq!(g.factors, ["school", "class"]);
    assert_eq!(g.factor_order, GenlinOrder::Descending);
    assert_eq!(g.covariates, ["hours"]);
    assert_eq!(g.effects.len(), 4);
    assert_eq!(g.effects[3].label, "school*hours");
    assert!(!g.intercept);
    assert_eq!(g.link, GenlinLink::Probit);
    let g = genlin("GENLIN level (ORDER=DATA) (REFERENCE='low') /MODEL DISTRIBUTION=MULTINOMIAL.");
    assert!(matches!(
        g.response,
        GenlinResponse::Dependent {
            order: GenlinOrder::Data,
            reference: GenlinReference::Value(Value::String(_)),
            ..
        }
    ));
    assert_eq!(g.link, GenlinLink::CumLogit);
}

#[test]
fn genlin_events_over_trials_default_to_the_binomial_logit() {
    let g = genlin("GENLIN hits OF tries BY coach.");
    assert_eq!(
        g.response,
        GenlinResponse::Events {
            events: "hits".into(),
            trials: GenlinTrials::Variable("tries".into())
        }
    );
    assert_eq!(g.distribution, GenlinDistribution::Binomial);
    assert_eq!(g.link, GenlinLink::Logit);
    let g = genlin("GENLIN hits OF 10 /MODEL LINK=CLOGLOG.");
    assert!(matches!(
        g.response,
        GenlinResponse::Events {
            trials: GenlinTrials::Number(n),
            ..
        } if n == 10.0
    ));
    assert!(err("GENLIN hits OF 2.5.").contains("whole number"));
    assert!(err("GENLIN hits OF tries /MODEL DISTRIBUTION=POISSON.").contains("BINOMIAL"));
}

#[test]
fn genlin_default_links_and_allowed_pairs() {
    for (distribution, link) in [
        ("GAMMA", GenlinLink::Power(-1.0)),
        ("IGAUSS", GenlinLink::Power(-2.0)),
        ("POISSON", GenlinLink::Log),
        ("NEGBIN", GenlinLink::Log),
        ("MULTINOMIAL", GenlinLink::CumLogit),
    ] {
        let g = genlin(&format!("GENLIN y /MODEL DISTRIBUTION={distribution}."));
        assert_eq!(g.link, link, "{distribution}");
    }
    let g = genlin("GENLIN y /MODEL DISTRIBUTION=NEGBIN(MLE) LINK=NEGBIN.");
    assert_eq!(g.distribution, GenlinDistribution::NegativeBinomial(None));
    let g = genlin("GENLIN y /MODEL DISTRIBUTION=NEGBIN(0.5) LINK=POWER(0.5).");
    assert_eq!(
        g.distribution,
        GenlinDistribution::NegativeBinomial(Some(0.5))
    );
    assert_eq!(g.link, GenlinLink::Power(0.5));
    assert!(err("GENLIN y /MODEL DISTRIBUTION=NEGBIN(0) LINK=NEGBIN.").contains("cannot be used"));
    assert!(
        err("GENLIN y /MODEL LINK=LOGIT.")
            .contains("LINK=LOGIT cannot be used with DISTRIBUTION=NORMAL")
    );
    assert!(err("GENLIN y /MODEL DISTRIBUTION=MULTINOMIAL LINK=LOGIT.").contains("cannot be used"));
    assert!(err("GENLIN y /MODEL DISTRIBUTION=BINOMIAL LINK=CUMLOGIT.").contains("cannot be used"));
    let g = genlin("GENLIN y /MODEL DISTRIBUTION=BINOMIAL LINK=ODDSPOWER(0.5).");
    assert_eq!(g.link, GenlinLink::OddsPower(0.5));
    let g = genlin("GENLIN y /MODEL DISTRIBUTION=TWEEDIE(1.5).");
    assert_eq!(g.distribution, GenlinDistribution::Tweedie(1.5));
    assert_eq!(g.link, GenlinLink::Power(-0.5));
    let g = genlin("GENLIN y /MODEL DISTRIBUTION=TWEEDIE(1.2) LINK=LOG /CRITERIA SCALE=MLE.");
    assert_eq!(g.link, GenlinLink::Log);
    for q in ["1", "2", "0", "2.5"] {
        assert!(
            err(&format!("GENLIN y /MODEL DISTRIBUTION=TWEEDIE({q})."))
                .contains("above 1 and below 2")
        );
    }
    assert!(err("GENLIN y /MODEL DISTRIBUTION=TWEEDIE.").contains("expected"));
    assert!(
        err("GENLIN y /MODEL DISTRIBUTION=TWEEDIE(1.5) LINK=LOGIT.").contains("cannot be used")
    );
}

#[test]
fn genlin_model_offset_scale_weight_and_order_of_parts() {
    let g = genlin(
        "GENLIN y BY a WITH x /MODEL a x a*x OFFSET=logt SCALEWEIGHT=w DISTRIBUTION=POISSON.",
    );
    assert_eq!(g.offset, Some(GenlinOffset::Variable("logt".into())));
    assert_eq!(g.scale_weight.as_deref(), Some("w"));
    let g = genlin("GENLIN y /MODEL OFFSET=-1.5.");
    assert_eq!(g.offset, Some(GenlinOffset::Value(-1.5)));
    // effects and keywords in any order
    let g = genlin("GENLIN y BY a /MODEL DISTRIBUTION=POISSON a INTERCEPT=NO.");
    assert_eq!(g.effects.len(), 1);
    assert!(!g.intercept);
    assert!(err("GENLIN y /MODEL INTERCEPT=NO INTERCEPT=YES.").contains("only once"));
}

#[test]
fn genlin_criteria() {
    let g = genlin(
        "GENLIN y /CRITERIA ANALYSISTYPE=ALL(LR) CHECKSEP=0 CILEVEL=90 COVB=ROBUST
   HCONVERGE=1E-5(RELATIVE) LCONVERGE=1E-8 PCONVERGE=0 LIKELIHOOD=KERNEL MAXITERATIONS=50
   MAXSTEPHALVING=8 METHOD=NEWTON SCALE=DEVIANCE SINGULAR=1E-10.",
    );
    let c = g.criteria;
    assert!(c.type1 && c.type3 && c.lr && c.robust && c.kernel);
    assert_eq!(c.checksep, 0);
    assert_eq!(c.cilevel, 90.0);
    assert_eq!(
        c.hconverge,
        GenlinTolerance {
            value: 1e-5,
            relative: true
        }
    );
    assert_eq!(c.lconverge.value, 1e-8);
    assert_eq!(c.pconverge.value, 0.0);
    assert_eq!((c.maxiterations, c.maxstephalving), (50, 8));
    assert_eq!(c.method, GenlinMethod::Newton);
    assert_eq!(c.scale, Some(GenlinScale::Deviance));
    assert_eq!(c.singular, 1e-10);
    let g = genlin("GENLIN y /CRITERIA ANALYSISTYPE=1 METHOD=FISHER(3) SCALE=2.5.");
    assert!(g.criteria.type1 && !g.criteria.type3 && !g.criteria.lr);
    assert_eq!(g.criteria.method, GenlinMethod::Fisher(3));
    assert_eq!(g.criteria.scale, Some(GenlinScale::Fixed(2.5)));
    assert_eq!(
        genlin("GENLIN y /CRITERIA METHOD=FISHER.").criteria.method,
        GenlinMethod::FisherOnly
    );
    assert!(err("GENLIN y /CRITERIA PCONVERGE=0.").contains("at least one"));
    assert!(err("GENLIN y /CRITERIA CILEVEL=100.").contains("below 100"));
    assert!(err("GENLIN y /MODEL DISTRIBUTION=POISSON /CRITERIA SCALE=MLE.").contains("SCALE=MLE"));
    assert!(err("GENLIN y /CRITERIA CITYPE=PROFILE(0).").contains("above 0"));
    assert_eq!(
        genlin("GENLIN y /CRITERIA INITIAL=1 -2.5, 3 MAXITERATIONS=7.").initial,
        Some(GenlinInitial::Values(vec![1.0, -2.5, 3.0], None))
    );
    // the list may close with NEGBIN(k), the start of the negative binomial's k
    assert_eq!(
        genlin("GENLIN y /CRITERIA INITIAL=1 2, 0.5 NEGBIN(1.5) MAXITERATIONS=7.").initial,
        Some(GenlinInitial::Values(vec![1.0, 2.0, 0.5], Some(1.5)))
    );
    assert!(err("GENLIN y /CRITERIA INITIAL=1 2 NEGBIN(-1).").contains("0 or more"));
    assert_eq!(
        genlin("GENLIN y /CRITERIA INITIAL='est.sav' MAXITERATIONS=0.").initial,
        Some(GenlinInitial::Source("est.sav".into()))
    );
    assert_eq!(
        genlin("GENLIN y /CRITERIA INITIAL=estimates.").initial,
        Some(GenlinInitial::Source("estimates".into()))
    );
}

#[test]
fn genlin_keywords_and_subcommands_are_written_in_full() {
    assert!(err("GENLIN y /MOD DISTRIBUTION=POISSON.").contains("unexpected"));
    assert!(err("GENLIN y /MODEL DISTRIBUTION=POIS.").contains("unexpected"));
    assert!(err("GENLIN y /CRITERIA MAXITER=5.").contains("unexpected"));
    assert!(err("GENLIN y /PRINT FIT /PRINT SOLUTION.").contains("only once"));
    assert!(err("GENLIN y BY a TO c.").contains("TO"));
}

#[test]
fn genlin_emmeans_rules() {
    let g = genlin(
        "GENLIN y BY a b WITH x /MODEL a b x
  /EMMEANS TABLES=a*b CONTROL=x(2.5) SCALE=TRANSFORMED COMPARE=a CONTRAST=SIMPLE(1) PADJUST=SIDAK
  /EMMEANS
  /EMMEANS TABLES=a BY b COMPARE=a*b.",
    );
    assert_eq!(g.emmeans.len(), 3);
    let e = &g.emmeans[0];
    assert_eq!(e.tables, ["a", "b"]);
    assert_eq!(e.control, [("x".to_string(), Some(2.5))]);
    assert!(e.transformed);
    assert_eq!(
        e.contrast,
        Some(GenlinContrast::Simple(Some(Value::Number(1.0))))
    );
    assert_eq!(e.padjust, GenlinAdjust::Sidak);
    assert!(g.emmeans[1].tables.is_empty());
    assert_eq!(
        g.emmeans[2].compare.as_deref(),
        Some(&["a".to_string(), "b".to_string()][..])
    );
    assert!(err("GENLIN y BY a /EMMEANS COMPARE=a.").contains("COMPARE needs TABLES"));
    assert!(err("GENLIN y BY a b /EMMEANS TABLES=a COMPARE=b.").contains("not on TABLES"));
    assert!(
        err("GENLIN y BY a /EMMEANS TABLES=a CONTRAST=HELMERT.").contains("CONTRAST needs COMPARE")
    );
    assert!(
        err("GENLIN y BY a b /EMMEANS TABLES=a*b COMPARE=a*b CONTRAST=HELMERT.")
            .contains("PAIRWISE")
    );
    let g = genlin("GENLIN y BY a /EMMEANS TABLES=a COMPARE=a CONTRAST=POLYNOMIAL(1 2 4).");
    assert_eq!(
        g.emmeans[0].contrast,
        Some(GenlinContrast::Polynomial(Some(vec![1.0, 2.0, 4.0])))
    );
    assert!(
        err("GENLIN y BY a /EMMEANS TABLES=a COMPARE=a CONTRAST=POLYNOMIAL(1 1 2).")
            .contains("different")
    );
}

#[test]
fn genlin_print_save_missing_and_unsupported_parts() {
    let g = genlin(
        "GENLIN y BY a /MISSING CLASSMISSING=INCLUDE /PRINT SOLUTION(EXPONENTIATED) COVB WORKINGCORR
  /SAVE XBPRED(eta) MEANPRED(:3) CIMEANPREDL(low:2) RESID COOK(cd).",
    );
    assert!(g.include);
    assert!(
        g.print.solution && g.print.exponentiated && g.print.covb && !g.print.fit && !g.print.cps
    );
    assert_eq!(g.save.len(), 5);
    assert_eq!(g.save[0].name.as_deref(), Some("eta"));
    assert_eq!((g.save[1].name.as_deref(), g.save[1].count), (None, 3));
    assert_eq!(
        (g.save[2].name.as_deref(), g.save[2].count),
        (Some("low"), 2)
    );
    assert_eq!(g.save[4].kind, GenlinSaveKind::Cook);
    let g = genlin("GENLIN y /PRINT NONE.");
    assert!(!g.print.solution && !g.print.fit && !g.print.modelinfo);
    assert!(err("GENLIN y /PRINT NONE FIT.").contains("NONE"));
    assert!(err("GENLIN y /SAVE RESID RESID.").contains("only once"));
    assert_eq!(
        genlin("GENLIN y /OUTFILE COVB='b.sav'.").outfile,
        Some(GenlinOutfile {
            correlations: false,
            target: "b.sav".into()
        })
    );
    assert_eq!(
        genlin("GENLIN y /OUTFILE CORB=b.").outfile,
        Some(GenlinOutfile {
            correlations: true,
            target: "b".into()
        })
    );
    assert!(err("GENLIN y /OUTFILE COVB='a.sav' CORB='b.sav'.").contains("mutually exclusive"));
    // MODEL or PARAMETER: a JSON model file, next to COVB or CORB
    let g = genlin("GENLIN y /OUTFILE MODEL='m.json' CORB=b.");
    assert_eq!(g.model_file.as_deref(), Some("m.json"));
    assert_eq!(g.parameter_file, None);
    assert!(g.outfile.is_some_and(|o| o.correlations && o.target == "b"));
    let g = genlin("GENLIN y /OUTFILE PARAMETER='e.json'.");
    assert_eq!(
        (g.model_file, g.parameter_file.as_deref(), g.outfile),
        (None, Some("e.json"), None)
    );
    assert!(
        err("GENLIN y /OUTFILE MODEL='a.json' PARAMETER='b.json'.").contains("mutually exclusive")
    );
    assert!(
        syntax_error("GENLIN y /OUTFILE.")
            .expected
            .contains(&"PARAMETER".to_string())
    );
}

#[test]
fn repeated_defaults_and_every_keyword() {
    let g = genlin("GENLIN pain BY ward /MODEL ward /REPEATED SUBJECT=patient.");
    let r = g.repeated.expect("repeated");
    assert_eq!(r.subject, ["patient"]);
    assert!(r.within.is_empty() && r.sort && r.adjust && r.robust);
    assert_eq!(r.correlation, GenlinCorrelation::Independent);
    assert_eq!((r.hconverge, r.maxiterations, r.updatecorr), (0.0, 100, 1));
    assert_eq!(
        r.pconverge,
        GenlinTolerance {
            value: 1e-6,
            relative: false
        }
    );
    let g = genlin(
        "GENLIN pain BY ward /MODEL ward /REPEATED SUBJECT=clinic*patient WITHINSUBJECT=week BY dose
  SORT=NO CORRTYPE=AR(1) ADJUSTCORR=NO COVB=MODEL HCONVERGE=1E-5 MAXITERATIONS=40
  PCONVERGE=1E-8(RELATIVE) UPDATECORR=2 /PRINT WORKINGCORR SOLUTION.",
    );
    let r = g.repeated.expect("repeated");
    assert_eq!(r.subject, ["clinic", "patient"]);
    assert_eq!(r.within, ["week", "dose"]);
    assert!(!r.sort && !r.adjust && !r.robust);
    assert_eq!(r.correlation, GenlinCorrelation::Ar1);
    assert_eq!((r.hconverge, r.maxiterations, r.updatecorr), (1e-5, 40, 2));
    assert!(r.pconverge.relative && r.pconverge.value == 1e-8);
    assert!(g.print.workingcorr && g.print.solution && !g.print.fit);
    for (text, expected) in [
        ("EXCHANGEABLE", GenlinCorrelation::Exchangeable),
        ("UNSTRUCTURED", GenlinCorrelation::Unstructured),
        ("MDEPENDENT(2)", GenlinCorrelation::MDependent(2)),
        (
            "FIXED(0.5, 0.2 0.4)",
            GenlinCorrelation::Fixed(vec![0.5, 0.2, 0.4]),
        ),
    ] {
        let g = genlin(&format!("GENLIN y /REPEATED SUBJECT=id CORRTYPE={text}."));
        assert_eq!(g.repeated.expect("repeated").correlation, expected);
    }
}

#[test]
fn repeated_rules() {
    assert!(err("GENLIN y /REPEATED CORRTYPE=AR(1).").contains("needs SUBJECT"));
    assert!(err("GENLIN y /REPEATED SUBJECT=id*id.").contains("twice"));
    assert!(err("GENLIN y /REPEATED SUBJECT=id WITHINSUBJECT=ID.").contains("both"));
    assert!(err("GENLIN y /REPEATED SUBJECT=id PCONVERGE=0.").contains("HCONVERGE and PCONVERGE"));
    assert!(
        err("GENLIN y /REPEATED SUBJECT=id MAXITERATIONS=3 UPDATECORR=4.").contains("UPDATECORR")
    );
    assert!(err("GENLIN y /REPEATED SUBJECT=id CORRTYPE=AR(2).").contains("AR(1)"));
    assert!(
        err("GENLIN y /REPEATED SUBJECT=id CORRTYPE=FIXED(0.5 1.2 0.3).").contains("from 0 to 1")
    );
    assert!(err("GENLIN y /REPEATED SUBJECT=id CORRTYPE=MDEPENDENT(-1).").contains("0 or more"));
    assert!(err("GENLIN y /REPEATED SUBJECT=id CORR=AR(1).").contains("unexpected word CORR"));
    assert!(err("GENLIN y /REPEATED SUBJECT=id SORT=YES SORT=NO.").contains("only once"));
    assert!(err("GENLIN y /REPEATED SUBJECT=id /REPEATED SUBJECT=id.").contains("only once"));
    // MAXITERATIONS=0 keeps the default UPDATECORR
    let g = genlin("GENLIN y /REPEATED SUBJECT=id MAXITERATIONS=0.");
    assert_eq!(g.repeated.expect("repeated").maxiterations, 0);
}

#[test]
fn print_lagrange_is_a_keyword_and_off_by_default() {
    let g = genlin(
        "GENLIN y WITH x /MODEL x DISTRIBUTION=NORMAL /CRITERIA SCALE=PEARSON /PRINT LAGRANGE SOLUTION.",
    );
    assert!(g.print.lagrange && g.print.solution);
    assert!(!genlin("GENLIN y WITH x /MODEL x.").print.lagrange);
}

#[test]
fn print_history_takes_an_optional_positive_step() {
    assert_eq!(
        genlin("GENLIN y WITH x /MODEL x /PRINT HISTORY.")
            .print
            .history,
        Some(1)
    );
    assert_eq!(
        genlin("GENLIN y WITH x /MODEL x /PRINT HISTORY(5) SOLUTION.")
            .print
            .history,
        Some(5)
    );
    assert_eq!(genlin("GENLIN y WITH x /MODEL x.").print.history, None);
    let (_, errors) = crate::parse("GENLIN y WITH x /MODEL x /PRINT HISTORY(0).");
    assert!(
        errors[0].message.contains("positive whole number"),
        "{errors:?}"
    );
}

#[test]
fn print_gef_and_lmatrix_are_keywords() {
    let g = genlin("GENLIN y WITH x /MODEL x /PRINT GEF LMATRIX.");
    assert!(g.print.gef && g.print.lmatrix);
    assert!(!genlin("GENLIN y WITH x /MODEL x.").print.gef);
}

#[test]
fn citype_profile_takes_a_tolerance() {
    assert_eq!(
        genlin("GENLIN y /CRITERIA CITYPE=WALD.").criteria.profile,
        None
    );
    assert_eq!(
        genlin("GENLIN y /CRITERIA CITYPE=PROFILE.")
            .criteria
            .profile,
        Some(1e-4)
    );
    assert_eq!(
        genlin("GENLIN y /CRITERIA CITYPE=PROFILE(0.001) CILEVEL=90.")
            .criteria
            .profile,
        Some(0.001)
    );
}
