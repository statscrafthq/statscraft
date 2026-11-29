//! Drawing of the Attribute Importance, Feature Selection and Prepare Data for Modeling dialogs.

use crate::app::{checkboxes, field, target_list, target_one};
use crate::mining_dialog::{
    Aim, DATE_UNITS, EXTRACTS, FeatureSelection, PrepareData, RANKINGS, SELECT_PRINT,
    TARGET_LEVELS, TIME_UNITS,
};
use crate::i18n::t;
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, Ui};

pub fn aim(ui: &mut Ui, d: &mut Aim, picked: &mut Vec<String>) {
    target_one(
        ui,
        t("more-mine-group-variable"),
        &mut d.group,
        picked,
    );
    target_list(ui, t("more-two-categorical"), &mut d.categorical, picked);
    target_list(ui, t("more-two-continuous"), &mut d.continuous, picked);
    ui.add_space(6.0);
    ui.checkbox(&mut d.include, t("more-two-include-missing"));
    egui::CollapsingHeader::new(t("more-mine-criteria")).show(ui, |ui| {
        field(ui, t("more-mine-confidence"), &mut d.ci, 50.0);
        ui.checkbox(
            &mut d.bonferroni,
            t("more-mine-bonferroni"),
        );
        ui.checkbox(
            &mut d.hide_not_significant,
            t("more-mine-hide-not-significant"),
        );
        ui.checkbox(
            &mut d.reference_lines,
            t("more-mine-reference-lines"),
        );
    });
    egui::CollapsingHeader::new(t("more-nn-charts")).show(ui, |ui| {
        ui.checkbox(&mut d.category_plot, t("more-mine-category-plot"));
        ui.horizontal(|ui| {
            ui.label(t("more-mine-group-sizes"));
            ui.radio_value(&mut d.cluster_plot, 0, t("more-nn-none"));
            ui.radio_value(&mut d.cluster_plot, 1, t("more-mine-bars"));
            ui.radio_value(&mut d.cluster_plot, 2, t("more-mine-pie"));
        });
        ui.checkbox(&mut d.error_bar, t("more-mine-error-bar"));
        ui.checkbox(&mut d.importance, t("more-mine-importance"));
        ui.add_enabled_ui(d.importance, |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut d.by_variable, false, t("more-mine-per-variable"));
                ui.radio_value(&mut d.by_variable, true, t("more-mine-per-group"));
            });
            ui.horizontal(|ui| {
                ui.radio_value(&mut d.pvalue, false, t("more-mine-test-statistic"));
                ui.radio_value(&mut d.pvalue, true, t("more-mine-minus-log"));
            });
        });
    });
}

pub fn feature_selection(ui: &mut Ui, d: &mut FeatureSelection, picked: &mut Vec<String>) {
    target_one(ui, t("more-target"), &mut d.target, picked);
    ui.horizontal(|ui| {
        ui.label(t("more-mine-target-level"));
        for (i, (_, label)) in TARGET_LEVELS.iter().enumerate() {
            ui.radio_value(&mut d.level, i, t(label));
        }
    });
    ui.add_space(6.0);
    target_list(
        ui,
        t("more-mine-factors"),
        &mut d.factors,
        picked,
    );
    target_list(
        ui,
        t("more-mine-covariates"),
        &mut d.covariates,
        picked,
    );
    target_list(ui, t("more-mine-leave-out"), &mut d.except, picked);
    ui.label(t("more-mine-all-predictors"));
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-mine-screening-header")).show(ui, |ui| {
        ui.checkbox(&mut d.screening, t("more-mine-screening"));
        ui.add_enabled_ui(d.screening, |ui| {
            field(ui, t("more-mine-pct-missing"), &mut d.pct_missing, 50.0);
            field(
                ui,
                t("more-mine-pct-equal"),
                &mut d.pct_equal,
                50.0,
            );
            field(
                ui,
                t("more-mine-pct-unequal"),
                &mut d.pct_unequal,
                50.0,
            );
            field(ui, t("more-mine-min-sd"), &mut d.min_sd, 50.0);
            field(ui, t("more-mine-min-cv"), &mut d.min_cv, 60.0);
        });
    });
    egui::CollapsingHeader::new(t("more-nb-selection"))
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut d.auto_size, true, t("more-mine-auto-size"));
                ui.radio_value(&mut d.auto_size, false, t("more-mine-keep"));
                small_field(ui, !d.auto_size, &mut d.size);
            });
            field(
                ui,
                t("more-mine-pcutoff"),
                &mut d.pcutoff,
                50.0,
            );
            ui.strong(t("more-mine-rank-by"));
            for (i, (_, label)) in RANKINGS.iter().enumerate() {
                ui.radio_value(&mut d.ranking, i, t(label));
            }
            field(
                ui,
                t("more-mine-show-unselected"),
                &mut d.show_unselected,
                50.0,
            );
            field(ui, t("more-mine-timer"), &mut d.timer, 50.0);
            ui.checkbox(&mut d.include, t("more-mine-include-missing"));
        });
    egui::CollapsingHeader::new(t("more-output")).show(ui, |ui| {
        checkboxes(ui, &SELECT_PRINT, &mut d.print);
        ui.checkbox(&mut d.plot, t("more-mine-ranking-chart"));
    });
}

