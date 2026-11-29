//! Drawing of the Create Models and Apply Models dialogs.

use crate::app::{choice, field, file_dialog, target_list};
use crate::i18n::t;
use crate::tsmodel_dialog::{
    TS_AUTO_OUTLIER_TYPES, TS_DETAIL_PLOTS, TS_DETAILS, TS_FIT, TS_METHODS, TS_OUTLIER_TYPES,
    TS_SAVES, TS_SERIES_PLOTS, TS_SMOOTHING, TS_SUMMARY, TS_SUMMARY_PLOTS, TS_TRANSFORMS,
    TsOutlier, TsOutputs, TsTransfer, Tsapply, Tsmodel,
};
use eframe::egui::{self, Ui};

/// A model file field with Browse; `save` picks a new file.
fn model_file(ui: &mut Ui, label: &str, path: &mut String, save: bool) {
    ui.horizontal(|ui| {
        ui.strong(label);
        if ui.button(t("more-browse")).clicked() {
            let dialog = file_dialog(&None).add_filter(t("more-model-file"), &["json"]);
            let chosen = if save {
                dialog.save_file()
            } else {
                dialog.pick_file()
            };
            if let Some(mut chosen) = chosen {
                if save && chosen.extension().is_none() {
                    chosen.set_extension("json");
                }
                *path = chosen.to_string_lossy().into_owned();
            }
        }
    });
    ui.add(egui::TextEdit::singleline(path).desired_width(360.0));
}

fn flags<const N: usize>(ui: &mut Ui, table: &[(&str, &'static str); N], on: &mut [bool; N]) {
    for ((_, label), flag) in table.iter().zip(on.iter_mut()) {
        ui.checkbox(flag, t(*label));
    }
}

/// The outputs, saved variables and period; `estimated` is false for TSAPPLY as saved, which
/// cannot show what needs the data estimated again.
fn outputs(ui: &mut Ui, d: &mut TsOutputs, estimated: bool) {
    egui::CollapsingHeader::new(t("more-statistics")).show(ui, |ui| {
        ui.weak(t("more-tsm-fit-hint"));
        flags(ui, &TS_FIT, &mut d.fit);
        ui.add_space(4.0);
        ui.strong(t("more-tsm-comparing-models"));
        for (i, ((_, label), flag)) in TS_SUMMARY.iter().zip(&mut d.summary).enumerate() {
            ui.add_enabled(estimated || i == 0, egui::Checkbox::new(flag, t(*label)));
        }
        ui.add_space(4.0);
        ui.strong(t("more-tsm-details-each"));
        for (i, ((_, label), flag)) in TS_DETAILS.iter().zip(&mut d.details).enumerate() {
            ui.add_enabled(estimated || i < 2, egui::Checkbox::new(flag, t(*label)));
        }
    });
    egui::CollapsingHeader::new(t("more-tsm-charts")).show(ui, |ui| {
        ui.strong(t("more-tsm-comparing-models"));
        for (i, ((_, label), flag)) in TS_SUMMARY_PLOTS
            .iter()
            .zip(&mut d.summary_plots)
            .enumerate()
        {
            ui.add_enabled(estimated || i < 8, egui::Checkbox::new(flag, t(*label)));
        }
        ui.add_space(4.0);
        ui.strong(t("more-tsm-each-model"));
        for (i, ((_, label), flag)) in TS_SERIES_PLOTS.iter().zip(&mut d.plots).enumerate() {
            ui.add_enabled(
                estimated || i == 0 || i == 1 || i == 3,
                egui::Checkbox::new(flag, t(*label)),
            );
        }
        for ((_, label), flag) in TS_DETAIL_PLOTS.iter().zip(&mut d.detail_plots) {
            ui.add_enabled(estimated, egui::Checkbox::new(flag, t(*label)));
        }
    });
    egui::CollapsingHeader::new(t("more-tsm-new-variables")).show(ui, |ui| {
        for (i, ((_, label), (on, root))) in TS_SAVES.iter().zip(&mut d.saves).enumerate() {
            ui.horizontal(|ui| {
                ui.add_enabled(estimated || i < 3, egui::Checkbox::new(on, t(*label)));
                ui.add(egui::TextEdit::singleline(root).desired_width(70.0));
            });
        }
        ui.weak(t("more-tsm-root-hint"));
    });
    egui::CollapsingHeader::new(t("more-options")).show(ui, |ui| {
        field(ui, t("more-tsm-last-case"), &mut d.last, 60.0);
        ui.weak(t("more-tsm-last-case-hint"));
        field(ui, t("more-tsm-confidence-level"), &mut d.level, 60.0);
        ui.weak(t("more-tsm-empty-95"));
        field(ui, t("more-tsm-season-length"), &mut d.season, 60.0);
        ui.weak(t("more-tsm-season-hint"));
    });
}

/// One row for each predictor: how it enters the model. Empty boxes keep lag 0.
fn transfers(ui: &mut Ui, d: &mut Tsmodel) {
    if d.independents.is_empty() {
        return;
    }
    for name in &d.independents {
        if !d.transfers.iter().any(|r| &r.variable == name) {
            d.transfers.push(TsTransfer {
                variable: name.clone(),
                ..Default::default()
            });
        }
    }
    egui::CollapsingHeader::new(t("more-tsm-transfer-functions")).show(ui, |ui| {
        ui.weak(t("more-tsm-transfer-hint"));
        for name in &d.independents {
            let Some(row) = d.transfers.iter_mut().find(|r| &r.variable == name) else {
                continue;
            };
            ui.push_id(name, |ui| {
                ui.strong(name);
                field(ui, t("more-tsm-numerator"), &mut row.num, 80.0);
                field(ui, t("more-tsm-denominator"), &mut row.den, 80.0);
                field(
                    ui,
                    t("more-tsm-seasonal-numerator"),
                    &mut row.num_seasonal,
                    80.0,
                );
                field(
                    ui,
                    t("more-tsm-seasonal-denominator"),
                    &mut row.den_seasonal,
                    80.0,
                );
                field(ui, t("more-tsm-differencing"), &mut row.diff, 50.0);
                field(
                    ui,
                    t("more-tsm-seasonal-differencing"),
                    &mut row.diff_seasonal,
                    50.0,
                );
                field(ui, t("more-tsm-delay"), &mut row.delay, 50.0);
                choice(
                    ui,
                    t("more-tsm-transform"),
                    &TS_TRANSFORMS,
                    &mut row.transform,
                );
            });
        }
    });
}

/// Outliers the analyst knows of, each at a case number or a date.
fn known_outliers(ui: &mut Ui, d: &mut Tsmodel) {
    egui::CollapsingHeader::new(t("more-tsm-known-outliers")).show(ui, |ui| {
        ui.weak(t("more-tsm-location-hint"));
        let mut remove = None;
        for (i, o) in d.outliers.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut o.location).desired_width(110.0));
                    egui::ComboBox::from_id_salt("kind")
                        .selected_text(t(TS_OUTLIER_TYPES[o.kind].1))
                        .show_index(ui, &mut o.kind, TS_OUTLIER_TYPES.len(), |k| {
                            t(TS_OUTLIER_TYPES[k].1)
                        });
                    if ui.button(t("more-tsm-remove")).clicked() {
                        remove = Some(i);
                    }
                });
            });
        }
        if let Some(i) = remove {
            d.outliers.remove(i);
        }
        if ui.button(t("more-tsm-add-outlier")).clicked() {
            d.outliers.push(TsOutlier::default());
        }
    });
}

