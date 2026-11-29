//! Drawing of the Build Simulation Plan and Run Simulation dialogs.

use crate::app::{field, file_dialog};
use crate::i18n::t;
use crate::simulation_dialog::{
    CorrelationRow, FixedRow, SIM_DISTRIBUTIONS, SaveCases, SimInputRow, SimPlan, SimRun,
    Simulation, can_cut,
};
use eframe::egui::{ComboBox, TextEdit, Ui};
use std::path::PathBuf;

pub fn body(ui: &mut Ui, d: &mut Simulation, folder: &mut Option<PathBuf>) {
    match d {
        Simulation::Plan(d) => plan(ui, d, folder),
        Simulation::Run(d) => run(ui, d, folder),
    }
}

/// A file field with Browse; `save` picks a file to write.
fn file_row(ui: &mut Ui, label: &str, path: &mut String, save: bool, folder: &Option<PathBuf>) {
    ui.horizontal(|ui| {
        ui.strong(label);
        if ui.button(t("models-sim-browse")).clicked() {
            let dialog = file_dialog(folder);
            let chosen = if save {
                dialog.save_file()
            } else {
                dialog.pick_file()
            };
            if let Some(chosen) = chosen {
                *path = chosen.to_string_lossy().into_owned();
            }
        }
    });
    ui.add(TextEdit::singleline(path).desired_width(360.0));
}

