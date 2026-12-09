//! Parser tests of GENLINMIXED.

use super::*;
use crate::test_util::err;

fn glmm(source: &str) -> GenLinMixed {
    let (mut parsed, errors) = parse(source);
    assert!(errors.is_empty(), "{source}: {errors:?}");
    match parsed.remove(0).command {
        Command::GenLinMixed(g) => *g,
        other => panic!("{other:?}"),
    }
}

#[test]
fn defaults_with_only_the_target() {
    let g = glmm("GENLINMIXED /FIELDS TARGET=score.");
    assert_eq!(g.target, "score");
    assert!(g.subjects.is_empty() && g.random.is_empty() && g.fixed.is_empty());
    assert!(g.intercept && g.distribution.is_none() && g.link.is_none());
    assert_eq!(g.df_method, DfMethod::Residual);
    assert_eq!((g.max_iterations, g.confidence, g.scoring), (100, 95.0, 0));
    assert_eq!((g.pconverge.value, g.singular), (1e-6, 1e-12));
    assert_eq!(g.target_order, GenlinOrder::Ascending);
    assert_eq!(g.inputs_order, GenlinOrder::Ascending);
}

#[test]
fn every_supported_keyword() {
    let g = glmm(
        "GENLINMIXED /DATA_STRUCTURE SUBJECTS=ward BY bed\n\
         /FIELDS TARGET=falls TRIALS=FIELD(nights) ANALYSIS_WEIGHT=w OFFSET=VALUE(0.5)\n\
         /TARGET_OPTIONS DISTRIBUTION=BINOMIAL LINK=PROBIT REFERENCE=1\n\
         /FIXED EFFECTS=shift age shift*age USE_INTERCEPT=FALSE\n\
         /RANDOM EFFECTS=age USE_INTERCEPT=TRUE SUBJECTS=ward COVARIANCE_TYPE=UNSTRUCTURED SOLUTION=TRUE\n\
         /RANDOM USE_INTERCEPT=TRUE SUBJECTS=ward*bed\n\
         /BUILD_OPTIONS TARGET_CATEGORY_ORDER=DESCENDING MAX_ITERATIONS=40 CONFIDENCE_LEVEL=90\n\
         DF_METHOD=SATTERTHWAITE PCONVERGE=1E-8(RELATIVE) LCONVERGE=0.001 SCORING=2 SINGULAR=1E-10\n\
         COVB=MODEL INPUTS_CATEGORY_ORDER=DATA\n\
         /EMMEANS_OPTIONS SCALE=ORIGINAL PADJUST=LSD CONTROL=age(40).",
    );
    assert_eq!(g.subjects, ["ward", "bed"]);
    assert_eq!(g.trials, Some(GenlinTrials::Variable("nights".into())));
    assert_eq!(g.analysis_weight.as_deref(), Some("w"));
    assert_eq!(g.offset, Some(GenlinOffset::Value(0.5)));
    assert_eq!(g.distribution, Some(GenlinDistribution::Binomial));
    assert_eq!(g.link, Some(GenlinLink::Probit));
    assert_eq!(g.reference, Some(Value::Number(1.0)));
    let labels: Vec<&str> = g.fixed.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels, ["shift", "age", "shift*age"]);
    assert!(!g.intercept);
    assert_eq!(g.random.len(), 2);
    let r = &g.random[0];
    let labels: Vec<&str> = r.terms.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels, ["Intercept", "age"]);
    assert_eq!((r.covtype, r.solution), (CovType::Un, true));
    assert_eq!(g.random[1].subjects, ["ward", "bed"]);
    assert_eq!(g.random[1].covtype, CovType::Vc);
    assert_eq!(g.target_order, GenlinOrder::Descending);
    assert_eq!(g.inputs_order, GenlinOrder::Data);
    assert_eq!((g.max_iterations, g.confidence, g.scoring), (40, 90.0, 2));
    assert_eq!(g.df_method, DfMethod::Satterthwaite);
    assert!(g.pconverge.relative && g.pconverge.value == 1e-8);
    assert_eq!(g.lconverge.value, 0.001);
    assert_eq!(g.singular, 1e-10);
}

