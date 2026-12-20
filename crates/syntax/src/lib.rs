//! The command language: splitting source text into commands and parsing them into an AST.
//!
//! Rules of the language as implemented here (interactive syntax mode):
//!
//! - A command ends with a period that is the last token on a line, at a blank line, or at
//!   the end of input. Only whitespace and `/* */` comments may follow the period, and a
//!   period inside an unclosed `/*` comment does not count.
//! - `* text.` and `COMMENT text.` are comment commands. They run to their terminator, which
//!   is a period as the very last character of a line, or a blank line. They are dropped.
//! - Number tokens are unsigned and `-` is always its own token. Expressions parse it as an
//!   operator; places that take a literal value (value labels, missing values, recode)
//!   accept one `-` directly before a number.
//! - Command names and keywords may be shortened to three or more letters when unambiguous.
//!   Reserved words (AND, OR, NOT, EQ, NE, LT, LE, GT, GE, TO, ALL, BY, WITH) may not.
//! - Names are kept as written; comparing them case-insensitively is the caller's job.

mod adp;
mod agreement;
mod aim;
mod alscal;
mod anova;
mod ast;
mod bayes;
mod bootstrap;
mod catpca;
mod catreg;
mod cluster;
mod codebook;
mod commands;
mod complex_samples;
mod conjoint;
mod correspondence;
mod coxreg;
mod ctables;
mod data_commands;
mod data_list;
mod datacheck;
mod dictionary;
mod discriminant;
mod encoding;
mod error;
mod examine;
mod example_output;
mod expr;
mod factor;
mod files;
mod fit;
mod frequencies;
mod genlin;
mod genlinmixed;
mod get_data;
mod ggraph;
mod glm;
mod graph;
mod igraph;
mod input_program;
mod knn;
mod legacy_scaling;
mod lexer;
mod logistic;
mod loglin;
mod loglinear;
mod loops;
mod macros;
mod manova;
mod matrix;
mod matrix_data;
mod matrix_io;
mod mconvert;
mod mixed;
mod mrsets;
mod mult_response;
mod multiple_correspondence;
mod multiple_imputation;
mod mva;
mod naivebayes;
mod neural;
mod nlr;
mod nomreg;
mod npar;
mod nptests;
mod olap_cubes;
mod oms;
mod optimal_binning;
mod optimal_scaling;
mod output;
mod output_docs;
mod output_modify;
mod parser;
mod pls;
mod plum;
mod portable;
mod power;
mod pplot;
mod prefscal;
mod preprocess;
mod procedures;
mod proportions;
mod proximities;
mod proxscal;
mod quantile_regression;
mod rank;
mod ratio_statistics;
mod regression;
mod regression_more;
mod reliability;
mod report;
mod response_rate;
mod restructure;
mod roc_analysis;
mod save_codepage;
mod save_translate;
mod selection;
mod session_commands;
mod shift_values;
mod simulation;
mod spchart;
mod split;
#[cfg(test)]
mod split_shortcuts_tests;
mod stats;
mod summarize;
mod survival;
mod table;
#[cfg(test)]
mod test_util;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_adp;
#[cfg(test)]
mod tests_agreement;
#[cfg(test)]
mod tests_aim;
#[cfg(test)]
mod tests_bayes;
#[cfg(test)]
mod tests_catreg;
#[cfg(test)]
mod tests_complex_samples;
#[cfg(test)]
mod tests_coxreg;
#[cfg(test)]
mod tests_ctables;
#[cfg(test)]
mod tests_data;
#[cfg(test)]
mod tests_data_list;
#[cfg(test)]
mod tests_factor;
#[cfg(test)]
mod tests_genlin;
#[cfg(test)]
mod tests_genlinmixed;
#[cfg(test)]
mod tests_ggraph;
#[cfg(test)]
mod tests_glm;
#[cfg(test)]
mod tests_graph;
#[cfg(test)]
mod tests_igraph;
#[cfg(test)]
mod tests_input_program;
#[cfg(test)]
mod tests_knn;
#[cfg(test)]
mod tests_loglin;
#[cfg(test)]
mod tests_loglinear;
#[cfg(test)]
mod tests_loops;
#[cfg(test)]
mod tests_matrix;
#[cfg(test)]
mod tests_mixed;
#[cfg(test)]
mod tests_models;
#[cfg(test)]
mod tests_multiple_imputation;
#[cfg(test)]
mod tests_multivariate;
#[cfg(test)]
mod tests_mva;
#[cfg(test)]
mod tests_neural;
#[cfg(test)]
mod tests_nlr;
#[cfg(test)]
mod tests_nomreg;
#[cfg(test)]
mod tests_npar;
#[cfg(test)]
mod tests_nptests;
#[cfg(test)]
mod tests_optimal_binning;
#[cfg(test)]
mod tests_output;
#[cfg(test)]
mod tests_pls;
#[cfg(test)]
mod tests_power;
#[cfg(test)]
mod tests_pplot;
#[cfg(test)]
mod tests_preprocess;
#[cfg(test)]
mod tests_procedures;
#[cfg(test)]
mod tests_regression_more;
#[cfg(test)]
mod tests_report;
#[cfg(test)]
mod tests_restructure;
#[cfg(test)]
mod tests_roc_analysis;
#[cfg(test)]
mod tests_session;
#[cfg(test)]
mod tests_simulation;
#[cfg(test)]
mod tests_spchart;
#[cfg(test)]
mod tests_survival;
#[cfg(test)]
mod tests_timeseries;
#[cfg(test)]
mod tests_twostep;
#[cfg(test)]
mod tests_varcomp;
#[cfg(test)]
mod tests_xgraph;
mod timeseries;
mod tree;
mod ts_models;
mod ts_more;
mod tsmodel;
mod twostep;
mod varcomp;
mod xgraph;

