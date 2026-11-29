//! Drawing of the TwoStep Cluster and Identify Unusual Cases dialogs.

use crate::app::{checkboxes, field, target_list, target_one};
use crate::i18n::t;
use crate::stats_dialogs_view::small_field;
use crate::twostep_dialog::{ANOMALY_PRINT, ANOMALY_SAVE, Anomaly, TWOSTEP_PRINT, TwoStep};
use eframe::egui::{self, Ui};

pub fn two_step(ui: &mut Ui, d: &mut TwoStep, picked: &mut Vec<String>) {
    target_list(ui, t("more-two-categorical"), &mut d.categorical, picked);
    target_list(ui, t("more-two-continuous"), &mut d.continuous, picked);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.strong(t("more-two-distance"));
        ui.radio_value(&mut d.euclidean, false, t("more-two-log-likelihood"));
        ui.radio_value(&mut d.euclidean, true, t("more-two-euclidean"));
    });
    ui.add_space(6.0);
    ui.strong(t("more-two-number-of-clusters"));
    ui.horizontal(|ui| {
        ui.radio_value(&mut d.auto, true, t("more-two-find-auto"));
        small_field(ui, d.auto, &mut d.max);
        ui.add_enabled_ui(d.auto, |ui| {
            ui.radio_value(&mut d.aic, false, t("more-two-by-bic"));
            ui.radio_value(&mut d.aic, true, t("more-two-by-aic"));
        });
    });
    ui.horizontal(|ui| {
        ui.radio_value(&mut d.auto, false, t("more-two-fixed-number"));
        small_field(ui, !d.auto, &mut d.fixed);
    });
    ui.add_space(6.0);
    target_list(
        ui,
        t("more-two-leave-as-they-are"),
        &mut d.unstandardized,
        picked,
    );
    field(ui, t("more-two-noise"), &mut d.noise, 50.0);
    ui.checkbox(&mut d.include, t("more-two-include-missing"));
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-output")).show(ui, |ui| {
        ui.checkbox(&mut d.model_summary, t("more-two-model-summary"));
        checkboxes(ui, &TWOSTEP_PRINT, &mut d.print);
    });
    egui::CollapsingHeader::new(t("more-save")).show(ui, |ui| {
        ui.checkbox(&mut d.save, t("more-two-cluster-membership"));
        ui.add_enabled_ui(d.save, |ui| {
            field(ui, t("more-two-variable-name"), &mut d.save_name, 120.0);
        })
        .response
        .on_hover_text(t("more-two-name-hint"));
    });
}

pub fn anomaly(ui: &mut Ui, d: &mut Anomaly, picked: &mut Vec<String>) {
    target_list(ui, t("more-two-categorical"), &mut d.categorical, picked);
    target_list(ui, t("more-scale"), &mut d.scale, picked);
    target_one(ui, t("more-two-case-id"), &mut d.id, picked);
    ui.add_space(6.0);
    ui.strong(t("more-two-cases-to-list"));
    ui.horizontal(|ui| {
        ui.radio_value(&mut d.by_number, false, t("more-two-highest-percent"));
        small_field(ui, !d.by_number, &mut d.percent);
        ui.radio_value(&mut d.by_number, true, t("more-two-highest-number"));
        small_field(ui, d.by_number, &mut d.number);
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut d.use_cutoff, t("more-two-min-index"));
        small_field(ui, d.use_cutoff, &mut d.cutoff);
    });
    field(ui, t("more-two-reasons"), &mut d.reasons, 50.0);
    ui.horizontal(|ui| {
        ui.label(t("more-two-peers-from"));
        small_field(ui, true, &mut d.min_peers);
        ui.label(t("more-two-to"));
        small_field(ui, true, &mut d.max_peers);
    });
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-missing-values")).show(ui, |ui| {
        ui.checkbox(
            &mut d.apply_missing,
            t("more-two-keep-missing"),
        );
        ui.add_enabled_ui(d.apply_missing, |ui| {
            ui.checkbox(
                &mut d.missing_share,
                t("more-two-missing-share"),
            );
        });
    });
    egui::CollapsingHeader::new(t("more-output")).show(ui, |ui| {
        checkboxes(ui, &ANOMALY_PRINT, &mut d.print);
    });
    egui::CollapsingHeader::new(t("more-save")).show(ui, |ui| {
        checkboxes(ui, &ANOMALY_SAVE, &mut d.save);
    });
}
