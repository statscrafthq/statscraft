//! Drawing of the Generalized Linear Mixed Models dialog.

use crate::advanced_dialogs::{kronecker, spatial};
use crate::advanced_dialogs_view::terms_editor;
use crate::app::{choice, field, target_list, target_one};
use crate::glmm_dialog::{
    EmmeansBlock, GLMM_ADJUSTMENTS, GLMM_CONFIDENCES, GLMM_CONTRASTS, GLMM_COVARIANCES,
    GLMM_DF_METHODS, GLMM_DISTRIBUTIONS, GLMM_FORMS, GLMM_LINKS, GLMM_ORDERS, GLMM_RESIDUALS,
    GLMM_SAVES, GenlinMixed, RandomBlock,
};
use crate::i18n::{t, t_args};
use crate::model_dialogs_view::name_checkboxes;
use eframe::egui::{self, Ui};

/// None, a value or a field, with the field or the number to go with it.
fn form(ui: &mut Ui, label: &str, form: &mut usize, text: &mut String, picked: &mut Vec<String>) {
    ui.horizontal(|ui| {
        ui.label(label);
        for (i, name) in GLMM_FORMS.iter().enumerate() {
            ui.radio_value(form, i, t(name));
        }
    });
    match *form {
        1 => field(ui, t("models-value"), text, 60.0),
        2 => target_one(ui, label, text, picked),
        _ => {}
    }
}

