//! Drawing of the HOMALS, PRINCALS, OVERALS and ANACOR dialogs.

use crate::app::{checkboxes, choice, field, target_list};
use crate::correspondence_dialog_view::table_variable;
use crate::dialogs::{labelled_range, whole};
use crate::i18n::{t, t_args};
use crate::legacy_scaling_dialog::{
    ANACOR_NORMALIZATIONS, ANACOR_PLOTS, ANACOR_PRINT, Anacor, JOINT, LEGACY_LEVELS, LegacyScaling,
    LegacyVariable, ScalingKind,
};
use crate::model_dialogs_view::name_checkboxes;
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, ComboBox, Ui};
use statscraft_data::Dataset;

pub fn legacy_scaling(
    ui: &mut Ui,
    data: &Dataset,
    d: &mut LegacyScaling,
    picked: &mut Vec<String>,
) {
    let spec = d.spec();
    target_list(ui, t("more-variables"), &mut d.variables, picked);
    // a new variable starts from its highest labelled category
    for name in &d.variables {
        if !d.settings.iter().any(|s| &s.name == name) {
            let max = labelled_range(data, name).1;
            d.settings.push(LegacyVariable::new(name, &max));
        }
    }
    let overals = d.kind == ScalingKind::Overals;
    let sets = whole(&d.sets, 2, "").ok().flatten().unwrap_or(2).min(99) as usize;
    if !d.variables.is_empty() {
        egui::Grid::new("legacy variables")
            .num_columns(4)
            .show(ui, |ui| {
                ui.strong(t("more-scal-variable"));
                ui.strong(t("more-als-largest-category"));
                if spec.levels {
                    ui.strong(t("more-als-level"));
                }
                if overals {
                    ui.strong(t("more-als-set"));
                }
                ui.end_row();
                for name in &d.variables {
                    let Some(s) = d.settings.iter_mut().find(|s| &s.name == name) else {
                        continue;
                    };
                    ui.label(name.as_str());
                    small_field(ui, true, &mut s.max);
                    if spec.levels {
                        ComboBox::from_id_salt((name, "level"))
                            .selected_text(t(LEGACY_LEVELS[s.level].1))
                            .show_index(ui, &mut s.level, LEGACY_LEVELS.len(), |i| {
                                t(LEGACY_LEVELS[i].1)
                            });
                    }
                    if overals {
                        ComboBox::from_id_salt((name, "set"))
                            .selected_text(s.set.to_string())
                            .show_ui(ui, |ui| {
                                for k in 1..=sets.max(s.set) {
                                    ui.selectable_value(&mut s.set, k, k.to_string());
                                }
                            });
                    }
                    ui.end_row();
                }
            });
        ui.weak(t("more-als-categories-hint"));
    }
    if overals {
        field(ui, t("more-als-number-of-sets"), &mut d.sets, 40.0);
    }
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-model")).show(ui, |ui| {
        field(ui, t("more-scal-dimensions"), &mut d.dimensions, 40.0);
        field(ui, t("more-most-iterations"), &mut d.max_iterations, 50.0);
        field(
            ui,
            t("more-scal-stop-fit"),
            &mut d.convergence,
            70.0,
        );
        if overals {
            ui.checkbox(&mut d.random_start, t("more-als-random-start"));
        }
    });
    egui::CollapsingHeader::new(t("more-statistics")).show(ui, |ui| {
        checkboxes(ui, spec.print, &mut d.print);
    });
    egui::CollapsingHeader::new(t("more-plots")).show(ui, |ui| {
        checkboxes(ui, spec.plots, &mut d.plots);
        for (i, (key, label)) in spec.plots.iter().enumerate() {
            if d.plots[i] && spec.plot_lists.contains(key) {
                ui.label(t_args("more-als-plot-variables", &[("plot", t(*label).into())]));
                ui.push_id(("plot", i), |ui| {
                    name_checkboxes(ui, &d.variables, &mut d.plot_variables[i])
                });
            }
        }
        field(
            ui,
            t("more-als-longest-label"),
            &mut d.label_length,
            40.0,
        );
        ndim_row(ui, &mut d.ndim, &mut d.ndim_first, &mut d.ndim_last);
    });
    egui::CollapsingHeader::new(t("more-save")).show(ui, |ui| {
        ui.checkbox(&mut d.save, t("more-object-scores"));
        ui.horizontal(|ui| {
            ui.label(t_args("more-scal-root-up-to", &[("longest", 6.into())]));
            small_field(ui, d.save, &mut d.save_root);
            ui.label(t("more-als-dimensions"));
            small_field(ui, d.save, &mut d.save_dims);
        });
        ui.weak(t("more-als-save-hint"));
    });
}

fn ndim_row(ui: &mut Ui, on: &mut bool, first: &mut String, last: &mut String) {
    ui.horizontal(|ui| {
        ui.checkbox(on, t("more-scal-only-dimensions"));
        small_field(ui, *on, first);
        ui.label(t("more-mds-to"));
        small_field(ui, *on, last);
    });
    ui.weak(t("more-als-last-dimension"));
}

pub fn anacor(ui: &mut Ui, data: &Dataset, d: &mut Anacor, picked: &mut Vec<String>) {
    ui.weak(t("more-als-older"));
    table_variable(ui, data, t("more-als-row-variable"), &mut d.row, picked);
    table_variable(ui, data, t("more-als-column-variable"), &mut d.column, picked);
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-model")).show(ui, |ui| {
        field(ui, t("more-scal-dimensions"), &mut d.dimensions, 40.0);
        ui.horizontal(|ui| {
            choice(
                ui,
                t("more-scal-normalization"),
                &ANACOR_NORMALIZATIONS,
                &mut d.normalization,
            );
            let custom = d.normalization == ANACOR_NORMALIZATIONS.len() - 1;
            small_field(ui, custom, &mut d.q);
        });
        ui.weak(t("more-als-anacor-custom"));
        ui.checkbox(&mut d.row_variances, t("more-als-row-spread"));
        ui.checkbox(&mut d.column_variances, t("more-als-column-spread"));
    });
    egui::CollapsingHeader::new(t("more-statistics")).show(ui, |ui| {
        checkboxes(ui, &ANACOR_PRINT, &mut d.print);
    });
    egui::CollapsingHeader::new(t("more-plots")).show(ui, |ui| {
        let joint = d.joint_allowed();
        egui::Grid::new("anacor plots")
            .num_columns(2)
            .show(ui, |ui| {
                for (i, (_, label)) in ANACOR_PLOTS.iter().enumerate() {
                    // shown off where the syntax leaves it out
                    let on = i != JOINT || joint;
                    let mut off = false;
                    let flag = if on { &mut d.plots[i] } else { &mut off };
                    ui.add_enabled(on, egui::Checkbox::new(flag, t(*label)))
                        .on_disabled_hover_text(t("more-als-not-principal"));
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        field(
            ui,
            t("more-als-longest-label"),
            &mut d.label_length,
            40.0,
        );
        ndim_row(ui, &mut d.ndim, &mut d.ndim_first, &mut d.ndim_last);
    });
}
