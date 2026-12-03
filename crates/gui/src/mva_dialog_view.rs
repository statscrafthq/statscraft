//! Drawing of the Missing Value Analysis dialog.

use crate::app::{choice, field, target_list, target_one};
use crate::i18n::t;
use crate::model_dialogs_view::name_checkboxes;
use crate::mva_dialog::{
    EM_DISTRIBUTIONS, Estimation, MVA_ADDTYPES, MVA_OUTPUT, MissingValueAnalysis,
};
use crate::proximities_dialog_view::output_picker;
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, Ui};
use std::path::PathBuf;

pub fn mva(
    ui: &mut Ui,
    d: &mut MissingValueAnalysis,
    picked: &mut Vec<String>,
    folder: &mut Option<PathBuf>,
) {
    target_list(
        ui,
        t("models-mva-quantitative"),
        &mut d.quantitative,
        picked,
    );
    target_list(ui, t("models-mva-categorical"), &mut d.categorical, picked);
    ui.weak(t("models-mva-strings-categorical"));
    field(ui, t("models-mva-most-categories"), &mut d.maxcat, 50.0);
    target_one(ui, t("models-mva-label-cases-by"), &mut d.id, picked);
    ui.add_space(6.0);
    ui.checkbox(&mut d.univariate, t("models-mva-univariate"));
    ui.horizontal(|ui| {
        ui.label(t("models-mva-estimate-by"));
        ui.checkbox(&mut d.listwise, t("models-mva-listwise"));
        ui.checkbox(&mut d.pairwise, t("models-mva-pairwise"));
        ui.checkbox(&mut d.em.on, "EM");
        ui.checkbox(&mut d.regression.on, t("models-mva-regression"));
    });
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("models-mva-patterns")).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.tpattern, t("models-mva-tabulated-patterns"));
            small_field(ui, d.tpattern, &mut d.tpattern_percent);
            ui.label(t("models-mva-percent-of-cases"));
            ui.add_enabled(
                d.tpattern,
                egui::Checkbox::new(&mut d.tpattern_nosort, t("models-mva-keep-order")),
            );
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.mpattern, t("models-mva-cases-with-missing"));
            ui.add_enabled(
                d.mpattern,
                egui::Checkbox::new(&mut d.mpattern_nosort, t("models-mva-keep-order")),
            );
        });
        ui.checkbox(&mut d.dpattern, t("models-mva-every-case"));
        ui.add_enabled_ui(d.dpattern, |ui| {
            target_list(ui, t("models-mva-sort-cases-by"), &mut d.sort, picked);
            if !d.sort.is_empty() {
                ui.label(t("models-descending"));
                name_checkboxes(ui, &d.sort, &mut d.descending);
            }
        });
        target_list(ui, t("models-mva-describe-with"), &mut d.describe, picked);
        ui.weak(t("models-mva-describe-note"));
    });
    egui::CollapsingHeader::new(t("models-mva-descriptives")).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.ttest, t("models-mva-t-tests"));
            small_field(ui, d.ttest, &mut d.ttest_percent);
            ui.label(t("models-mva-percent-of-cases"));
            ui.add_enabled(
                d.ttest,
                egui::Checkbox::new(&mut d.prob, t("models-mva-probabilities")),
            );
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.crosstab, t("models-mva-crosstabs"));
            small_field(ui, d.crosstab, &mut d.crosstab_percent);
            ui.label(t("models-mva-percent-of-cases"));
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.mismatch, t("models-mva-mismatches"));
            small_field(ui, d.mismatch, &mut d.mismatch_percent);
            ui.label(t("models-mva-percent-of-cases"));
            ui.add_enabled(
                d.mismatch,
                egui::Checkbox::new(&mut d.mismatch_nosort, t("models-mva-keep-order")),
            );
        });
    });
    let quantitative = d.quantitative.clone();
    egui::CollapsingHeader::new("EM").show(ui, |ui| {
        ui.push_id("em", |ui| {
            ui.add_enabled_ui(d.em.on, |ui| {
                let em = &mut d.em;
                choice(
                    ui,
                    t("models-mva-distribution"),
                    &EM_DISTRIBUTIONS,
                    &mut em.distribution,
                );
                match em.distribution {
                    1 => field(ui, t("models-mva-degrees-of-freedom"), &mut em.df, 50.0),
                    2 => {
                        field(ui, t("models-mva-ratio"), &mut em.lambda, 50.0);
                        field(ui, t("models-mva-proportion"), &mut em.proportion, 50.0);
                    }
                    _ => {}
                }
                field(ui, t("models-maximum-iterations"), &mut em.iterations, 50.0);
                field(ui, t("models-mva-convergence"), &mut em.convergence, 80.0);
                estimation(ui, em, &quantitative, folder);
            })
            .response
            .on_disabled_hover_text(t("models-mva-turn-on-em"));
        });
    });
    egui::CollapsingHeader::new(t("models-mva-regression")).show(ui, |ui| {
        ui.push_id("regression", |ui| {
            ui.add_enabled_ui(d.regression.on, |ui| {
                let r = &mut d.regression;
                ui.horizontal(|ui| {
                    choice(
                        ui,
                        t("models-mva-add-to-estimate"),
                        &MVA_ADDTYPES,
                        &mut r.addtype,
                    );
                    if r.addtype == 3 {
                        ui.label(t("models-mva-df"));
                        small_field(ui, true, &mut r.df);
                    }
                });
                ui.weak(t("models-mva-automatic-note"));
                field(
                    ui,
                    t("models-mva-most-predictors"),
                    &mut r.npredictors,
                    50.0,
                );
                field(ui, t("models-mva-f-to-enter"), &mut r.flimit, 50.0);
                estimation(ui, r, &quantitative, folder);
            })
            .response
            .on_disabled_hover_text(t("models-mva-turn-on-regression"));
        });
    });
}

/// What EM and Regression share: the variables, the tolerance and the saved data.
fn estimation(
    ui: &mut Ui,
    e: &mut Estimation,
    quantitative: &[String],
    folder: &mut Option<PathBuf>,
) {
    field(ui, t("models-mva-tolerance"), &mut e.tolerance, 80.0);
    ui.label(t("models-mva-estimate-which"));
    name_checkboxes(ui, quantitative, &mut e.predicted);
    ui.label(t("models-mva-from-which"));
    ui.push_id("predictors", |ui| {
        name_checkboxes(ui, quantitative, &mut e.predictors);
    });
    ui.label(t("models-mva-save-filled"));
    output_picker(
        ui,
        &MVA_OUTPUT.map(t),
        &mut e.output,
        &mut e.file,
        &mut e.dataset,
        folder,
    );
}