pub fn prepare_data(ui: &mut Ui, d: &mut PrepareData, picked: &mut Vec<String>) {
    target_one(ui, t("more-mine-target-optional"), &mut d.target, picked);
    target_list(ui, t("more-mine-inputs"), &mut d.inputs, picked);
    target_one(ui, t("more-mine-weight-optional"), &mut d.weight, picked);
    ui.add_space(6.0);
    field(
        ui,
        t("more-mine-outfile"),
        &mut d.outfile,
        220.0,
    );
    ui.horizontal(|ui| {
        ui.label(t("more-mine-suffix-target"));
        ui.add(egui::TextEdit::singleline(&mut d.suffix_target).desired_width(100.0));
        ui.label(t("more-mine-and-input"));
        ui.add(egui::TextEdit::singleline(&mut d.suffix_input).desired_width(100.0));
    });
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-mine-dates-times")).show(ui, |ui| {
        ui.checkbox(
            &mut d.date_duration,
            t("more-mine-date-duration"),
        );
        ui.add_enabled_ui(d.date_duration, |ui| {
            field(
                ui,
                t("more-mine-date-reference"),
                &mut d.date_reference,
                100.0,
            );
            ui.horizontal(|ui| {
                for (i, (_, label)) in DATE_UNITS.iter().enumerate() {
                    ui.radio_value(&mut d.date_unit, i, t(label));
                }
            });
        });
        ui.checkbox(
            &mut d.time_duration,
            t("more-mine-time-duration"),
        );
        ui.add_enabled_ui(d.time_duration, |ui| {
            field(
                ui,
                t("more-mine-time-reference"),
                &mut d.time_reference,
                100.0,
            );
            ui.horizontal(|ui| {
                for (i, (_, label)) in TIME_UNITS.iter().enumerate() {
                    ui.radio_value(&mut d.time_unit, i, t(label));
                }
            });
        });
        ui.strong(t("more-mine-extract"));
        checkboxes(ui, &EXTRACTS, &mut d.extract);
    });
    egui::CollapsingHeader::new(t("more-mine-screening-header")).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut d.screen_missing,
                t("more-mine-screen-missing"),
            );
            small_field(ui, d.screen_missing, &mut d.max_missing);
        });
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut d.screen_categories,
                t("more-mine-screen-categories"),
            );
            small_field(ui, d.screen_categories, &mut d.max_categories);
        });
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut d.screen_single,
                t("more-mine-screen-single"),
            );
            small_field(ui, d.screen_single, &mut d.max_single);
        });
    });
    egui::CollapsingHeader::new(t("more-mine-levels-header")).show(ui, |ui| {
        ui.checkbox(
            &mut d.adjust_input,
            t("more-mine-adjust-input"),
        );
        ui.checkbox(&mut d.adjust_target, t("more-mine-adjust-target"));
        field(
            ui,
            t("more-mine-max-ordinal"),
            &mut d.max_ordinal,
            50.0,
        );
        field(
            ui,
            t("more-mine-min-continuous"),
            &mut d.min_continuous,
            50.0,
        );
        ui.add_space(4.0);
        ui.checkbox(&mut d.outlier_input, t("more-mine-outlier-input"));
        ui.checkbox(&mut d.outlier_target, t("more-mine-outlier-target"));
        field(
            ui,
            t("more-mine-cutoff"),
            &mut d.cutoff,
            50.0,
        );
        ui.checkbox(
            &mut d.outliers_to_missing,
            t("more-mine-outliers-missing"),
        );
        ui.add_space(4.0);
        ui.checkbox(
            &mut d.replace_input,
            t("more-mine-replace-input"),
        );
        ui.checkbox(
            &mut d.replace_target,
            t("more-mine-replace-target"),
        );
    });
    egui::CollapsingHeader::new(t("more-mine-transformations")).show(ui, |ui| {
        ui.checkbox(
            &mut d.reorder_input,
            t("more-mine-reorder-input"),
        );
        ui.checkbox(
            &mut d.reorder_target,
            t("more-mine-reorder-target"),
        );
        ui.add_space(4.0);
        ui.strong(t("more-mine-continuous-inputs"));
        ui.horizontal(|ui| {
            ui.radio_value(&mut d.rescale_input, 0, t("more-mine-z-scores"));
            ui.radio_value(&mut d.rescale_input, 1, t("more-mine-min-max"));
            ui.radio_value(&mut d.rescale_input, 2, t("more-mine-as-they-are"));
        });
        ui.add_enabled_ui(d.rescale_input == 1, |ui| {
            ui.horizontal(|ui| {
                ui.label(t("more-mine-from"));
                small_field(ui, true, &mut d.min);
                ui.label(t("more-two-to"));
                small_field(ui, true, &mut d.max);
            });
        });
        ui.checkbox(
            &mut d.box_cox,
            t("more-mine-box-cox"),
        );
        ui.add_space(4.0);
        ui.strong(t("more-mine-using-target"));
        ui.checkbox(
            &mut d.merge_supervised,
            t("more-mine-merge-supervised"),
        );
        ui.checkbox(
            &mut d.binning,
            t("more-mine-binning"),
        );
        ui.checkbox(&mut d.selection, t("more-mine-selection"));
        field(ui, t("more-mine-pvalue"), &mut d.pvalue, 50.0);
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut d.merge_unsupervised,
                t("more-mine-merge-unsupervised"),
            );
            small_field(ui, d.merge_unsupervised, &mut d.min_pct);
        });
    });
}