pub use adp::{Adp, AdpDuration, AdpLevels, AdpRescale};
pub use agreement::{FleissKappa, KappaTabulation, WeightedKappa};
pub use aim::{Aim, AimImportance, MeasurementLevel, Ranking, Selectpred};
pub use alscal::{Alscal, AlscalFile, AlscalLevel};
pub use anova::{Anova, AnovaList, AnovaMethod, CovariateOrder};
pub use ast::*;
pub use bayes::{
    Bayes, BayesAnalysis, BayesAnova, BayesCorrelation, BayesCriteria, BayesData,
    BayesDistribution, BayesIndependent, BayesLoglinear, BayesOneSample, BayesPair,
    BayesRegression, BayesRelated, BayesRepeated, CountModel, FTest, FixedMargin, GPrior,
    GroupSelect, GroupVariancePrior, IndependentFactor, LinearPrior, MeanTest, NormalPrior,
    PredictStat, RegressionPlot, Success, TablePrior, VariancePrior,
};
pub use bootstrap::{Bootstrap, ResidualSampling};
pub use catpca::{
    Catpca, CatpcaBootstrap, CatpcaPlot, CatpcaPlots, CatpcaPrint, CatpcaVariable, EllipseAreaSave,
    EllipseLimit, EllipseSettings, ScalingLevel,
};
pub use catreg::{
    Catreg, CatregInitial, CatregPenalty, CatregPlot, CatregPrint, CatregResample, PenaltyRange,
};
pub use cluster::{BinaryMeasure, Cluster, ClusterPlot, Linkage, Proximity};
pub use codebook::{
    Codebook, CodebookFile, CodebookInfo, CodebookItem, CodebookOrder, CodebookStatistic,
};
pub use complex_samples::{
    CsCells, CsContrast, CsControl, CsCox, CsCoxBaseline, CsCoxCi, CsCoxOutfile, CsCoxPattern,
    CsCoxPlot, CsCoxPrint, CsCoxSave, CsCriteria, CsCustom, CsEmmeans, CsEstimator, CsIntercept,
    CsMethod, CsModel, CsModelPrint, CsModelSave, CsModelStatistics, CsMos, CsNonparallel,
    CsOddsRatios, CsOrdinal, CsOutfile, CsPadjust, CsRate, CsRatio, CsReference, CsSampling,
    CsStage, CsStageVars, CsStatistics, CsSubpop, CsTestType, CsTests, Csdescriptives, Csplan,
    CsplanMode, Csselect, Cstabulate,
};
pub use complex_samples::{CsCoxAssumptions, CsCoxTimeFunction};
pub use conjoint::{
    CardFormat, Conjoint, ConjointFactor, ConjointModel, ConjointPrint, Direction, Orthoplan,
    PlanFactor, PlanLevel, Plancards, ResponseKind,
};
pub use correspondence::{
    Correspondence, CorrespondenceMeasure, CorrespondenceNormalization, CorrespondencePlot,
    CorrespondencePrint, CorrespondenceStandardize, CorrespondenceTable, PlotLabels,
};
pub use coxreg::{Coxreg, CoxregCriteria, CoxregPattern, CoxregPlot, CoxregPrint, CoxregTemp};
pub use ctables::{
    Adjust, AxisExpr, AxisVariable, Categories, CategoryItem, CategoryOrder, CompareKind,
    CompareStyle, Comparetest, Ctables, CtablesTable, EmptyCells, Estimate, LabelsMoved,
    PcomputeExpr, PcomputeOp, PercentBase, PercentOf, Pproperties, Sigtest, Statistic, Summary,
    SummaryFunction, VlabelsDisplay, quoted_range,
};
pub use data_list::numbered_names;
pub use datacheck::{
    CompareDatasets, CompareOutput, CompareProperty, EmptyScope, RuleItem, ValidateSave,
    Validatedata, VarChecks,
};
pub use discriminant::{
    ClassifyCases, Discriminant, DiscriminantAnalysis, DiscriminantMethod, DiscriminantPlots,
    DiscriminantRotate, DiscriminantSave, DiscriminantStatistics, Priors,
};
pub use encoding::{
    TextDecoder, decode_syntax, decode_text, decode_text_owned, encoding_for, has_other_mark,
    legacy_encoding, plain_utf8,
};
pub use error::{Span, SyntaxError};
pub use example_output::example_output;
pub use factor::{
    ClusterMethod, ClusterSave, Extraction, Factor, FactorCriteria, FactorMatrixOut, FactorMissing,
    FactorPlot, FactorPrint, FactorSave, MatrixKind, QuickCluster, Rotation, ScoreMethod,
};
pub use fit::{Fit, FitFreedom};
pub use genlin::{
    Genlin, GenlinAdjust, GenlinContrast, GenlinCorrelation, GenlinCriteria, GenlinDistribution,
    GenlinEmmeans, GenlinInitial, GenlinLink, GenlinMethod, GenlinOffset, GenlinOrder,
    GenlinOutfile, GenlinPrint, GenlinReference, GenlinRepeated, GenlinResponse, GenlinSave,
    GenlinSaveKind, GenlinScale, GenlinTolerance, GenlinTrials, default_link, distribution_keyword,
    link_allowed, link_keyword,
};
pub use genlinmixed::{GenLinMixed, GlmmContrast, GlmmEmmeans, GlmmRandom, GlmmSave};
pub use get_data::holds_password;
pub use ggraph::{
    Bounds, DataFilter, ErrorFn, FilterValue, Ggraph, GplExpr, GplProgram, GplStatement,
    GraphDataset, GraphItem, GraphSpec, GraphStat, ToCases, read_gpl,
};
pub use glm::{
    Adjustment, Contrast, CustomTest, Emmeans, ErrorBar, Glm, GlmOutfile, GlmPlot, GlmPrint,
    GlmTemp, GlmTest, GlmTestError, LMatrix, LRow, MColumn, Profile, RefCat, Term, WsFactor,
};
pub use graph::{
    Graph, GraphChart, GraphData, GraphFunction, GraphInterval, GraphPanel, GraphSummary,
};
pub use igraph::{
    Igraph, IgraphBands, IgraphElement, IgraphFit, IgraphKernel, IgraphOrder, IgraphOrderBy,
    IgraphRefline, IgraphRole, IgraphSpike, IgraphVar,
};
pub use knn::{Knn, KnnFeatureCount, KnnFolds, KnnLevel, KnnNeighbors, KnnPartition, KnnSave};
pub use legacy_scaling::{LegacyChart, LegacyCoding, LegacyLevel, Overals};
pub use lexer::{Punct, Token, TokenKind};
pub use logistic::{
    Logistic, LogisticCasewise, LogisticCriteria, LogisticMethod, LogisticMethodKind,
    LogisticPrint, LogisticSelect, LogisticTemp, Removal, SelectRelation,
};
pub use loglin::{
    Loglinear, LoglinearContrast, LoglinearContrastKind, LoglinearCriteria, LoglinearModel,
    LoglinearPrint,
};
pub use loglinear::{
    CellWeights, Genlog, GenlogCriteria, GenlogPart, GenlogPlot, GenlogPrint, GenlogResiduals,
    GenlogSaveKind, HiloCriteria, HiloDesign, HiloPrint, HiloRange, Hiloglinear,
};
pub use loops::{RepeatItem, command_text, substitute};
pub use macros::MAX_NEST as MAX_MACRO_NEST;
pub use manova::{
    Manova, ManovaAnalysis, ManovaCriterion, ManovaDesign, ManovaDiscrim, ManovaEffect,
    ManovaError, ManovaFactors, ManovaInterval, ManovaItem, ManovaOmeans, ManovaPcomps,
    ManovaPlots, ManovaPmeans, ManovaPower, ManovaPrint, ManovaTerm, ManovaTransform,
    effect_label as manova_effect_label,
};
pub use matrix::{
    CallStatement, DataFormat, ExprKind, Field, Index, Labels, LoopIndex, MExpr, MatrixGet,
    MatrixLoop, MatrixMget, MatrixMsave, MatrixOp, MatrixPrint, MatrixProgram, MatrixRead,
    MatrixSave, MatrixStatement, MatrixWrite, MissingAction, StatementKind, Target,
    matrix_function, matrix_function_names,
};
pub use matrix_data::{MatrixData, MatrixShape, RowType};
pub use matrix_io::MatrixIo;
pub use mconvert::Mconvert;
pub use mixed::{
    Convergence, CovType, DfMethod, Mixed, MixedPrint, MixedTemp, RandomEffects, Repeated,
};
pub use mrsets::{Mrsets, MrsetsGroup};
pub use multiple_correspondence::{McaPlot, McaPlots, McaPrint, MultipleCorrespondence};
pub use multiple_imputation::{ImputeConstraint, ImputeMethod, ImputeRole, MultipleImputation};
pub use mva::{AddType, Mva, MvaEstimate, MvaPattern, MvaTtest};
pub use naivebayes::{Naivebayes, NbSubset, NbTraining};
pub use neural::{
    Activation, NEURAL_PLOT, NEURAL_PRINT, Neural, NeuralArchitecture, NeuralCriteria, Partition,
    Rescale, StoppingRules, Training,
};
pub use nlr::{
    BoundRelation, Cnlr, CnlrCriteria, LinearForm, ModelParameter, Nlr, NlrCriteria, NlrSave,
    ParameterBound,
};
pub use nomreg::{
    Nomreg, NomregBase, NomregCriteria, NomregOrder, NomregPrint, NomregSave, NomregScale,
    NomregStepwise, StepMethod, StepRule,
};
pub use npar::{
    BinomialSplit, GroupTest, KsDistribution, NparTest, NparTests, PairedTest, PartialCorr,
    PartialFormat, PartialList, RelatedTest, RunsCut,
};
pub use nptests::{
    NpBinomial, NpCompare, NpCut, NpIndependent, NpKs, NpOneSample, NpParameters, NpRelated,
    NpRuns, Nptests,
};
pub use olap_cubes::{OlapCubes, OlapDifference, OlapPair};
pub use oms::{Oms, OmsColumns, OmsCondition, OmsDestination, OmsKind, Omsend, Omslog};
pub use optimal_binning::{BinningMethod, OptimalBinning};
pub use optimal_scaling::{Discretize, Impute, McaMissing, McaNormalization, ScalingCommon};
pub use output::{
    DateSpec, DateUnit, FormatItem, Placement, Print, PrintItem, PrintKind, PrintSpace, Xsave,
};
pub use output_docs::{
    ExportTarget, ImageExport, ImageFormat, ImageTone, OutputCommand, OutputExport, OutputOpen,
    OutputSave, SheetLocation, SheetOperation, TextEncoding,
};
pub use output_modify::{
    ApplyTo, CellArea, CellCondition, CommandPick, CompareOp, CompareValue, Dimension, IndexStyle,
    Indexing, Instance, ItemKind, LabelTest, ModifyBlock, ModifyTarget, OutputModify, SortColumn,
    TableCells, letters, roman,
};
pub use pls::{Pls, PlsDependent, PlsLevel, PlsReference};
pub use plum::{Plum, PlumCriteria, PlumLink, PlumPrint, PlumSave};
pub use power::{PairwiseAdjust, Power, PowerKind, PowerPlot, ProportionTest, RankVariance};
pub use pplot::{Pplot, PplotPlot, Roc, TestDistribution};
pub use prefscal::{
    InputCount, Prefscal, PrefscalCondition, PrefscalFile, PrefscalPlot, PrefscalPrint,
    PrefscalStart, PrefscalTransformation, ValueList,
};
pub use preprocess::{FileHandle, MacroState, expand_env};
pub use proportions::{Proportions, ProportionsAnalysis, ProportionsGroups, ProportionsSuccess};
pub use proximities::{Proximities, Standardize};
pub use proxscal::{
    ProxShape, ProxTransformation, Proxscal, ProxscalOutfile, ProxscalPlot, ProxscalPrint,
    ProxscalTable, ProxscalVariables, ScalingModel, ScalingStart, VariableTransformation,
};
pub use quantile_regression::{QrMethod, QrSave, QuantileRegression};
pub use ratio_statistics::{RatioOrder, RatioRequest, RatioStatistics};
pub use regression::{
    Casewise, Criterion, MethodKind, PlotVariable, Regression, RegressionCriteria,
    RegressionDescriptives, RegressionMethod, RegressionMissing, RegressionOutfile,
    RegressionResiduals, RegressionSelect, RegressionStatistics, SelectValue, TempVar,
};
pub use regression_more::{
    CURVE_MODELS, CurveGiven, CurveModel, Curvefit, NaturalResponse, Probit, Wls,
};
pub use reliability::{
    AnovaTest, Icc, IccModel, Reliability, ReliabilityModel, ReliabilitySummary,
};
pub use report::{
    ColumnContents, Composite, CompositeArg, Report, ReportAlign, ReportBreak, ReportColumn,
    ReportFormat, ReportFunction, ReportMissing, ReportOffset, ReportString, ReportSummary,
    StringPart, SummaryFormat, SummaryItem,
};
pub use response_rate::{MaxCount, ResponseRate};
pub use roc_analysis::{RocAnalysis, RocCriteria, RocDesign, RocPlot, RocPrint, RocSelect};
pub use session_commands::{SETTINGS, SettingEffect};
pub use shift_values::ShiftSpec;
pub use simulation::{
    FixedInput, SimDistribution, SimField, SimInput, Simplan, Simrun, StopRule, TargetFilter,
    TargetOptions, is_iterated,
};
pub use spchart::{
    CAPABILITY_SIGMA_STATISTICS, CapSigma, SPCHART_RULES, SPCHART_STATISTICS, Spchart, SpchartData,
    SpchartKind, SpchartNormal, SpchartSize,
};
pub use split::{RawCommand, select_lines, split_commands, split_commands_in, split_commands_with};
pub use summarize::{Summarize, SummarizeList, SummarizeMissing};
pub use survival::{
    Control, Km, KmCompare, KmPlot, KmSave, KmTest, LifePlot, Survival, SurvivalStatus,
    SurvivalWrite, TableSelection,
};
pub use table::{
    CommandSpec, command_name, command_names, command_specs, help, unsupported_commands,
};
pub use timeseries::{
    Correlogram, CorrelogramKind, CreateEquation, NewVar, RmvEquation, RmvFunction, RmvSpan,
    Season, SeriesFunction, TimeSettings, TsetItem, TsetPrint,
};
pub use ts_models::{
    Arima, ArimaApply, ArimaForecast, ArimaLog, Exsmooth, PlotJoin, PlotMark, PlotReference,
    SeasonalFactors, Seasonality, SeriesPlot, Smoothing, Trend, smoothing_model_name,
};
pub use ts_more::{
    Areg, AregMethod, Equation, Spectra, SpectraBy, SpectraItem, SpectraPlot, SpectraSmoothing,
    SpectraWindow, TwoStage,
};
pub use tsmodel::{
    ES_TYPES, EsType, FilterCount, FitMeasure, OUTLIER_TYPES, OutlierType, TsArima, TsMethod,
    TsModelBlock, TsModelFile, TsOutlier, TsOutput, TsSave, TsTransfer, TsTransform, Tsapply,
    Tsmodel,
};
pub use twostep::{AnomalySave, ClusterCount, Detectanomaly, Twostep};
pub use varcomp::{Varcomp, VarcompMethod, VarcompOutfile, VarcompPrint};
pub use xgraph::{
    Xgraph, XgraphAxis, XgraphBinSize, XgraphDim, XgraphDot, XgraphElement, XgraphStat, XgraphY,
};