#[test]
fn power_link_and_the_other_spellings() {
    let g = glmm(
        "GENLINMIXED /FIELDS TARGET=cost ANALYSISWEIGHT=n OFFSET=lg TRIALS=NONE\n\
         /TARGET_OPTIONS DISTRIBUTION=GAMMA LINK=POWER LINK_PARAMETER=-1 /RANDOM USE_INTERCEPT=TRUE.",
    );
    assert_eq!(g.link, Some(GenlinLink::Power(-1.0)));
    assert_eq!(g.offset, Some(GenlinOffset::Variable("lg".into())));
    assert_eq!(g.analysis_weight.as_deref(), Some("n"));
    assert!(g.trials.is_none());
    let g = glmm("GENLINMIXED /FIELDS TARGET=cost /TARGET_OPTIONS LINK=POWER(0.5).");
    assert_eq!(g.link, Some(GenlinLink::Power(0.5)));
    let g = glmm(
        "GENLINMIXED /FIELDS TARGET=grade /TARGET_OPTIONS DISTRIBUTION=MULTINOMIAL LINK=CAUCHIT.",
    );
    assert_eq!(g.distribution, Some(GenlinDistribution::Multinomial));
    assert_eq!(g.link, Some(GenlinLink::CumCauchit));
    let types = [
        ("DIAGONAL", CovType::Diag),
        ("AR1", CovType::Ar1),
        ("ARH1", CovType::Arh1),
        ("ARMA11", CovType::Arma11),
        ("COMPOUND_SYMMETRY", CovType::Cs),
        ("CSH", CovType::Csh),
        ("IDENTITY", CovType::Id),
        ("TOEPLITZ", CovType::Tp),
        ("VARIANCE_COMPONENTS", CovType::Vc),
    ];
    for (word, t) in types {
        let g = glmm(&format!(
            "GENLINMIXED /FIELDS TARGET=y /RANDOM EFFECTS=a COVARIANCE_TYPE={word}."
        ));
        assert_eq!(g.random[0].covtype, t, "{word}");
    }
}

