//! Drawing of the Naive Bayes dialog.

use crate::app::{field, file_dialog, target_list, target_one};
use crate::i18n::{t, t_args};
use crate::naivebayes_dialog::{NB_BEST, NB_PARTITIONS, NB_PRINT, NB_SELECTION, NaiveBayes};
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, ComboBox, Ui};

fn combo(ui: &mut Ui, label: &str, options: &[&'static str], index: &mut usize) {
    ui.horizontal(|ui| {
        ui.label(label);
        ComboBox::new(label, "")
            .selected_text(t(options[*index]))
            .show_index(ui, index, options.len(), |i| t(options[i]));
    });
}

pub fn naive_bayes(ui: &mut Ui, d: &mut NaiveBayes, picked: &mut Vec<String>) {
    target_one(ui, t("more-target"), &mut d.target, picked);
    target_list(ui, t("more-factors"), &mut d.factors, picked);
    target_list(ui, t("more-covariates"), &mut d.covariates, picked);
    ui.weak(t("more-nb-all-predictors"));
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-nb-predictors")).show(ui, |ui| {
        combo(ui, t("more-nb-selection"), &NB_SELECTION, &mut d.selection);
        ui.horizontal(|ui| {
            ui.label(t("more-nb-number"));
            small_field(ui, matches!(d.selection, 1 | 2), &mut d.size);
        });
        combo(ui, t("more-nb-best-by"), &NB_BEST, &mut d.best);
        ui.horizontal(|ui| {
            ui.label(t("more-nb-intervals"));
            small_field(ui, true, &mut d.bins);
        });
        ui.weak(t_args("more-empty-default", &[("value", 10.into())]));
    });
    egui::CollapsingHeader::new(t("more-nb-partition")).show(ui, |ui| {
        combo(
            ui,
            t("more-nb-training-cases"),
            &NB_PARTITIONS,
            &mut d.partition,
        );
        match d.partition {
            1 => field(ui, t("more-nb-training-percent"), &mut d.percent, 50.0),
            2 => target_one(
                ui,
                t("more-nb-partition-variable"),
                &mut d.partition_variable,
                picked,
            ),
            _ => {}
        }
        ui.weak(t("more-nb-test-cases"));
    });
    egui::CollapsingHeader::new(t("more-output")).show(ui, |ui| {
        for ((_, label), flag) in NB_PRINT.iter().zip(&mut d.print) {
            ui.checkbox(flag, t(label));
        }
        ui.checkbox(&mut d.include_missing, t("more-nb-keep-missing"));
    });
    egui::CollapsingHeader::new(t("more-save")).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.save_value, t("more-nb-predicted-category"));
            ui.add_enabled(
                d.save_value,
                egui::TextEdit::singleline(&mut d.value_name)
                    .hint_text(t("more-default-name"))
                    .desired_width(110.0),
            );
        });
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut d.save_probability,
                t("more-nb-predicted-probabilities"),
            );
            ui.add_enabled(
                d.save_probability,
                egui::TextEdit::singleline(&mut d.probability_root)
                    .hint_text(t("more-default-root"))
                    .desired_width(110.0),
            );
            ui.label(t("more-nb-for-first"));
            small_field(ui, d.save_probability, &mut d.probability_count);
            ui.label(t("more-nb-categories"));
        });
        ui.horizontal(|ui| {
            ui.strong(t("more-model-file"));
            if ui.button(t("more-browse")).clicked()
                && let Some(mut chosen) = file_dialog(&None)
                    .add_filter(t("more-model-file"), &["json"])
                    .save_file()
            {
                if chosen.extension().is_none() {
                    chosen.set_extension("json");
                }
                d.model_file = chosen.to_string_lossy().into_owned();
            }
        });
        ui.add(egui::TextEdit::singleline(&mut d.model_file).desired_width(360.0));
        ui.weak(t("more-nb-not-saved"));
    });
}