pub fn tsmodel(ui: &mut Ui, d: &mut Tsmodel, picked: &mut Vec<String>) {
    target_list(
        ui,
        t("more-tsm-dependent-series"),
        &mut d.dependents,
        picked,
    );
    target_list(ui, t("more-tsm-independents"), &mut d.independents, picked);
    ui.weak(t("more-tsm-predictors-hint"));
    ui.add_space(6.0);
    choice(ui, t("more-tsm-method"), &TS_METHODS, &mut d.method);
    match d.method {
        0 => {
            ui.checkbox(&mut d.expert_smoothing, t("more-tsm-try-smoothing"));
            ui.checkbox(&mut d.expert_arima, t("more-tsm-try-arima"));
            ui.checkbox(&mut d.seasonal, t("more-tsm-try-seasonal"));
        }
        1 => {
            choice(ui, t("more-tsm-type"), &TS_SMOOTHING, &mut d.smoothing);
            choice(
                ui,
                t("more-tsm-transform"),
                &TS_TRANSFORMS,
                &mut d.transform,
            );
        }
        _ => {
            ui.weak(t("more-tsm-orders-hint"));
            field(ui, t("more-tsm-ar"), &mut d.ar, 80.0);
            field(ui, t("more-tsm-ma"), &mut d.ma, 80.0);
            field(ui, t("more-tsm-seasonal-ar"), &mut d.ar_seasonal, 80.0);
            field(ui, t("more-tsm-seasonal-ma"), &mut d.ma_seasonal, 80.0);
            field(ui, t("more-tsm-differencing"), &mut d.diff, 50.0);
            field(
                ui,
                t("more-tsm-seasonal-differencing"),
                &mut d.diff_seasonal,
                50.0,
            );
            ui.checkbox(&mut d.constant, t("more-tsm-constant"));
            choice(
                ui,
                t("more-tsm-transform"),
                &TS_TRANSFORMS,
                &mut d.transform,
            );
            transfers(ui, d);
            known_outliers(ui, d);
        }
    }
    if d.method == 2 || (d.method == 0 && d.expert_arima) {
        egui::CollapsingHeader::new(t("more-tsm-outlier-search")).show(ui, |ui| {
            ui.checkbox(&mut d.auto_outliers, t("more-tsm-search-outliers"));
            ui.add_enabled_ui(d.auto_outliers, |ui| {
                ui.weak(t("more-tsm-types-hint"));
                flags(ui, &TS_AUTO_OUTLIER_TYPES, &mut d.auto_types);
            });
        });
    }
    ui.add_space(6.0);
    outputs(ui, &mut d.outputs, true);
    ui.add_space(6.0);
    model_file(ui, t("more-tsm-save-models-to"), &mut d.file, true);
    ui.weak(t("more-tsm-not-saved"));
    field(ui, t("more-tsm-prefix"), &mut d.prefix, 100.0);
    ui.weak(t("more-tsm-prefix-hint"));
}

pub fn tsapply(ui: &mut Ui, d: &mut Tsapply) {
    model_file(ui, t("more-model-file"), &mut d.file, false);
    ui.add_space(6.0);
    ui.checkbox(&mut d.reestimate, t("more-tsm-reestimate"));
    ui.weak(t("more-tsm-reestimate-hint"));
    field(ui, t("more-tsm-models"), &mut d.models, 200.0);
    ui.horizontal(|ui| {
        ui.radio_value(&mut d.drop, false, t("more-tsm-use-only"));
        ui.radio_value(&mut d.drop, true, t("more-tsm-use-all-but"));
    });
    ui.weak(t("more-tsm-models-hint"));
    ui.add_space(6.0);
    outputs(ui, &mut d.outputs, d.reestimate);
    ui.add_space(6.0);
    model_file(ui, t("more-tsm-save-used-to"), &mut d.out_file, true);
    ui.weak(t("more-tsm-not-saved"));
}
