//! Drawing of the Loglinear dialogs.

use crate::advanced_dialogs_view::terms_editor;
use crate::app::{checkboxes, choice, field, target_list, target_one};
use crate::correspondence_dialog::TableVariable;
use crate::dialogs::labelled_range;
use crate::i18n::t;
use crate::loglinear_dialog::{
    GENLOG_PLOTTED, GENLOG_PRINT, GENLOG_SAVE, GeneralLoglinear, HILO_PLOTS, HILO_PRINT,
    ModelSelection,
};
use crate::survival_dialog_view::save_fields;
use eframe::egui::{self, TextEdit, Ui};
use statscraft_data::Dataset;

pub fn model_selection(
    ui: &mut Ui,
    data: &Dataset,
    d: &mut ModelSelection,
    picked: &mut Vec<String>,
) {
    target_list(ui, t("models-factors"), &mut d.factors, picked);
    ranges(ui, data, d);
    target_one(ui, t("models-loglin-cell-weights"), &mut d.cweight, picked);
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("models-model")).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(&mut d.custom, false, t("models-loglin-saturated"));
            ui.radio_value(&mut d.custom, true, t("models-loglin-custom-class"));
        });
        ui.add_enabled_ui(d.custom, |ui| {
            terms_editor(ui, "class", &d.factors, &mut d.terms);
        });
        ui.weak(t("models-loglin-hierarchy-note"));
        field(ui, t("models-loglin-highest-order"), &mut d.maxorder, 50.0);
        ui.horizontal(|ui| {
            ui.radio_value(&mut d.backward, false, t("models-loglin-one-step"));
            ui.radio_value(&mut d.backward, true, t("models-loglin-backward"));
        });
        ui.add_enabled_ui(d.backward, |ui| {
            field(ui, t("models-loglin-most-steps"), &mut d.maxsteps, 50.0);
            field(
                ui,
                t("models-loglin-probability-to-remove"),
                &mut d.probability,
                50.0,
            );
        });
    });
    egui::CollapsingHeader::new(t("models-statistics")).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(
                &mut d.print_chosen,
                false,
                t("models-loglin-default-tables"),
            );
            ui.radio_value(&mut d.print_chosen, true, t("models-loglin-these-tables"));
        });
        ui.add_enabled_ui(d.print_chosen, |ui| {
            checkboxes(ui, &HILO_PRINT, &mut d.print);
        });
        ui.weak(t("models-loglin-default-tables-note"));
    });
    egui::CollapsingHeader::new(t("models-plots")).show(ui, |ui| {
        checkboxes(ui, &HILO_PLOTS, &mut d.plots);
        ui.weak(t("models-loglin-plots-note"));
    });
    egui::CollapsingHeader::new(t("models-options")).show(ui, |ui| {
        field(ui, t("models-maximum-iterations"), &mut d.iterations, 50.0);
        field(
            ui,
            t("models-loglin-convergence-empty"),
            &mut d.converge,
            60.0,
        );
        field(ui, t("models-loglin-added-saturated"), &mut d.delta, 50.0);
        ui.checkbox(&mut d.include, t("models-include-user-missing"));
    });
}

/// A row per factor with the smallest and largest category value; a new factor starts from its
/// lowest and highest labelled value that is not user-missing.
fn ranges(ui: &mut Ui, data: &Dataset, d: &mut ModelSelection) {
    for name in &d.factors {
        if d.range_of(name).is_none() {
            let (min, max) = labelled_range(data, name);
            d.ranges.push(TableVariable {
                name: name.clone(),
                min,
                max,
                ..Default::default()
            });
        }
    }
    if d.factors.is_empty() {
        return;
    }
    egui::Grid::new("ranges").num_columns(3).show(ui, |ui| {
        for label in [
            t("models-loglin-factor"),
            t("models-loglin-from"),
            t("models-loglin-to"),
        ] {
            ui.strong(label);
        }
        ui.end_row();
        for name in &d.factors {
            let Some(r) = d.ranges.iter_mut().find(|r| &r.name == name) else {
                continue;
            };
            ui.label(name.as_str());
            ui.add(TextEdit::singleline(&mut r.min).desired_width(50.0));
            ui.add(TextEdit::singleline(&mut r.max).desired_width(50.0));
            ui.end_row();
        }
    });
    ui.weak(t("models-loglin-range-note"));
}

pub fn general_loglinear(ui: &mut Ui, d: &mut GeneralLoglinear, picked: &mut Vec<String>) {
    if d.logit {
        target_list(ui, t("models-loglin-dependent"), &mut d.dependents, picked);
    }
    target_list(ui, t("models-factors"), &mut d.factors, picked);
    target_list(
        ui,
        t("models-loglin-cell-covariates"),
        &mut d.covariates,
        picked,
    );
    target_one(
        ui,
        t("models-loglin-cell-structure"),
        &mut d.cstructure,
        picked,
    );
    ui.weak(t("models-loglin-cell-structure-note"));
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("models-loglin-contrasts")).show(ui, |ui| {
        target_list(
            ui,
            t("models-loglin-generalized-residuals"),
            &mut d.gresid,
            picked,
        );
        target_list(
            ui,
            t("models-loglin-generalized-log-odds"),
            &mut d.glor,
            picked,
        );
        ui.weak(t("models-loglin-contrasts-note"));
    });
    egui::CollapsingHeader::new(t("models-model")).show(ui, |ui| {
        if d.logit {
            ui.weak(t("models-loglin-logit-multinomial"));
        } else {
            ui.horizontal(|ui| {
                ui.label(t("models-loglin-distribution-of-counts"));
                ui.radio_value(&mut d.multinomial, false, "Poisson");
                ui.radio_value(&mut d.multinomial, true, t("models-loglin-multinomial"));
            });
        }
        ui.horizontal(|ui| {
            ui.radio_value(&mut d.custom, false, t("models-loglin-saturated"));
            ui.radio_value(&mut d.custom, true, t("models-custom"));
        });
        ui.add_enabled_ui(d.custom, |ui| {
            terms_editor(ui, "model", &d.model_variables(), &mut d.terms);
        });
        ui.weak(t("models-loglin-covariates-note"));
    });
    egui::CollapsingHeader::new(t("models-statistics")).show(ui, |ui| {
        checkboxes(ui, &GENLOG_PRINT, &mut d.print);
    });
    egui::CollapsingHeader::new(t("models-plots")).show(ui, |ui| {
        ui.checkbox(
            &mut d.residual_plots,
            t("models-loglin-residuals-against-counts"),
        );
        ui.checkbox(&mut d.normal_plots, t("models-loglin-normal-plots"));
        ui.add_enabled_ui(d.residual_plots || d.normal_plots, |ui| {
            choice(ui, t("models-residuals"), &GENLOG_PLOTTED, &mut d.plotted);
        });
    });
    egui::CollapsingHeader::new(t("models-save")).show(ui, |ui| {
        save_fields(ui, &GENLOG_SAVE, &mut d.save, &mut d.save_names);
    });
    egui::CollapsingHeader::new(t("models-options")).show(ui, |ui| {
        field(ui, t("models-maximum-iterations"), &mut d.iterations, 50.0);
        field(ui, t("models-loglin-convergence"), &mut d.converge, 60.0);
        field(ui, t("models-loglin-added"), &mut d.delta, 50.0);
        field(
            ui,
            t("models-loglin-confidence-level"),
            &mut d.ci_level,
            50.0,
        );
        field(
            ui,
            t("models-loglin-redundancy-tolerance"),
            &mut d.eps,
            60.0,
        );
        ui.checkbox(&mut d.include, t("models-include-user-missing"));
    });
}
