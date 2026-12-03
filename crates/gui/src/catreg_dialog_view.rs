//! Drawing of the Categorical Regression dialog.

use crate::app::{checkboxes, choice, field, target_list, target_one};
use crate::catreg_dialog::{
    CATREG_INITIALS, CATREG_LEVELS, CATREG_MISSING, CATREG_PENALTIES, CATREG_PRINT,
    CATREG_RESAMPLES, CATREG_SAVE, CategoricalRegression, ENET, PRINT_QUANT, PRINT_REGU,
};
use crate::i18n::{t, t_args};
use crate::model_dialogs_view::name_checkboxes;
use crate::scaling_dialog::{SCALING_DISCRETIZE, ScalingVariable};
use crate::scaling_dialog_view::save_section;
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, ComboBox, Ui};

pub fn catreg(ui: &mut Ui, d: &mut CategoricalRegression, picked: &mut Vec<String>) {
    target_one(ui, t("more-catreg-dependent"), &mut d.dependent, picked);
    target_list(
        ui,
        t("more-catreg-independents"),
        &mut d.independents,
        picked,
    );
    let all = d.variables();
    for name in &all {
        if !d.settings.iter().any(|s| &s.name == name) {
            d.settings.push(ScalingVariable::new(name));
        }
    }
    if !all.is_empty() {
        ui.add_space(6.0);
        egui::Grid::new("catreg variables")
            .num_columns(4)
            .show(ui, |ui| {
                for label in [
                    t("more-catreg-variable"),
                    t("more-catpca-scaling-level"),
                    t("more-catreg-recode"),
                    t("more-missing-values"),
                ] {
                    ui.strong(label);
                }
                ui.end_row();
                for name in &all {
                    let Some(s) = d.settings.iter_mut().find(|s| &s.name == name) else {
                        continue;
                    };
                    ui.label(name.as_str());
                    ui.horizontal(|ui| {
                        let level = &mut s.level;
                        ComboBox::from_id_salt((name, "level"))
                            .selected_text(t(CATREG_LEVELS[level.level].1))
                            .show_index(ui, &mut level.level, CATREG_LEVELS.len(), |i| {
                                t(CATREG_LEVELS[i].1)
                            });
                        if level.spline() {
                            ui.label(t("more-catpca-degree"));
                            small_field(ui, true, &mut level.degree);
                            ui.label(t("more-catpca-knots"));
                            small_field(ui, true, &mut level.knots);
                        }
                    });
                    ui.horizontal(|ui| {
                        ComboBox::from_id_salt((name, "recode"))
                            .selected_text(SCALING_DISCRETIZE[s.discretize].1)
                            .show_index(ui, &mut s.discretize, SCALING_DISCRETIZE.len(), |i| {
                                SCALING_DISCRETIZE[i].1
                            });
                        match s.discretize {
                            1 => {
                                small_field(ui, true, &mut s.groups);
                                ui.checkbox(&mut s.uniform, t("more-catreg-even-counts"));
                            }
                            2 => {
                                ui.label(t("more-catreg-width"));
                                small_field(ui, true, &mut s.width);
                            }
                            _ => {}
                        }
                    });
                    ComboBox::from_id_salt((name, "missing"))
                        .selected_text(t(CATREG_MISSING[s.level.missing].1))
                        .show_index(ui, &mut s.level.missing, CATREG_MISSING.len(), |i| {
                            t(CATREG_MISSING[i].1)
                        });
                    ui.end_row();
                }
            });
        ui.weak(t("more-catpca-spline-hint"));
        ui.weak(t("more-catreg-codes-hint"));
    }
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-model")).show(ui, |ui| {
        field(ui, t("more-most-iterations"), &mut d.max_iterations, 50.0);
        field(ui, t("more-catreg-stop-fit"), &mut d.convergence, 70.0);
        ui.weak(t("more-catreg-convergence-hint"));
        choice(ui, t("more-catreg-start"), &CATREG_INITIALS, &mut d.initial);
        choice(
            ui,
            t("more-catreg-penalty"),
            &CATREG_PENALTIES,
            &mut d.penalty,
        );
        if d.penalized() {
            if d.penalty != 2 {
                range_fields(
                    ui,
                    if d.penalty == ENET {
                        "Ridge"
                    } else {
                        t("more-catreg-penalties")
                    },
                    if d.penalty == ENET {
                        &mut d.enet_ridge
                    } else {
                        &mut d.ridge
                    },
                );
            }
            if d.penalty >= 2 {
                range_fields(
                    ui,
                    if d.penalty == ENET {
                        "Lasso"
                    } else {
                        t("more-catreg-penalties")
                    },
                    &mut d.lasso,
                );
            }
            ui.weak(t("more-catreg-range-hint"));
        }
        choice(
            ui,
            t("more-catreg-prediction-error"),
            &CATREG_RESAMPLES,
            &mut d.resample,
        );
        if d.resample > 0 {
            field(
                ui,
                if d.resample == 1 {
                    t("more-catreg-folds")
                } else {
                    t("more-catreg-samples")
                },
                &mut d.resample_count,
                50.0,
            );
            ui.weak(t("more-catreg-resample-hint"));
        }
    });
    egui::CollapsingHeader::new(t("more-statistics")).show(ui, |ui| {
        checkboxes(ui, &CATREG_PRINT, &mut d.print);
        if !d.penalized() {
            d.print[PRINT_REGU] = false;
            ui.weak(t("more-catreg-needs-penalty"));
        }
        if d.print[PRINT_QUANT] {
            ui.label(t("more-catreg-quantifications-of"));
            ui.push_id("quant", |ui| name_checkboxes(ui, &all, &mut d.quant));
            ui.weak(t("more-catreg-none-checked"));
        }
    });
    egui::CollapsingHeader::new(t("more-plots")).show(ui, |ui| {
        ui.checkbox(&mut d.plot_trans, t("more-catpca-transformations"));
        if d.plot_trans {
            ui.push_id("trans", |ui| {
                name_checkboxes(ui, &all, &mut d.plot_trans_variables)
            });
        }
        ui.checkbox(&mut d.plot_resid, t("more-catreg-residuals-predictors"));
        if d.plot_resid {
            ui.push_id("resid", |ui| {
                name_checkboxes(ui, &d.independents, &mut d.plot_resid_variables)
            });
        }
        ui.add_enabled(
            d.penalized(),
            egui::Checkbox::new(&mut d.plot_regu, t("more-catreg-coefficients-penalty")),
        );
        ui.weak(t("more-catreg-none-checked-list"));
        field(ui, t("more-corr-longest-label"), &mut d.label_length, 40.0);
    });
    egui::CollapsingHeader::new(t("more-save")).show(ui, |ui| {
        save_section(ui, &CATREG_SAVE, &mut d.save, &mut d.save_roots);
    });
}

/// The start, stop and step of a penalty.
fn range_fields(ui: &mut Ui, label: &str, values: &mut [String; 3]) {
    ui.horizontal(|ui| {
        ui.label(t_args(
            "more-catreg-range-from",
            &[("penalty", label.into())],
        ));
        small_field(ui, true, &mut values[0]);
        ui.label(t("more-corr-to"));
        small_field(ui, true, &mut values[1]);
        ui.label(t("more-catreg-by"));
        small_field(ui, true, &mut values[2]);
    });
}
