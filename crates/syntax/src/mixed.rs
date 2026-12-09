//! Parser of MIXED: the linear mixed model.
//!
//! Rules (our notes from the Command Syntax Reference, MIXED):
//! - `dependent [BY factors] [WITH covariates]` first, then subcommands in any order. RANDOM may
//!   repeat; every other subcommand counts once, the last one winning. An empty subcommand is
//!   ignored.
//! - FIXED: terms as in UNIANOVA (`a*b`, `a BY b`, `a(b)`, `a WITHIN b`), INTERCEPT first when
//!   written; after `|`, NOINT drops the intercept and SSTYPE(1 | 3) picks the tests (3 by default).
//!   Without FIXED the fixed part is the intercept alone.
//! - RANDOM: terms, INTERCEPT first when written (never implied); after `|`, SUBJECT(a*b*...),
//!   COVTYPE(type) (VC by default) and SOLUTION. The types: VC, ID, DIAG, UN, CS, AR1, AD1,
//!   ARH1, ARMA11, CSH, CSR, FA1, FAH1, HF, TP, TPH, UNR; the spatial and Kronecker types belong
//!   to REPEATED only. Effects on one RANDOM share one covariance block.
//! - REPEATED: variables joined by `*`, then `|` with SUBJECT (required), COVTYPE (DIAG by
//!   default; VC there means DIAG), SPCOORDS(names), the variables that place each
//!   measurement, and KRONECKER(a*b...). The spatial types (SP_POWER, SP_EXPONENTIAL,
//!   SP_GAUSSIAN, SP_LINEAR, SP_LINEARLOG, SP_SPHERICAL) need SPCOORDS; with another type
//!   SPCOORDS is ignored. The Kronecker types UN_AR1, UN_CS, UN_UN (also written UN@AR1, UN@CS,
//!   UN@UN) need KRONECKER, whose variables index the unstructured first factor while the
//!   repeated variables index the second; KRONECKER beside another type is an error, and so is a
//!   KRONECKER list with exactly the variables of the repeated list (shared ones are allowed).
//! - METHOD: REML (default) or ML. MISSING: EXCLUDE (default) or INCLUDE.
//! - CRITERIA: CIN(95), MXITER(100), MXSTEP(10), SCORING(1), SINGULAR(1E-12), PCONVERGE(1E-6),
//!   LCONVERGE(0) and HCONVERGE(0), the three with ABSOLUTE (default) or RELATIVE, and
//!   DFMETHOD(SATTERTHWAITE | RESIDUAL | KENWARDROGER).
//! - PRINT adds tables; SAVE adds casewise values; REGWGT names regression weights.
//! - EMMEANS may repeat (an identical one counts once): TABLES(OVERALL | factor[*factor...]),
//!   WITH(covariate=value | MEAN ...), COMPARE[(factor)] with REFCAT(value | FIRST | LAST) and
//!   ADJ(LSD | BONFERRONI | SIDAK), as in UNIANOVA plus REFCAT.
//! - TEST may repeat: `TEST[(constants)] = ['label'] effect values ... [DIVISOR=v]; ...`, or ALL
//!   with values for every fixed parameter. The constants, one per row, default to 0; DIVISOR
//!   divides the coefficients of its row. Coefficients for random effects follow `|`, by effect
//!   or as bare values for every random parameter. ALL and effect names never mix in one TEST:
//!   the first of them sets the form of every row (bare values after `|` fit either).

use crate::ast::{Command, VarItem};
use crate::error::SyntaxError;
use crate::glm::{CustomTest, Emmeans, Term, custom_test, emmeans, list_until, push_emmeans, term};
use crate::lexer::{Punct, TokenKind};
use crate::parser::{PResult, Parser};
use crate::procedures::at_end;

