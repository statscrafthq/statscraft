//! Drawing of the Multilayer Perceptron and Radial Basis Function dialogs.

use crate::app::{checkboxes, choice, field, target_list, target_one};
use crate::neural_dialog::{
    COVARIATE_RESCALE, Common, DEPENDENT_RESCALE, HIDDEN, LEVELS, Mlp, OPTIMIZATION, OUTPUT, PLOT,
    PRINT, RBF_HIDDEN, Rbf, TRAINING,
};
use crate::i18n::t;
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, Ui};

/// The parts the two dialogs share; `middle` draws what belongs to the network, between the
/// partition and the output.
fn body(ui: &mut Ui, d: &mut Common, picked: &mut Vec<String>, middle: impl FnOnce(&mut Ui)) {
    target_list(ui, t("more-nn-dependents"), &mut d.dependents, picked);
    choice(ui, t("more-nn-dependents-are"), &LEVELS, &mut d.level);
    target_list(ui, t("more-factors"), &mut d.factors, picked);
    target_list(ui, t("more-covariates"), &mut d.covariates, picked);
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-nn-rescaling")).show(ui, |ui| {
        choice(
            ui,
            t("more-covariates"),
            &COVARIATE_RESCALE,
            &mut d.rescale_covariates,
        );
        choice(
            ui,
            t("more-nn-scale-dependents"),
            &DEPENDENT_RESCALE,
            &mut d.rescale_dependents,
        );
    });
    egui::CollapsingHeader::new(t("more-nb-partition")).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(&mut d.by_variable, false, t("more-nn-random-training"));
            small_field(ui, !d.by_variable, &mut d.training);
            ui.label(t("more-nn-testing"));
            small_field(ui, !d.by_variable, &mut d.testing);
            ui.label(t("more-nn-holdout"));
            small_field(ui, !d.by_variable, &mut d.holdout);
        });
        ui.radio_value(
            &mut d.by_variable,
            true,
            t("more-nn-by-variable"),
        );
        if d.by_variable {
            target_one(ui, t("more-nb-partition-variable"), &mut d.partition_variable, picked);
        }
    });
    middle(ui);
    egui::CollapsingHeader::new(t("more-output")).show(ui, |ui| {
        ui.strong(t("more-nn-tables"));
        checkboxes(ui, &PRINT, &mut d.print);
        ui.strong(t("more-nn-charts"));
        checkboxes(ui, &PLOT, &mut d.plot);
        ui.checkbox(&mut d.include_missing, t("more-nb-keep-missing"));
    });
    egui::CollapsingHeader::new(t("more-save")).show(ui, |ui| {
        ui.checkbox(&mut d.save_predicted, t("more-nn-predicted"));
        ui.add_enabled_ui(d.save_predicted, |ui| {
            field(
                ui,
                t("more-nn-names"),
                &mut d.predicted_names,
                160.0,
            );
        })
        .response
        .on_hover_text(t("more-nn-names-hint"));
        ui.checkbox(
            &mut d.save_probabilities,
            t("more-nn-pseudoprob"),
        );
        ui.add_enabled_ui(d.save_probabilities, |ui| {
            field(
                ui,
                t("more-nn-roots"),
                &mut d.probability_roots,
                160.0,
            );
        })
        .response
        .on_hover_text(t("more-nn-names-hint"));
    });
}

pub fn mlp(ui: &mut Ui, d: &mut Mlp, picked: &mut Vec<String>) {
    let Mlp {
        common,
        automatic,
        min_units,
        max_units,
        layers,
        auto_units,
        units,
        hidden,
        output,
        training,
        batch_size,
        optimization,
        max_epochs,
        max_minutes,
        error_steps,
    } = d;
    body(ui, common, picked, |ui| {
        egui::CollapsingHeader::new(t("more-nn-architecture")).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(automatic, true, t("more-nn-units-from"));
                small_field(ui, *automatic, min_units);
                ui.label(t("more-two-to"));
                small_field(ui, *automatic, max_units);
            });
            ui.radio_value(automatic, false, t("more-nn-set-layers"));
            ui.add_enabled_ui(!*automatic, |ui| {
                ui.horizontal(|ui| {
                    ui.label(t("more-nn-hidden-layers"));
                    ui.radio_value(layers, 1, "1");
                    ui.radio_value(layers, 2, "2");
                });
                ui.checkbox(auto_units, t("more-nn-auto-units"));
                ui.add_enabled_ui(!*auto_units, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(t("more-nn-units-layer-1"));
                        small_field(ui, true, &mut units[0]);
                        ui.label(t("more-nn-layer-2"));
                        small_field(ui, *layers == 2, &mut units[1]);
                    });
                });
                choice(ui, t("more-nn-hidden-units"), &HIDDEN, hidden);
                choice(ui, t("more-nn-output-units"), &OUTPUT, output);
            });
        });
        egui::CollapsingHeader::new(t("more-nn-training")).show(ui, |ui| {
            choice(ui, t("more-nn-training"), &TRAINING, training);
            ui.horizontal(|ui| {
                ui.label(t("more-nn-batch-size"));
                small_field(ui, *training == 2, batch_size);
            })
            .response
            .on_hover_text(t("more-nn-batch-hint"));
            choice(ui, t("more-nn-optimization"), &OPTIMIZATION, optimization);
            ui.horizontal(|ui| {
                ui.label(t("more-nn-stop-after"));
                small_field(ui, true, error_steps);
                ui.label(t("more-nn-steps"));
            });
            ui.horizontal(|ui| {
                ui.label(t("more-nn-stop-after"));
                small_field(ui, true, max_minutes);
                ui.label(t("more-nn-minutes"));
            });
            ui.horizontal(|ui| {
                ui.label(t("more-nn-stop-after"));
                small_field(ui, true, max_epochs);
                ui.label(t("more-nn-passes"));
            });
        });
    });
}

pub fn rbf(ui: &mut Ui, d: &mut Rbf, picked: &mut Vec<String>) {
    let Rbf {
        common,
        automatic,
        min_units,
        max_units,
        units,
        hidden,
        overlap,
    } = d;
    body(ui, common, picked, |ui| {
        egui::CollapsingHeader::new(t("more-nn-architecture")).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(automatic, true, t("more-nn-search-units"));
                small_field(ui, *automatic, min_units);
                ui.label(t("more-two-to"));
                small_field(ui, *automatic, max_units);
            })
            .response
            .on_hover_text(t("more-nn-search-hint"));
            ui.horizontal(|ui| {
                ui.radio_value(automatic, false, t("more-nn-fixed-units"));
                small_field(ui, !*automatic, units);
            });
            choice(ui, t("more-nn-hidden-units"), &RBF_HIDDEN, hidden);
            field(ui, t("more-nn-overlap"), overlap, 50.0);
        });
    });
}
