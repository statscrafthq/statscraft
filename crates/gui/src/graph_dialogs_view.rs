//! Drawing of the Graphs menu's dialogs: Chart Builder, P-P and Q-Q Plots and ROC Curve.

use crate::app::{choice, field, target_list, target_one};
use crate::graph_dialogs::{
    COUNT_FUNCTIONS, ChartBuilder, ChartKind, ERROR_BARS, GRAPH_FUNCTIONS, PPLOT_DISTRIBUTIONS,
    PPLOT_FRACTIONS, PPLOT_PLOTS, PPLOT_TIES, ProbabilityPlot, RocCurve,
};
use crate::i18n::t;
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, ComboBox, Ui};

pub fn chart_builder(ui: &mut Ui, d: &mut ChartBuilder, picked: &mut Vec<String>) {
    ui.horizontal(|ui| {
        ui.label(t("more-graph-chart-type"));
        ComboBox::new("chart_kind", "")
            .selected_text(d.kind.label())
            .show_ui(ui, |ui| {
                for kind in ChartKind::ALL {
                    ui.selectable_value(&mut d.kind, kind, kind.label());
                }
            });
    });
    ui.add_space(6.0);
    let kind = d.kind;
    if kind.summarizes() {
        let functions = kind.functions();
        if !functions.contains(&d.function) {
            d.function = functions[0];
        }
        ui.horizontal(|ui| {
            ui.label(t("more-graph-show"));
            ComboBox::new("graph_function", "")
                .selected_text(t(GRAPH_FUNCTIONS[d.function].1))
                .show_ui(ui, |ui| {
                    for i in functions {
                        ui.selectable_value(&mut d.function, i, t(GRAPH_FUNCTIONS[i].1));
                    }
                });
        });
        match GRAPH_FUNCTIONS[d.function] {
            ("PTILE", ..) => field(ui, t("more-graph-fn-ptile"), &mut d.low, 50.0),
            (_, _, 1) => field(ui, t("more-graph-value"), &mut d.low, 50.0),
            (_, _, 2) => {
                ui.horizontal(|ui| {
                    ui.label(t("more-graph-from"));
                    small_field(ui, true, &mut d.low);
                    ui.label(t("more-graph-to"));
                    small_field(ui, true, &mut d.high);
                });
            }
            _ => {}
        }
        if d.function >= COUNT_FUNCTIONS {
            target_list(ui, t("more-variables"), &mut d.variables, picked);
        }
        let title = match kind {
            ChartKind::Pie => t("more-graph-slices-by"),
            _ => t("more-graph-category-axis"),
        };
        target_one(ui, title, &mut d.category, picked);
    }
    match kind {
        ChartKind::Histogram => {
            target_one(ui, t("more-graph-variable"), &mut d.x, picked);
            ui.checkbox(&mut d.normal, t("more-graph-normal-curve"));
        }
        ChartKind::SimpleScatter | ChartKind::GroupedScatter => {
            target_one(ui, t("more-graph-x-axis"), &mut d.x, picked);
            target_one(ui, t("more-graph-y-axis"), &mut d.y, picked);
        }
        ChartKind::OverlayScatter => {
            target_list(ui, t("more-graph-x-variables"), &mut d.variables, picked);
            target_list(ui, t("more-graph-y-variables"), &mut d.y_variables, picked);
            ui.checkbox(
                &mut d.pair,
                t("more-graph-pair"),
            );
        }
        ChartKind::MatrixScatter => target_list(ui, t("more-variables"), &mut d.variables, picked),
        ChartKind::ErrorBar => {
            target_list(ui, t("more-variables"), &mut d.variables, picked);
            target_one(ui, t("more-graph-category-axis"), &mut d.category, picked);
        }
        _ => {}
    }
    if let Some(title) = kind.group() {
        target_one(ui, title, &mut d.group, picked);
    }
    if kind.scatter() {
        target_one(ui, t("more-graph-label-points"), &mut d.label, picked);
    }
    match kind {
        ChartKind::ErrorBar => {
            ui.add_space(6.0);
            ui.strong(t("more-graph-bars-show"));
            for (i, (_, label)) in ERROR_BARS.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.radio_value(&mut d.error_bar, i, t(*label));
                    let text = match i {
                        0 => &mut d.level,
                        1 => &mut d.multiplier,
                        _ => &mut d.deviations,
                    };
                    small_field(ui, d.error_bar == i, text);
                });
            }
        }
        ChartKind::Pareto => {
            ui.checkbox(&mut d.cumulative, t("more-graph-cumulative-line"));
        }
        _ => {}
    }
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-graph-titles")).show(ui, |ui| {
        field(ui, t("more-graph-title"), &mut d.title, 300.0);
        field(ui, t("more-graph-subtitle"), &mut d.subtitle, 300.0);
        field(ui, t("more-graph-footnote"), &mut d.footnote, 300.0);
    });
    egui::CollapsingHeader::new(t("more-graph-panels")).show(ui, |ui| {
        ui.weak(t("more-graph-panels-hint"));
        target_list(ui, t("more-graph-columns-by"), &mut d.panel_columns, picked);
        target_list(ui, t("more-graph-rows-by"), &mut d.panel_rows, picked);
    });
    egui::CollapsingHeader::new(t("more-missing-values")).show(ui, |ui| {
        ui.radio_value(
            &mut d.by_variable,
            false,
            t("more-graph-listwise"),
        );
        ui.radio_value(
            &mut d.by_variable,
            true,
            t("more-graph-variablewise"),
        );
        ui.checkbox(&mut d.report, t("more-graph-missing-categories"));
        ui.checkbox(&mut d.include, t("more-user-missing-valid"));
    });
}