use parser::Parser;
use table::Resolution;

/// A parsed command with the lines it occupies (1-based, inclusive).
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub command: Command,
    pub first_line: u32,
    pub last_line: u32,
}

/// Parses every command of the source. A bad command adds one error and parsing goes on with
/// the next command, so the result holds all good commands and one error per bad one.
pub fn parse(source: &str) -> (Vec<Parsed>, Vec<SyntaxError>) {
    let mut parsed = Vec::new();
    let mut errors = Vec::new();
    let mut raws = Vec::new();
    for raw in split::split(source, None) {
        match raw {
            Ok(raw) => raws.push(raw),
            Err(error) => errors.push(error),
        }
    }
    for (range, result) in parse_raws(&raws) {
        match result {
            Ok(command) => parsed.push(Parsed {
                command,
                first_line: raws[range.start].first_line,
                last_line: raws[range.end - 1].last_line,
            }),
            Err(error) => errors.push(error),
        }
    }
    (parsed, errors)
}

/// Parses commands in order, each with the range of `raws` it takes. DO REPEAT takes the
/// commands up to its END REPEAT as its body, which is checked here with the first item of
/// every replacement list.
pub fn parse_raws(
    raws: &[RawCommand],
) -> Vec<(std::ops::Range<usize>, Result<Command, SyntaxError>)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < raws.len() {
        if raws[i].name == "MATRIX" {
            let next = parse_matrix(raws, i, &mut out);
            i = next;
            continue;
        }
        if raws[i].name != "DO REPEAT" {
            out.push((i..i + 1, parse_command(&raws[i])));
            i += 1;
            continue;
        }
        let mut depth = 0;
        let mut deepest = 0;
        let end = (i + 1..raws.len()).find(|&j| match raws[j].name.as_str() {
            "DO REPEAT" => {
                depth += 1;
                deepest = deepest.max(depth);
                false
            }
            "END REPEAT" if depth == 0 => true,
            "END REPEAT" => {
                depth -= 1;
                false
            }
            _ => false,
        });
        let Some(end) = end else {
            let start = raws[i].tokens.first().map_or(raws[i].end, |t| t.span);
            let error = SyntaxError::new(start, "DO REPEAT without END REPEAT")
                .hint("end the commands to repeat with END REPEAT");
            out.push((i..i + 1, Err(error)));
            i += 1;
            continue;
        };
        // each level reads the text of those inside it again, so the depth is bounded before it
        // is read
        if deepest + 1 > MAX_NESTED_REPEATS {
            let start = raws[i].tokens.first().map_or(raws[i].end, |t| t.span);
            let error = SyntaxError::new(
                start,
                format!("DO REPEAT is nested more than {MAX_NESTED_REPEATS} levels deep"),
            );
            out.push((i..end + 1, Err(error)));
            i = end + 1;
            continue;
        }
        let mut repeat = match parse_command(&raws[i]) {
            Ok(Command::DoRepeat(repeat)) => repeat,
            other => {
                out.push((i..end + 1, other));
                i = end + 1;
                continue;
            }
        };
        let body = &raws[i + 1..end];
        if let Some(xsave) = body.iter().find(|raw| raw.name == "XSAVE") {
            let span = xsave.tokens.first().map_or(xsave.end, |token| token.span);
            let mut error = SyntaxError::new(span, "XSAVE cannot run inside DO REPEAT");
            if let Some(origin) = &xsave.origin {
                error = error.in_origin(origin);
            }
            out.push((i..end + 1, Err(error)));
            i = end + 1;
            continue;
        }
        repeat.print =
            raws[end].tokens.iter().skip(2).any(
                |t| matches!(&t.kind, TokenKind::Word(w) if table::matches_keyword(w, "PRINT")),
            );
        repeat.body = body.to_vec();
        let items: Vec<(String, RepeatItem)> = repeat
            .lists
            .iter()
            .map(|(name, list)| (name.clone(), loops::sample_item(list)))
            .collect();
        let items: Vec<(&str, &RepeatItem)> =
            items.iter().map(|(n, item)| (n.as_str(), item)).collect();
        let body: Vec<RawCommand> = repeat.body.iter().map(|r| substitute(r, &items)).collect();
        let errors: Vec<_> = parse_raws(&body)
            .into_iter()
            .filter_map(|(_, result)| result.err())
            .collect();
        if errors.is_empty() {
            out.push((i..end + 1, Ok(Command::DoRepeat(repeat))));
        } else {
            out.extend(errors.into_iter().map(|e| (i..end + 1, Err(e))));
        }
        i = end + 1;
    }
    out
}