/// A covariance structure of RANDOM or REPEATED.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CovType {
    /// Variance components: a scaled identity for each effect (DIAG on REPEATED).
    Vc,
    /// One variance for the whole block.
    Id,
    /// One variance per level.
    Diag,
    /// Every variance and covariance free.
    Un,
    /// A common variance plus a common covariance.
    Cs,
    /// A variance and a correlation that falls by a power of the distance.
    Ar1,
    /// First-order ante-dependence: a variance per level and a correlation per neighbouring pair.
    Ad1,
    /// A variance per level and one correlation that falls by a power of the distance.
    Arh1,
    /// A variance, a correlation gamma at distance 1 that falls by a factor rho per further step.
    Arma11,
    /// A variance per level and one common correlation.
    Csh,
    /// One variance and one common correlation.
    Csr,
    /// Loadings of one factor plus a common diagonal offset.
    Fa1,
    /// Loadings of one factor plus a diagonal offset per level.
    Fah1,
    /// A variance per level; covariances the mean of the two variances less lambda.
    Hf,
    /// One variance and a correlation per distance.
    Tp,
    /// A variance per level and a correlation per distance.
    Tph,
    /// A variance per level and a free correlation per pair.
    Unr,
    /// Spatial power: a variance times rho to the power of the distance.
    SpPow,
    /// Spatial exponential: a variance times exp(-distance / range).
    SpExp,
    /// Spatial Gaussian: a variance times exp(-(distance / range)^2).
    SpGau,
    /// Spatial linear: a variance times 1 - rho distance, 0 once that is below 0.
    SpLin,
    /// Spatial linear-log: a variance times 1 - rho ln(distance), 0 once that is below 0.
    SpLinl,
    /// Spatial spherical: a variance times a cubic in distance / range, 0 beyond the range.
    SpSph,
    /// Kronecker product of an unstructured matrix (KRONECKER levels) and an AR1 correlation
    /// matrix (repeated levels).
    UnAr1,
    /// Kronecker product of an unstructured matrix and a compound symmetry correlation matrix.
    UnCs,
    /// Kronecker product of two unstructured matrices, the second with its first entry at 1.
    UnUn,
}

/// One RANDOM subcommand.
#[derive(Debug, Clone, PartialEq)]
pub struct RandomEffects {
    /// The effects; INTERCEPT is a term with no variables.
    pub terms: Vec<Term>,
    pub subject: Vec<String>,
    pub covtype: CovType,
    /// SOLUTION: show the predicted random effects.
    pub solution: bool,
    /// GROUPING of GENLINMIXED: each combination of these variables' values has its own
    /// parameters of the structure (MIXED has no grouping, so it leaves this empty).
    pub grouping: Vec<String>,
}

/// The REPEATED subcommand.
#[derive(Debug, Clone, PartialEq)]
pub struct Repeated {
    pub variables: Vec<String>,
    pub subject: Vec<String>,
    pub covtype: CovType,
    /// SPCOORDS: the variables whose values place each measurement (for the spatial types).
    pub coords: Vec<String>,
    /// KRONECKER: the variables whose levels index the first factor of a Kronecker type.
    pub kronecker: Vec<String>,
    /// GROUPING of GENLINMIXED, as on RandomEffects.
    pub grouping: Vec<String>,
}

/// The temporary variables of SAVE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixedTemp {
    Fixpred,
    Pred,
    Resid,
    Sefixp,
    Dffixp,
    Sepred,
    Dfpred,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MixedPrint {
    pub solution: bool,
    pub testcov: bool,
    pub g: bool,
    pub r: bool,
    pub covb: bool,
    pub corb: bool,
    pub cps: bool,
    pub descriptives: bool,
    /// HISTORY(n): every n-th iteration.
    pub history: Option<usize>,
    pub lmatrix: bool,
}

/// How the denominator degrees of freedom of the tests are found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DfMethod {
    Satterthwaite,
    Residual,
    KenwardRoger,
}

/// A convergence criterion: the value (0 turns it off) and whether it is relative.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Convergence {
    pub value: f64,
    pub relative: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mixed {
    pub dependent: String,
    pub factors: Vec<VarItem>,
    pub covariates: Vec<VarItem>,
    /// FIXED terms; INTERCEPT is a term with no variables.
    pub fixed: Vec<Term>,
    /// False after `| NOINT`.
    pub intercept: bool,
    pub sstype: u8,
    pub ml: bool,
    pub include: bool,
    pub cin: f64,
    pub mxiter: usize,
    pub mxstep: usize,
    pub scoring: usize,
    pub singular: f64,
    pub pconverge: Convergence,
    pub lconverge: Convergence,
    pub hconverge: Convergence,
    pub df_method: DfMethod,
    pub print: MixedPrint,
    pub random: Vec<RandomEffects>,
    pub repeated: Option<Repeated>,
    pub regwgt: Option<String>,
    pub save: Vec<(MixedTemp, Option<String>)>,
    pub emmeans: Vec<Emmeans>,
    pub tests: Vec<CustomTest>,
}