pub fn probability_plot(ui: &mut Ui, d: &mut ProbabilityPlot, picked: &mut Vec<String>) {
    target_list(ui, t("more-variables"), &mut d.variables, picked);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(t("more-graph-test-distribution"));
        ComboBox::new("pplot_distribution", "")
            .selected_text(t(PPLOT_DISTRIBUTIONS[d.distribution].1))
            .show_index(ui, &mut d.distribution, PPLOT_DISTRIBUTIONS.len(), |i| {
                t(PPLOT_DISTRIBUTIONS[i].1)
            });
    });
    let must_give = d.must_give();
    ui.add_enabled_ui(!must_give, |ui| {
        ui.checkbox(&mut d.estimate, t("more-graph-estimate"));
    });
    let given = must_give || !d.estimate;
    let labels = PPLOT_DISTRIBUTIONS[d.distribution].2;
    ui.horizontal(|ui| {
        for (label, text) in labels.iter().zip(d.parameters.iter_mut()) {
            if !label.is_empty() {
                ui.label(t(*label));
                small_field(ui, given, text);
            }
        }
    });
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-graph-ranks-plots")).show(ui, |ui| {
        choice(ui, t("more-graph-proportion-formula"), &PPLOT_FRACTIONS, &mut d.fraction);
        choice(ui, t("more-graph-ties"), &PPLOT_TIES, &mut d.ties);
        choice(ui, t("more-graph-show-plots"), &PPLOT_PLOTS, &mut d.plot);
    });
    egui::CollapsingHeader::new(t("more-graph-transform")).show(ui, |ui| {
        ui.checkbox(&mut d.ln, t("more-tsm-natural-log"));
        ui.checkbox(&mut d.standardize, t("more-graph-standardize"));
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.diff, t("more-graph-difference"));
            small_field(ui, d.diff, &mut d.diff_degree);
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.sdiff, t("more-graph-seasonal-difference"));
            small_field(ui, d.sdiff, &mut d.sdiff_degree);
            ui.label(t("more-graph-period"));
            small_field(ui, d.sdiff, &mut d.period);
        });
    });
}

pub fn roc(ui: &mut Ui, d: &mut RocCurve, picked: &mut Vec<String>) {
    target_list(ui, t("more-graph-test-variables"), &mut d.tests, picked);
    target_one(ui, t("more-graph-state-variable"), &mut d.state, picked);
    field(ui, t("more-graph-positive-value"), &mut d.value, 80.0);
    ui.add_space(6.0);
    ui.strong(t("more-graph-display"));
    ui.checkbox(&mut d.curve, t("more-graph-roc-curve"));
    ui.add_enabled_ui(d.curve, |ui| {
        ui.checkbox(&mut d.reference, t("more-graph-reference-line"));
    });
    ui.checkbox(
        &mut d.se,
        t("more-graph-area-se"),
    );
    ui.add_enabled_ui(d.se, |ui| {
        ui.checkbox(&mut d.model_quality, t("more-graph-model-quality"));
    });
    ui.checkbox(
        &mut d.coordinates,
        t("more-graph-coordinates"),
    );
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-options")).show(ui, |ui| {
        ui.label(t("more-graph-positive-is"));
        ui.radio_value(&mut d.small_positive, false, t("more-graph-larger"));
        ui.radio_value(&mut d.small_positive, true, t("more-graph-smaller"));
        ui.checkbox(
            &mut d.exclude_cutoff,
            t("more-graph-cutoff-negative"),
        );
        // both only shape the standard error part, so they wait for it
        ui.add_enabled_ui(d.se, |ui| {
            field(ui, t("more-graph-confidence-level"), &mut d.level, 50.0);
            ui.label(t("more-graph-area-se-method"));
            ui.radio_value(&mut d.negexpo, false, t("more-graph-nonparametric"));
            ui.radio_value(&mut d.negexpo, true, t("more-graph-binegative"));
        });
        ui.checkbox(&mut d.include, t("more-user-missing-valid"));
    });
}
