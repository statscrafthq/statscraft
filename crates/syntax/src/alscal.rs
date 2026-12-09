//! Parser of ALSCAL (multidimensional scaling by alternating least squares on squared
//! distances).
//!
//! Rules from the Command Syntax Reference:
//! - VARIABLES=varlist is required unless MATRIX=IN reads a matrix: the columns of one or more
//!   square matrices, one row per case. INPUT=ROWS(ALL | n) gives the rows per matrix.
//! - SHAPE=SYMMETRIC (default; the triangle below the diagonal), ASYMMETRIC or RECTANGULAR.
//! - LEVEL=ORDINAL (default) [(UNTIE SIMILAR)], INTERVAL[(1..4)], RATIO[(1..4)] or NOMINAL.
//! - CONDITION=MATRIX (default), ROW or UNCONDITIONAL. MODEL (alias METHOD)=EUCLID (default),
//!   INDSCAL, ASCAL, AINDS or GEMSCAL.
//! - CRITERIA: NEGATIVE, CUTOFF(0), CONVERGE(.001), ITER(30), STRESSMIN(.005), NOULB,
//!   DIMENS(2 | min,max) from 1 (EUCLID only) or 2 to 6, DIRECTIONS(n), CONSTRAIN, TIESTORE(n).
//! - PRINT=DATA HEADER; PLOT[=DEFAULT | ALL], no plots without the subcommand.
//! - OUTFILE=file; MATRIX=IN(file | dataset | *).

