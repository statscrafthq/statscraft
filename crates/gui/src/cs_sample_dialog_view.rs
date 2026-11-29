//! Drawing of the Complex Samples sampling dialogs.

use crate::advanced_dialogs_view::plan_path;
use crate::app::{choice, field, file_dialog, target_list, target_one};
use crate::cs_sample_dialog::{
    LAST_SIMPLE_METHOD, SAMPLING_METHODS, SampleSelection, SamplingPlan, SamplingStage,
};
use crate::i18n::{t, t_args};
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, TextEdit, Ui};
use std::path::{Path, PathBuf};

pub fn sampling_plan(
    ui: &mut Ui,
    d: &mut SamplingPlan,
    picked: &mut Vec<String>,
    folder: &mut Option<PathBuf>,
) {
    plan_path(ui, &mut d.path, true, folder);
    field(
        ui,
        t("models-cs-weight-optional"),
        &mut d.weight_name,
        140.0,
    );
    let mut remove = None;
    let only = d.stages.len() == 1;
    for (i, stage) in d.stages.iter_mut().enumerate() {
        ui.add_space(6.0);
        ui.push_id(("sampling stage", i), |ui| {
            ui.horizontal(|ui| {
                ui.strong(t_args("models-cs-stage", &[("n", (i + 1).into())]));
                ui.label(t("models-label"));
                ui.add(TextEdit::singleline(&mut stage.label).desired_width(140.0));
                if ui
                    .add_enabled(!only, egui::Button::new("\u{d7}").small())
                    .on_hover_text(t("models-remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
            target_list(ui, t("models-strata"), &mut stage.strata, picked);
            target_list(ui, t("models-cs-clusters"), &mut stage.clusters, picked);
            stage_method(ui, stage, i == 0, picked);
        });
    }
    if let Some(i) = remove {
        d.stages.remove(i);
    }
    if ui
        .add_enabled(
            d.can_add_stage(),
            egui::Button::new(t("models-cs-add-stage")).small(),
        )
        .on_disabled_hover_text(t("models-cs-second-stage-hint"))
        .clicked()
    {
        d.stages.push(SamplingStage::default());
    }
}

fn stage_method(ui: &mut Ui, stage: &mut SamplingStage, first: bool, picked: &mut Vec<String>) {
    // later stages draw with equal chances only
    let count = if first {
        SAMPLING_METHODS.len()
    } else {
        LAST_SIMPLE_METHOD + 1
    };
    if stage.method >= count {
        stage.method = 0;
    }
    choice(
        ui,
        t("models-method"),
        &SAMPLING_METHODS[..count],
        &mut stage.method,
    );
    ui.horizontal(|ui| {
        ui.radio_value(&mut stage.by_rate, false, t("models-cs-number-of-units"));
        ui.radio_value(&mut stage.by_rate, true, t("models-cs-share-of-units"));
        small_field(ui, true, &mut stage.amount);
    });
    if stage.by_rate {
        ui.horizontal(|ui| {
            ui.label(t("models-cs-at-least"));
            small_field(ui, true, &mut stage.min_size);
            ui.label(t("models-cs-at-most"));
            small_field(ui, true, &mut stage.max_size);
            ui.label(t("models-cs-units"));
        });
    }
    if stage.is_pps() {
        ui.horizontal(|ui| {
            ui.label(t("models-cs-measure-of-size"));
            ui.radio_value(&mut stage.mos_from_data, false, t("models-variable"));
            ui.radio_value(
                &mut stage.mos_from_data,
                true,
                t("models-cs-cases-in-cluster"),
            );
        });
        ui.add_enabled_ui(!stage.mos_from_data, |ui| {
            target_one(
                ui,
                t("models-cs-size-variable"),
                &mut stage.mos_variable,
                picked,
            );
        });
        ui.horizontal(|ui| {
            ui.label(t("models-cs-size-at-least"));
            small_field(ui, true, &mut stage.mos_min);
            ui.label(t("models-cs-at-most"));
            small_field(ui, true, &mut stage.mos_max);
        });
    }
    field(
        ui,
        t("models-cs-inclusion-optional"),
        &mut stage.inclusion_name,
        140.0,
    );
}

pub fn select_sample(ui: &mut Ui, d: &mut SampleSelection, folder: &mut Option<PathBuf>) {
    plan_path(ui, &mut d.plan, false, folder);
    ui.horizontal(|ui| {
        ui.label(t("models-cs-seed"));
        ui.radio_value(&mut d.seed_fixed, false, t("models-cs-random"));
        ui.radio_value(&mut d.seed_fixed, true, t("models-cs-fixed"));
        small_field(ui, d.seed_fixed, &mut d.seed);
    });
    ui.add_space(6.0);
    ui.strong(t("models-cs-selected-cases"));
    ui.radio_value(&mut d.to_file, false, t("models-cs-weights-to-data"));
    ui.radio_value(&mut d.to_file, true, t("models-cs-selected-to-file"));
    ui.weak(t("models-cs-wr-needs-file"));
    ui.add_enabled_ui(d.to_file, |ui| {
        data_file(ui, t("models-cs-file"), &mut d.outfile, folder)
    });
    ui.checkbox(&mut d.rename, t("models-cs-rename"));
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("models-cs-joint-probabilities")).show(ui, |ui| {
        ui.weak(t("models-cs-joint-hint"));
        data_file(ui, t("models-cs-joint-file"), &mut d.joint_file, folder);
    });
    ui.checkbox(&mut d.counts, t("models-cs-counts-per-stratum"));
}

/// A data file to write: a field and Browse.
fn data_file(ui: &mut Ui, label: &str, path: &mut String, folder: &mut Option<PathBuf>) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(TextEdit::singleline(path).desired_width(260.0));
        if ui
            .push_id((label, "browse"), |ui| ui.button(t("models-cs-browse")))
            .inner
            .clicked()
        {
            let dialog = file_dialog(folder).add_filter(t("filter-data-file"), &["sav"]);
            if let Some(mut chosen) = dialog.save_file() {
                if chosen.extension().is_none() {
                    chosen.set_extension("sav");
                }
                *folder = chosen.parent().map(Path::to_path_buf);
                *path = chosen.to_string_lossy().into_owned();
            }
        }
    });
}