/// How deep DO REPEAT structures may stand in one another. The manual allows none inside a DO
/// REPEAT; a few are harmless, but each level reads the whole text of those inside it.
pub const MAX_NESTED_REPEATS: usize = 20;

type ParsedRange = (std::ops::Range<usize>, Result<Command, SyntaxError>);

/// MATRIX at `i` with its statements up to END MATRIX, as one command; returns the index after
/// END MATRIX.
fn parse_matrix(raws: &[RawCommand], i: usize, out: &mut Vec<ParsedRange>) -> usize {
    let Some(end) = (i + 1..raws.len()).find(|&j| raws[j].name == "END MATRIX") else {
        let start = raws[i].tokens.first().map_or(raws[i].end, |t| t.span);
        let error = SyntaxError::new(start, "MATRIX without END MATRIX")
            .hint("end the matrix program with END MATRIX");
        out.push((i..raws.len(), Err(error)));
        return raws.len();
    };
    let end_raw = &raws[end];
    if end_raw.tokens.len() > 2 {
        let error = SyntaxError::new(end_raw.tokens[2].span, "END MATRIX takes nothing more");
        out.push((i..end + 1, Err(error)));
        return end + 1;
    }
    match parse_command(&raws[i]) {
        Ok(Command::Matrix(_)) => match matrix::program(&raws[i + 1..end]) {
            Ok(program) => out.push((i..end + 1, Ok(Command::Matrix(Box::new(program))))),
            Err(errors) => out.extend(errors.into_iter().map(|e| (i..end + 1, Err(e)))),
        },
        other => out.push((i..end + 1, other)),
    }
    end + 1
}