const COVTYPES: [(&str, CovType); 17] = [
    ("VC", CovType::Vc),
    ("ID", CovType::Id),
    ("DIAG", CovType::Diag),
    ("UN", CovType::Un),
    ("CS", CovType::Cs),
    ("AR1", CovType::Ar1),
    ("AD1", CovType::Ad1),
    ("ARH1", CovType::Arh1),
    ("ARMA11", CovType::Arma11),
    ("CSH", CovType::Csh),
    ("CSR", CovType::Csr),
    ("FA1", CovType::Fa1),
    ("FAH1", CovType::Fah1),
    ("HF", CovType::Hf),
    ("TP", CovType::Tp),
    ("TPH", CovType::Tph),
    ("UNR", CovType::Unr),
];

/// The structures of REPEATED only: their correlation falls with the distance between the
/// SPCOORDS values of two measurements.
const SPATIAL: [(&str, CovType); 6] = [
    ("SP_POWER", CovType::SpPow),
    ("SP_EXPONENTIAL", CovType::SpExp),
    ("SP_GAUSSIAN", CovType::SpGau),
    ("SP_LINEAR", CovType::SpLin),
    ("SP_LINEARLOG", CovType::SpLinl),
    ("SP_SPHERICAL", CovType::SpSph),
];

/// The structures of REPEATED only that are the Kronecker product of two matrices, over the
/// KRONECKER levels and the repeated levels.
const KRONECKER: [(&str, CovType); 3] = [
    ("UN_AR1", CovType::UnAr1),
    ("UN_CS", CovType::UnCs),
    ("UN_UN", CovType::UnUn),
];

impl CovType {
    /// The keyword of the structure.
    pub fn keyword(self) -> &'static str {
        COVTYPES
            .iter()
            .chain(&SPATIAL)
            .chain(&KRONECKER)
            .find(|(_, t)| *t == self)
            .map_or("VC", |(n, _)| n)
    }

    /// Whether the structure is one of the spatial ones, which need coordinates.
    pub fn is_spatial(self) -> bool {
        SPATIAL.iter().any(|(_, t)| *t == self)
    }

    /// Whether the structure is a Kronecker product, which needs KRONECKER.
    pub fn is_kronecker(self) -> bool {
        KRONECKER.iter().any(|(_, t)| *t == self)
    }
}

/// The word at the cursor in capitals, if any.
fn word(p: &Parser) -> Option<String> {
    match p.peek() {
        Some(TokenKind::Word(w)) => Some(w.to_uppercase()),
        _ => None,
    }
}

fn in_parens<T>(p: &mut Parser, rule: impl FnOnce(&mut Parser) -> PResult<T>) -> PResult<T> {
    p.expect(Punct::LParen)?;
    let out = rule(p)?;
    p.expect(Punct::RParen)?;
    Ok(out)
}

fn covtype(p: &mut Parser, repeated: bool) -> PResult<CovType> {
    in_parens(p, |p| {
        let w = word(p).unwrap_or_default();
        if let Some((_, t)) = COVTYPES.iter().find(|(n, _)| w == *n) {
            p.pos += 1;
            return Ok(*t);
        }
        // the manual also writes the Kronecker types with @ (UN@AR1)
        let w = if matches!(w.as_str(), "UN@AR1" | "UN@CS" | "UN@UN") {
            w.replace('@', "_")
        } else {
            w
        };
        if let Some((n, t)) = SPATIAL.iter().chain(&KRONECKER).find(|(n, _)| w == *n) {
            if !repeated {
                return Err(SyntaxError::new(
                    p.span(),
                    format!("COVTYPE({n}) belongs on REPEATED, not on RANDOM"),
                ));
            }
            p.pos += 1;
            return Ok(*t);
        }
        let names: Vec<&str> = COVTYPES.iter().map(|(n, _)| *n).collect();
        Err(p.unexpected(&names))
    })
}

