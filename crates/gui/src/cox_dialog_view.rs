//! Drawing of the Cox Regression dialog.

use crate::app::{checkboxes, choice, field, target_list, target_one};
use crate::cox_dialog::{COX_DEFAULT_CONTRAST, COX_PLOTS, COX_SAVE, Cox, TIME_COVARIATE};
use crate::i18n::{t, t_args};
use crate::model_dialogs::LOGISTIC_METHODS;
use crate::model_dialogs_view::categorical_grid;
use crate::stats_dialogs_view::{blocks, small_field};
use crate::survival_dialog_view::{event_fields, save_fields};
use eframe::egui::{self, ComboBox, TextEdit, Ui};
use statscraft_data::Dataset;

pub fn cox(ui: &mut Ui, data: &Dataset, d: &mut Cox, picked: &mut Vec<String>) {
    target_one(ui, t("models-time"), &mut d.time, picked);
    target_one(ui, t("models-status"), &mut d.status, picked);
    event_fields(
        ui,
        &mut d.event_range,
        &mut d.event_values,
        &mut d.event_from,
        &mut d.event_to,
    );
    ui.weak(t("models-surv-list-values"));
    ui.add_space(6.0);
    let block = blocks(ui, &mut d.blocks, &mut d.block);
    // the picked variables as one interaction term, before Add takes them one by one
    let term = picked.join(" BY ");
    if ui
        .add_enabled(
            picked.len() >= 2,
            egui::Button::new(t("models-cox-add-interaction")).small(),
        )
        .on_hover_text(t("models-cox-add-interaction-hint"))
        .clicked()
        && !block.variables.contains(&term)
    {
        block.variables.push(term);
        picked.clear();
    }
    target_list(ui, t("models-covariates"), &mut block.variables, picked);
    choice(ui, t("models-method"), &LOGISTIC_METHODS, &mut block.method);
    target_one(ui, t("models-strata"), &mut d.strata, picked);
    ui.add_space(6.0);
    let covariates = d.covariates();
    egui::CollapsingHeader::new(t("models-categorical")).show(ui, |ui| {
        categorical_grid(ui, &covariates, &mut d.categorical, COX_DEFAULT_CONTRAST);
        ui.weak(t("models-cox-strings-categorical"));
    });
    let timed = !d.time_expression.trim().is_empty();
    egui::CollapsingHeader::new(t("models-plots")).show(ui, |ui| {
        // left enabled so choices made before the expression can still be cleared
        if timed {
            ui.weak(t("models-cox-no-plots-timed"));
        }
        {
            checkboxes(ui, &COX_PLOTS, &mut d.plots);
            ui.horizontal(|ui| {
                ui.label(t("models-cox-separate-lines-for"));
                let shown = match d.pattern_by.as_str() {
                    "" => t("models-cox-none"),
                    name => name,
                };
                ComboBox::from_id_salt("pattern_by")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.pattern_by, String::new(), t("models-cox-none"));
                        let categorical = covariates.iter().filter(|c| {
                            d.categorical.iter().any(|k| &k.name == *c)
                                || data.variable(c).is_ok_and(|v| v.is_string())
                        });
                        for name in categorical {
                            ui.selectable_value(&mut d.pattern_by, name.clone(), name);
                        }
                    });
            });
            ui.label(t("models-cox-draw-at"));
            egui::Grid::new("pattern").num_columns(2).show(ui, |ui| {
                for name in &covariates {
                    let at = d.pattern.iter().position(|(n, _)| n == name);
                    let mut text = at.map(|i| d.pattern[i].1.clone()).unwrap_or_default();
                    ui.label(name.as_str());
                    let field = TextEdit::singleline(&mut text).desired_width(50.0);
                    // a row is kept only once a value is typed
                    if ui.add_enabled(*name != d.pattern_by, field).changed() {
                        match at {
                            Some(i) => d.pattern[i].1 = text,
                            None => d.pattern.push((name.clone(), text)),
                        }
                    }
                    ui.end_row();
                }
            });
        }
    });
    egui::CollapsingHeader::new(t("models-save")).show(ui, |ui| {
        save_fields(ui, &COX_SAVE, &mut d.save, &mut d.save_names);
        if timed {
            ui.weak(t("models-cox-only-dfbeta"));
        }
    });
    egui::CollapsingHeader::new(t("models-options")).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.ci, t("models-cox-ci-expb"));
            small_field(ui, d.ci, &mut d.ci_level);
        });
        ui.checkbox(&mut d.correlations, t("models-cox-correlations"));
        ui.checkbox(&mut d.baseline, t("models-cox-baseline"));
        ui.horizontal(|ui| {
            ui.radio_value(&mut d.last_step, false, t("models-cox-every-step"));
            ui.radio_value(&mut d.last_step, true, t("models-cox-last-step"));
        });
        ui.horizontal(|ui| {
            ui.label(t("models-cox-stepwise-entry"));
            small_field(ui, true, &mut d.entry);
            ui.label(t("models-cox-removal"));
            small_field(ui, true, &mut d.removal);
        });
        field(ui, t("models-maximum-iterations"), &mut d.iterations, 50.0);
        ui.checkbox(&mut d.include, t("models-include-user-missing"));
    });
    egui::CollapsingHeader::new(t("models-cox-time-dependent")).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(format!("{TIME_COVARIATE} ="));
            ui.add(TextEdit::singleline(&mut d.time_expression).desired_width(220.0));
        });
        ui.weak(t_args(
            "models-cox-expression-hint",
            &[("name", TIME_COVARIATE.into())],
        ));
    });
}