#[test]
fn errors_name_what_is_wrong_or_not_supported_yet() {
    let cases = [
        ("GENLINMIXED /FIXED EFFECTS=a.", "TARGET"),
        (
            "GENLINMIXED /FIELDS TARGET=y /RANDOM SUBJECTS=id.",
            "USE_INTERCEPT=TRUE",
        ),
        (
            "GENLINMIXED /FIELDS TARGET=y /FIXED USE_INTERCEPT=TRUE USE_INTERCEPT=FALSE.",
            "only once",
        ),
        (
            "GENLINMIXED /FIELDS TARGET=y /FIXED EFFECTS=a /FIXED EFFECTS=b.",
            "only once",
        ),
        ("GENLINMIXED /FIELDS TARGET=y /FIXED.", "EFFECTS"),
        (
            "GENLINMIXED /FIELDS TARGET=y /TARGET_OPTIONS LINK=POWER.",
            "LINK_PARAMETER",
        ),
        (
            "GENLINMIXED /DATA_STRUCTURE SUBJECTS=id GROUPING=g /FIELDS TARGET=y.",
            "GROUPING on DATA_STRUCTURE needs REPEATED_MEASURES",
        ),
        (
            "GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=t GROUPING=g*g /FIELDS TARGET=y.",
            "named twice",
        ),
        (
            "GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=t COVARIANCE_TYPE=UN_CS /FIELDS TARGET=y.",
            "needs KRONECKER_MEASURES",
        ),
        (
            "GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=t KRONECKER_MEASURES=k /FIELDS TARGET=y.",
            "belongs to COVARIANCE_TYPE=UN_AR1",
        ),
        (
            "GENLINMIXED /DATA_STRUCTURE SUBJECTS=id KRONECKER_MEASURES=k COVARIANCE_TYPE=UN_AR1 /FIELDS TARGET=y.",
            "needs REPEATED_MEASURES",
        ),
        (
            "GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=t*k KRONECKER_MEASURES=k BY t COVARIANCE_TYPE=UN_UN /FIELDS TARGET=y.",
            "other than REPEATED_MEASURES",
        ),
        (
            "GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=t COVARIANCE_TYPE=SP_POWER /FIELDS TARGET=y.",
            "needs SPCOORDS",
        ),
        (
            "GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=t COVARIANCE_TYPE=SP_LINEAR SPCOORDS=e e /FIELDS TARGET=y.",
            "twice",
        ),
        (
            "GENLINMIXED /FIELDS TARGET=y /RANDOM EFFECTS=a COVARIANCE_TYPE=SP_GAUSSIAN.",
            "repeated measures",
        ),
        (
            "GENLINMIXED /DATA_STRUCTURE COVARIANCE_TYPE=AR1 /FIELDS TARGET=y.",
            "SUBJECTS",
        ),
        (
            "GENLINMIXED /FIELDS TARGET=y /RANDOM EFFECTS=a GROUPING=g GROUPING=h.",
            "only once",
        ),
        (
            "GENLINMIXED /FIELDS TARGET=y /RANDOM EFFECTS=a COVARIANCE_TYPE=UN_AR1.",
            "repeated measures",
        ),
        (
            "GENLINMIXED /FIELDS TARGET=y /BUILD_OPTIONS CONFIDENCE_LEVEL=100.",
            "below 100",
        ),
        (
            "GENLINMIXED /FIELDS TARGET=y /EMMEANS TABLES=a CONTRAST=SIMPLE.",
            "needs COMPARE",
        ),
        (
            "GENLINMIXED /FIELDS TARGET=y /EMMEANS TABLES=a COMPARE=b.",
            "not on TABLES",
        ),
        (
            "GENLINMIXED /FIELDS TARGET=y /EMMEANS_OPTIONS CONTROL=x(1) x(2).",
            "twice",
        ),
        (
            "GENLINMIXED /FIELDS TARGET=y /SAVE PEARSON_RESIDUALS PEARSON_RESIDUALS(r).",
            "only once",
        ),
        (
            "GENLINMIXED /FIELDS TARGET=y /SAVE MAX_CATEGORIES(0).",
            "1 or more",
        ),
        (
            "GENLINMIXED /FIELDS TARGET=y TRIALS=VALUE(0).",
            "whole number",
        ),
    ];
    for (source, part) in cases {
        let message = err(source);
        assert!(message.contains(part), "{source}: {message}");
    }
}

#[test]
fn repeated_measures_emmeans_save_and_outfile() {
    let g = glmm(
        "GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=week COVARIANCE_TYPE=AR1\n\
         /FIELDS TARGET=n /TARGET_OPTIONS DISTRIBUTION=NEGATIVE_BINOMIAL\n\
         /FIXED EFFECTS=arm week /BUILD_OPTIONS COVB=ROBUST\n\
         /EMMEANS /EMMEANS TABLES=arm COMPARE=arm /EMMEANS TABLES=arm*week COMPARE=week CONTRAST=DEVIATION\n\
         /EMMEANS_OPTIONS CONTROL=age(30) SCALE=TRANSFORMED PADJUST=SEQSIDAK\n\
         /OUTFILE MODEL='glmm.json'\n\
         /SAVE PREDICTED_VALUES(fit) CONFIDENCE_INTERVALS PEARSON_RESIDUALS(pr) MAX_CATEGORIES(3)\n\
         CONFIDENCE_METHOD(PROBABILITYIMPROVEMENT).",
    );
    assert_eq!(g.repeated, ["week"]);
    assert_eq!(g.residual_covtype, CovType::Ar1);
    assert_eq!(
        g.distribution,
        Some(GenlinDistribution::NegativeBinomial(None))
    );
    assert!(g.robust && g.transformed);
    assert_eq!(g.padjust, GenlinAdjust::SeqSidak);
    assert_eq!(g.control, [("age".to_string(), 30.0)]);
    assert_eq!(g.emmeans.len(), 3);
    assert!(g.emmeans[0].tables.is_empty() && g.emmeans[0].compare.is_none());
    assert_eq!(g.emmeans[1].contrast, GlmmContrast::Pairwise);
    assert_eq!(g.emmeans[2].tables, ["arm", "week"]);
    assert_eq!(g.emmeans[2].contrast, GlmmContrast::Deviation);
    assert_eq!(g.outfile.as_deref(), Some("glmm.json"));
    let s = g.save.expect("SAVE");
    assert_eq!(s.predicted.as_deref(), Some("fit"));
    assert_eq!(s.intervals.as_deref(), Some("CI"));
    assert_eq!(s.pearson.as_deref(), Some("pr"));
    assert_eq!((s.max_categories, s.improvement), (3, true));
    assert!(s.probability.is_none() && s.confidence.is_none());
    let g = glmm("GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=t /FIELDS TARGET=y.");
    assert_eq!(g.residual_covtype, CovType::Diag);
    assert!(g.spcoords.is_empty());
}