/// `name*name*...` inside SUBJECT( ) or after REPEATED.
fn starred(p: &mut Parser) -> PResult<Vec<String>> {
    let mut names = vec![p.name("a variable name")?];
    while p.eat(Punct::Star) {
        let start = p.pos;
        let name = p.name("a variable name")?;
        if names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
            return Err(SyntaxError::new(
                p.span_from(start),
                format!("{name} is named twice"),
            ));
        }
        names.push(name);
    }
    Ok(names)
}

/// `name name ...` inside SPCOORDS( ), each once.
fn coordinates(p: &mut Parser) -> PResult<Vec<String>> {
    let mut names = vec![p.name("a coordinate variable")?];
    while !p.at(Punct::RParen) && !at_end(p) {
        p.eat(Punct::Comma);
        let start = p.pos;
        let name = p.name("a coordinate variable")?;
        if names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
            return Err(SyntaxError::new(
                p.span_from(start),
                format!("{name} is named twice"),
            ));
        }
        names.push(name);
    }
    Ok(names)
}

/// Terms up to `|` or the end of the subcommand.
fn effects(p: &mut Parser) -> PResult<Vec<Term>> {
    let mut out: Vec<Term> = Vec::new();
    while !at_end(p) && !p.at(Punct::Or) {
        let start = p.pos;
        if p.eat_keyword("INTERCEPT") {
            if !out.is_empty() {
                return Err(SyntaxError::new(
                    p.span_from(start),
                    "INTERCEPT comes first among the effects",
                ));
            }
            out.push(Term {
                variables: Vec::new(),
                label: "Intercept".into(),
            });
        } else {
            out.push(term(p)?);
        }
        p.eat(Punct::Comma);
    }
    Ok(out)
}

fn positive_whole(p: &mut Parser, what: &str, zero: bool) -> PResult<usize> {
    in_parens(p, |p| {
        let start = p.pos;
        match p.number() {
            Some(n) if n.fract() == 0.0 && (n > 0.0 || (zero && n == 0.0)) => Ok(n as usize),
            _ => Err(SyntaxError::new(
                p.span_from(start),
                format!(
                    "{what} needs a whole number of at least {}",
                    u8::from(!zero)
                ),
            )),
        }
    })
}

fn convergence(p: &mut Parser, what: &str) -> PResult<Convergence> {
    in_parens(p, |p| {
        let start = p.pos;
        let Some(value) = p.number().filter(|v| *v >= 0.0) else {
            return Err(SyntaxError::new(
                p.span_from(start),
                format!("{what} needs a value of at least 0"),
            ));
        };
        p.eat(Punct::Comma);
        let relative = if p.eat_keyword("RELATIVE") {
            true
        } else {
            p.eat_keyword("ABSOLUTE");
            false
        };
        Ok(Convergence { value, relative })
    })
}

fn criteria(p: &mut Parser, m: &mut Mixed) -> PResult<()> {
    while !at_end(p) {
        if p.eat_keyword("CIN") {
            let start = p.pos;
            let v = in_parens(p, |p| Ok(p.number()))?;
            match v {
                Some(v) if (0.0..100.0).contains(&v) => m.cin = v,
                _ => {
                    return Err(SyntaxError::new(
                        p.span_from(start),
                        "CIN needs a value of at least 0 and below 100",
                    ));
                }
            }
        } else if p.eat_keyword("MXITER") {
            m.mxiter = positive_whole(p, "MXITER", true)?;
        } else if p.eat_keyword("MXSTEP") {
            m.mxstep = positive_whole(p, "MXSTEP", false)?;
        } else if p.eat_keyword("SCORING") {
            m.scoring = positive_whole(p, "SCORING", true)?;
        } else if p.eat_keyword("SINGULAR") {
            let start = p.pos;
            match in_parens(p, |p| Ok(p.number()))? {
                Some(v) if v > 0.0 => m.singular = v,
                _ => {
                    return Err(SyntaxError::new(
                        p.span_from(start),
                        "SINGULAR needs a positive value",
                    ));
                }
            }
        } else if p.eat_keyword("PCONVERGE") {
            m.pconverge = convergence(p, "PCONVERGE")?;
        } else if p.eat_keyword("LCONVERGE") {
            m.lconverge = convergence(p, "LCONVERGE")?;
        } else if p.eat_keyword("HCONVERGE") {
            m.hconverge = convergence(p, "HCONVERGE")?;
        } else if p.eat_keyword("DFMETHOD") {
            m.df_method = in_parens(p, |p| {
                if p.eat_keyword("SATTERTHWAITE") {
                    Ok(DfMethod::Satterthwaite)
                } else if p.eat_keyword("RESIDUAL") {
                    Ok(DfMethod::Residual)
                } else if p.eat_keyword("KENWARDROGER") {
                    Ok(DfMethod::KenwardRoger)
                } else {
                    Err(p.unexpected(&["SATTERTHWAITE", "RESIDUAL", "KENWARDROGER"]))
                }
            })?;
        } else {
            return Err(p.unexpected(&[
                "CIN",
                "DFMETHOD",
                "HCONVERGE",
                "LCONVERGE",
                "MXITER",
                "MXSTEP",
                "PCONVERGE",
                "SCORING",
                "SINGULAR",
            ]));
        }
        p.eat(Punct::Comma);
    }
    Ok(())
}

