//! Drawing of the Spectral Analysis, Autoregression and 2-Stage Least Squares dialogs.

use crate::app::{choice, field, target_list, target_one};
use crate::forecast_more_dialog::{
    AREG_METHODS, Areg, CONSTANT_CHOICES, SPECTRA_AXES, SPECTRA_CROSS_PLOTS, SPECTRA_CROSS_SAVES,
    SPECTRA_NO_WINDOW, SPECTRA_PLOTS, SPECTRA_SAVES, SPECTRA_WINDOWS, Spectra, TwoSls,
};
use crate::i18n::t;
use eframe::egui::{self, Ui};

pub fn spectra(ui: &mut Ui, d: &mut Spectra, picked: &mut Vec<String>) {
    target_list(ui, t("more-ts-series"), &mut d.variables, picked);
    ui.add_space(6.0);
    ui.checkbox(&mut d.center, t("more-fc-center"));
    let two = d.variables.len() > 1;
    ui.add_enabled(
        two,
        egui::Checkbox::new(&mut d.cross, t("more-fc-bivariate")),
    );
    let cross = d.cross && two;
    ui.add_space(6.0);
    ui.strong(t("more-fc-spectral-window"));
    choice(ui, t("more-fc-window"), &SPECTRA_WINDOWS, &mut d.window);
    ui.horizontal(|ui| {
        ui.label(t("more-ts-span"));
        ui.add_enabled(
            d.window != SPECTRA_NO_WINDOW,
            egui::TextEdit::singleline(&mut d.span).desired_width(50.0),
        );
    });
    ui.weak(t("more-fc-span-note"));
    ui.add_space(6.0);
    ui.strong(t("more-plots"));
    ui.checkbox(&mut d.no_plot, t("more-fc-no-plots"));
    ui.add_enabled_ui(!d.no_plot, |ui| {
        egui::Grid::new("spectra_plots")
            .num_columns(2)
            .show(ui, |ui| {
                for (i, ((_, label), on)) in SPECTRA_PLOTS.iter().zip(&mut d.plots).enumerate() {
                    ui.add_enabled(
                        i < SPECTRA_CROSS_PLOTS || cross,
                        egui::Checkbox::new(on, t(label)),
                    );
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        choice(ui, t("more-fc-axis"), &SPECTRA_AXES, &mut d.axis);
        ui.weak(t("more-fc-none-ticked"));
    });
    egui::CollapsingHeader::new(t("more-ts-new-variables")).show(ui, |ui| {
        for (i, ((_, label, _), (on, root))) in SPECTRA_SAVES.iter().zip(&mut d.saves).enumerate() {
            ui.horizontal(|ui| {
                ui.add_enabled(
                    i < SPECTRA_CROSS_SAVES || cross,
                    egui::Checkbox::new(on, t(label)),
                );
                ui.add(egui::TextEdit::singleline(root).desired_width(70.0));
            });
        }
        ui.weak(t("more-fc-root-note"));
    });
}

pub fn areg(ui: &mut Ui, d: &mut Areg, picked: &mut Vec<String>) {
    target_one(ui, t("more-fc-dependent"), &mut d.dependent, picked);
    target_list(ui, t("more-fc-independents"), &mut d.independents, picked);
    ui.add_space(6.0);
    choice(ui, t("more-fc-method"), &AREG_METHODS, &mut d.method);
    choice(
        ui,
        t("more-ts-constant"),
        &CONSTANT_CHOICES,
        &mut d.constant,
    );
    field(ui, t("more-fc-starting-rho"), &mut d.rho, 60.0);
    ui.weak(t("more-fc-rho-note"));
    field(ui, t("more-most-iterations"), &mut d.mxiter, 60.0);
    ui.weak(t("more-fc-areg-note"));
}

pub fn two_sls(ui: &mut Ui, d: &mut TwoSls, picked: &mut Vec<String>) {
    target_one(ui, t("more-fc-dependent"), &mut d.dependent, picked);
    target_list(ui, t("more-fc-explanatory"), &mut d.explanatory, picked);
    target_list(ui, t("more-fc-instrumental"), &mut d.instruments, picked);
    ui.weak(t("more-fc-instruments-note"));
    ui.add_space(6.0);
    choice(
        ui,
        t("more-ts-constant"),
        &CONSTANT_CHOICES,
        &mut d.constant,
    );
    ui.checkbox(&mut d.covariances, t("more-fc-covariances"));
    ui.checkbox(&mut d.save_predicted, t("more-fc-save-predicted"));
    ui.checkbox(&mut d.save_residuals, t("more-fc-save-residuals"));
}