fn or_list(names: &[&str]) -> String {
    match names {
        [rest @ .., last] if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

/// Parses the body of one command from `split_commands`.
pub fn parse_command(raw: &RawCommand) -> Result<Command, SyntaxError> {
    let error = |error| split::multiline_hint(&raw.tokens, error);
    parse_raw(raw)
        .map_err(error)
        .map_err(|error| match &raw.origin {
            Some(origin) => error.in_origin(origin),
            None => error,
        })
}

fn parse_raw(raw: &RawCommand) -> Result<Command, SyntaxError> {
    let Some(first) = raw.tokens.first() else {
        return Err(SyntaxError::new(raw.end, "empty command"));
    };
    let name_span = |used: usize| first.span.to(raw.tokens[used - 1].span);
    match table::resolve_tokens(&raw.tokens) {
        Resolution::Supported(spec, used) => {
            (spec.parse)(&mut Parser::new(&raw.tokens, used, raw.end))
        }
        Resolution::Unsupported("END REPEAT", used) => Err(SyntaxError::new(
            name_span(used),
            "END REPEAT without DO REPEAT",
        )
        .hint("the commands to repeat start with DO REPEAT")),
        Resolution::Unsupported("END DATA", used) => Err(SyntaxError::new(
            name_span(used),
            "END DATA without BEGIN DATA",
        )
        .hint("inline data starts with a line that holds only BEGIN DATA")),
        Resolution::Unsupported("END CHART", used) => Err(SyntaxError::new(
            name_span(used),
            "END CHART without BEGIN CHART",
        )
        .hint("a chart starts with a line that holds only BEGIN CHART")),
        Resolution::Unsupported("END GPL", used) => Err(SyntaxError::new(
            name_span(used),
            "END GPL without BEGIN GPL",
        )
        .hint("a chart program starts with a line that holds only BEGIN GPL")),
        Resolution::Unsupported("END MATRIX", used) => Err(SyntaxError::new(
            name_span(used),
            "END MATRIX without MATRIX",
        )
        .hint("a matrix program starts with MATRIX")),
        Resolution::Unsupported(name, used) => Err(SyntaxError::new(
            name_span(used),
            format!("{name} is not supported; run `statscraft help` for the commands"),
        )),
        Resolution::Ambiguous(names) => {
            let mut error = SyntaxError::new(
                first.span,
                format!("ambiguous command abbreviation {}", raw.name),
            );
            error.expected = names.iter().map(|name| name.to_string()).collect();
            Err(error)
        }
        Resolution::Unknown => {
            let words = table::name_words(&raw.tokens);
            let words: Vec<&str> = words.iter().map(|(word, _)| word.as_str()).collect();
            if words.is_empty() {
                let mut error = SyntaxError::new(first.span, "a command must start with its name");
                error.expected = vec!["a command name".to_string()];
                return Err(error);
            }
            let error = SyntaxError::new(
                first.span,
                format!("unknown command {}", words[0].to_uppercase()),
            );
            let suggestions = table::suggest(&words);
            Err(if suggestions.is_empty() {
                error
            } else {
                error.hint(format!("did you mean {}?", or_list(&suggestions)))
            })
        }
    }
}
