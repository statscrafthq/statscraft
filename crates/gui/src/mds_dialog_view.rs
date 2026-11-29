//! Drawing of the Multidimensional Scaling dialogs.

use crate::app::{checkboxes, choice, field, file_dialog, target_list, target_one};
use crate::i18n::{t, t_args};
use crate::mds_dialog::{
    ALSCAL_LEVELS, ALSCAL_MEASURES, ALSCAL_PLOTS, ALSCAL_STANDARDIZE, Alscal, PREFSCAL_CONDITIONS,
    PREFSCAL_LAYOUTS, PREFSCAL_MODELS, PREFSCAL_PLOT, PREFSCAL_PRINT, PREFSCAL_START_FILE,
    PREFSCAL_STARTS, PREFSCAL_TRANSFORMATIONS, PROXSCAL_FORMATS, PROXSCAL_MODELS, PROXSCAL_OUTFILE,
    PROXSCAL_PLOT, PROXSCAL_PRINT, PROXSCAL_SHAPES, PROXSCAL_STARTS, PROXSCAL_TRANSFORMATIONS,
    Prefscal, Proxscal,
};
use crate::model_dialogs_view::name_checkboxes;
use crate::stats_dialogs_view::small_field;
use eframe::egui::{self, TextEdit, Ui};
use statscraft_data::Dataset;
use std::path::{Path, PathBuf};

/// A data file path with Browse: one to write (`save`) or one to read.
pub(crate) fn data_path(
    ui: &mut Ui,
    label: &str,
    path: &mut String,
    save: bool,
    folder: &mut Option<PathBuf>,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(TextEdit::singleline(path).desired_width(220.0));
        if ui
            .push_id(label, |ui| ui.button(t("more-browse")))
            .inner
            .clicked()
        {
            let dialog = file_dialog(folder).add_filter(t("filter-data-file"), &["sav"]);
            let chosen = match save {
                true => dialog.save_file(),
                false => dialog.pick_file(),
            };
            if let Some(chosen) = chosen {
                *folder = chosen.parent().map(Path::to_path_buf);
                *path = chosen.to_string_lossy().into_owned();
            }
        }
    });
}

/// A choice of radio buttons, the ones after `supported` shown but not available yet.
fn radios(ui: &mut Ui, options: &[&str], supported: usize, index: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        for (i, label) in options.iter().enumerate() {
            if ui
                .add_enabled(i < supported, egui::RadioButton::new(*index == i, *label))
                .on_disabled_hover_text(t("more-mds-not-supported"))
                .clicked()
            {
                *index = i;
            }
        }
    });
}