use crate::ast::{Command, VarItem};
use crate::cluster::matrix_source;
use crate::error::SyntaxError;
use crate::lexer::{Punct, TokenKind};
use crate::parser::{PResult, Parser};
use crate::procedures::at_end;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlscalLevel {
    Ordinal {
        untie: bool,
        similar: bool,
    },
    /// The degree of the polynomial.
    Interval(usize),
    Ratio(usize),
    Nominal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Alscal {
    pub variables: Vec<VarItem>,
    /// INPUT=ROWS(n); None for ALL.
    pub rows: Option<usize>,
    pub level: AlscalLevel,
    pub unconditional: bool,
    /// CONDITION=ROW: only the numbers of one row are comparable.
    pub row: bool,
    /// SHAPE=ASYMMETRIC: both triangles of every matrix are data.
    pub asymmetric: bool,
    /// SHAPE=RECTANGULAR: rows and columns are two sets of stimuli (unfolding).
    pub rectangular: bool,
    /// MODEL=INDSCAL.
    pub indscal: bool,
    /// MODEL=ASCAL or AINDS: every stimulus has weights of the dimensions of its own.
    pub stimulus_weights: bool,
    /// MODEL=GEMSCAL: every matrix has weights of directions of its own in the group space.
    pub gemscal: bool,
    /// DIRECTIONS(n) of GEMSCAL; None is as many as the dimensions.
    pub directions: Option<usize>,
    pub negative: bool,
    pub cutoff: f64,
    pub converge: f64,
    pub iterations: usize,
    pub stress_min: f64,
    pub dimensions: (usize, usize),
    pub print_data: bool,
    pub print_header: bool,
    /// None: no plots; Some(false): the default plots; Some(true): ALL.
    pub plot: Option<bool>,
    pub outfile: Option<String>,
    pub matrix_in: Option<Option<String>>,
    /// `/FILE`: the configuration and weights file the iterations start from.
    pub file: Option<AlscalFile>,
    /// CRITERIA keywords that are read but change nothing here (NOULB, CONSTRAIN), for a warning.
    pub no_effect: Vec<String>,
}

/// `/FILE=file [CONFIG | ROWCONF] [SUBJWGHT]`: what is read from the configuration/weights file.
#[derive(Debug, Clone, PartialEq)]
pub struct AlscalFile {
    pub name: String,
    /// The stimulus coordinates (TYPE_ CON or ROW) start the iterations.
    pub config: bool,
    /// The subject weights (TYPE_ SUB) start the weights of MODEL=INDSCAL.
    pub weights: bool,
    /// The stimulus weights (TYPE_ STI) start the stimulus weights of MODEL=ASCAL or AINDS.
    pub stimuli: bool,
    /// What to read was listed; if not, the model's default: the configuration and, for
    /// INDSCAL, the subject weights.
    pub listed: bool,
    /// (FIXED) on CONFIG or ROWCONF: the stimulus coordinates (the rows of a rectangular
    /// matrix) are not moved.
    pub fixed_config: bool,
    /// (FIXED) on COLCONF: the coordinates of the columns are not moved.
    pub fixed_columns: bool,
    /// (FIXED) on SUBJWGHT: the subject weights are not changed.
    pub fixed_weights: bool,
    /// (FIXED) on STIMWGHT: the stimulus weights are not changed.
    pub fixed_stimuli: bool,
}

fn number_in_parens(p: &mut Parser, what: &str) -> PResult<f64> {
    p.expect(Punct::LParen)?;
    let Some(v) = p.number() else {
        return Err(p.unexpected(&[what]));
    };
    p.expect(Punct::RParen)?;
    Ok(v)
}

fn whole(p: &mut Parser, what: &str, low: usize, high: usize) -> PResult<usize> {
    let start = p.pos;
    match p.number() {
        Some(n) if n.fract() == 0.0 && n >= low as f64 && n <= high as f64 => Ok(n as usize),
        Some(n) => Err(SyntaxError::new(
            p.span_from(start),
            format!("{what} must be a whole number from {low} to {high}, got {n}"),
        )),
        None => Err(p.unexpected(&[what])),
    }
}

pub(crate) fn alscal(p: &mut Parser) -> PResult<Command> {
    let mut colconf = false;
    let mut stimwght = false;
    let mut command = Alscal {
        variables: Vec::new(),
        rows: None,
        level: AlscalLevel::Ordinal {
            untie: false,
            similar: false,
        },
        unconditional: false,
        row: false,
        asymmetric: false,
        rectangular: false,
        indscal: false,
        stimulus_weights: false,
        gemscal: false,
        directions: None,
        negative: false,
        cutoff: 0.0,
        converge: 0.001,
        iterations: 30,
        stress_min: 0.005,
        dimensions: (2, 2),
        print_data: false,
        print_header: false,
        plot: None,
        outfile: None,
        matrix_in: None,
        file: None,
        no_effect: Vec::new(),
    };
    let mut first = true;
    loop {
        if !first && !p.eat(Punct::Slash) {
            break;
        }
        if p.peek().is_none() {
            break;
        }
        // the first subcommand comes without a slash
        if first && p.at(Punct::Slash) {
            p.pos += 1;
        }
        first = false;
        if p.eat_keyword("VARIABLES") {
            p.eat(Punct::Eq);
            command.variables = p.var_list()?;
        } else if p.eat_keyword("INPUT") {
            p.eat(Punct::Eq);
            if p.eat_keyword("ROWS") && p.eat(Punct::LParen) {
                if !p.eat_word("ALL") {
                    command.rows = Some(whole(p, "the number of rows", 4, usize::MAX)?);
                }
                p.expect(Punct::RParen)?;
            }
        } else if p.eat_keyword("SHAPE") {
            p.eat(Punct::Eq);
            (command.asymmetric, command.rectangular) = (false, false);
            if p.eat_keyword("ASYMMETRIC") {
                command.asymmetric = true;
            } else if p.eat_keyword("RECTANGULAR") {
                command.rectangular = true;
            } else if !p.eat_keyword("SYMMETRIC") {
                return Err(p.unexpected(&["SYMMETRIC", "ASYMMETRIC", "RECTANGULAR"]));
            }
        } else if p.eat_keyword("LEVEL") {
            p.eat(Punct::Eq);
            command.level = if p.eat_keyword("ORDINAL") {
                let (mut untie, mut similar) = (false, false);
                if p.eat(Punct::LParen) {
                    while !p.eat(Punct::RParen) {
                        if p.eat_keyword("UNTIE") {
                            untie = true;
                        } else if p.eat_keyword("SIMILAR") {
                            similar = true;
                        } else {
                            return Err(p.unexpected(&["UNTIE", "SIMILAR", "')'"]));
                        }
                        p.eat(Punct::Comma);
                    }
                }
                AlscalLevel::Ordinal { untie, similar }
            } else if p.eat_keyword("INTERVAL") || p.at_keyword("RATIO") {
                let interval = !p.eat_keyword("RATIO");
                let degree = match p.eat(Punct::LParen) {
                    true => {
                        let n = whole(p, "the degree", 1, 4)?;
                        p.expect(Punct::RParen)?;
                        n
                    }
                    false => 1,
                };
                match interval {
                    true => AlscalLevel::Interval(degree),
                    false => AlscalLevel::Ratio(degree),
                }
            } else if p.eat_keyword("NOMINAL") {
                AlscalLevel::Nominal
            } else {
                return Err(p.unexpected(&["ORDINAL", "INTERVAL", "RATIO", "NOMINAL"]));
            };
        } else if p.eat_keyword("CONDITION") {
            p.eat(Punct::Eq);
            command.row = false;
            command.unconditional = if p.eat_keyword("MATRIX") {
                false
            } else if p.eat_keyword("UNCONDITIONAL") {
                true
            } else if p.eat_keyword("ROW") {
                command.row = true;
                false
            } else {
                return Err(p.unexpected(&["MATRIX", "ROW", "UNCONDITIONAL"]));
            };
        } else if p.eat_keyword("MODEL") || p.eat_keyword("METHOD") {
            p.eat(Punct::Eq);
            command.stimulus_weights = false;
            command.gemscal = false;
            command.indscal = if p.eat_keyword("EUCLID") {
                false
            } else if p.eat_keyword("INDSCAL") {
                true
            } else if p.eat_keyword("ASCAL") {
                command.stimulus_weights = true;
                false
            } else if p.eat_keyword("AINDS") {
                command.stimulus_weights = true;
                true
            } else if p.eat_keyword("GEMSCAL") {
                command.gemscal = true;
                false
            } else {
                return Err(p.unexpected(&["EUCLID", "INDSCAL", "ASCAL", "AINDS", "GEMSCAL"]));
            };
        } else if p.eat_keyword("CRITERIA") {
            p.eat(Punct::Eq);
            while !at_end(p) {
                if p.eat_keyword("NEGATIVE") {
                    command.negative = true;
                } else if p.eat_keyword("CUTOFF") {
                    command.cutoff = number_in_parens(p, "a cutoff")?;
                } else if p.eat_keyword("CONVERGE") {
                    let at = p.pos;
                    command.converge = number_in_parens(p, "a convergence criterion")?;
                    if command.converge < 0.0 {
                        return Err(SyntaxError::new(
                            p.span_from(at),
                            "CONVERGE cannot be negative",
                        ));
                    }
                } else if p.eat_keyword("ITER") {
                    p.expect(Punct::LParen)?;
                    command.iterations = whole(p, "the number of iterations", 1, usize::MAX)?;
                    p.expect(Punct::RParen)?;
                } else if p.eat_keyword("STRESSMIN") {
                    let at = p.pos;
                    command.stress_min = number_in_parens(p, "the smallest S-stress")?;
                    if !(0.0..=1.0).contains(&command.stress_min) {
                        return Err(SyntaxError::new(
                            p.span_from(at),
                            "STRESSMIN must be from 0 to 1",
                        ));
                    }
                } else if p.eat_keyword("NOULB") {
                    command.no_effect.push("NOULB".into());
                } else if p.eat_keyword("CONSTRAIN") {
                    command.no_effect.push("CONSTRAIN".into());
                } else if p.eat_keyword("DIMENS") {
                    p.expect(Punct::LParen)?;
                    let start = p.pos;
                    let min = whole(p, "the number of dimensions", 1, 6)?;
                    p.eat(Punct::Comma);
                    let max = match p.at(Punct::RParen) {
                        true => min,
                        false => whole(p, "the number of dimensions", 1, 6)?,
                    };
                    if min > max {
                        return Err(SyntaxError::new(
                            p.span_from(start),
                            format!(
                                "the smallest number of dimensions {min} is above the largest {max}"
                            ),
                        ));
                    }
                    p.expect(Punct::RParen)?;
                    command.dimensions = (min, max);
                } else if p.eat_keyword("DIRECTIONS") {
                    let at = p.pos;
                    let n = number_in_parens(p, "the number of directions")?;
                    if n < 1.0 || n.fract() != 0.0 || n > 6.0 {
                        return Err(SyntaxError::new(
                            p.span_from(at),
                            "DIRECTIONS takes a whole number from 1 to 6",
                        ));
                    }
                    command.directions = Some(n as usize);
                } else if p.eat_keyword("TIESTORE") {
                    // ties need no storage here
                    number_in_parens(p, "a number")?;
                } else {
                    return Err(p.unexpected(&[
                        "NEGATIVE",
                        "CUTOFF",
                        "CONVERGE",
                        "ITER",
                        "STRESSMIN",
                        "NOULB",
                        "DIMENS",
                        "DIRECTIONS",
                        "CONSTRAIN",
                        "TIESTORE",
                    ]));
                }
                p.eat(Punct::Comma);
            }
        } else if p.eat_keyword("PRINT") {
            p.eat(Punct::Eq);
            while !at_end(p) {
                if p.eat_keyword("DATA") {
                    command.print_data = true;
                } else if p.eat_keyword("HEADER") {
                    command.print_header = true;
                } else {
                    return Err(p.unexpected(&["DATA", "HEADER"]));
                }
                p.eat(Punct::Comma);
            }
        } else if p.eat_keyword("PLOT") {
            p.eat(Punct::Eq);
            let mut all = false;
            while !at_end(p) {
                if p.eat_keyword("ALL") {
                    all = true;
                } else if !p.eat_keyword("DEFAULT") {
                    return Err(p.unexpected(&["DEFAULT", "ALL"]));
                }
                p.eat(Punct::Comma);
            }
            command.plot = Some(all);
        } else if p.eat_keyword("OUTFILE") {
            p.eat(Punct::Eq);
            command.outfile = Some(crate::files::dataset_or_file(p)?);
        } else if p.eat_keyword("MATRIX") {
            p.eat(Punct::Eq);
            if !p.eat_keyword("IN") {
                return Err(p.unexpected(&["IN"]));
            }
            command.matrix_in = Some(matrix_source(p)?);
        } else if p.eat_keyword("FILE") {
            p.eat(Punct::Eq);
            let name = crate::files::dataset_or_file(p)?;
            let (mut config, mut weights, mut given) = (false, false, false);
            let mut fixed = [false; 4];
            colconf = false;
            stimwght = false;
            while !at_end(p) {
                let kind;
                if p.eat_keyword("CONFIG") || p.eat_keyword("ROWCONF") {
                    config = true;
                    kind = 0;
                } else if p.eat_keyword("COLCONF") {
                    config = true;
                    colconf = true;
                    kind = 1;
                } else if p.eat_keyword("SUBJWGHT") {
                    weights = true;
                    kind = 2;
                } else if p.eat_keyword("STIMWGHT") {
                    stimwght = true;
                    kind = 3;
                } else {
                    return Err(
                        p.unexpected(&["CONFIG", "ROWCONF", "COLCONF", "SUBJWGHT", "STIMWGHT"])
                    );
                }
                given = true;
                if p.eat(Punct::LParen) {
                    if p.eat_keyword("FIXED") {
                        fixed[kind] = true;
                    } else if !p.eat_keyword("INITIAL") {
                        return Err(p.unexpected(&["INITIAL", "FIXED"]));
                    }
                    p.expect(Punct::RParen)?;
                }
                p.eat(Punct::Comma);
            }
            command.file = Some(AlscalFile {
                name,
                config: config || !given,
                weights,
                stimuli: stimwght,
                listed: given,
                fixed_config: fixed[0],
                fixed_columns: fixed[1],
                fixed_weights: fixed[2],
                fixed_stimuli: fixed[3],
            });
        } else if matches!(p.peek(), Some(TokenKind::Word(_))) {
            return Err(p.subcommand_error("ALSCAL", &[]));
        } else {
            return Err(p.unexpected(&["VARIABLES"]));
        }
        if !at_end(p) {
            return Err(p.unexpected(&["'/'", "end of command"]));
        }
    }
    p.finish(&["'/'"])?;
    if command.variables.is_empty() && command.matrix_in.is_none() {
        return Err(SyntaxError::new(
            p.span(),
            "ALSCAL needs VARIABLES unless MATRIX=IN reads a proximity matrix",
        ));
    }
    if command.row && !command.asymmetric && !command.rectangular {
        return Err(SyntaxError::new(
            p.span(),
            "CONDITION=ROW needs SHAPE=ASYMMETRIC or RECTANGULAR: a symmetric matrix has no rows of its own",
        ));
    }
    if command.rectangular && command.matrix_in.is_some() {
        return Err(SyntaxError::new(
            p.span(),
            "SHAPE=RECTANGULAR reads the cases of the active dataset; MATRIX=IN holds square proximities",
        ));
    }
    if colconf && !command.rectangular {
        return Err(SyntaxError::new(
            p.span(),
            "COLCONF of FILE needs SHAPE=RECTANGULAR: only then are there columns of stimuli of their own",
        ));
    }
    if command.indscal && !command.stimulus_weights && command.dimensions.0 < 2 {
        return Err(SyntaxError::new(
            p.span(),
            "MODEL=INDSCAL needs at least 2 dimensions",
        ));
    }
    if command.gemscal {
        let problem = if command.dimensions.0 < 2 {
            Some("MODEL=GEMSCAL needs at least 2 dimensions")
        } else if command.directions.is_some_and(|q| q > command.dimensions.1) {
            Some("DIRECTIONS cannot exceed the number of dimensions")
        } else {
            None
        };
        if let Some(problem) = problem {
            return Err(SyntaxError::new(p.span(), problem));
        }
    }
    if command.stimulus_weights {
        let model = if command.indscal { "AINDS" } else { "ASCAL" };
        let problem = if !command.asymmetric {
            Some("needs SHAPE=ASYMMETRIC")
        } else if command.dimensions.0 < 2 {
            Some("needs at least 2 dimensions")
        } else if command.row {
            Some("cannot be used with CONDITION=ROW")
        } else {
            None
        };
        if let Some(problem) = problem {
            return Err(SyntaxError::new(
                p.span(),
                format!("MODEL={model} {problem}"),
            ));
        }
    }
    if let Some(file) = &command.file {
        let problem = if file.fixed_weights && command.gemscal {
            Some("FIXED subject weights are not supported with MODEL=GEMSCAL")
        } else if file.fixed_weights && !command.indscal {
            Some("SUBJWGHT(FIXED) needs MODEL=INDSCAL or AINDS")
        } else if file.fixed_stimuli && !command.stimulus_weights {
            Some("STIMWGHT(FIXED) needs MODEL=ASCAL or AINDS")
        } else if file.fixed_columns && !command.rectangular {
            Some("COLCONF(FIXED) needs SHAPE=RECTANGULAR")
        } else {
            None
        };
        if let Some(problem) = problem {
            return Err(SyntaxError::new(p.span(), problem));
        }
    }
    if stimwght && !command.stimulus_weights {
        return Err(SyntaxError::new(
            p.span(),
            "STIMWGHT of FILE is used by MODEL=ASCAL and AINDS only",
        ));
    }
    Ok(Command::Alscal(Box::new(command)))
}