fn print(p: &mut Parser) -> PResult<MixedPrint> {
    let mut out = MixedPrint::default();
    while !at_end(p) {
        if p.eat_keyword("SOLUTION") {
            out.solution = true;
        } else if p.eat_keyword("TESTCOV") {
            out.testcov = true;
        } else if p.eat_word("G") {
            out.g = true;
        } else if p.eat_word("R") {
            out.r = true;
        } else if p.eat_keyword("COVB") {
            out.covb = true;
        } else if p.eat_keyword("CORB") {
            out.corb = true;
        } else if p.eat_keyword("CPS") {
            out.cps = true;
        } else if p.eat_keyword("DESCRIPTIVES") {
            out.descriptives = true;
        } else if p.eat_keyword("LMATRIX") {
            out.lmatrix = true;
        } else if p.eat_keyword("HISTORY") {
            out.history = Some(if p.at(Punct::LParen) {
                positive_whole(p, "HISTORY", false)?
            } else {
                1
            });
        } else {
            return Err(p.unexpected(&[
                "CORB",
                "COVB",
                "CPS",
                "DESCRIPTIVES",
                "G",
                "HISTORY",
                "LMATRIX",
                "R",
                "SOLUTION",
                "TESTCOV",
            ]));
        }
        p.eat(Punct::Comma);
    }
    Ok(out)
}

fn save(p: &mut Parser) -> PResult<Vec<(MixedTemp, Option<String>)>> {
    const TEMPS: [(&str, MixedTemp); 7] = [
        ("FIXPRED", MixedTemp::Fixpred),
        ("PRED", MixedTemp::Pred),
        ("RESID", MixedTemp::Resid),
        ("SEFIXP", MixedTemp::Sefixp),
        ("DFFIXP", MixedTemp::Dffixp),
        ("SEPRED", MixedTemp::Sepred),
        ("DFPRED", MixedTemp::Dfpred),
    ];
    let mut out: Vec<(MixedTemp, Option<String>)> = Vec::new();
    while !at_end(p) {
        let w = word(p).unwrap_or_default();
        let Some(&(_, temp)) = TEMPS.iter().find(|(n, _)| w == *n) else {
            let names: Vec<&str> = TEMPS.iter().map(|(n, _)| *n).collect();
            return Err(p.unexpected(&names));
        };
        let start = p.pos;
        p.pos += 1;
        let name = if p.at(Punct::LParen) {
            Some(in_parens(p, |p| p.name("a variable name"))?)
        } else {
            None
        };
        if out.iter().any(|(t, _)| *t == temp) {
            return Err(SyntaxError::new(
                p.span_from(start),
                "a temporary variable is saved only once",
            ));
        }
        out.push((temp, name));
        p.eat(Punct::Comma);
    }
    Ok(out)
}

