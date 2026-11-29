//! Drawing of the Life Tables and Kaplan-Meier dialogs.

use crate::app::{checkboxes, choice, field, target_list, target_one};
use crate::correspondence_dialog_view::table_variable;
use crate::i18n::t;
use crate::stats_dialogs_view::small_field;
use crate::survival_dialog::{
    KM_COMPARE, KM_PLOTS, KM_SAVE, KM_TESTS, KaplanMeier, LIFE_COMPARE, LIFE_PLOTS, LifeTables,
};
use eframe::egui::{self, TextEdit, Ui};
use statscraft_data::Dataset;

/// The event of a status variable: a list of values or a range.
pub(crate) fn event_fields(
    ui: &mut Ui,
    range: &mut bool,
    values: &mut String,
    from: &mut String,
    to: &mut String,
) {
    ui.horizontal(|ui| {
        ui.radio_value(range, false, t("models-surv-event-values"));
        ui.add_enabled(!*range, TextEdit::singleline(values).desired_width(140.0));
    });
    ui.horizontal(|ui| {
        ui.radio_value(range, true, t("models-surv-event-range-from"));
        small_field(ui, *range, from);
        ui.label(t("models-surv-to"));
        small_field(ui, *range, to);
    });
}

/// A checkbox and an optional new name for each saved variable.
pub(crate) fn save_fields(
    ui: &mut Ui,
    options: &[(&str, &'static str)],
    flags: &mut [bool],
    names: &mut [String],
) {
    for (i, (_, label)) in options.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.checkbox(&mut flags[i], t(label));
            ui.label(t("models-surv-name"));
            small_field(ui, flags[i], &mut names[i]);
        });
    }
    ui.weak(t("models-surv-empty-name"));
}

pub fn kaplan_meier(ui: &mut Ui, d: &mut KaplanMeier, picked: &mut Vec<String>) {
    target_one(ui, t("models-time"), &mut d.time, picked);
    target_one(ui, t("models-status"), &mut d.status, picked);
    event_fields(
        ui,
        &mut d.event_range,
        &mut d.event_values,
        &mut d.event_from,
        &mut d.event_to,
    );
    field(ui, t("models-surv-lost"), &mut d.lost, 140.0);
    ui.weak(t("models-surv-list-values"));
    ui.add_space(6.0);
    target_one(ui, t("models-surv-factor"), &mut d.factor, picked);
    target_one(ui, t("models-strata"), &mut d.strata, picked);
    target_one(ui, t("models-surv-label-cases-by"), &mut d.id, picked);
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("models-surv-compare-factor")).show(ui, |ui| {
        ui.add_enabled_ui(!d.factor.trim().is_empty(), |ui| {
            checkboxes(ui, &KM_TESTS, &mut d.tests);
            choice(ui, t("models-surv-compare"), &KM_COMPARE, &mut d.compare);
            let overall = !d.pairwise();
            ui.horizontal(|ui| {
                ui.add_enabled(
                    overall,
                    egui::Checkbox::new(&mut d.trend, t("models-surv-linear-trend")),
                )
                .on_disabled_hover_text(t("models-surv-trend-overall-only"));
                ui.add_enabled(
                    overall && d.trend,
                    TextEdit::singleline(&mut d.trend_weights).desired_width(100.0),
                );
            });
            ui.weak(t("models-surv-even-weights"));
        })
        .response
        .on_disabled_hover_text(t("models-surv-factor-first"));
    });
    egui::CollapsingHeader::new(t("models-save")).show(ui, |ui| {
        save_fields(ui, &KM_SAVE, &mut d.save, &mut d.save_names);
    });
    egui::CollapsingHeader::new(t("models-options")).show(ui, |ui| {
        ui.checkbox(&mut d.table, t("models-surv-survival-table"));
        ui.checkbox(&mut d.mean, t("models-surv-mean-median"));
        ui.checkbox(&mut d.quartiles, t("models-surv-quartiles"));
        field(
            ui,
            t("models-surv-more-percentiles"),
            &mut d.percentiles,
            140.0,
        );
        ui.label(t("models-plots"));
        checkboxes(ui, &KM_PLOTS, &mut d.plots);
    });
}

pub fn life_tables(ui: &mut Ui, data: &Dataset, d: &mut LifeTables, picked: &mut Vec<String>) {
    target_list(ui, t("models-surv-time-variables"), &mut d.times, picked);
    ui.add_space(6.0);
    ui.strong(t("models-surv-intervals"));
    let mut remove = None;
    let rows = d.intervals.len();
    for (i, (end, width)) in d.intervals.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                ui.label(if i == 0 {
                    t("models-surv-zero-through")
                } else {
                    t("models-surv-then-through")
                });
                ui.add(TextEdit::singleline(end).desired_width(50.0));
                ui.label(t("models-surv-by"));
                ui.add(TextEdit::singleline(width).desired_width(50.0));
                if rows > 1
                    && ui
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
        d.intervals.remove(i);
    }
    if ui.small_button(t("models-surv-add-row")).clicked() {
        d.intervals.push(Default::default());
    }
    ui.add_space(6.0);
    target_one(ui, t("models-status"), &mut d.status, picked);
    ui.horizontal(|ui| {
        ui.label(t("models-surv-event-value"));
        small_field(ui, true, &mut d.event_from);
        ui.label(t("models-surv-through"));
        small_field(ui, true, &mut d.event_to);
    });
    ui.weak(t("models-surv-single-value"));
    ui.add_space(6.0);
    table_variable(
        ui,
        data,
        t("models-surv-first-factor"),
        &mut d.factor,
        picked,
    );
    table_variable(
        ui,
        data,
        t("models-surv-second-factor"),
        &mut d.second,
        picked,
    );
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("models-options")).show(ui, |ui| {
        ui.checkbox(&mut d.table, t("models-surv-life-tables"));
        ui.label(t("models-plots"));
        checkboxes(ui, &LIFE_PLOTS, &mut d.plots);
        choice(
            ui,
            t("models-surv-compare-first-levels"),
            &LIFE_COMPARE,
            &mut d.compare,
        );
        ui.add_enabled(
            d.compare > 0,
            egui::Checkbox::new(&mut d.approximate, t("models-surv-approximate")),
        );
    });
    egui::CollapsingHeader::new(t("models-surv-missing-values")).show(ui, |ui| {
        ui.radio_value(&mut d.listwise, false, t("models-surv-exclude-per-table"));
        ui.radio_value(&mut d.listwise, true, t("models-surv-exclude-listwise"));
        ui.checkbox(&mut d.include, t("models-include-user-missing"));
    });
}
