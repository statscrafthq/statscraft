//! The window. Drawing only: every change to data and every result goes through `Session::run`
//! with syntax built by the plain modules.

use crate::advanced_dialogs::{Advanced, SampleTables};
use crate::advanced_dialogs_view;
use crate::analyze_dialogs::{
    Correlations, Explore, ExploreMissing, MEANS_CELLS, MULT_RESPONSE_CELLS, Means, MrGroup,
    MultResponse, ONEWAY_POLYNOMIALS, ONEWAY_STATISTICS, Oneway, SPEARMAN_CI, STANDARDIZERS,
    TREE_LEVELS, TREE_SAVE, TTest, TTestKind, Tree,
};
use crate::bayes_dialog::{Bayesian, bayes_menu};
use crate::catreg_dialog::CategoricalRegression;
use crate::conjoint_dialog::Design;
use crate::connect_window::Connect;
use crate::cs_model_dialog::SampleModel;
use crate::data_dialogs::{
    AGGREGATE_FUNCTIONS, Aggregate, AggregateTo, Aggregated, EXPORT_NAMES, ExportData,
    FILTER_VARIABLE, ImportData, MergeFiles, Mrsets, Restructure, RestructureKind,
    SORT_VARIABLES_KEYS, SelectCases, SelectMode, SortCases, SortVariables, SplitFile, SplitMode,
    TEXT_DELIMITERS, WeightCases, is_workbook,
};
use crate::dialogs::{
    Adjust, Autorecode, CROSSTABS_CELLS, CROSSTABS_CMH, CROSSTABS_STATISTICS, Categories, Compute,
    Count, Crosstabs, CrosstabsMethod, CustomTables, DESCRIPTIVES_ORDERS, DESCRIPTIVES_STATISTICS,
    Descriptives, FREQUENCIES_ORDERS, FREQUENCIES_STATISTICS, Frequencies, Letters, NewValue,
    OldValue, RANK_FRACTIONS, RANK_FUNCTIONS, RANK_TIES, Rank, Recode, RecodeRule, Subtotal,
    is_set, label_command,
};
use crate::edits::{self, Field};
use crate::export_dialog::{Choice, Format};
use crate::graph_dialogs::{ChartBuilder, ProbabilityPlot, RocCurve};
use crate::graph_dialogs_view;
use crate::i18n::{t, t_args};
use crate::imputation_dialog::Imputation;
use crate::legacy_scaling_dialog::{LegacyScaling, ScalingKind};
use crate::loglinear_dialog::GeneralLoglinear;
use crate::mining_dialog::{Aim, FeatureSelection, PrepareData};
use crate::model_dialogs::{
    Discriminant, FactorAnalysis, Hierarchical, KMeans, Logistic, RepeatedMeasures, Univariate,
};
use crate::model_dialogs_view;
use crate::model_more_dialog::{OptimalBinning, QuantileRegression, VarianceComponents};
use crate::model_more_dialog_view;
use crate::neural_dialog::{Mlp, Rbf};
use crate::neural_dialog_view;
use crate::nptests_dialog::{NpKind, Nptests};
use crate::output;
use crate::output_view;
use crate::power_dialog::{PowerAnalysis, power_menu};
use crate::response_rate_dialog::ResponseRate;
use crate::roc_analysis_dialog::RocAnalysis;
use crate::settings::{Settings, usable_position, usable_size};
use crate::settings_window::{self, PluginAction, Section};
use crate::simulation_dialog::Simulation;
use crate::spchart_dialog::ControlCharts;
use crate::stats_dialogs::{NparKind, NparTests, PartialCorr, Regression, Reliability, numeric};
use crate::stats_dialogs_view;
use crate::syntax_text::{number, quote};
use crate::syntax_window;
use crate::timeseries_dialog::{SeriesChart, TimeRange, TimeSeries, forecasting_menu};
use crate::twostep_dialog::{Anomaly, TwoStep};
use crate::twostep_dialog_view;
use crate::updates::Updates;
use crate::windows::{Closing, Kind, Registry, WindowId, same};
use crate::{editor, fill, grid, grid_menu, highlight, themes, value_filter};
use eframe::egui::{
    self, Align, Align2, Color32, ComboBox, FocusDirection, FontId, Key, Modifiers, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextStyle, Ui, UiBuilder, pos2, vec2,
};
use statscraft_data::{Dataset, Measure, Value, Values};
use statscraft_engine::Chart;
use statscraft_engine::live::{self, Action, Request, Response};
use statscraft_engine::session::{CommandResult, Failure, Queued, RunQueue, RunResult, Session};
use statscraft_export::picture::{self, Paper};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
/// The documentation online.
const DOCS: &str = "https://docs.statscraft.org";

/// A request from `statscraft --session gui` and where its reply goes.
type Remote = (Request, mpsc::Sender<Response>);

/// How long an export waits for the plugins' answers: longer than a plugin run may take.
const HOLD_LIMIT: std::time::Duration = std::time::Duration::from_secs(180);

/// What to do when a run finishes.
enum After {
    Show,
    /// A run from this syntax window, whose errors it lists.
    Editor(WindowId),
    OpenData(PathBuf),
    /// File > New > Data: an empty data window on the Variable View once NEW FILE has run.
    NewData,
    SaveData(PathBuf),
    /// With the dialog's title, for the output.
    CloseDialog(&'static str),
    /// A click in the window of this dataset made it active.
    Activate(String),
    /// The dataset or output document of this window was closed: the window goes.
    CloseWindow(WindowId),
    Remote(Remote),
    /// A run of this syntax window asked for from outside: replied to like `Remote`, shown like
    /// `Editor`.
    Window(Remote, WindowId),
}

/// The question about unsaved work, and the saves before the program ends.
enum Ask {
    /// The question, with what is unsaved and what follows the answer.
    Unsaved(Vec<String>, Then),
    /// Save was chosen before quitting: the datasets still to save once no run is going on,
    /// each by name (None for the active one) and file; then the program ends, unless a save
    /// failed.
    SavingToClose(Vec<(Option<String>, PathBuf)>),
}

/// What follows the question about unsaved work.
enum Then {
    /// The program ends; the question shows in this window.
    Quit(WindowId),
    /// This window closes, and the question shows in it.
    Close(WindowId),
    /// This syntax runs and closes the active dataset without a name, which is lost unless
    /// saved first. The question shows in the window.
    Replace(WindowId, String, Box<After>),
}

impl Then {
    fn window(&self) -> WindowId {
        match self {
            Then::Quit(id) | Then::Close(id) | Then::Replace(id, ..) => *id,
        }
    }
}

/// A run in the queue: what to do when it ends, and its syntax, for the output.
struct Run {
    after: After,
    source: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Data,
    Variables,
}

/// What a data window shows of its dataset beyond the data itself: the tab, the selections,
/// the cell or field being edited, the find bar and the small dialogs of its grids. The window
/// being drawn lends its view to `App::view`.
pub(crate) struct DataView {
    tab: Tab,
    selected: Option<grid::Selection>,
    /// Scroll the selected cell into view on the next frame.
    follow: bool,
    page: usize,
    cell_edit: Option<CellEdit>,
    /// A Data View column being dragged to a new width, until its VARIABLE WIDTH has run.
    data_resize: Option<(usize, f32)>,
    variable_selected: Option<grid::Selection>,
    variable_follow: bool,
    field_edit: Option<CellEdit>,
    /// The text of the find bar over the grids, while it is open.
    find: Option<String>,
    /// Put the keyboard in the find bar on the next frame.
    find_focus: bool,
    /// A question before syntax runs, such as deleting variables: it runs once the user says yes.
    confirm: Option<grid_menu::Confirm>,
    /// What the open right-click menu of a grid acts on, and whether it is the Variable View's.
    menu: Option<(grid_menu::Target, bool)>,
    /// The Type and Format dialog of a variable.
    format_dialog: Option<edits::FormatChoice>,
    labels_dialog: Option<edits::LabelsEditor>,
    missing_dialog: Option<edits::MissingEditor>,
    /// The filter by values of a column.
    values_dialog: Option<value_filter::ValueFilter>,
    /// The cell the fill handle is dragged over, until the drag ends.
    fill_over: Option<(usize, usize)>,
    /// The Variable View rows selected before the last plain click, which the first click of
    /// a double-click on one of them takes away.
    rows_before_click: BTreeSet<usize>,
    /// For each variable of a dataset of this many cases, the format a change to numeric
    /// would give it when it is text made of numbers; found once per change of the data.
    numbers_as_text: Option<(usize, Vec<Option<String>>)>,
    /// What this window last copied or cut from its grid, used for structured paste within the
    /// same dataset while the system clipboard still holds the same text.
    clipboard: Option<GridClipboard>,
}

#[derive(Clone, Debug)]
enum ClipboardKind {
    /// Data View cell or case block; `has_header` is true when Copy wrote a header row.
    DataCells { has_header: bool },
    /// Whole Data View column(s): data + dictionary properties.
    DataColumns { vars: Vec<edits::VariableSpec> },
    /// Variable View attribute cell(s) (not whole variable rows).
    VariableFields {
        fields: Vec<Field>,
        rows: Vec<edits::VariableSpec>,
    },
    /// Whole Variable View row(s): dictionary properties only.
    VariableRows { vars: Vec<edits::VariableSpec> },
}

#[derive(Clone, Debug)]
struct GridClipboard {
    dataset: Option<String>,
    text: String,
    cut: bool,
    kind: ClipboardKind,
}

impl DataView {
    /// The data changed: what was found in it is found again.
    fn data_changed(&mut self) {
        self.numbers_as_text = None;
    }

    /// A fresh view of other data in the same window: nothing selected, the same tab.
    pub(crate) fn same_tab(&self) -> Self {
        DataView {
            tab: self.tab,
            ..Default::default()
        }
    }
}

impl Default for DataView {
    fn default() -> Self {
        DataView {
            tab: Tab::Data,
            selected: None,
            follow: false,
            page: 20,
            cell_edit: None,
            data_resize: None,
            variable_selected: None,
            variable_follow: false,
            field_edit: None,
            find: None,
            find_focus: false,
            confirm: None,
            menu: None,
            format_dialog: None,
            labels_dialog: None,
            missing_dialog: None,
            values_dialog: None,
            fill_over: None,
            rows_before_click: BTreeSet::new(),
            numbers_as_text: None,
            clipboard: None,
        }
    }
}

/// The categories panel of Custom Tables: the variable shown, its categories as (syntax
/// literal, shown text), and the subtotal being put together.
#[derive(Default)]
pub(crate) struct CategoryDraft {
    variable: String,
    categories: Vec<(String, String)>,
    label: String,
    chosen: Vec<String>,
}

/// The rule being put together in the Recode dialog.
#[derive(Default)]
pub(crate) struct RuleDraft {
    old: usize,
    low: String,
    high: String,
    new: usize,
    value: String,
}

pub(crate) enum Dialog {
    Frequencies(Frequencies),
    Descriptives(Descriptives),
    Explore(Explore),
    Crosstabs(Crosstabs),
    CustomTables(CustomTables, CategoryDraft),
    Compute(Compute, String),
    Recode(Recode, RuleDraft),
    /// With the label of the new variable and the value being put together.
    Count(Count, String, RuleDraft),
    Rank(Rank),
    Autorecode(Autorecode),
    Means(Means),
    TTest(TTest),
    Oneway(Oneway),
    Correlations(Correlations),
    Mrsets(Mrsets),
    SortCases(SortCases),
    SplitFile(SplitFile),
    SelectCases(SelectCases),
    WeightCases(WeightCases),
    /// With the function chosen for the next aggregated variables.
    Aggregate(Aggregate, usize),
    MergeFiles(MergeFiles),
    MultResponse(MultResponse),
    Tree(Tree),
    Regression(Regression),
    Reliability(Reliability),
    NparTests(NparTests),
    PartialCorr(PartialCorr),
    FactorAnalysis(FactorAnalysis),
    KMeans(KMeans),
    Hierarchical(Hierarchical),
    TwoStep(TwoStep),
    Aim(Box<Aim>),
    FeatureSelection(Box<FeatureSelection>),
    PrepareData(Box<PrepareData>),
    Anomaly(Anomaly),
    Mlp(Mlp),
    Rbf(Rbf),
    Discriminant(Discriminant),
    Logistic(Logistic),
    Univariate(Univariate),
    RepeatedMeasures(RepeatedMeasures),
    Advanced(Advanced),
    Restructure(Restructure),
    SortVariables(SortVariables),
    ImportData(ImportData),
    ExportData(ExportData),
    ChartBuilder(ChartBuilder),
    ProbabilityPlot(ProbabilityPlot),
    RocCurve(RocCurve),
    QuantileRegression(QuantileRegression),
    VarianceComponents(VarianceComponents),
    OptimalBinning(OptimalBinning),
    // boxed: large dialogs
    RocAnalysis(Box<RocAnalysis>),
    ResponseRate(ResponseRate),
    ControlCharts(Box<ControlCharts>),
    Catreg(Box<CategoricalRegression>),
}

impl Dialog {
    fn title(&self) -> &'static str {
        match self {
            Dialog::Frequencies(_) => t("data-frequencies"),
            Dialog::Descriptives(_) => t("data-descriptives"),
            Dialog::Explore(_) => t("core-title-explore"),
            Dialog::Crosstabs(_) => t("core-title-crosstabs"),
            Dialog::CustomTables(..) => t("core-title-custom-tables"),
            Dialog::Compute(..) => t("core-title-compute"),
            Dialog::Recode(..) => t("core-title-recode"),
            Dialog::Count(..) => t("core-title-count"),
            Dialog::Rank(_) => t("core-title-rank"),
            Dialog::Autorecode(_) => t("core-title-autorecode"),
            Dialog::Means(_) => t("core-title-means"),
            Dialog::TTest(d) => d.title(),
            Dialog::Oneway(_) => t("core-title-oneway"),
            Dialog::Correlations(_) => t("core-title-correlations"),
            Dialog::Mrsets(_) => t("core-title-mrsets"),
            Dialog::SortCases(_) => t("core-title-sort-cases"),
            Dialog::SplitFile(_) => t("core-title-split-file"),
            Dialog::SelectCases(_) => t("core-title-select-cases"),
            Dialog::WeightCases(_) => t("core-title-weight-cases"),
            Dialog::Aggregate(..) => t("core-title-aggregate"),
            Dialog::MergeFiles(d) => d.title(),
            Dialog::MultResponse(d) => d.title(),
            Dialog::Tree(_) => t("core-title-tree"),
            Dialog::Regression(_) => t("core-title-regression"),
            Dialog::Reliability(_) => t("core-title-reliability"),
            Dialog::NparTests(d) => d.title(),
            Dialog::PartialCorr(_) => t("core-title-partial-corr"),
            Dialog::FactorAnalysis(_) => t("core-title-factor"),
            Dialog::KMeans(_) => t("core-title-k-means"),
            Dialog::Hierarchical(_) => t("core-title-hierarchical"),
            Dialog::TwoStep(_) => t("core-title-twostep"),
            Dialog::Aim(_) => t("core-title-aim"),
            Dialog::FeatureSelection(_) => t("core-title-feature-selection"),
            Dialog::PrepareData(_) => t("core-title-prepare-data"),
            Dialog::Anomaly(_) => t("core-title-anomaly"),
            Dialog::Mlp(_) => t("core-title-mlp"),
            Dialog::Rbf(_) => t("core-title-rbf"),
            Dialog::Discriminant(_) => t("core-title-discriminant"),
            Dialog::Logistic(_) => t("core-title-logistic"),
            Dialog::Univariate(d) if d.multivariate => t("core-title-multivariate"),
            Dialog::Univariate(_) => t("core-title-univariate"),
            Dialog::RepeatedMeasures(_) => t("core-title-repeated"),
            Dialog::Advanced(d) => d.title(),
            Dialog::Restructure(_) => t("core-title-restructure"),
            Dialog::SortVariables(_) => t("core-title-sort-variables"),
            Dialog::ImportData(_) => t("core-title-open-data"),
            Dialog::ExportData(_) => t("core-title-export-data"),
            Dialog::ChartBuilder(_) => t("core-title-chart-builder"),
            Dialog::ProbabilityPlot(d) => d.title(),
            Dialog::RocCurve(_) => t("core-title-roc-curve"),
            Dialog::QuantileRegression(_) => t("core-title-quantile"),
            Dialog::VarianceComponents(_) => t("core-title-variance-components"),
            Dialog::OptimalBinning(_) => t("core-title-optimal-binning"),
            Dialog::RocAnalysis(_) => t("core-title-roc-analysis"),
            Dialog::ResponseRate(_) => t("core-title-response-rate"),
            Dialog::ControlCharts(_) => t("core-title-control-charts"),
            Dialog::Catreg(_) => t("core-title-catreg"),
        }
    }

    fn reset(&mut self) {
        *self = match self {
            Dialog::Frequencies(_) => Dialog::Frequencies(Default::default()),
            Dialog::Descriptives(_) => Dialog::Descriptives(Default::default()),
            Dialog::Explore(_) => Dialog::Explore(Default::default()),
            Dialog::Crosstabs(_) => Dialog::Crosstabs(Default::default()),
            Dialog::CustomTables(..) => {
                Dialog::CustomTables(Default::default(), Default::default())
            }
            Dialog::Compute(..) => Dialog::Compute(Default::default(), String::new()),
            Dialog::Recode(..) => Dialog::Recode(Default::default(), Default::default()),
            Dialog::Count(..) => {
                Dialog::Count(Default::default(), String::new(), Default::default())
            }
            Dialog::Rank(_) => Dialog::Rank(Default::default()),
            Dialog::Autorecode(_) => Dialog::Autorecode(Default::default()),
            Dialog::Means(_) => Dialog::Means(Default::default()),
            Dialog::TTest(d) => Dialog::TTest(TTest::new(d.kind)),
            Dialog::Oneway(_) => Dialog::Oneway(Default::default()),
            Dialog::Correlations(_) => Dialog::Correlations(Default::default()),
            Dialog::Mrsets(_) => Dialog::Mrsets(Default::default()),
            Dialog::SortCases(_) => Dialog::SortCases(Default::default()),
            Dialog::SplitFile(_) => Dialog::SplitFile(Default::default()),
            Dialog::SelectCases(_) => Dialog::SelectCases(Default::default()),
            Dialog::WeightCases(_) => Dialog::WeightCases(Default::default()),
            Dialog::Aggregate(..) => Dialog::Aggregate(Default::default(), 0),
            Dialog::MergeFiles(d) => Dialog::MergeFiles(MergeFiles {
                add_variables: d.add_variables,
                ..Default::default()
            }),
            Dialog::MultResponse(d) => Dialog::MultResponse(MultResponse {
                crosstabs: d.crosstabs,
                ..Default::default()
            }),
            Dialog::Tree(_) => Dialog::Tree(Default::default()),
            Dialog::Regression(_) => Dialog::Regression(Default::default()),
            Dialog::Reliability(_) => Dialog::Reliability(Default::default()),
            Dialog::NparTests(d) => Dialog::NparTests(NparTests::new(d.kind)),
            Dialog::PartialCorr(_) => Dialog::PartialCorr(Default::default()),
            Dialog::FactorAnalysis(_) => Dialog::FactorAnalysis(Default::default()),
            Dialog::KMeans(_) => Dialog::KMeans(Default::default()),
            Dialog::Hierarchical(_) => Dialog::Hierarchical(Default::default()),
            Dialog::TwoStep(_) => Dialog::TwoStep(Default::default()),
            Dialog::Aim(_) => Dialog::Aim(Default::default()),
            Dialog::FeatureSelection(_) => Dialog::FeatureSelection(Default::default()),
            Dialog::PrepareData(_) => Dialog::PrepareData(Default::default()),
            Dialog::Anomaly(_) => Dialog::Anomaly(Default::default()),
            Dialog::Mlp(_) => Dialog::Mlp(Default::default()),
            Dialog::Rbf(_) => Dialog::Rbf(Default::default()),
            Dialog::Discriminant(_) => Dialog::Discriminant(Default::default()),
            Dialog::Logistic(_) => Dialog::Logistic(Default::default()),
            Dialog::Univariate(d) if d.multivariate => {
                Dialog::Univariate(Univariate::multivariate())
            }
            Dialog::Univariate(_) => Dialog::Univariate(Default::default()),
            Dialog::RepeatedMeasures(_) => Dialog::RepeatedMeasures(Default::default()),
            Dialog::Advanced(d) => Dialog::Advanced(d.reset()),
            Dialog::Restructure(_) => Dialog::Restructure(Default::default()),
            Dialog::SortVariables(_) => Dialog::SortVariables(Default::default()),
            Dialog::ImportData(d) => Dialog::ImportData(ImportData::new(Path::new(&d.path))),
            Dialog::ExportData(_) => Dialog::ExportData(Default::default()),
            Dialog::ChartBuilder(_) => Dialog::ChartBuilder(Default::default()),
            Dialog::ProbabilityPlot(d) => Dialog::ProbabilityPlot(ProbabilityPlot::new(d.pp)),
            Dialog::RocCurve(_) => Dialog::RocCurve(Default::default()),
            Dialog::QuantileRegression(_) => Dialog::QuantileRegression(Default::default()),
            Dialog::VarianceComponents(_) => Dialog::VarianceComponents(Default::default()),
            Dialog::OptimalBinning(_) => Dialog::OptimalBinning(Default::default()),
            Dialog::RocAnalysis(_) => Dialog::RocAnalysis(Default::default()),
            Dialog::ResponseRate(_) => Dialog::ResponseRate(Default::default()),
            Dialog::ControlCharts(_) => Dialog::ControlCharts(Default::default()),
            Dialog::Catreg(_) => Dialog::Catreg(Default::default()),
        }
    }

    fn syntax(&self, data: &Dataset) -> Result<String, String> {
        match self {
            Dialog::Frequencies(d) => d.bootstrap.before(d.syntax()?),
            Dialog::Descriptives(d) => d.bootstrap.before(d.syntax()?),
            Dialog::Explore(d) => d.bootstrap.before(d.syntax()?),
            Dialog::Crosstabs(d) => d.bootstrap.before(d.syntax()?),
            Dialog::CustomTables(d, _) => d.syntax(),
            Dialog::Compute(d, label) => {
                let mut text = d.syntax()?;
                if let Some(label) = label_command(&d.target, label) {
                    text.push('\n');
                    text.push_str(&label);
                }
                Ok(text)
            }
            Dialog::Recode(d, _) => {
                let strings = d
                    .variables
                    .iter()
                    .filter(|name| data.variable(name).is_ok_and(|v| v.is_string()))
                    .count();
                if strings > 0 && strings < d.variables.len() {
                    return Err(t("core-recode-mixed").into());
                }
                d.syntax(strings > 0)
            }
            Dialog::Count(d, label, _) => {
                let strings = d.variables.iter().filter(|n| is_string(data, n)).count();
                if strings > 0 && strings < d.variables.len() {
                    return Err(t("core-count-mixed").into());
                }
                let mut text = d.syntax(strings > 0)?;
                if let Some(label) = label_command(&d.target, label) {
                    text.push('\n');
                    text.push_str(&label);
                }
                Ok(text)
            }
            Dialog::Rank(d) => match d.variables.iter().find(|n| is_string(data, n)) {
                Some(name) => Err(t_args(
                    "core-rank-string",
                    &[("name", name.as_str().into())],
                )),
                None => d.syntax(),
            },
            Dialog::Autorecode(d) => {
                let strings = d.variables.iter().filter(|n| is_string(data, n)).count();
                if d.group && strings > 0 && strings < d.variables.len() {
                    return Err(t("core-one-scheme-mixed").into());
                }
                d.syntax()
            }
            Dialog::Means(d) => d.bootstrap.before(d.syntax()?),
            Dialog::TTest(d) => d.bootstrap.before(d.syntax(is_string(data, &d.grouping))?),
            Dialog::Oneway(d) => d.bootstrap.before(d.syntax()?),
            Dialog::Correlations(d) => d.syntax(),
            Dialog::Mrsets(d) => {
                let strings = d.variables.iter().filter(|n| is_string(data, n)).count();
                if strings > 0 && strings < d.variables.len() {
                    return Err(t("core-set-mixed").into());
                }
                let text = d.syntax(strings > 0)?;
                if !d.delete && d.dichotomy && d.counted_value_labels {
                    counted_labels(data, &d.variables, &d.value)?;
                }
                Ok(text)
            }
            Dialog::SortCases(d) => d.syntax(),
            Dialog::SplitFile(d) => d.syntax(),
            Dialog::SelectCases(d) => d.syntax(),
            Dialog::WeightCases(d) => d.syntax(),
            Dialog::Aggregate(d, _) => d.syntax(),
            Dialog::MergeFiles(d) => d.syntax(),
            Dialog::MultResponse(d) => {
                let mut names = d.groups.iter().flat_map(|g| &g.variables);
                match names
                    .find(|n| is_string(data, n))
                    .or_else(|| d.table_variables().into_iter().find(|n| is_string(data, n)))
                {
                    Some(name) => Err(t_args(
                        "core-mult-response-string",
                        &[("name", name.as_str().into())],
                    )),
                    None => d.syntax(),
                }
            }
            Dialog::Tree(d) => {
                let scale = data
                    .variable(&d.dependent)
                    .is_ok_and(|v| v.measure() == Measure::Scale);
                if scale && TREE_LEVELS[d.dependent_level].0.is_empty() {
                    return Err(t_args(
                        "core-tree-scale",
                        &[("name", d.dependent.as_str().into())],
                    ));
                }
                d.syntax(is_string(data, &d.dependent))
            }
            Dialog::Regression(d) => numeric(data, d.variables())
                .and_then(|()| d.syntax(is_string(data, &d.select)))
                .and_then(|t| d.bootstrap.before(t)),
            Dialog::Reliability(d) => numeric(data, &d.items).and_then(|()| d.syntax()),
            Dialog::NparTests(d) => numeric(data, d.variables()).and_then(|()| d.syntax()),
            Dialog::PartialCorr(d) => numeric(data, d.variables.iter().chain(&d.controls))
                .and_then(|()| d.syntax())
                .and_then(|t| d.bootstrap.before(t)),
            Dialog::FactorAnalysis(d) => numeric(data, &d.variables).and_then(|()| d.syntax()),
            Dialog::KMeans(d) => numeric(data, &d.variables).and_then(|()| d.syntax()),
            // the label variable may be a string
            Dialog::Hierarchical(d) => numeric(data, &d.variables).and_then(|()| d.syntax()),
            Dialog::TwoStep(d) => numeric(data, &d.continuous).and_then(|()| d.syntax()),
            Dialog::Aim(d) => numeric(data, &d.continuous).and_then(|()| d.syntax()),
            Dialog::FeatureSelection(d) => numeric(data, &d.covariates).and_then(|()| d.syntax()),
            Dialog::PrepareData(d) => d.syntax(),
            Dialog::Anomaly(d) => numeric(data, &d.scale).and_then(|()| d.syntax()),
            Dialog::Mlp(d) => numeric(data, &d.common.covariates).and_then(|()| d.syntax()),
            Dialog::Rbf(d) => numeric(data, &d.common.covariates).and_then(|()| d.syntax()),
            Dialog::Discriminant(d) => numeric(data, d.numeric()).and_then(|()| d.syntax()),
            // a string covariate is categorical, a string dependent has its two values
            Dialog::Logistic(d) => d.bootstrap.before(d.syntax()?),
            // factors may be strings
            Dialog::Univariate(d) => numeric(
                data,
                std::iter::once(&d.dependent)
                    .chain(&d.dependents)
                    .chain(&d.covariates),
            )
            .and_then(|()| d.syntax())
            .and_then(|t| d.bootstrap.before(t)),
            Dialog::RepeatedMeasures(d) => numeric(data, d.dependents.iter().chain(&d.covariates))
                .and_then(|()| d.syntax())
                .and_then(|t| d.bootstrap.before(t)),
            Dialog::Advanced(d) => d.syntax(data),
            Dialog::Restructure(d) => d.syntax(),
            Dialog::SortVariables(d) => d.syntax(),
            Dialog::ImportData(d) => d.syntax(),
            Dialog::ExportData(d) => d.syntax(),
            // category, group and panel variables may be strings
            Dialog::ChartBuilder(d) => numeric(data, d.measured()).and_then(|()| d.syntax()),
            Dialog::ProbabilityPlot(d) => numeric(data, &d.variables).and_then(|()| d.syntax()),
            // factors may be strings
            Dialog::QuantileRegression(d) => {
                numeric(data, std::iter::once(&d.dependent).chain(&d.covariates))
                    .and_then(|()| d.syntax())
            }
            Dialog::VarianceComponents(d) => {
                numeric(data, std::iter::once(&d.dependent).chain(&d.covariates))
                    .and_then(|()| d.syntax())
            }
            // the guide variable may be a string
            Dialog::OptimalBinning(d) => numeric(data, &d.variables).and_then(|()| d.syntax()),
            // the state variable may be a string
            Dialog::RocCurve(d) => {
                numeric(data, &d.tests).and_then(|()| d.syntax(is_string(data, &d.state)))
            }
            Dialog::RocAnalysis(d) => d.syntax(data),
            Dialog::ResponseRate(d) => d.syntax(data),
            Dialog::ControlCharts(d) => d.syntax(data),
            Dialog::Catreg(d) => d.syntax(),
        }
    }
}

enum DialogAction {
    Ok,
    Paste,
    Reset,
    Cancel,
}

struct CellEdit {
    row: usize,
    column: usize,
    text: String,
    original: String,
    started: bool,
}

#[derive(Default)]
struct GridEvents {
    clicked: Option<(usize, usize)>,
    double_clicked: Option<(usize, usize)>,
    /// A click on a row number or a column header.
    row_clicked: Option<usize>,
    column_clicked: Option<usize>,
    /// A column border dragged: the column, its new width, and whether the drag ended.
    resized: Option<(usize, f32, bool)>,
    /// Rows in view, for Page Up and Page Down.
    page: usize,
    /// Where a right click landed, for the grid's menu.
    secondary: Option<grid::Hit>,
    /// A drag with the left button: where it began and what is under the pointer now.
    dragged: Option<(grid::Hit, grid::Hit)>,
    /// The fill handle dragged: the cell under the pointer, and whether the drag ended.
    fill: Option<(Option<(usize, usize)>, bool)>,
    /// A drag of already-selected variables dropped before this index `0..=variable_count`.
    reordered: Option<usize>,
    /// The grid's response, which opens its menu.
    response: Option<egui::Response>,
}

/// Which axis supports drag-to-reorder of already-selected variables (up to `count`).
#[derive(Clone, Copy)]
enum ReorderMode {
    Rows(usize),
    Columns(usize),
}

/// The keys that move the selected cell of the Data View.
const GRID_KEYS: [Key; 9] = [
    Key::ArrowUp,
    Key::ArrowDown,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::PageUp,
    Key::PageDown,
    Key::Home,
    Key::End,
    Key::Tab,
];

pub struct App {
    session: Session,
    /// The view of the data window being drawn; the other windows keep theirs.
    view: DataView,
    value_labels: bool,
    show_log: bool,
    /// The dataset a click in its window is activating, until that run is done.
    activating: Option<String>,
    data_file: Option<PathBuf>,
    /// The open windows: data, syntax and output.
    windows: Registry,
    /// The window being drawn, which its menu acts on.
    here: WindowId,
    /// The window that shows the dialogs, Settings and About: the one they were opened from.
    popups: WindowId,
    /// The icon of every window.
    icon: Arc<egui::IconData>,
    /// The syntax of the run going on or done last, for the syntax of its output.
    source: String,
    /// The macros defined by the runs of the session, for completion and colours.
    macros: Vec<String>,
    /// The About window is open.
    about: bool,
    /// The Settings dialog is open at this section.
    settings_section: Option<Section>,
    /// File > Export is open for this output window.
    export_open: Option<WindowId>,
    /// The last choice of File > Export in this session.
    export_choice: Choice,
    /// Edit > Settings > AI agents.
    connect: Connect,
    /// The dataset as the last open or save left it, to tell whether the data changed since.
    data_saved: Option<Dataset>,
    /// The data file and saved data of the named datasets that are not active, so Save never
    /// writes one dataset over another's file.
    data_files: std::collections::HashMap<String, DataFile>,
    ask: Option<Ask>,
    /// The user chose to close: the next close request goes through.
    close_ok: bool,
    /// The app icon, shown in the About window.
    logo: egui::TextureHandle,
    /// Window size and position, the last folder, the recent files and the update check, kept
    /// between starts.
    settings: Settings,
    updates: Updates,
    dialog: Option<Dialog>,
    /// The multiple response groups of the last Multiple Response dialog, for the next one.
    groups: Vec<MrGroup>,
    picked: Vec<String>,
    filter: String,
    status: Result<String, String>,
    /// The number of warnings of the last run, noted next to the status.
    warnings: usize,
    title: String,
    requests: mpsc::Receiver<Remote>,
    /// An export that waits for the plugins' answers, since when, and every request behind it.
    held: Option<(Remote, std::time::Instant)>,
    /// Every run of every window and of the command line, one at a time in turn.
    runs: RunQueue<Run>,
    /// Data to open once nothing runs, as syntax that reads it: the name of a new dataset
    /// (DataSet2) is taken when its open starts, so data opened together gets different names.
    opens: std::collections::VecDeque<(String, After)>,
    ctx: egui::Context,
    /// The listener for `--session gui`; dropping it removes the endpoint file.
    server: Option<live::Server>,
    /// The plugins that colour and comment tables, and their Plugin Settings dialog.
    plugins: crate::plugins::Plugins,
}

impl App {
    /// Arguments: data files (.sav, .zsav) are opened, syntax files (.sps) loaded into the
    /// syntax editor.
    pub fn new(args: &[String], ctx: &egui::Context, mut settings: Settings) -> Self {
        let (sender, requests) = mpsc::channel::<Remote>();
        let app_ctx = ctx.clone();
        let logo = logo(ctx);
        let ctx = ctx.clone();
        // the listener thread hands each request to the window and waits for the reply
        let server = live::serve(live::endpoint_file(), move |request| {
            // files from a second start are checked here and the reply goes at once, so that
            // start does not wait behind a run; the window opens them when the run is done
            let open = request.action == Action::OpenFiles;
            if open {
                request.files_to_open()?;
            }
            let (reply, answer) = mpsc::channel();
            sender
                .send((request, reply))
                .map_err(|_| vec![Failure::plain("session", "the window is closing")])?;
            ctx.request_repaint();
            if open {
                return Ok(String::new());
            }
            answer.recv().unwrap_or_else(|_| {
                Err(vec![Failure::plain(
                    "session",
                    "the window closed during the run",
                )])
            })
        });
        let status = match &server {
            Ok(_) => Ok(t("status-ready").into()),
            Err(e) => Err(t_args(
                "core-command-line-unreachable",
                &[("error", e.to_string().into())],
            )),
        };
        app_ctx.all_styles_mut(|style| {
            square(&mut style.visuals);
            // no fade at the edges of a scroll area: flat
            style.spacing.scroll.fade.strength = 0.0;
        });
        let updates = Updates::new(&app_ctx, &mut settings);
        // a plugin that an update replaced while it ran on Windows left its old program
        for p in &settings.plugins {
            statscraft_engine::plugin::remove_old(&p.path);
        }
        let repaint = app_ctx.clone();
        let runs = RunQueue::new(move || repaint.request_repaint());
        let mut app = App {
            session: Session::default(),
            view: DataView::default(),
            value_labels: true,
            show_log: !settings.log_hidden,
            activating: None,
            data_file: None,
            windows: Registry::new(),
            here: 0,
            popups: 0,
            icon: Arc::new(crate::icon()),
            source: String::new(),
            macros: Vec::new(),
            about: false,
            settings_section: None,
            export_open: None,
            export_choice: Default::default(),
            connect: Connect::default(),
            data_saved: None,
            data_files: Default::default(),
            ask: None,
            close_ok: false,
            logo,
            settings,
            updates,
            dialog: None,
            groups: Vec::new(),
            picked: Vec::new(),
            filter: String::new(),
            status,
            warnings: 0,
            title: String::new(),
            requests,
            held: None,
            runs,
            opens: Default::default(),
            ctx: app_ctx,
            server: server.ok(),
            plugins: Default::default(),
        };
        app.here = app.windows.root();
        app.popups = app.here;
        // the table labels chosen in Edit > Settings, as a SET the session then holds
        if let Some(syntax) = app.settings.startup_syntax() {
            app.source = syntax.clone();
            if let Err(errors) = app.session.run(&syntax, None) {
                app.status = Err(error_text(&errors));
            }
        }
        app.open_args(args.iter().map(PathBuf::from));
        app
    }

    /// Opens the files the program starts with, or that a second start hands over.
    fn open_args(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        for path in paths {
            if is_syntax_file(&path) {
                self.load_syntax(path);
            } else if is_output_file(&path) {
                self.open_output(path);
            } else {
                self.open_data(path);
            }
        }
    }

    /// Puts syntax in the one run queue of the session; it runs on a worker thread once the
    /// runs before it are done, and `finish` shows the result.
    fn run(&mut self, source: &str, lines: Option<(u32, u32)>, after: After) {
        let check = matches!(&after, After::Remote((r, _)) if r.action == Action::Check);
        if let After::CloseWindow(id) = after
            && let Some(w) = self.windows.get_mut(id)
        {
            w.closing = true;
        }
        // relative syntax file names: from the folder of the syntax that runs, or of the
        // designated syntax window; sent syntax from the folder of the caller's syntax file,
        // if any. The caller's folder goes with the run (`RunQueue::start` hands it over); a
        // syntax window with a file of its own runs as its own Run does.
        let (window, sent, caller) = match &after {
            After::Editor(id) => (Some(*id), None, None),
            After::Window((r, _), id) => (Some(*id), None, r.cwd.clone()),
            After::Remote((r, _)) => (None, Some(r.syntax_dir.clone()), r.cwd.clone()),
            _ => (self.windows.designated_syntax(), None, None),
        };
        let file = window.and_then(|id| self.windows.syntax(id)?.file.as_deref());
        let work_dir = caller.filter(|_| file.is_none());
        let base_dir = match sent {
            Some(dir) => dir,
            None => file.and_then(Path::parent).map(Path::to_path_buf),
        };
        let tag = Run {
            after,
            source: source.to_string(),
        };
        let run = Queued {
            source: source.to_string(),
            lines,
            check,
            base_dir,
            work_dir,
            tag,
        };
        self.runs.push(&mut self.session, run);
    }

    /// Shows a finished run, then takes the next request from the command line when nothing
    /// runs.
    fn poll(&mut self) {
        let active = active_name(&self.session);
        let designated = self.session.designated_output().map(str::to_string);
        if let Some((run, result)) = self.runs.poll(&mut self.session) {
            let named = |r: &RunResult| r.commands.iter().any(|c| c.name == "OUTPUT NAME");
            let renamed = designated.filter(|_| matches!(&result, Ok(r) if named(r)));
            self.follow_session(active, renamed);
            self.source = run.source;
            self.finish(run.after, result);
            self.macros = session_macros(&self.session.log);
        }
        while self.runs.is_idle()
            && let Some((open, after)) = self.opens.pop_front()
        {
            self.open_named(open, after);
        }
        while self.runs.is_idle()
            && self.held.is_none()
            && let Ok(remote) = self.requests.try_recv()
        {
            // an export takes the tables with what the plugins put on them
            if remote.0.action == Action::Export && self.plugins.running() {
                self.held = Some((remote, std::time::Instant::now()));
            } else {
                self.answer(remote);
            }
        }
        self.plugins.receive();
        self.plugins.receive_updates(&mut self.settings);
        if self.runs.is_idle() {
            self.apply_plugin();
            // a plugin run that never answers must not hold the export and the requests behind
            // it for ever: past the plugins' own time limit the export fails instead
            let late = |since: &std::time::Instant| since.elapsed() > HOLD_LIMIT;
            if let Some((_, since)) = &self.held {
                if !self.plugins.running() || late(since) {
                    let ((request, reply), since) = self.held.take().expect("held");
                    if self.plugins.running() && late(&since) {
                        let message = "the plugins have not answered for three minutes; \
                                       nothing was exported";
                        let _ = reply.send(Err(vec![Failure::plain("window", message)]));
                    } else {
                        self.answer((request, reply));
                    }
                    self.ctx.request_repaint();
                } else {
                    self.ctx
                        .request_repaint_after(std::time::Duration::from_secs(1));
                }
            }
        }
    }

    /// Starts the plugin on the tables of an output window with cell statistics: with `last`
    /// the new ones of its last run only.
    fn start_plugin(&mut self, id: WindowId, last: bool) {
        let Some(o) = self.windows.output(id) else {
            return;
        };
        let tables = o.view.plugin_tables(last);
        let document = o.document.clone();
        let ctx = self.ctx.clone();
        let data = self.session.dataset();
        let window = (id, document.as_str());
        let wake = move || ctx.request_repaint();
        self.plugins
            .start(&self.settings, data, window, tables, wake);
    }

    /// Puts the plugins' answers on the tables of their windows and documents, and decorates
    /// everything again after their settings changed. Only while no run goes on: a run works on
    /// a copy of the documents.
    fn apply_plugin(&mut self) {
        let off = |settings: &Settings| !settings.plugins.iter().any(|p| p.on);
        if std::mem::take(&mut self.plugins.redo) {
            // the last plugin turned off or taken away takes the colours and comments with it
            let off = off(&self.settings);
            for id in self.windows.ids() {
                match self.windows.output(id) {
                    Some(o) if off => {
                        let all = output::tables(&o.view.runs);
                        let decorated = all.filter(|t| {
                            !t.table.decorations.is_empty() || !t.table.style.is_empty()
                        });
                        let cleared = decorated.map(|t| (t.id, Default::default())).collect();
                        self.plugins.waiting.push(crate::plugins::Done {
                            window: id,
                            document: o.document.clone(),
                            generation: self.plugins.generation,
                            answers: cleared,
                            errors: Vec::new(),
                        });
                    }
                    _ => self.start_plugin(id, false),
                }
            }
        }
        for done in std::mem::take(&mut self.plugins.waiting) {
            // a plugin that failed says so; the others' answers still go on the tables
            if !done.errors.is_empty() {
                self.status = Err(t_args(
                    "core-plugin-error",
                    &[("error", done.errors.join("; ").into())],
                ));
            }
            let answer = done.answers;
            // an answer that comes in after the plugins were turned off is dropped
            if off(&self.settings)
                && answer
                    .iter()
                    .any(|(_, (d, s))| !d.is_empty() || !s.is_empty())
            {
                continue;
            }
            // a window closed or showing another document since takes nothing
            if let Some(o) = self.windows.output_mut(done.window)
                && o.document == done.document
            {
                let placed = o.view.decorate(answer);
                if let Err(e) = self.session.decorate_output(&done.document, placed) {
                    self.status = Err(t_args(
                        "core-plugin-error",
                        &[("error", e.to_string().into())],
                    ));
                }
            }
        }
    }

    /// Answers `statscraft run --session gui` and the like. A run shows in the window like one
    /// of its own; describe and check change nothing. A request is taken only when nothing
    /// runs, so it starts at once, in the caller's folder.
    fn answer(&mut self, (mut request, reply): Remote) {
        match request.action {
            Action::Describe => {
                let _ = reply.send(live::describe(&self.session, request.json));
            }
            Action::Run | Action::Check => {
                // the folders go with the run (see `run`); here they are only checked
                if let Err(errors) = request.folder().and(request.syntax_folder()) {
                    let _ = reply.send(Err(errors));
                    return;
                }
                let source = std::mem::take(&mut request.source);
                let lines = request.lines;
                self.run(&source, lines, After::Remote((request, reply)));
            }
            Action::RunWindow => match live::window_source(&mut self.windows, &request)
                .and_then(|found| request.folder_if_given().map(|_| found))
            {
                // the lines widen to whole commands, as Ctrl+Enter does
                Ok((window, text)) => {
                    let lines = request.lines.map(|l| editor::whole_commands(&text, l));
                    self.run(&text, lines, After::Window((request, reply), window.id));
                }
                Err(errors) => {
                    let _ = reply.send(Err(errors));
                }
            },
            Action::OpenFiles => {
                // checked on the listener thread, which has replied already
                // (un-minimize first: a minimized window ignores Focus)
                let root = egui::ViewportId::ROOT;
                let ctx = &self.ctx;
                ctx.send_viewport_cmd_to(root, egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd_to(root, egui::ViewportCommand::Focus);
                self.open_args(request.files);
            }
            Action::Export => {
                let answer = self.export_for(&request);
                let _ = reply.send(answer);
            }
            Action::ReadOutput => {
                let contents = read_output(&self.windows, request.document.as_deref());
                let _ = reply.send(contents.and_then(|c| c.reply()));
            }
            Action::Undo => {
                let undone = self.undo();
                let _ = reply.send(live::undone(undone));
            }
            Action::Redo => {
                let redone = self.redo();
                let _ = reply.send(live::redone(redone));
            }
            _ => self.answer_windows(request, reply),
        }
    }

    /// File > Export of the designated output window for the command line or an agent, with
    /// the choices the dialog offers; the person sees the result in the status bar.
    fn export_for(&mut self, request: &Request) -> Response {
        let refused = |message: &str| vec![Failure::plain("window", message)];
        let path = request.export_path()?;
        let format = match request.format {
            Some(live::ExportFormat::Xlsx) => Format::Excel,
            Some(live::ExportFormat::Html) => Format::Html,
            Some(live::ExportFormat::Pdf) => Format::Pdf,
            None => return Err(refused("give the format: xlsx, html or pdf")),
        };
        let output = self.windows.designated_output();
        let Some(view) = output
            .and_then(|id| self.windows.output(id))
            .map(|o| &o.view)
        else {
            return Err(refused("the window has no output window"));
        };
        if view.is_empty() {
            return Err(refused("the output window has no output to export"));
        }
        // the dialog offers only the selected tables when some are selected
        if request.selected && view.selected.is_empty() {
            return Err(refused("no tables are selected in the output window"));
        }
        let choice = Choice {
            format,
            one_sheet: request.one_sheet,
            selected: request.selected,
            hidden: request.hidden,
        };
        self.status = write_export(view, &path, choice);
        match &self.status {
            Ok(_) => live::exported(&path),
            Err(e) => Err(refused(e)),
        }
    }

    /// Lists, reads, edits, opens, saves or closes syntax windows for the command line or an
    /// agent. Nothing runs. A new or opened window comes to the front; an edit shows at once,
    /// and Ctrl+Z in the editor takes it back.
    fn answer_windows(&mut self, request: Request, reply: mpsc::Sender<Response>) {
        // the question shows in a window, which must stay while it is open, as File > Close waits
        if request.action == Action::Close && self.ask.is_some() {
            let busy = "the window is asking the person a question; close after it is answered";
            let _ = reply.send(Err(vec![Failure::plain("window", busy)]));
            return;
        }
        let before = self.windows.ids();
        let root = self.windows.root();
        let named = live::find(&self.windows, request.window.as_deref()).ok();
        let answer = live::answer_windows(&mut self.windows, &request);
        if answer.is_ok() {
            let file = match request.action {
                Action::Open => request.path.clone(),
                Action::Save => named.and_then(|w| self.windows.syntax(w.id)?.file.clone()),
                _ => None,
            };
            if let Some(file) = &file {
                self.add_recent(file);
                if request.action == Action::Save {
                    self.status = Ok(t_args(
                        "status-saved-syntax",
                        &[("file", file.display().to_string().into())],
                    ));
                }
            }
            let mut front: Vec<WindowId> = self.windows.ids();
            front.retain(|id| !before.contains(id));
            if front.is_empty() && request.action == Action::Open {
                front.extend(file.and_then(|f| self.windows.with_file(&f)));
            }
            for id in front {
                self.front(id);
            }
            let now = self.windows.ids();
            let closed: Vec<WindowId> = before.into_iter().filter(|id| !now.contains(id)).collect();
            self.windows_closed(root, &closed);
        }
        let _ = reply.send(answer);
    }
    /// After a run or an undo, from the active dataset `was` before it: the file of each
    /// dataset follows it, and the data and output windows follow the session's datasets and
    /// documents. `renamed` is the document an OUTPUT NAME of the run renamed.
    fn follow_session(&mut self, was: Option<String>, renamed: Option<String>) {
        let now = active_name(&self.session);
        if now != was {
            let current = (self.data_file.take(), self.data_saved.take());
            (self.data_file, self.data_saved) =
                switch_data(&mut self.data_files, current, was.clone(), now.clone());
        }
        let shown = shown_datasets(&self.session);
        // a closed name given again later starts without the old file
        self.data_files
            .retain(|name, _| shown.iter().any(|s| same(s.as_deref(), Some(name))));
        let root = self.windows.root();
        let (_, mut closed) = self
            .windows
            .sync_data(&shown, was.as_deref(), now.as_deref());
        let documents: Vec<String> = self
            .session
            .output_documents()
            .into_iter()
            .map(|d| d.name)
            .collect();
        let designated = self.session.designated_output();
        let (_, gone) = self
            .windows
            .sync_output(&documents, designated, renamed.as_deref());
        closed.extend(gone);
        self.windows_closed(root, &closed);
    }

    fn finish(&mut self, after: After, result: Result<RunResult, Vec<Failure>>) {
        // a run that stopped at an error shows the output of the commands before it
        let mut result = result.or_else(|errors| self.session.stopped_result(errors));
        self.view.data_changed();
        for view in self.windows.data_views() {
            view.data_resize = None;
            view.data_changed();
        }
        self.warnings = 0;
        let changed = matches!(&result, Ok(r) if r.saved);
        let file = self.data_file.clone();
        let checked = matches!(&after, After::Remote((r, _)) if r.action == Action::Check);
        let loaded = matches!(&result, Ok(r) if r.commands.iter().any(|c| matches!(c.name.as_str(), "GET" | "GET DATA" | "NEW FILE")));
        let on_file = matches!(&result, Ok(r) if ends_on_file(&r.commands));
        if changed && loaded && !matches!(after, After::OpenData(_)) {
            // a GET typed or sent from the command line: Save must not write this data over
            // the file that was open before
            self.data_file = None;
        }
        if changed && !checked {
            // undo puts the data file back with the data
            self.session.keep_file(file);
        }
        match after {
            After::Remote((request, reply)) => {
                // every run sent here leaves its syntax in the Agent window; a failed one
                // changed nothing
                if request.action == Action::Run
                    && let Ok(r) = &mut result
                    && r.ok
                {
                    let syntax = live::last_syntax(&self.session);
                    r.trail = Some(live::keep_trail(&mut self.windows, &syntax));
                }
                let _ = reply.send(live::reply(&mut result, &request));
                if request.action == Action::Check {
                    self.status = match &result {
                        Ok(r) if !r.ok => Err(error_text(&r.errors)),
                        Ok(r) => Ok(t_args(
                            "core-checked-commands",
                            &[("count", r.commands.len().into())],
                        )),
                        Err(errors) => Err(error_text(errors)),
                    };
                    return;
                }
                // the data may have changed under an open cell editor
                for view in self.windows.data_views() {
                    view.cell_edit = None;
                    view.field_edit = None;
                }
                self.show(result, "command line", None);
            }
            After::Show => {
                self.show(result, "window", None);
            }
            After::Activate(name) => {
                if same(self.activating.as_deref(), Some(&name)) {
                    self.activating = None;
                }
                self.show(result, "window", None);
            }
            After::CloseWindow(id) => {
                if self.show(result, "window", None) {
                    self.drop_window(id);
                } else if let Some(w) = self.windows.get_mut(id) {
                    // the close failed: the window stays, and can be closed again
                    w.closing = false;
                }
            }
            After::Editor(id) => {
                self.show(result, "syntax editor", Some(id));
            }
            After::Window((request, reply), id) => {
                if let Ok(r) = &mut result
                    && r.ok
                {
                    let name = self
                        .windows
                        .syntax(id)
                        .map(|w| w.name())
                        .unwrap_or_default();
                    r.trail = Some(format!("syntax window {name}"));
                }
                let _ = reply.send(live::reply(&mut result, &request));
                for view in self.windows.data_views() {
                    view.cell_edit = None;
                    view.field_edit = None;
                }
                self.show(result, "syntax editor", Some(id));
            }
            After::NewData => {
                if self.show(result, "window", None) {
                    self.open_empty_data();
                }
            }
            After::OpenData(path) => {
                if self.show(result, "open file", None) {
                    self.add_recent(&path);
                    self.data_file = Some(path);
                    self.front_active_data();
                }
            }
            After::SaveData(path) => {
                if self.show(result, "save file", None) {
                    self.add_recent(&path);
                    self.data_file = Some(path);
                }
            }
            After::CloseDialog(title) => {
                if self.show(result, title, None) {
                    self.dialog = None;
                    if title == t("core-title-open-data") {
                        self.front_active_data();
                    }
                }
            }
        }
        // a check returned above: it writes no file
        if on_file {
            self.data_saved = self.session.dataset().cloned();
        }
    }

    /// Puts back the dataset and the data file from before the last change. Returns the syntax
    /// of the run taken back, if there was one.
    fn undo(&mut self) -> Option<String> {
        self.step(true)
    }

    /// Does again the run that undo took back, with the data file it had.
    fn redo(&mut self) -> Option<String> {
        self.step(false)
    }

    fn step(&mut self, undo: bool) -> Option<String> {
        if !self.runs.is_idle() {
            return None;
        }
        let syntax = match undo {
            true => self.session.undoable(),
            false => self.session.redoable(),
        }?
        .to_string();
        let was = active_name(&self.session);
        let file = self.data_file.clone();
        let file = match undo {
            true => self.session.undo_with_file(file),
            false => self.session.redo_with_file(file),
        }?;
        self.macros = session_macros(&self.session.log);
        self.follow_session(was, None);
        self.data_file = file;
        self.view.cell_edit = None;
        self.view.field_edit = None;
        self.view.data_changed();
        for view in self.windows.data_views() {
            view.cell_edit = None;
            view.field_edit = None;
            view.data_changed();
        }
        let first = syntax.lines().next().unwrap_or_default();
        let args = [("syntax", first.into())];
        self.status = Ok(match undo {
            true => t_args("status-undone", &args),
            false => t_args("status-redone", &args),
        });
        Some(syntax)
    }

    /// Puts the tables of a run in the output, or its errors in the status bar and, for a
    /// syntax window, in the window's error list.
    fn show(
        &mut self,
        result: Result<RunResult, Vec<Failure>>,
        origin: &str,
        editor: Option<WindowId>,
    ) -> bool {
        let from_editor = editor.is_some();
        let errors = match &result {
            Ok(r) => r.errors.clone(),
            Err(errors) => errors.clone(),
        };
        if let Some(w) = editor.and_then(|id| self.windows.syntax_mut(id)) {
            w.errors = errors.clone();
        }
        let result = result.map(|r| {
            let note = r.stop_note();
            let mut outputs = r.commands;
            // a run that stopped: the note goes after the output of its last command
            if let (Some(note), Some(last)) = (note, outputs.last_mut()) {
                last.tables.push(note);
            }
            outputs
        });
        match result {
            Ok(outputs) => {
                let mut shown = None;
                let mut added = Vec::new();
                follow_modified(&mut self.windows, &outputs);
                for (document, label, commands) in output_groups(outputs, &self.source, from_editor)
                {
                    let label = label.as_deref().unwrap_or(origin);
                    if let Some(id) = output_window(&self.windows, document.as_deref())
                        && let Some(o) = self.windows.output_mut(id)
                        && o.view.add_run(label, commands)
                    {
                        shown = Some(id);
                        added.push(id);
                    }
                }
                for id in added {
                    self.start_plugin(id, true);
                }
                if let Some(id) = shown {
                    self.front(id);
                }
                if !errors.is_empty() {
                    self.status = Err(error_text(&errors));
                    return false;
                }
                let last = self.session.log.last();
                let summary = last.and_then(|e| e.result.as_ref().ok());
                self.status = Ok(summary.cloned().unwrap_or_default());
                self.warnings = last.map_or(0, |e| e.warnings.len());
                if self.warnings > 0 {
                    self.show_log = true;
                }
                true
            }
            Err(errors) => {
                self.status = Err(error_text(&errors));
                false
            }
        }
    }

    /// Opens an output file into a new output window, through OUTPUT OPEN.
    fn open_output(&mut self, path: PathBuf) {
        self.add_recent(&path);
        let syntax = format!("OUTPUT OPEN FILE={}.", quote(&path.to_string_lossy()));
        self.run(&syntax, None, After::Show);
    }

    /// The document of an output window, with the file it was opened from or saved to, and
    /// whether it holds output not saved.
    fn output_document(&self, id: WindowId) -> Option<statscraft_engine::OutputDocument> {
        output_document(&self.session, &self.windows.output(id)?.document)
    }

    /// What closing an output window would lose.
    fn unsaved_output(&self, id: WindowId) -> Option<String> {
        unsaved_output(&self.session, &self.windows.output(id)?.document)
    }

    /// The syntax that saves the document of an output window: to its file, or with `ask` (or
    /// without a file) to one chosen now. None when no file was chosen.
    fn save_output_syntax(&mut self, id: WindowId, ask: bool) -> Option<String> {
        let document = self.output_document(id)?;
        let file = document.file.filter(|_| !ask);
        let path = file.or_else(|| {
            let dialog = self
                .file_dialog()
                .add_filter(t("filter-statscraft-output"), &["scout"]);
            let mut path = dialog.save_file()?;
            if path.extension().is_none() {
                path.set_extension("scout");
            }
            Some(path)
        })?;
        self.add_recent(&path);
        let file = quote(&path.to_string_lossy());
        Some(format!(
            "OUTPUT SAVE NAME={} OUTFILE={file}.",
            document.name
        ))
    }

    /// File > Save output and Save output as: the document of an output window, through
    /// OUTPUT SAVE.
    fn save_output(&mut self, id: WindowId, ask: bool) {
        if let Some(syntax) = self.save_output_syntax(id, ask) {
            self.run(&syntax, None, After::Show);
        }
    }

    /// Deletes the selected tables of an output window from its document, then from the
    /// window, so both always hold the same items.
    fn delete_output(&mut self, id: WindowId) {
        if !self.runs.is_idle() {
            // the run works on a copy of the session that still has them
            self.status = Err(t("status-wait-to-delete-output").into());
            return;
        }
        if let Some(o) = self.windows.output_mut(id)
            && let Err(e) = delete_selected(&mut self.session, o)
        {
            self.status = Err(e);
        }
    }

    /// File > New > Data: NEW FILE, so the next variable starts a new dataset in an empty
    /// window. Active data without a name gets one first (DATASET NAME), so it stays open in
    /// its window as data opened from a file does.
    fn new_data(&mut self) {
        if !self.runs.is_idle() {
            self.status = Err(t("status-wait-for-new-data").into());
            return;
        }
        if self.session.dataset().is_some() && active_name(&self.session).is_none() {
            let name = self.session.next_dataset_name();
            self.run(&format!("DATASET NAME {name}."), None, After::Show);
        }
        self.run("NEW FILE.", None, After::NewData);
    }

    /// The empty data window (opened when there is none) to the front, on its Variable View.
    fn open_empty_data(&mut self) {
        let id = match self.windows.with_dataset(None) {
            Some(id) => id,
            None => self.windows.open(Kind::Data(Box::default())),
        };
        if let Some(w) = self.windows.data_mut(id) {
            w.view.tab = Tab::Variables;
        }
        // the window being drawn has its view lent to `self.view`
        if id == self.here {
            self.view.tab = Tab::Variables;
        }
        self.front(id);
    }

    fn open_data(&mut self, path: PathBuf) {
        let get = format!("GET FILE={}.", quote(&path.to_string_lossy()));
        self.open_named(get, After::OpenData(path));
    }

    /// Runs syntax that reads data (GET, GET DATA) with a DATASET NAME after it, so the data
    /// open before stays open. It waits until nothing runs: the name (DataSet2) is taken when
    /// the open starts, so data opened together does not get the same name.
    fn open_named(&mut self, open: String, after: After) {
        if !self.runs.is_idle() {
            self.opens.push_back((open, after));
            return;
        }
        let syntax = self.session.open_syntax(&open);
        self.run_replacing(syntax, after);
    }

    /// Runs syntax that makes another dataset active (DATASET ACTIVATE, GET). The active
    /// dataset closes then when it has no name, as the manual describes; when it holds changes
    /// not saved, the question comes first.
    fn run_replacing(&mut self, syntax: String, after: After) {
        let lost = match active_name(&self.session) {
            Some(_) => None,
            None => self.unsaved_of(None),
        };
        match lost {
            None => self.run(&syntax, None, after),
            Some(item) if self.ask.is_none() => {
                let then = Then::Replace(self.here, syntax, Box::new(after));
                self.ask = Some(Ask::Unsaved(vec![item], then));
            }
            // another question is open: this waits for nothing and is dropped
            Some(_) => self.drop_activation(&after),
        }
    }

    /// An activation that will not run after all.
    fn drop_activation(&mut self, after: &After) {
        if let After::Activate(name) = after
            && same(self.activating.as_deref(), Some(name))
        {
            self.activating = None;
        }
    }

    /// A click in a data window makes its dataset active, through syntax, unless it is active
    /// or being activated already, or a question is open.
    fn click_activate(&mut self, id: WindowId) {
        if self.ask.is_some() {
            return;
        }
        let Some(name) = self.windows.data(id).and_then(|w| w.dataset.clone()) else {
            return;
        };
        let active = active_name(&self.session);
        if let Some(syntax) = activation(&name, active.as_deref(), self.activating.as_deref()) {
            self.activating = Some(name.clone());
            self.run_replacing(syntax, After::Activate(name));
        }
    }

    /// The active dataset once the activation clicked for has run.
    fn will_be_active(&self) -> Option<String> {
        self.activating
            .clone()
            .or_else(|| active_name(&self.session))
    }

    /// Brings the data window of the active dataset to the front.
    fn front_active_data(&mut self) {
        let active = active_name(&self.session);
        if let Some(id) = self.windows.with_dataset(active.as_deref()) {
            self.front(id);
        }
    }

    /// The file a dataset was opened from or saved to, and its data as that left it. None
    /// names the active dataset without a name.
    fn file_of(&self, name: Option<&str>) -> (Option<&Path>, Option<&Dataset>) {
        if same(name, active_name(&self.session).as_deref()) {
            return (self.data_file.as_deref(), self.data_saved.as_ref());
        }
        let kept = self
            .data_files
            .iter()
            .find(|(n, _)| same(Some(n), name))
            .map(|(_, f)| f);
        kept.map_or((None, None), |(file, saved)| {
            (file.as_deref(), saved.as_ref())
        })
    }

    /// What closing a dataset would lose: its changes since its file was opened or saved.
    fn unsaved_of(&self, name: Option<&str>) -> Option<String> {
        let data = dataset_named(&self.session, name);
        let (file, saved) = self.file_of(name);
        unsaved_data(data, saved, file, name).pop()
    }

    /// The syntax that closes the dataset of a data window; None for an empty window.
    fn close_data(&self, name: Option<&str>) -> Option<String> {
        let shown = shown_datasets(&self.session);
        let other = shown
            .iter()
            .flatten()
            .find(|o| !same(Some(o), name))
            .map(String::as_str);
        let has_data = dataset_named(&self.session, name).is_some();
        close_data(name, self.will_be_active().as_deref(), has_data, other)
    }

    /// Files dropped on the window from the file manager.
    fn open_dropped(&mut self, paths: Vec<PathBuf>) {
        let drop = dropped(paths);
        if let Some(path) = drop.syntax {
            self.load_syntax(path);
        }
        for path in drop.output {
            self.open_output(path);
        }
        match drop.data {
            Some(path) if is_data_file(&path) => self.open_data(path),
            Some(path) => {
                self.settings.remember_folder(&path);
                self.open_dialog(Dialog::ImportData(ImportData::new(&path)));
            }
            None => {}
        }
        if let Some(note) = drop.note {
            self.status = Err(note);
        }
    }

    fn save_data(&mut self, path: PathBuf) {
        let syntax = format!("SAVE OUTFILE={}.", quote(&path.to_string_lossy()));
        self.run(&syntax, None, After::SaveData(path));
    }

    /// Opens a syntax file in a new syntax window, or brings the window that has it to the
    /// front.
    fn load_syntax(&mut self, path: PathBuf) {
        if let Some(id) = self.windows.with_file(&path) {
            self.front(id);
            return;
        }
        let text = std::fs::read(&path).map_err(|e| e.to_string());
        match text.and_then(|bytes| statscraft_syntax::decode_syntax(&bytes, None)) {
            Ok(text) => {
                self.add_recent(&path);
                self.windows.open_syntax(text, Some(&path));
            }
            Err(e) => self.status = Err(format!("{}: {e}", file_name(&path))),
        }
    }

    /// Saves the syntax of a window to a file; false when it was not saved.
    fn save_syntax(&mut self, id: WindowId, path: PathBuf) -> bool {
        let Some(w) = self.windows.syntax_mut(id) else {
            return false;
        };
        match std::fs::write(&path, &w.text) {
            Ok(()) => {
                w.saved = w.text.clone();
                self.status = Ok(t_args(
                    "status-saved-syntax",
                    &[("file", path.display().to_string().into())],
                ));
                w.file = Some(path.clone());
                self.add_recent(&path);
                true
            }
            Err(e) => {
                self.status = Err(format!("{}: {e}", file_name(&path)));
                false
            }
        }
    }

    /// Saves a syntax window to its file, or to one chosen now; false when it was not saved.
    fn save_syntax_now(&mut self, id: WindowId) -> bool {
        match self.windows.syntax(id).map(|w| w.file.clone()) {
            Some(Some(path)) => self.save_syntax(id, path),
            Some(None) => self.save_syntax_as(id),
            None => false,
        }
    }

    fn save_syntax_as(&mut self, id: WindowId) -> bool {
        match self
            .file_dialog()
            .add_filter(t("filter-syntax"), &["sps"])
            .save_file()
        {
            Some(path) => self.save_syntax(id, path),
            None => false,
        }
    }

    /// Brings a window to the front. A window not drawn yet opens in front anyway; a command
    /// to it now would make egui start its viewport without its title and size, and eframe
    /// would then have to make that native window again.
    fn front(&self, id: WindowId) {
        if self.windows.get(id).is_none_or(|w| w.size.is_none()) {
            return;
        }
        let viewport = self.windows.viewport(id);
        self.ctx
            .send_viewport_cmd_to(viewport, egui::ViewportCommand::Focus);
    }

    /// The dataset that File > Save data saves: the one of the data window, else the active one.
    fn data_here(&self) -> Option<String> {
        match self.windows.data(self.here) {
            Some(w) => w.dataset.clone(),
            None => active_name(&self.session),
        }
    }

    /// The output window that File > Export output exports: this one, else the designated one.
    fn output_here(&self) -> Option<WindowId> {
        match self.windows.output(self.here) {
            Some(_) => Some(self.here),
            None => self.windows.designated_output(),
        }
    }

    fn menu(&mut self, ui: &mut Ui) {
        let has_data = window_data(&self.session, &self.windows, self.here).is_some();
        let output = self.output_here();
        let has_output = output
            .and_then(|id| self.windows.output(id))
            .is_some_and(|o| !o.view.is_empty());
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(t("menu-file"), |ui| {
                if ui.button(t("menu-open-data")).clicked()
                    && let Some(path) = self
                        .file_dialog()
                        .add_filter(t("filter-data-files"), &["sav", "zsav"])
                        .add_filter(t("filter-excel-workbooks"), &["xlsx", "xlsm", "xls"])
                        .add_filter(t("filter-text-files"), &["csv", "txt", "tab", "dat"])
                        .add_filter(t("filter-stata-files"), &["dta"])
                        .pick_file()
                {
                    let stata = path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("dta"));
                    if is_data_file(&path) {
                        self.open_data(path);
                    } else if stata {
                        // not the dataset's file: Save data must not write a .sav file there
                        self.settings.remember_folder(&path);
                        let get = format!("GET STATA FILE={}.", quote(&path.to_string_lossy()));
                        self.open_named(get, After::Show);
                    } else {
                        // the folder is kept even when the dialog is cancelled
                        self.settings.remember_folder(&path);
                        self.open_dialog(Dialog::ImportData(ImportData::new(&path)));
                    }
                }
                if ui
                    .add_enabled(has_data, egui::Button::new(t("menu-save-data")))
                    .clicked()
                {
                    let name = self.data_here();
                    match self.file_of(name.as_deref()).0.map(Path::to_path_buf) {
                        Some(path) => self.save_data(path),
                        None => self.save_data_as(),
                    }
                }
                if ui
                    .add_enabled(has_data, egui::Button::new(t("menu-save-data-as")))
                    .clicked()
                {
                    self.save_data_as();
                }
                if ui
                    .add_enabled(has_data, egui::Button::new(t("menu-export-data")))
                    .clicked()
                {
                    self.open_dialog(Dialog::ExportData(Default::default()));
                }
                if ui
                    .add_enabled(has_data, egui::Button::new(t("menu-apply-data-dictionary")))
                    .clicked()
                {
                    self.open_dialog(Dialog::Advanced(Advanced::CopyDictionary(
                        Default::default(),
                    )));
                }
                ui.separator();
                ui.menu_button(t("menu-new"), |ui| {
                    if ui.button(t("menu-data")).clicked() {
                        self.new_data();
                    }
                    if ui.button(t("menu-syntax")).clicked() {
                        self.windows.open_syntax(String::new(), None);
                    }
                    if ui.button(t("menu-output")).clicked() {
                        self.run("OUTPUT NEW.", None, After::Show);
                    }
                });
                if ui.button(t("menu-open-syntax")).clicked()
                    && let Some(path) = self
                        .file_dialog()
                        .add_filter(t("filter-syntax"), &["sps"])
                        .pick_file()
                {
                    self.load_syntax(path);
                }
                if ui.button(t("menu-open-output")).clicked()
                    && let Some(path) = self
                        .file_dialog()
                        .add_filter(t("filter-statscraft-output"), &["scout"])
                        .pick_file()
                {
                    self.open_output(path);
                }
                let recent = self.settings.recent.clone();
                ui.add_enabled_ui(!recent.is_empty(), |ui| {
                    ui.menu_button(t("menu-recent-files"), |ui| {
                        for path in recent {
                            let name = path.file_name().map_or_else(
                                || path.display().to_string(),
                                |n| n.to_string_lossy().into_owned(),
                            );
                            if ui
                                .button(name)
                                .on_hover_text(path.display().to_string())
                                .clicked()
                            {
                                if is_syntax_file(&path) {
                                    self.load_syntax(path);
                                } else if is_output_file(&path) {
                                    self.open_output(path);
                                } else {
                                    self.open_data(path);
                                }
                            }
                        }
                    });
                });
                let syntax = self.windows.syntax(self.here).is_some();
                if ui
                    .add_enabled(syntax, egui::Button::new(t("menu-save-syntax")))
                    .clicked()
                {
                    self.save_syntax_now(self.here);
                }
                if ui
                    .add_enabled(syntax, egui::Button::new(t("menu-save-syntax-as")))
                    .clicked()
                {
                    self.save_syntax_as(self.here);
                }
                ui.separator();
                if ui
                    .add_enabled(output.is_some(), egui::Button::new(t("menu-save-output")))
                    .clicked()
                    && let Some(id) = output
                {
                    self.save_output(id, false);
                }
                if ui
                    .add_enabled(
                        output.is_some(),
                        egui::Button::new(t("menu-save-output-as")),
                    )
                    .clicked()
                    && let Some(id) = output
                {
                    self.save_output(id, true);
                }
                if ui
                    .add_enabled(has_output, egui::Button::new(t("menu-export")))
                    .clicked()
                    && let Some(id) = output
                {
                    self.open_export(id, false, self.here);
                }
                ui.menu_button(t("menu-output-management"), |ui| {
                    if ui.button(t("menu-start")).clicked() {
                        self.open_dialog(Dialog::Advanced(Advanced::Oms(Default::default())));
                    }
                    if ui.button(t("menu-end")).clicked() {
                        self.open_dialog(Dialog::Advanced(Advanced::Omsend(Default::default())));
                    }
                });
                ui.separator();
                if ui.button(t("menu-close")).clicked() {
                    self.close_window(self.here);
                }
                if ui.button(t("menu-exit")).clicked() {
                    self.quit(self.here);
                }
            });
            ui.menu_button(t("menu-edit"), |ui| {
                let idle = self.runs.is_idle();
                let undo = self.session.undoable().map(str::to_string);
                let redo = self.session.redoable().map(str::to_string);
                let steps = [
                    (t("menu-undo"), undo, "Ctrl+Z", true),
                    (t("menu-redo"), redo, "Ctrl+Y", false),
                ];
                for (verb, syntax, shortcut, is_undo) in steps {
                    let button = egui::Button::new(step_label(verb, syntax.as_deref()))
                        .shortcut_text(shortcut);
                    let response = ui.add_enabled(idle && syntax.is_some(), button);
                    let response = match &syntax {
                        Some(syntax) => response.on_hover_text(syntax),
                        None => response,
                    };
                    if response.clicked() {
                        match is_undo {
                            true => self.undo(),
                            false => self.redo(),
                        };
                    }
                }
                ui.separator();
                if let Some(w) = self.windows.syntax_mut(self.here) {
                    for (label, shortcut, replace) in [
                        (t("menu-find"), "Ctrl+F", false),
                        (t("menu-replace"), "Ctrl+H", true),
                    ] {
                        let button = egui::Button::new(label).shortcut_text(shortcut);
                        if ui.add(button).clicked() {
                            w.open_find(replace);
                        }
                    }
                    ui.separator();
                }
                if ui.button(t("menu-settings")).clicked() {
                    self.settings_section = Some(Section::default());
                    self.popups = self.here;
                }
            });
            ui.menu_button(t("menu-data"), |ui| {
                let data = window_data(&self.session, &self.windows, self.here);
                let weight = data.and_then(|d| d.weight_variable()).map(str::to_string);
                let split = SplitFile::current(data.and_then(|d| d.split_file()));
                for (label, dialog) in [
                    (
                        t("menu-define-multiple-response-sets"),
                        Dialog::Mrsets(Default::default()),
                    ),
                    (t("menu-sort-cases"), Dialog::SortCases(Default::default())),
                    (
                        t("menu-sort-variables"),
                        Dialog::SortVariables(Default::default()),
                    ),
                    (
                        t("menu-restructure"),
                        Dialog::Restructure(Default::default()),
                    ),
                    (t("menu-split-file"), Dialog::SplitFile(split)),
                    (
                        t("menu-select-cases"),
                        Dialog::SelectCases(Default::default()),
                    ),
                    (
                        t("menu-select-cases-by-time-range"),
                        Dialog::Advanced(Advanced::TimeSeries(Box::new(TimeSeries::Range(
                            TimeRange::new(false),
                        )))),
                    ),
                    (
                        t("menu-weight-cases"),
                        Dialog::WeightCases(WeightCases::current(weight.as_deref())),
                    ),
                    (
                        t("menu-aggregate"),
                        Dialog::Aggregate(Default::default(), 0),
                    ),
                    (
                        t("menu-define-dates"),
                        Dialog::Advanced(Advanced::TimeSeries(Box::new(TimeSeries::Dates(
                            Default::default(),
                        )))),
                    ),
                ] {
                    if ui.add_enabled(has_data, egui::Button::new(label)).clicked() {
                        self.open_dialog(dialog);
                    }
                }
                ui.menu_button(t("menu-orthogonal-design"), |ui| {
                    // a plan is made from typed factors, so Generate needs no data
                    if ui.button(t("menu-generate")).clicked() {
                        self.open_dialog(Dialog::Advanced(Advanced::Conjoint(Box::new(
                            Design::Generate(Default::default()),
                        ))));
                    }
                    if ui
                        .add_enabled(has_data, egui::Button::new(t("menu-display")))
                        .clicked()
                    {
                        self.open_dialog(Dialog::Advanced(Advanced::Conjoint(Box::new(
                            Design::Display(Default::default()),
                        ))));
                    }
                });
                ui.add_enabled_ui(has_data, |ui| {
                    ui.menu_button(t("menu-validation"), |ui| {
                        if ui.button(t("menu-validate-data")).clicked() {
                            self.open_dialog(Dialog::Advanced(Advanced::Validate(
                                Default::default(),
                            )));
                        }
                    });
                    if ui.button(t("menu-compare-datasets")).clicked() {
                        self.open_dialog(Dialog::Advanced(Advanced::Compare(Default::default())));
                    }
                    ui.menu_button(t("menu-merge-files"), |ui| {
                        for (label, add_variables) in [
                            (t("menu-add-cases"), false),
                            (t("menu-add-variables"), true),
                        ] {
                            if ui.button(label).clicked() {
                                self.open_dialog(Dialog::MergeFiles(MergeFiles {
                                    add_variables,
                                    ..Default::default()
                                }));
                            }
                        }
                    });
                });
            });
            ui.menu_button(t("menu-analyze"), |ui| {
                ui.add_enabled_ui(has_data, |ui| {
                    ui.menu_button(t("menu-reports"), |ui| {
                        for (label, dialog) in [
                            (t("menu-codebook"), Advanced::Codebook(Default::default())),
                            (
                                t("menu-case-summaries"),
                                Advanced::Summarize(Default::default()),
                            ),
                            (t("menu-olap-cubes"), Advanced::Olap(Default::default())),
                        ] {
                            if ui.button(label).clicked() {
                                self.open_dialog(Dialog::Advanced(dialog));
                            }
                        }
                    });
                });
                // these take typed numbers, so they need no data
                ui.menu_button(t("menu-power-analysis"), |ui| {
                    for (menu, items) in power_menu() {
                        ui.menu_button(menu, |ui| {
                            for (label, kind) in items {
                                if ui.button(label).clicked() {
                                    let d = PowerAnalysis::new(kind);
                                    self.open_dialog(Dialog::Advanced(Advanced::Power(Box::new(
                                        d,
                                    ))));
                                }
                            }
                        });
                    }
                });
                // typed distributions and expressions, so no data is needed
                ui.menu_button(t("menu-simulation"), |ui| {
                    for (label, dialog) in [
                        (
                            t("menu-build-simulation-plan"),
                            Simulation::Plan(Default::default()),
                        ),
                        (
                            t("menu-run-simulation"),
                            Simulation::Run(Default::default()),
                        ),
                    ] {
                        if ui.button(label).clicked() {
                            self.open_dialog(Dialog::Advanced(Advanced::Simulation(Box::new(
                                dialog,
                            ))));
                        }
                    }
                });
                ui.add_enabled_ui(has_data, |ui| {
                    ui.menu_button(t("menu-descriptive-statistics"), |ui| {
                        for (label, dialog) in [
                            (
                                t("menu-frequencies"),
                                Dialog::Frequencies(Default::default()),
                            ),
                            (
                                t("menu-descriptives"),
                                Dialog::Descriptives(Default::default()),
                            ),
                            (t("menu-explore"), Dialog::Explore(Default::default())),
                            (t("menu-crosstabs"), Dialog::Crosstabs(Default::default())),
                            (
                                t("menu-ratio"),
                                Dialog::Advanced(Advanced::Ratio(Default::default())),
                            ),
                        ] {
                            if ui.button(label).clicked() {
                                self.open_dialog(dialog);
                            }
                        }
                    });
                    ui.menu_button(t("menu-bayesian-statistics"), |ui| {
                        for (label, kind) in bayes_menu() {
                            if ui.button(label).clicked() {
                                let d = Box::new(Bayesian::new(kind));
                                self.open_dialog(Dialog::Advanced(Advanced::Bayes(d)));
                            }
                        }
                    });
                });
                if ui
                    .add_enabled(has_data, egui::Button::new(t("menu-custom-tables")))
                    .clicked()
                {
                    self.open_dialog(Dialog::CustomTables(Default::default(), Default::default()));
                }
                ui.add_enabled_ui(has_data, |ui| {
                    ui.menu_button(t("menu-compare-means"), |ui| {
                        for (label, dialog) in [
                            (t("menu-means"), Dialog::Means(Default::default())),
                            (
                                t("menu-one-sample-t-test"),
                                Dialog::TTest(TTest::new(TTestKind::OneSample)),
                            ),
                            (
                                t("menu-independent-samples-t-test"),
                                Dialog::TTest(TTest::new(TTestKind::Independent)),
                            ),
                            (
                                t("menu-paired-samples-t-test"),
                                Dialog::TTest(TTest::new(TTestKind::Paired)),
                            ),
                            (t("menu-one-way-anova"), Dialog::Oneway(Default::default())),
                            (
                                t("menu-proportions"),
                                Dialog::Advanced(Advanced::Proportions(Default::default())),
                            ),
                        ] {
                            if ui.button(label).clicked() {
                                self.open_dialog(dialog);
                            }
                        }
                    });
                    ui.menu_button(t("menu-general-linear-model"), |ui| {
                        if ui.button(t("menu-univariate")).clicked() {
                            self.open_dialog(Dialog::Univariate(Default::default()));
                        }
                        if ui.button(t("menu-multivariate")).clicked() {
                            self.open_dialog(Dialog::Univariate(Univariate::multivariate()));
                        }
                        if ui.button(t("menu-variance-components")).clicked() {
                            self.open_dialog(Dialog::VarianceComponents(Default::default()));
                        }
                        if ui.button(t("menu-repeated-measures")).clicked() {
                            self.open_dialog(Dialog::RepeatedMeasures(Default::default()));
                        }
                        if ui.button(t("menu-manova-classic")).clicked() {
                            self.open_dialog(Dialog::Advanced(
                                Advanced::Manova(Default::default()),
                            ));
                        }
                    });
                    ui.menu_button(t("menu-generalized-linear-models"), |ui| {
                        if ui
                            .button(t("menu-generalized-linear-models-dialog"))
                            .clicked()
                        {
                            self.open_dialog(Dialog::Advanced(
                                Advanced::Genlin(Default::default()),
                            ));
                        }
                    });
                    ui.menu_button(t("menu-mixed-models"), |ui| {
                        if ui.button(t("menu-linear")).clicked() {
                            self.open_dialog(Dialog::Advanced(Advanced::Mixed(Default::default())));
                        }
                        if ui.button(t("menu-generalized-linear")).clicked() {
                            self.open_dialog(Dialog::Advanced(Advanced::Glmm(Default::default())));
                        }
                    });
                    ui.menu_button(t("menu-correlate"), |ui| {
                        if ui.button(t("menu-bivariate")).clicked() {
                            self.open_dialog(Dialog::Correlations(Default::default()));
                        }
                        if ui.button(t("menu-partial")).clicked() {
                            self.open_dialog(Dialog::PartialCorr(Default::default()));
                        }
                        if ui.button(t("menu-distances")).clicked() {
                            self.open_dialog(Dialog::Advanced(Advanced::Distances(
                                Default::default(),
                            )));
                        }
                    });
                    ui.menu_button(t("menu-regression"), |ui| {
                        if ui.button(t("menu-linear")).clicked() {
                            self.open_dialog(Dialog::Regression(Default::default()));
                        }
                        if ui.button(t("menu-curve-estimation")).clicked() {
                            self.open_dialog(Dialog::Advanced(Advanced::Curve(Default::default())));
                        }
                        if ui.button(t("menu-quantile")).clicked() {
                            self.open_dialog(Dialog::QuantileRegression(Default::default()));
                        }
                        if ui.button(t("menu-binary-logistic")).clicked() {
                            self.open_dialog(Dialog::Logistic(Default::default()));
                        }
                        if ui.button(t("menu-optimal-scaling-catreg")).clicked() {
                            self.open_dialog(Dialog::Catreg(Default::default()));
                        }
                        if ui.button(t("menu-2-stage-least-squares")).clicked() {
                            self.open_dialog(Dialog::Advanced(Advanced::TimeSeries(Box::new(
                                TimeSeries::TwoSls(Default::default()),
                            ))));
                        }
                        for (label, dialog) in [
                            (
                                t("menu-multinomial-logistic"),
                                Advanced::Multinomial(Default::default()),
                            ),
                            (t("menu-ordinal"), Advanced::Ordinal(Default::default())),
                            (t("menu-probit"), Advanced::Probit(Default::default())),
                            (
                                t("menu-weight-estimation"),
                                Advanced::Wls(Default::default()),
                            ),
                            (
                                t("menu-partial-least-squares"),
                                Advanced::Pls(Default::default()),
                            ),
                        ] {
                            if ui.button(label).clicked() {
                                self.open_dialog(Dialog::Advanced(dialog));
                            }
                        }
                    });
                    ui.menu_button(t("menu-loglinear"), |ui| {
                        for (label, dialog) in [
                            (
                                t("menu-general"),
                                Advanced::Genlog(Box::new(GeneralLoglinear::new(false))),
                            ),
                            (
                                t("menu-logit"),
                                Advanced::Genlog(Box::new(GeneralLoglinear::new(true))),
                            ),
                            (
                                t("menu-model-selection"),
                                Advanced::Hiloglinear(Default::default()),
                            ),
                        ] {
                            if ui.button(label).clicked() {
                                self.open_dialog(Dialog::Advanced(dialog));
                            }
                        }
                    });
                    ui.menu_button(t("menu-classify"), |ui| {
                        if ui.button(t("menu-k-means-cluster")).clicked() {
                            self.open_dialog(Dialog::KMeans(Default::default()));
                        }
                        if ui.button(t("menu-hierarchical-cluster")).clicked() {
                            self.open_dialog(Dialog::Hierarchical(Default::default()));
                        }
                        if ui.button(t("menu-twostep-cluster")).clicked() {
                            self.open_dialog(Dialog::TwoStep(Default::default()));
                        }
                        if ui.button(t("menu-attribute-importance-aim")).clicked() {
                            self.open_dialog(Dialog::Aim(Default::default()));
                        }
                        if ui.button(t("menu-feature-selection-selectpred")).clicked() {
                            self.open_dialog(Dialog::FeatureSelection(Default::default()));
                        }
                        if ui.button(t("menu-identify-unusual-cases")).clicked() {
                            self.open_dialog(Dialog::Anomaly(Default::default()));
                        }
                        if ui.button(t("menu-discriminant")).clicked() {
                            self.open_dialog(Dialog::Discriminant(Default::default()));
                        }
                        if ui.button(t("menu-tree")).clicked() {
                            self.open_dialog(Dialog::Tree(Default::default()));
                        }
                        if ui.button(t("menu-roc-analysis")).clicked() {
                            self.open_dialog(Dialog::RocAnalysis(Default::default()));
                        }
                        if ui.button(t("menu-response-rate")).clicked() {
                            self.open_dialog(Dialog::ResponseRate(Default::default()));
                        }
                        if ui.button(t("menu-nearest-neighbor")).clicked() {
                            self.open_dialog(Dialog::Advanced(Advanced::Knn(Default::default())));
                        }
                        if ui.button(t("menu-naive-bayes")).clicked() {
                            self.open_dialog(Dialog::Advanced(Advanced::NaiveBayes(
                                Default::default(),
                            )));
                        }
                    });
                    ui.menu_button(t("menu-neural-networks"), |ui| {
                        if ui.button(t("menu-multilayer-perceptron")).clicked() {
                            self.open_dialog(Dialog::Mlp(Default::default()));
                        }
                        if ui.button(t("menu-radial-basis-function")).clicked() {
                            self.open_dialog(Dialog::Rbf(Default::default()));
                        }
                    });
                    ui.menu_button(t("menu-dimension-reduction"), |ui| {
                        if ui.button(t("menu-factor")).clicked() {
                            self.open_dialog(Dialog::FactorAnalysis(Default::default()));
                        }
                        if ui.button(t("menu-correspondence-analysis")).clicked() {
                            self.open_dialog(Dialog::Advanced(Advanced::Correspondence(
                                Default::default(),
                            )));
                        }
                        if ui.button(t("menu-multiple-correspondence")).clicked() {
                            self.open_dialog(Dialog::Advanced(Advanced::Mca(Default::default())));
                        }
                        if ui
                            .button(t("menu-categorical-principal-components"))
                            .clicked()
                        {
                            self.open_dialog(Dialog::Advanced(
                                Advanced::Catpca(Default::default()),
                            ));
                        }
                        ui.menu_button(t("menu-older-optimal-scaling-commands"), |ui| {
                            for (label, dialog) in [
                                (
                                    t("menu-homogeneity-analysis-homals"),
                                    Advanced::Homals(Default::default()),
                                ),
                                (
                                    t("menu-nonlinear-principal-components-princals"),
                                    Advanced::Princals(Box::new(LegacyScaling::new(
                                        ScalingKind::Princals,
                                    ))),
                                ),
                                (
                                    t("menu-nonlinear-canonical-correlation-overals"),
                                    Advanced::Overals(Box::new(LegacyScaling::new(
                                        ScalingKind::Overals,
                                    ))),
                                ),
                                (
                                    t("menu-correspondence-analysis-anacor-older-command"),
                                    Advanced::Anacor(Default::default()),
                                ),
                            ] {
                                if ui.button(label).clicked() {
                                    self.open_dialog(Dialog::Advanced(dialog));
                                }
                            }
                        });
                    });
                    ui.menu_button(t("menu-scale"), |ui| {
                        if ui.button(t("menu-reliability-analysis")).clicked() {
                            self.open_dialog(Dialog::Reliability(Default::default()));
                        }
                        for (label, dialog) in [
                            (
                                t("menu-multidimensional-scaling-proxscal"),
                                Advanced::Proxscal(Default::default()),
                            ),
                            (
                                t("menu-multidimensional-scaling-alscal"),
                                Advanced::Alscal(Default::default()),
                            ),
                            (
                                t("menu-multidimensional-unfolding-prefscal"),
                                Advanced::Prefscal(Default::default()),
                            ),
                            (
                                t("menu-weighted-kappa"),
                                Advanced::WeightedKappa(Default::default()),
                            ),
                            (
                                t("menu-fleiss-multirater-kappa"),
                                Advanced::Fleiss(Default::default()),
                            ),
                        ] {
                            if ui.button(label).clicked() {
                                self.open_dialog(Dialog::Advanced(dialog));
                            }
                        }
                    });
                    if ui.button(t("menu-conjoint")).clicked() {
                        self.open_dialog(Dialog::Advanced(Advanced::Conjoint(Box::new(
                            Design::Analysis(Default::default()),
                        ))));
                    }
                    ui.menu_button(t("menu-nonparametric-tests"), |ui| {
                        for (label, kind) in [
                            (t("menu-one-sample"), NpKind::OneSample),
                            (t("menu-independent-samples"), NpKind::Independent),
                            (t("menu-related-samples"), NpKind::Related),
                        ] {
                            if ui.button(label).clicked() {
                                self.open_dialog(Dialog::Advanced(Advanced::Nptests(Box::new(
                                    Nptests::new(kind),
                                ))));
                            }
                        }
                        ui.menu_button(t("menu-legacy-dialogs"), |ui| {
                            for kind in NparKind::ALL {
                                if ui.button(kind.menu()).clicked() {
                                    self.open_dialog(Dialog::NparTests(NparTests::new(kind)));
                                }
                            }
                        });
                    });
                    ui.menu_button(t("menu-survival"), |ui| {
                        for (label, dialog) in [
                            (
                                t("menu-life-tables"),
                                Advanced::LifeTables(Default::default()),
                            ),
                            (t("menu-kaplan-meier"), Advanced::Km(Default::default())),
                            (t("menu-cox-regression"), Advanced::Cox(Default::default())),
                        ] {
                            if ui.button(label).clicked() {
                                self.open_dialog(Dialog::Advanced(dialog));
                            }
                        }
                    });
                    ui.menu_button(t("menu-forecasting"), |ui| {
                        for (label, dialog) in forecasting_menu() {
                            if ui.button(label).clicked() {
                                self.open_dialog(Dialog::Advanced(Advanced::TimeSeries(Box::new(
                                    dialog,
                                ))));
                            }
                        }
                    });
                    ui.menu_button(t("menu-quality-control"), |ui| {
                        if ui.button(t("menu-control-charts")).clicked() {
                            self.open_dialog(Dialog::ControlCharts(Default::default()));
                        }
                    });
                    ui.menu_button(t("menu-multiple-response"), |ui| {
                        for (label, crosstabs) in
                            [(t("menu-frequencies"), false), (t("menu-crosstabs"), true)]
                        {
                            if ui.button(label).clicked() {
                                self.open_dialog(Dialog::MultResponse(MultResponse {
                                    crosstabs,
                                    ..Default::default()
                                }));
                            }
                        }
                    });
                    if ui.button(t("menu-missing-value-analysis")).clicked() {
                        self.open_dialog(Dialog::Advanced(Advanced::Mva(Default::default())));
                    }
                    ui.menu_button(t("menu-multiple-imputation"), |ui| {
                        for (label, patterns_only) in [
                            (t("menu-analyze-patterns"), true),
                            (t("menu-impute-missing-data-values"), false),
                        ] {
                            if ui.button(label).clicked() {
                                self.open_dialog(Dialog::Advanced(Advanced::Imputation(Box::new(
                                    Imputation::new(patterns_only),
                                ))));
                            }
                        }
                    });
                    ui.menu_button(t("menu-complex-samples"), |ui| {
                        let tables = |crosstabs| {
                            Advanced::Tables(SampleTables {
                                crosstabs,
                                ..Default::default()
                            })
                        };
                        for (label, dialog) in [
                            (
                                t("menu-sampling-plan"),
                                Advanced::Sampling(Default::default()),
                            ),
                            (
                                t("menu-select-a-sample"),
                                Advanced::Selection(Default::default()),
                            ),
                            (t("menu-analysis-plan"), Advanced::Plan(Default::default())),
                            (
                                t("menu-descriptives"),
                                Advanced::Descriptives(Default::default()),
                            ),
                            (t("menu-frequencies"), tables(false)),
                            (t("menu-crosstabs"), tables(true)),
                            (
                                t("menu-general-linear-model-dialog"),
                                Advanced::Model(Box::new(SampleModel::new(false))),
                            ),
                            (
                                t("menu-logistic-regression"),
                                Advanced::Model(Box::new(SampleModel::new(true))),
                            ),
                            (
                                t("menu-ordinal-regression"),
                                Advanced::Model(Box::new(SampleModel::new_ordinal())),
                            ),
                            (
                                t("menu-cox-regression"),
                                Advanced::Model(Box::new(SampleModel::new_cox())),
                            ),
                        ] {
                            if ui.button(label).clicked() {
                                self.open_dialog(Dialog::Advanced(dialog));
                            }
                        }
                    });
                });
            });
            ui.menu_button(t("menu-graphs"), |ui| {
                for (label, dialog) in [
                    (
                        t("menu-chart-builder"),
                        Dialog::ChartBuilder(Default::default()),
                    ),
                    (
                        t("menu-p-p-plots"),
                        Dialog::ProbabilityPlot(ProbabilityPlot::new(true)),
                    ),
                    (
                        t("menu-q-q-plots"),
                        Dialog::ProbabilityPlot(ProbabilityPlot::new(false)),
                    ),
                    (t("menu-roc-curve"), Dialog::RocCurve(Default::default())),
                    (
                        t("menu-case-plots"),
                        Dialog::Advanced(Advanced::TimeSeries(Box::new(TimeSeries::Chart(
                            SeriesChart::new(true),
                        )))),
                    ),
                ] {
                    if ui.add_enabled(has_data, egui::Button::new(label)).clicked() {
                        self.open_dialog(dialog);
                    }
                }
            });
            ui.menu_button(t("menu-transform"), |ui| {
                if ui
                    .add_enabled(has_data, egui::Button::new(t("menu-compute-variable")))
                    .clicked()
                {
                    self.open_dialog(Dialog::Compute(Default::default(), String::new()));
                }
                if ui
                    .add_enabled(has_data, egui::Button::new(t("menu-recode")))
                    .clicked()
                {
                    self.open_dialog(Dialog::Recode(Default::default(), Default::default()));
                }
                if ui
                    .add_enabled(
                        has_data,
                        egui::Button::new(t("menu-count-values-within-cases")),
                    )
                    .clicked()
                {
                    self.open_dialog(Dialog::Count(
                        Default::default(),
                        String::new(),
                        Default::default(),
                    ));
                }
                ui.separator();
                for (label, dialog) in [
                    (t("menu-rank-cases"), Dialog::Rank(Default::default())),
                    (
                        t("menu-optimal-binning"),
                        Dialog::OptimalBinning(Default::default()),
                    ),
                    (
                        t("menu-prepare-data-for-modeling-adp"),
                        Dialog::PrepareData(Default::default()),
                    ),
                    (
                        t("menu-automatic-recode"),
                        Dialog::Autorecode(Default::default()),
                    ),
                    (
                        t("menu-create-time-series"),
                        Dialog::Advanced(Advanced::TimeSeries(Box::new(TimeSeries::Create(
                            Default::default(),
                        )))),
                    ),
                ] {
                    if ui.add_enabled(has_data, egui::Button::new(label)).clicked() {
                        self.open_dialog(dialog);
                    }
                }
            });
            ui.menu_button(t("menu-window"), |ui| self.window_menu(ui));
            ui.menu_button(t("menu-help"), |ui| {
                if ui
                    .button(t("menu-documentation"))
                    .on_hover_text(DOCS)
                    .clicked()
                {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(DOCS));
                }
                if ui.button(t("menu-about-statscraft")).clicked() {
                    self.about = true;
                    self.popups = self.here;
                }
                ui.separator();
                self.updates.menu_items(ui);
            });
        });
    }

    /// A file dialog that opens in the folder of the last one.
    fn file_dialog(&self) -> rfd::FileDialog {
        file_dialog(&self.settings.folder)
    }

    /// Puts a file opened or saved first in the recent files, and keeps its folder for the
    /// next file dialog.
    fn add_recent(&mut self, path: &Path) {
        self.settings.remember_folder(path);
        self.settings.add_recent(path);
        // the window works on without them
        let _ = self.settings.save();
    }

    fn open_dialog(&mut self, mut dialog: Dialog) {
        if let Dialog::MultResponse(d) = &mut dialog {
            d.groups = self.groups.clone();
        }
        // the dialogs show in the window they were opened from, and work on its data
        self.popups = self.here;
        self.dialog = Some(dialog);
        self.picked.clear();
        self.filter.clear();
    }

    fn save_data_as(&mut self) {
        if let Some(path) = self.data_file_dialog() {
            self.save_data(path);
        }
    }

    fn data_file_dialog(&self) -> Option<PathBuf> {
        self.file_dialog()
            .add_filter(t("filter-data-file"), &["sav"])
            .add_filter(t("filter-compressed-data-file"), &["zsav"])
            .save_file()
    }

    /// The datasets with changes not saved, the active one first.
    fn unsaved_datasets(&self) -> Vec<Option<String>> {
        let shown = shown_datasets(&self.session).into_iter();
        shown
            .filter(|name| self.unsaved_of(name.as_deref()).is_some())
            .collect()
    }

    /// What would be lost if the program ended now: every dataset, then the syntax of every
    /// window, then the output.
    fn unsaved(&self) -> Vec<String> {
        let data = self.unsaved_datasets().into_iter();
        let mut items: Vec<String> = data
            .filter_map(|name| self.unsaved_of(name.as_deref()))
            .collect();
        items.extend(self.windows.unsaved());
        let ids = self.windows.ids().into_iter();
        items.extend(ids.filter_map(|id| self.unsaved_output(id)));
        items
    }

    /// The Window menu: every open window, where a click brings it to the front, and the
    /// designated syntax window (marked +), which takes pasted syntax.
    fn window_menu(&mut self, ui: &mut Ui) {
        let mut chosen = None;
        for w in self.windows.iter() {
            let name = self.window_name(w.id);
            let name = if w.designated {
                format!("{name} +")
            } else {
                name
            };
            if ui.selectable_label(w.id == self.here, name).clicked() {
                chosen = Some(w.id);
            }
        }
        if let Some(id) = chosen {
            self.front(id);
        }
        ui.separator();
        let designated = self.windows.get(self.here).is_some_and(|w| w.designated);
        let output = self.windows.output(self.here).map(|o| o.document.clone());
        let designate =
            (self.windows.syntax(self.here).is_some() || output.is_some()) && !designated;
        if ui
            .add_enabled(designate, egui::Button::new(t("menu-designate-window")))
            .clicked()
        {
            match output {
                // the session's designated document follows, and the window with it
                Some(document) => {
                    let syntax = format!("OUTPUT ACTIVATE {document}.");
                    self.run(&syntax, None, After::Show);
                }
                None => self.windows.designate(self.here),
            }
        }
    }

    /// The name of a window, in its title bar and the Window menu. A data window names its
    /// file and dataset, and says when its dataset is the active one.
    fn window_name(&self, id: WindowId) -> String {
        match self.windows.get(id).map(|w| &w.kind) {
            Some(Kind::Syntax(s)) => s.name(),
            Some(Kind::Output(o)) => o.document.clone(),
            Some(Kind::Data(d)) => {
                let name = d.dataset.as_deref();
                if dataset_named(&self.session, name).is_none() {
                    return t("window-data").into();
                }
                let file = self.file_of(name).0.and_then(Path::file_name);
                let file = file.map(|f| f.to_string_lossy().into_owned());
                let title = match (file, name) {
                    (Some(file), Some(name)) => format!("{file} [{name}]"),
                    (Some(file), None) => file,
                    (None, Some(name)) => name.to_string(),
                    (None, None) => t("window-untitled").into(),
                };
                match same(name, active_name(&self.session).as_deref()) {
                    true => t_args("window-active", &[("title", title.into())]),
                    false => title,
                }
            }
            None => String::new(),
        }
    }

    /// File > Close and the close button of a window. Closing the last window quits; a window
    /// with unsaved syntax or data asks first.
    fn close_window(&mut self, id: WindowId) {
        if self.ask.is_some() || self.windows.get(id).is_some_and(|w| w.closing) {
            return;
        }
        let data = self.windows.data(id).map(|w| w.dataset.clone());
        let item = data.and_then(|name| self.unsaved_of(name.as_deref()));
        let item = item.or_else(|| self.unsaved_output(id));
        match self.windows.closing(id, item) {
            Closing::Quit => self.quit(id),
            Closing::Ask(items) => self.ask = Some(Ask::Unsaved(items, Then::Close(id))),
            Closing::Close => self.close_now(id),
        }
    }

    /// Closes a window without a question. A data window closes its dataset and an output
    /// window its document, through syntax; the window goes once that has run.
    fn close_now(&mut self, id: WindowId) {
        if let Some(name) = self.windows.data(id).map(|w| w.dataset.clone()) {
            match self.close_data(name.as_deref()) {
                Some(syntax) => self.run(&syntax, None, After::CloseWindow(id)),
                None => self.drop_window(id),
            }
        } else if let Some(document) = self.windows.output(id).map(|o| o.document.clone()) {
            let syntax = format!("OUTPUT CLOSE {document}.");
            self.run(&syntax, None, After::CloseWindow(id));
        } else {
            self.drop_window(id);
        }
    }

    /// Save chosen before a data window closes: its dataset is saved, made active first when
    /// it is not, then closed. False when no file was chosen.
    fn save_and_close(&mut self, id: WindowId) -> bool {
        let Some(name) = self.windows.data(id).map(|w| w.dataset.clone()) else {
            return false;
        };
        let file = self.file_of(name.as_deref()).0.map(Path::to_path_buf);
        let Some(path) = file.or_else(|| self.data_file_dialog()) else {
            return false;
        };
        let activate = !same(name.as_deref(), self.will_be_active().as_deref());
        let mut syntax = String::new();
        if let Some(name) = name.as_deref().filter(|_| activate) {
            syntax = syntax_window::activate(name) + "\n";
        }
        syntax.push_str(&format!("SAVE OUTFILE={}.", quote(&path.to_string_lossy())));
        // closed as the active dataset, which it is by then
        let shown = shown_datasets(&self.session);
        let other = shown
            .iter()
            .flatten()
            .find(|o| !same(Some(o), name.as_deref()));
        if let Some(close) = close_data(
            name.as_deref(),
            name.as_deref(),
            true,
            other.map(|o| o.as_str()),
        ) {
            syntax = format!("{syntax}\n{close}");
        }
        match activate {
            true => self.run_replacing(syntax, After::CloseWindow(id)),
            false => self.run(&syntax, None, After::CloseWindow(id)),
        }
        true
    }

    /// Takes a window away. When the root drew it, the root draws the next window, in that
    /// window's place. The last window is never taken away: the program ends with it.
    fn drop_window(&mut self, id: WindowId) {
        if self.windows.ids() == [id] {
            return self.quit(id);
        }
        let root = self.windows.root();
        self.windows.close(id);
        self.windows_closed(root, &[id]);
    }

    /// After windows closed: the dialogs show in the root when theirs closed, and when the root
    /// drew one of them, it draws the next window, in that window's place.
    fn windows_closed(&mut self, root: WindowId, closed: &[WindowId]) {
        if closed.contains(&self.popups) {
            self.popups = self.windows.root();
        }
        if closed.contains(&root) {
            let viewport = egui::ViewportId::ROOT;
            if let Some(w) = self.windows.get(self.windows.root()) {
                if let Some(position) = w.position {
                    let command = egui::ViewportCommand::OuterPosition(position);
                    self.ctx.send_viewport_cmd_to(viewport, command);
                }
                if let Some(size) = w.size {
                    let command = egui::ViewportCommand::InnerSize(size);
                    self.ctx.send_viewport_cmd_to(viewport, command);
                }
            }
            self.ctx
                .send_viewport_cmd_to(viewport, egui::ViewportCommand::Focus);
        }
    }

    /// File > Exit, the close of the last window and the update installer: with unsaved work
    /// anywhere, the question comes first, in window `here`.
    fn quit(&mut self, here: WindowId) {
        if self.ask.is_some() {
            return;
        }
        let items = self.unsaved();
        if items.is_empty() {
            self.end();
        } else {
            self.ask = Some(Ask::Unsaved(items, Then::Quit(here)));
        }
    }

    /// Ends the program: the root closes, and every window with it.
    fn end(&mut self) {
        self.close_ok = true;
        self.ctx
            .send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
    }

    /// The root's close requests (its title bar, Alt+F4) close only the window it draws; the
    /// program ends with the last window. With Save chosen before quitting, the program ends
    /// once the saves are done.
    fn close_request(&mut self, ctx: &egui::Context) {
        if self.close_ok {
            return;
        }
        if let Some(Ask::SavingToClose(pending)) = &mut self.ask
            && self.runs.is_idle()
        {
            let next = (!pending.is_empty()).then(|| pending.remove(0));
            match next {
                Some((name, path)) => {
                    // a dataset that is not active is saved as the active one
                    let active = active_name(&self.session);
                    let mut syntax = format!("SAVE OUTFILE={}.", quote(&path.to_string_lossy()));
                    if let Some(name) = name.filter(|n| !same(Some(n), active.as_deref())) {
                        syntax = format!("{}\n{syntax}", syntax_window::activate(&name));
                    }
                    self.run(&syntax, None, After::SaveData(path));
                }
                None if self.unsaved().is_empty() => self.end(),
                // a save failed, and the status bar says why
                None => self.keep_open(),
            }
        }
        if self.close_ok {
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close_window(self.windows.root());
        }
        if self.updates.take_quit() {
            if self.ask.is_some() {
                // a quit during a question is dropped, a restart with it
                self.updates.cancel_restart();
            } else {
                self.quit(self.windows.root());
            }
        }
    }

    /// The program goes on after all: no saves wait, and no restart.
    fn keep_open(&mut self) {
        self.ask = None;
        self.updates.cancel_restart();
    }

    /// The question about unsaved work, before a window closes or the program ends: Save,
    /// Don't save or Cancel. Escape or a click beside it cancels. It shows in its own window.
    fn unsaved_window(&mut self, ctx: &egui::Context) {
        let Some(Ask::Unsaved(items, then)) = &self.ask else {
            return;
        };
        if then.window() != self.here {
            return;
        }
        enum Answer {
            Save,
            Discard,
            Cancel,
        }
        let mut answer = None;
        let syntax = matches!(then, Then::Close(id) if self.windows.syntax(*id).is_some());
        let output = matches!(then, Then::Close(id) if self.windows.output(*id).is_some());
        let modal = egui::Modal::new(egui::Id::unique("unsaved")).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.label(match then {
                Then::Quit(_) => t("unsaved-quit"),
                Then::Close(_) if syntax => t("unsaved-syntax"),
                Then::Close(_) if output => t("unsaved-output"),
                Then::Close(_) | Then::Replace(..) => t("unsaved-data"),
            });
            ui.add_space(4.0);
            for item in items {
                ui.label(item);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui
                    .add(crate::brand::primary(ui, t("button-save")))
                    .clicked()
                {
                    answer = Some(Answer::Save);
                }
                if ui.button(t("button-dont-save")).clicked() {
                    answer = Some(Answer::Discard);
                }
                if ui.button(t("button-cancel")).clicked() {
                    answer = Some(Answer::Cancel);
                }
            });
        });
        if answer.is_none() && modal.should_close() {
            answer = Some(Answer::Cancel);
        }
        let Some(answer) = answer else {
            return;
        };
        let Some(Ask::Unsaved(_, then)) = self.ask.take() else {
            return;
        };
        match (answer, then) {
            (Answer::Save, Then::Quit(_)) => self.save_before_close(),
            (Answer::Discard, Then::Quit(_)) => self.end(),
            (Answer::Cancel, Then::Quit(_)) => self.keep_open(),
            (Answer::Save, Then::Close(id)) if self.windows.data(id).is_some() => {
                self.save_and_close(id);
            }
            (Answer::Save, Then::Close(id)) if self.windows.output(id).is_some() => {
                // saved, then closed in the same run; no file chosen keeps the window
                if let Some(save) = self.save_output_syntax(id, false) {
                    let document = self.output_document(id).map(|d| d.name);
                    let close = format!("OUTPUT CLOSE {}.", document.unwrap_or_default());
                    self.run(&format!("{save}\n{close}"), None, After::CloseWindow(id));
                }
            }
            (Answer::Save, Then::Close(id)) => {
                if self.save_syntax_now(id) {
                    self.drop_window(id);
                }
            }
            (Answer::Discard, Then::Close(id)) => self.close_now(id),
            (Answer::Cancel, Then::Close(_)) => {}
            (Answer::Save, Then::Replace(_, syntax, after)) => {
                let file = self.data_file.clone();
                match file.or_else(|| self.data_file_dialog()) {
                    Some(path) => {
                        let save = format!("SAVE OUTFILE={}.", quote(&path.to_string_lossy()));
                        self.run(&format!("{save}\n{syntax}"), None, *after);
                    }
                    None => self.drop_activation(&after),
                }
            }
            (Answer::Discard, Then::Replace(_, syntax, after)) => self.run(&syntax, None, *after),
            (Answer::Cancel, Then::Replace(_, _, after)) => self.drop_activation(&after),
        }
    }

    /// Saves the syntax of every window, then the data, each to its file or to one chosen now;
    /// a cancelled file dialog or a failed save keeps the program open.
    fn save_before_close(&mut self) {
        for id in self.windows.ids() {
            let unsaved = self
                .windows
                .syntax(id)
                .is_some_and(|w| w.unsaved().is_some());
            if unsaved && !self.save_syntax_now(id) {
                self.keep_open();
                return;
            }
        }
        // the output saves run first; the datasets wait until no run goes on
        for id in self.windows.ids() {
            if self.unsaved_output(id).is_some() {
                match self.save_output_syntax(id, false) {
                    Some(syntax) => self.run(&syntax, None, After::Show),
                    None => return self.keep_open(),
                }
            }
        }
        let mut pending = Vec::new();
        for name in self.unsaved_datasets() {
            let file = self.file_of(name.as_deref()).0.map(Path::to_path_buf);
            match file.or_else(|| self.data_file_dialog()) {
                Some(path) => pending.push((name, path)),
                None => return self.keep_open(),
            }
        }
        self.ask = Some(Ask::SavingToClose(pending));
    }

    /// Opens File > Export for an output window, set to its selected tables or to all, drawn
    /// over the window `at`.
    fn open_export(&mut self, id: WindowId, selected: bool, at: WindowId) {
        self.export_open = Some(id);
        self.export_choice.selected = selected;
        self.export_choice.hidden = self.settings.output.export_hidden;
        self.popups = at;
    }

    /// Exports the whole output of a window, or with `selected` only the selected tables.
    fn export(&mut self, id: WindowId, choice: Choice) {
        if self.settings.output.export_hidden != choice.hidden {
            self.settings.output.export_hidden = choice.hidden;
            // the window works on without them
            let _ = self.settings.save();
        }
        let (kind, extension) = match choice.format {
            Format::Excel => (t("filter-excel-workbook"), "xlsx"),
            Format::Html => (t("filter-web-page"), "html"),
            Format::Pdf => (t("filter-pdf-document"), "pdf"),
        };
        if let Some(path) = self
            .file_dialog()
            .add_filter(kind, &[extension])
            .save_file()
        {
            self.settings.remember_folder(&path);
            if let Some(o) = self.windows.output(id) {
                self.status = write_export(&o.view, &path, choice);
            }
        }
    }

    /// Saves a chart as a PNG or SVG picture on the paper the window shows it on.
    fn save_chart(&mut self, chart: &Chart, png: bool, paper: Paper) {
        let (kind, extension) = match png {
            true => (t("filter-png-image"), "png"),
            false => (t("filter-svg-image"), "svg"),
        };
        let name: String = chart
            .title
            .chars()
            .filter(|c| c.is_alphanumeric() || " -_".contains(*c))
            .take(60)
            .collect();
        let Some(path) = self
            .file_dialog()
            .add_filter(kind, &[extension])
            .set_file_name(format!("{}.{extension}", name.trim()))
            .save_file()
        else {
            return;
        };
        self.settings.remember_folder(&path);
        let bytes = match png {
            true => picture::chart_png(chart, paper),
            false => picture::chart_svg(chart, paper).map(|svg| Ok(svg.into_bytes())),
        };
        self.status = match bytes {
            Some(Ok(bytes)) => match std::fs::write(&path, bytes) {
                Ok(()) => Ok(t_args(
                    "status-saved-chart",
                    &[("file", path.display().to_string().into())],
                )),
                Err(e) => Err(format!("{}: {e}", file_name(&path))),
            },
            Some(Err(e)) => Err(e),
            None => Err(t("status-chart-no-picture").into()),
        };
    }

    fn tabs(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for (tab, label) in [
                (Tab::Data, t("data-view")),
                (Tab::Variables, t("data-variable-view")),
            ] {
                ui.selectable_value(&mut self.view.tab, tab, RichText::new(label).size(15.0));
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if let Some(data) = window_data(&self.session, &self.windows, self.here) {
                    let counts = [
                        ("cases", data.case_count().into()),
                        ("variables", data.variable_count().into()),
                    ];
                    ui.weak(t_args("data-size", &counts));
                }
            });
        });
    }

    /// The status, and in the right corner the version of this program.
    fn status_bar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(concat!("Statscraft ", env!("CARGO_PKG_VERSION")))
                        .small()
                        .weak(),
                );
                ui.with_layout(egui::Layout::left_to_right(Align::Center), |ui| {
                    self.status(ui)
                });
            });
        });
    }

    fn status(&mut self, ui: &mut Ui) {
        if let Some((run, label)) = self.runs.running() {
            let text = match &run.after {
                After::OpenData(path) => t_args(
                    "status-opening",
                    &[("file", path.display().to_string().into())],
                ),
                _ => t_args("status-running", &[("what", label.to_string().into())]),
            };
            let waiting = self.runs.waiting();
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(text);
                if waiting > 0 {
                    ui.strong(t_args("status-waiting", &[("count", waiting.into())]));
                }
            });
            return;
        }
        ui.horizontal(|ui| {
            // the split, filter and weight in force, each opening its dialog
            let mut open = None;
            let data = window_data(&self.session, &self.windows, self.here);
            if let Some(states) = data.map(data_states) {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    for (text, dialog) in states.into_iter().rev() {
                        if ui.link(text).clicked() {
                            open = Some(dialog);
                        }
                    }
                    self.status_line(ui);
                });
            } else {
                self.status_line(ui);
            }
            if let Some(dialog) = open {
                self.open_dialog(dialog);
            }
        });
    }

    /// The result of the last run and its warnings; a click on the warnings shows the log,
    /// from a data window in the designated output window.
    fn status_line(&mut self, ui: &mut Ui) {
        ui.with_layout(egui::Layout::left_to_right(Align::Center), |ui| {
            if let Some(note) = warning_note(self.warnings)
                && ui
                    .link(RichText::new(note).color(ui.visuals().warn_fg_color))
                    .clicked()
            {
                self.show_log = true;
                if self.windows.data(self.here).is_some()
                    && let Some(id) = self.windows.designated_output()
                {
                    self.front(id);
                }
            }
            // a long message is cut at the links of the split, filter and weight
            let text = match &self.status {
                Ok(text) => RichText::new(text).color(ui.visuals().weak_text_color()),
                Err(text) => RichText::new(text).color(ui.visuals().error_fg_color),
            };
            let full = text.text().to_string();
            ui.add(egui::Label::new(text).truncate())
                .on_hover_text(full);
        });
    }

    fn log(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.strong(t("log-title"));
            if ui.small_button(t("log-copy-syntax")).clicked() {
                let text: Vec<&str> = self
                    .session
                    .log
                    .iter()
                    .filter(|e| e.result.is_ok() && !e.undone)
                    .map(|e| e.syntax.as_str())
                    .collect();
                ui.ctx().copy_text(text.join("\n") + "\n");
            }
        });
        ScrollArea::vertical()
            .auto_shrink(false)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for entry in &self.session.log {
                    ui.add(egui::Label::new(RichText::new(&entry.syntax).monospace()).wrap());
                    match &entry.result {
                        Ok(summary) if entry.undone => ui.weak(t_args(
                            "log-undone",
                            &[("summary", summary.as_str().into())],
                        )),
                        Ok(summary) => ui.weak(summary),
                        Err(errors) => {
                            ui.colored_label(ui.visuals().error_fg_color, error_text(errors))
                        }
                    };
                    for warning in &entry.warnings {
                        let text = t_args("log-warning", &[("warning", warning.as_str().into())]);
                        ui.colored_label(ui.visuals().warn_fg_color, text);
                    }
                    ui.add_space(4.0);
                }
            });
    }

    fn no_data(ui: &mut Ui) {
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            ui.heading(t("data-none-yet"));
            // the menu path as the menus themselves say it, in the window's language
            let menu = format!("{} > {}", t("menu-file"), t("menu-open-data"));
            ui.add_space(6.0);
            ui.weak(t_args("data-none-hint", &[("menu", menu.into())]));
        });
    }

    fn data_view(&mut self, ui: &mut Ui) {
        if window_data(&self.session, &self.windows, self.here).is_none() {
            return Self::no_data(ui);
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.value_labels, t("data-show-value-labels"));
            self.find_bar(ui);
        });
        paper(ui, !self.settings.paper_follows_system);
        let data = window_data(&self.session, &self.windows, self.here).expect("checked above");
        let char_width = TextStyle::Body.resolve(ui.style()).size * 0.6;
        let labels = self.value_labels;
        let comma = self.decimal_comma();
        let shown = (data.case_count(), data.variable_count());
        if self
            .view
            .numbers_as_text
            .as_ref()
            .is_none_or(|(cases, offers)| (*cases, offers.len()) != shown)
        {
            let offers = grid_menu::numbers_as_text(data, comma);
            self.view.numbers_as_text = Some((shown.0, offers));
        }
        let offers = &self.view.numbers_as_text.as_ref().expect("found above").1;
        // a text column that holds numbers shows a mark after its name
        let headers: Vec<String> = data
            .variable_names()
            .zip(offers)
            .map(|(name, offer)| match offer {
                Some(_) => format!("{name} {NUMBERS_AS_TEXT_MARK}"),
                None => name.to_string(),
            })
            .collect();
        let mut widths: Vec<f32> = data
            .variables()
            .zip(&headers)
            .map(|(v, header)| {
                if let Some(chars) = v.display_width() {
                    return grid::width_of(chars, char_width);
                }
                let width = v
                    .format()
                    .trim_start_matches(|c: char| c.is_ascii_alphabetic());
                let mut width = width
                    .split('.')
                    .next()
                    .and_then(|w| w.parse().ok())
                    .unwrap_or(8);
                if labels {
                    let longest = v.value_labels().iter().map(|(_, l)| l.chars().count());
                    width = width.max(longest.max().unwrap_or(0));
                }
                grid::column_width(header, width, char_width)
            })
            .collect();
        if let Some((c, width)) = self.view.data_resize
            && c < widths.len()
        {
            widths[c] = width;
        }
        let currencies = self.session.currencies();
        let cases = data.case_count();
        let cell = |r: usize, c: usize| {
            let variable = data.variable_at(c);
            // the empty row under the last case takes the values of a new one
            if r >= cases {
                return (Some(String::new()), cell_align(&variable));
            }
            let labelled = labels && !variable.value_labels().is_empty();
            let sysmis = matches!(variable.values(), Values::Numeric(v) if v.get(r).is_none());
            let text = edits::cell_text(&variable, r, labelled, &currencies, comma);
            ((!sysmis).then_some(text), cell_align(&variable))
        };
        let mut commit = false;
        let mut cancel = false;
        // the handle on the corner of the selected cells, and the cells a drag would fill
        let handle = (self.view.selected.as_ref())
            .and_then(|s| fill::block_of(s, cases, data.variable_count()))
            .map(|block| {
                let preview = (self.view.fill_over)
                    .and_then(|over| fill::extent(&block, over, cases, data.variable_count()))
                    .map(|(_, new)| new);
                fill::Handle { block, preview }
            });
        let edit = &mut self.view.cell_edit;
        let new_row = usize::from(data.variable_count() > 0);
        let events = {
            let struck = filtered_out(data);
            paint_grid(
                ui,
                "data",
                &headers,
                &widths,
                cases + new_row,
                self.view.selected.as_ref(),
                std::mem::take(&mut self.view.follow),
                &cell,
                &|r| r < cases && struck(r),
                edit.as_ref().map(|e| (e.row, e.column)),
                handle.as_ref(),
                Some(ReorderMode::Columns(data.variable_count())),
                &mut |ui, rect| {
                    if let Some(e) = edit.as_mut() {
                        (commit, cancel) = cell_editor(ui, rect, e);
                    }
                },
            )
        };
        self.view.page = events.page.max(1);
        let modifiers = ui.input(|i| i.modifiers);
        if select(&mut self.view.selected, &events, modifiers) {
            self.view.follow = true;
        }
        if let Some(before) = events.reordered {
            self.reorder_selected(before, false);
        }
        if let Some((over, done)) = events.fill {
            self.view.fill_over = over.or(self.view.fill_over);
            if done && let Some(over) = self.view.fill_over.take() {
                self.fill_cells(over);
            }
        }
        self.open_menu(events.secondary);
        if let Some(response) = &events.response {
            response.context_menu(|ui| self.grid_menu(ui));
        }
        if let Some((c, width, done)) = events.resized {
            self.view.data_resize = Some((c, width));
            if done {
                let data =
                    window_data(&self.session, &self.windows, self.here).expect("checked above");
                let name = data.variable_at(c).name().to_string();
                self.run(
                    &grid::width_command(&name, width, char_width),
                    None,
                    After::Show,
                );
            }
        }
        if let Some(at) = events.double_clicked {
            self.edit_cell(at);
        }
        if cancel {
            self.view.cell_edit = None;
        }
        if commit {
            self.commit_cell();
        }
    }

    /// The fill handle let go over the cell `over`: the selected cells go on over the cells
    /// the drag reached, as a paste would put them, and the selection grows over them.
    fn fill_cells(&mut self, over: (usize, usize)) {
        let comma = self.decimal_comma();
        let (Some(data), Some(selected)) = (
            window_data(&self.session, &self.windows, self.here),
            self.view.selected.as_ref(),
        ) else {
            return;
        };
        let (cases, variables) = (data.case_count(), data.variable_count());
        let Some(block) = fill::block_of(selected, cases, variables) else {
            return;
        };
        let Some(found) = fill::extent(&block, over, cases, variables) else {
            return;
        };
        match fill::fill(data, &block, &found, comma) {
            Ok(pasted) => {
                let (rows, columns) = (&block.0, &block.1);
                let new = &found.1;
                self.view.selected = Some(grid::Selection {
                    anchor: (rows.start.min(new.0.start), columns.start.min(new.1.start)),
                    cursor: (rows.end.max(new.0.end) - 1, columns.end.max(new.1.end) - 1),
                    ..Default::default()
                });
                self.run(&pasted.syntax, None, After::Show);
            }
            Err(message) => self.status = Err(message),
        }
    }

    /// SET DECIMAL=COMMA: cells show and take a comma as their decimal mark.
    fn decimal_comma(&self) -> bool {
        self.session
            .setting("DECIMAL")
            .eq_ignore_ascii_case("COMMA")
    }

    fn edit_cell(&mut self, (row, column): (usize, usize)) {
        let comma = self.decimal_comma();
        let Some(data) = window_data(&self.session, &self.windows, self.here) else {
            return;
        };
        if column >= data.variable_count() {
            return;
        }
        let text = match row < data.case_count() {
            true => edits::edit_text(&data.variable_at(column), row, comma),
            false => String::new(),
        };
        self.view.selected = Some(grid::Selection::cell((row, column)));
        self.view.cell_edit = Some(CellEdit {
            row,
            column,
            original: text.clone(),
            text,
            started: false,
        });
    }

    fn commit_cell(&mut self) {
        let comma = self.decimal_comma();
        let (Some(e), Some(data)) = (
            self.view.cell_edit.take(),
            window_data(&self.session, &self.windows, self.here),
        ) else {
            return;
        };
        if e.text == e.original {
            return;
        }
        // a value in the empty row under the last case adds the case first
        let new = e.row >= data.case_count();
        match edits::cell_edit(&data.variable_at(e.column), e.row, &e.text, comma) {
            Ok(syntax) if new => self.run(&format!("ADD CASE.\n{syntax}"), None, After::Show),
            Ok(syntax) => self.run(&syntax, None, After::Show),
            Err(message) => self.status = Err(message),
        }
    }

    /// The keyboard in the Data View and the Variable View, read before any widget sees the
    /// keys: arrows, Page Up and Down, Home and End, with Ctrl to the edges, with Shift to
    /// extend the selection; Tab and Shift+Tab; Enter to edit; Ctrl+C copies the selection;
    /// Delete deletes the selected variables or clears the selected cells. While a Data View cell is
    /// edited, Tab and the up and down arrows commit it and move on; Enter commits and Escape
    /// cancels in the editor itself.
    fn grid_keys(&mut self, ui: &mut Ui) {
        let Some(data) = window_data(&self.session, &self.windows, self.here) else {
            return;
        };
        let variables = self.view.tab == Tab::Variables;
        let (rows, columns, editing) = match self.view.tab {
            // the empty row under the last case too
            Tab::Data => (
                data.case_count() + 1,
                data.variable_count(),
                self.view.cell_edit.is_some(),
            ),
            // the empty row under the last variable too
            Tab::Variables => (data.variable_count() + 1, Field::ALL.len(), false),
        };
        if self.dialog.is_some()
            || self.view.confirm.is_some()
            || self.view.format_dialog.is_some()
            || self.view.labels_dialog.is_some()
            || self.view.missing_dialog.is_some()
            || self.view.values_dialog.is_some()
            || (variables && self.view.field_edit.is_some())
            || rows == 0
            || columns == 0
            || (!editing && ui.ctx().text_edit_focused())
        {
            return;
        }
        let keys: &[Key] = if editing {
            &[Key::Tab, Key::ArrowUp, Key::ArrowDown]
        } else {
            &GRID_KEYS
        };
        let mut moves = Vec::new();
        let (mut enter, mut cut, mut copy, mut delete) = (false, false, false, false);
        let mut paste: Option<String> = None;
        ui.input_mut(|i| {
            for &key in keys {
                // the most modifiers first: a shortcut matches with extra Shift too
                if i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, key) {
                    moves.push((key, true, true));
                } else if i.consume_key(Modifiers::COMMAND, key) {
                    moves.push((key, true, false));
                } else if i.consume_key(Modifiers::SHIFT, key) {
                    moves.push((key, false, true));
                } else if i.consume_key(Modifiers::NONE, key) {
                    moves.push((key, false, false));
                }
            }
            enter = !editing && i.consume_key(Modifiers::NONE, Key::Enter);
            cut = !editing && i.events.iter().any(|e| matches!(e, egui::Event::Cut));
            copy = !editing && i.events.iter().any(|e| matches!(e, egui::Event::Copy));
            paste = (!editing)
                .then(|| {
                    i.events.iter().find_map(|e| match e {
                        egui::Event::Paste(text) => Some(text.clone()),
                        _ => None,
                    })
                })
                .flatten();
            if cut || copy || paste.is_some() {
                i.events.retain(|e| {
                    !(cut && matches!(e, egui::Event::Cut)
                        || copy && matches!(e, egui::Event::Copy)
                        || paste.is_some() && matches!(e, egui::Event::Paste(_)))
                });
            }
            delete = !editing && i.consume_key(Modifiers::NONE, Key::Delete);
        });
        if cut {
            self.cut_selection(ui.ctx());
        }
        if copy {
            self.copy_selection(ui.ctx());
        }
        if let Some(text) = paste {
            self.paste_grid(&text);
        }
        if delete {
            self.ask_delete();
        }
        if moves.is_empty() && !enter {
            return;
        }
        // no egui focus traversal with these keys: the grid has them
        ui.memory_mut(|m| m.move_focus(FocusDirection::None));
        if editing {
            self.commit_cell();
        }
        let (selection, follow) = if variables {
            (
                &mut self.view.variable_selected,
                &mut self.view.variable_follow,
            )
        } else {
            (&mut self.view.selected, &mut self.view.follow)
        };
        let s = selection.get_or_insert_with(Default::default);
        for (key, ctrl, shift) in moves {
            let tab = key == Key::Tab;
            let at = grid::moved(
                key,
                ctrl,
                shift && tab,
                s.cursor,
                (rows, columns),
                self.view.page,
            );
            if shift && !tab {
                s.extend_to(at);
            } else {
                *s = grid::Selection::cell(at);
            }
        }
        *follow = true;
        let at = s.cursor;
        if enter && variables {
            self.edit_field(at);
        } else if enter {
            self.edit_cell(at);
        }
    }

    /// Ctrl+F opens the find bar, F3 goes to the next match.
    fn find_keys(&mut self, ui: &mut Ui) {
        if !matches!(self.view.tab, Tab::Data | Tab::Variables) || self.dialog.is_some() {
            return;
        }
        let (open, next) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::COMMAND, Key::F),
                i.consume_key(Modifiers::NONE, Key::F3),
            )
        });
        if open {
            self.view.find.get_or_insert_with(String::new);
            self.view.find_focus = true;
        }
        if next {
            self.find_next(false);
        }
    }

    /// The find bar, while it is open: typing goes to the first match from the current
    /// variable, Enter to the next one, Escape closes it.
    fn find_bar(&mut self, ui: &mut Ui) {
        let Some(text) = self.view.find.as_mut() else {
            return;
        };
        let response = ui.add(
            TextEdit::singleline(text)
                .hint_text(t("data-find-hint"))
                .desired_width(260.0),
        );
        if std::mem::take(&mut self.view.find_focus) {
            response.request_focus();
        }
        let (enter, escape) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
        if response.changed() {
            self.find_next(true);
        }
        if response.lost_focus() && enter {
            self.find_next(false);
            response.request_focus();
        }
        if (response.lost_focus() || response.has_focus()) && escape {
            self.view.find = None;
        }
    }

    /// Goes to the next variable that matches the find text: its row in the Variable View, its
    /// column in the Data View. `here` counts the current variable as a match too.
    fn find_next(&mut self, here: bool) {
        let (Some(needle), Some(data)) = (
            self.view.find.clone(),
            window_data(&self.session, &self.windows, self.here),
        ) else {
            return;
        };
        let items: Vec<(String, String)> = data
            .variables()
            .map(|v| {
                (
                    v.name().to_string(),
                    v.label().unwrap_or_default().to_string(),
                )
            })
            .collect();
        let variables = self.view.tab == Tab::Variables;
        let cursor = if variables {
            self.view.variable_selected.as_ref().map(|s| s.cursor.0)
        } else {
            self.view.selected.as_ref().map(|s| s.cursor.1)
        };
        let after = if here {
            cursor.and_then(|c| c.checked_sub(1))
        } else {
            cursor
        };
        match grid::find(&items, &needle, after) {
            Some(i) if variables => {
                self.view.variable_selected = Some(grid::Selection::cell((i, 0)));
                self.view.variable_follow = true;
            }
            Some(i) => {
                let row = self.view.selected.as_ref().map_or(0, |s| s.cursor.0);
                self.view.selected = Some(grid::Selection::cell((row, i)));
                self.view.follow = true;
            }
            None if needle.trim().is_empty() => {}
            None => {
                let needle = format!("{needle:?}");
                self.status = Err(t_args("data-find-none", &[("text", needle.into())]))
            }
        }
    }

    /// Puts the selection of the grid in view on the clipboard as tab-separated text and records
    /// its structured representation for same-dataset Paste.
    fn copy_selection(&mut self, ctx: &egui::Context) {
        self.copy_or_cut_selection(ctx, false);
    }

    /// Ctrl+X: cuts the selection of the grid in view. Whole variables are marked to be moved on
    /// Paste; Data View cells/cases and clearable Variable View attributes are cleared at once.
    fn cut_selection(&mut self, ctx: &egui::Context) {
        if !self.runs.is_idle() {
            self.status = Err(t("data-wait-for-run").into());
            return;
        }
        self.copy_or_cut_selection(ctx, true);
    }

    fn copy_or_cut_selection(&mut self, ctx: &egui::Context, cut: bool) {
        let comma = self.decimal_comma();
        let dataset = self.data_here();
        let Some(data) = window_data(&self.session, &self.windows, self.here) else {
            return;
        };
        let mut clear_syntax: Option<String> = None;
        let (mut text, wide, kind, whole_vars) = if self.view.tab == Tab::Variables {
            let Some(s) = self.view.variable_selected.clone() else {
                return;
            };
            let size = (data.variable_count(), Field::ALL.len());
            let span = s.span(size);
            if span.0.is_empty() || span.1.is_empty() {
                return;
            }
            let headers: Vec<String> = Field::ALL.iter().map(|f| f.title().to_string()).collect();
            let text = match grid::copy(&s, size, &headers, |r, c| {
                edits::field_text(&data.variable_at(r), Field::ALL[c], comma)
            }) {
                Ok(text) => text,
                Err(message) => return self.status = Err(message),
            };
            if !s.rows.is_empty() {
                let vars = span
                    .0
                    .iter()
                    .map(|&r| edits::VariableSpec::of(&data.variable_at(r)))
                    .collect();
                (
                    text,
                    true,
                    ClipboardKind::VariableRows { vars },
                    span.0.len(),
                )
            } else {
                let fields: Vec<Field> = span.1.iter().map(|&c| Field::ALL[c]).collect();
                let rows: Vec<edits::VariableSpec> = span
                    .0
                    .iter()
                    .map(|&r| edits::VariableSpec::of(&data.variable_at(r)))
                    .collect();
                if cut {
                    let mut lines = Vec::new();
                    for &r in &span.0 {
                        let var = data.variable_at(r);
                        for &f in &fields {
                            if matches!(f, Field::Label | Field::Values | Field::Missing)
                                && let Ok(Some(cmd)) = edits::field_edit(&var, f, "", comma)
                            {
                                lines.push(cmd);
                            }
                        }
                    }
                    if !lines.is_empty() {
                        clear_syntax = Some(lines.join("\n"));
                    }
                }
                (
                    text,
                    s.is_wide(),
                    ClipboardKind::VariableFields { fields, rows },
                    0,
                )
            }
        } else {
            let Some(s) = self.view.selected.clone() else {
                return;
            };
            let size = (data.case_count(), data.variable_count());
            let headers: Vec<String> = data.variable_names().map(str::to_string).collect();
            let labels = self.value_labels;
            let currencies = self.session.currencies();
            if !s.columns.is_empty() {
                let cols: Vec<usize> = s
                    .columns
                    .iter()
                    .copied()
                    .filter(|&c| c < data.variable_count())
                    .collect();
                if cols.is_empty() {
                    return;
                }
                let text = match grid::copy(&s, size, &headers, |r, c| {
                    edits::cell_text(&data.variable_at(c), r, labels, &currencies, comma)
                }) {
                    Ok(text) => text,
                    Err(message) => return self.status = Err(message),
                };
                let vars = cols
                    .iter()
                    .map(|&c| edits::VariableSpec::of(&data.variable_at(c)))
                    .collect();
                (text, true, ClipboardKind::DataColumns { vars }, cols.len())
            } else {
                let span = s.span(size);
                if span.0.is_empty() || span.1.is_empty() {
                    return;
                }
                let text = match grid::copy(&s, size, &headers, |r, c| {
                    edits::cell_text(&data.variable_at(c), r, labels, &currencies, comma)
                }) {
                    Ok(text) => text,
                    Err(message) => return self.status = Err(message),
                };
                if cut && let (Some(&first), Some(&last)) = (span.0.first(), span.0.last()) {
                    let variables: Vec<_> = span.1.iter().map(|&c| data.variable_at(c)).collect();
                    clear_syntax = Some(edits::clear_cells(&variables, first, last));
                }
                let has_header = s.is_wide();
                (text, has_header, ClipboardKind::DataCells { has_header }, 0)
            }
        };
        // egui-winit drops Event::Paste when the clipboard string is empty; use a space for an
        // empty single Variable View cell so Ctrl+V still fires to clear target attributes.
        if text.is_empty() && matches!(kind, ClipboardKind::VariableFields { .. }) {
            text = " ".to_string();
        }
        let lines = text.lines().count().saturating_sub(1);
        ctx.copy_text(text.clone());
        self.view.clipboard = Some(GridClipboard {
            dataset,
            text,
            cut: cut && whole_vars > 0,
            kind,
        });
        if let Some(syntax) = clear_syntax {
            self.run(&syntax, None, After::Show);
        }
        self.status = Ok(if cut && whole_vars > 0 {
            t_args("data-variables-cut", &[("count", whole_vars.into())])
        } else if wide {
            t_args("data-rows-copied", &[("count", lines.into())])
        } else {
            t("data-cell-copied").into()
        });
    }

    /// Ctrl+V or context menu Paste in either grid: uses the structured in-app clipboard when
    /// pasting within the same dataset and the system clipboard still matches it, otherwise
    /// parses the plain tab-separated text.
    fn paste_grid(&mut self, text: &str) {
        if !self.runs.is_idle() {
            self.status = Err(t("data-wait-for-run").into());
            return;
        }
        let same_clip = self
            .view
            .clipboard
            .as_ref()
            .filter(|c| c.dataset == self.data_here() && c.text == text)
            .cloned();
        if self.view.tab == Tab::Variables {
            self.paste_variables(text, same_clip);
        } else {
            self.paste_data(text, same_clip);
        }
    }

    fn paste_variables(&mut self, text: &str, clip: Option<GridClipboard>) {
        let comma = self.decimal_comma();
        let Some(data) = window_data(&self.session, &self.windows, self.here) else {
            return;
        };
        let Some(selected) = self.view.variable_selected.clone() else {
            self.status = Err(t("data-paste-select").into());
            return;
        };
        let (target_rows, target_cols) =
            selected.span((data.variable_count() + 1, Field::ALL.len()));
        if target_rows.is_empty() || target_cols.is_empty() {
            return;
        }
        if let Some(clip) = clip {
            match clip.kind {
                ClipboardKind::VariableRows { vars } | ClipboardKind::DataColumns { vars }
                    if clip.cut =>
                {
                    let before = target_rows[0].min(data.variable_count());
                    self.paste_move_variables(&vars, before, true);
                    return;
                }
                ClipboardKind::VariableRows { vars } => {
                    match edits::paste_variable_rows(data, &vars, &target_rows) {
                        Ok((syntax, affected)) => {
                            if !syntax.is_empty() {
                                self.select_variables(&affected, true);
                                self.run(&syntax, None, After::Show);
                            }
                        }
                        Err(message) => self.status = Err(message),
                    }
                    return;
                }
                ClipboardKind::DataColumns { vars } => {
                    // On the empty row in Variable View, duplicate the copied column(s) with data
                    // and dictionary; on existing row(s), apply dictionary attributes.
                    let result = if target_rows[0] >= data.variable_count() {
                        edits::paste_data_columns(data, &vars, &[data.variable_count()])
                    } else {
                        edits::paste_variable_rows(data, &vars, &target_rows)
                    };
                    match result {
                        Ok((syntax, affected)) => {
                            if !syntax.is_empty() {
                                self.select_variables(&affected, true);
                                self.run(&syntax, None, After::Show);
                            }
                        }
                        Err(message) => self.status = Err(message),
                    }
                    return;
                }
                ClipboardKind::VariableFields { fields, rows } => {
                    let whole_rows = !selected.rows.is_empty();
                    match edits::paste_variable_fields(
                        data,
                        &fields,
                        &rows,
                        &target_rows,
                        &target_cols,
                        whole_rows,
                    ) {
                        Ok((syntax, affected_rows, affected_cols)) => {
                            if !syntax.is_empty() {
                                if let (Some(&r0), Some(&r1), Some(&c0), Some(&c1)) = (
                                    affected_rows.first(),
                                    affected_rows.last(),
                                    affected_cols.first(),
                                    affected_cols.last(),
                                ) {
                                    self.view.variable_selected = Some(grid::Selection {
                                        anchor: (r0, c0),
                                        cursor: (r1, c1),
                                        ..Default::default()
                                    });
                                    self.view.variable_follow = true;
                                }
                                self.run(&syntax, None, After::Show);
                            }
                        }
                        Err(message) => self.status = Err(message),
                    }
                    return;
                }
                ClipboardKind::DataCells { .. } => {}
            }
        }
        match edits::paste_variable_text(data, (target_rows[0], target_cols[0]), text, comma) {
            Ok((syntax, rows_count, cols_count)) => {
                if !syntax.is_empty() {
                    let last = (
                        target_rows[0] + rows_count - 1,
                        target_cols[0] + cols_count - 1,
                    );
                    self.view.variable_selected = Some(grid::Selection {
                        anchor: (target_rows[0], target_cols[0]),
                        cursor: last,
                        ..Default::default()
                    });
                    self.view.variable_follow = true;
                    self.run(&syntax, None, After::Show);
                }
            }
            Err(message) => self.status = Err(message),
        }
    }

    fn paste_data(&mut self, text: &str, clip: Option<GridClipboard>) {
        let Some(data) = window_data(&self.session, &self.windows, self.here) else {
            return;
        };
        let Some(selected) = self.view.selected.clone() else {
            self.status = Err(t("data-paste-select").into());
            return;
        };
        if let Some(clip) = clip {
            match clip.kind {
                ClipboardKind::DataColumns { vars } | ClipboardKind::VariableRows { vars }
                    if clip.cut =>
                {
                    let (_, cols) = selected.span((data.case_count() + 1, data.variable_count()));
                    if let Some(&target_col) = cols.first() {
                        self.paste_move_variables(&vars, target_col, false);
                    }
                    return;
                }
                ClipboardKind::DataColumns { vars } if !selected.columns.is_empty() => {
                    let cols: Vec<usize> = selected
                        .columns
                        .iter()
                        .copied()
                        .filter(|&c| c < data.variable_count())
                        .collect();
                    match edits::paste_data_columns(data, &vars, &cols) {
                        Ok((syntax, affected)) => {
                            if !syntax.is_empty() {
                                self.select_variables(&affected, false);
                                self.run(&syntax, None, After::Show);
                            }
                        }
                        Err(message) => self.status = Err(message),
                    }
                    return;
                }
                ClipboardKind::DataColumns { .. } => {
                    self.paste_cells(text, true);
                    return;
                }
                ClipboardKind::VariableRows { vars } if !selected.columns.is_empty() => {
                    let cols: Vec<usize> = selected
                        .columns
                        .iter()
                        .copied()
                        .filter(|&c| c < data.variable_count())
                        .collect();
                    match edits::paste_variable_rows(data, &vars, &cols) {
                        Ok((syntax, affected)) => {
                            if !syntax.is_empty() {
                                self.select_variables(&affected, false);
                                self.run(&syntax, None, After::Show);
                            }
                        }
                        Err(message) => self.status = Err(message),
                    }
                    return;
                }
                ClipboardKind::DataCells { has_header } => {
                    self.paste_cells(text, has_header);
                    return;
                }
                ClipboardKind::VariableRows { .. } | ClipboardKind::VariableFields { .. } => {}
            }
        }
        self.paste_cells(text, false);
    }

    /// Completes a variable-level Cut + Paste by moving the cut variables before `before`.
    fn paste_move_variables(
        &mut self,
        vars: &[edits::VariableSpec],
        before: usize,
        variable_view: bool,
    ) {
        let Some(data) = window_data(&self.session, &self.windows, self.here) else {
            return;
        };
        let mut moving = Vec::with_capacity(vars.len());
        for spec in vars {
            match data.variable_index(&spec.name) {
                Some(i) => moving.push(i),
                None => {
                    self.status = Err(t_args(
                        "data-paste-source-gone",
                        &[("variable", spec.name.as_str().into())],
                    ));
                    self.view.clipboard = None;
                    return;
                }
            }
        }
        self.view.clipboard = None;
        if let Some((syntax, landed)) = edits::move_variables(data, &moving, before) {
            self.select_variables(&landed, variable_view);
            self.run(&syntax, None, After::Show);
        }
    }

    /// Reorders the currently selected variables to stand before `before` (from a drag-and-drop).
    fn reorder_selected(&mut self, before: usize, variable_view: bool) {
        if !self.runs.is_idle() {
            self.status = Err(t("data-wait-for-run").into());
            return;
        }
        let Some(data) = window_data(&self.session, &self.windows, self.here) else {
            return;
        };
        let picked: Vec<usize> = if variable_view {
            self.view
                .variable_selected
                .as_ref()
                .map(|s| s.rows.iter().copied().collect())
                .unwrap_or_default()
        } else {
            self.view
                .selected
                .as_ref()
                .map(|s| s.columns.iter().copied().collect())
                .unwrap_or_default()
        };
        if let Some((syntax, landed)) = edits::move_variables(data, &picked, before) {
            self.select_variables(&landed, variable_view);
            self.run(&syntax, None, After::Show);
        }
    }

    /// Ctrl+V in the Data View: tab-separated text from the first selected cell on, as one run
    /// (one step to undo). A cell that does not fit its variable refuses it all, in the status
    /// line.
    fn paste_cells(&mut self, text: &str, strip_header: bool) {
        let comma = self.decimal_comma();
        let Some(data) = window_data(&self.session, &self.windows, self.here) else {
            return;
        };
        let Some(selected) = self.view.selected.clone() else {
            self.status = Err(t("data-paste-select").into());
            return;
        };
        // the first cell of the selection: the empty row under the last case counts
        let (rows, columns) = selected.span((data.case_count() + 1, data.variable_count()));
        let (Some(&row), Some(&column)) = (rows.first(), columns.first()) else {
            return;
        };
        match edits::paste_cells_with_header(data, (row, column), text, comma, strip_header) {
            Ok(pasted) => {
                let last = (row + pasted.rows - 1, column + pasted.columns - 1);
                self.view.selected = Some(grid::Selection {
                    cursor: last,
                    anchor: (row, column),
                    ..Default::default()
                });
                self.run(&pasted.syntax, None, After::Show);
            }
            Err(message) => self.status = Err(message),
        }
    }

    /// Delete: asks before deleting the variables whose rows (Variable View) or columns (Data
    /// View) are selected; in the Data View it clears the selected cells otherwise.
    fn ask_delete(&mut self) {
        let Some(data) = window_data(&self.session, &self.windows, self.here) else {
            return;
        };
        let variable_view = self.view.tab == Tab::Variables;
        if !variable_view
            && let Some(s) = &self.view.selected
            && s.rows.is_empty()
            && s.columns.is_empty()
        {
            let (rows, columns) = s.span((data.case_count(), data.variable_count()));
            if let (Some(&first), Some(&last)) = (rows.first(), rows.last()) {
                let variables: Vec<_> = columns.iter().map(|&c| data.variable_at(c)).collect();
                let syntax = edits::clear_cells(&variables, first, last);
                self.run(&syntax, None, After::Show);
            }
            return;
        }
        let picked = match variable_view {
            true => self.view.variable_selected.as_ref().map(|s| &s.rows),
            false => self.view.selected.as_ref().map(|s| &s.columns),
        };
        let count = data.variable_count();
        let picked: Vec<usize> = picked
            .into_iter()
            .flatten()
            .copied()
            .filter(|&v| v < count)
            .collect();
        if picked.is_empty() {
            if variable_view {
                self.status = Err(t("data-select-rows-to-delete").into());
            }
            return;
        }
        let target = grid_menu::Target::Variables(picked);
        if let Ok(grid_menu::Action::Ask(confirm)) =
            grid_menu::action(data, &target, grid_menu::Item::Delete)
        {
            self.view.confirm = Some(confirm);
        }
    }

    /// The Type and Format dialog: a format from a list, its width and decimals.
    fn format_window(&mut self, ctx: &egui::Context) {
        let Some(d) = self.view.format_dialog.as_mut() else {
            return;
        };
        let mut answer = None;
        let syntax = d.syntax();
        egui::Window::new(t_args(
            "data-format-title",
            &[("variable", d.name.as_str().into())],
        ))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.set_max_width(440.0);
            egui::Grid::new("format grid")
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label(t("data-format"));
                    let before = d.kind;
                    ComboBox::new("format kind", "")
                        .selected_text(t(edits::FORMAT_KINDS[d.kind].label))
                        .height(400.0)
                        .show_index(ui, &mut d.kind, edits::FORMAT_KINDS.len(), |i| {
                            t(edits::FORMAT_KINDS[i].label)
                        });
                    if d.kind != before {
                        d.fit();
                    }
                    ui.end_row();
                    ui.label(t("data-width"));
                    ui.add(TextEdit::singleline(&mut d.width).desired_width(60.0));
                    ui.end_row();
                    let decimals = edits::FORMAT_KINDS[d.kind].decimals;
                    ui.label(t("data-decimals"));
                    ui.add_enabled(
                        decimals,
                        TextEdit::singleline(&mut d.decimals).desired_width(60.0),
                    );
                    ui.end_row();
                });
            if d.changes_type() {
                ui.colored_label(ui.visuals().warn_fg_color, t("data-new-type-drops"));
            }
            answer = dialog_footer(ui, &syntax, false);
        });
        if self.finish_small(answer, syntax) {
            self.view.format_dialog = None;
        }
    }

    /// The value labels dialog: a list of codes and labels, or many pasted at once.
    fn labels_window(&mut self, ctx: &egui::Context) {
        let Some(d) = self.view.labels_dialog.as_mut() else {
            return;
        };
        let syntax = d.syntax();
        let mut answer = None;
        egui::Window::new(t_args(
            "data-labels-title",
            &[("variable", d.name.as_str().into())],
        ))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(460.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut d.quick, false, t("data-one-by-one"));
                ui.selectable_value(&mut d.quick, true, t("data-paste-many"));
            });
            ui.separator();
            if d.quick {
                ui.add(
                    TextEdit::multiline(&mut d.pasted)
                        .desired_width(f32::INFINITY)
                        .desired_rows(8)
                        .font(TextStyle::Monospace),
                );
                ui.radio_value(&mut d.replace, false, t("data-labels-update"));
                ui.radio_value(&mut d.replace, true, t("data-labels-replace"));
            } else {
                let mut remove = None;
                ScrollArea::vertical()
                    .max_height(300.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let row = ui.text_style_height(&TextStyle::Body) + 6.0;
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [80.0, row],
                                egui::Label::new(RichText::new(t("data-code")).strong()),
                            );
                            ui.strong(t("data-label"));
                        });
                        for (i, (code, label)) in d.pairs.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.add_sized([80.0, row], TextEdit::singleline(code));
                                ui.add_sized([320.0, row], TextEdit::singleline(label));
                                if ui
                                    .small_button("\u{d7}")
                                    .on_hover_text(t("data-remove"))
                                    .clicked()
                                {
                                    remove = Some(i);
                                }
                            });
                        }
                    });
                if let Some(i) = remove {
                    d.pairs.remove(i);
                }
                if ui.button(t("data-add-label")).clicked() {
                    d.pairs.push(Default::default());
                }
            }
            if !d.others.is_empty() {
                ui.checkbox(
                    &mut d.apply_to_others,
                    t_args(
                        "data-also-for",
                        &[("variables", edits::listed(&d.others).into())],
                    ),
                );
            }
            answer = dialog_footer(ui, &syntax, false);
        });
        if self.finish_small(answer, syntax) {
            self.view.labels_dialog = None;
        }
    }

    /// The filter by values: the values of a variable with their counts, a search box and a
    /// check box for each; the cases with a checked value stay.
    fn values_window(&mut self, ctx: &egui::Context) {
        let Some(d) = self.view.values_dialog.as_mut() else {
            return;
        };
        let name = window_data(&self.session, &self.windows, self.here)
            .map_or_else(|| FILTER_VARIABLE.to_string(), grid_menu::filter_name);
        let syntax = d.syntax(&name);
        let mut answer = None;
        egui::Window::new(t_args(
            "data-values-title",
            &[("variable", d.variable.as_str().into())],
        ))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(420.0);
            ui.add(
                TextEdit::singleline(&mut d.search)
                    .hint_text(t("data-values-search"))
                    .desired_width(f32::INFINITY),
            );
            // the rows the search shows: the missing one first, then the values
            let mut shown: Vec<Option<usize>> = Vec::new();
            if d.missing.as_ref().is_some_and(|m| d.matches(m)) {
                shown.push(None);
            }
            shown.extend(
                (0..d.rows.len())
                    .filter(|&i| d.matches(&d.rows[i]))
                    .map(Some),
            );
            let total = d.rows.len() + usize::from(d.missing.is_some());
            ui.horizontal(|ui| {
                if ui.button(t("data-values-check-shown")).clicked() {
                    d.set_shown(true);
                }
                if ui.button(t("data-values-uncheck-shown")).clicked() {
                    d.set_shown(false);
                }
                ui.weak(t_args(
                    "data-values-count",
                    &[("shown", shown.len().into()), ("total", total.into())],
                ));
            });
            let row_height = ui.text_style_height(&TextStyle::Body) + 6.0;
            ScrollArea::vertical()
                .max_height(300.0)
                .auto_shrink([false, true])
                .show_rows(ui, row_height, shown.len(), |ui, range| {
                    for at in &shown[range] {
                        let row = match at {
                            None => d.missing.as_mut(),
                            Some(i) => d.rows.get_mut(*i),
                        };
                        let Some(row) = row else {
                            continue;
                        };
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut row.checked, &row.shown);
                            ui.weak(row.count.to_string());
                        });
                    }
                });
            answer = dialog_footer(ui, &syntax, false);
        });
        if self.finish_small(answer, syntax) {
            self.view.values_dialog = None;
        }
    }

    /// The missing values dialog: up to three values, or a range and one more value.
    fn missing_window(&mut self, ctx: &egui::Context) {
        let Some(d) = self.view.missing_dialog.as_mut() else {
            return;
        };
        let syntax = d.syntax();
        let mut answer = None;
        egui::Window::new(t_args(
            "data-missing-title",
            &[("variable", d.name.as_str().into())],
        ))
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            ui.set_width(420.0);
            ui.radio_value(&mut d.range, false, t("data-up-to-three"));
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                for v in &mut d.values {
                    ui.add_enabled(!d.range, TextEdit::singleline(v).desired_width(80.0));
                }
            });
            if !d.string {
                ui.radio_value(&mut d.range, true, t("data-range-and-one"));
                ui.horizontal(|ui| {
                    ui.add_space(24.0);
                    ui.add_enabled(
                        d.range,
                        TextEdit::singleline(&mut d.low).desired_width(70.0),
                    );
                    ui.label(t("data-through"));
                    ui.add_enabled(
                        d.range,
                        TextEdit::singleline(&mut d.high).desired_width(70.0),
                    );
                    ui.label(t("data-and"));
                    ui.add_enabled(
                        d.range,
                        TextEdit::singleline(&mut d.extra).desired_width(70.0),
                    );
                });
            }
            if !d.others.is_empty() {
                ui.checkbox(
                    &mut d.apply_to_others,
                    t_args(
                        "data-also-for",
                        &[("variables", edits::listed(&d.others).into())],
                    ),
                );
            }
            answer = dialog_footer(ui, &syntax, false);
        });
        if self.finish_small(answer, syntax) {
            self.view.missing_dialog = None;
        }
    }

    /// Does what OK, Paste or Cancel of a small dialog asks for; true when the dialog closes.
    fn finish_small(
        &mut self,
        action: Option<DialogAction>,
        syntax: Result<String, String>,
    ) -> bool {
        match (action, syntax) {
            (Some(DialogAction::Ok), Ok(text)) => self.run(&text, None, After::Show),
            (Some(DialogAction::Paste), Ok(text)) => self.paste(&text),
            (Some(DialogAction::Cancel), _) => {}
            _ => return false,
        }
        true
    }

    /// Puts syntax at the end of the syntax editor and shows it.
    /// Puts syntax from a dialog or the output at the end of the designated syntax window, or
    /// of a new one.
    fn paste(&mut self, text: &str) {
        let id = match self.windows.designated_syntax() {
            Some(id) => id,
            None => self.windows.open_syntax(String::new(), None),
        };
        if let Some(w) = self.windows.syntax_mut(id) {
            editor::append(&mut w.text, text);
        }
        self.front(id);
    }

    /// The question before syntax that deletes or reorders runs: the question, the syntax, the
    /// button that runs it and Cancel. Only a click runs it, so a stray Enter never deletes;
    /// Escape or a click beside the window cancels. A yes clears the selections, which may
    /// point at other variables or cases afterwards.
    fn confirm_window(&mut self, ctx: &egui::Context) {
        let Some(c) = &self.view.confirm else {
            return;
        };
        let mut answer = None;
        let modal = egui::Modal::new(egui::Id::unique("confirm")).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.label(&c.question);
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new(&c.syntax).monospace()).wrap());
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button(c.button).clicked() {
                    answer = Some(true);
                }
                if ui.button(t("button-cancel")).clicked() {
                    answer = Some(false);
                }
            });
        });
        if answer.is_none() && modal.should_close() {
            answer = Some(false);
        }
        match answer {
            Some(true) => {
                let syntax = self
                    .view
                    .confirm
                    .take()
                    .map(|c| c.syntax)
                    .unwrap_or_default();
                self.view.selected = None;
                self.view.variable_selected = None;
                self.run(&syntax, None, After::Show);
            }
            Some(false) => self.view.confirm = None,
            None => {}
        }
    }

    /// A right click on a grid: the menu acts on what the click selected.
    fn open_menu(&mut self, hit: Option<grid::Hit>) {
        let Some(hit) = hit else {
            return;
        };
        let variable_view = self.view.tab == Tab::Variables;
        // the empty row under the last variable or case has no menu
        let data = window_data(&self.session, &self.windows, self.here);
        let count = data.map_or(0, Dataset::variable_count);
        let cases = data.map_or(0, Dataset::case_count);
        let selection = match variable_view {
            true => &self.view.variable_selected,
            false => &self.view.selected,
        };
        let picked = |set: &BTreeSet<usize>| set.iter().copied().collect();
        let target = match (hit, variable_view, selection) {
            (grid::Hit::Header(_), false, Some(s)) => {
                Some(grid_menu::Target::Variables(picked(&s.columns)))
            }
            (grid::Hit::Number(r), false, Some(s)) if r < cases => {
                let rows: Vec<usize> = s.rows.iter().copied().filter(|&r| r < cases).collect();
                (!rows.is_empty()).then_some(grid_menu::Target::Cases(rows))
            }
            (grid::Hit::Number(r) | grid::Hit::Cell(r, _), false, _) if r == cases => {
                Some(grid_menu::Target::EmptyRow)
            }
            (grid::Hit::Cell(case, column), false, _) if case < cases => {
                Some(grid_menu::Target::Cell { case, column })
            }
            (grid::Hit::Number(r), true, Some(s)) if r < count => {
                let rows: Vec<usize> = s.rows.iter().copied().filter(|&r| r < count).collect();
                (!rows.is_empty()).then_some(grid_menu::Target::Variables(rows))
            }
            (grid::Hit::Number(r) | grid::Hit::Cell(r, _), true, _) if r == count => {
                Some(grid_menu::Target::EmptyRow)
            }
            (grid::Hit::Cell(variable, field), true, _) if variable < count => {
                Some(grid_menu::Target::Field { variable, field })
            }
            _ => None,
        };
        self.view.menu = target.map(|t| (t, variable_view));
    }

    /// The right-click menu of a grid: its target and the split, filter and weight in force
    /// at the top, then the items.
    fn grid_menu(&mut self, ui: &mut Ui) {
        let (Some((target, variable_view)), Some(data)) = (
            self.view.menu.clone(),
            window_data(&self.session, &self.windows, self.here),
        ) else {
            return ui.close();
        };
        let mut entries = grid_menu::entries(data, &target, !self.runs.is_idle());
        let offers = self.numbers_as_text(data);
        if variable_view {
            grid_menu::for_variable_view(&mut entries);
        } else {
            grid_menu::offer_numeric(&mut entries, data, &target, &offers, !self.runs.is_idle());
        }
        if entries.is_empty() {
            return ui.close();
        }
        let heading = grid_menu::heading(data, &target);
        if !heading.is_empty() {
            ui.weak(heading);
            ui.separator();
        }
        let mut chosen = None;
        for e in &entries {
            match e {
                None => {
                    ui.separator();
                }
                Some(e) if menu_entry(ui, e) => chosen = Some(e.item),
                Some(_) => {}
            }
        }
        let Some(item) = chosen else {
            return;
        };
        ui.close();
        let action = match item {
            grid_menu::Item::ToNumeric => grid_menu::to_numeric(data, &target, &offers),
            _ => grid_menu::action(data, &target, item),
        };
        // the new variable takes the place of the one it went before
        if item == grid_menu::Item::InsertBefore
            && let grid_menu::Target::Variables(columns) = &target
            && let Some(&column) = columns.first()
        {
            self.select_variable(column, variable_view);
        }
        match action {
            Ok(action) => self.act(action, ui.ctx()),
            Err(message) => self.status = Err(message),
        }
    }

    /// The text variables of `data` that hold numbers, with the format a change would give.
    fn numbers_as_text(&self, data: &Dataset) -> Vec<Option<String>> {
        match &self.view.numbers_as_text {
            Some((cases, offers))
                if (*cases, offers.len()) == (data.case_count(), data.variable_count()) =>
            {
                offers.clone()
            }
            _ => grid_menu::numbers_as_text(data, self.decimal_comma()),
        }
    }

    /// Selects one variable, as a row of the Variable View or a column of the Data View, and
    /// scrolls it into view.
    fn select_variable(&mut self, index: usize, variable_view: bool) {
        self.select_variables(&[index], variable_view);
    }

    /// Selects one or more variables as rows of the Variable View or columns of the Data View,
    /// and scrolls the first into view.
    fn select_variables(&mut self, indices: &[usize], variable_view: bool) {
        let Some(&first) = indices.first() else {
            return;
        };
        let picked: BTreeSet<usize> = indices.iter().copied().collect();
        if variable_view {
            self.view.variable_selected = Some(grid::Selection {
                cursor: (first, 0),
                anchor: (first, 0),
                rows: picked,
                columns: BTreeSet::new(),
            });
            self.view.variable_follow = true;
        } else {
            let row = self.view.selected.as_ref().map_or(0, |s| s.cursor.0);
            self.view.selected = Some(grid::Selection {
                cursor: (row, first),
                anchor: (0, first),
                rows: BTreeSet::new(),
                columns: picked,
            });
            self.view.follow = true;
        }
    }

    /// Does what a menu item asks for.
    fn act(&mut self, action: grid_menu::Action, ctx: &egui::Context) {
        match action {
            grid_menu::Action::Run(syntax) => self.run(&syntax, None, After::Show),
            grid_menu::Action::Move { syntax, landed } => {
                let variable_view = self.view.tab == Tab::Variables;
                self.select_variables(&landed, variable_view);
                self.run(&syntax, None, After::Show);
            }
            grid_menu::Action::Ask(confirm) => self.view.confirm = Some(confirm),
            grid_menu::Action::Open(dialog) => self.open_dialog(*dialog),
            grid_menu::Action::Cut => self.cut_selection(ctx),
            grid_menu::Action::Copy => self.copy_selection(ctx),
            // the window answers with the clipboard's text, which Ctrl+V gets the same way;
            // request_repaint ensures the queued Event::Paste is processed immediately.
            grid_menu::Action::Paste => {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                ctx.request_repaint();
            }
            grid_menu::Action::EditCell(case, column) => self.edit_cell((case, column)),
            grid_menu::Action::FilterValues(column) => {
                if let Some(data) = window_data(&self.session, &self.windows, self.here)
                    && column < data.variable_count()
                {
                    let (currencies, comma) = (self.session.currencies(), self.decimal_comma());
                    let filter = value_filter::ValueFilter::of(data, column, &currencies, comma);
                    self.view.values_dialog = Some(filter);
                }
            }
            grid_menu::Action::EditField(row, field) => {
                self.view.tab = Tab::Variables;
                self.view.variable_follow = true;
                self.edit_field((row, field));
            }
        }
    }

    fn variable_view(&mut self, ui: &mut Ui) {
        let comma = self.decimal_comma();
        if window_data(&self.session, &self.windows, self.here).is_none() && !self.can_start_data()
        {
            return Self::no_data(ui);
        }
        if self.view.find.is_some() {
            ui.horizontal(|ui| self.find_bar(ui));
        }
        paper(ui, !self.settings.paper_follows_system);
        let data = window_data(&self.session, &self.windows, self.here);
        let count = data.map_or(0, Dataset::variable_count);
        let headers: Vec<String> = Field::ALL.iter().map(|f| f.title().to_string()).collect();
        let mut widths = vec![
            // all twelve fit a window 1280 points wide
            130.0, 76.0, 80.0, 56.0, 72.0, 230.0, 230.0, 120.0, 68.0, 72.0, 84.0, 84.0,
        ];
        if self.settings.variable_widths.len() == widths.len() {
            widths.clone_from(&self.settings.variable_widths);
        }
        let cell = |r: usize, c: usize| {
            let field = Field::ALL[c];
            // the empty row under the last variable takes the name of a new one
            let Some(data) = data.filter(|_| r < count) else {
                return (Some(String::new()), Align::Min);
            };
            let text =
                edits::shown_field(field, edits::field_text(&data.variable_at(r), field, comma));
            let right = matches!(field, Field::Width | Field::Decimals | Field::Columns);
            (Some(text), if right { Align::Max } else { Align::Min })
        };
        let mut commit = false;
        let mut cancel = false;
        let edit = &mut self.view.field_edit;
        let events = paint_grid(
            ui,
            "variables",
            &headers,
            &widths,
            count + 1,
            self.view.variable_selected.as_ref(),
            std::mem::take(&mut self.view.variable_follow),
            &cell,
            &|_| false,
            edit.as_ref().map(|e| (e.row, e.column)),
            None,
            Some(ReorderMode::Rows(count)),
            &mut |ui, rect| {
                let Some(e) = edit.as_mut() else { return };
                let field = Field::ALL[e.column];
                let Some(choices) = field.choices() else {
                    (commit, cancel) = cell_editor(ui, rect, e);
                    return;
                };
                ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                    ComboBox::new("choice_edit", "")
                        .selected_text(edits::shown_field(field, e.text.clone()))
                        .width(rect.width() - 8.0)
                        .show_ui(ui, |ui| {
                            for &level in choices {
                                let text = edits::shown_field(field, level.to_string());
                                if ui.selectable_label(e.text == level, text).clicked() {
                                    e.text = level.into();
                                    commit = true;
                                }
                            }
                        });
                });
                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    cancel = true;
                }
            },
        );
        if let Some((c, width, done)) = events.resized {
            widths[c] = width;
            self.settings.variable_widths = widths;
            if done {
                let _ = self.settings.save();
            }
        }
        let modifiers = ui.input(|i| i.modifiers);
        if events.clicked.is_some() {
            self.view.rows_before_click = self
                .view
                .variable_selected
                .as_ref()
                .map(|s| s.rows.clone())
                .unwrap_or_default();
        }
        if select(&mut self.view.variable_selected, &events, modifiers) {
            self.view.variable_follow = true;
        }
        if let Some(before) = events.reordered {
            self.reorder_selected(before, true);
        }
        self.open_menu(events.secondary);
        if let Some(response) = &events.response {
            response.context_menu(|ui| self.grid_menu(ui));
        }
        if let Some(at) = events.clicked {
            // a text edit commits when it loses focus; a list just closes
            let list = |e: &CellEdit| Field::ALL[e.column].choices().is_some();
            if self
                .view
                .field_edit
                .as_ref()
                .is_some_and(|e| list(e) && (e.row, e.column) != at)
            {
                self.view.field_edit = None;
            }
        }
        if let Some(at) = events.double_clicked {
            self.edit_field(at);
        }
        if cancel {
            self.view.field_edit = None;
        }
        if commit && let Some(e) = self.view.field_edit.take() {
            let data = window_data(&self.session, &self.windows, self.here);
            let Some(data) = data.filter(|d| e.row < d.variable_count()) else {
                match edits::new_variable(&e.text) {
                    // new data takes the next DataSetn name, as a file opened from the window
                    Ok(syntax) if self.can_start_data() => {
                        let syntax = self.session.open_syntax(&syntax);
                        self.run(&syntax, None, After::Show);
                    }
                    Ok(syntax) => self.run(&syntax, None, After::Show),
                    Err(_) if e.text.trim().is_empty() => {}
                    Err(message) => self.status = Err(message),
                }
                return;
            };
            match edits::field_edit(
                &data.variable_at(e.row),
                Field::ALL[e.column],
                &e.text,
                comma,
            ) {
                Ok(Some(syntax)) => {
                    self.run(&syntax, None, After::Show);
                }
                Ok(None) => {}
                Err(message) => self.status = Err(message),
            }
        }
    }

    /// An empty data window with no active dataset behind it (after NEW FILE, or at the start):
    /// a name typed in its Variable View starts the dataset with NUMERIC.
    fn can_start_data(&self) -> bool {
        self.session.dataset().is_none()
            && self
                .windows
                .data(self.here)
                .is_some_and(|w| w.dataset.is_none())
    }

    /// Starts editing a cell of the Variable View; in the empty row under the last variable,
    /// only the name, which makes a new variable.
    fn edit_field(&mut self, (row, column): (usize, usize)) {
        let comma = self.decimal_comma();
        let data = window_data(&self.session, &self.windows, self.here);
        let count = data.map_or(0, Dataset::variable_count);
        if row >= count {
            if data.is_none() && !self.can_start_data() {
                return;
            }
            self.view.variable_selected = Some(grid::Selection::cell((count, column)));
            if Field::ALL[column] != Field::Name {
                self.status = Err(t("data-new-variable-name-first").into());
                return;
            }
            self.view.field_edit = Some(CellEdit {
                row: count,
                column,
                original: String::new(),
                text: String::new(),
                started: false,
            });
            return;
        }
        let Some(data) = data else {
            return;
        };
        let variable = data.variable_at(row);
        let field = Field::ALL[column];
        // the other variables of the same type whose rows are selected can get the same labels
        let rows = match &self.view.variable_selected {
            Some(s) if s.rows.contains(&row) => &s.rows,
            _ => &self.view.rows_before_click,
        };
        let others: Vec<String> = match rows.contains(&row) {
            true => rows
                .iter()
                .filter(|&&r| r != row && r < data.variable_count())
                .map(|&r| data.variable_at(r))
                .filter(|v| v.is_string() == variable.is_string())
                .map(|v| v.name().to_string())
                .collect(),
            false => Vec::new(),
        };
        match field {
            Field::Type | Field::Format => {
                self.view.format_dialog = Some(edits::FormatChoice::of(&variable));
                return;
            }
            Field::Values => {
                self.view.labels_dialog = Some(edits::LabelsEditor::of(&variable, others, comma));
                return;
            }
            Field::Missing => {
                self.view.missing_dialog = Some(edits::MissingEditor::of(&variable, others, comma));
                return;
            }
            _ => {}
        }
        self.view.variable_selected = Some(grid::Selection::cell((row, column)));
        if field.editable(variable.is_string()) {
            let text = edits::field_text(&variable, field, comma);
            self.view.field_edit = Some(CellEdit {
                row,
                column,
                original: text.clone(),
                text,
                started: false,
            });
        } else {
            self.status = Err(t_args(
                "data-field-not-here",
                &[("field", field.title().into())],
            ));
        }
    }

    fn dialog_window(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.dialog.as_mut() else {
            return;
        };
        // opening a file needs no data, nor does generating a plan
        let empty;
        let makes_data = matches!(dialog, Dialog::Advanced(Advanced::Conjoint(d)) if d.generates());
        let data = match window_data(&self.session, &self.windows, self.popups) {
            Some(data) => data,
            None if makes_data
                || matches!(
                    dialog,
                    Dialog::ImportData(_) | Dialog::Advanced(Advanced::Power(_))
                ) =>
            {
                empty = Dataset::new(0);
                &empty
            }
            None => {
                self.dialog = None;
                return;
            }
        };
        let mut action = None;
        let mut open = true;
        let import = matches!(dialog, Dialog::ImportData(_));
        let mut syntax = dialog.syntax(data);
        // the distances dataset is replaced and closed, so it must not be one the user has open
        if let Dialog::Advanced(Advanced::Alscal(a)) = dialog
            && a.from_data
            && dataset_named(&self.session, Some(crate::mds_dialog::DISTANCES)).is_some()
        {
            syntax = Err(t_args(
                "core-dataset-open",
                &[("name", crate::mds_dialog::DISTANCES.into())],
            ));
        }
        let raw = syntax.clone();
        if import {
            // with a dataset name, as a data file opened from the window gets
            syntax = syntax.map(|text| self.session.open_syntax(&text));
        }
        egui::Window::new(dialog.title())
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(720.0)
            .show(ctx, |ui| {
                // the lists and a long dialog scroll, so the syntax and OK stay in reach on a
                // small screen or at a large scale: the title, syntax and buttons take the rest
                let lines = syntax.as_ref().map_or(1, |text| text.lines().count()) as f32;
                let row = ui.text_style_height(&TextStyle::Monospace);
                let height = (ctx.content_rect().height() - 150.0 - lines * row).max(160.0);
                ui.horizontal_top(|ui| {
                    // Sort Variables, Open Data, Power Analysis and Simulation take no variables
                    if !makes_data
                        && !matches!(
                            dialog,
                            Dialog::SortVariables(_)
                                | Dialog::ImportData(_)
                                | Dialog::Advanced(Advanced::Power(_) | Advanced::Simulation(_))
                        )
                    {
                        ui.vertical(|ui| {
                            ui.set_width(230.0);
                            let sets = matches!(
                                dialog,
                                Dialog::CustomTables(..) | Dialog::Advanced(Advanced::Codebook(_))
                            );
                            let list = (height - 90.0).clamp(80.0, 320.0);
                            let (filter, picked) = (&mut self.filter, &mut self.picked);
                            variable_picker(ui, data, sets, filter, picked, list);
                        });
                        ui.add_space(12.0);
                    }
                    ScrollArea::vertical()
                        .id_salt("dialog_body")
                        .max_height(height)
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                let folder = &mut self.settings.folder;
                                dialog_body(ui, data, dialog, &mut self.picked, folder);
                            });
                        });
                });
                action = dialog_footer(ui, &syntax, true);
            });
        if !open {
            action = Some(DialogAction::Cancel);
        }
        if let Some(Dialog::MultResponse(d)) = &self.dialog {
            self.groups.clone_from(&d.groups);
        }
        match (action, syntax) {
            (Some(DialogAction::Ok), Ok(text)) => {
                let title = self.dialog.as_ref().map_or("dialog", Dialog::title);
                match (import, raw) {
                    (true, Ok(raw)) => self.open_named(raw, After::CloseDialog(title)),
                    _ => self.run(&text, None, After::CloseDialog(title)),
                }
            }
            (Some(DialogAction::Paste), Ok(text)) => {
                self.paste(&text);
                self.dialog = None;
            }
            (Some(DialogAction::Reset), _) => {
                if let Some(d) = self.dialog.as_mut() {
                    d.reset();
                }
                self.picked.clear();
            }
            (Some(DialogAction::Cancel), _) => self.dialog = None,
            _ => {}
        }
    }
}

impl App {
    /// One window, in the root viewport or its own. A data window lends its view to
    /// `self.view` while it is drawn.
    fn window(&mut self, ui: &mut Ui, id: WindowId) {
        if let Some(w) = self.windows.data_mut(id) {
            std::mem::swap(&mut self.view, &mut w.view);
        }
        self.draw(ui, id);
        match self.windows.data_mut(id) {
            Some(w) => std::mem::swap(&mut self.view, &mut w.view),
            // the window closed while it was drawn
            None => self.view = DataView::default(),
        }
    }

    /// Every window has the menu bar, the status bar and its question about unsaved work; the
    /// dialogs show in the window they were opened from.
    fn draw(&mut self, ui: &mut Ui, id: WindowId) {
        let Some(kind) = self.windows.get(id).map(|w| WindowKind::of(&w.kind)) else {
            return;
        };
        self.here = id;
        let data = kind == WindowKind::Data;
        let (outer, inner, focused, close, pressed) = ui.input(|i| {
            let v = i.viewport();
            let pressed = i.pointer.any_pressed();
            (
                v.outer_rect,
                v.inner_rect,
                v.focused,
                v.close_requested(),
                pressed,
            )
        });
        // a window not shown yet or minimized reports a tiny size or an odd place: kept as it was
        let inner = inner.filter(|r| usable_size([r.width(), r.height()]));
        let outer = outer.filter(|r| inner.is_some() && usable_position([r.min.x, r.min.y]));
        if let Some(w) = self.windows.get_mut(id) {
            w.position = outer.map(|r| r.min).or(w.position);
            w.size = inner.map(|r| r.size()).or(w.size);
        }
        if focused == Some(true) {
            self.windows.focused = Some(id);
            // the size and position a window of its kind opens with (no position on Wayland)
            let (size, position) = self.settings.window_mut(kind.name());
            if let Some(inner) = inner {
                *size = Some([inner.width(), inner.height()]);
            }
            if let Some(outer) = outer {
                *position = Some([outer.min.x, outer.min.y]);
            }
        }
        // a click anywhere in a data window makes its dataset the active one
        if data && pressed {
            self.click_activate(id);
        }
        let (files, hovering) = ui.input(|i| {
            let files: Vec<PathBuf> = i
                .raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect();
            (files, !i.raw.hovered_files.is_empty())
        });
        // files Finder opened with the app take the same way as files dropped on the window
        #[cfg(target_os = "macos")]
        let files = [files, crate::open_files::take()].concat();
        if !files.is_empty() {
            self.open_dropped(files);
        }
        if hovering {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("drop files"),
            ));
            let screen = ui.ctx().content_rect();
            painter.rect_filled(screen, 0.0, Color32::from_black_alpha(160));
            painter.text(
                screen.center(),
                Align2::CENTER_CENTER,
                t("window-drop-files"),
                FontId::proportional(20.0),
                Color32::WHITE,
            );
        }
        if data {
            self.find_keys(ui);
            self.grid_keys(ui);
        }
        // Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z inside a text field are that field's own undo and redo
        if !ui.ctx().text_edit_focused() {
            // Shift first: a shortcut matches with extra Shift too
            let (redo, undo) = ui.input_mut(|i| {
                let redo = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                    || i.consume_key(Modifiers::COMMAND, Key::Y);
                (redo, !redo && i.consume_key(Modifiers::COMMAND, Key::Z))
            });
            if redo {
                self.redo();
            } else if undo {
                self.undo();
            }
        }
        let mut run = None;
        egui::Panel::top(("menu", id)).show(ui, |ui| {
            self.menu(ui);
            match kind {
                WindowKind::Data => {
                    ui.add_space(2.0);
                    self.tabs(ui);
                }
                WindowKind::Syntax => {
                    ui.add_space(2.0);
                    run = self.syntax_toolbar(ui, id);
                }
                WindowKind::Output => {}
            }
        });
        if id == self.windows.root() && self.updates.visible() {
            egui::Panel::top("update").show(ui, |ui| self.updates.bar(ui));
        }
        egui::Panel::bottom(("status", id)).show(ui, |ui| self.status_bar(ui));
        // the log shows under the syntax and the output; the grids get the whole height
        if self.show_log && !data {
            egui::Panel::bottom(("log", id))
                .resizable(true)
                .default_size(150.0)
                .show(ui, |ui| self.log(ui));
        }
        egui::CentralPanel::default().show(ui, |ui| {
            // the scroll positions and selections of each window are its own
            ui.push_id(("window", id), |ui| match kind {
                WindowKind::Data if self.view.tab == Tab::Variables => self.variable_view(ui),
                WindowKind::Data => self.data_view(ui),
                WindowKind::Syntax => {
                    if let Some(w) = self.windows.syntax_mut(id) {
                        let data = self.session.dataset();
                        if w.ui(ui, id, data, &self.macros, &self.settings) {
                            run = Some(true);
                        }
                    }
                }
                WindowKind::Output => self.output_view(ui, id),
            });
        });
        if let Some(selection) = run
            && let Some(w) = self.windows.syntax(id)
        {
            let lines = selection.then(|| w.selected_lines());
            let source = w.text.clone();
            self.run(&source, lines, After::Editor(id));
        }
        let ctx = ui.ctx().clone();
        if data {
            self.confirm_window(&ctx);
            self.format_window(&ctx);
            self.labels_window(&ctx);
            self.missing_window(&ctx);
            self.values_window(&ctx);
        }
        if self.popups == id {
            self.popups(&ctx);
        }
        self.unsaved_window(&ctx);
        // the root's close requests come to `close_request`
        if close && id != self.windows.root() {
            self.close_window(id);
        }
    }

    /// The tables of an output window, with its navigator.
    fn output_view(&mut self, ui: &mut Ui, id: WindowId) {
        let light = !self.settings.paper_follows_system;
        let show = self.settings.output;
        let Some(o) = self.windows.output_mut(id) else {
            return;
        };
        o.view.light_paper = light;
        o.view.show = show;
        match o.view.ui(ui) {
            Some(output_view::Request::Export) => self.open_export(id, true, id),
            Some(output_view::Request::SaveChart { chart, png, paper }) => {
                self.save_chart(&chart, png, paper)
            }
            Some(output_view::Request::Status(status)) => self.status = status,
            Some(output_view::Request::Paste(syntax)) => self.paste(&syntax),
            Some(output_view::Request::Run(syntax)) => {
                self.run(&syntax, None, After::Show);
            }
            Some(output_view::Request::Delete) => self.delete_output(id),
            None => {}
        }
    }

    /// The toolbar of a syntax window: Run all, Run selection, the Active list and the file.
    /// Returns a run asked for: `true` for the selection.
    fn syntax_toolbar(&mut self, ui: &mut Ui, id: WindowId) -> Option<bool> {
        let mut run = None;
        let mut chosen = None;
        ui.horizontal(|ui| {
            if ui.button(t("syntax-run-all")).clicked() {
                run = Some(false);
            }
            if ui
                .button(t("syntax-run-selection"))
                .on_hover_text("Ctrl+Enter")
                .clicked()
            {
                run = Some(true);
            }
            ui.separator();
            ui.label(t("syntax-active"));
            let (names, active) = syntax_window::datasets(&self.session);
            ui.add_enabled_ui(!names.is_empty(), |ui| {
                ComboBox::from_id_salt(("active", id))
                    .selected_text(active.clone().unwrap_or_default())
                    .show_ui(ui, |ui| {
                        for name in names {
                            let is_active = active.as_ref() == Some(&name);
                            if ui.selectable_label(is_active, &name).clicked() && !is_active {
                                chosen = Some(name);
                            }
                        }
                    });
            });
            if let Some(file) = self.windows.syntax(id).and_then(|w| w.file.as_ref()) {
                ui.separator();
                ui.weak(file.display().to_string());
            }
        });
        if let Some(name) = chosen {
            self.run(&syntax_window::activate(&name), None, After::Show);
        }
        run
    }

    /// The dialogs, Settings and About, in the window they were opened from.
    fn popups(&mut self, ctx: &egui::Context) {
        self.dialog_window(ctx);
        let log_hidden = self.settings.log_hidden;
        let labels = settings_window::TableLabels {
            variables: self.session.setting("TVARS"),
            values: self.session.setting("TNUMBERS"),
            mioutput: self.session.setting("MIOUTPUT"),
        };
        // the plugins are asked to describe themselves, and those that offer updates to check
        // for them once a day, only while the dialog shows them
        let rows: Vec<crate::plugins::Row> = match self.settings_section {
            Some(Section::Plugins) => {
                self.plugins.checks_due(&self.settings, ctx);
                let paths = self.settings.plugins.iter().map(|p| &p.path);
                paths.map(|p| self.plugins.row(p, &self.settings)).collect()
            }
            _ => Vec::new(),
        };
        if let Some(id) = self.export_open {
            let any_selected = self
                .windows
                .output(id)
                .is_some_and(|o| !o.view.selected.is_empty());
            let chosen = crate::export_dialog::show(
                ctx,
                &mut self.export_open,
                &mut self.export_choice,
                any_selected,
            );
            if let Some((id, choice)) = chosen {
                self.export(id, choice);
            }
        }
        let chosen = self.settings.plugins.clone();
        let mut action = None;
        let set = settings_window::show(
            ctx,
            &mut self.settings_section,
            &mut self.settings,
            &labels,
            &mut self.connect,
            &rows,
            &mut action,
        );
        if let Some(syntax) = set {
            self.run(&syntax, None, After::Show);
        }
        if self.settings.plugins != chosen {
            self.plugins.changed();
        }
        match action {
            Some((program, PluginAction::Settings)) => {
                let data = self.session.dataset();
                if let Err(e) = self.plugins.open_dialog(&self.settings, data, &program) {
                    self.status = Err(e);
                }
            }
            Some((program, PluginAction::Check)) => self.plugins.check(&program, ctx),
            Some((program, PluginAction::Update)) => {
                let check = self.settings.plugin_check(&program);
                if let Some(update) = check.and_then(|c| c.update.clone()) {
                    self.plugins.install(&program, update, ctx);
                }
            }
            None => {}
        }
        let presets = self
            .plugins
            .dialog
            .is_some()
            .then(|| self.settings.presets.clone());
        let set = self.plugins.dialog_ui(ctx, &mut self.settings);
        if presets.is_some_and(|p| p != self.settings.presets) {
            // the window works on without them
            let _ = self.settings.save();
        }
        if let Some((syntax, values)) = set {
            // also kept for the data file, so reading it again before saving keeps them
            let file = self
                .session
                .dataset()
                .and_then(|d| d.file())
                .map(Path::to_path_buf);
            if let Some(file) = file {
                self.settings.remember_values(&file, &values);
            }
            // the templates, the active one and the global values changed with OK
            let _ = self.settings.save();
            // with no data open only the values kept on the computer change
            match (syntax.is_empty(), self.session.dataset().is_some()) {
                (false, true) => self.run(&syntax, None, After::Show),
                (false, false) => self.status = Ok(t("core-plugin-global-only").into()),
                (true, _) => {}
            }
            self.plugins.again();
        }
        if self.settings.log_hidden != log_hidden {
            self.show_log = !self.settings.log_hidden;
        }
        egui::Window::new(t("about-title"))
            .open(&mut self.about)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new(&self.logo).fit_to_exact_size(egui::vec2(48.0, 48.0)));
                    ui.heading("Statscraft");
                });
                ui.label(t_args(
                    "about-version",
                    &[("version", env!("CARGO_PKG_VERSION").into())],
                ));
                ui.label(t("about-what"));
                ui.label(t("about-license"));
                ui.hyperlink_to(t("about-source"), REPOSITORY);
                ui.hyperlink_to(t("menu-documentation"), DOCS);
                ui.collapsing(t("about-themes"), |ui| {
                    ui.add(egui::Label::new(RichText::new(themes::NOTICES).small()).wrap());
                });
                ui.collapsing(t("about-fonts"), |ui| {
                    ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(crate::fonts::NOTICES).small()).wrap(),
                        );
                    });
                });
            });
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        self.updates.poll();
        self.close_request(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // removes the endpoint file, so the command line says at once that no window runs
        self.server = None;
        let _ = self.settings.save();
        self.updates.restart();
    }

    /// The root draws the first window of the registry, and every other window as an
    /// immediate viewport (see windows.rs).
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let root = self.windows.root();
        let title = format!("{} - Statscraft", self.window_name(root));
        if title != self.title {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        // eframe 0.37 paints the root outside its event loop while the root is hidden (its
        // first frame) or minimized. A window that has no native window yet cannot get one
        // there (eframe panics), so it opens on the first frame the root is shown. Windows
        // open already are drawn every frame, or eframe would drop them.
        let hidden = frame
            .winit_window()
            .is_some_and(|w| w.is_visible() == Some(false) || w.is_minimized() == Some(true));
        for id in self.windows.ids() {
            if id == root {
                continue;
            }
            let viewport = self.windows.viewport(id);
            let made = ui.input(|i| {
                let info = i.raw.viewports.get(&viewport);
                info.is_some_and(|v| v.inner_rect.is_some())
            });
            if hidden && !made {
                ui.ctx().request_repaint();
                continue;
            }
            let builder = self.builder(id);
            ui.ctx()
                .show_viewport_immediate(viewport, builder, |ui, _| self.window(ui, id));
        }
        self.window(ui, root);
    }
}

impl App {
    /// The native window of a window that is not the root. A new one opens with the size and
    /// position the last window of its kind had, a little lower and to the right for each
    /// window of that kind open already; once open, the window keeps what the user gives it.
    fn builder(&self, id: WindowId) -> egui::ViewportBuilder {
        let mut builder = egui::ViewportBuilder::default()
            .with_title(format!("{} - Statscraft", self.window_name(id)))
            // the same X11 class and Wayland app id as the root (main.rs)
            .with_app_id("statscraft")
            .with_min_inner_size([480.0, 320.0])
            .with_icon(Arc::clone(&self.icon));
        let Some(w) = self.windows.get(id) else {
            return builder;
        };
        if w.size.is_some() {
            return builder;
        }
        let kind = WindowKind::of(&w.kind);
        let (size, position) = self.settings.window(kind.name());
        builder = builder.with_inner_size(size.unwrap_or(kind.size()));
        if let Some([x, y]) = position {
            let open = self.windows.iter().filter(|o| o.id != id);
            let others = open.filter(|o| WindowKind::of(&o.kind) == kind).count() as f32;
            builder = builder.with_position([x + 30.0 * others, y + 30.0 * others]);
        }
        builder
    }
}

/// The kinds of window, without what they hold.
#[derive(Clone, Copy, PartialEq, Debug)]
enum WindowKind {
    Data,
    Syntax,
    Output,
}

impl WindowKind {
    fn of(kind: &Kind) -> WindowKind {
        match kind {
            Kind::Data(_) => WindowKind::Data,
            Kind::Syntax(_) => WindowKind::Syntax,
            Kind::Output(_) => WindowKind::Output,
        }
    }

    /// Its name in the window settings.
    fn name(self) -> &'static str {
        match self {
            WindowKind::Data => "data",
            WindowKind::Syntax => "syntax",
            WindowKind::Output => "output",
        }
    }

    /// The size a window of this kind opens with the first time.
    fn size(self) -> [f32; 2] {
        match self {
            WindowKind::Data => [1100.0, 760.0],
            WindowKind::Syntax => [900.0, 680.0],
            WindowKind::Output => [1000.0, 760.0],
        }
    }
}

/// The last part of a path, for messages: the full path shows the user's folders and says
/// little about what went wrong with the file they just picked.
pub(crate) fn file_name(path: &Path) -> String {
    match path.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => path.display().to_string(),
    }
}

/// What the output window of `document` holds, else that of the designated one, as a
/// ReadOutput reply.
fn read_output(
    windows: &Registry,
    document: Option<&str>,
) -> Result<live::OutputContents, Vec<Failure>> {
    let id = match document {
        Some(name) => windows.with_document(name),
        None => windows.designated_output(),
    };
    let Some(output) = id.and_then(|id| windows.output(id)) else {
        let names: Vec<&str> = windows
            .iter()
            .filter_map(|w| match &w.kind {
                Kind::Output(o) => Some(o.document.as_str()),
                _ => None,
            })
            .collect();
        let message = match (document, names.is_empty()) {
            (_, true) => "the window has no output window".to_string(),
            (Some(name), false) => format!("no output document {name}; open: {}", names.join(", ")),
            (None, false) => "the window has no designated output window".to_string(),
        };
        return Err(vec![Failure::plain("window", message)]);
    };
    Ok(output.view.contents(&output.document))
}

/// Writes the output of a window to `path` as File > Export chose: what it wrote, or why not.
/// The window, the command line and agents all export through here.
fn write_export(
    view: &output_view::OutputView,
    path: &Path,
    choice: Choice,
) -> Result<String, String> {
    let chosen = &view.selected;
    let keep = |id| !choice.selected || chosen.contains(&id);
    // the choice, not the settings the window last drew with, says whether hidden items go
    let shown = output::Visibility {
        all: choice.hidden,
        ..view.exported()
    };
    let written =
        match choice.format {
            Format::Html => std::fs::write(path, output::html(&view.runs, keep, &shown))
                .map_err(|e| e.to_string()),
            Format::Pdf => std::fs::write(path, output::pdf(&view.runs, keep, &shown))
                .map_err(|e| e.to_string()),
            Format::Excel => {
                let exported = shown.exported(&view.runs, keep);
                let items = exported.iter().flat_map(|(_, tables)| tables);
                let items = items.map(|(table, chart, notes)| match chart {
                    Some(chart) => (statscraft_export::Item::Chart(chart), *notes),
                    None => (statscraft_export::Item::Table(table), *notes),
                });
                statscraft_export::write_xlsx_parts(path, items, choice.one_sheet)
                    .map_err(|e| e.to_string())
            }
        };
    match written {
        Ok(()) => Ok(t_args(
            "status-exported",
            &[("file", path.display().to_string().into())],
        )),
        Err(e) => Err(format!("{}: {e}", file_name(path))),
    }
}

/// The app icon as a texture, at 128 px so it stays sharp on a high-density screen.
fn logo(ctx: &egui::Context) -> egui::TextureHandle {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../icons/statscraft-128.png"))
        .expect("the bundled icon is a valid PNG");
    let size = [icon.width as usize, icon.height as usize];
    let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
    ctx.load_texture("logo", image, egui::TextureOptions::LINEAR)
}

/// The rest of `ui` as a sheet of paper: light with dark text when `light`, whatever the system
/// theme, as a spreadsheet or a document page stays light in dark mode.
pub(crate) fn paper(ui: &mut Ui, light: bool) {
    if light {
        ui.style_mut().visuals = egui::Visuals::light();
        square(&mut ui.style_mut().visuals);
    }
    let sheet = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(sheet, 0.0, ui.visuals().extreme_bg_color);
}

/// Square corners and no shadows for every control, menu and window, to match the flat square
/// grids, and the brand's accent colour.
pub(crate) fn square(visuals: &mut egui::Visuals) {
    crate::brand::accent(visuals);
    let none = egui::CornerRadius::ZERO;
    let widgets = &mut visuals.widgets;
    for state in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        state.corner_radius = none;
    }
    visuals.menu_corner_radius = none;
    visuals.window_corner_radius = none;
    visuals.window_shadow = egui::Shadow::NONE;
    visuals.popup_shadow = egui::Shadow::NONE;
}

/// The file a dataset was opened from or saved to, and the data as that left it.
type DataFile = (Option<PathBuf>, Option<Dataset>);

fn active_name(session: &Session) -> Option<String> {
    session.named_datasets().1.map(str::to_string)
}

/// The data of a dataset by name; None names the active dataset when it has no name.
fn dataset_named<'a>(session: &'a Session, name: Option<&str>) -> Option<&'a Dataset> {
    let (others, active) = session.named_datasets();
    if same(name, active) {
        return session.dataset();
    }
    let name = name?;
    let other = others.iter().find(|(n, _)| n.eq_ignore_ascii_case(name));
    other.and_then(|(_, data)| data.as_ref())
}

/// The data a window shows: a data window its dataset's, every other window the active one.
fn window_data<'a>(session: &'a Session, windows: &Registry, id: WindowId) -> Option<&'a Dataset> {
    match windows.data(id) {
        Some(w) => dataset_named(session, w.dataset.as_deref()),
        None => session.dataset(),
    }
}

/// The datasets that hold data, each of which has a data window: the active one first (None
/// when it has no name), then the other named ones.
fn shown_datasets(session: &Session) -> Vec<Option<String>> {
    let (others, active) = session.named_datasets();
    let active = session.dataset().map(|_| active.map(str::to_string));
    let others = others.iter().filter(|(_, data)| data.is_some());
    active
        .into_iter()
        .chain(others.map(|(name, _)| Some(name.clone())))
        .collect()
}

/// The syntax a click in the window of dataset `shown` runs: DATASET ACTIVATE, unless the
/// dataset is active or a click has asked for it already.
fn activation(shown: &str, active: Option<&str>, activating: Option<&str>) -> Option<String> {
    let busy = same(Some(shown), active) || same(Some(shown), activating);
    (!busy).then(|| syntax_window::activate(shown))
}

/// The syntax that closes the dataset `name` of a data window, with `active` the active
/// dataset when it runs and `other` another dataset with data. DATASET CLOSE of the active
/// dataset only takes its name away (the manual), so another dataset is activated first, or
/// NEW FILE empties the session when there is none. The active dataset without a name closes
/// the same way. None when the window shows no data.
fn close_data(
    name: Option<&str>,
    active: Option<&str>,
    has_data: bool,
    other: Option<&str>,
) -> Option<String> {
    let close = |n: &str| format!("DATASET CLOSE {n}.");
    match (name, other) {
        (Some(n), _) if !same(Some(n), active) => Some(close(n)),
        (Some(n), Some(o)) => Some(format!("{}\n{}", syntax_window::activate(o), close(n))),
        (Some(n), None) => Some(format!("{}\nNEW FILE.", close(n))),
        (None, _) if !has_data => None,
        (None, Some(o)) => Some(format!("NEW FILE.\n{}", syntax_window::activate(o))),
        (None, None) => Some("NEW FILE.".into()),
    }
}

/// The output of a run's commands as the output windows take it: per document a run label
/// (None for the origin of the run) and each command's heading, syntax and tables. A file
/// that OUTPUT OPEN read is a run of its own, labelled with the file.
type Groups = Vec<(
    Option<String>,
    Option<String>,
    Vec<statscraft_engine::output_file::Shown>,
)>;

fn output_groups(outputs: Vec<CommandResult>, source: &str, from_editor: bool) -> Groups {
    let mut groups: Groups = Vec::new();
    // the text is read once, not for each of thousands of commands
    let lines = output::SourceLines::new(source);
    for out in outputs {
        if let Some((file, items)) = out.opened {
            let commands = statscraft_engine::output_file::by_command(&items);
            groups.push((out.document, Some(file), commands));
            continue;
        }
        let heading = match (from_editor, out.first_line == out.last_line) {
            (false, _) => out.name,
            (true, true) => format!("{}, line {}", out.name, out.first_line),
            (true, false) => {
                format!("{}, lines {}-{}", out.name, out.first_line, out.last_line)
            }
        };
        let syntax = lines.get(out.first_line, out.last_line);
        // a chart keeps its data table: for Show data, Copy and a kind that is not drawn
        let mut tables: Vec<_> = out.tables.into_iter().map(|t| (t, None)).collect();
        let charts = out.charts.into_iter();
        tables.extend(charts.map(|chart| (chart.data_table(), Some(chart))));
        let command = statscraft_engine::output_file::Shown {
            heading,
            heading_hidden: false,
            syntax,
            leaves: tables,
        };
        let group = groups
            .iter_mut()
            .find(|(d, label, _)| label.is_none() && *d == out.document);
        match group {
            Some((_, _, commands)) => commands.push(command),
            None => groups.push((out.document, None, vec![command])),
        }
    }
    groups
}

/// The output windows follow what OUTPUT MODIFY changed in their documents.
fn follow_modified(windows: &mut Registry, outputs: &[CommandResult]) {
    for modified in outputs.iter().flat_map(|out| &out.modified) {
        if let Some(id) = windows.with_document(&modified.document)
            && let Some(window) = windows.output_mut(id)
        {
            window.view.apply_modified(&modified.items);
        }
    }
}

fn output_document(session: &Session, name: &str) -> Option<statscraft_engine::OutputDocument> {
    let documents = session.output_documents().into_iter();
    documents
        .into_iter()
        .find(|d| same(Some(&d.name), Some(name)))
}

/// What closing the window of an output document would lose.
fn unsaved_output(session: &Session, name: &str) -> Option<String> {
    let document = output_document(session, name).filter(|d| d.unsaved)?;
    let file = document.file.as_deref().and_then(Path::file_name);
    Some(match file {
        Some(file) => t_args(
            "unsaved-output-file",
            &[
                ("name", document.name.as_str().into()),
                ("file", file.to_string_lossy().into_owned().into()),
            ],
        ),
        None => t_args(
            "unsaved-output-no-file",
            &[("name", document.name.as_str().into())],
        ),
    })
}

/// Deletes the selected tables of an output window from the session's document, then from
/// the window; neither changes when the document refuses.
fn delete_selected(
    session: &mut Session,
    window: &mut crate::windows::OutputWindow,
) -> Result<(), String> {
    let positions = window.view.selected_positions();
    session.delete_output(&window.document, &positions)?;
    window.view.delete_selected();
    Ok(())
}

/// The output window that shows the tables of a command: the window of their document, else
/// the designated output window (a document renamed or closed later in the same run).
fn output_window(windows: &Registry, document: Option<&str>) -> Option<WindowId> {
    document
        .and_then(|d| windows.with_document(d))
        .or_else(|| windows.designated_output())
}

/// The file and saved data when the active dataset changes from `old` to `new`: the current
/// ones are kept under the old name and the new dataset's come back. A name given to the
/// unnamed active dataset keeps its file.
fn switch_data(
    kept: &mut std::collections::HashMap<String, DataFile>,
    current: DataFile,
    old: Option<String>,
    new: Option<String>,
) -> DataFile {
    let restored = new.and_then(|name| kept.remove(&name));
    match old {
        Some(old) => {
            kept.insert(old, current);
            restored.unwrap_or_default()
        }
        None => restored.unwrap_or(current),
    }
}

/// The data when it differs from its file: when it is not what the last open or save left.
/// It is named by its file, else by its dataset name.
fn unsaved_data(
    data: Option<&Dataset>,
    data_saved: Option<&Dataset>,
    data_file: Option<&Path>,
    dataset: Option<&str>,
) -> Vec<String> {
    let file = data_file.and_then(Path::file_name);
    let name = match (file, dataset) {
        (Some(file), _) => file.to_string_lossy().into_owned(),
        (None, Some(dataset)) => t_args("unsaved-dataset-no-file", &[("name", dataset.into())]),
        (None, None) => t("unsaved-no-file").into(),
    };
    data.is_some_and(|d| Some(d) != data_saved)
        .then(|| t_args("unsaved-data-item", &[("name", name.into())]))
        .into_iter()
        .collect()
}

/// A run whose last command is GET, GET DATA or SAVE leaves the data as that file holds it;
/// a DATASET NAME after it, as opening a file from the window adds, changes no data.
fn ends_on_file(commands: &[CommandResult]) -> bool {
    commands
        .iter()
        .rfind(|c| c.name != "DATASET NAME")
        .is_some_and(|c| matches!(c.name.as_str(), "GET" | "GET DATA" | "SAVE"))
}

/// What the status bar says about the warnings of the last run.
fn warning_note(warnings: usize) -> Option<String> {
    match warnings {
        0 => None,
        n => Some(t_args("status-warnings", &[("count", n.into())])),
    }
}

/// Where the Data View draws a variable's values and value labels: its alignment, else
/// numbers to the right and strings to the left.
fn cell_align(variable: &statscraft_data::Variable) -> Align {
    match variable.alignment() {
        Some("left") => Align::Min,
        Some("center") => Align::Center,
        Some(_) => Align::Max,
        None if variable.is_string() => Align::Min,
        None => Align::Max,
    }
}

/// The cases the FILTER in force leaves out, whose row numbers the Data View strikes through.
fn filtered_out(data: &Dataset) -> impl Fn(usize) -> bool + '_ {
    let filter = data
        .filter_variable()
        .and_then(|name| data.variable(name).ok());
    move |case| filter.as_ref().is_some_and(|f| !f.keeps(case))
}

/// The split, filter and weight in force, as the status bar names them, each with the dialog
/// that changes it.
fn data_states(data: &Dataset) -> Vec<(String, Dialog)> {
    let mut states = Vec::new();
    if let Some(split) = data.split_file() {
        let args = [("variables", split.variables.join(" ").into())];
        states.push((
            match split.layered {
                true => t_args("status-split-layered", &args),
                false => t_args("status-split-separate", &args),
            },
            Dialog::SplitFile(SplitFile::current(Some(split))),
        ));
    }
    if let Some(name) = data.filter_variable() {
        states.push((
            t_args("status-filter", &[("name", name.into())]),
            Dialog::SelectCases(Default::default()),
        ));
    }
    if let Some(name) = data.weight_variable() {
        states.push((
            t_args("status-weight", &[("name", name.into())]),
            Dialog::WeightCases(WeightCases::current(Some(name))),
        ));
    }
    states
}

/// The text of an Edit menu item that undoes or redoes `syntax`: the verb and the run's first
/// line, shortened.
fn step_label(verb: &str, syntax: Option<&str>) -> String {
    let Some(first) = syntax.map(|s| s.lines().next().unwrap_or_default().trim()) else {
        return verb.to_string();
    };
    match first.chars().count() > 40 {
        true => format!("{verb} {}...", first.chars().take(40).collect::<String>()),
        false => format!("{verb} {first}"),
    }
}

/// The macros defined by the commands of the session that ran, each name once.
fn session_macros(log: &[statscraft_engine::session::LogEntry]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for entry in log.iter().filter(|e| e.result.is_ok() && !e.undone) {
        for name in highlight::macro_names(&entry.syntax) {
            if !names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
                names.push(name);
            }
        }
    }
    names
}

/// Whether the dataset has a string variable of that name.
/// Labelling the categories of a set by the counted value needs a label for that value in
/// every variable, a different one each (ignoring case), as MRSETS checks when it runs.
fn counted_labels(data: &Dataset, variables: &[String], counted: &str) -> Result<(), String> {
    let mut seen: Vec<String> = Vec::new();
    for name in variables {
        let label = data.variable(name).ok().and_then(|v| {
            v.value_labels().iter().find_map(|(value, label)| {
                let hit = match value {
                    Value::Number(n) => counted.trim().parse::<f64>() == Ok(*n),
                    Value::String(s) => s.trim_end() == counted.trim_end(),
                };
                hit.then(|| label.to_lowercase())
            })
        });
        match label {
            None => return Err(t_args("core-no-counted-label", &[("name", name.into())])),
            Some(label) if seen.contains(&label) => {
                return Err(t_args("core-same-counted-label", &[("name", name.into())]));
            }
            Some(label) => seen.push(label),
        }
    }
    Ok(())
}

fn is_string(data: &Dataset, name: &str) -> bool {
    data.variable(name.trim()).is_ok_and(|v| v.is_string())
}

fn error_text(errors: &[Failure]) -> String {
    errors
        .iter()
        .map(Failure::text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// A file dialog that opens in `folder` when there is one.
pub(crate) fn file_dialog(folder: &Option<PathBuf>) -> rfd::FileDialog {
    match folder {
        Some(folder) => rfd::FileDialog::new().set_directory(folder),
        None => rfd::FileDialog::new(),
    }
}

fn is_syntax_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("sps"))
}

/// The body of Open Data: the sheet, names row and range of a workbook, or the delimiter and
/// names row of a text file.
fn import_body(ui: &mut Ui, d: &mut ImportData) {
    ui.label(&d.path);
    if let Some(problem) = &d.problem {
        ui.colored_label(ui.visuals().warn_fg_color, problem);
        return;
    }
    ui.add_space(6.0);
    if is_workbook(Path::new(&d.path)) {
        ui.horizontal(|ui| {
            ui.strong(t("import-sheet"));
            let shown = d.sheets.get(d.sheet).cloned().unwrap_or_default();
            ComboBox::new("import sheet", "")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (i, name) in d.sheets.iter().enumerate() {
                        ui.selectable_value(&mut d.sheet, i, name);
                    }
                });
        });
        ui.checkbox(&mut d.names, t("import-names-first-row"));
        ui.horizontal(|ui| {
            ui.strong(t("import-range"));
            ui.add(
                TextEdit::singleline(&mut d.range)
                    .hint_text(t("import-whole-sheet"))
                    .desired_width(120.0),
            );
        });
    } else {
        ui.horizontal(|ui| {
            ui.strong(t("import-delimiter"));
            for (c, _) in TEXT_DELIMITERS {
                let label = match c {
                    ',' => t("import-comma"),
                    ';' => t("import-semicolon"),
                    _ => t("import-tab"),
                };
                ui.radio_value(&mut d.delimiter, c, label);
            }
        });
        ui.checkbox(&mut d.names, t("import-names-first-line"));
        ui.weak(t("import-first-line"));
        ui.label(RichText::new(&d.first_line).monospace());
    }
}

/// A workbook or text file, which opens through the Open Data dialog.
fn is_import_file(path: &Path) -> bool {
    let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase());
    is_workbook(path) || matches!(extension.as_deref(), Some("csv" | "txt" | "tab" | "dat"))
}

fn is_output_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("scout"))
}

fn is_data_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("sav") || e.eq_ignore_ascii_case("zsav"))
}

/// What a drop of files from the file manager opens: one data file, one syntax file, and a
/// note naming the files left alone.
#[derive(Debug, Default, PartialEq)]
struct Dropped {
    data: Option<PathBuf>,
    syntax: Option<PathBuf>,
    /// Output files, each opening in an output window of its own.
    output: Vec<PathBuf>,
    note: Option<String>,
}

fn dropped(paths: Vec<PathBuf>) -> Dropped {
    let mut drop = Dropped::default();
    let (mut extra, mut other) = (Vec::new(), Vec::new());
    for path in paths {
        let slot = if is_data_file(&path) || is_import_file(&path) {
            &mut drop.data
        } else if is_syntax_file(&path) {
            &mut drop.syntax
        } else if is_output_file(&path) {
            drop.output.push(path);
            continue;
        } else {
            other.push(path);
            continue;
        };
        if slot.is_none() {
            *slot = Some(path);
        } else {
            extra.push(path);
        }
    }
    let name = |p: &PathBuf| {
        p.file_name().map_or_else(
            || p.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        )
    };
    let mut reasons = Vec::new();
    if !extra.is_empty() {
        reasons.push(t("window-one-data-one-syntax"));
    }
    if !other.is_empty() {
        reasons.push(t("window-opens"));
    }
    if !reasons.is_empty() {
        let names: Vec<String> = extra.iter().chain(&other).map(name).collect();
        let args = [
            ("files", names.join(", ").into()),
            ("reasons", reasons.join("; ").into()),
        ];
        drop.note = Some(t_args("window-not-opened", &args));
    }
    drop
}

/// The foot of every dialog that writes syntax: the syntax, or why it has none yet, then OK,
/// Paste, Reset when `reset`, and Cancel. Escape cancels, unless it closes a list.
fn dialog_footer(
    ui: &mut Ui,
    syntax: &Result<String, String>,
    reset: bool,
) -> Option<DialogAction> {
    // a list drawn open in this frame, above, takes the Escape
    let escape = ui.input(|i| i.key_pressed(Key::Escape)) && !ui.ctx().any_popup_open();
    ui.separator();
    ui.weak(t("dialog-syntax"));
    match syntax {
        Ok(text) => {
            ui.add(egui::Label::new(RichText::new(text).monospace()).wrap());
        }
        Err(message) => {
            ui.colored_label(ui.visuals().warn_fg_color, message);
        }
    }
    ui.add_space(6.0);
    let mut action = escape.then_some(DialogAction::Cancel);
    ui.horizontal(|ui| {
        let ready = syntax.is_ok();
        if ui
            .add_enabled(ready, crate::brand::primary(ui, t("button-ok")))
            .clicked()
        {
            action = Some(DialogAction::Ok);
        }
        if ui
            .add_enabled(ready, egui::Button::new(t("button-paste")))
            .clicked()
        {
            action = Some(DialogAction::Paste);
        }
        if reset && ui.button(t("button-reset")).clicked() {
            action = Some(DialogAction::Reset);
        }
        if ui.button(t("button-cancel")).clicked() {
            action = Some(DialogAction::Cancel);
        }
    });
    action
}

/// A click in a grid changes its selection: a cell (with Shift the block to it), a row number
/// or a column header (with Shift a range, with Ctrl one more or one less). A drag selects from
/// where it began to where it is. True when a drag across cells moved the cursor, which then
/// scrolls into view.
fn select(
    selection: &mut Option<grid::Selection>,
    events: &GridEvents,
    modifiers: Modifiers,
) -> bool {
    let (shift, ctrl) = (modifiers.shift, modifiers.command);
    if let Some(at) = events.clicked {
        match selection {
            Some(s) if shift => s.extend_to(at),
            _ => *selection = Some(grid::Selection::cell(at)),
        }
    }
    if let Some(r) = events.row_clicked {
        selection
            .get_or_insert_with(Default::default)
            .click_row(r, shift, ctrl);
    }
    if let Some(c) = events.column_clicked {
        selection
            .get_or_insert_with(Default::default)
            .click_column(c, shift, ctrl);
    }
    if let (Some(s), Some((from, to))) = (selection.as_mut(), events.dragged) {
        s.drag(from, to);
    }
    // a right click keeps a selection of whole rows or columns that holds it, for a menu over
    // all of them; a cell becomes the selected cell
    match events.secondary {
        Some(grid::Hit::Header(c)) => selection
            .get_or_insert_with(Default::default)
            .right_click_column(c),
        Some(grid::Hit::Number(r)) => selection
            .get_or_insert_with(Default::default)
            .right_click_row(r),
        Some(grid::Hit::Cell(r, c)) if !selection.as_ref().is_some_and(|s| s.contains(r, c)) => {
            *selection = Some(grid::Selection::cell((r, c)));
        }
        _ => {}
    }
    matches!(
        events.dragged,
        Some((grid::Hit::Cell(..), grid::Hit::Cell(..)))
    )
}

/// One item of a grid's right-click menu, off with the reason on hover when it cannot be used;
/// true when it was clicked.
fn menu_entry(ui: &mut Ui, e: &grid_menu::Entry) -> bool {
    let button = egui::Button::new(e.label.as_str());
    let button = match e.shortcut {
        Some(key) => button.shortcut_text(key),
        None => button,
    };
    let response = ui.add_enabled(e.enabled, button);
    match &e.hover {
        Some(text) => response
            .on_hover_text(text)
            .on_disabled_hover_text(text)
            .clicked(),
        None => response.clicked(),
    }
}

/// A text editor over one grid cell. Returns (commit, cancel): Enter or leaving the cell
/// commits, Escape cancels.
fn cell_editor(ui: &mut Ui, rect: Rect, edit: &mut CellEdit) -> (bool, bool) {
    let response = ui.put(
        rect,
        TextEdit::singleline(&mut edit.text)
            .id_salt("cell_editor")
            .margin(vec2(4.0, 2.0)),
    );
    if !edit.started {
        response.request_focus();
        // start with the whole value selected, so typing replaces it
        if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), response.id) {
            let all = egui::text::CCursorRange::select_all_str(&edit.text);
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), response.id);
        }
        edit.started = true;
        return (false, false);
    }
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        return (false, true);
    }
    (response.lost_focus(), false)
}

/// Shown after the name of a Data View column that is text made of numbers.
const NUMBERS_AS_TEXT_MARK: &str = "(123)";

/// The narrowest a dragged column gets.
const MIN_COLUMN: f32 = 20.0;

/// Draws only the visible cells of a large grid, with a header row and row numbers that stay
/// in view, and reports clicks and drags by (row, column). The number of a row that `struck`
/// names gets a diagonal stroke, as a case the filter leaves out. A cell without text (None)
/// is system-missing and shows a small grey dot, where an empty string shows nothing.
#[allow(clippy::too_many_arguments)]
fn paint_grid(
    ui: &mut Ui,
    id: &str,
    headers: &[String],
    widths: &[f32],
    rows: usize,
    selected: Option<&grid::Selection>,
    follow: bool,
    cell: &dyn Fn(usize, usize) -> (Option<String>, Align),
    struck: &dyn Fn(usize) -> bool,
    editing: Option<(usize, usize)>,
    fill: Option<&fill::Handle>,
    reorder: Option<ReorderMode>,
    editor: &mut dyn FnMut(&mut Ui, Rect),
) -> GridEvents {
    let font = TextStyle::Body.resolve(ui.style());
    let row_height = font.size + 10.0;
    let header_height = row_height + 2.0;
    let number_width = (rows.max(1).to_string().len() as f32 * font.size * 0.6 + 20.0).max(48.0);
    let offsets = grid::offsets(widths);
    // the cells' full size in f64; it is never laid out, only the visible part is drawn
    let content = (
        *offsets.last().unwrap_or(&0.0),
        grid::row_top(rows, row_height),
    );
    let mut events = GridEvents::default();

    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    // scroll bars only where the cells do not fit, each taking room from the other's view
    let bar = 10.0;
    let fits = |room: f32, used: f64| used <= f64::from(room);
    let mut vertical = !fits(rect.height() - header_height, content.1);
    let horizontal = !fits(
        rect.width() - number_width - vertical as u8 as f32 * bar,
        content.0,
    );
    vertical = vertical || !fits(rect.height() - header_height - bar, content.1) && horizontal;
    let view = Rect::from_min_max(
        rect.min,
        rect.max - vec2(vertical as u8 as f32 * bar, horizontal as u8 as f32 * bar),
    );
    let body = (
        f64::from((view.width() - number_width).max(0.0)),
        f64::from((view.height() - header_height).max(0.0)),
    );

    // the scroll is kept in f64 points: a million rows lie further down than f32 holds exactly
    let scroll_id = ui.make_persistent_id((id, "scroll"));
    let (mut sx, mut sy) = ui.data(|d| d.get_temp::<(f64, f64)>(scroll_id).unwrap_or_default());
    if ui.is_enabled() && ui.rect_contains_pointer(rect) {
        let delta = ui.input(|i| i.smooth_scroll_delta);
        if delta != egui::Vec2::ZERO {
            sx -= f64::from(delta.x);
            sy -= f64::from(delta.y);
            ui.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        }
    }
    // a drag that began on a cell, a header, a row number or the fill handle scrolls the cells
    // while the pointer is held outside them, along the axes it moves on (a header drag goes
    // sideways, a row number drag up and down); the flags are the last frame's: the pointer
    // moves, the grid follows
    let drag_id = ui.make_persistent_id((id, "drag"));
    let (drag_x, drag_y) = ui.data(|d| d.get_temp::<(bool, bool)>(drag_id).unwrap_or_default());
    let cells_min = view.min + vec2(number_width, header_height);
    if (drag_x || drag_y)
        && ui.is_enabled()
        && let Some(p) = ui.input(|i| i.pointer.latest_pos())
    {
        let seconds = f64::from(ui.input(|i| i.stable_dt).min(0.1));
        let (vx, vy) = (
            if drag_x {
                grid::edge_speed(p.x, cells_min.x, view.max.x)
            } else {
                0.0
            },
            if drag_y {
                grid::edge_speed(p.y, cells_min.y, view.max.y)
            } else {
                0.0
            },
        );
        if vx != 0.0 || vy != 0.0 {
            sx += vx * seconds;
            sy += vy * seconds;
            // the pointer holds still outside the grid: no event would draw the next frame
            ui.ctx().request_repaint();
        }
    }
    if follow && let Some((r, c)) = selected.map(|s| s.cursor) {
        // in the cells' own points: the header and the row numbers lie outside them
        let top = grid::row_top(r.min(rows.saturating_sub(1)), row_height);
        sy = grid::scroll_to(top, top + f64::from(row_height), body.1, sy);
        let c = c.min(widths.len().saturating_sub(1));
        if c + 1 < offsets.len() {
            sx = grid::scroll_to(offsets[c], offsets[c + 1], body.0, sx);
        }
    }
    if vertical {
        let track = Rect::from_min_max(
            pos2(view.right(), rect.top()),
            pos2(rect.right(), view.bottom()),
        );
        scroll_bar(
            ui,
            scroll_id.with("v"),
            track,
            true,
            &mut sy,
            content.1,
            body.1,
        );
    }
    if horizontal {
        let track = Rect::from_min_max(
            pos2(rect.left(), view.bottom()),
            pos2(view.right(), rect.bottom()),
        );
        scroll_bar(
            ui,
            scroll_id.with("h"),
            track,
            false,
            &mut sx,
            content.0,
            body.0,
        );
    }
    sx = grid::clamp_scroll(sx, content.0, body.0);
    sy = grid::clamp_scroll(sy, content.1, body.1);
    ui.data_mut(|d| d.insert_temp(scroll_id, (sx, sy)));

    let clip = view.intersect(ui.clip_rect());
    let painter = ui.painter().with_clip_rect(clip);
    let visuals = ui.visuals().clone();
    let line = Stroke::new(1.0, visuals.widgets.noninteractive.bg_stroke.color);
    let header_fill = visuals.widgets.noninteractive.weak_bg_fill;
    let visible_rows = grid::visible_rows(sy, sy + body.1, row_height, rows);
    let visible_columns = grid::visible_columns(&offsets, sx, sx + body.0);
    // every position is taken relative to the view, so it stays a small f32
    let cells = view.min + vec2(number_width, header_height);
    let x = |c: usize| cells.x + grid::on_screen(offsets[c], sx);
    let y = |r: usize| cells.y + grid::on_screen(grid::row_top(r, row_height), sy);
    let cell_rect = |r: usize, c: usize| {
        Rect::from_min_max(pos2(x(c), y(r)), pos2(x(c + 1), y(r) + row_height))
    };
    // a text too wide for its cell shows its start and ends in an ellipsis, so a number
    // cut short never reads as a different number, and it keeps the alignment of its
    // column: a right-aligned column stays flush at the right
    let text_in =
        |painter: &egui::Painter, rect: Rect, text: String, align: Align, color: Color32| {
            let painter = painter.with_clip_rect(rect.shrink(1.0).intersect(painter.clip_rect()));
            let format = egui::TextFormat::simple(font.clone(), color);
            let mut job = egui::text::LayoutJob::single_section(text, format);
            job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 12.0);
            let galley = painter.layout_job(job);
            let width = galley.size().x;
            let x = match align {
                Align::Max => rect.right() - 6.0 - width,
                Align::Center => rect.center().x - width / 2.0,
                Align::Min => rect.left() + 6.0,
            };
            let y = rect.center().y - galley.size().y / 2.0;
            painter.galley(pos2(x, y), galley, color);
        };

    let (left, right) = (x(visible_columns.start), x(visible_columns.end));
    // a selection of more than one cell is shaded, the cursor framed
    let wide = selected.filter(|s| s.is_wide());
    let marked = visuals.selection.bg_fill.gamma_multiply(0.3);
    for r in visible_rows.clone() {
        if r % 2 == 1 {
            let band = Rect::from_min_max(pos2(left, y(r)), pos2(right, y(r) + row_height));
            painter.rect_filled(band, 0.0, visuals.faint_bg_color);
        }
        for c in visible_columns.clone() {
            if wide.is_some_and(|s| s.contains(r, c)) {
                painter.rect_filled(cell_rect(r, c), 0.0, marked);
            }
            let rect = cell_rect(r, c);
            match cell(r, c) {
                (Some(text), _) if text.is_empty() => {}
                (Some(text), align) => text_in(&painter, rect, text, align, visuals.text_color()),
                (None, align) => {
                    let x = match align {
                        Align::Max => rect.right() - 8.0,
                        Align::Center => rect.center().x,
                        Align::Min => rect.left() + 8.0,
                    };
                    let dot = pos2(x, rect.center().y);
                    painter.circle_filled(dot, 1.5, visuals.weak_text_color());
                }
            }
        }
        painter.hline(left..=right, y(r) + row_height, line);
    }
    let bottom = y(visible_rows.end).min(clip.bottom());
    for c in visible_columns.clone() {
        painter.vline(x(c + 1), clip.top()..=bottom, line);
    }
    if let Some((r, c)) = selected.map(|s| s.cursor)
        && visible_rows.contains(&r)
        && visible_columns.contains(&c)
    {
        let stroke = Stroke::new(2.0, visuals.selection.stroke.color);
        painter.rect_stroke(cell_rect(r, c), 0.0, stroke, StrokeKind::Inside);
    }
    events.page = visible_rows.len().saturating_sub(1);
    if let Some((r, c)) = editing
        && visible_rows.contains(&r)
        && visible_columns.contains(&c)
    {
        ui.scope_builder(UiBuilder::new().max_rect(view), |ui| {
            ui.set_clip_rect(clip);
            editor(ui, cell_rect(r, c));
        });
    }

    // the header row and the row numbers stay in view while the cells scroll
    let (top, side) = (view.top(), view.left());
    let header = Rect::from_min_max(view.min, pos2(view.right(), top + header_height));
    painter.rect_filled(header, 0.0, header_fill);
    for c in visible_columns.clone() {
        let rect = Rect::from_min_max(pos2(x(c), top), pos2(x(c + 1), top + header_height));
        if selected.is_some_and(|s| s.columns.contains(&c)) {
            painter.rect_filled(rect, 0.0, visuals.selection.bg_fill);
        }
        text_in(
            &painter,
            rect,
            headers[c].clone(),
            Align::Min,
            visuals.strong_text_color(),
        );
        painter.vline(x(c + 1), rect.y_range(), line);
        // drag a column's right border in the header to change its width
        let border =
            Rect::from_center_size(pos2(x(c + 1), rect.center().y), vec2(8.0, header_height))
                .intersect(clip);
        let handle = ui.interact(
            border,
            ui.make_persistent_id((id, "resize", c)),
            Sense::drag(),
        );
        if handle.hovered() || handle.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
        }
        if let Some(pointer) = handle.interact_pointer_pos()
            && (handle.dragged() || handle.drag_stopped())
        {
            let width = (pointer.x - x(c)).max(MIN_COLUMN);
            events.resized = Some((c, width, handle.drag_stopped()));
        }
    }
    painter.hline(view.x_range(), top + header_height, line);
    let numbers = Rect::from_min_max(
        pos2(side, top + header_height),
        pos2(side + number_width, bottom),
    );
    painter.rect_filled(numbers, 0.0, header_fill);
    // a row scrolled half under the header shows only the part below it
    let number_painter = painter.with_clip_rect(numbers.intersect(clip));
    for r in visible_rows.clone() {
        let rect = Rect::from_min_max(
            pos2(side, y(r)),
            pos2(side + number_width, y(r) + row_height),
        );
        if selected.is_some_and(|s| s.rows.contains(&r)) {
            number_painter.rect_filled(rect, 0.0, visuals.selection.bg_fill);
        }
        text_in(
            &number_painter,
            rect,
            (r + 1).to_string(),
            Align::Max,
            visuals.weak_text_color(),
        );
        if struck(r) {
            let shrunk = rect.shrink2(vec2(6.0, 3.0));
            let stroke = Stroke::new(1.5, visuals.text_color());
            number_painter.line_segment([shrunk.left_bottom(), shrunk.right_top()], stroke);
        }
    }
    painter.vline(side + number_width, clip.top()..=bottom, line);
    painter.rect_filled(
        Rect::from_min_size(view.min, vec2(number_width, header_height)),
        0.0,
        header_fill,
    );

    let sizes = (number_width, header_height, row_height);
    let at = |pos: egui::Pos2| grid::hit(pos - view.min, (sx, sy), sizes, &offsets, rows);
    let hit = response.interact_pointer_pos().and_then(at);
    let mut dragging = (false, false);
    let left = egui::PointerButton::Primary;
    let reorder_id = ui.make_persistent_id((id, "reordering"));
    let mut reordering = ui.data(|d| d.get_temp::<Option<usize>>(reorder_id).unwrap_or(None));
    let can_reorder_hit = |h: Option<grid::Hit>| match (reorder, h, selected) {
        (Some(ReorderMode::Rows(count)), Some(grid::Hit::Number(r)), Some(s)) => {
            r < count && s.rows.contains(&r)
        }
        (Some(ReorderMode::Columns(count)), Some(grid::Hit::Header(c)), Some(s)) => {
            c < count && s.columns.contains(&c)
        }
        _ => false,
    };
    if reordering.is_none()
        && !response.dragged_by(left)
        && can_reorder_hit(response.hover_pos().and_then(at))
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    if response.dragged_by(left) {
        let from = ui.input(|i| i.pointer.press_origin()).and_then(at);
        let modifiers = ui.input(|i| i.modifiers);
        if response.drag_started_by(left)
            && !modifiers.shift
            && !modifiers.command
            && can_reorder_hit(from)
        {
            reordering = match (reorder, response.interact_pointer_pos()) {
                (Some(ReorderMode::Rows(count)), Some(p)) => Some(grid::drop_row(
                    p.y - view.min.y,
                    sy,
                    header_height,
                    row_height,
                    count,
                )),
                (Some(ReorderMode::Columns(count)), Some(p)) => Some(grid::drop_column(
                    p.x - view.min.x,
                    sx,
                    number_width,
                    &offsets,
                    count,
                )),
                _ => None,
            };
        }
        if reordering.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(p) = response.interact_pointer_pos() {
                reordering = match reorder {
                    Some(ReorderMode::Rows(count)) => {
                        dragging = (false, true);
                        Some(grid::drop_row(
                            p.y - view.min.y,
                            sy,
                            header_height,
                            row_height,
                            count,
                        ))
                    }
                    Some(ReorderMode::Columns(count)) => {
                        dragging = (true, false);
                        Some(grid::drop_column(
                            p.x - view.min.x,
                            sx,
                            number_width,
                            &offsets,
                            count,
                        ))
                    }
                    None => None,
                };
            }
            if let Some(slot) = reordering {
                let stroke = Stroke::new(2.5, visuals.selection.stroke.color);
                match reorder {
                    Some(ReorderMode::Rows(_)) => {
                        let line_clip = Rect::from_min_max(
                            pos2(view.left(), top + header_height - 2.0),
                            view.max,
                        )
                        .intersect(clip);
                        let y_pos = y(slot);
                        painter.with_clip_rect(line_clip).hline(
                            view.left()..=view.right(),
                            y_pos,
                            stroke,
                        );
                    }
                    Some(ReorderMode::Columns(_)) => {
                        let line_clip = Rect::from_min_max(
                            pos2(side + number_width - 2.0, view.top()),
                            view.max,
                        )
                        .intersect(clip);
                        let x_pos = x(slot);
                        painter
                            .with_clip_rect(line_clip)
                            .vline(x_pos, view.top()..=bottom, stroke);
                    }
                    None => {}
                }
            }
        } else {
            // the press that began the drag selects as a click would
            if response.drag_started_by(left) {
                match from {
                    Some(grid::Hit::Header(c)) => events.column_clicked = Some(c),
                    Some(grid::Hit::Number(r)) => events.row_clicked = Some(r),
                    Some(grid::Hit::Cell(r, c)) => events.clicked = Some((r, c)),
                    _ => {}
                }
            }
            // a drag held beyond the cells counts as at their edge, and the scroll brings the rest
            let reached = from
                .zip(response.interact_pointer_pos())
                .and_then(|(from, pointer)| {
                    grid::drag_point(from, pointer, view, number_width, header_height)
                })
                .and_then(at);
            dragging = match from {
                Some(grid::Hit::Cell(..)) => (true, true),
                Some(grid::Hit::Header(_)) => (true, false),
                Some(grid::Hit::Number(_)) => (false, true),
                _ => (false, false),
            };
            events.dragged = from.zip(reached);
        }
    } else if let Some(slot) = reordering.take() {
        events.reordered = Some(slot);
    }
    ui.data_mut(|d| d.insert_temp(reorder_id, reordering));
    match hit {
        Some(grid::Hit::Header(c)) if response.clicked() => events.column_clicked = Some(c),
        Some(grid::Hit::Number(r)) if response.clicked() => events.row_clicked = Some(r),
        Some(grid::Hit::Cell(r, c)) if response.double_clicked() => {
            events.double_clicked = Some((r, c))
        }
        Some(grid::Hit::Cell(r, c)) if response.clicked() => events.clicked = Some((r, c)),
        _ => {}
    }
    if response.secondary_clicked() {
        events.secondary = hit;
    }
    // the fill handle: a small square on the corner of the selected cells, which is dragged
    // over the cells to fill; what the drag would fill is framed meanwhile
    if let Some(handle) = fill.filter(|_| editing.is_none()) {
        let cells_clip = Rect::from_min_max(cells, view.max).intersect(clip);
        let painter = painter.with_clip_rect(cells_clip);
        let stroke = Stroke::new(2.0, visuals.selection.stroke.color);
        let (rows, columns) = &handle.block;
        if let Some((new_rows, new_columns)) = &handle.preview {
            let rows = rows.start.min(new_rows.start)..rows.end.max(new_rows.end);
            let columns = columns.start.min(new_columns.start)..columns.end.max(new_columns.end);
            let frame = Rect::from_min_max(
                pos2(x(columns.start), y(rows.start)),
                pos2(x(columns.end), y(rows.end)),
            );
            painter.rect_stroke(frame, 0.0, stroke, StrokeKind::Inside);
        }
        // a fill that scrolled its own corner out of view goes on: the handle then covers the
        // cells, since a drag ends when its widget is not there
        let filling_id = ui.make_persistent_id((id, "filling"));
        let filling = ui.data(|d| d.get_temp::<bool>(filling_id).unwrap_or(false));
        let corner_in_view =
            visible_rows.contains(&(rows.end - 1)) && visible_columns.contains(&(columns.end - 1));
        if corner_in_view || filling {
            let corner = pos2(x(columns.end), y(rows.end));
            let square = Rect::from_center_size(corner, vec2(8.0, 8.0));
            let area = if corner_in_view {
                painter.rect_filled(square, 1.0, visuals.selection.stroke.color);
                square.expand(2.0).intersect(cells_clip)
            } else {
                cells_clip
            };
            let grip = ui.interact(area, ui.make_persistent_id((id, "fill")), Sense::drag());
            ui.data_mut(|d| d.insert_temp(filling_id, grip.dragged()));
            if grip.hovered() || grip.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            dragging = (dragging.0 || grip.dragged(), dragging.1 || grip.dragged());
            if grip.dragged() || grip.drag_stopped() {
                let over = grip.interact_pointer_pos().map(|p| {
                    let cell = grid::Hit::Cell(0, 0);
                    grid::drag_point(cell, p, view, number_width, header_height).unwrap_or(p)
                });
                let over = over.and_then(at);
                let over = match over {
                    Some(grid::Hit::Cell(r, c)) => Some((r, c)),
                    _ => None,
                };
                events.fill = Some((over, grip.drag_stopped()));
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(drag_id, dragging));
    events.response = Some(response);
    events
}

/// A scroll bar along `track` for cells `content` points long in a view `view` long: drag the
/// thumb to move, or click beside it to move a page.
fn scroll_bar(
    ui: &mut Ui,
    id: egui::Id,
    track: Rect,
    vertical: bool,
    scroll: &mut f64,
    content: f64,
    view: f64,
) {
    let along = |v: egui::Vec2| if vertical { v.y } else { v.x };
    let length = along(track.size());
    let thumb = (f64::from(length) * view / content)
        .clamp(20.0_f64.min(f64::from(length)), f64::from(length)) as f32;
    let (room, range) = (f64::from(length - thumb), (content - view).max(0.0));
    let start = if range > 0.0 {
        (*scroll / range * room) as f32
    } else {
        0.0
    };
    let thumb_rect = if vertical {
        Rect::from_min_size(track.min + vec2(0.0, start), vec2(track.width(), thumb))
    } else {
        Rect::from_min_size(track.min + vec2(start, 0.0), vec2(thumb, track.height()))
    };
    let response = ui.interact(track, id, Sense::click_and_drag());
    if response.dragged() && room > 0.0 {
        *scroll += f64::from(along(response.drag_delta())) / room * range;
    } else if response.clicked()
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let at = along(pointer.to_vec2());
        if at < along(thumb_rect.min.to_vec2()) {
            *scroll -= view;
        } else if at > along(thumb_rect.max.to_vec2()) {
            *scroll += view;
        }
    }
    *scroll = scroll.clamp(0.0, range);
    let visuals = ui.visuals();
    let painter = ui.painter();
    painter.rect_filled(track, 0.0, visuals.extreme_bg_color);
    let fill = ui.style().interact(&response).bg_fill;
    painter.rect_filled(thumb_rect.shrink(2.0), 3.0, fill);
}

/// The dataset's variables, filtered by name or label, and with `sets` its multiple response
/// sets; a click picks or unpicks one. The list is at most `height` high.
fn variable_picker(
    ui: &mut Ui,
    data: &Dataset,
    sets: bool,
    filter: &mut String,
    picked: &mut Vec<String>,
    height: f32,
) {
    ui.strong(t("core-variables"));
    ui.add(TextEdit::singleline(filter).hint_text(t("core-filter-hint")));
    let needle = filter.to_lowercase();
    let matches: Vec<usize> = (0..data.variable_count())
        .filter(|&i| {
            let v = data.variable_at(i);
            needle.is_empty()
                || v.name().to_lowercase().contains(&needle)
                || v.label()
                    .is_some_and(|l| l.to_lowercase().contains(&needle))
        })
        .collect();
    let row_height = ui.text_style_height(&TextStyle::Body) + 4.0;
    ScrollArea::vertical()
        .id_salt("picker")
        .max_height(height)
        .auto_shrink([false, true])
        .show_rows(ui, row_height, matches.len(), |ui, range| {
            for &i in &matches[range] {
                let v = data.variable_at(i);
                let name = v.name().to_string();
                let on = picked.contains(&name);
                let mut text = RichText::new(&name);
                if v.is_string() {
                    text = text.italics();
                }
                let response = ui.selectable_label(on, text);
                let response = match v.label() {
                    Some(label) => response.on_hover_text(label),
                    None => response,
                };
                if response.clicked() {
                    if on {
                        picked.retain(|p| p != &name);
                    } else {
                        picked.push(name);
                    }
                }
            }
        });
    let sets: Vec<_> = data
        .multiple_response_sets()
        .iter()
        .filter(|_| sets)
        .filter(|set| {
            needle.is_empty()
                || set.name.to_lowercase().contains(&needle)
                || set.label.to_lowercase().contains(&needle)
        })
        .collect();
    if !sets.is_empty() {
        ui.add_space(4.0);
        ui.strong(t("core-mr-sets"));
        for set in sets {
            let on = picked.contains(&set.name);
            let response = ui
                .selectable_label(
                    on,
                    t_args("core-set-name", &[("name", set.name.as_str().into())]),
                )
                .on_hover_text(t_args(
                    "core-set-hover",
                    &[
                        ("kind", set.kind.to_string().into()),
                        ("label", set.label.as_str().into()),
                    ],
                ));
            if response.clicked() {
                if on {
                    picked.retain(|p| p != &set.name);
                } else {
                    picked.push(set.name.clone());
                }
            }
        }
    }
}

/// A list of variables in a dialog, with Add (the picked variables) and a remove button each.
pub(crate) fn target_list(
    ui: &mut Ui,
    title: &str,
    list: &mut Vec<String>,
    picked: &mut Vec<String>,
) {
    ui.push_id(title, |ui| {
        ui.horizontal(|ui| {
            ui.strong(title);
            if ui
                .add_enabled(!picked.is_empty(), egui::Button::new(t("core-add")).small())
                .clicked()
            {
                for name in picked.drain(..) {
                    if !list.contains(&name) {
                        list.push(name);
                    }
                }
            }
        });
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_min_width(260.0);
            if list.is_empty() {
                ui.weak(t("core-empty"));
            }
            let mut remove = None;
            ui.horizontal_wrapped(|ui| {
                for (i, name) in list.iter().enumerate() {
                    if ui
                        .button(format!("{name}  \u{d7}"))
                        .on_hover_text(t("data-remove"))
                        .clicked()
                    {
                        remove = Some(i);
                    }
                }
            });
            if let Some(i) = remove {
                list.remove(i);
            }
        });
    });
}

/// A slot for one variable, filled with the first picked variable.
pub(crate) fn target_one(ui: &mut Ui, title: &str, slot: &mut String, picked: &mut Vec<String>) {
    ui.push_id(title, |ui| {
        ui.horizontal(|ui| {
            ui.strong(title);
            if ui
                .add_enabled(!picked.is_empty(), egui::Button::new(t("core-set")).small())
                .clicked()
            {
                *slot = picked.remove(0);
            }
            if slot.is_empty() {
                ui.weak(t("core-empty"));
            } else if ui
                .button(format!("{slot}  \u{d7}"))
                .on_hover_text(t("data-remove"))
                .clicked()
            {
                slot.clear();
            }
        });
    });
}

/// A text field with a label in front, on one line.
pub(crate) fn field(ui: &mut Ui, label: &str, text: &mut String, width: f32) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(TextEdit::singleline(text).desired_width(width));
    });
}

/// The Means dialog: dependents, layers of control variables, cell statistics and the
/// analysis of variance; Case Summaries shows the same.
pub(crate) fn means_body(ui: &mut Ui, d: &mut Means, picked: &mut Vec<String>) {
    target_list(ui, t("core-dependent-variables"), &mut d.dependents, picked);
    ui.horizontal(|ui| {
        let count = d.layers.len();
        ui.label(t_args(
            "core-layer-of",
            &[("layer", (d.layer + 1).into()), ("count", count.into())],
        ));
        if ui
            .add_enabled(d.layer > 0, egui::Button::new(t("syntax-previous")).small())
            .clicked()
        {
            d.layer -= 1;
        }
        let can_add = !d.layers[d.layer].is_empty();
        if ui
            .add_enabled(
                d.layer + 1 < count || can_add,
                egui::Button::new(t("syntax-next")).small(),
            )
            .clicked()
        {
            d.layer += 1;
            if d.layer == count {
                d.layers.push(Vec::new());
            }
        }
    });
    target_list(
        ui,
        t("core-group-by-controls"),
        &mut d.layers[d.layer],
        picked,
    );
    ui.add_space(6.0);
    ui.strong(t("core-statistics"));
    checkboxes(ui, &MEANS_CELLS, &mut d.cells);
    let controls: Vec<String> = d.layers.iter().flatten().cloned().collect();
    ui.horizontal(|ui| {
        ui.checkbox(&mut d.npct_within, t("core-percent-of-cases"));
        ui.checkbox(&mut d.spct_within, t("core-percent-of-sum-within"));
        ComboBox::new("within", "")
            .selected_text(if d.within.is_empty() {
                t("core-a-control-variable")
            } else {
                &d.within
            })
            .show_ui(ui, |ui| {
                for name in &controls {
                    ui.selectable_value(&mut d.within, name.clone(), name);
                }
            });
    });
    ui.checkbox(&mut d.anova, t("core-anova-eta"));
    ui.checkbox(&mut d.linearity, t("core-linearity"));
}

/// An option label of `choice` and `checkboxes` as shown: a catalog key (`stats-mean`) in the
/// window's language, any other text as it is, without a catalog lookup.
fn option_text(label: &str) -> String {
    let key = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    match label.contains('-') && label.chars().all(key) {
        true => t_args(label, &[]),
        false => label.to_string(),
    }
}

/// A list to choose one of `options` by its label, with a label in front, on one line.
pub(crate) fn choice(ui: &mut Ui, label: &str, options: &[(&str, &str)], index: &mut usize) {
    ui.horizontal(|ui| {
        ui.label(label);
        ComboBox::new(label, "")
            .selected_text(option_text(options[*index].1))
            .show_index(ui, index, options.len(), |i| option_text(options[i].1));
    });
}

pub(crate) fn checkboxes(ui: &mut Ui, options: &[(&str, &str)], flags: &mut [bool]) {
    egui::Grid::new(ui.next_auto_id())
        .num_columns(2)
        .show(ui, |ui| {
            for (i, ((_, label), flag)) in options.iter().zip(flags.iter_mut()).enumerate() {
                ui.checkbox(flag, option_text(label));
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
}

fn dialog_body(
    ui: &mut Ui,
    data: &Dataset,
    dialog: &mut Dialog,
    picked: &mut Vec<String>,
    folder: &mut Option<PathBuf>,
) {
    match dialog {
        Dialog::Frequencies(d) => {
            target_list(ui, t("core-variables"), &mut d.variables, picked);
            ui.add_space(6.0);
            ui.checkbox(&mut d.tables, t("core-show-frequency-tables"));
            ui.add_enabled_ui(d.tables, |ui| {
                choice(
                    ui,
                    t("core-order-rows-by"),
                    &FREQUENCIES_ORDERS,
                    &mut d.order,
                );
                field(ui, t("core-leave-out-tables-over"), &mut d.limit, 50.0);
            });
            ui.add_space(6.0);
            ui.strong(t("core-statistics"));
            checkboxes(ui, &FREQUENCIES_STATISTICS, &mut d.statistics);
            ui.add_space(6.0);
            ui.strong(t("core-percentile-values"));
            ui.checkbox(&mut d.quartiles, t("core-quartiles"));
            field(ui, t("core-cut-points"), &mut d.ntiles, 50.0);
            field(ui, t("core-percentiles-field"), &mut d.percentiles, 180.0);
            d.bootstrap.view(ui, picked);
        }
        Dialog::Descriptives(d) => {
            target_list(ui, t("core-variables"), &mut d.variables, picked);
            ui.add_space(6.0);
            ui.strong(t("core-statistics"));
            checkboxes(ui, &DESCRIPTIVES_STATISTICS, &mut d.statistics);
            choice(
                ui,
                t("core-display-order"),
                &DESCRIPTIVES_ORDERS,
                &mut d.order,
            );
            ui.checkbox(&mut d.listwise, t("core-listwise"));
            ui.checkbox(&mut d.save_z_scores, t("core-save-z-scores"));
            d.bootstrap.view(ui, picked);
        }
        Dialog::Explore(d) => {
            target_list(ui, t("core-dependent-variables"), &mut d.dependents, picked);
            target_list(ui, t("core-factors-each"), &mut d.factors, picked);
            target_one(ui, t("core-label-cases-by"), &mut d.id, picked);
            ui.add_space(6.0);
            ui.strong(t("core-statistics"));
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.descriptives, t("core-descriptives-interval"));
                ui.add_enabled(
                    d.descriptives,
                    TextEdit::singleline(&mut d.confidence).desired_width(50.0),
                );
                ui.label("%");
            });
            ui.checkbox(&mut d.mestimators, t("core-m-estimators"));
            ui.checkbox(&mut d.outliers, t("core-extreme-values"));
            ui.checkbox(&mut d.percentiles, t("core-explore-percentiles"));
            ui.checkbox(&mut d.normality, t("core-normality-tests"));
            ui.add_space(6.0);
            ui.strong(t("data-field-missing"));
            for missing in ExploreMissing::ALL {
                ui.radio_value(&mut d.missing, missing, missing.label());
            }
            d.bootstrap.view(ui, picked);
        }
        Dialog::Crosstabs(d) => {
            target_list(ui, t("core-rows"), &mut d.rows, picked);
            target_list(ui, t("core-columns"), &mut d.columns, picked);
            target_list(ui, t("core-layers"), &mut d.layers, picked);
            ui.add_space(6.0);
            ui.strong(t("core-cells"));
            checkboxes(ui, &CROSSTABS_CELLS, &mut d.cells);
            ui.add_space(6.0);
            ui.strong(t("core-statistics"));
            checkboxes(ui, &CROSSTABS_STATISTICS, &mut d.statistics);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(d.statistics[CROSSTABS_CMH], |ui| {
                    ui.label(t("core-cmh-odds"));
                    ui.add(TextEdit::singleline(&mut d.cmh_odds).desired_width(50.0));
                });
            });
            ui.add_space(6.0);
            ui.strong(t("core-significance"));
            ui.radio_value(
                &mut d.method,
                CrosstabsMethod::Asymptotic,
                t("core-asymptotic-only"),
            );
            ui.horizontal(|ui| {
                ui.radio_value(
                    &mut d.method,
                    CrosstabsMethod::MonteCarlo,
                    t("core-monte-carlo"),
                );
                ui.add_enabled_ui(d.method == CrosstabsMethod::MonteCarlo, |ui| {
                    ui.label(t("core-confidence-level-pct"));
                    ui.add(TextEdit::singleline(&mut d.mc_level).desired_width(40.0));
                    ui.label(t("core-samples"));
                    ui.add(TextEdit::singleline(&mut d.mc_samples).desired_width(60.0));
                });
            });
            ui.horizontal(|ui| {
                ui.radio_value(&mut d.method, CrosstabsMethod::Exact, t("core-exact"));
                ui.add_enabled_ui(d.method == CrosstabsMethod::Exact, |ui| {
                    ui.label(t("core-at-most"));
                    ui.add(TextEdit::singleline(&mut d.exact_minutes).desired_width(40.0));
                    ui.label(t("core-minutes-per-table"));
                });
            });
            d.bootstrap.view(ui, picked);
        }
        Dialog::CustomTables(d, draft) => {
            target_list(ui, t("core-ctables-rows"), &mut d.rows, picked);
            target_list(ui, t("core-ctables-columns"), &mut d.columns, picked);
            target_list(ui, t("core-ctables-layers"), &mut d.layers, picked);
            target_list(ui, t("core-ctables-means"), &mut d.scale_rows, picked);
            ui.add_space(6.0);
            ui.strong(t("core-summaries"));
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut d.count, t("core-count"));
                ui.checkbox(&mut d.effective_count, t("core-effective-count"));
                ui.checkbox(&mut d.column_percent, t("core-column-pct"));
                ui.checkbox(&mut d.row_percent, t("core-row-pct"));
                ui.checkbox(&mut d.mean, t("core-mean"));
                ui.checkbox(&mut d.totals, t("core-totals"));
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.hide_small_counts, t("core-hide-counts-below"));
                ui.add_enabled(
                    d.hide_small_counts,
                    TextEdit::singleline(&mut d.small_count).desired_width(40.0),
                );
            });
            target_one(
                ui,
                t("core-effective-base-weight"),
                &mut d.effective_weight,
                picked,
            );
            if !(d.rows.is_empty() && d.columns.is_empty() && d.layers.is_empty()) {
                egui::CollapsingHeader::new(t("core-categories-totals"))
                    .show(ui, |ui| categories_panel(ui, data, d, draft));
            }
            ui.strong(t("core-significance-tests"));
            ui.checkbox(&mut d.chi_square, t("core-chi-square-independence"));
            ui.checkbox(&mut d.compare_proportions, t("core-compare-proportions"));
            ui.checkbox(&mut d.compare_means, t("core-compare-means"));
            ui.horizontal(|ui| {
                ui.label(t("core-significance-level"));
                ui.add(TextEdit::singleline(&mut d.alpha).desired_width(60.0));
                ComboBox::new("adjust", "")
                    .selected_text(d.adjust.label())
                    .show_ui(ui, |ui| {
                        for adjust in Adjust::ALL {
                            ui.selectable_value(&mut d.adjust, adjust, adjust.label());
                        }
                    });
            });
            ui.horizontal(|ui| {
                ui.label(t("core-comparison-letters"));
                ComboBox::new("letters", "")
                    .selected_text(d.letters.label())
                    .show_ui(ui, |ui| {
                        for letters in Letters::ALL {
                            ui.selectable_value(&mut d.letters, letters, letters.label());
                        }
                    });
            });
        }
        Dialog::Compute(d, label) => {
            egui::Grid::new("compute").num_columns(2).show(ui, |ui| {
                ui.label(t("core-target-variable"));
                ui.text_edit_singleline(&mut d.target);
                ui.end_row();
                ui.label(t("core-label-optional"));
                ui.text_edit_singleline(label);
                ui.end_row();
                ui.label(t("core-expression"));
                ui.add(TextEdit::singleline(&mut d.expression).desired_width(320.0));
                ui.end_row();
                ui.label(t("core-only-where"));
                ui.add(TextEdit::singleline(&mut d.condition).desired_width(320.0));
                ui.end_row();
            });
            if ui.button(t("core-add-to-expression")).clicked() {
                for name in picked.drain(..) {
                    if !d.expression.is_empty() && !d.expression.ends_with(' ') {
                        d.expression.push(' ');
                    }
                    d.expression.push_str(&name);
                }
            }
        }
        Dialog::Count(d, label, draft) => {
            egui::Grid::new("count").num_columns(2).show(ui, |ui| {
                ui.label(t("core-target-variable"));
                ui.text_edit_singleline(&mut d.target);
                ui.end_row();
                ui.label(t("core-label-optional"));
                ui.text_edit_singleline(label);
                ui.end_row();
            });
            target_list(ui, t("core-variables"), &mut d.variables, picked);
            ui.add_space(6.0);
            ui.strong(t("core-values-to-count"));
            let mut remove = None;
            for (i, value) in d.values.iter().enumerate() {
                ui.horizontal(|ui| {
                    let text = value
                        .syntax(false)
                        .or_else(|_| value.syntax(true))
                        .unwrap_or_else(|e| e);
                    ui.monospace(text);
                    if ui
                        .small_button("\u{d7}")
                        .on_hover_text(t("data-remove"))
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                d.values.remove(i);
            }
            // every old value of Recode but the last, "all other values"
            let choices = OldValue::CHOICES.len() - 1;
            ui.horizontal_wrapped(|ui| {
                ComboBox::new("count value", "")
                    .selected_text(t(OldValue::CHOICES[draft.old]))
                    .show_index(ui, &mut draft.old, choices, |i| t(OldValue::CHOICES[i]));
                if draft.old <= 3 {
                    ui.add(TextEdit::singleline(&mut draft.low).desired_width(70.0));
                }
                if draft.old == 1 {
                    ui.label(t("data-through"));
                    ui.add(TextEdit::singleline(&mut draft.high).desired_width(70.0));
                }
                if ui.button(t("core-add-value")).clicked() {
                    d.values
                        .push(OldValue::from_choice(draft.old, &draft.low, &draft.high));
                    *draft = RuleDraft::default();
                }
            });
        }
        Dialog::Means(d) => {
            means_body(ui, d, picked);
            d.bootstrap.view(ui, picked);
        }
        Dialog::TTest(d) => {
            match d.kind {
                TTestKind::OneSample => {
                    target_list(ui, t("core-test-variables"), &mut d.variables, picked);
                    field(ui, t("core-test-value"), &mut d.test_value, 70.0);
                    t_test_options(ui, d);
                }
                TTestKind::Independent => {
                    target_list(ui, t("core-test-variables"), &mut d.variables, picked);
                    target_one(ui, t("core-grouping-variable"), &mut d.grouping, picked);
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut d.cut_point, false, t("settings-values"));
                        ui.add(
                            TextEdit::singleline(&mut d.group1)
                                .desired_width(60.0)
                                .hint_text("1"),
                        );
                        if !d.cut_point {
                            ui.label(t("data-and"));
                            ui.add(
                                TextEdit::singleline(&mut d.group2)
                                    .desired_width(60.0)
                                    .hint_text("2"),
                            );
                        }
                        ui.radio_value(&mut d.cut_point, true, t("core-cut-point"));
                    });
                    t_test_options(ui, d);
                }
                TTestKind::Paired => {
                    ui.strong(t("core-pairs"));
                    let mut remove = None;
                    for (i, (a, b)) in d.pairs.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(t_args(
                                "core-pair-with",
                                &[("a", a.as_str().into()), ("b", b.as_str().into())],
                            ));
                            if ui
                                .small_button("\u{d7}")
                                .on_hover_text(t("data-remove"))
                                .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove {
                        d.pairs.remove(i);
                    }
                    if ui
                        .add_enabled(picked.len() >= 2, egui::Button::new(t("core-add-pair")))
                        .clicked()
                    {
                        let first = picked.remove(0);
                        d.pairs.push((first, picked.remove(0)));
                    }
                    t_test_options(ui, d);
                }
            }
            d.bootstrap.view(ui, picked);
        }
        Dialog::Oneway(d) => {
            target_list(ui, t("core-dependent-variables"), &mut d.dependents, picked);
            target_one(ui, t("core-factor"), &mut d.factor, picked);
            ui.add_space(6.0);
            egui::CollapsingHeader::new(t("core-contrasts")).show(ui, |ui| {
                choice(
                    ui,
                    t("core-polynomial-trend"),
                    &ONEWAY_POLYNOMIALS,
                    &mut d.polynomial,
                );
            });
            egui::CollapsingHeader::new(t("core-post-hoc")).show(ui, |ui| {
                model_dialogs_view::post_hoc_tests(
                    ui,
                    true,
                    &mut d.post_hoc,
                    &mut d.dunnett,
                    &mut d.dunnett_first,
                    &mut d.dunnett_side,
                );
                field(ui, t("core-significance-level"), &mut d.alpha, 60.0);
            });
            egui::CollapsingHeader::new(t("core-options")).show(ui, |ui| {
                checkboxes(ui, &ONEWAY_STATISTICS, &mut d.statistics);
                field(ui, t("core-confidence-level"), &mut d.confidence, 60.0);
                ui.checkbox(&mut d.listwise, t("core-listwise"));
            });
            d.bootstrap.view(ui, picked);
        }
        Dialog::Correlations(d) => {
            target_list(ui, t("core-variables"), &mut d.variables, picked);
            ui.add_space(6.0);
            ui.strong(t("core-coefficients"));
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.pearson, "Pearson");
                ui.checkbox(&mut d.kendall, t("core-kendall-tau-b"));
                ui.checkbox(&mut d.spearman, "Spearman");
            });
            ui.horizontal(|ui| {
                ui.radio_value(&mut d.one_tailed, false, t("core-two-tailed"));
                ui.radio_value(&mut d.one_tailed, true, t("core-one-tailed"));
            });
            ui.checkbox(&mut d.flag, t("core-flag-significant"));
            ui.add_enabled_ui(d.pearson, |ui| {
                ui.checkbox(&mut d.descriptives, t("core-means-sd-pearson"));
                ui.checkbox(&mut d.cross_products, t("core-cross-products"));
            });
            // Kendall's tau-b has no interval
            ui.add_enabled_ui(d.pearson || d.spearman, |ui| {
                ui.checkbox(&mut d.ci, t("core-confidence-intervals"));
                ui.add_enabled_ui(d.ci, |ui| {
                    field(ui, t("core-confidence-level"), &mut d.ci_level, 50.0);
                    ui.add_enabled_ui(d.pearson, |ui| {
                        ui.checkbox(&mut d.ci_bias, t("core-bias-adjustment"));
                    });
                    ui.add_enabled_ui(d.spearman, |ui| {
                        choice(
                            ui,
                            t("core-standard-error-spearman"),
                            &SPEARMAN_CI,
                            &mut d.spearman_ci,
                        );
                    });
                });
            });
            ui.checkbox(&mut d.listwise, t("core-listwise"));
            d.bootstrap.view(ui, picked);
        }
        Dialog::Mrsets(d) => {
            ui.horizontal(|ui| {
                ui.radio_value(&mut d.delete, false, t("core-define-set"));
                ui.radio_value(&mut d.delete, true, t("core-delete-sets"));
            });
            let sets = data.multiple_response_sets();
            if d.delete {
                ui.strong(t("core-sets-to-delete"));
                if sets.is_empty() {
                    ui.weak(t("core-no-sets"));
                }
                for set in sets {
                    let mut on = d.sets.contains(&set.name);
                    if ui
                        .checkbox(&mut on, format!("{}  {}", set.name, set.label))
                        .changed()
                    {
                        if on {
                            d.sets.push(set.name.clone());
                        } else {
                            d.sets.retain(|s| s != &set.name);
                        }
                    }
                }
                return;
            }
            ui.horizontal(|ui| {
                ui.radio_value(&mut d.dichotomy, true, t("core-dichotomies"));
                ui.radio_value(&mut d.dichotomy, false, t("core-categories"));
            });
            ui.horizontal(|ui| {
                ui.label(t("data-field-name"));
                ui.add(TextEdit::singleline(&mut d.name).desired_width(160.0));
            });
            target_list(ui, t("core-variables"), &mut d.variables, picked);
            if d.dichotomy {
                field(ui, t("core-counted-value"), &mut d.value, 70.0);
                ui.checkbox(&mut d.counted_value_labels, t("core-label-with-counted"));
            }
            let from_variables = d.dichotomy && d.counted_value_labels;
            if from_variables {
                ui.checkbox(&mut d.label_from_variables, t("core-set-label-from-first"));
            }
            if !(from_variables && d.label_from_variables) {
                field(ui, t("data-label"), &mut d.label, 260.0);
            }
            ui.add_space(6.0);
            ui.separator();
            ui.strong(t("core-defined-sets"));
            if sets.is_empty() {
                ui.weak(t("core-no-defined-sets"));
            } else {
                let typed = d.name.trim();
                let typed = typed.strip_prefix('$').unwrap_or(typed);
                let mut edit = None;
                egui::Grid::new("mrsets_defined")
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        for (i, set) in sets.iter().enumerate() {
                            let existing = set.name.strip_prefix('$').unwrap_or(&set.name);
                            let selected =
                                !typed.is_empty() && typed.eq_ignore_ascii_case(existing);
                            if ui.selectable_label(selected, &set.name).clicked() {
                                edit = Some(i);
                            }
                            let kind = if set.kind == "dichotomy" {
                                t_args(
                                    "core-set-dichotomy",
                                    &[("value", set.counted_value.as_deref().unwrap_or("").into())],
                                )
                            } else {
                                t("core-set-category").to_string()
                            };
                            ui.weak(kind);
                            let short_label = grid_menu::short(&set.label, 24);
                            let label_resp = ui.label(&short_label);
                            if short_label != set.label {
                                label_resp.on_hover_text(&set.label);
                            }
                            let full_vars = set.variables.join(", ");
                            let short_vars = Mrsets::short_variables(&set.variables, 30);
                            let vars_resp = ui.weak(&short_vars);
                            if short_vars != full_vars {
                                vars_resp.on_hover_text(full_vars);
                            }
                            if ui
                                .push_id(i, |ui| ui.small_button(t("data-edit")).clicked())
                                .inner
                            {
                                edit = Some(i);
                            }
                            ui.end_row();
                        }
                    });
                if let Some(i) = edit {
                    *d = Mrsets::edit(&sets[i]);
                }
            }
        }
        Dialog::SortCases(d) => {
            ui.horizontal(|ui| {
                ui.strong(t("core-sort-by"));
                if ui
                    .add_enabled(!picked.is_empty(), egui::Button::new(t("core-add")).small())
                    .clicked()
                {
                    for name in picked.drain(..) {
                        if !d.keys.iter().any(|(k, _)| k == &name) {
                            d.keys.push((name, false));
                        }
                    }
                }
            });
            if d.keys.is_empty() {
                ui.weak(t("core-empty"));
            }
            let mut remove = None;
            for (i, (name, descending)) in d.keys.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(name.as_str());
                    let order = if *descending {
                        t("core-descending")
                    } else {
                        t("core-ascending")
                    };
                    if ui.small_button(order).clicked() {
                        *descending = !*descending;
                    }
                    if ui
                        .small_button("\u{d7}")
                        .on_hover_text(t("data-remove"))
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                d.keys.remove(i);
            }
        }
        Dialog::SplitFile(d) => {
            ui.radio_value(&mut d.mode, SplitMode::Off, t("core-split-off"));
            ui.radio_value(&mut d.mode, SplitMode::Layered, t("core-split-layered"));
            ui.radio_value(&mut d.mode, SplitMode::Separate, t("core-split-separate"));
            if d.mode != SplitMode::Off {
                target_list(ui, t("core-groups-based-on"), &mut d.variables, picked);
                ui.checkbox(&mut d.sort, t("core-sort-first"));
            }
            ui.weak(match data.split_file() {
                Some(split) => t_args(
                    "core-now-split-by",
                    &[("variables", split.variables.join(" ").into())],
                ),
                None => t("core-now-not-split").to_string(),
            });
        }
        Dialog::SelectCases(d) => {
            ui.radio_value(&mut d.mode, SelectMode::All, t("core-all-cases"));
            ui.radio_value(
                &mut d.mode,
                SelectMode::Filter,
                t_args(
                    "core-filter-others",
                    &[("variable", FILTER_VARIABLE.into())],
                ),
            );
            ui.radio_value(
                &mut d.mode,
                SelectMode::Delete,
                t("core-delete-other-cases"),
            );
            if d.mode != SelectMode::All {
                ui.add_space(6.0);
                ui.strong(t("core-keep-cases-where"));
                ui.add(
                    TextEdit::multiline(&mut d.condition)
                        .desired_width(360.0)
                        .desired_rows(3),
                );
                if ui.button(t("core-add-to-condition")).clicked() {
                    for name in picked.drain(..) {
                        if !d.condition.is_empty() && !d.condition.ends_with(' ') {
                            d.condition.push(' ');
                        }
                        d.condition.push_str(&name);
                    }
                }
            }
            if d.mode == SelectMode::Delete {
                ui.colored_label(ui.visuals().warn_fg_color, t("core-others-deleted"));
            }
            ui.weak(match data.filter_variable() {
                Some(name) => t_args("core-now-filtered-by", &[("name", name.into())]),
                None => t("core-now-no-filter").to_string(),
            });
        }
        Dialog::WeightCases(d) => {
            ui.radio_value(&mut d.on, false, t("core-do-not-weight"));
            ui.radio_value(&mut d.on, true, t("core-weight-by-variable"));
            if d.on {
                target_one(ui, t("core-weight-variable"), &mut d.variable, picked);
            }
            ui.weak(match data.weight_variable() {
                Some(name) => t_args("core-now-weighted-by", &[("name", name.into())]),
                None => t("core-now-not-weighted").to_string(),
            });
        }
        Dialog::Aggregate(d, function) => {
            target_list(ui, t("core-group-by-breaks"), &mut d.breaks, picked);
            ui.add_space(6.0);
            ui.strong(t("core-aggregated-variables"));
            let mut remove = None;
            for (i, v) in d.variables.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut v.target).desired_width(120.0));
                    ui.monospace(format!(
                        "= {}({})",
                        AGGREGATE_FUNCTIONS[v.function].0, v.source
                    ));
                    if ui
                        .small_button("\u{d7}")
                        .on_hover_text(t("data-remove"))
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                d.variables.remove(i);
            }
            ui.horizontal(|ui| {
                ComboBox::new("function", "")
                    .selected_text(t(AGGREGATE_FUNCTIONS[*function].1))
                    .show_index(ui, function, AGGREGATE_FUNCTIONS.len(), |i| {
                        t(AGGREGATE_FUNCTIONS[i].1)
                    });
                if ui
                    .add_enabled(!picked.is_empty(), egui::Button::new(t("core-add-picked")))
                    .clicked()
                {
                    for name in picked.drain(..) {
                        d.variables.push(Aggregated::new(*function, &name));
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.count, t("core-cases-in-group-as"));
                ui.add_enabled(
                    d.count,
                    TextEdit::singleline(&mut d.count_name).desired_width(100.0),
                );
            });
            ui.add_space(6.0);
            ui.strong(t("core-result"));
            ui.radio_value(
                &mut d.to,
                AggregateTo::AddVariables,
                t("core-aggregate-add"),
            );
            ui.radio_value(&mut d.to, AggregateTo::Replace, t("core-aggregate-replace"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut d.to, AggregateTo::File, t("core-aggregate-file"));
                if d.to == AggregateTo::File {
                    ui.add(TextEdit::singleline(&mut d.path).desired_width(220.0));
                    if ui.button(t("core-browse")).clicked()
                        && let Some(path) = file_dialog(folder)
                            .add_filter(t("filter-data-file"), &["sav"])
                            .save_file()
                    {
                        *folder = path.parent().map(Path::to_path_buf);
                        d.path = path.to_string_lossy().into_owned();
                    }
                }
            });
        }
        Dialog::ImportData(d) => import_body(ui, d),
        Dialog::ExportData(d) => {
            ui.horizontal(|ui| {
                ui.strong(t("core-file"));
                if ui.button(t("core-browse")).clicked()
                    && let Some(path) = file_dialog(folder)
                        .add_filter(t("filter-excel-workbook"), &["xlsx"])
                        .add_filter("CSV", &["csv"])
                        .add_filter(t("core-tab-delimited-text"), &["txt"])
                        .add_filter("Stata", &["dta"])
                        .save_file()
                {
                    *folder = path.parent().map(Path::to_path_buf);
                    d.path = path.to_string_lossy().into_owned();
                }
            });
            ui.add(TextEdit::singleline(&mut d.path).desired_width(360.0));
            ui.add_space(6.0);
            if d.stata() {
                ui.horizontal(|ui| {
                    ui.label(t("core-stata-release"));
                    ui.add(TextEdit::singleline(&mut d.stata_version).desired_width(40.0));
                });
                ui.checkbox(&mut d.stata_se, t("core-stata-se"));
            } else {
                ui.strong(t("core-first-row"));
                ui.horizontal(|ui| {
                    for (i, label) in EXPORT_NAMES.iter().enumerate() {
                        ui.radio_value(&mut d.names, i, t(label));
                    }
                });
                ui.checkbox(&mut d.labels, t("core-labels-instead"));
            }
            ui.checkbox(&mut d.recode_missing, t("core-user-missing-empty"));
            ui.add_space(6.0);
            target_list(ui, t("core-variables-none-all"), &mut d.variables, picked);
        }
        Dialog::MergeFiles(d) => {
            ui.horizontal(|ui| {
                ui.strong(if d.add_variables {
                    t("core-file-variables-to-add")
                } else {
                    t("core-file-cases-to-add")
                });
                if ui.button(t("core-browse")).clicked()
                    && let Some(path) = file_dialog(folder)
                        .add_filter(t("filter-data-file"), &["sav", "zsav"])
                        .pick_file()
                {
                    *folder = path.parent().map(Path::to_path_buf);
                    d.path = path.to_string_lossy().into_owned();
                }
            });
            ui.add(TextEdit::singleline(&mut d.path).desired_width(360.0));
            if d.add_variables {
                ui.checkbox(&mut d.table, t("core-lookup-table"));
                target_list(ui, t("core-key-variables"), &mut d.by, picked);
            }
        }
        Dialog::MultResponse(d) => {
            ui.horizontal(|ui| {
                ui.strong(t("core-groups"));
                if ui
                    .add_enabled(!picked.is_empty(), egui::Button::new(t("core-add")).small())
                    .clicked()
                {
                    d.groups.push(MrGroup {
                        variables: std::mem::take(picked),
                        ..Default::default()
                    });
                }
            });
            if d.groups.is_empty() {
                ui.weak(t("core-empty"));
            }
            let mut remove = None;
            for (i, g) in d.groups.iter_mut().enumerate() {
                ui.push_id(("group", i), |ui| {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(t("data-field-name"));
                            ui.add(TextEdit::singleline(&mut g.name).desired_width(110.0));
                            ui.label(t("data-label"));
                            ui.add(TextEdit::singleline(&mut g.label).desired_width(170.0));
                            if ui
                                .small_button("\u{d7}")
                                .on_hover_text(t("data-remove"))
                                .clicked()
                            {
                                remove = Some(i);
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut g.dichotomy, true, t("core-dichotomies-counted"));
                            ui.add_enabled(
                                g.dichotomy,
                                TextEdit::singleline(&mut g.value).desired_width(40.0),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut g.dichotomy, false, t("core-categories-from"));
                            if !g.dichotomy {
                                ui.add(TextEdit::singleline(&mut g.value).desired_width(40.0));
                                ui.label(t("data-through"));
                                ui.add(TextEdit::singleline(&mut g.max).desired_width(40.0));
                            }
                        });
                        target_list(ui, t("core-variables"), &mut g.variables, picked);
                    });
                });
            }
            if let Some(i) = remove {
                d.groups.remove(i);
            }
            if d.crosstabs {
                ui.add_space(6.0);
                let groups: Vec<String> = d
                    .groups
                    .iter()
                    .map(|g| g.name.trim().to_string())
                    .filter(|n| !n.is_empty())
                    .collect();
                for (title, list) in [
                    (t("core-rows"), &mut d.rows),
                    (t("core-columns"), &mut d.columns),
                    (t("core-layers"), &mut d.layers),
                ] {
                    target_list(ui, title, list, picked);
                    if !groups.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(t("core-add-group"));
                            for name in &groups {
                                if ui.small_button(name).clicked() && !list.contains(name) {
                                    list.push(name.clone());
                                }
                            }
                        });
                    }
                }
                let variables: Vec<String> = d.table_variables().into_iter().cloned().collect();
                if !variables.is_empty() {
                    ui.add_space(6.0);
                    ui.strong(t("core-variable-ranges"));
                }
                for name in variables {
                    if !d.ranges.iter().any(|(n, ..)| *n == name) {
                        // the lowest and highest labelled whole values that are not
                        // user-missing, as a start
                        let (min, max) = crate::dialogs::labelled_range(data, &name);
                        d.ranges.push((name.clone(), min, max));
                    }
                    if let Some((_, min, max)) = d.ranges.iter_mut().find(|(n, ..)| *n == name) {
                        ui.horizontal(|ui| {
                            ui.label(name.as_str());
                            ui.add(TextEdit::singleline(min).desired_width(40.0));
                            ui.label(t("data-through"));
                            ui.add(TextEdit::singleline(max).desired_width(40.0));
                        });
                    }
                }
                ui.add_space(6.0);
                ui.strong(t("core-cells"));
                checkboxes(ui, &MULT_RESPONSE_CELLS, &mut d.cells);
                ui.add_enabled_ui(d.cells.contains(&true), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(t("core-percentages-based-on"));
                        ui.radio_value(&mut d.base_responses, false, t("core-cases-lower"));
                        ui.radio_value(&mut d.base_responses, true, t("core-responses"));
                    });
                });
            }
            ui.add_space(6.0);
            ui.strong(t("data-field-missing"));
            ui.checkbox(
                &mut d.missing_dichotomies,
                t("core-missing-dichotomy-group"),
            );
            ui.checkbox(&mut d.missing_categories, t("core-missing-category-group"));
        }
        Dialog::Tree(d) => {
            target_one(ui, t("core-dependent-variable"), &mut d.dependent, picked);
            choice(
                ui,
                t("core-level"),
                &TREE_LEVELS[..3],
                &mut d.dependent_level,
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.strong(t("core-predictors"));
                if ui
                    .add_enabled(!picked.is_empty(), egui::Button::new(t("core-add")).small())
                    .clicked()
                {
                    for name in picked.drain(..) {
                        if !d.predictors.iter().any(|(p, _)| p == &name) {
                            d.predictors.push((name, 0));
                        }
                    }
                }
            });
            if d.predictors.is_empty() {
                ui.weak(t("core-empty"));
            }
            let mut remove = None;
            egui::Grid::new("predictors").num_columns(3).show(ui, |ui| {
                for (i, (name, level)) in d.predictors.iter_mut().enumerate() {
                    ui.label(name.as_str());
                    ComboBox::from_id_salt(("predictor level", i))
                        .selected_text(t(TREE_LEVELS[*level].1))
                        .show_index(ui, level, TREE_LEVELS.len(), |i| t(TREE_LEVELS[i].1));
                    if ui
                        .small_button("\u{d7}")
                        .on_hover_text(t("data-remove"))
                        .clicked()
                    {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = remove {
                d.predictors.remove(i);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.strong(t("core-method"));
                ui.radio_value(&mut d.exhaustive, false, "CHAID");
                ui.radio_value(&mut d.exhaustive, true, t("core-exhaustive-chaid"));
            });
            ui.add_space(6.0);
            ui.strong(t("core-growth-limits"));
            field(ui, t("core-max-depth"), &mut d.max_depth, 40.0);
            field(ui, t("core-min-parent"), &mut d.min_parent, 50.0);
            field(ui, t("core-min-child"), &mut d.min_child, 50.0);
            ui.add_space(6.0);
            field(ui, t("core-target-categories"), &mut d.targets, 160.0);
            ui.add_space(6.0);
            ui.strong(t("button-save"));
            checkboxes(ui, &TREE_SAVE, &mut d.save);
        }
        Dialog::Regression(d) => {
            stats_dialogs_view::regression(ui, d, picked);
            d.bootstrap.view(ui, picked);
        }
        Dialog::Reliability(d) => stats_dialogs_view::reliability(ui, d, picked),
        Dialog::NparTests(d) => stats_dialogs_view::npar_tests(ui, d, picked),
        Dialog::PartialCorr(d) => {
            stats_dialogs_view::partial_corr(ui, d, picked);
            d.bootstrap.view(ui, picked);
        }
        Dialog::FactorAnalysis(d) => model_dialogs_view::factor(ui, d, picked),
        Dialog::KMeans(d) => model_dialogs_view::k_means(ui, d, picked),
        Dialog::Hierarchical(d) => model_dialogs_view::hierarchical(ui, d, picked),
        Dialog::TwoStep(d) => twostep_dialog_view::two_step(ui, d, picked),
        Dialog::Aim(d) => crate::mining_dialog_view::aim(ui, d, picked),
        Dialog::FeatureSelection(d) => crate::mining_dialog_view::feature_selection(ui, d, picked),
        Dialog::PrepareData(d) => crate::mining_dialog_view::prepare_data(ui, d, picked),
        Dialog::Anomaly(d) => twostep_dialog_view::anomaly(ui, d, picked),
        Dialog::Mlp(d) => neural_dialog_view::mlp(ui, d, picked),
        Dialog::Rbf(d) => neural_dialog_view::rbf(ui, d, picked),
        Dialog::Discriminant(d) => model_dialogs_view::discriminant(ui, d, picked),
        Dialog::Logistic(d) => {
            model_dialogs_view::logistic(ui, d, picked);
            d.bootstrap.view(ui, picked);
        }
        Dialog::Univariate(d) => {
            model_dialogs_view::univariate(ui, d, picked);
            d.bootstrap.view(ui, picked);
        }
        Dialog::RepeatedMeasures(d) => {
            model_dialogs_view::repeated_measures(ui, d, picked);
            d.bootstrap.view(ui, picked);
        }
        Dialog::ChartBuilder(d) => graph_dialogs_view::chart_builder(ui, d, picked),
        Dialog::ProbabilityPlot(d) => graph_dialogs_view::probability_plot(ui, d, picked),
        Dialog::RocCurve(d) => graph_dialogs_view::roc(ui, d, picked),
        Dialog::QuantileRegression(d) => model_more_dialog_view::quantile_regression(ui, d, picked),
        Dialog::VarianceComponents(d) => model_more_dialog_view::variance_components(ui, d, picked),
        Dialog::OptimalBinning(d) => model_more_dialog_view::optimal_binning(ui, d, picked),
        Dialog::RocAnalysis(d) => crate::roc_analysis_dialog_view::roc_analysis(ui, d, picked),
        Dialog::ResponseRate(d) => crate::response_rate_dialog_view::response_rate(ui, d, picked),
        Dialog::ControlCharts(d) => crate::spchart_dialog_view::control_charts(ui, d, picked),
        Dialog::Catreg(d) => crate::catreg_dialog_view::catreg(ui, d, picked),
        Dialog::Advanced(d) => advanced_dialogs_view::body(ui, data, d, picked, folder),
        Dialog::Restructure(d) => {
            ui.radio_value(
                &mut d.kind,
                RestructureKind::VariablesToCases,
                t("core-variables-to-cases"),
            );
            ui.radio_value(
                &mut d.kind,
                RestructureKind::CasesToVariables,
                t("core-cases-to-variables"),
            );
            ui.radio_value(&mut d.kind, RestructureKind::Transpose, t("core-transpose"));
            ui.add_space(6.0);
            match d.kind {
                RestructureKind::VariablesToCases => {
                    let mut remove = None;
                    for (i, make) in d.makes.iter_mut().enumerate() {
                        ui.push_id(("make", i), |ui| {
                            ui.horizontal(|ui| {
                                ui.label(t("core-new-variable"));
                                ui.add(TextEdit::singleline(&mut make.name).desired_width(120.0));
                                if i > 0
                                    && ui
                                        .small_button("\u{d7}")
                                        .on_hover_text(t("data-remove"))
                                        .clicked()
                                {
                                    remove = Some(i);
                                }
                            });
                            target_list(ui, t("core-made-from"), &mut make.from, picked);
                        });
                    }
                    if let Some(i) = remove {
                        d.makes.remove(i);
                    }
                    if ui.button(t("core-another-new-variable")).clicked() {
                        d.makes.push(Default::default());
                    }
                    ui.add_space(6.0);
                    field(ui, t("core-index-variable"), &mut d.index, 120.0);
                    field(ui, t("core-case-number-variable"), &mut d.id, 120.0);
                    target_list(ui, t("core-copied-variables"), &mut d.keep, picked);
                }
                RestructureKind::CasesToVariables => {
                    target_list(ui, t("core-identifier-variables"), &mut d.ids, picked);
                    target_list(ui, t("core-index-variables"), &mut d.indexes, picked);
                    ui.checkbox(&mut d.sort, t("core-sort-first"));
                    ui.horizontal(|ui| {
                        ui.label(t("core-new-in-order-of"));
                        ui.radio_value(&mut d.by_index, false, t("core-variable-lower"));
                        ui.radio_value(&mut d.by_index, true, t("core-index-lower"));
                    });
                }
                RestructureKind::Transpose => {
                    target_list(ui, t("core-variables-empty-all"), &mut d.variables, picked);
                    target_one(ui, t("core-name-new-by"), &mut d.names, picked);
                }
            }
        }
        Dialog::SortVariables(d) => {
            choice(
                ui,
                t("core-sort-variables-by"),
                &SORT_VARIABLES_KEYS,
                &mut d.by,
            );
            ui.horizontal(|ui| {
                ui.radio_value(&mut d.descending, false, t("core-ascending-cap"));
                ui.radio_value(&mut d.descending, true, t("core-descending-cap"));
            });
        }
        Dialog::Rank(d) => {
            target_list(ui, t("core-variables"), &mut d.variables, picked);
            target_list(ui, t("core-rank-within"), &mut d.by, picked);
            ui.horizontal(|ui| {
                ui.label(t("core-rank-one-to"));
                ui.radio_value(&mut d.descending, false, t("core-smallest-value"));
                ui.radio_value(&mut d.descending, true, t("core-largest-value"));
            });
            ui.add_space(6.0);
            ui.strong(t("core-new-variables"));
            egui::Grid::new("rank functions")
                .num_columns(2)
                .show(ui, |ui| {
                    for (i, (_, label)) in RANK_FUNCTIONS.iter().enumerate() {
                        ui.checkbox(&mut d.functions[i], t(label));
                        ui.add_enabled(
                            d.functions[i],
                            TextEdit::singleline(&mut d.into[i]).desired_width(200.0),
                        );
                        ui.end_row();
                    }
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut d.ntiles, t("core-percentile-groups"));
                        ui.add_enabled(
                            d.ntiles,
                            TextEdit::singleline(&mut d.groups).desired_width(32.0),
                        );
                    });
                    ui.add_enabled(
                        d.ntiles,
                        TextEdit::singleline(&mut d.into[7]).desired_width(200.0),
                    );
                    ui.end_row();
                });
            ui.add_space(6.0);
            choice(ui, t("core-ties-get"), &RANK_TIES, &mut d.ties);
            let fraction = d.uses_fraction();
            ui.add_enabled_ui(fraction, |ui| {
                choice(
                    ui,
                    t("core-proportion-formula"),
                    &RANK_FRACTIONS,
                    &mut d.fraction,
                );
            });
            ui.checkbox(&mut d.include_missing, t("core-rank-missing"));
            ui.checkbox(&mut d.print, t("core-table-new-variables"));
        }
        Dialog::Autorecode(d) => {
            target_list(ui, t("core-variables"), &mut d.variables, picked);
            field(ui, t("core-new-names"), &mut d.into, 220.0);
            ui.add_space(6.0);
            ui.checkbox(&mut d.descending, t("core-number-from-largest"));
            ui.checkbox(&mut d.group, t("core-one-scheme"));
            ui.checkbox(&mut d.blank_missing, t("core-blank-missing"));
            ui.checkbox(&mut d.print, t("core-old-new-table"));
        }
        Dialog::Recode(d, draft) => {
            target_list(ui, t("core-variables"), &mut d.variables, picked);
            ui.horizontal(|ui| {
                ui.label(t("core-into-new"));
                ui.text_edit_singleline(&mut d.into);
            });
            ui.add_space(6.0);
            ui.strong(t("core-rules"));
            let mut remove = None;
            for (i, rule) in d.rules.iter().enumerate() {
                ui.horizontal(|ui| {
                    let text = rule
                        .syntax(false)
                        .or_else(|_| rule.syntax(true))
                        .unwrap_or_else(|e| e);
                    ui.monospace(text);
                    if ui
                        .small_button("\u{d7}")
                        .on_hover_text(t("data-remove"))
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                d.rules.remove(i);
            }
            ui.horizontal_wrapped(|ui| {
                ComboBox::new("old", "")
                    .selected_text(t(OldValue::CHOICES[draft.old]))
                    .show_index(ui, &mut draft.old, OldValue::CHOICES.len(), |i| {
                        t(OldValue::CHOICES[i])
                    });
                if draft.old <= 3 {
                    ui.add(TextEdit::singleline(&mut draft.low).desired_width(70.0));
                }
                if draft.old == 1 {
                    ui.label(t("data-through"));
                    ui.add(TextEdit::singleline(&mut draft.high).desired_width(70.0));
                }
                ui.label(t("core-becomes"));
                ComboBox::new("new", "")
                    .selected_text(t(NewValue::CHOICES[draft.new]))
                    .show_index(ui, &mut draft.new, NewValue::CHOICES.len(), |i| {
                        t(NewValue::CHOICES[i])
                    });
                if draft.new == 0 {
                    ui.add(TextEdit::singleline(&mut draft.value).desired_width(70.0));
                }
                if ui.button(t("core-add-rule")).clicked() {
                    d.rules.push(RecodeRule {
                        old: OldValue::from_choice(draft.old, &draft.low, &draft.high),
                        new: NewValue::from_choice(draft.new, &draft.value),
                    });
                    *draft = RuleDraft::default();
                }
            });
        }
    }
}

/// The categories of one variable of Custom Tables: order, totals, subtotals, missing values.
fn categories_panel(ui: &mut Ui, data: &Dataset, d: &mut CustomTables, draft: &mut CategoryDraft) {
    let mut names: Vec<String> = Vec::new();
    for name in d.rows.iter().chain(&d.columns).chain(&d.layers) {
        if !names.contains(name) {
            names.push(name.clone());
        }
    }
    if names.is_empty() {
        return;
    }
    if !names.contains(&draft.variable) {
        *draft = CategoryDraft::default();
        draft.variable = names[0].clone();
        draft.categories = categories(data, &draft.variable);
    }
    ComboBox::new("category_variable", "")
        .selected_text(&draft.variable)
        .show_ui(ui, |ui| {
            for name in &names {
                if ui.selectable_label(&draft.variable == name, name).clicked() {
                    *draft = CategoryDraft::default();
                    draft.variable = name.clone();
                    draft.categories = categories(data, name);
                }
            }
        });
    let Some(i) = d
        .categories
        .iter()
        .position(|c| c.variable == draft.variable)
    else {
        if ui.button(t("core-set-categories")).clicked() {
            d.categories
                .push(Categories::new(&draft.variable, d.totals));
        }
        return;
    };
    let scale = d.scale_rows.clone();
    let c = &mut d.categories[i];
    let listed = !c.subtotals.is_empty();
    ui.add_enabled_ui(!listed, |ui| {
        ui.horizontal(|ui| {
            ui.label(t("core-sort-by"));
            let key_label = |key: &str| match key {
                "" => t("core-value").to_string(),
                "LABEL" => t("data-label").to_string(),
                "COUNT" => t("core-count").to_string(),
                other => t_args(
                    "core-mean-of",
                    &[("variable", other[5..other.len() - 1].into())],
                ),
            };
            ComboBox::new("category_key", "")
                .selected_text(key_label(&c.key))
                .show_ui(ui, |ui| {
                    let keys = ["", "LABEL", "COUNT"].map(String::from).into_iter();
                    for key in keys.chain(scale.iter().map(|s| format!("MEAN({s})"))) {
                        let text = key_label(&key);
                        ui.selectable_value(&mut c.key, key, text);
                    }
                });
            ui.radio_value(&mut c.descending, false, t("core-ascending"));
            ui.radio_value(&mut c.descending, true, t("core-descending"));
        });
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut c.total, t("core-total-labeled"));
        ui.add_enabled(
            c.total,
            TextEdit::singleline(&mut c.total_label)
                .desired_width(120.0)
                .hint_text("Total"),
        );
    });
    ui.horizontal(|ui| {
        ui.label(t("core-totals-subtotals"));
        ui.radio_value(&mut c.before, false, t("core-after"));
        ui.radio_value(&mut c.before, true, t("core-before"));
        ui.label(t("core-their-categories"));
    });
    ui.checkbox(&mut c.missing, t("core-missing-as-categories"));
    if !is_set(&c.variable) {
        ui.strong(t("core-subtotals"));
        let mut remove = None;
        for (s, subtotal) in c.subtotals.iter().enumerate() {
            ui.horizontal(|ui| {
                let label = match subtotal.label.trim() {
                    "" => "Subtotal",
                    label => label,
                };
                ui.label(format!("{label}: {}", subtotal.values.join(", ")));
                if ui
                    .small_button("\u{d7}")
                    .on_hover_text(t("data-remove"))
                    .clicked()
                {
                    remove = Some(s);
                }
            });
        }
        if let Some(s) = remove {
            c.subtotals.remove(s);
        }
        let used: Vec<&String> = c.subtotals.iter().flat_map(|s| &s.values).collect();
        let free: Vec<&(String, String)> = draft
            .categories
            .iter()
            .filter(|(literal, _)| !used.contains(&literal))
            .collect();
        // shortcut: the first 200 categories only; a variable with more is not one to subtotal
        ui.horizontal_wrapped(|ui| {
            for (literal, shown) in free.into_iter().take(200) {
                let mut on = draft.chosen.contains(literal);
                if ui.checkbox(&mut on, shown).changed() {
                    if on {
                        draft.chosen.push(literal.clone());
                    } else {
                        draft.chosen.retain(|l| l != literal);
                    }
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut draft.label)
                    .desired_width(140.0)
                    .hint_text(t("core-subtotal-label")),
            );
            if ui
                .add_enabled(
                    !draft.chosen.is_empty(),
                    egui::Button::new(t("core-add-subtotal")),
                )
                .clicked()
            {
                // the categories in their value order
                let values = draft
                    .categories
                    .iter()
                    .map(|(literal, _)| literal)
                    .filter(|l| draft.chosen.contains(l))
                    .cloned()
                    .collect();
                c.subtotals.push(Subtotal {
                    label: std::mem::take(&mut draft.label),
                    values,
                });
                draft.chosen.clear();
            }
        });
        ui.add_enabled_ui(listed, |ui| {
            ui.checkbox(&mut c.hide_sources, t("core-hide-subtotaled"));
            ui.checkbox(&mut c.other, t("core-show-outside"));
        });
    }
    if ui.button(t("core-back-to-defaults")).clicked() {
        d.categories.remove(i);
    }
}

/// The valid categories of a variable, labelled or in the data, in ascending order, as
/// (syntax literal, shown text).
fn categories(data: &Dataset, name: &str) -> Vec<(String, String)> {
    let Ok(v) = data.variable(name) else {
        return Vec::new();
    };
    let shown =
        |literal: String, value: Value| match v.value_labels().iter().find(|(k, _)| *k == value) {
            Some((_, label)) => (literal.clone(), format!("{literal}  {label}")),
            None => (literal.clone(), literal),
        };
    let labelled = v.value_labels().iter().map(|(k, _)| k.clone());
    match v.values() {
        Values::Numeric(values) => {
            let mut numbers: Vec<f64> = labelled
                .filter_map(|k| match k {
                    Value::Number(n) => Some(n),
                    Value::String(_) => None,
                })
                .chain(values.iter().flatten())
                .filter(|n| !v.is_user_missing(*n))
                .collect();
            numbers.sort_by(f64::total_cmp);
            numbers.dedup();
            numbers
                .into_iter()
                .map(|n| shown(number(n), Value::Number(n)))
                .collect()
        }
        Values::String(values) => {
            let texts: BTreeSet<String> = labelled
                .filter_map(|k| match k {
                    Value::String(s) => Some(s),
                    Value::Number(_) => None,
                })
                .chain(values.iter().map(str::to_string))
                .filter(|s| !s.is_empty() && !v.is_user_missing_str(s))
                .collect();
            texts
                .into_iter()
                .map(|s| shown(quote(&s), Value::String(s)))
                .collect()
        }
    }
}

/// The options the three t tests share.
fn t_test_options(ui: &mut Ui, d: &mut TTest) {
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("core-options")).show(ui, |ui| {
        field(ui, t("core-confidence-interval"), &mut d.confidence, 60.0);
        ui.checkbox(&mut d.listwise, t("core-missing-test"));
        ui.checkbox(&mut d.effect_sizes, t("core-effect-sizes"));
        if d.kind == TTestKind::Paired && d.effect_sizes {
            ComboBox::new("standardizer", t("core-cohens-d-scale"))
                .selected_text(t(STANDARDIZERS[d.standardizer].1))
                .show_index(ui, &mut d.standardizer, STANDARDIZERS.len(), |i| {
                    t(STANDARDIZERS[i].1)
                });
        }
    });
}

#[cfg(test)]
mod dialog_walk;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::testing::{TempDir, open, run_in, v};

    #[test]
    fn dropped_files_open_one_data_file_and_one_syntax_file() {
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        let drop = dropped(paths(&["/d/a.SAV", "/d/job.sps"]));
        assert_eq!(drop.data, Some(PathBuf::from("/d/a.SAV")));
        assert_eq!(drop.syntax, Some(PathBuf::from("/d/job.sps")));
        assert_eq!(drop.note, None);
        let drop = dropped(paths(&["/d/b.zsav", "/d/c.sav", "/d/notes.pdf"]));
        assert_eq!(drop.data, Some(PathBuf::from("/d/b.zsav")));
        assert_eq!(drop.syntax, None);
        assert_eq!(
            drop.note.unwrap(),
            format!(
                "not opened: c.sav, notes.pdf (one data file and one syntax file open at a time; \
                 {})",
                t("window-opens")
            )
        );
        // a workbook or text file counts as the data file; it opens the Open Data dialog
        let drop = dropped(paths(&["/d/table.csv", "/d/wave.XLSX"]));
        assert_eq!(drop.data, Some(PathBuf::from("/d/table.csv")));
        assert_eq!(
            drop.note.unwrap(),
            "not opened: wave.XLSX (one data file and one syntax file open at a time)"
        );
    }

    #[test]
    fn subtotal_categories_are_the_valid_values_in_order() {
        let session = open("survey_basic.sav");
        let data = session.dataset().unwrap();
        let q1 = categories(data, "q1_satisfaction");
        let literals: Vec<&str> = q1.iter().map(|(l, _)| l.as_str()).collect();
        // 98 and 99 are user-missing
        assert_eq!(literals, ["1", "2", "3", "4", "5"]);
        assert_eq!(q1[0].1, "1  Very dissatisfied");
        let plan = categories(data, "plan");
        let literals: Vec<&str> = plan.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(literals, ["'BASIC'", "'ENTERPRISE'", "'PLUS'", "'PREMIUM'"]);
        assert!(categories(data, "nonesuch").is_empty());
    }

    #[test]
    fn warnings_of_a_run_reach_the_log_and_the_status_note() {
        assert_eq!(warning_note(0), None);
        assert_eq!(warning_note(1).unwrap(), "1 warning, see the log");
        assert_eq!(warning_note(3).unwrap(), "3 warnings, see the log");
        // a string variable gets no statistics in DESCRIPTIVES, and a warning says so
        let syntax = Descriptives {
            variables: v(&["age", "plan"]),
            ..Default::default()
        }
        .syntax()
        .unwrap();
        let mut session = open("survey_basic.sav");
        run_in(&mut session, &syntax);
        let warnings = &session.log.last().unwrap().warnings;
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("plan"));
    }

    #[test]
    fn the_edit_menu_names_the_run_it_undoes_or_redoes() {
        assert_eq!(step_label("Undo", None), "Undo");
        assert_eq!(
            step_label("Undo", Some("COMPUTE y = x * 2.\nEXECUTE.")),
            "Undo COMPUTE y = x * 2."
        );
        let long = format!("COMPUTE {} = 1.", "a".repeat(60));
        let label = step_label("Redo", Some(&long));
        assert!(label.starts_with("Redo COMPUTE aaa") && label.ends_with("..."));
        assert_eq!(label.chars().count(), "Redo ".len() + 40 + 3);
    }

    #[test]
    fn unsaved_data_is_listed() {
        let mut session = open("survey_basic.sav");
        let saved = session.dataset().cloned();
        let file = Some(Path::new("/d/survey.sav"));
        let data = |session: &Session| unsaved_data(session.dataset(), saved.as_ref(), file, None);
        assert!(data(&session).is_empty());
        // an analysis changes no data
        run_in(&mut session, "FREQUENCIES q1_satisfaction.");
        assert!(data(&session).is_empty());
        run_in(&mut session, "COMPUTE x = 1.");
        assert_eq!(data(&session), ["Data: survey.sav"]);
        // undo puts back the data as it was saved
        assert!(session.undo());
        assert!(data(&session).is_empty());
        // data never saved, such as an imported workbook
        let never = unsaved_data(session.dataset(), None, None, None);
        assert_eq!(never, ["Data: not saved to a file yet"]);
        let named = unsaved_data(session.dataset(), None, None, Some("DataSet2"));
        assert_eq!(named, ["Data: DataSet2, not saved to a file yet"]);
        // no data at all: nothing to save
        assert!(unsaved_data(None, saved.as_ref(), file, None).is_empty());
    }

    /// The windows a session's datasets and documents give, as `follow_session` makes them.
    fn follow(r: &mut Registry, session: &Session, was: Option<&str>) {
        let now = active_name(session);
        r.sync_data(&shown_datasets(session), was, now.as_deref());
        let documents: Vec<String> = session
            .output_documents()
            .into_iter()
            .map(|d| d.name)
            .collect();
        r.sync_output(&documents, session.designated_output(), None);
    }

    fn opened(session: &mut Session, file: &str) {
        let get = format!(
            "GET FILE={}.",
            quote(&crate::dialogs::testing::fixture(file))
        );
        let syntax = session.open_syntax(&get);
        run_in(session, &syntax);
    }

    #[test]
    fn a_click_in_a_data_window_writes_dataset_activate_once() {
        let mut session = Session::default();
        let mut r = Registry::new();
        opened(&mut session, "survey_basic.sav");
        follow(&mut r, &session, None);
        opened(&mut session, "survey_basic.sav");
        follow(&mut r, &session, Some("DataSet1"));
        let first = r.with_dataset(Some("DataSet1")).unwrap();
        let second = r.with_dataset(Some("DataSet2")).unwrap();
        assert_eq!(r.ids(), [first, second]);
        // each window shows its own dataset, active or not
        assert_eq!(active_name(&session).as_deref(), Some("DataSet2"));
        assert!(window_data(&session, &r, first).is_some());
        // a click in the active dataset's window runs nothing
        assert_eq!(activation("DataSet2", Some("DataSet2"), None), None);
        // the first click in the other one activates it; more clicks while it runs add nothing
        let syntax = activation("DataSet1", Some("DataSet2"), None).unwrap();
        assert_eq!(syntax, "DATASET ACTIVATE DataSet1.");
        assert_eq!(
            activation("DataSet1", Some("DataSet2"), Some("DataSet1")),
            None
        );
        run_in(&mut session, &syntax);
        follow(&mut r, &session, Some("DataSet2"));
        assert_eq!(activation("DataSet1", Some("DataSet1"), None), None);
        let log: Vec<&str> = session.log.iter().map(|e| e.syntax.as_str()).collect();
        let activations = log.iter().filter(|s| s.starts_with("DATASET ACTIVATE"));
        assert_eq!(activations.count(), 1);
        // the windows stay as they were
        assert_eq!(r.ids(), [first, second]);
    }

    #[test]
    fn closing_a_data_window_closes_its_dataset_and_leaves_the_others() {
        let mut session = Session::default();
        let mut r = Registry::new();
        opened(&mut session, "survey_basic.sav");
        follow(&mut r, &session, None);
        opened(&mut session, "survey_basic.sav");
        follow(&mut r, &session, Some("DataSet1"));
        // a dataset that is not active: DATASET CLOSE alone
        let other = close_data(Some("DataSet1"), Some("DataSet2"), true, Some("DataSet2"));
        assert_eq!(other.as_deref(), Some("DATASET CLOSE DataSet1."));
        // the active one: another is activated first, as closing the active dataset only
        // takes its name away
        let syntax = close_data(Some("DataSet2"), Some("DataSet2"), true, Some("DataSet1"));
        let syntax = syntax.unwrap();
        assert_eq!(
            syntax,
            "DATASET ACTIVATE DataSet1.\nDATASET CLOSE DataSet2."
        );
        run_in(&mut session, &syntax);
        assert_eq!(shown_datasets(&session), [Some("DataSet1".to_string())]);
        // no warning about data lost
        assert!(session.log.last().unwrap().warnings.is_empty());
        follow(&mut r, &session, Some("DataSet2"));
        assert_eq!(r.iter().count(), 1);
        // the last dataset: NEW FILE empties the session, and the window stays, empty
        let syntax = close_data(Some("DataSet1"), Some("DataSet1"), true, None).unwrap();
        assert_eq!(syntax, "DATASET CLOSE DataSet1.\nNEW FILE.");
        run_in(&mut session, &syntax);
        assert!(shown_datasets(&session).is_empty());
        follow(&mut r, &session, Some("DataSet1"));
        assert_eq!(r.data(r.root()).unwrap().dataset, None);
        // the active dataset without a name, from a GET typed in syntax
        let get = format!(
            "GET FILE={}.",
            quote(&crate::dialogs::testing::fixture("survey_basic.sav"))
        );
        run_in(&mut session, &get);
        assert_eq!(shown_datasets(&session), [None]);
        assert_eq!(
            close_data(None, None, true, None).as_deref(),
            Some("NEW FILE.")
        );
        let syntax = close_data(None, None, true, Some("DataSet3")).unwrap();
        assert_eq!(syntax, "NEW FILE.\nDATASET ACTIVATE DataSet3.");
        // an empty window closes without syntax
        assert_eq!(close_data(None, None, false, None), None);
    }

    #[test]
    fn tables_go_to_the_window_of_the_designated_document() {
        let mut session = open("survey_basic.sav");
        let mut r = Registry::new();
        let outputs = |r: &Registry| -> Vec<WindowId> {
            let ids = r.iter().map(|w| w.id);
            ids.filter(|&id| r.output(id).is_some()).collect()
        };
        let run = |session: &mut Session, syntax: &str| -> Vec<CommandResult> {
            session.run(syntax, None).unwrap().commands
        };
        let out = run(&mut session, "FREQUENCIES gender.");
        follow(&mut r, &session, None);
        let one = r.with_document("Document1").unwrap();
        assert_eq!(output_window(&r, out[0].document.as_deref()), Some(one));
        // OUTPUT NEW: a new window, which the next tables go to
        let out = run(&mut session, "OUTPUT NEW.\nFREQUENCIES region.");
        follow(&mut r, &session, None);
        let two = r.with_document("Document2").unwrap();
        assert_eq!(outputs(&r), [one, two]);
        assert_eq!(r.designated_output(), Some(two));
        assert_eq!(output_window(&r, out[1].document.as_deref()), Some(two));
        // Window > Designate on the first window runs OUTPUT ACTIVATE
        let out = run(
            &mut session,
            "OUTPUT ACTIVATE Document1.\nFREQUENCIES gender.",
        );
        follow(&mut r, &session, None);
        assert_eq!(r.designated_output(), Some(one));
        assert_eq!(output_window(&r, out[1].document.as_deref()), Some(one));
        // closing a window runs OUTPUT CLOSE, and the window goes
        run(&mut session, "OUTPUT CLOSE Document2.");
        follow(&mut r, &session, None);
        assert_eq!(r.with_document("Document2"), None);
        assert_eq!(outputs(&r), [one]);
        // a document renamed after its tables in the same run: the designated window shows them
        let out = run(&mut session, "FREQUENCIES gender.\nOUTPUT NAME men.");
        assert!(out.iter().any(|c| c.name == "OUTPUT NAME"));
        let documents: Vec<String> = session
            .output_documents()
            .into_iter()
            .map(|d| d.name)
            .collect();
        r.sync_output(&documents, session.designated_output(), Some("Document1"));
        assert_eq!(r.with_document("men"), Some(one));
        assert_eq!(output_window(&r, out[0].document.as_deref()), Some(one));
    }

    /// A paste or a long syntax file is thousands of commands with no output; reading the
    /// text for each of them once made this take minutes. The result is checked at the first,
    /// the eighth and the last command; a slow reading is not timed here, as a wall clock fails
    /// on a loaded machine.
    #[test]
    fn the_output_of_thousands_of_commands_reads_their_text_once() {
        let n = 1_000u32;
        let source: String = (1..=n)
            .map(|k| format!("IF ($CASENUM = {k}) x = {k}.\n"))
            .collect();
        let outputs: Vec<CommandResult> = (1..=n)
            .map(|k| CommandResult {
                name: "IF".into(),
                first_line: k,
                last_line: k,
                tables: Vec::new(),
                charts: Vec::new(),
                warnings: Vec::new(),
                document: None,
                opened: None,
                modified: Vec::new(),
            })
            .collect();
        let groups = output_groups(outputs, &source, true);
        let commands = &groups[0].2;
        assert_eq!(commands.len(), n as usize);
        assert_eq!(commands[0].syntax, "IF ($CASENUM = 1) x = 1.");
        assert_eq!(commands[999].syntax, "IF ($CASENUM = 1000) x = 1000.");
        assert_eq!(commands[7].heading, "IF, line 8");
    }

    #[test]
    fn the_output_window_and_its_document_always_hold_the_same_items() {
        let dir = TempDir::new("scout");
        let mut session = open("survey_basic.sav");
        let mut r = Registry::new();
        // a run shown in the windows, as `show` does
        let show = |session: &mut Session, r: &mut Registry, syntax: &str| {
            let out = session.run(syntax, None).unwrap().commands;
            follow(r, session, None);
            follow_modified(r, &out);
            for (document, label, commands) in output_groups(out, syntax, false) {
                let id = output_window(r, document.as_deref()).unwrap();
                let view = &mut r.output_mut(id).unwrap().view;
                view.add_run(label.as_deref().unwrap_or("window"), commands);
            }
        };
        let titles = |session: &Session, r: &Registry, name: &str| {
            let window = r.output(r.with_document(name).unwrap()).unwrap();
            let shown = output::tables(&window.view.runs).map(|t| t.table.title.clone());
            let items = session.output_items(name).unwrap();
            let held = statscraft_engine::output_file::leaves(items).into_iter();
            let held: Vec<String> = held.map(|(_, item)| item.shown().0.title).collect();
            assert_eq!(shown.collect::<Vec<_>>(), held);
            held
        };
        show(
            &mut session,
            &mut r,
            "FREQUENCIES gender /BARCHART.\nDESCRIPTIVES age.\nCROSSTABS gender BY region.",
        );
        let all = titles(&session, &r, "Document1");
        assert!(all.len() >= 4, "{all:?}");
        assert_eq!(
            unsaved_output(&session, "Document1").as_deref(),
            Some("Output: Document1, not saved to a file yet")
        );
        // the second table and the last go from the window and the document
        let id = r.with_document("Document1").unwrap();
        let window = r.output_mut(id).unwrap();
        let ids: Vec<u64> = output::tables(&window.view.runs).map(|t| t.id).collect();
        window.view.selected = [ids[1], ids[ids.len() - 1]].into();
        delete_selected(&mut session, window).unwrap();
        let left = titles(&session, &r, "Document1");
        assert_eq!(left.len(), all.len() - 2);
        assert_eq!(left[0], all[0]);
        // saved: nothing to ask about when the window closes
        let file = dir.join("a.scout");
        let save = format!("OUTPUT SAVE OUTFILE={}.", quote(&file.to_string_lossy()));
        session.run(&save, None).unwrap();
        assert_eq!(unsaved_output(&session, "Document1"), None);
        // opened into a window of its own, as a run named after the file; new tables follow
        let open = format!(
            "OUTPUT OPEN FILE={} NAME=again.\nFREQUENCIES region.",
            quote(&file.to_string_lossy())
        );
        show(&mut session, &mut r, &open);
        let again = titles(&session, &r, "again");
        assert_eq!(again[..left.len()], left[..]);
        assert_eq!(again.len(), left.len() + 1);
        let window = r.output(r.with_document("again").unwrap()).unwrap();
        let labels: Vec<&str> = window
            .view
            .runs
            .iter()
            .map(|run| run.label.as_str())
            .collect();
        assert!(labels[0].ends_with("a.scout"), "{labels:?}");
        assert!(labels[1].ends_with("window"), "{labels:?}");
        assert_eq!(window.view.runs[0].items[0].heading, "FREQUENCIES");
        // OUTPUT MODIFY changes the window as it changes the document
        show(
            &mut session,
            &mut r,
            "OUTPUT MODIFY NAME=Document1 /SELECT TABLES /IF COMMANDS=[LAST] \
             /DELETEOBJECT DELETE=YES\n/SELECT TABLES /TABLE TABLETITLE='T)INDEX'\n\
             /SELECT HEADINGS /IF COMMANDS=['frequencies'] /OBJECTPROPERTIES OUTLINELABEL='First'.",
        );
        let changed = titles(&session, &r, "Document1");
        assert!(changed.len() < left.len(), "{changed:?}");
        assert_eq!(changed[0], "T1");
        let window = r.output(r.with_document("Document1").unwrap()).unwrap();
        assert_eq!(window.view.runs[0].items[0].heading, "First");
        // Clear output deletes everything from both
        let window = r.output_mut(r.with_document("again").unwrap()).unwrap();
        window.view.selected = output::tables(&window.view.runs).map(|t| t.id).collect();
        delete_selected(&mut session, window).unwrap();
        assert!(titles(&session, &r, "again").is_empty());
        // a window out of step with its document deletes nothing from either: the document
        // loses its first table, so the window's last position is past the document's end
        session.delete_output("Document1", &[0]).unwrap();
        // the document alone now, since `titles` insists that the window agrees with it
        let held = |session: &Session| -> Vec<String> {
            let items = session.output_items("Document1").unwrap();
            statscraft_engine::output_file::leaves(items)
                .into_iter()
                .map(|(_, item)| item.shown().0.title)
                .collect()
        };
        let in_document = held(&session);
        let window = r.output_mut(r.with_document("Document1").unwrap()).unwrap();
        window.view.selected = output::tables(&window.view.runs).map(|t| t.id).collect();
        let in_window = output::tables(&window.view.runs).count();
        assert_eq!(in_window, in_document.len() + 1);
        assert!(delete_selected(&mut session, window).is_err());
        let window = r.output(r.with_document("Document1").unwrap()).unwrap();
        assert_eq!(output::tables(&window.view.runs).count(), in_window);
        assert_eq!(held(&session), in_document);
    }

    #[test]
    fn each_named_dataset_keeps_its_own_file() {
        let mut kept = std::collections::HashMap::new();
        let file = |name: &str| (Some(PathBuf::from(name)), None::<Dataset>);
        let name = |n: &str| Some(n.to_string());
        // DATASET NAME on the unnamed data keeps its file
        let now = switch_data(&mut kept, file("a.sav"), None, name("DataSet1"));
        assert_eq!(now.0.as_deref(), Some(Path::new("a.sav")));
        // a second file opened: the first keeps its file under its name
        let now = switch_data(&mut kept, now, name("DataSet1"), name("DataSet2"));
        assert_eq!(now.0, None);
        // back to the first: its file, never the second's
        let now = switch_data(&mut kept, file("b.sav"), name("DataSet2"), name("DataSet1"));
        assert_eq!(now.0.as_deref(), Some(Path::new("a.sav")));
        let now = switch_data(&mut kept, now, name("DataSet1"), name("DataSet2"));
        assert_eq!(now.0.as_deref(), Some(Path::new("b.sav")));
    }

    #[test]
    fn a_run_ending_with_get_or_save_leaves_the_data_saved() {
        let commands = |names: &[&str]| -> Vec<CommandResult> {
            let command = |name: &&str| CommandResult {
                name: name.to_string(),
                first_line: 1,
                last_line: 1,
                tables: Vec::new(),
                charts: Vec::new(),
                warnings: Vec::new(),
                document: None,
                opened: None,
                modified: Vec::new(),
            };
            names.iter().map(command).collect()
        };
        assert!(ends_on_file(&commands(&["GET"])));
        assert!(ends_on_file(&commands(&["GET DATA"])));
        assert!(ends_on_file(&commands(&["COMPUTE", "SAVE"])));
        assert!(!ends_on_file(&commands(&["GET", "COMPUTE"])));
        assert!(!ends_on_file(&commands(&["SAVE TRANSLATE"])));
        assert!(!ends_on_file(&[]));
        assert!(ends_on_file(&commands(&["GET", "DATASET NAME"])));
        assert!(!ends_on_file(&commands(&["DATASET NAME"])));
    }

    #[test]
    fn data_view_cells_follow_the_alignment_of_their_variable() {
        let mut session = open("survey_basic.sav");
        let aligns = |session: &Session| -> Vec<Align> {
            let data = session.dataset().unwrap();
            ["n", "s"]
                .map(|name| cell_align(&data.variable(name).unwrap()))
                .to_vec()
        };
        // new variables have no setting: numbers right, strings left
        run_in(&mut session, "NUMERIC n.\nSTRING s (A8).");
        assert_eq!(aligns(&session), [Align::Max, Align::Min]);
        run_in(&mut session, "VARIABLE ALIGNMENT n (LEFT) s (CENTER).");
        assert_eq!(aligns(&session), [Align::Min, Align::Center]);
        run_in(&mut session, "VARIABLE ALIGNMENT s (RIGHT).");
        assert_eq!(aligns(&session), [Align::Min, Align::Max]);
    }

    #[test]
    fn the_cases_a_filter_leaves_out_are_struck() {
        let mut session = open("survey_basic.sav");
        let struck = |session: &Session| -> Vec<bool> {
            let out = filtered_out(session.dataset().unwrap());
            (0..6).map(out).collect()
        };
        assert_eq!(struck(&session), [false; 6]);
        // 1, missing, 3 (user-missing), 0, 1, 2
        run_in(
            &mut session,
            "COMPUTE f = MOD($CASENUM, 4).\nIF ($CASENUM = 2) f = $SYSMIS.\n\
             MISSING VALUES f (3).\nFILTER BY f.",
        );
        assert_eq!(struck(&session), [false, true, true, true, false, false]);
        // the cases stay, only marked
        assert_eq!(session.dataset().unwrap().case_count(), 200);
        run_in(&mut session, "FILTER OFF.");
        assert_eq!(struck(&session), [false; 6]);
    }

    #[test]
    fn the_status_bar_names_the_split_filter_and_weight_with_their_dialogs() {
        let mut session = open("survey_basic.sav");
        let states = |session: &Session| -> Vec<(String, &'static str)> {
            data_states(session.dataset().unwrap())
                .into_iter()
                .map(|(text, dialog)| (text, dialog.title()))
                .collect()
        };
        assert!(states(&session).is_empty());
        run_in(
            &mut session,
            "SORT CASES BY region gender.\nSPLIT FILE SEPARATE BY region gender.\n\
             COMPUTE filter_$ = (age >= 40).\nFILTER BY filter_$.\nWEIGHT BY weight.",
        );
        let states = states(&session);
        assert_eq!(
            states,
            [
                (
                    "Split by region gender (separate)".to_string(),
                    "Split File"
                ),
                ("Filter: filter_$".to_string(), "Select Cases"),
                ("Weight: weight".to_string(), "Weight Cases"),
            ]
        );
        run_in(&mut session, "SPLIT FILE BY region.");
        let (text, dialog) = data_states(session.dataset().unwrap()).remove(0);
        assert_eq!(text, "Split by region (layered)");
        let Dialog::SplitFile(d) = dialog else {
            panic!("not the Split File dialog")
        };
        assert_eq!((d.mode, d.variables), (SplitMode::Layered, v(&["region"])));
    }

    /// File > Export and the export of the command line and agents write through `write_export`;
    /// here each format, the selection and the hidden items on output a run made.
    #[test]
    fn an_export_writes_each_format_with_the_chosen_items() {
        let dir = TempDir::new("export");
        let mut session = open("survey_basic.sav");
        let syntax = "FREQUENCIES gender.\nDESCRIPTIVES age.";
        let out = session.run(syntax, None).unwrap().commands;
        let mut view = output_view::OutputView::default();
        for (_, label, commands) in output_groups(out, syntax, false) {
            view.add_run(label.as_deref().unwrap_or("window"), commands);
        }
        let ids: Vec<u64> = output::tables(&view.runs).map(|t| t.id).collect();
        assert!(ids.len() >= 2, "{ids:?}");
        let export = |name: &str, choice: Choice, view: &output_view::OutputView| {
            let path = dir.join(name);
            let said = write_export(view, &path, choice).unwrap();
            assert_eq!(said, format!("output exported to {}", path.display()));
            std::fs::read(path).unwrap()
        };
        let html = |choice| Choice {
            format: Format::Html,
            ..choice
        };
        let page =
            |choice, view: &_| String::from_utf8(export("t.html", html(choice), view)).unwrap();
        let all = page(Choice::default(), &view);
        assert_eq!(all.matches("<table>").count(), ids.len());
        // command headings do not show by default: only with the hidden items
        assert!(!all.contains("<h2>DESCRIPTIVES</h2>"), "{all}");
        let hidden = Choice {
            hidden: true,
            ..Choice::default()
        };
        assert!(page(hidden, &view).contains("<h2>DESCRIPTIVES</h2>"));
        view.selected = [ids[0]].into();
        let selected = Choice {
            selected: true,
            ..Choice::default()
        };
        assert_eq!(page(selected, &view).matches("<table>").count(), 1);
        let pdf = Choice {
            format: Format::Pdf,
            ..Choice::default()
        };
        let pdf = export("t.pdf", pdf, &view);
        assert!(pdf.starts_with(b"%PDF-1.") && pdf.ends_with(b"%%EOF"));
        // Excel: all tables on one sheet by default
        assert!(Choice::default().one_sheet);
        let per_table = Choice {
            one_sheet: false,
            ..Choice::default()
        };
        let sheets = export("t.xlsx", per_table, &view);
        let one = export("one.xlsx", Choice::default(), &view);
        assert!(sheets.starts_with(b"PK") && one.starts_with(b"PK"));
        assert_ne!(sheets, one);
        // a file that cannot be written says so with its name
        let bad = dir.join("missing").join("t.html");
        let error = write_export(&view, &bad, html(Choice::default())).unwrap_err();
        assert!(error.starts_with("t.html: "), "{error}");
    }

    /// A ReadOutput from the command line or an agent: the designated output window or the one
    /// named, with what hides and selects each item and the kinds the window shows.
    #[test]
    fn read_output_gives_the_output_window_as_the_person_sees_it() {
        let mut r = Registry::new();
        let error = read_output(&r, None).unwrap_err();
        assert_eq!(error[0].message, "the window has no output window");
        let mut session = open("survey_basic.sav");
        let syntax = "FREQUENCIES gender /BARCHART.\nDESCRIPTIVES age.";
        let out = session.run(syntax, None).unwrap().commands;
        follow(&mut r, &session, None);
        let id = r.designated_output().unwrap();
        let output = r.output_mut(id).unwrap();
        let document = output.document.clone();
        let view = &mut output.view;
        for (_, label, commands) in output_groups(out, syntax, false) {
            view.add_run(label.as_deref().unwrap_or("window"), commands);
        }
        let ids: Vec<u64> = output::tables(&view.runs).map(|t| t.id).collect();
        let charts = output::tables(&view.runs).filter(|t| t.chart.is_some());
        let chart = charts.map(|t| t.id).next().unwrap();
        let first = &mut view.runs[0].items[0];
        let heading = first.id;
        first.tables[0].table.hidden = true;
        view.hidden.insert((heading, output::Part::Heading));
        // the frequency table, its chart and the DESCRIPTIVES table
        assert_eq!(ids.len(), 3);
        assert_eq!(chart, ids[1]);
        view.selected = [chart, ids[2]].into();
        view.show.kinds = [true, true, true, false, false];

        let read = |name| read_output(&r, name).unwrap();
        let contents = read(None);
        assert_eq!(contents.document, document);
        let shows = contents.shows;
        let kinds = (shows.headings, shows.titles, shows.tables, shows.notes);
        assert_eq!((kinds, shows.charts), ((true, true, true, false), false));
        let headings: Vec<&str> = contents
            .commands
            .iter()
            .map(|c| c.heading.as_str())
            .collect();
        assert_eq!(headings, ["FREQUENCIES", "DESCRIPTIVES"]);
        let hidden: Vec<bool> = contents.commands.iter().map(|c| c.hidden).collect();
        assert_eq!(hidden, [true, false]);
        let items: Vec<&live::OutputItem> =
            contents.commands.iter().flat_map(|c| &c.items).collect();
        assert_eq!(items.iter().map(|i| i.id).collect::<Vec<_>>(), ids);
        let flags = |i: &&live::OutputItem| (i.id, i.hidden, i.selected);
        let flagged: Vec<_> = items
            .iter()
            .filter(|i| i.hidden || i.selected)
            .map(flags)
            .collect();
        assert_eq!(
            flagged,
            [
                (ids[0], true, false),
                (chart, false, true),
                (ids[2], false, true)
            ]
        );
        // a chart comes as a run gives it, a table as a table
        for item in &items {
            assert_eq!(item.chart.is_some(), item.id == chart);
            assert_eq!(item.table.is_some(), item.id != chart);
        }
        // the document by its name in any case, and an unknown one refused with the open ones
        assert_eq!(read(Some(&document.to_lowercase())).commands.len(), 2);
        let error = read_output(&r, Some("Elsewhere")).unwrap_err();
        assert_eq!(
            error[0].message,
            format!("no output document Elsewhere; open: {document}")
        );
    }
}