pub fn glmm(ui: &mut Ui, d: &mut GenlinMixed, picked: &mut Vec<String>) {
    target_list(ui, t("models-subjects"), &mut d.subjects, picked);
    d.forget_old_subjects();
    target_list(
        ui,
        t("models-glmm-repeated-fields"),
        &mut d.repeated,
        picked,
    );
    ui.weak(t("models-glmm-repeated-hint"));
    if !d.repeated.is_empty() {
        choice(
            ui,
            t("models-glmm-residual-covariance"),
            &GLMM_RESIDUALS,
            &mut d.residual,
        );
        if spatial(GLMM_RESIDUALS[d.residual].0) {
            target_list(ui, t("models-adv-coordinates"), &mut d.coordinates, picked);
        }
        if kronecker(GLMM_RESIDUALS[d.residual].0) {
            target_list(ui, t("models-adv-kronecker"), &mut d.kronecker, picked);
        }
        target_list(ui, t("models-glmm-grouping"), &mut d.grouping, picked);
    }
    ui.add_space(6.0);
    target_one(ui, t("models-glmm-target"), &mut d.target, picked);
    target_list(ui, t("models-glmm-fixed-fields"), &mut d.inputs, picked);
    ui.weak(t("models-glmm-scale-field-hint"));
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("models-glmm-target")).show(ui, |ui| {
        choice(
            ui,
            t("models-genlin-distribution"),
            &GLMM_DISTRIBUTIONS,
            &mut d.distribution,
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(t("models-genlin-link"));
            for (i, (_, label)) in GLMM_LINKS.iter().enumerate() {
                let radio = egui::RadioButton::new(d.link == i, t(label));
                if ui.add_enabled(d.link_allowed(i), radio).clicked() {
                    d.link = i;
                }
            }
        });
        if !d.link_allowed(d.link) {
            ui.weak(t("models-glmm-link-not-allowed"));
        }
        if GLMM_LINKS[d.link].0 == "POWER" {
            field(ui, t("models-glmm-power-exponent"), &mut d.power, 50.0);
        }
        form(
            ui,
            t("models-genlin-trials"),
            &mut d.trials_form,
            &mut d.trials,
            picked,
        );
        form(
            ui,
            t("models-genlin-offset"),
            &mut d.offset_form,
            &mut d.offset,
            picked,
        );
        target_one(ui, t("models-glmm-analysis-weight"), &mut d.weight, picked);
        field(ui, t("models-glmm-reference-value"), &mut d.reference, 60.0);
        ui.weak(t("models-glmm-reference-hint"));
    });
    egui::CollapsingHeader::new(t("models-glmm-fixed-effects")).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.radio_value(&mut d.custom_fixed, false, t("models-main-effects"));
            ui.radio_value(&mut d.custom_fixed, true, t("models-custom"));
        });
        let inputs = d.inputs.clone();
        ui.add_enabled_ui(d.custom_fixed, |ui| {
            terms_editor(ui, "fixed", &inputs, &mut d.fixed);
        });
        ui.checkbox(&mut d.intercept, t("models-include-intercept"));
    });
    egui::CollapsingHeader::new(t("models-glmm-random-effects"))
        .default_open(true)
        .show(ui, |ui| {
            let inputs = d.inputs.clone();
            let mut remove = None;
            for (i, b) in d.random.iter_mut().enumerate() {
                ui.push_id(("random block", i), |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(t_args("models-glmm-block", &[("n", (i + 1).into())]));
                        if ui
                            .button("\u{d7}")
                            .on_hover_text(t("models-glmm-remove-block"))
                            .clicked()
                        {
                            remove = Some(i);
                        }
                    });
                    ui.checkbox(&mut b.intercept, t("models-include-intercept"));
                    terms_editor(ui, "terms", &inputs, &mut b.terms);
                    choice(
                        ui,
                        t("models-glmm-covariance-type"),
                        &GLMM_COVARIANCES,
                        &mut b.covariance,
                    );
                    ui.label(t("models-subjects"));
                    if d.subjects.is_empty() {
                        ui.weak(t("models-glmm-no-subjects"));
                    }
                    name_checkboxes(ui, &d.subjects, &mut b.subjects);
                    target_list(ui, t("models-glmm-grouping"), &mut b.grouping, picked);
                    ui.checkbox(&mut b.solution, t("models-glmm-random-solution"));
                });
                ui.separator();
            }
            if let Some(i) = remove {
                d.random.remove(i);
            }
            if ui.small_button(t("models-glmm-add-block")).clicked() {
                d.random.push(RandomBlock::default());
            }
        });
    egui::CollapsingHeader::new(t("models-estimation")).show(ui, |ui| {
        choice(
            ui,
            t("models-glmm-target-order"),
            &GLMM_ORDERS,
            &mut d.order,
        );
        choice(ui, t("models-glmm-df"), &GLMM_DF_METHODS, &mut d.df_method);
        field(
            ui,
            t("models-confidence-interval-percent"),
            &mut d.ci_level,
            50.0,
        );
        field(ui, t("models-maximum-iterations"), &mut d.iterations, 50.0);
        field(
            ui,
            t("models-glmm-covariance-convergence"),
            &mut d.pconverge,
            70.0,
        );
        ui.checkbox(&mut d.robust, t("models-glmm-robust-se"));
    });
    egui::CollapsingHeader::new(t("models-glmm-estimated-means")).show(ui, |ui| {
        let inputs = d.inputs.clone();
        let mut remove = None;
        for (i, e) in d.emmeans.iter_mut().enumerate() {
            ui.push_id(("means block", i), |ui| {
                ui.horizontal(|ui| {
                    ui.strong(t_args("models-glmm-means-n", &[("n", (i + 1).into())]));
                    if ui
                        .button("\u{d7}")
                        .on_hover_text(t("models-glmm-remove-block"))
                        .clicked()
                    {
                        remove = Some(i);
                    }
                });
                ui.label(t("models-glmm-means-factors"));
                name_checkboxes(ui, &inputs, &mut e.tables);
                if !e.tables.contains(&e.compare) {
                    e.compare.clear();
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("models-glmm-compare-levels"));
                    ui.radio_value(&mut e.compare, String::new(), t("models-glmm-no-factor"));
                    for f in inputs.iter().filter(|f| e.tables.contains(f)) {
                        ui.radio_value(&mut e.compare, f.clone(), f.as_str());
                    }
                });
                if !e.compare.is_empty() {
                    choice(
                        ui,
                        t("models-glmm-contrast"),
                        &GLMM_CONTRASTS,
                        &mut e.contrast,
                    );
                }
            });
            ui.separator();
        }
        if let Some(i) = remove {
            d.emmeans.remove(i);
        }
        if ui.small_button(t("models-glmm-add-means")).clicked() {
            d.emmeans.push(EmmeansBlock::default());
        }
        field(ui, t("models-glmm-covariates-held"), &mut d.control, 120.0);
        ui.weak(t("models-glmm-covariates-held-hint"));
        ui.checkbox(&mut d.transformed, t("models-glmm-means-link-scale"));
        choice(
            ui,
            t("models-glmm-adjustment"),
            &GLMM_ADJUSTMENTS,
            &mut d.adjust,
        );
    });
    egui::CollapsingHeader::new(t("models-glmm-save-export")).show(ui, |ui| {
        ui.label(t("models-glmm-save-to-data"));
        for (i, (_, label)) in GLMM_SAVES.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut d.save[i], t(label));
                ui.add_enabled(
                    d.save[i],
                    egui::TextEdit::singleline(&mut d.save_names[i]).desired_width(100.0),
                );
            });
        }
        ui.weak(t("models-glmm-save-hint"));
        choice(
            ui,
            t("models-glmm-confidence-measures"),
            &GLMM_CONFIDENCES,
            &mut d.confidence,
        );
        field(
            ui,
            t("models-glmm-most-categories"),
            &mut d.max_categories,
            50.0,
        );
        field(ui, t("models-glmm-model-file"), &mut d.outfile, 220.0);
        ui.weak(t("models-glmm-no-file"));
    });
}