fn random(p: &mut Parser) -> PResult<Option<RandomEffects>> {
    let terms = effects(p)?;
    let mut r = RandomEffects {
        terms,
        subject: Vec::new(),
        covtype: CovType::Vc,
        solution: false,
        grouping: Vec::new(),
    };
    if p.eat(Punct::Or) {
        while !at_end(p) {
            if p.eat_keyword("SUBJECT") {
                r.subject = in_parens(p, starred)?;
            } else if p.eat_keyword("COVTYPE") {
                r.covtype = covtype(p, false)?;
            } else if p.eat_keyword("SOLUTION") {
                r.solution = true;
            } else {
                return Err(p.unexpected(&["SUBJECT", "COVTYPE", "SOLUTION"]));
            }
        }
    }
    Ok((!r.terms.is_empty()).then_some(r))
}

fn repeated(p: &mut Parser) -> PResult<Option<Repeated>> {
    if at_end(p) {
        return Ok(None);
    }
    let variables = starred(p)?;
    let mut r = Repeated {
        variables,
        subject: Vec::new(),
        covtype: CovType::Diag,
        coords: Vec::new(),
        kronecker: Vec::new(),
        grouping: Vec::new(),
    };
    if !p.eat(Punct::Or) && !at_end(p) {
        return Err(p.unexpected(&["'|'"]));
    }
    while !at_end(p) {
        if p.eat_keyword("SUBJECT") {
            r.subject = in_parens(p, starred)?;
        } else if p.eat_keyword("COVTYPE") {
            // VC stays VC here; the engine runs it as DIAG and says so
            r.covtype = covtype(p, true)?;
        } else if p.eat_keyword("SPCOORDS") {
            r.coords = in_parens(p, coordinates)?;
        } else if p.eat_keyword("KRONECKER") {
            r.kronecker = in_parens(p, starred)?;
        } else {
            return Err(p.unexpected(&["SUBJECT", "COVTYPE", "SPCOORDS", "KRONECKER"]));
        }
    }
    let same = |a: &String, b: &String| a.eq_ignore_ascii_case(b);
    if r.covtype.is_kronecker() {
        if r.kronecker.is_empty() {
            return Err(SyntaxError::new(
                p.span(),
                format!(
                    "COVTYPE({}) needs KRONECKER with the variables of its first, unstructured factor",
                    r.covtype.keyword()
                ),
            ));
        }
        if r.kronecker.len() == r.variables.len()
            && r.kronecker
                .iter()
                .all(|k| r.variables.iter().any(|v| same(k, v)))
        {
            return Err(SyntaxError::new(
                p.span(),
                "KRONECKER needs a list other than the repeated variables; the two lists may share some variables",
            ));
        }
    } else if !r.kronecker.is_empty() {
        let names: Vec<&str> = KRONECKER.iter().map(|(n, _)| *n).collect();
        return Err(SyntaxError::new(
            p.span(),
            format!(
                "KRONECKER belongs to the Kronecker structures {}, not to COVTYPE({})",
                names.join(", "),
                r.covtype.keyword()
            ),
        ));
    }
    if r.covtype.is_spatial() && r.coords.is_empty() {
        return Err(SyntaxError::new(
            p.span(),
            format!(
                "COVTYPE({}) needs SPCOORDS with the variables that place each measurement",
                r.covtype.keyword()
            ),
        ));
    }
    if r.subject.is_empty() {
        return Err(SyntaxError::new(
            p.span(),
            "REPEATED needs SUBJECT to say which cases belong to one subject",
        ));
    }
    if let Some(v) = r
        .variables
        .iter()
        .chain(&r.kronecker)
        .find(|v| r.subject.iter().any(|s| s.eq_ignore_ascii_case(v)))
    {
        return Err(SyntaxError::new(
            p.span(),
            format!("{v} cannot be both a repeated variable and a subject variable"),
        ));
    }
    Ok(Some(r))
}