pub fn proxscal(
    ui: &mut Ui,
    data: &Dataset,
    d: &mut Proxscal,
    picked: &mut Vec<String>,
    folder: &mut Option<PathBuf>,
) {
    ui.strong(t("more-mds-data-format"));
    for (i, label) in PROXSCAL_FORMATS.iter().enumerate() {
        ui.radio_value(&mut d.format, i, t(*label));
    }
    ui.add_space(6.0);
    match d.format {
        2 => data_path(
            ui,
            t("more-mds-matrix-file"),
            &mut d.matrix_file,
            false,
            folder,
        ),
        _ => {
            let title = match d.format {
                0 => t("more-mds-objects"),
                _ => t("more-mds-proximities"),
            };
            target_list(ui, title, &mut d.variables, picked);
            if d.format == 1 {
                target_one(ui, t("more-mds-row-object"), &mut d.row, picked);
                target_one(ui, t("more-mds-column-object"), &mut d.column, picked);
            }
            // kept enabled, so a source set before more proximities came can still be removed
            target_one(ui, t("more-mds-sources-optional"), &mut d.source, picked);
            if !d.source_applies() {
                ui.weak(t("more-mds-sources-themselves"));
            }
            target_list(ui, t("more-mds-weights-optional"), &mut d.weights, picked);
            ui.weak(t("more-mds-weight-each"));
            choice(
                ui,
                t("more-mds-matrix-shape"),
                &PROXSCAL_SHAPES,
                &mut d.shape,
            );
        }
    }
    ui.checkbox(&mut d.similarities, t("more-mds-are-similarities"));
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-model")).show(ui, |ui| {
        ui.horizontal(|ui| {
            choice(
                ui,
                t("more-mds-scaling-model"),
                &PROXSCAL_MODELS,
                &mut d.model,
            );
            ui.label(t("more-mds-rank"));
            small_field(ui, d.model == 3, &mut d.rank);
        });
        choice(
            ui,
            t("more-mds-transformation"),
            &PROXSCAL_TRANSFORMATIONS,
            &mut d.transformation,
        );
        ui.add_enabled(
            d.transformation == 2,
            egui::Checkbox::new(&mut d.untie, t("more-mds-untie-proximities")),
        );
        ui.horizontal(|ui| {
            let spline = d.transformation == 3;
            ui.label(t("more-mds-spline-degree"));
            small_field(ui, spline, &mut d.degree);
            ui.label(t("more-mds-interior-knots"));
            small_field(ui, spline, &mut d.knots);
        });
        ui.horizontal(|ui| {
            ui.radio_value(&mut d.unconditional, false, t("more-mds-within-source"));
            ui.radio_value(&mut d.unconditional, true, t("more-mds-across-sources"));
        });
        ui.horizontal(|ui| {
            ui.label(t("more-mds-dimensions-from"));
            small_field(ui, true, &mut d.min_dimensions);
            ui.label(t("more-mds-to"));
            small_field(ui, true, &mut d.max_dimensions);
        });
    });
    egui::CollapsingHeader::new(t("more-options")).show(ui, |ui| {
        ui.horizontal(|ui| {
            choice(ui, t("more-mds-start"), &PROXSCAL_STARTS, &mut d.start);
            ui.label(t("more-mds-starts"));
            small_field(ui, d.start == 2, &mut d.random_starts);
        });
        field(ui, t("more-most-iterations"), &mut d.max_iterations, 50.0);
        field(
            ui,
            t("more-mds-stop-stress-improves"),
            &mut d.diff_stress,
            70.0,
        );
        field(ui, t("more-mds-stop-stress-below"), &mut d.min_stress, 70.0);
        ui.checkbox(&mut d.acceleration, t("more-mds-relaxed"));
    });
    egui::CollapsingHeader::new(t("more-output")).show(ui, |ui| {
        ui.label(t("more-mds-tables"));
        checkboxes(ui, &PROXSCAL_PRINT, &mut d.print);
        ui.label(t("more-plots"));
        checkboxes(ui, &PROXSCAL_PLOT, &mut d.plot);
        let sources = match d.plot[3..].contains(&true) {
            true => d.sources(data),
            false => Vec::new(),
        };
        for i in 0..3 {
            if d.plot[i + 3] && sources.len() > 1 {
                ui.label(t_args(
                    "more-mds-plot-of",
                    &[("plot", t(PROXSCAL_PLOT[i + 3].1).into())],
                ));
                ui.push_id(i, |ui| {
                    name_checkboxes(ui, &sources, &mut d.plot_sources[i])
                });
            }
        }
        ui.weak(t("more-mds-every-source"));
    });
    egui::CollapsingHeader::new(t("more-mds-save-to-files")).show(ui, |ui| {
        for (i, (_, label)) in PROXSCAL_OUTFILE.iter().enumerate() {
            data_path(ui, t(*label), &mut d.outfiles[i], true, folder);
        }
    });
}