#[test]
fn kronecker_structures_take_their_first_factor_fields() {
    for (word, t) in [
        ("UN_AR1", CovType::UnAr1),
        ("UN_CS", CovType::UnCs),
        ("UN_UN", CovType::UnUn),
    ] {
        let g = glmm(&format!(
            "GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=visit\n\
             KRONECKER_MEASURES=trait BY side COVARIANCE_TYPE={word} /FIELDS TARGET=y."
        ));
        assert_eq!(g.residual_covtype, t, "{word}");
        assert_eq!(g.kronecker, ["trait", "side"]);
        assert_eq!(g.repeated, ["visit"]);
    }
    // shared fields are allowed
    let g = glmm(
        "GENLINMIXED /DATA_STRUCTURE KRONECKER_MEASURES=trait*side SUBJECTS=id\n\
         REPEATED_MEASURES=visit*side COVARIANCE_TYPE=UN_CS /FIELDS TARGET=y.",
    );
    assert_eq!(g.kronecker, ["trait", "side"]);
}

#[test]
fn spatial_structures_take_the_coordinate_fields() {
    for (word, t) in [
        ("SP_POWER", CovType::SpPow),
        ("SP_EXPONENTIAL", CovType::SpExp),
        ("SP_GAUSSIAN", CovType::SpGau),
        ("SP_LINEAR", CovType::SpLin),
        ("SP_LINEARLOG", CovType::SpLinl),
        ("SP_SPHERICAL", CovType::SpSph),
    ] {
        let g = glmm(&format!(
            "GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=visit COVARIANCE_TYPE={word}\n\
             SPCOORDS=east north, /FIELDS TARGET=y."
        ));
        assert_eq!(g.residual_covtype, t, "{word}");
        assert_eq!(g.spcoords, ["east", "north"]);
    }
    // SPCOORDS before the type, and kept with a structure that ignores it
    let g = glmm(
        "GENLINMIXED /DATA_STRUCTURE SPCOORDS=day SUBJECTS=id REPEATED_MEASURES=visit\n\
         COVARIANCE_TYPE=AR1 /FIELDS TARGET=y.",
    );
    assert_eq!(
        (g.residual_covtype, g.spcoords),
        (CovType::Ar1, vec!["day".to_string()])
    );
}

#[test]
fn grouping_gives_each_level_its_own_parameters() {
    let g = glmm(
        "GENLINMIXED /DATA_STRUCTURE SUBJECTS=id REPEATED_MEASURES=week GROUPING=site BY arm\n\
         COVARIANCE_TYPE=AR1 /FIELDS TARGET=y\n\
         /RANDOM USE_INTERCEPT=TRUE SUBJECTS=id GROUPING=site COVARIANCE_TYPE=IDENTITY\n\
         /RANDOM EFFECTS=dose SUBJECTS=id.",
    );
    assert_eq!(g.grouping, ["site", "arm"]);
    assert_eq!(g.residual_covtype, CovType::Ar1);
    assert_eq!(g.random[0].grouping, ["site"]);
    assert_eq!(g.random[0].covtype, CovType::Id);
    assert!(g.random[1].grouping.is_empty());
    // the target may be a grouping field; whether it is categorical is checked on the data
    let g = glmm(
        "GENLINMIXED /DATA_STRUCTURE SUBJECTS=store /FIELDS TARGET=choice\n\
         /RANDOM USE_INTERCEPT=TRUE SUBJECTS=store GROUPING=choice.",
    );
    assert_eq!(g.random[0].grouping, ["choice"]);
    assert!(g.grouping.is_empty());
}
