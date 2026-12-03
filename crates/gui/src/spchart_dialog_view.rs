//! Drawing of the Control Charts dialog.

use crate::app::{checkboxes, choice, field, target_list, target_one};
use crate::i18n::t;
use crate::spchart_dialog::{
    C, CAPABILITY, ControlCharts, SPCHART_CAPSIGMAS, SPCHART_CHARTS, SPCHART_NORMALS,
    SPCHART_REFERENCES, SPCHART_RULES, SPCHART_STATISTICS, Shape, U, XR, XS,
};
use eframe::egui::{self, ComboBox, Ui};

pub fn control_charts(ui: &mut Ui, d: &mut ControlCharts, picked: &mut Vec<String>) {
    choice(ui, t("more-spc-chart"), &SPCHART_CHARTS, &mut d.chart);
    let layouts = d.layouts();
    d.layout = d.layout.min(layouts.len() - 1);
    if layouts.len() > 1 {
        ui.label(t("more-spc-data"));
        for (i, (_, label)) in layouts.iter().enumerate() {
            ui.radio_value(&mut d.layout, i, t(label));
        }
    }
    ui.add_space(6.0);
    let shape = d.shape();
    let (process, group) = match d.chart {
        crate::spchart_dialog::P | crate::spchart_dialog::NP => (
            t("more-spc-status-variable"),
            t("more-spc-subgroup-variable"),
        ),
        C | U => (
            t("more-spc-defects-variable"),
            t("more-spc-subgroup-variable"),
        ),
        _ => (
            t("more-spc-process-variable"),
            t("more-spc-subgroup-variable"),
        ),
    };
    match shape {
        Shape::Units => {
            target_one(ui, process, &mut d.process, picked);
            target_one(ui, group, &mut d.group, picked);
        }
        Shape::Subgroups => {
            target_list(
                ui,
                t("more-spc-subgroup-variables"),
                &mut d.variables,
                picked,
            );
            ui.weak(t("more-spc-subgroup-hint"));
        }
        Shape::Single => target_one(ui, process, &mut d.process, picked),
        Shape::Counts => {
            target_one(ui, t("more-spc-count-variable"), &mut d.count, picked);
            ui.horizontal(|ui| {
                ui.label(t("more-spc-subgroup-size"));
                ui.radio_value(&mut d.size_variable, true, t("more-spc-a-variable"));
                ui.radio_value(&mut d.size_variable, false, t("more-spc-one-number"));
            });
            match d.size_variable {
                true => target_one(ui, t("more-spc-size-variable"), &mut d.size_name, picked),
                false => field(ui, t("more-spc-size"), &mut d.size, 60.0),
            }
        }
    }
    if d.status() {
        ui.horizontal(|ui| {
            ui.label(t("more-spc-the-value"));
            ui.add(egui::TextEdit::singleline(&mut d.status_value).desired_width(80.0));
            ui.radio_value(&mut d.nonconforming, true, t("more-spc-is-nonconforming"));
            ui.radio_value(&mut d.nonconforming, false, t("more-spc-is-conforming"));
        });
        ui.weak(t("more-spc-status-hint"));
    }
    if d.labelled() {
        target_one(ui, t("more-spc-label-points"), &mut d.label, picked);
    }
    if matches!(d.chart, XR | XS) {
        ui.checkbox(&mut d.xbar_only, t("more-spc-xbar-only"));
    }
    ui.add_space(6.0);
    if d.controls() {
        egui::CollapsingHeader::new(t("more-spc-control-limits")).show(ui, |ui| {
            field(ui, t("more-spc-sigmas"), &mut d.sigmas, 50.0);
            ui.weak(t("more-spc-sigmas-hint"));
            if d.of_values() && matches!(shape, Shape::Units | Shape::Subgroups) {
                field(ui, t("more-spc-minsample"), &mut d.minsample, 50.0);
            }
            if shape == Shape::Single {
                field(ui, t("more-spc-span"), &mut d.span, 50.0);
            }
        });
        egui::CollapsingHeader::new(t("more-spc-rules")).show(ui, |ui| {
            let mut all = d.rules.iter().all(|r| *r);
            if ui.checkbox(&mut all, t("more-spc-all-rules")).changed() {
                d.rules = [all; 11];
            }
            checkboxes(ui, &SPCHART_RULES, &mut d.rules);
            ui.add_enabled_ui(d.rules.iter().any(|r| *r), |ui| {
                target_one(ui, t("more-spc-name-points"), &mut d.id, picked);
            });
            ui.weak(t("more-spc-rules-hint"));
        });
    } else {
        if matches!(shape, Shape::Units | Shape::Subgroups) {
            field(ui, t("more-spc-minsample"), &mut d.minsample, 50.0);
        }
        if shape == Shape::Single {
            field(ui, t("more-spc-span"), &mut d.span, 50.0);
        }
    }
    if d.of_values() {
        egui::CollapsingHeader::new(t("more-spc-spec-limits")).show(ui, |ui| {
            field(ui, t("more-spc-lower-limit"), &mut d.lsl, 70.0);
            field(ui, t("more-spc-upper-limit"), &mut d.usl, 70.0);
            field(ui, t("more-spc-target"), &mut d.target, 70.0);
            if d.chart == CAPABILITY {
                ui.weak(t("more-spc-both-limits"));
            }
        });
        egui::CollapsingHeader::new(t("more-statistics")).show(ui, |ui| {
            checkboxes(ui, &SPCHART_STATISTICS, &mut d.statistics);
            ui.weak(t("more-spc-statistics-hint"));
            let fits = d.capsigmas();
            d.capsigma = if fits.contains(&d.capsigma) {
                d.capsigma
            } else {
                0
            };
            ui.horizontal(|ui| {
                ui.label(t("more-spc-capsigma-from"));
                ComboBox::from_id_salt("capsigma")
                    .selected_text(t(SPCHART_CAPSIGMAS[d.capsigma].1))
                    .show_ui(ui, |ui| {
                        for i in fits {
                            ui.selectable_value(&mut d.capsigma, i, t(SPCHART_CAPSIGMAS[i].1));
                        }
                    });
            });
        });
    }
    if d.chart == CAPABILITY {
        egui::CollapsingHeader::new(t("more-spc-capability-chart")).show(ui, |ui| {
            choice(
                ui,
                t("more-graph-normal-curve"),
                &SPCHART_NORMALS,
                &mut d.normal,
            );
            choice(
                ui,
                t("more-spc-reference"),
                &SPCHART_REFERENCES,
                &mut d.reference,
            );
        });
    }
    egui::CollapsingHeader::new(t("more-spc-missing-titles")).show(ui, |ui| {
        ui.checkbox(&mut d.report, t("more-spc-report"));
        ui.checkbox(&mut d.include, t("more-user-missing-valid"));
        field(ui, t("more-graph-title"), &mut d.title, 260.0);
        field(ui, t("more-graph-subtitle"), &mut d.subtitle, 260.0);
        field(ui, t("more-graph-footnote"), &mut d.footnote, 260.0);
    });
}