/// A button that adds a row, and the rows with a remove button each.
fn rows<T: Default>(
    ui: &mut Ui,
    title: &str,
    rows: &mut Vec<T>,
    mut draw: impl FnMut(&mut Ui, &mut T),
) {
    ui.horizontal(|ui| {
        ui.strong(title);
        if ui.button(t("models-sim-add")).clicked() {
            rows.push(T::default());
        }
    });
    let mut remove = None;
    for (i, row) in rows.iter_mut().enumerate() {
        ui.push_id((title, i), |ui| {
            ui.horizontal_wrapped(|ui| {
                draw(ui, row);
                if ui
                    .small_button("\u{d7}")
                    .on_hover_text(t("models-remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = remove {
        rows.remove(i);
    }
}

fn small(ui: &mut Ui, text: &mut String, width: f32) {
    ui.add(TextEdit::singleline(text).desired_width(width));
}

fn input_row(ui: &mut Ui, row: &mut SimInputRow) {
    ui.label(t("models-sim-input"));
    small(ui, &mut row.name, 90.0);
    ComboBox::from_id_salt("distribution")
        .selected_text(t(SIM_DISTRIBUTIONS[row.dist].1))
        .show_ui(ui, |ui| {
            for (i, (_, label, _)) in SIM_DISTRIBUTIONS.iter().enumerate() {
                ui.selectable_value(&mut row.dist, i, t(label));
            }
        });
    let params = SIM_DISTRIBUTIONS[row.dist].2;
    for ((_, label), value) in params.iter().zip(&mut row.params) {
        ui.label(t(label));
        small(ui, value, 70.0);
    }
    if !params.is_empty() && can_cut(SIM_DISTRIBUTIONS[row.dist].0) {
        ui.label(t("models-sim-cut-below"));
        small(ui, &mut row.min, 50.0);
        ui.label(t("models-sim-above"));
        small(ui, &mut row.max, 50.0);
    }
}

fn plan(ui: &mut Ui, d: &mut SimPlan, folder: &Option<PathBuf>) {
    ui.strong(t("models-model"));
    ui.weak(t("models-sim-model-hint"));
    ui.add(
        TextEdit::multiline(&mut d.model)
            .desired_rows(3)
            .desired_width(420.0),
    );
    file_row(
        ui,
        t("models-sim-model-file"),
        &mut d.model_file,
        true,
        folder,
    );
    ui.weak(t("models-sim-model-file-hint"));
    ui.add_space(6.0);
    rows(
        ui,
        t("models-sim-simulated-inputs"),
        &mut d.inputs,
        input_row,
    );
    ui.weak(t("models-sim-fit-hint"));
    ui.add_space(6.0);
    rows(
        ui,
        t("models-sim-fixed-inputs"),
        &mut d.fixed,
        |ui, row: &mut FixedRow| {
            ui.label(t("models-sim-input"));
            small(ui, &mut row.name, 90.0);
            ui.label(t("models-value"));
            small(ui, &mut row.value, 70.0);
        },
    );
    ui.add_space(6.0);
    rows(
        ui,
        t("models-sim-correlations"),
        &mut d.correlations,
        |ui, row: &mut CorrelationRow| {
            small(ui, &mut row.first, 90.0);
            ui.label(t("models-sim-with"));
            small(ui, &mut row.second, 90.0);
            ui.label("r");
            small(ui, &mut row.value, 50.0);
        },
    );
    ui.weak(t("models-sim-pairs-hint"));
    ui.add_space(6.0);
    field(ui, t("models-sim-targets"), &mut d.targets, 200.0);
    ui.weak(t("models-sim-targets-hint"));
    field(ui, t("models-sim-number-of-cases"), &mut d.max_cases, 80.0);
    ui.weak(t("models-sim-cases-hint"));
    ui.horizontal(|ui| {
        ui.label(t("models-sim-stop-early"));
        small(ui, &mut d.stop_target, 90.0);
        ui.label(t("models-sim-no-wider-than"));
        small(ui, &mut d.stop_width, 60.0);
    });
    ui.add_space(6.0);
    file_row(
        ui,
        t("models-sim-save-plan-to"),
        &mut d.plan_file,
        true,
        folder,
    );
    ui.checkbox(&mut d.quiet, t("models-sim-leave-plan-out"));
}

fn run(ui: &mut Ui, d: &mut SimRun, folder: &Option<PathBuf>) {
    file_row(
        ui,
        t("models-sim-plan-file"),
        &mut d.plan_file,
        false,
        folder,
    );
    ui.add_space(6.0);
    field(ui, t("models-sim-seed"), &mut d.seed, 100.0);
    ui.weak(t("models-sim-seed-hint"));
    ui.add_space(6.0);
    ui.strong(t("models-sim-charts"));
    ui.checkbox(&mut d.pdf, t("models-sim-histogram"));
    ui.checkbox(&mut d.cdf, t("models-sim-cumulative"));
    ui.checkbox(&mut d.boxplot, t("models-sim-boxplot"));
    ui.checkbox(&mut d.scatter, t("models-sim-scatterplots"));
    ui.add_space(6.0);
    ui.strong(t("models-sim-sensitivity"));
    ui.checkbox(&mut d.tornado_corr, t("models-sim-tornado-corr"));
    ui.horizontal(|ui| {
        ui.checkbox(&mut d.tornado_delta, t("models-sim-tornado-delta"));
        small(ui, &mut d.delta, 40.0);
        ui.label(t("models-sim-standard-deviations"));
    });
    ui.checkbox(&mut d.tornado_variance, t("models-sim-tornado-variance"));
    ui.add_space(6.0);
    ui.strong(t("models-sim-tables"));
    ui.checkbox(&mut d.descriptives, t("models-sim-descriptives"));
    field(ui, t("models-sim-confidence-level"), &mut d.level, 60.0);
    ui.weak(t("models-sim-level-hint"));
    ui.checkbox(&mut d.percentiles, t("models-sim-percentiles-of-targets"));
    field(ui, t("models-sim-percentiles"), &mut d.ptiles, 140.0);
    ui.weak(t("models-sim-percentiles-hint"));
    ui.checkbox(&mut d.associations, t("models-sim-associations"));
    ui.add_space(6.0);
    ui.strong(t("models-sim-save-cases"));
    ui.radio_value(&mut d.save, SaveCases::No, t("models-sim-do-not-save"));
    ui.radio_value(
        &mut d.save,
        SaveCases::Active,
        t("models-sim-replace-active"),
    );
    ui.radio_value(&mut d.save, SaveCases::File, t("models-sim-write-to-file"));
    if d.save == SaveCases::File {
        file_row(ui, t("models-sim-file"), &mut d.out_file, true, folder);
    }
}