pub fn alscal(ui: &mut Ui, d: &mut Alscal, picked: &mut Vec<String>, folder: &mut Option<PathBuf>) {
    target_list(ui, t("more-variables"), &mut d.variables, picked);
    ui.radio_value(&mut d.from_data, false, t("more-mds-square-matrices"));
    ui.radio_value(&mut d.from_data, true, t("more-mds-from-data"));
    if d.from_data {
        ui.indent("from data", |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(&mut d.between_cases, false, t("more-mds-between-variables"));
                ui.radio_value(&mut d.between_cases, true, t("more-mds-between-cases"));
            });
            choice(ui, t("more-mds-measure"), &ALSCAL_MEASURES, &mut d.measure);
            choice(
                ui,
                t("more-mds-standardize"),
                &ALSCAL_STANDARDIZE,
                &mut d.standardize,
            );
        });
    }
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-model")).show(ui, |ui| {
        ui.label(t("more-mds-matrix-shape"));
        let mut shape = 0;
        radios(
            ui,
            &[
                t("more-mds-symmetric"),
                t("more-mds-asymmetric-shape"),
                t("more-mds-rectangular"),
            ],
            1,
            &mut shape,
        );
        choice(ui, t("more-mds-level"), &ALSCAL_LEVELS, &mut d.level);
        ui.horizontal(|ui| {
            let ordinal = d.level == 0;
            ui.add_enabled(
                ordinal,
                egui::Checkbox::new(&mut d.untie, t("more-mds-untie-ties")),
            );
            ui.add_enabled(
                ordinal,
                egui::Checkbox::new(&mut d.similar, t("more-mds-similarities")),
            );
            ui.label(t("more-mds-degree"));
            small_field(ui, d.level == 1 || d.level == 2, &mut d.degree);
        });
        ui.label(t("more-mds-conditionality"));
        let mut condition = usize::from(d.unconditional);
        radios(
            ui,
            &[
                t("more-mds-matrix"),
                t("more-mds-unconditional"),
                t("more-mds-row"),
            ],
            2,
            &mut condition,
        );
        d.unconditional = condition == 1;
        ui.label(t("more-mds-scaling-model"));
        let mut model = usize::from(d.indscal);
        radios(
            ui,
            &[
                t("more-mds-euclidean"),
                t("more-mds-indscal"),
                t("more-mds-asymmetric-model"),
                t("more-mds-asymmetric-indscal"),
                t("more-mds-generalized"),
            ],
            2,
            &mut model,
        );
        d.indscal = model == 1;
        ui.add_enabled(
            d.indscal,
            egui::Checkbox::new(&mut d.negative, t("more-mds-negative-weights")),
        );
        ui.horizontal(|ui| {
            ui.label(t("more-mds-dimensions-from"));
            small_field(ui, true, &mut d.min_dimensions);
            ui.label(t("more-mds-to"));
            small_field(ui, true, &mut d.max_dimensions);
        });
    });
    egui::CollapsingHeader::new(t("more-options")).show(ui, |ui| {
        field(
            ui,
            t("more-mds-stop-s-stress-improves"),
            &mut d.converge,
            70.0,
        );
        field(
            ui,
            t("more-mds-stop-s-stress-below"),
            &mut d.stress_min,
            70.0,
        );
        field(ui, t("more-most-iterations"), &mut d.iterations, 50.0);
        field(ui, t("more-mds-cutoff"), &mut d.cutoff, 70.0);
        ui.checkbox(&mut d.print_data, t("more-mds-show-data"));
        ui.checkbox(&mut d.print_header, t("more-mds-show-model"));
        choice(ui, t("more-plots"), &ALSCAL_PLOTS, &mut d.plot);
        data_path(
            ui,
            t("more-mds-save-coordinates"),
            &mut d.outfile,
            true,
            folder,
        );
    });
}