pub(crate) fn mixed(p: &mut Parser) -> PResult<Command> {
    let dependent = p.name("the dependent variable")?;
    let factors = if p.eat_word("BY") {
        list_until(p, &["WITH"])?
    } else {
        Vec::new()
    };
    let covariates = if p.eat_word("WITH") {
        p.var_list()?
    } else {
        Vec::new()
    };
    let off = Convergence {
        value: 0.0,
        relative: false,
    };
    let mut m = Mixed {
        dependent,
        factors,
        covariates,
        fixed: Vec::new(),
        intercept: true,
        sstype: 3,
        ml: false,
        include: false,
        cin: 95.0,
        mxiter: 100,
        mxstep: 10,
        scoring: 1,
        singular: 1e-12,
        pconverge: Convergence {
            value: 1e-6,
            relative: false,
        },
        lconverge: off,
        hconverge: off,
        df_method: DfMethod::Satterthwaite,
        print: MixedPrint::default(),
        random: Vec::new(),
        repeated: None,
        regwgt: None,
        save: Vec::new(),
        emmeans: Vec::new(),
        tests: Vec::new(),
    };
    while p.eat(Punct::Slash) {
        if p.eat_keyword("FIXED") {
            p.eat(Punct::Eq);
            m.fixed = effects(p)?;
            m.intercept = true;
            m.sstype = 3;
            if p.eat(Punct::Or) {
                while !at_end(p) {
                    if p.eat_keyword("NOINT") {
                        m.intercept = false;
                    } else if p.eat_keyword("SSTYPE") {
                        let start = p.pos;
                        match in_parens(p, |p| Ok(p.number()))? {
                            Some(3.0) => m.sstype = 3,
                            Some(1.0) => m.sstype = 1,
                            _ => {
                                return Err(SyntaxError::new(
                                    p.span_from(start),
                                    "SSTYPE is 1 or 3",
                                ));
                            }
                        }
                    } else {
                        return Err(p.unexpected(&["NOINT", "SSTYPE"]));
                    }
                }
            }
        } else if p.eat_keyword("RANDOM") {
            p.eat(Punct::Eq);
            if let Some(r) = random(p)? {
                // the same effects with the same subjects: the later one wins
                m.random.retain(|old| {
                    let same = |a: &[String], b: &[String]| {
                        a.len() == b.len()
                            && a.iter().zip(b).all(|(x, y)| x.eq_ignore_ascii_case(y))
                    };
                    !(same(&old.subject, &r.subject)
                        && old.terms.len() == r.terms.len()
                        && old
                            .terms
                            .iter()
                            .zip(&r.terms)
                            .all(|(a, b)| a.label.eq_ignore_ascii_case(&b.label)))
                });
                m.random.push(r);
            }
        } else if p.eat_keyword("REPEATED") {
            p.eat(Punct::Eq);
            if let Some(r) = repeated(p)? {
                m.repeated = Some(r);
            }
        } else if p.eat_keyword("METHOD") {
            p.eat(Punct::Eq);
            if p.eat_keyword("ML") {
                m.ml = true;
            } else if p.eat_keyword("REML") {
                m.ml = false;
            } else if !at_end(p) {
                return Err(p.unexpected(&["ML", "REML"]));
            }
        } else if p.eat_keyword("MISSING") {
            p.eat(Punct::Eq);
            if p.eat_keyword("INCLUDE") {
                m.include = true;
            } else if p.eat_keyword("EXCLUDE") {
                m.include = false;
            } else if !at_end(p) {
                return Err(p.unexpected(&["EXCLUDE", "INCLUDE"]));
            }
        } else if p.eat_keyword("CRITERIA") {
            p.eat(Punct::Eq);
            criteria(p, &mut m)?;
        } else if p.eat_keyword("PRINT") {
            p.eat(Punct::Eq);
            m.print = print(p)?;
        } else if p.eat_keyword("SAVE") {
            p.eat(Punct::Eq);
            m.save = save(p)?;
        } else if p.eat_keyword("REGWGT") {
            p.eat(Punct::Eq);
            if !at_end(p) {
                m.regwgt = Some(p.name("a variable name")?);
            }
        } else if p.eat_keyword("EMMEANS") {
            push_emmeans(&mut m.emmeans, emmeans(p, true)?);
        } else if p.eat_keyword("TEST") {
            m.tests.push(custom_test(p, true)?);
        } else {
            return Err(p.subcommand_error("MIXED", &[]));
        }
        if !at_end(p) {
            return Err(p.unexpected(&["'/'", "end of command"]));
        }
    }
    p.finish(&["'/'"])?;
    Ok(Command::Mixed(Box::new(m)))
}
