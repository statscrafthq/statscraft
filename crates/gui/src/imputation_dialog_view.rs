//! Drawing of the Multiple Imputation dialogs.

use crate::app::{choice, field, target_list, target_one};
use crate::i18n::t;
use crate::imputation_dialog::{
    HISTORY_OUTPUT, IMPUTE_METHODS, IMPUTE_ROLES, IMPUTED_OUTPUT, Imputation, Limits,
};
use crate::model_dialogs_view::name_checkboxes;
use crate::proximities_dialog_view::output_picker;
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, ComboBox, TextEdit, Ui};
use std::path::PathBuf;

pub fn imputation(
    ui: &mut Ui,
    d: &mut Imputation,
    picked: &mut Vec<String>,
    folder: &mut Option<PathBuf>,
) {
    target_list(
        ui,
        t("models-imp-variables-in-model"),
        &mut d.variables,
        picked,
    );
    ui.weak(t("models-imp-variables-note"));
    target_one(ui, t("models-imp-analysis-weight"), &mut d.weight, picked);
    if d.patterns_only {
        ui.add_space(6.0);
        summaries(ui, d);
        return;
    }
    field(
        ui,
        t("models-imp-number-of-imputations"),
        &mut d.nimputations,
        50.0,
    );
    ui.label(t("models-imp-save-imputed-to"));
    ui.push_id("imputed", |ui| {
        output_picker(
            ui,
            &IMPUTED_OUTPUT.map(t),
            &mut d.output,
            &mut d.file,
            &mut d.dataset,
            folder,
        );
    });
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("models-method")).show(ui, |ui| {
        choice(ui, t("models-method"), &IMPUTE_METHODS, &mut d.method);
        ui.weak(t("models-imp-automatic-note"));
        ui.add_enabled_ui(d.custom(), |ui| {
            ui.add_enabled_ui(d.method == 1, |ui| {
                field(ui, t("models-imp-iterations"), &mut d.maxiter, 50.0);
            });
            ui.horizontal(|ui| {
                ui.label(t("models-imp-scale-variables-by"));
                ui.radio_value(&mut d.pmm, false, t("models-imp-linear-regression"));
                ui.radio_value(&mut d.pmm, true, t("models-imp-pmm"));
                small_field(ui, d.pmm, &mut d.pmm_k);
            });
            ui.checkbox(&mut d.twoway, t("models-imp-two-way"));
            field(
                ui,
                t("models-imp-singularity-tolerance"),
                &mut d.singular,
                80.0,
            );
        })
        .response
        .on_disabled_hover_text(t("models-imp-automatic-own-settings"));
        field(
            ui,
            t("models-imp-leave-out-missing"),
            &mut d.maxpctmissing,
            50.0,
        );
        field(
            ui,
            t("models-imp-most-parameters"),
            &mut d.maxmodelparam,
            50.0,
        );
    });
    egui::CollapsingHeader::new(t("models-imp-constraints")).show(ui, |ui| {
        constraints(ui, d);
    });
    egui::CollapsingHeader::new(t("models-output")).show(ui, |ui| {
        summaries(ui, d);
        ui.add_space(4.0);
        ui.checkbox(&mut d.models, t("models-imp-imputation-models"));
        ui.checkbox(&mut d.descriptives, t("models-imp-descriptives"));
        ui.add_enabled_ui(d.descriptives, |ui| {
            ui.label(t("models-imp-describe"));
            name_checkboxes(ui, &d.variables, &mut d.described);
        });
        ui.add_space(4.0);
        ui.add_enabled_ui(d.has_history(), |ui| {
            ui.label(t("models-imp-save-history-to"));
            ui.push_id("history", |ui| {
                output_picker(
                    ui,
                    &HISTORY_OUTPUT.map(t),
                    &mut d.history,
                    &mut d.history_file,
                    &mut d.history_dataset,
                    folder,
                );
            });
        })
        .response
        .on_disabled_hover_text(t("models-imp-monotone-no-iterations"));
    });
}

/// The summaries of the missing values.
fn summaries(ui: &mut Ui, d: &mut Imputation) {
    ui.checkbox(&mut d.overall, t("models-imp-overall-summary"));
    ui.horizontal(|ui| {
        ui.checkbox(
            &mut d.variable_summary,
            t("models-imp-variables-missing-in"),
        );
        small_field(ui, d.variable_summary, &mut d.minpct);
        ui.label(t("models-imp-percent-at-most"));
        small_field(ui, d.variable_summary, &mut d.maxvars);
        ui.label(t("models-imp-variables-word"));
    });
    ui.checkbox(&mut d.patterns, t("models-imp-patterns"));
}

/// A row per variable of the model: its role, limits and rounding.
fn constraints(ui: &mut Ui, d: &mut Imputation) {
    for name in &d.variables {
        if !d.limits.iter().any(|l| &l.name == name) {
            d.limits.push(Limits {
                name: name.clone(),
                ..Default::default()
            });
        }
    }
    let bounded = d.bounded();
    egui::Grid::new("limits").num_columns(5).show(ui, |ui| {
        for label in [
            t("models-variable"),
            t("models-imp-role"),
            t("models-imp-minimum"),
            t("models-imp-maximum"),
            t("models-imp-round-to"),
        ] {
            ui.strong(label);
        }
        ui.end_row();
        for name in &d.variables {
            let Some(l) = d.limits.iter_mut().find(|l| &l.name == name) else {
                continue;
            };
            ui.label(name.as_str());
            ComboBox::from_id_salt(("role", name.as_str()))
                .selected_text(t(IMPUTE_ROLES[l.role].1))
                .show_index(
                    ui,
                    &mut l.role,
                    IMPUTE_ROLES.len(),
                    |i| t(IMPUTE_ROLES[i].1),
                );
            for text in [&mut l.min, &mut l.max] {
                ui.add_enabled(bounded, TextEdit::singleline(text).desired_width(70.0))
                    .on_disabled_hover_text(t("models-imp-pmm-observed"));
            }
            ui.add(TextEdit::singleline(&mut l.rnd).desired_width(50.0));
            ui.end_row();
        }
    });
    ui.weak(t("models-imp-limits-note"));
    field(
        ui,
        t("models-imp-draws-per-case"),
        &mut d.maxcasedraws,
        50.0,
    );
    field(
        ui,
        t("models-imp-parameter-draws"),
        &mut d.maxparamdraws,
        50.0,
    );
}