pub fn prefscal(
    ui: &mut Ui,
    d: &mut Prefscal,
    picked: &mut Vec<String>,
    folder: &mut Option<PathBuf>,
) {
    target_list(
        ui,
        t("more-mds-preference-columns"),
        &mut d.variables,
        picked,
    );
    ui.weak(t("more-mds-case-row"));
    ui.add_space(6.0);
    egui::CollapsingHeader::new(t("more-mds-input"))
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(t("more-mds-sources-by"));
                egui::ComboBox::new("prefscal layout", "")
                    .selected_text(t(PREFSCAL_LAYOUTS[d.layout]))
                    .show_index(ui, &mut d.layout, PREFSCAL_LAYOUTS.len(), |i| {
                        t(PREFSCAL_LAYOUTS[i])
                    });
            });
            match d.layout {
                0 => {}
                1 | 2 => field(ui, t("more-mds-number"), &mut d.layout_value, 50.0),
                _ => target_one(ui, t("more-mds-variable"), &mut d.layout_value, picked),
            }
            ui.horizontal(|ui| {
                ui.label(t("more-mds-values-are"));
                ui.radio_value(&mut d.similarities, false, t("more-mds-dissimilarities"));
                ui.radio_value(&mut d.similarities, true, t("more-mds-similarities"));
            });
        });
    egui::CollapsingHeader::new(t("more-model")).show(ui, |ui| {
        choice(
            ui,
            t("more-mds-transformation"),
            &PREFSCAL_TRANSFORMATIONS,
            &mut d.transformation,
        );
        match d.transformation {
            0 | 1 => {
                ui.checkbox(&mut d.intercept, t("more-mds-intercept"));
            }
            2 => {
                ui.checkbox(&mut d.untie, t("more-mds-untie-values"));
            }
            _ => {
                ui.checkbox(&mut d.intercept, t("more-mds-intercept"));
                field(ui, t("more-mds-degree-1-3"), &mut d.degree, 40.0);
                field(ui, t("more-mds-inner-knots"), &mut d.knots, 40.0);
            }
        }
        choice(
            ui,
            t("more-mds-transformation-by"),
            &PREFSCAL_CONDITIONS,
            &mut d.condition,
        );
        choice(
            ui,
            t("more-mds-scaling-model"),
            &PREFSCAL_MODELS,
            &mut d.model,
        );
        ui.weak(t("more-mds-several-sources"));
        ui.horizontal(|ui| {
            ui.label(t("more-mds-dimensions-from"));
            small_field(ui, true, &mut d.min_dimensions);
            ui.label(t("more-mds-to"));
            small_field(ui, true, &mut d.max_dimensions);
        });
        choice(ui, t("more-mds-start-from"), &PREFSCAL_STARTS, &mut d.start);
        if matches!(d.start, 4 | 5) {
            field(ui, t("more-mds-start-count"), &mut d.start_count, 50.0);
        }
        if d.start == PREFSCAL_START_FILE {
            data_path(
                ui,
                t("more-mds-start-file"),
                &mut d.start_file,
                false,
                folder,
            );
            field(
                ui,
                t("more-mds-its-variables"),
                &mut d.start_variables,
                160.0,
            );
            ui.weak(t("more-mds-start-file-hint"));
        }
    });
    egui::CollapsingHeader::new(t("more-mds-restrictions")).show(ui, |ui| {
        ui.weak(t("more-mds-fixed-hint"));
        for ((file, variables), label) in d
            .fixed
            .iter_mut()
            .zip([t("more-mds-rows"), t("more-mds-columns")])
        {
            data_path(ui, label, file, false, folder);
            ui.push_id(label, |ui| {
                field(ui, t("more-mds-their-variables"), variables, 160.0)
            });
        }
        ui.weak(t("more-mds-fixed-empty"));
    });
    egui::CollapsingHeader::new(t("more-mds-penalty")).show(ui, |ui| {
        field(ui, t("more-mds-lambda"), &mut d.lambda, 60.0);
        field(ui, t("more-mds-omega"), &mut d.omega, 60.0);
        field(ui, t("more-most-iterations"), &mut d.max_iterations, 60.0);
        field(
            ui,
            t("more-mds-stop-stress-falls"),
            &mut d.diff_stress,
            80.0,
        );
        field(ui, t("more-mds-stop-stress-below"), &mut d.min_stress, 80.0);
    });
    egui::CollapsingHeader::new(t("more-mds-tables")).show(ui, |ui| {
        checkboxes(ui, &PREFSCAL_PRINT, &mut d.print);
    });
    egui::CollapsingHeader::new(t("more-mds-charts")).show(ui, |ui| {
        checkboxes(ui, &PREFSCAL_PLOT, &mut d.plot);
    });
}
